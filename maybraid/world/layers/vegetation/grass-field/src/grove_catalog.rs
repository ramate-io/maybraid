//! One CPU catalog of grass groves. Prepare uploads only admitted blade ranges.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bevy::math::Vec3;
use bevy::prelude::*;
use vegetation_shaders::wesl::{BladeDescriptor, GrassPatchHeader, BLADE_DESCRIPTOR_STRIDE};

use crate::catalog::{
	CatalogApply, CatalogOpQueue, GroveCatalogOp, GroveEncodeStats, GroveId, RangeArena, RangeSpan,
};
use crate::field::GrassField;
use crate::grove_record::VisibleGrove;

#[derive(Clone, Debug)]
pub enum GrassCatalogOp {
	Admit { id: GroveId, field: Arc<GrassField>, truncated_plants: u32 },
	Retire { id: GroveId },
}

pub type GrassCatalogOps = CatalogOpQueue<GrassCatalogOp>;

impl GroveCatalogOp for GrassCatalogOp {
	fn grove_id(&self) -> GroveId {
		match *self {
			Self::Admit { id, .. } | Self::Retire { id } => id,
		}
	}

	fn is_retire(&self) -> bool {
		matches!(self, Self::Retire { .. })
	}
}

/// Grove-local blades plus the catalog arena offset. CPU select walks these.
#[derive(Clone, Copy, Debug)]
pub struct GroveSource<'a> {
	pub blades: &'a [BladeDescriptor],
	pub blade_off: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct CatalogUpload {
	pub id: GroveId,
	pub blades: RangeSpan,
	pub patch_slot: u32,
}

#[derive(Clone, Debug)]
struct LiveGrove {
	slot: u32,
	blades: RangeSpan,
	content_gen: u64,
	field: Arc<GrassField>,
}

impl LiveGrove {
	fn source(&self) -> GroveSource<'_> {
		GroveSource { blades: &self.field.blades, blade_off: self.blades.offset }
	}

	fn blade_bytes(&self) -> Vec<u8> {
		self.field
			.blades
			.iter()
			.copied()
			.flat_map(BladeDescriptor::to_std430_bytes)
			.collect()
	}
}

#[derive(Resource, Clone, Debug)]
pub struct GrassGroveCatalog {
	backend: Option<crate::GrassGpuReadiness>,
	capacity_rejections: HashSet<GroveId>,
	pub patches: Vec<GrassPatchHeader>,
	live: HashMap<GroveId, LiveGrove>,
	blades_arena: RangeArena,
	free_slots: Vec<u32>,
	consume_ops: bool,
	pub generation: u64,
	pub last_write_bytes: u64,
	pub last_writes: u32,
	pub truncated_plants: u32,
	pub clones: u32,
	pub pending: Vec<GrassCatalogOp>,
	pub last_uploads: Vec<CatalogUpload>,
	pub grove_residency: bool,
}

impl Default for GrassGroveCatalog {
	fn default() -> Self {
		Self::with_descriptors()
	}
}

impl GrassGroveCatalog {
	fn empty(consume_ops: bool) -> Self {
		Self {
			backend: None,
			capacity_rejections: HashSet::new(),
			patches: Vec::new(),
			live: HashMap::new(),
			blades_arena: RangeArena::with_cap(8_192),
			free_slots: Vec::new(),
			consume_ops,
			generation: 0,
			last_write_bytes: 0,
			last_writes: 0,
			truncated_plants: 0,
			clones: 0,
			pending: Vec::new(),
			last_uploads: Vec::new(),
			grove_residency: false,
		}
	}

	pub fn with_descriptors() -> Self {
		Self::empty(false)
	}

	pub fn render() -> Self {
		Self::empty(true)
	}

	pub(crate) fn set_backend(&mut self, backend: crate::GrassGpuReadiness) {
		self.backend = Some(backend);
	}

