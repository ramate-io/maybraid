//! Regional drainage HCSG: proposals → bounded owning complex → feature slots.
//!
//! Features publish complete correction and grading support. Consumers never
//! enlarge their queries, and planners never depend on fine terrain or siblings.

mod history;
#[cfg(test)]
mod tests;

use crate::terrain::cell::{derived_universal_scheme, CellTiling};
use crate::terrain::regional::RegionalTerrain;
use crate::terrain::stamps::shared::{bounds2, OffsetControllerGrid};
use crate::terrain::watersheds::WatershedConfigs;
use bevy::prelude::*;
use bevy::shape::{Aabb3d, IntersectsVolume};
use lod::gen::{Bytes, Id, OriginalId};
use lod::hcsg::{self, GenerationContext};
use procedural_common::Bounds2;
use terrain_stamps::{RegionNoise, StampModulation, StampSet};
use terrain_watersheds::{
	nodes_from_polyline, BasinFeature, BasinFeatureKind, BasinPlan, Ellipse, HydroBackfill,
	HydroElevation, HydroFootprint, HydroNode, HydroParams, HydroPrimitive, RadialBowl,
	ResidualBackfill, RimBackfill,
};

#[derive(Debug, Clone, Resource)]
pub struct BasinLayout {
	pub grid: OffsetControllerGrid,
}
#[derive(Debug, Clone, Resource)]
pub struct DrainageLayout {
	pub grid: OffsetControllerGrid,
}

derived_universal_scheme!(BasinLayout, |cx| cx
	.get_or_generate::<WatershedConfigs>(Id::Universal)
	.map(|c| BasinLayout {
		grid: OffsetControllerGrid::new(c.basin.allocation_size(), Vec2::ZERO)
	}));
derived_universal_scheme!(DrainageLayout, |cx| cx
	.get_or_generate::<WatershedConfigs>(Id::Universal)
	.map(|c| DrainageLayout {
		grid: OffsetControllerGrid::new(c.basin.complex_size(), Vec2::ZERO)
	}));

