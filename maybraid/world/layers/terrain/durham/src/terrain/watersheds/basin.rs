//! Regional drainage HCSG: proposals → bounded owning complex → feature slots.
//!
//! Features publish complete correction and grading support. Consumers never
//! enlarge their queries, and planners never depend on fine terrain or siblings.

mod history;
mod index;
mod shore;
#[cfg(test)]
mod tests;

use crate::terrain::cell::{derived_universal_scheme, CellTiling};
use crate::terrain::regional::RegionalTerrain;
use crate::terrain::stamps::shared::{bounds2, OffsetControllerGrid};
use crate::terrain::watersheds::basin::shore::Shore;
use crate::terrain::watersheds::WatershedConfigs;
use bevy::prelude::*;
use bevy::shape::{Aabb3d, IntersectsVolume};
use lod::gen::{Bytes, Id, OriginalId};
use lod::hcsg::{self, GenerationContext};
use procedural_common::Bounds2;
use terrain_stamps::{StampModulation, StampSet};
use terrain_watersheds::{
	nodes_from_polyline, BasinFeature, BasinFeatureKind, BasinPlan, Ellipse, HydroElevation,
	HydroFootprint, HydroNode, HydroPrimitive, RadialBowl, ResidualBackfill,
};

#[derive(Debug, Clone, Resource)]
pub struct BasinLayout {
	pub grid: OffsetControllerGrid,
}
#[derive(Debug, Clone, Resource)]
pub struct DrainageLayout {
	config: terrain_watersheds::BasinPlanningConfig,
	seed: u32,
}

derived_universal_scheme!(BasinLayout, |cx| cx
	.get_or_generate::<WatershedConfigs>(Id::Universal)
	.map(|c| BasinLayout {
		grid: OffsetControllerGrid::new(c.basin.allocation_size(), Vec2::ZERO)
	}));
derived_universal_scheme!(DrainageLayout, |cx| cx
	.get_or_generate::<WatershedConfigs>(Id::Universal)
	.map(|c| DrainageLayout { config: c.basin.clone(), seed: c.seed }));

impl CellTiling for BasinLayout {
	fn cell_ids(&self, region: Aabb3d) -> Vec<OriginalId> {
		self.grid.cell_ids(region)
	}
}
impl DrainageLayout {
	/// Return the same owner from every constituent cell, independently of
	/// the size and discovery order of a streaming or diagnostic query.
	pub fn owner(
		config: &terrain_watersheds::BasinPlanningConfig,
		seed: u32,
		position: Vec2,
	) -> Aabb3d {
		let bounds = config.owner(seed, position);
		let size = bounds.max.x - bounds.min.x;
		OffsetControllerGrid::new(size, bounds.min).cell_bounds(0, 0)
	}
}
impl CellTiling for DrainageLayout {
	fn cell_ids(&self, region: Aabb3d) -> Vec<OriginalId> {
		let mut ids: Vec<_> = OffsetControllerGrid::new(self.config.complex_size(), Vec2::ZERO)
			.cell_ids(region)
			.into_iter()
			.filter_map(|id| id.0.origin_cell_bounds())
			.map(|cell| {
				OriginalId(Id::from_cell(Self::owner(
					&self.config,
					self.seed,
					bounds2(cell).center(),
				)))
			})
			.collect();
		ids.sort();
		ids.dedup();
		ids
	}
}

#[derive(Debug, Clone, Component)]
pub struct BasinCell {
	pub cell: Aabb3d,
	pub plan: BasinPlan,
}

impl hcsg::GenerationScheme for BasinCell {
	lod::hcsg_index_scale!(crate::terrain::index::DURHAM_INDEX_SCALE);
	fn original_ids_for(cx: &mut GenerationContext, region: Aabb3d) -> Vec<OriginalId> {
		BasinLayout::origin_ids_in(cx, region)
	}
	fn build_with_id(cx: &mut GenerationContext, id: Id) -> Option<(Self, Aabb3d)> {
		let cell = id.origin_cell_bounds()?;
		let config = cx.get_or_generate::<WatershedConfigs>(Id::Universal)?;
		if !config.basin.enabled {
			return Some((Self { cell, plan: BasinPlan::empty(bounds2(cell), config.seed) }, cell));
		}
		let regions = RegionalTerrain::gather(cx, cell)?;
		if cx.is_stale() {
			return None;
		}
		let plan = BasinPlan::propose(bounds2(cell), config.seed, &config.basin, |p| {
			regions.height_at(p.x, p.y)
		});
		Some((Self { cell, plan }, cell))
	}
}