	pub(crate) fn render_with_backend(backend: crate::GrassGpuReadiness) -> Self {
		let mut catalog = Self::render();
		catalog.set_backend(backend);
		catalog
	}

	pub fn is_empty(&self) -> bool {
		self.live.is_empty()
	}

	pub fn live_grove_count(&self) -> usize {
		self.live.len()
	}

	/// Deferred owners have no live entry to retire, but can have a rejection marker.
	pub(crate) fn cancel_pending(&mut self, retired: &HashSet<GroveId>) {
		self.pending.retain(|op| op.is_retire() || !retired.contains(&op.grove_id()));
		for id in retired {
			self.capacity_rejections.remove(id);
		}
	}

	pub fn contains(&self, id: GroveId) -> bool {
		self.live.contains_key(&id)
	}

	pub fn source(&self, id: GroveId) -> Option<&Arc<GrassField>> {
		self.live.get(&id).map(|live| &live.field)
	}

	pub fn sources(&self) -> impl Iterator<Item = GroveSource<'_>> + '_ {
		self.live.values().map(LiveGrove::source)
	}

	pub fn live_patches(&self) -> impl Iterator<Item = (GroveId, GrassPatchHeader)> + '_ {
		self.live.iter().filter_map(|(&id, live)| {
			self.patches.get(live.slot as usize).copied().map(|header| (id, header))
		})
	}

	pub fn stamp_content_gen(&self, groves: &mut [VisibleGrove]) {
		for grove in groves {
			if let Some(live) = self.live.get(&grove.id) {
				grove.content_gen = live.content_gen;
			}
		}
	}

	pub fn active_bounds(&self) -> Option<(Vec3, Vec3)> {
		let mut min = Vec3::splat(f32::MAX);
		let mut max = Vec3::splat(f32::MIN);
		let mut any = false;
		for header in self.patches.iter().filter(|header| header.is_active()) {
			min = min.min(header.aabb_min);
			max = max.max(header.aabb_max);
			any = true;
		}
		any.then_some((min, max))
	}

	pub fn resident_blades(&self) -> usize {
		self.live.values().map(|live| live.blades.count as usize).sum()
	}

	pub fn blade_slots(&self) -> usize {
		self.live
			.values()
			.map(|live| live.blades.offset as usize + live.blades.count as usize)
			.max()
			.unwrap_or(0)
			.max(self.blades_arena.used as usize)
	}

	pub fn encode_plan() -> GroveEncodeStats {
		GroveEncodeStats::grass_kind()
	}

	pub(crate) fn has_populations(&self) -> bool {
		self.live.values().any(|live| !live.field.populations.is_empty())
	}

	pub(crate) fn upload_field(&self, upload: &CatalogUpload) -> Option<&GrassField> {
		let live = self.live.get(&upload.id)?;
		(live.blades == upload.blades && live.slot == upload.patch_slot).then_some(&live.field)
	}

	pub fn encode_blades(&self, upload: &CatalogUpload) -> Vec<u8> {
		match self.live.get(&upload.id) {
			Some(live) if live.blades == upload.blades => live.blade_bytes(),
			_ => {
				// Retire and replace can land in the same batch, including
				// before the first upload. Clear holes inside the final arena
				// only. A retired tail may never have had GPU storage.
				let remaining = self.blade_slots().saturating_sub(upload.blades.offset as usize);
				(0..remaining.min(upload.blades.count as usize))
					.flat_map(|_| inactive_blade().to_std430_bytes())
					.collect()
			}
		}
	}

	pub fn apply(
		&mut self,
		ops: impl IntoIterator<Item = GrassCatalogOp>,
		budget: usize,
	) -> CatalogApply<GrassCatalogOp> {
		self.last_write_bytes = 0;
		self.last_writes = 0;
		self.last_uploads.clear();
		let mut applied = Vec::new();
		let mut leftover: Vec<GrassCatalogOp> = Vec::new();
		let mut admits = 0;
		for mut op in ops {
			match &mut op {
				GrassCatalogOp::Retire { id } => {
					self.retire(*id);
					leftover.retain(|pending| pending.grove_id() != *id);
				}
				GrassCatalogOp::Admit { id, field, truncated_plants } => {
					if admits >= budget {
						leftover.push(op);
						continue;
					}
					if !self.reserve_field(field) {
						if self
							.backend
							.as_ref()
							.is_some_and(|backend| backend.supports_submission())
							&& self.capacity_rejections.insert(*id)
						{
							warn!(?id, sites = field.slot_count(), "grass aggregate device capacity exceeded; admission deferred before upload");
						}
						leftover.push(op);
						continue;
					}
					self.capacity_rejections.remove(id);
					self.admit(*id, Arc::clone(field), *truncated_plants);
					admits += 1;
				}
			}
			applied.push(op);
		}
		CatalogApply { applied, leftover }
	}

	fn reserve_field(&self, field: &mut Arc<GrassField>) -> bool {
		if let Some(backend) = &self.backend {
			if self.blades_arena.used > 0 {
				return false;
			}
			if let Some(lease) = &field.gpu_reservation {
				return backend.owns(lease, field.slot_count());
			}
			let Some(lease) = backend.reserve(field.slot_count()) else {
				return false;
			};
			Arc::make_mut(field).gpu_reservation = Some(lease);
			return true;
		}
		// A headless catalog must not overlap independent reserved/unreserved arenas.
		let reserved = field.gpu_reservation.is_some();
		self.live.values().all(|live| live.field.gpu_reservation.is_some() == reserved)
			&& field
				.gpu_reservation
				.as_ref()
				.is_none_or(|lease| lease.span.count as usize == field.slot_count())
	}

	fn admit(&mut self, id: GroveId, field: Arc<GrassField>, truncated_plants: u32) {
		self.retire(id);
		self.truncated_plants = self.truncated_plants.saturating_add(truncated_plants);
		self.grove_residency |= field.grove_residency;
		let span = field
			.gpu_reservation
			.as_ref()
			.map(|lease| lease.span)
			.unwrap_or_else(|| self.blades_arena.alloc(field.slot_count() as u32));
		let slot = self.alloc_slot();
		let (aabb_min, aabb_max) = if field.bounds.is_empty() {
			(Vec3::ZERO, Vec3::ZERO)
		} else {
			(field.bounds.min, field.bounds.max)
		};
		let seed = field.patches.first().map(|patch| patch.seed).unwrap_or(0);
		self.patches[slot as usize] = GrassPatchHeader {
			aabb_min,
			blade_offset: span.offset,
			aabb_max,
			blade_count: span.count,
			seed,
			coverage: 1.0,
			species: 0,
			flags: if span.count == 0 { 0 } else { GrassPatchHeader::FLAG_ACTIVE },
		};
		if field.populations.iter().any(|(_, pop)| pop.has_tall_beds()) {
			self.patches[slot as usize].flags |= GrassPatchHeader::FLAG_TALL_BEDS;
		}
		self.generation = self.generation.wrapping_add(1);
		self.last_writes += 1;
		self.last_write_bytes += field.blades.len() as u64 * BLADE_DESCRIPTOR_STRIDE
			+ field.populations.len() as u64 * crate::population::TILE_BYTES as u64
			+ 48;
		if self.consume_ops {
			self.last_uploads.push(CatalogUpload { id, blades: span, patch_slot: slot });
		}
		self.live
			.insert(id, LiveGrove { slot, blades: span, content_gen: self.generation, field });
	}

	fn retire(&mut self, id: GroveId) {
		self.capacity_rejections.remove(&id);
		let Some(live) = self.live.remove(&id) else {
			return;
		};
		if let Some(header) = self.patches.get_mut(live.slot as usize) {
			header.flags = 0;
		}
		if self.consume_ops && !self.live.values().any(|other| other.blades == live.blades) {
			self.last_uploads.push(CatalogUpload {
				id,
				blades: live.blades,
				patch_slot: live.slot,
			});
		}
		self.last_write_bytes += live.blades.byte_len(BLADE_DESCRIPTOR_STRIDE).max(16);
		if live.field.gpu_reservation.is_none() {
			self.blades_arena.free(live.blades);
		}
		self.free_slots.push(live.slot);
		self.last_writes += 1;
		self.generation = self.generation.wrapping_add(1);
		if self.live.is_empty() {
			self.grove_residency = false;
		}
	}

	fn alloc_slot(&mut self) -> u32 {
		if let Some(slot) = self.free_slots.pop() {
			slot
		} else {
			let slot = self.patches.len() as u32;
			self.patches.push(GrassPatchHeader {
				aabb_min: Vec3::ZERO,
				blade_offset: 0,
				aabb_max: Vec3::ZERO,
				blade_count: 0,
				seed: 0,
				coverage: 0.0,
				species: 0,
				flags: 0,
			});
			slot
		}
	}
}