impl CellTiling for BasinLayout {
	fn cell_ids(&self, region: Aabb3d) -> Vec<OriginalId> {
		self.grid.cell_ids(region)
	}
}
impl CellTiling for DrainageLayout {
	fn cell_ids(&self, region: Aabb3d) -> Vec<OriginalId> {
		self.grid.cell_ids(region)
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
			return Some((Self { cell, plan: BasinPlan::empty(bounds2(cell), config.seed) }, cell));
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
		Some((Self { cell, plan }, cell))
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

	/// Same pure realization used by the HCSG worker and coarse capture tools.
	/// No leaf inbounds filter: invalid support rejects the entire feature.
	pub fn realize(owner: Aabb3d, plan: &BasinPlan, feature: &BasinFeature) -> Option<Self> {
		let cell = Self::effect_cell(owner, feature.max_effect_bounds);
		let mut stamps = StampSet::empty();
		let mut falls = Vec::new();
		stamps.semantics = stamps
			.semantics
			.with_tag("regional_drainage")
			.with_drainage_id(feature.body_key as u32);
		let hydraulic_body = BasinPlan::spatial_key(plan.seed ^ 0xBA51_1691, plan.bounds.min);
		let mut nodes = Vec::new();
		let mut params = HydroParams::default();
		params.rim.width = 28.0;
		params.rim.minimum_containment = true;
		params.apron.width = 180.0;
		params.shore_blend = 12.0;
		params.rim_apron_blend = 12.0;
		params.rim_height = RegionNoise::from_seed(plan.seed, 0.012, 1.25);
		let shore = HydroBackfill::ExposedRim(RimBackfill {
			noise: RegionNoise::from_seed(plan.seed ^ 0x5A0E, 0.025, 3.0),
			band: 32.0,
			add_only: true,
		});
		if let Some(grade) = &feature.lake_grade {
			stamps.modulations.push(
				StampModulation::Affine(grade.modulation()).bind_to_cell(feature.max_effect_bounds),
			);
			// Compile each immutable bathymetry operator once, never per sample.
			for bed in &grade.bed_features {
				stamps.modulations.push(
					StampModulation::PolylineGrading(bed.modulation())
						.bind_to_cell(feature.max_effect_bounds),
				);
			}
		}
		let retained = feature.lake_grade.as_ref().map(|_| {
			ResidualBackfill::ellipse(
				feature.max_effect_bounds.center(),
				(feature.max_effect_bounds.max - feature.max_effect_bounds.min) * 2.0,
				1.0,
			)
		});
		for point in plan.points.iter().filter(|p| feature.point_keys.contains(&p.key)) {
			let mut lake_params = params.clone();
			// Incoming terrain determines cliffs, shallows and emergent ridges.
			lake_params.rim.minimum_containment = true;
			lake_params.boundary_noise = Some(RegionNoise::from_seed(plan.seed, 0.004, 22.0));
			let node = HydroNode::new(
				HydroPrimitive {
					footprint: HydroFootprint::Ellipse(Ellipse {
						center: point.position,
						radii: point.radii,
						rotation: point.rotation,
					}),
					elevation: HydroElevation::Radial(RadialBowl {
						surface: point.surface,
						center_depth: point.depth,
					}),
					influence_pad: 0.0,
				},
				lake_params,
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
		// Overlapping bowls can meet in a shallow saddle. Reserve a spanning
		// tree of navigable necks at the one lake level so backfill cannot close
		// a lobe. These are internal standing-water geometry, not flowing reaches.
		let lake_points: Vec<_> =
			plan.points.iter().filter(|p| feature.point_keys.contains(&p.key)).collect();
		if let Some(root) = lake_points.iter().position(|p| p.key.0 & 0xff == 0) {
			let mut connected = vec![root];
			while connected.len() < lake_points.len() {
				let edge = connected
					.iter()
					.flat_map(|&a| (0..lake_points.len()).map(move |b| (a, b)))
					.filter(|(_, b)| !connected.contains(b))
					.min_by(|&(a, b), &(c, d)| {
						lake_points[a]
							.position
							.distance_squared(lake_points[b].position)
							.total_cmp(
								&lake_points[c].position.distance_squared(lake_points[d].position),
							)
							.then((a, b).cmp(&(c, d)))
					});
				let Some((a, b)) = edge else {
					break;
				};
				let a = lake_points[a];
				let end = lake_points[b];
				let mut path = vec![a.position];

				path.push(end.position);
				let levels = vec![a.surface; path.len()];
				for node in nodes_from_polyline(&path, &levels, 140.0, 12.0, &params, 0.0, None) {
					nodes.push(node.with_body_key(hydraulic_body).with_reserved_clearance(6.0));
				}
				connected.push(b);
			}
		}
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
				let junction = |key| {
					(plan.reaches.iter().filter(|r| r.to == key).count().saturating_sub(1) as f32
						* 0.5)
						.min(1.0)
				};
				let confluence = Vec2::new(junction(reach.from), junction(reach.to));
				let mut river_nodes = nodes_from_polyline(
					&reach.path,
					&reach.levels,
					reach.channel_half_width,
					reach.depth,
					&params,
					0.0,
					Some(&shore),
				);
				HydroNode::apply_river_sections(
					&mut river_nodes,
					&reach.path,
					reach.contributing_area,
					confluence,
					plan.seed ^ reach.key as u32,
				);
				HydroNode::apply_river_topology(
					&mut river_nodes,
					reach.key,
					reach.from.0,
					reach.to.0,
				);
				for mut node in river_nodes {
					let axis = match &node.primitive.footprint {
						HydroFootprint::Reach(r) => r.b - r.a,
						_ => Vec2::ZERO,
					};
					node = node
						.with_body_key(hydraulic_body)
						.with_downstream(axis, reach.contributing_area)
						.with_reserved_clearance(3.0);
					nodes.push(node);
				}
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
					.plan
					.features
					.iter()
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