#[derive(Debug, Clone, Component)]
pub struct DrainageComplexCell {
	index: index::FeatureIndex,
	pub cell: Aabb3d,
	pub plan: BasinPlan,
}

impl DrainageComplexCell {
	/// Pure coarse diagnostic entry point using precisely the worker's seeds,
	/// aligned proposal allocations and resolution algorithm.
	pub fn build_plan(
		cell: Aabb3d,
		seed: u32,
		config: &terrain_watersheds::BasinPlanningConfig,
		height: impl Fn(Vec2) -> f32,
	) -> BasinPlan {
		let grid = OffsetControllerGrid::new(config.allocation_size(), Vec2::ZERO);
		let bounds = bounds2(cell);
		let proposals: Vec<_> = grid
			.cell_ids(cell)
			.into_iter()
			.filter_map(|id| id.0.origin_cell_bounds())
			.map(bounds2)
			.filter(|b| bounds.contains(b.min) && bounds.contains(b.max))
			.map(|b| BasinPlan::propose(b, seed, config, &height))
			.collect();
		BasinPlan::resolve(bounds, seed, &proposals, config, height)
	}
}

impl hcsg::GenerationScheme for DrainageComplexCell {
	lod::hcsg_index_scale!(crate::terrain::index::DURHAM_INDEX_SCALE);
	fn original_ids_for(cx: &mut GenerationContext, region: Aabb3d) -> Vec<OriginalId> {
		DrainageLayout::origin_ids_in(cx, region)
	}
	fn build_with_id(cx: &mut GenerationContext, id: Id) -> Option<(Self, Aabb3d)> {
		let cell = id.origin_cell_bounds()?;
		let config = cx.get_or_generate::<WatershedConfigs>(Id::Universal)?;
		if !config.basin.enabled {
			return Some((
				Self {
					cell,
					index: Default::default(),
					plan: BasinPlan::empty(bounds2(cell), config.seed),
				},
				cell,
			));
		}
		let proposals = cx.get_or_generate_all_in::<BasinCell>(cell)?;
		let regions = RegionalTerrain::gather(cx, cell)?;
		if cx.is_stale() {
			return None;
		}
		let owned: Vec<_> = proposals
			.iter()
			.filter(|p| {
				let b = bounds2(p.cell);
				bounds2(cell).contains(b.min) && bounds2(cell).contains(b.max)
			})
			.map(|p| p.plan.clone())
			.collect();
		let plan = BasinPlan::resolve(bounds2(cell), config.seed, &owned, &config.basin, |p| {
			regions.height_at(p.x, p.y)
		});
		if cx.is_stale() || !plan.is_valid() {
			return None;
		}
		let index = index::FeatureIndex::build(&plan);
		Some((Self { cell, plan, index }, cell))
	}
}

/// One logical lake or river section. `body_key` names authored geography;
/// node hydraulic keys additionally connect river mouths to their lake.
#[derive(Debug, Clone, Component)]
pub struct BasinFeatureCell {
	pub cell: Aabb3d,
	pub stamps: StampSet,
	pub nodes: Vec<HydroNode>,
	pub falls: Vec<terrain_watersheds::basin::falls::Waterfall>,
	pub body_key: u64,
	pub slot: u32,
	pub kind: BasinFeatureKind,
}

impl BasinFeatureCell {
	/// Reversible 32-byte identity: complete owner origin bounds, slot, tag.
	pub fn id_for(owner: Aabb3d, slot: u32) -> Id {
		let mut bytes = [0u8; 32];
		for (i, value) in
			[owner.min.x, owner.min.y, owner.min.z, owner.max.x, owner.max.y, owner.max.z]
				.into_iter()
				.enumerate()
		{
			bytes[i * 4..i * 4 + 4].copy_from_slice(&value.to_le_bytes());
		}
		bytes[24..28].copy_from_slice(&slot.to_le_bytes());
		bytes[28..32].copy_from_slice(b"BSN1");
		Id::Bytes(Bytes(bytes))
	}