fn inactive_blade() -> BladeDescriptor {
	BladeDescriptor {
		root: Vec3::ZERO,
		height_m: 0.0,
		normal: Vec3::Y,
		width_m: 0.0,
		facing: Vec3::X,
		plant_id: 0,
		shape: Vec4::ZERO,
		palette: Vec4::ZERO,
	}
}

#[cfg(test)]
mod tests {
	#[test]
	fn native_same_batch_retirement_never_writes_past_live_storage() {
		let backend = crate::GrassGpuReadiness::default();
		backend.configure(4096, 4096, crate::GrassGpuMode::GpuDriven);
		let mut catalog = GrassGroveCatalog::render_with_backend(backend);
		let make = |count| {
			let patch = crate::GrassPatch::isolated_clump(1, Vec3::ZERO, count);
			GrassCatalogOp::Admit {
				id: GroveId(1),
				field: Arc::new(GrassField::rebuild(
					[&patch],
					&crate::GrassFieldSettings::default(),
				)),
				truncated_plants: 0,
			}
		};
		catalog.apply([make(4), GrassCatalogOp::Retire { id: GroveId(1) }], 16);
		assert_eq!(catalog.blade_slots(), 0);
		assert!(catalog.last_uploads.iter().all(|u| catalog.encode_blades(u).is_empty()));
		catalog.apply([make(4), make(12)], 16);
		assert_eq!(catalog.resident_blades(), 12);
		for u in &catalog.last_uploads {
			let bytes = catalog.encode_blades(u);
			assert!(bytes.len() as u64 <= u.blades.byte_len(BLADE_DESCRIPTOR_STRIDE));
		}
	}

