use crate::*;
use bevy::{
	prelude::*,
	render::{extract_resource::ExtractResource, RenderApp},
	tasks::{block_on, poll_once, AsyncComputeTaskPool, Task},
};
use durham::{Terrain, TerrainCellLayout, TerrainConfig};
use lod::{
	gen::Id,
	hcsg::{HcsgDemand, HcsgStorage},
	LodViewer,
};
use std::{collections::BTreeMap, sync::Arc};

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RockSystems;

#[derive(Resource, Clone, Debug)]
pub struct RockSettings {
	pub enabled: bool,
	/// Session lifetime is separate from the feature toggle.
	pub active: bool,
	pub debug: bool,
	pub diagnostics: bool,
	/// Optional fixed observation point for capture tools.
	pub focus: Option<Vec2>,
}

impl Default for RockSettings {
	fn default() -> Self {
		let mode = std::env::var("MAYBRAID_ROCKS").unwrap_or_default();
		Self {
			active: true,
			enabled: matches!(mode.as_str(), "on" | "debug" | "1"),
			debug: mode == "debug",
			diagnostics: std::env::var_os("MAYBRAID_ROCK_STATS").is_some(),
			focus: None,
		}
	}
}

pub(crate) const RADIUS: i32 = 4;
pub(crate) const SLOTS: usize = ((RADIUS * 2 + 1) * (RADIUS * 2 + 1)) as usize;

#[derive(Clone, Resource, Default, ExtractResource)]
#[extract_app(RenderApp)]
pub struct RockField {
	pub patches: BTreeMap<Owner, Arc<Patch>>,
	pub(crate) debug: bool,
	pub(crate) diagnostics: bool,
	pub(crate) revision: u64,
}

// Workers hold only the source cells needed for this owner. A busy store or
// missing dependency defers admission. An empty fill set on a loaded cell is dry.
pub(crate) struct Ground(Vec<Arc<Terrain>>);
impl Ground {
	pub(crate) fn generate(&self, world: u32, key: Owner) -> Result<Patch, Pending> {
		let mut patch = Patch::generate(world, key, |p| self.sample(p))?;
		let mut seen = Vec::new();
		for terrain in &self.0 {
			for op in &terrain.modulations {
				if let durham::terrain::ComposedElevationOp::Coast(spine) = op {
					if seen.contains(spine) {
						continue;
					}
					seen.push(*spine);
					// Ordinary crags must not fill the crossing or compete
					// with the primary shoreline silhouette.
					patch.blocks.retain(|b| {
						let v = b.center.xz() - spine.station;
						!(-40.0..=68.0).contains(&v.dot(spine.axis))
							|| v.dot(spine.axis.perp()).abs() > 22.
					});
					crate::shore::dress(&mut patch, world, *spine, |p| self.sample(p))?;
				}
			}
		}
		Ok(patch)
	}
	pub(crate) fn gather(
		storage: &HcsgStorage,
		layout: &TerrainCellLayout,
		cell: Owner,
	) -> Result<Self, Pending> {
		let p = origin(cell);
		let size = layout.cell_size;
		let low = ((p - 10.) / size).floor().as_ivec2();
		let high = ((p + SIDE + 10.) / size).floor().as_ivec2();
		let mut cells = Vec::new();
		for z in low.y..=high.y {
			for x in low.x..=high.x {
				let at = (IVec2::new(x, z).as_vec2() + 0.5) * size;
				let id = Id::from_cell(layout.fine_cell_bounds_containing(at.x, at.y));
				let entry = storage
					.try_entry::<Terrain>(id)
					.map_err(|_| Pending::Busy)?
					.ok_or(Pending::Missing)?;
				cells.push(entry.value);
			}
		}
		Ok(Self(cells))
	}
	pub(crate) fn sample(&self, p: Vec2) -> Samples {
		let terrain = self
			.0
			.iter()
			.find(|t| p.cmpge(t.cell.min.xz()).all() && p.cmplt(t.cell.max.xz()).all())
			.ok_or(Pending::Missing)?;
		let bed = terrain.sdf.terrain().height_at_with_all_modulations(p.x, p.y);
		if !bed.is_finite() {
			return Err(Pending::Missing);
		}
		let water = terrain
			.marazion_fills
			.iter()
			.filter_map(|f| f.wet_y_span_at(p.x, p.y, bed).map(|(_, top)| top))
			.reduce(f32::max)
			.filter(|top| top.is_finite() && *top > bed);
		Ok(Surface { bed, water })
	}
}

#[derive(Default)]
pub(crate) struct Jobs {
	active: BTreeMap<Owner, Task<Result<Patch, Pending>>>,
	session: Option<(u64, u32)>,
	settled: Option<Owner>,
}

pub(crate) fn update(
	settings: Res<RockSettings>,
	mut field: ResMut<RockField>,
	mut jobs: Local<Jobs>,
	viewers: Query<&Transform, With<LodViewer>>,
	storage: Option<Res<HcsgStorage>>,
	demand: Option<Res<HcsgDemand>>,
	layout: Option<Res<TerrainCellLayout>>,
	config: Option<Res<TerrainConfig>>,
) {
	let focus = settings.focus.or_else(|| viewers.iter().next().map(|t| t.translation.xz()));
	let Some(at) = focus.filter(|_| settings.enabled && settings.active) else {
		if jobs.session.is_some() {
			*jobs = Jobs::default();
			field.patches.clear();
			field.revision += 1;
		}
		return;
	};
	let (Some(storage), Some(layout), Some(config), Some(demand)) =
		(storage, layout, config, demand)
	else {
		return;
	};
	let Ok(epoch) = demand.try_epoch() else { return };
	let world = config.seed;
	let center = owner(at);
	if jobs.session != Some((epoch, world)) {
		*jobs = Jobs { session: Some((epoch, world)), ..default() };
		field.patches.clear();
		field.revision += 1;
	}
	if field.debug != settings.debug || field.diagnostics != settings.diagnostics {
		field.debug = settings.debug;
		field.diagnostics = settings.diagnostics;
		field.revision += 1;
	}
	if jobs.settled == Some(center) {
		return;
	}
	jobs.settled = None;
	let mut changed = false;
	let in_range = |&(x, z): &Owner| (x - center.0).abs().max((z - center.1).abs()) <= RADIUS;
	if field.patches.keys().any(|k| !in_range(k)) {
		field.patches.retain(|k, _| in_range(k));
		changed = true;
	}
	jobs.active.retain(|k, task| {
		if !in_range(k) {
			return false;
		}
		if let Some(result) = block_on(poll_once(task)) {
			if let Ok(patch) = result {
				changed = true;
				field.patches.insert(*k, Arc::new(patch));
			}
			return false;
		}
		true
	});
	if changed {
		field.revision += 1;
	}
	if field.patches.len() == SLOTS {
		jobs.settled = Some(center);
		return;
	}
	// Admit inside out, without tying lifetime to camera orientation.
	for radius in 0..=RADIUS {
		for z in -radius..=radius {
			for x in -radius..=radius {
				if jobs.active.len() >= 4 {
					return;
				}
				if x.abs().max(z.abs()) != radius {
					continue;
				}
				let key = (center.0 + x, center.1 + z);
				if field.patches.contains_key(&key) || jobs.active.contains_key(&key) {
					continue;
				}
				let Ok(ground) = Ground::gather(&storage, &layout, key) else { continue };
				jobs.active.insert(
					key,
					AsyncComputeTaskPool::get().spawn(async move { ground.generate(world, key) }),
				);
			}
		}
	}
}