	pub fn owner_and_slot(id: Id) -> Option<(Id, u32)> {
		let Id::Bytes(Bytes(bytes)) = id else {
			return None;
		};
		if &bytes[28..32] != b"BSN1" {
			return None;
		}
		let mut values = [0.0; 6];
		for (i, v) in values.iter_mut().enumerate() {
			*v = f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().ok()?);
		}
		let cell = Aabb3d::from_min_max(
			Vec3::new(values[0], values[1], values[2]),
			Vec3::new(values[3], values[4], values[5]),
		);
		Some((Id::from_cell(cell), u32::from_le_bytes(bytes[24..28].try_into().ok()?)))
	}

	pub fn effect_cell(owner: Aabb3d, bounds: Bounds2) -> Aabb3d {
		Aabb3d::from_min_max(
			Vec3::new(bounds.min.x, owner.min.y, bounds.min.y),
			Vec3::new(bounds.max.x, owner.max.y, bounds.max.y),
		)
	}

	fn lake_nodes(
		plan: &BasinPlan,
		feature: &BasinFeature,
		stamps: &mut StampSet,
	) -> Vec<HydroNode> {
		let hydraulic_body = plan.hydraulic_body_key();
		let mut nodes = Vec::new();
		let Shore { mut params, backfill: shore } = Shore::lake(plan.seed, feature.body_key);
		if let Some(grade) = &feature.lake_grade {
			stamps.modulations.push(
				StampModulation::LandformEnvelope(grade.modulation(&plan.points))
					.bind_to_cell(feature.max_effect_bounds),
			);
			// Compile each immutable bathymetry operator once, never per sample.
			for bed in &grade.bed_features {
				stamps.modulations.push(
					StampModulation::PolylineGrading(bed.modulation())
						.bind_to_cell(feature.max_effect_bounds),
				);
			}
		}
		// Halfway out from the center a cosine bowl has half its nominal
		// depth. Carve enough room for the planned trough there. Residual
		// backfill then restores the surveyed bed, including the dry ridges.
		let carve_depth = feature.lake_grade.as_ref().map_or(0.0, |grade| {
			let deepest = grade
				.bed_features
				.iter()
				.map(|bed| bed.water_level - bed.level)
				.fold(0.0_f32, f32::max);
			deepest * 2.0
		});
		let retained = feature.lake_grade.as_ref().map(|_| {
			ResidualBackfill::ellipse(
				feature.max_effect_bounds.center(),
				(feature.max_effect_bounds.max - feature.max_effect_bounds.min) * 2.0,
				1.0,
			)
		});
		for point in plan.points.iter().filter(|p| feature.point_keys.contains(&p.key)) {
			let node = HydroNode::new(
				HydroPrimitive {
					footprint: HydroFootprint::Ellipse(Ellipse {
						center: point.position,
						radii: point.radii,
						rotation: point.rotation,
					}),
					elevation: HydroElevation::Radial(RadialBowl {
						surface: point.surface,
						center_depth: point.depth.max(carve_depth),
					}),
					influence_pad: 0.0,
				},
				params.clone(),
				0.0,
			)
			.with_body_key(hydraulic_body)
			.with_backfill(shore.clone());
			let node = if let Some(mask) = &retained {
				// Retain the whole graded relief; high terrain remains dry without
				// an island shape or a bowl-shaped shoreline baked into the recipe.
				node.with_residual(mask.clone())
			} else {
				node
			};
			nodes.push(node);
		}
		// Shore warp belongs to the bowls. A warped neck could miss its centerline.
		params.boundary_noise = None;
		// The survey guarantees each arm overlaps the central bowl. Protect
		// one flat connection per arm, without adding any downstream flow.
		if let Some(grade) = &feature.lake_grade {
			const NECK_HALF_WIDTH: f32 = 140.0;
			const NECK_DEPTH: f32 = 12.0;
			const NECK_CLEARANCE: f32 = 6.0;
			for point in plan
				.points
				.iter()
				.filter(|p| feature.point_keys.contains(&p.key) && p.position != grade.center)
			{
				let neck = nodes_from_polyline(
					&[grade.center, point.position],
					&[point.surface; 2],
					NECK_HALF_WIDTH,
					NECK_DEPTH,
					&params,
					0.0,
					None,
				);
				nodes.extend(neck.into_iter().map(|node| {
					node.with_body_key(hydraulic_body).with_reserved_clearance(NECK_CLEARANCE)
				}));
			}
		}
		if let Some(grade) = &feature.lake_grade {
			for child in &grade.catchments {
				nodes.extend(Shore::island_nodes(child, hydraulic_body));
			}
		}
		nodes
	}

	/// Same pure realization used by the HCSG worker and coarse capture tools.
	/// No leaf inbounds filter: invalid support rejects the entire feature.
	pub fn realize(owner: Aabb3d, plan: &BasinPlan, feature: &BasinFeature) -> Option<Self> {
		let cell = Self::effect_cell(owner, feature.max_effect_bounds);
		let mut stamps = StampSet::empty();
		let mut falls = Vec::new();
		if let Some(grade) = &feature.lake_grade {
			falls.extend(grade.catchments.iter().flat_map(|child| child.falls.iter().cloned()));
		}
		stamps.semantics = stamps
			.semantics
			.with_tag("regional_drainage")
			.with_drainage_id(feature.body_key as u32);
		let mut nodes = if feature.kind == BasinFeatureKind::Lake {
			Self::lake_nodes(plan, feature, &mut stamps)
		} else {
			Vec::new()
		};
		for reach in plan.reaches.iter().filter(|r| feature.reach_keys.contains(&r.key)) {
			let grading = reach.valley_grading();
			stamps.modulations.push(
				StampModulation::PolylineGrading(grading).bind_to_cell(feature.max_effect_bounds),
			);
			stamps.spine.extend_from_slice(&reach.path);
			for site in plan.falls.iter().filter(|f| f.reach_key == reach.key) {
				stamps.modulations.push(site.stamp().bind_to_cell(feature.max_effect_bounds));
				falls.push(site.clone());
			}
			history::RiverHistory::append(plan, feature, reach, &mut stamps, &mut nodes);
			if feature.kind != BasinFeatureKind::DryValley {
				nodes.extend(Shore::river_nodes(plan, reach));
			}
		}
		if nodes.iter().any(|n| !n.inbounds(feature.max_effect_bounds)) {
			return None;
		}
		Some(Self {
			cell,
			stamps,
			nodes,
			falls,
			body_key: feature.body_key,
			slot: feature.slot,
			kind: feature.kind,
		})
	}
}