	#[test]
	fn native_aggregate_rejection_never_reaches_render_and_retirement_releases_lease(
	) -> anyhow::Result<()> {
		let backend = crate::GrassGpuReadiness::default();
		backend.configure(640, 640, crate::GrassGpuMode::GpuDriven);
		let mut main = GrassGroveCatalog::with_descriptors();
		main.set_backend(backend.clone());
		let mut render = GrassGroveCatalog::render_with_backend(backend.clone());
		let patch = crate::GrassPatch::from_height_sites(7, [(Vec3::ZERO, 0.5); 4]);
		let field = Arc::new(GrassField::rebuild([&patch], &crate::GrassFieldSettings::default()));
		let ops = (1..=3).map(|id| GrassCatalogOp::Admit {
			id: GroveId(id),
			field: Arc::clone(&field),
			truncated_plants: 0,
		});
		let result = main.apply(ops, 16);
		assert_eq!(result.applied.len(), 2);
		assert_eq!(result.leftover.len(), 1);
		assert_eq!(main.blade_slots(), 8);
		let replay = render.apply(result.applied, 16);
		assert_eq!(render.blade_slots(), 8);
		drop(replay);
		let retired = main.apply([GrassCatalogOp::Retire { id: GroveId(1) }], 16);
		assert!(backend.reserve(1).is_none(), "render still owns the retired address");
		let replay = render.apply(retired.applied, 16);
		drop(replay);
		let retried = main.apply(result.leftover, 16);
		assert!(retried.leftover.is_empty());
		assert_eq!(
			main.live
				.get(&GroveId(3))
				.ok_or_else(|| anyhow::anyhow!("replacement missing"))?
				.blades
				.offset,
			0
		);
		assert_eq!(
			main.live
				.get(&GroveId(2))
				.ok_or_else(|| anyhow::anyhow!("neighbor missing"))?
				.blades
				.offset,
			4
		);
		Ok(())
	}

