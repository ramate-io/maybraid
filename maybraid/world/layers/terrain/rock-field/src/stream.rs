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
			enabled: durham::terrain::coast::rocks_enabled(),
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

/// Optional world integration. Snapshot a published cell's development
/// footprints once, then test structural blocks on the patch worker.
pub type RockExclusion = Box<dyn Fn(&Block) -> bool + Send>;

#[derive(Resource)]
pub struct RockExclusions(pub fn(&HcsgStorage, Id) -> Result<Option<RockExclusion>, Pending>);

// Workers hold only the source cells needed for this owner. A busy store or
// missing dependency defers admission. An empty fill set on a loaded cell is dry.
pub(crate) struct Ground {
	cells: Vec<Arc<Terrain>>,
	exclusions: Vec<RockExclusion>,
	sand: f32,
	broad: bool,
}
impl Ground {
	pub(crate) fn generate(&self, world: u32, key: Owner) -> Result<Patch, Pending> {
		let mut patch = Patch::generate(world, key, |p| self.sample(p))?;
		// River detail shares the coast crossing and development exclusions below.
		crate::shore::dress_banks(
			&mut patch,
			world,
			self.cells.iter().flat_map(|t| &t.marazion_fills),
			|p| self.sample(p),
		)?;
		let mut seen = Vec::new();
		for terrain in &self.cells {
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
		// Drop a block together with its GPU chips and collision shape.
		patch
			.blocks
			.retain(|block| !self.exclusions.iter().any(|exclude| exclude(block)));
		if self.sand > 0.0 {
			patch.dunes = Dunes::generate(
				world,
				key,
				self.sand,
				self.broad,
				|p| self.sample(p),
				&self.exclusions,
			)?;
		}
		Ok(patch)
	}
	pub(crate) fn gather(
		storage: &HcsgStorage,
		layout: &TerrainCellLayout,
		world: u32,
		cell: Owner,
		exclusion_source: Option<&RockExclusions>,
		sand_cover: Option<&SandCover>,
	) -> Result<Self, Pending> {
		let p = origin(cell);
		let size = layout.cell_size;
		let center = p + SIDE * 0.5;
		let mut sand = 0.;
		let mut broad = false;
		if let Some(cover) = sand_cover {
			sand = (cover.0)(storage, center)?;
			// Check the surrounding owners before extending into their ground.
			if sand >= 0.95 && dune::ridge_site(world, cell) {
				broad = true;
				'neighbors: for x in -1..=1 {
					for z in -1..=1 {
						let at = center + IVec2::new(x, z).as_vec2() * SIDE;
						if (cover.0)(storage, at)? < 0.90 {
							broad = false;
							break 'neighbors;
						}
					}
				}
			}
		}
		let apron = if broad { dune::RIDGE_APRON } else { 10. };
		let low = ((p - apron) / size).floor().as_ivec2();
		let high = ((p + SIDE + apron) / size).floor().as_ivec2();
		let mut cells = Vec::new();
		let mut exclusions = Vec::new();
		for z in low.y..=high.y {
			for x in low.x..=high.x {
				let at = (IVec2::new(x, z).as_vec2() + 0.5) * size;
				let id = Id::from_cell(layout.fine_cell_bounds_containing(at.x, at.y));
				let entry = storage
					.try_entry::<Terrain>(id)
					.map_err(|_| Pending::Busy)?
					.ok_or(Pending::Missing)?;
				if let Some(source) = exclusion_source {
					if let Some(exclude) = (source.0)(storage, id)? {
						exclusions.push(exclude);
					}
				}
				cells.push(entry.value);
			}
		}
		Ok(Self { cells, exclusions, sand, broad })
	}
	pub(crate) fn sample(&self, p: Vec2) -> Samples {
		let terrain = self
			.cells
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
	exclusions: Option<Res<RockExclusions>>,
	sand: Option<Res<SandCover>>,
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
				if settings.diagnostics {
					for block in &patch.blocks {
						if let Some(level) = block.water_level {
							info!(target: "maybraid.rock_field", owner = ?k, kind = ?block.id.recipe,
        center = ?block.center, level, "shoreline rock admitted");
						}
					}
				}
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
				let Ok(ground) = Ground::gather(
					&storage,
					&layout,
					world,
					key,
					exclusions.as_deref(),
					sand.as_deref(),
				) else {
					continue;
				};
				jobs.active.insert(
					key,
					AsyncComputeTaskPool::get().spawn(async move { ground.generate(world, key) }),
				);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use durham::BaseTerrainNoise;

	#[test]
	fn pending_grades_defer_the_owner_and_reserved_blocks_leave_no_record() -> Result<(), Pending> {
		let storage = HcsgStorage::default();
		let layout = TerrainCellLayout::default();
		let base = BaseTerrainNoise::from_config(&TerrainConfig::new(42));
		let high = ((SIDE + 10.) / layout.cell_size).floor() as i32;
		for z in -1..=high {
			for x in -1..=high {
				let terrain = Terrain::base_cell_for_test(&layout, x, z, base.clone());
				let cell = terrain.cell;
				storage.publish(Id::from_cell(cell), Arc::new(terrain), cell);
			}
		}
		let key = (0, 0);
		let pending = RockExclusions(|_, _| Err(Pending::Missing));
		assert!(matches!(
			Ground::gather(&storage, &layout, 42, key, Some(&pending), None),
			Err(Pending::Missing)
		));
		let free = Ground::gather(&storage, &layout, 42, key, None, None)?;
		let graded = RockExclusions(|_, _| Ok(Some(Box::new(|b| b.center.x < SIDE * 0.5))));
		let protected = Ground::gather(&storage, &layout, 42, key, Some(&graded), None)?;
		let mut kept = 0;
		let mut removed = 0;
		for seed in 0..32 {
			let mut expected = free.generate(seed, key)?;
			let count = expected.blocks.len();
			expected.blocks.retain(|b| b.center.x >= SIDE * 0.5);
			removed += count - expected.blocks.len();
			kept += expected.blocks.len();
			assert_eq!(protected.generate(seed, key)?, expected);
		}
		assert!(kept > 0 && removed > 0);
		Ok(())
	}
}