impl hcsg::GenerationScheme for BasinFeatureCell {
	lod::hcsg_index_scale!(crate::terrain::index::DURHAM_INDEX_SCALE);
	fn original_ids_for(cx: &mut GenerationContext, region: Aabb3d) -> Vec<OriginalId> {
		let mut ids: Vec<_> = cx
			.get_or_generate_in::<DrainageComplexCell>(region)
			.iter()
			.flat_map(|owner| {
				owner
					.index
					.candidates(&owner.plan, bounds2(region))
					.into_iter()
					.map(|i| &owner.plan.features[i])
					.filter(|f| {
						Self::effect_cell(owner.cell, f.max_effect_bounds).intersects(&region)
					})
					.map(|f| OriginalId(Self::id_for(owner.cell, f.slot)))
			})
			.collect();
		ids.sort();
		ids.dedup();
		ids
	}
	fn build_with_id(cx: &mut GenerationContext, id: Id) -> Option<(Self, Aabb3d)> {
		let (owner_id, slot) = Self::owner_and_slot(id)?;
		let owner = cx.get_or_generate::<DrainageComplexCell>(owner_id)?;
		let feature = owner.plan.features.iter().find(|f| f.slot == slot)?;
		let value = Self::realize(owner.cell, &owner.plan, feature)?;
		let bounds = value.cell;
		Some((value, bounds))
	}
}