	use super::*;
	use crate::catalog::ADMISSION_BUDGET;
	use crate::field::GrassFieldSettings;
	use crate::patch::GrassPatch;

	fn grown(origin: Vec3) -> Arc<GrassField> {
		let patch = GrassPatch::isolated_clump(1, origin, 8).with_grove_residency();
		Arc::new(GrassField::rebuild([&patch], &GrassFieldSettings::default()))
	}

	#[test]
	fn idle_frame_writes_nothing() {
		let mut catalog = GrassGroveCatalog::default();
		let leftover = catalog.apply([], ADMISSION_BUDGET).leftover;
		assert!(leftover.is_empty());
		assert_eq!(catalog.last_writes, 0);
		assert_eq!(catalog.clones, 0);
	}

	#[test]
	fn admit_one_grove_writes_only_that_range() {
		let mut catalog = GrassGroveCatalog::default();
		let field = grown(Vec3::ZERO);
		let bytes = field.blades.len() as u64 * BLADE_DESCRIPTOR_STRIDE;
		catalog.apply(
			[GrassCatalogOp::Admit { id: GroveId(1), field, truncated_plants: 0 }],
			ADMISSION_BUDGET,
		);
		assert_eq!(catalog.live_grove_count(), 1);
		assert_eq!(catalog.last_writes, 1);
		assert!(catalog.last_write_bytes >= bytes);
		assert!(catalog.grove_residency);
	}

	#[test]
	fn retire_does_not_rebuild() {
		let mut catalog = GrassGroveCatalog::render();
		catalog.apply(
			[GrassCatalogOp::Admit {
				id: GroveId(7),
				field: grown(Vec3::ZERO),
				truncated_plants: 0,
			}],
			ADMISSION_BUDGET,
		);
		catalog.apply([GrassCatalogOp::Retire { id: GroveId(7) }], ADMISSION_BUDGET);
		assert_eq!(catalog.live_grove_count(), 0);
		assert_eq!(catalog.resident_blades(), 0);
		assert!(catalog.source(GroveId(7)).is_none());
		assert!(!catalog.last_uploads.is_empty());
		assert!(catalog.last_uploads[0].blades.count > 0);
		assert!(!catalog.grove_residency);
	}

	#[test]
	fn encode_plan_matches_for_ten_and_thousand_groves() {
		assert_eq!(
			GrassGroveCatalog::encode_plan().encode_only(),
			GroveEncodeStats::grass_kind().encode_only()
		);
	}

	fn admit(id: u64) -> GrassCatalogOp {
		GrassCatalogOp::Admit {
			id: GroveId(id),
			field: grown(Vec3::new(id as f32, 0.0, 0.0)),
			truncated_plants: 0,
		}
	}

	fn assert_same_live(
		main: &GrassGroveCatalog,
		render: &GrassGroveCatalog,
		ids: impl IntoIterator<Item = u64>,
	) {
		for id in ids {
			assert_eq!(main.contains(GroveId(id)), render.contains(GroveId(id)), "grove {id}");
		}
	}

	#[test]
	fn mixed_batch_applies_retire_after_budgeted_admits() {
		let mut main = GrassGroveCatalog::default();
		main.apply([admit(99)], ADMISSION_BUDGET);
		let mut render = GrassGroveCatalog::default();
		render.apply([admit(99)], ADMISSION_BUDGET);
		assert!(main.contains(GroveId(99)));

		let mut batch: Vec<_> = (1..=ADMISSION_BUDGET as u64).map(admit).collect();
		batch.push(admit(100));
		batch.push(GrassCatalogOp::Retire { id: GroveId(99) });
		let CatalogApply { applied, leftover } = main.apply(batch, ADMISSION_BUDGET);

		assert_eq!(leftover.len(), 1);
		assert_eq!(leftover[0].grove_id(), GroveId(100));
		assert!(!leftover[0].is_retire());
		assert!(applied.iter().any(|op| op.is_retire() && op.grove_id() == GroveId(99)));
		assert!(applied.iter().all(|op| op.grove_id() != GroveId(100)));
		assert_eq!(applied.len(), ADMISSION_BUDGET + 1);
		for id in 1..=ADMISSION_BUDGET as u64 {
			assert!(main.contains(GroveId(id)), "{id}");
		}
		assert!(!main.contains(GroveId(99)));
		assert!(!main.contains(GroveId(100)));

		let CatalogApply { leftover: render_leftover, .. } =
			render.apply(applied, ADMISSION_BUDGET);
		assert!(render_leftover.is_empty());
		assert_same_live(&main, &render, (1..=ADMISSION_BUDGET as u64).chain([99, 100]));
	}

	#[test]
	fn main_world_catalog_keeps_records_not_blades() {
		let mut catalog = GrassGroveCatalog::with_descriptors();
		catalog.apply([admit(1)], ADMISSION_BUDGET);
		assert!(catalog.contains(GroveId(1)));
		assert!(catalog.last_uploads.is_empty());
		assert!(catalog.source(GroveId(1)).is_some());
		assert!(catalog.resident_blades() > 0);
		assert!(catalog.patches.iter().any(|header| header.is_active()));
		assert!(catalog.active_bounds().is_some());
	}

	#[test]
	fn incremental_admit_preserves_earlier_descriptor_bytes() {
		let mut catalog = GrassGroveCatalog::render();
		catalog.apply([admit(1)], ADMISSION_BUDGET);
		let first = Arc::clone(catalog.source(GroveId(1)).expect("first grove"));
		let first_len = first.blades.len() as u32;
		assert!(first_len > 0);
		catalog.apply([admit(2)], ADMISSION_BUDGET);
		let still = catalog.source(GroveId(1)).expect("first grove stays");
		assert!(Arc::ptr_eq(still, &first));
		assert!(catalog.blade_slots() as u32 > first_len);
		assert_eq!(catalog.last_uploads.len(), 1);
		assert_eq!(catalog.last_uploads[0].id, GroveId(2));
		assert!(catalog.last_uploads[0].blades.offset >= first_len);
	}

	#[test]
	fn mixed_batch_cancels_pending_admit_on_retire() {
		let mut main = GrassGroveCatalog::default();
		let mut batch: Vec<_> = (1..=ADMISSION_BUDGET as u64).map(admit).collect();
		batch.push(admit(100));
		batch.push(GrassCatalogOp::Retire { id: GroveId(100) });
		let CatalogApply { applied, leftover } = main.apply(batch, ADMISSION_BUDGET);

		assert!(leftover.is_empty());
		assert!(applied.iter().any(|op| op.is_retire() && op.grove_id() == GroveId(100)));
		assert!(applied
			.iter()
			.all(|op| !(matches!(op, GrassCatalogOp::Admit { id, .. } if *id == GroveId(100)))));
		assert!(!main.contains(GroveId(100)));

		let mut render = GrassGroveCatalog::default();
		let CatalogApply { leftover: render_leftover, .. } =
			render.apply(applied, ADMISSION_BUDGET);
		assert!(render_leftover.is_empty());
		assert_same_live(&main, &render, (1..=ADMISSION_BUDGET as u64).chain([100]));
	}
}
