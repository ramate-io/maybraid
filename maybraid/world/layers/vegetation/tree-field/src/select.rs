//! CPU selection matching the wood/foliage compute shaders.

use vegetation_grass_field::{GroveVisibleSpan, WorldFrustum};
use vegetation_shaders::wesl::{
	density_rank, lod_bucket, nested_keep, projected_height_px, DrawIndexedIndirect,
	GrassViewUniform, LodThresholds,
};

use crate::catalog::{GroveSource, TreeGroveCatalog};
use crate::field::TreeFieldSettings;
use crate::layout::{
	BranchDescriptor, LeafDescriptor, PlantDescriptor, WoodLod, LEAF_GEOMETRY_BALL,
	LEAF_GEOMETRY_HANGING, LEAF_GEOMETRY_LAYERED_BALL, LEAF_GEOMETRY_PALM_FROND, PARENT_NONE,
	TREE_LOD_COUNT,
};
use crate::template::LeafTemplate;

/// Compacted wood + foliage instance lists plus overflow counts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompactedTreeLists {
	pub wood: [Vec<u32>; TREE_LOD_COUNT],
	pub foliage: [Vec<u32>; TREE_LOD_COUNT],
	pub wood_overflow: [u32; TREE_LOD_COUNT],
	pub foliage_overflow: [u32; TREE_LOD_COUNT],
	pub considered_wood: u32,
	pub considered_foliage: u32,
	pub submitted_wood: u32,
	pub submitted_foliage: u32,
}

impl CompactedTreeLists {
	pub fn wood_count(&self, lod: usize) -> u32 {
		self.wood[lod].len() as u32
	}

	pub fn foliage_count(&self, lod: usize) -> u32 {
		self.foliage[lod].len() as u32
	}

	pub fn triangle_count(&self) -> u32 {
		let mut tris = 0u32;
		for lod in 0..TREE_LOD_COUNT {
			let wood = WoodLod::from_bucket(lod as u32).map(|w| w.index_count() / 3).unwrap_or(0);
			tris += wood * self.wood_count(lod);
			tris += (LeafTemplate::index_count_for(
				WoodLod::from_bucket(lod as u32).unwrap_or(WoodLod::Far),
			) / 3) * self.foliage_count(lod);
		}
		tris
	}

	pub fn submitted(&self) -> u32 {
		self.submitted_wood + self.submitted_foliage
	}

	pub fn wood_indirect_args(&self) -> [DrawIndexedIndirect; TREE_LOD_COUNT] {
		[
			DrawIndexedIndirect::empty(WoodLod::Near.index_count())
				.with_instances(self.wood_count(0)),
			DrawIndexedIndirect::empty(WoodLod::Mid.index_count())
				.with_instances(self.wood_count(1)),
			DrawIndexedIndirect::empty(WoodLod::Far.index_count())
				.with_instances(self.wood_count(2)),
		]
	}

	pub fn foliage_indirect_args(&self) -> [DrawIndexedIndirect; TREE_LOD_COUNT] {
		[WoodLod::Near, WoodLod::Mid, WoodLod::Far].map(|lod| {
			DrawIndexedIndirect::empty(LeafTemplate::index_count_for(lod))
				.with_instances(self.foliage_count(lod.bucket() as usize))
		})
	}
}

/// Mirrors `select_wood.wesl` / `select_foliage.wesl`. Topology-preserving prune.
pub struct TreeSelector {
	pub view: GrassViewUniform,
	pub thresholds: LodThresholds,
	pub capacities: [u32; TREE_LOD_COUNT],
}

pub(crate) fn cluster_culling() -> bool {
	static ENABLED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
		std::env::var("MAYBRAID_TREE_VISIBILITY").as_deref() != Ok("groves")
	});
	*ENABLED
}

impl TreeSelector {
	pub fn from_view(view: GrassViewUniform, settings: &TreeFieldSettings) -> Self {
		Self {
			thresholds: LodThresholds {
				near_m: view.lod_distances.y,
				mid_m: view.lod_distances.z,
				card_m: view.lod_distances.w,
				near_density: view.lod_density.x,
				mid_density: view.lod_density.y,
				card_density: view.lod_density.z,
				min_height_px: view.lod_density.w,
			},
			view,
			capacities: [settings.max_per_lod.max(view.counts.y as u32); TREE_LOD_COUNT],
		}
	}

	pub fn plant_bucket(&self, plant: &PlantDescriptor) -> Option<u32> {
		self.plant_bucket_with_lod(plant, None)
	}

	fn plant_bucket_with_lod(
		&self,
		plant: &PlantDescriptor,
		grove_lod: Option<u32>,
	) -> Option<u32> {
		if !plant.is_active() {
			return None;
		}
		if let Some(lod) = grove_lod {
			return WoodLod::from_bucket(lod).map(|lod| lod.bucket());
		}
		let camera = self.view.world_position.truncate();
		let radius = plant.conservative_extent_m(self.view.wind.w);
		let frustum = WorldFrustum::from_clip(self.view.clip_from_world);
		let center = plant.root + plant.up * (plant.height_m * 0.5);
		let visible = if self.view.resolution.w > 0.5 {
			let clip = self.view.clip_from_world;
			let p = clip * center.extend(1.0);
			let slack = radius * clip.x_axis.truncate().length() + 0.05;
			let w = p.w + slack;
			w > 0.0 && p.x.abs() <= w && p.y.abs() <= w && p.z >= -slack
		} else {
			frustum.contains_sphere(center, radius)
		};
		if !visible {
			return None;
		}
		let distance = camera.distance(plant.root);
		let bucket = lod_bucket(
			distance,
			plant.height_m,
			0.0,
			self.view.render_height_px(),
			self.view.fov_y_radians(),
			self.thresholds,
		);
		WoodLod::from_bucket(bucket).map(|lod| lod.bucket())
	}

	// Mirror the conservatively expanded homogeneous interval in authored_lod.wesl.
	fn outside_camera(&self, center: bevy::math::Vec3, half_size: bevy::math::Vec3) -> bool {
		let clip = self.view.clip_from_world;
		let c = clip * center.extend(1.);
		let extent = half_size + bevy::math::Vec3::splat(self.view.wind.w.abs() * 1.2 + 0.05);
		let r = clip.x_axis.abs() * extent.x
			+ clip.y_axis.abs() * extent.y
			+ clip.z_axis.abs() * extent.z;
		c.x.abs() > r.x + (c.w + r.w) || c.y.abs() > r.y + (c.w + r.w)
	}

	fn pixels(&self, size: f32, distance: f32) -> f32 {
		projected_height_px(size, distance, self.view.render_height_px(), self.view.fov_y_radians())
	}

	fn wood_bucket(
		&self,
		plant: &PlantDescriptor,
		branch: &BranchDescriptor,
		band: u32,
		wood_keep: f32,
	) -> Option<u32> {
		if !plant.is_authored() {
			return (branch.depth <= WoodLod::from_bucket(band)?.max_depth()
				&& (branch.is_trunk() || branch.keep_rank < wood_keep))
				.then_some(band);
		}
		if self.view.resolution.w > 0.5 {
			return Some(band);
		}
		let camera = self.view.world_position.truncate();
		if cluster_culling() {
			let (lo, hi) = branch.authored_bounds();
			let extra = bevy::math::Vec3::splat(0.8 * branch.max_radius_m());
			if self.outside_camera((lo + hi) * 0.5, (hi - lo) * 0.5 + extra) {
				return None;
			}
		}
		let nearest = camera.distance(camera.clamp(plant.aabb_min, plant.aabb_max));
		if nearest > 24.0
			&& !branch.is_trunk()
			&& branch.keep_rank > 0.0
			&& branch.keep_rank < 1.0 / self.pixels(1.0, nearest)
		{
			return None;
		}
		let d = camera.distance(branch.p1);
		if d <= 24.0 {
			return Some(0);
		}
		let px = self.pixels(2.0 * branch.max_radius_m(), d);
		Some(if px < 4.0 {
			2
		} else if px < 16.0 {
			1
		} else {
			0
		})
	}

	fn foliage_bucket(
		&self,
		plant: &PlantDescriptor,
		leaf: &LeafDescriptor,
		index: u32,
		band: u32,
	) -> Option<u32> {
		// Mirror the padded light-space test in authored_lod.wesl.
		if self.view.resolution.w >= 2.0
			&& leaf.is_authored()
			&& leaf.geometry != LEAF_GEOMETRY_PALM_FROND
		{
			let clip = self.view.clip_from_world;
			let center = clip * leaf.origin.extend(1.0);
			let extent = (leaf.axis_x.abs() + leaf.axis_y.abs() + leaf.axis_z.abs()) * 1.25
				+ bevy::math::Vec3::splat(self.view.wind.w.abs() * 1.2);
			let radius = clip.x_axis.abs() * extent.x
				+ clip.y_axis.abs() * extent.y
				+ clip.z_axis.abs() * extent.z;
			if center.x.abs() > 1.125 + radius.x || center.y.abs() > 1.125 + radius.y {
				return None;
			}
		}
		if !leaf.is_authored() || self.view.resolution.w > 0.5 {
			return Some(band);
		}
		let distance = self.view.world_position.truncate().distance(leaf.origin);
		let palm = leaf.geometry == LEAF_GEOMETRY_PALM_FROND;
		if palm {
			let size = plant.aabb_max - plant.aabb_min;
			let range = self.view.world_position.truncate().distance(plant.root);
			let fan = plant.branch_count == 0
				&& plant.leaf_count >= 4
				&& self.pixels(size.max_element(), range) < 14. + 4. * density_rank(plant.plant_id);
			if fan && index != plant.leaf_offset {
				return None;
			}
			if cluster_culling() {
				let (lo, hi) =
					if fan { (plant.aabb_min, plant.aabb_max) } else { leaf.world_kit_bounds() };
				if self.outside_camera((lo + hi) * 0.5, (hi - lo) * 0.5) {
					return None;
				}
			}
			if fan {
				return Some(2);
			}
		}
		let broadleaf = matches!(leaf.geometry, LEAF_GEOMETRY_BALL | LEAF_GEOMETRY_LAYERED_BALL);
		if broadleaf
			&& cluster_culling()
			&& self.outside_camera(
				leaf.origin,
				leaf.axis_x.abs() + leaf.axis_y.abs() + leaf.axis_z.abs(),
			) {
			return None;
		}
		let size = if palm { leaf.size_m * leaf.axis_x.length() } else { leaf.size_m };
		let px = self.pixels(size, distance);
		if leaf.geometry == LEAF_GEOMETRY_HANGING && px < 9.0 {
			return None;
		}
		if index != plant.leaf_offset {
			if palm && px < 8.0 && index.wrapping_sub(plant.leaf_offset) % 2 == 1 {
				return None;
			}
			if palm
				&& plant.branch_count == 0
				&& plant.leaf_count > 8
				&& index.wrapping_sub(plant.leaf_offset) % 8 != 0
			{
				let t = ((px - 6.) / 30.).clamp(0., 1.);
				if density_rank(plant.plant_id ^ leaf.leaf_id) > t * t * (3. - 2. * t) {
					return None;
				}
			}
			if broadleaf
				&& px < 4.0 && density_rank(plant.plant_id ^ leaf.leaf_id) >= 0.25 + px * 0.1875
			{
				return None;
			}
		}
		// Authored ball and layered-ball frames already carry their world
		// scale. A distant grove can contain an enormous foreground crown.
		if broadleaf {
			return Some(if px < 10.0 {
				2
			} else if px < 36.0 {
				1
			} else {
				0
			});
		}
		Some(if px < 15.0 {
			2
		} else if px < 56.0 {
			band.max(1)
		} else {
			band
		})
	}

	pub fn compact(
		&self,
		plants: &[PlantDescriptor],
		branches: &[BranchDescriptor],
		leaves: &[LeafDescriptor],
	) -> CompactedTreeLists {
		self.compact_spans(plants, branches, leaves, None)
	}

	pub fn compact_catalog(
		&self,
		catalog: &TreeGroveCatalog,
		spans: Option<&[GroveVisibleSpan]>,
	) -> CompactedTreeLists {
		let (branch_total, leaf_total): (u32, u32) = match spans {
			Some(spans) => (
				spans.iter().map(|span| span.branch_count).sum(),
				spans.iter().map(|span| span.leaf_count).sum(),
			),
			None => catalog.sources().fold((0u32, 0u32), |acc, source| {
				(
					acc.0 + source.field.branches.len() as u32,
					acc.1 + source.field.leaves.len() as u32,
				)
			}),
		};
		let wood_keep = keep_fraction(self.capacities[0], branch_total);
		let leaf_keep = keep_fraction(self.capacities[0], leaf_total);
		let mut lists = CompactedTreeLists::default();
		for source in catalog.sources() {
			let grove_lod = match spans {
				None => None,
				Some(spans) => {
					let Some(span) = spans.iter().find(|span| span.branch_off == source.branch_off)
					else {
						continue;
					};
					Some(span.lod)
				}
			};
			self.append_grove(source, grove_lod, wood_keep, leaf_keep, &mut lists);
		}
		lists
	}

	fn append_grove(
		&self,
		source: GroveSource<'_>,
		grove_lod: Option<u32>,
		wood_keep: f32,
		leaf_keep: f32,
		lists: &mut CompactedTreeLists,
	) {
		let plant_bucket = |index: u32| {
			let plant = source.field.plants.get(index as usize)?;
			let pose = source.poses.get(index as usize).copied().unwrap_or_default();
			if pose.destroyed {
				return None;
			}
			let mut posed = *plant;
			posed.root += pose.translation;
			posed.up = pose.rotation * posed.up;
			Some((
				plant,
				self.plant_bucket_with_lod(&posed, grove_lod)?,
				pose != crate::TreePose::default(),
			))
		};
		let branches = &source.field.branches;
		let leaves = &source.field.leaves;
		for (local, branch) in branches.iter().enumerate() {
			lists.considered_wood += 1;
			let Some((plant, bucket, moved)) = plant_bucket(branch.plant_index) else {
				continue;
			};
			if !branch.parent_is_resolvable(branches.len() as u32) {
				continue;
			}
			let bucket = if moved && plant.is_authored() {
				bucket
			} else if let Some(detail) = self.wood_bucket(plant, branch, bucket, wood_keep) {
				detail
			} else {
				continue;
			};
			let slot = bucket as usize;
			if lists.wood[slot].len() as u32 >= self.capacities[slot] {
				lists.wood_overflow[slot] += 1;
				continue;
			}
			lists.wood[slot].push(source.branch_off + local as u32);
			lists.submitted_wood += 1;
		}
		for (local, leaf) in leaves.iter().enumerate() {
			lists.considered_foliage += 1;
			let Some((plant, bucket, moved)) = plant_bucket(leaf.plant_index) else {
				continue;
			};
			let bucket = if moved {
				bucket
			} else if let Some(detail) = self.foliage_bucket(plant, leaf, local as u32, bucket) {
				detail
			} else {
				continue;
			};
			let lod = WoodLod::from_bucket(bucket).unwrap_or(WoodLod::Far);
			let mut parent_index = leaf.parent_branch;
			let mut hops = 0u32;
			while !leaf.is_authored() {
				let Some(parent) = branches.get(parent_index as usize) else {
					parent_index = PARENT_NONE;
					break;
				};
				if parent.depth <= lod.max_depth() {
					break;
				}
				if parent.major_parent == PARENT_NONE || hops >= 3 {
					parent_index = PARENT_NONE;
					break;
				}
				parent_index = parent.major_parent;
				hops += 1;
			}
			if !leaf.is_authored() && parent_index == PARENT_NONE {
				continue;
			}
			let density = match lod {
				WoodLod::Near => self.thresholds.near_density,
				WoodLod::Mid => self.thresholds.mid_density,
				WoodLod::Far => self.thresholds.card_density,
			};
			if !leaf.is_authored() && !nested_keep(leaf.density_rank, density.min(leaf_keep)) {
				continue;
			}
			let slot = bucket as usize;
			if lists.foliage[slot].len() as u32 >= self.capacities[slot] {
				lists.foliage_overflow[slot] += 1;
				continue;
			}
			lists.foliage[slot].push(source.leaf_off + local as u32);
			lists.submitted_foliage += 1;
		}
	}

	pub fn compact_spans(
		&self,
		plants: &[PlantDescriptor],
		branches: &[BranchDescriptor],
		leaves: &[LeafDescriptor],
		spans: Option<&[GroveVisibleSpan]>,
	) -> CompactedTreeLists {
		let mut lists = CompactedTreeLists::default();
		let branch_total = spans
			.map(|spans| spans.iter().map(|span| span.branch_count).sum::<u32>())
			.unwrap_or(branches.len() as u32);
		let leaf_total = spans
			.map(|spans| spans.iter().map(|span| span.leaf_count).sum::<u32>())
			.unwrap_or(leaves.len() as u32);
		let wood_keep = keep_fraction(self.capacities[0], branch_total);
		let leaf_keep = keep_fraction(self.capacities[0], leaf_total);
		for (branch_index, grove_lod) in span_items(spans, branches.len(), true) {
			let Some(branch) = branches.get(branch_index) else {
				continue;
			};
			lists.considered_wood += 1;
			let Some(plant) = plants.get(branch.plant_index as usize) else {
				continue;
			};
			let Some(bucket) = self.plant_bucket_with_lod(plant, grove_lod) else {
				continue;
			};
			if !branch.parent_is_resolvable(branches.len() as u32) {
				continue;
			}
			let Some(bucket) = self.wood_bucket(plant, branch, bucket, wood_keep) else {
				continue;
			};
			let slot = bucket as usize;
			if lists.wood[slot].len() as u32 >= self.capacities[slot] {
				lists.wood_overflow[slot] += 1;
				continue;
			}
			lists.wood[slot].push(branch_index as u32);
			lists.submitted_wood += 1;
		}
		for (leaf_index, grove_lod) in span_items(spans, leaves.len(), false) {
			let Some(leaf) = leaves.get(leaf_index) else {
				continue;
			};
			lists.considered_foliage += 1;
			let Some(plant) = plants.get(leaf.plant_index as usize) else {
				continue;
			};
			let Some(bucket) = self.plant_bucket_with_lod(plant, grove_lod) else {
				continue;
			};
			let Some(bucket) = self.foliage_bucket(plant, leaf, leaf_index as u32, bucket) else {
				continue;
			};
			let lod = WoodLod::from_bucket(bucket).unwrap_or(WoodLod::Far);
			let mut parent_index = leaf.parent_branch;
			let mut hops = 0u32;
			while !leaf.is_authored() {
				let Some(parent) = branches.get(parent_index as usize) else {
					parent_index = PARENT_NONE;
					break;
				};
				if parent.depth <= lod.max_depth() {
					break;
				}
				if parent.major_parent == PARENT_NONE || hops >= 3 {
					parent_index = PARENT_NONE;
					break;
				}
				parent_index = parent.major_parent;
				hops += 1;
			}
			if !leaf.is_authored() && parent_index == PARENT_NONE {
				continue;
			}
			let density = match lod {
				WoodLod::Near => self.thresholds.near_density,
				WoodLod::Mid => self.thresholds.mid_density,
				WoodLod::Far => self.thresholds.card_density,
			};
			if !leaf.is_authored() && !nested_keep(leaf.density_rank, density.min(leaf_keep)) {
				continue;
			}
			let slot = bucket as usize;
			if lists.foliage[slot].len() as u32 >= self.capacities[slot] {
				lists.foliage_overflow[slot] += 1;
				continue;
			}
			lists.foliage[slot].push(leaf_index as u32);
			lists.submitted_foliage += 1;
		}
		lists
	}

	pub fn pruning_preserves_parents(
		&self,
		plants: &[PlantDescriptor],
		branches: &[BranchDescriptor],
		lists: &CompactedTreeLists,
	) -> bool {
		let submitted: std::collections::HashSet<u32> =
			lists.wood.iter().flat_map(|list| list.iter().copied()).collect();
		for index in submitted.iter().copied() {
			let Some(branch) = branches.get(index as usize) else {
				return false;
			};
			if branch.is_trunk() {
				continue;
			}
			if plants.get(branch.plant_index as usize).is_none() {
				return false;
			}
			if !submitted.contains(&branch.parent_index) {
				return false;
			}
		}
		true
	}
}

fn span_items(
	spans: Option<&[GroveVisibleSpan]>,
	fallback_len: usize,
	branch: bool,
) -> Vec<(usize, Option<u32>)> {
	match spans {
		None => (0..fallback_len).map(|index| (index, None)).collect(),
		Some(spans) => {
			let mut out = Vec::new();
			for span in spans {
				let range = if branch { span.branch_range() } else { span.leaf_range() };
				out.extend(range.map(|index| (index as usize, Some(span.lod))));
			}
			out
		}
	}
}

fn keep_fraction(capacity: u32, total: u32) -> f32 {
	if total == 0 {
		1.0
	} else {
		(capacity as f32 / total as f32).min(1.0)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::field::{TreeField, TreeFieldSettings};
	use crate::patch::TreePatch;
	use bevy::camera::CameraProjection;
	use bevy::math::{Vec2, Vec3, Vec4};
	use bevy::prelude::{PerspectiveProjection, Transform};

	fn look_view(origin: Vec3, target: Vec3, height_px: f32) -> GrassViewUniform {
		let view_from_world = Transform::from_translation(origin)
			.looking_at(target, Vec3::Y)
			.to_matrix()
			.inverse();
		let projection = PerspectiveProjection {
			fov: 1.0,
			aspect_ratio: 16.0 / 9.0,
			near: 0.1,
			far: 250.0,
			..Default::default()
		};
		let clip = projection.get_clip_from_view() * view_from_world;
		let t = LodThresholds::tree_default();
		GrassViewUniform {
			clip_from_world: clip,
			world_from_clip: clip.inverse(),
			world_position: origin.extend(0.0),
			prev_world_position: origin.extend(0.0),
			resolution: Vec4::new(1280.0, height_px, 1.0, 0.0),
			wind: Vec4::new(0.92, 0.38, 0.0, 0.22),
			lod_distances: Vec4::new(0.85, t.near_m, t.mid_m, t.card_m),
			lod_density: Vec4::new(t.near_density, t.mid_density, t.card_density, t.min_height_px),
			counts: Vec4::new(0.0, 16384.0, 0.0, 0.0),
			light_direction: Vec4::new(0.4, 0.8, 0.3, 0.0),
		}
	}

	#[test]
	fn proxy_and_detailed_cascades_keep_upstream_casters_and_overlapping_edges() {
		let mut view = look_view(Vec3::ZERO, Vec3::NEG_Z, 2048.0);
		view.clip_from_world = bevy::math::Mat4::IDENTITY;
		view.wind.w = 0.0;
		for pass in [2.0, 3.0] {
			view.resolution.w = pass;
			let selector = TreeSelector::from_view(view, &TreeFieldSettings::default());
			let plant = PlantDescriptor::inactive().with_active().with_authored_geometry();
			let mut leaf = LeafDescriptor {
				geometry: LEAF_GEOMETRY_BALL,
				origin: Vec3::new(1.22, 0.0, 100.0),
				axis_x: Vec3::X * 0.1,
				..Default::default()
			};
			assert_eq!(selector.foliage_bucket(&plant, &leaf, 0, 1), Some(1));
			leaf.origin.x = 1.30;
			assert_eq!(selector.foliage_bucket(&plant, &leaf, 0, 1), None);
			leaf.geometry = LEAF_GEOMETRY_PALM_FROND;
			assert_eq!(selector.foliage_bucket(&plant, &leaf, 0, 1), Some(1));
		}
	}

	#[test]
	fn camera_culling_keeps_crossings_and_rejects_offscreen_clusters() {
		let mut view = look_view(Vec3::ZERO, Vec3::NEG_Z, 1080.);
		view.wind.w = 0.;
		let sel = TreeSelector::from_view(view, &TreeFieldSettings::default());
		assert!(sel.outside_camera(Vec3::Z * 10., Vec3::ONE));
		assert!(sel.outside_camera(Vec3::new(100., 0., -10.), Vec3::ONE));
		assert!(!sel.outside_camera(Vec3::Z, Vec3::splat(2.)));
		assert!(!sel.outside_camera(Vec3::new(150., 0., -100.), Vec3::splat(200.)));
		assert!(!sel.outside_camera(Vec3::new(0., 0., -5.), Vec3::ONE));
		view.wind.w = 10.;
		assert!(!TreeSelector::from_view(view, &TreeFieldSettings::default())
			.outside_camera(Vec3::Z * 10., Vec3::ONE));
	}

	#[test]
	fn cluster_visibility_preserves_curved_limbs_palms_and_shadow_casters() {
		let mut view = look_view(Vec3::ZERO, Vec3::NEG_Z, 1080.);
		view.wind.w = 0.;
		let sel = TreeSelector::from_view(view, &TreeFieldSettings::default());
		let plant = PlantDescriptor::inactive().with_active().with_authored_geometry();
		let off = Vec3::new(40., 0., -10.);
		let mut branch = BranchDescriptor {
			p0: off,
			p1: off,
			p2: off + Vec3::Y,
			root_radius_m: 1.,
			..Default::default()
		};
		let mut leaf = LeafDescriptor {
			geometry: LEAF_GEOMETRY_BALL,
			origin: off,
			axis_x: Vec3::X,
			size_m: 5.,
			..Default::default()
		};
		assert_eq!(sel.wood_bucket(&plant, &branch, 1, 1.).is_none(), cluster_culling());
		assert_eq!(sel.foliage_bucket(&plant, &leaf, 0, 1).is_none(), cluster_culling());
		view.resolution.w = 1.;
		let light = TreeSelector::from_view(view, &TreeFieldSettings::default());
		assert_eq!(light.wood_bucket(&plant, &branch, 1, 1.), Some(1));
		assert_eq!(light.foliage_bucket(&plant, &leaf, 0, 1), Some(1));
		branch.tangent_start = -Vec3::X * 300.;
		assert!(sel.wood_bucket(&plant, &branch, 1, 1.).is_some());
		leaf.geometry = LEAF_GEOMETRY_PALM_FROND;
		assert_eq!(sel.foliage_bucket(&plant, &leaf, 0, 1).is_none(), cluster_culling());
		assert_eq!(light.foliage_bucket(&plant, &leaf, 0, 1), Some(1));
		leaf.axis_x = -Vec3::X * 8.;
		assert!(sel.foliage_bucket(&plant, &leaf, 0, 1).is_some());
		leaf.geometry = LEAF_GEOMETRY_LAYERED_BALL;
		leaf.axis_x = 50. * Vec3::X;
		assert!(sel.foliage_bucket(&plant, &leaf, 0, 1).is_some());
	}

	#[test]
	fn small_palm_uses_one_fan_in_either_residency_band() {
		let view = look_view(Vec3::ZERO, Vec3::NEG_Z, 1080.);
		let sel = TreeSelector::from_view(view, &TreeFieldSettings::default());
		let mut p = PlantDescriptor::inactive().with_active().with_authored_geometry();
		p.root = -500. * Vec3::Z;
		p.aabb_min = p.root - Vec3::ONE;
		p.aabb_max = p.root + Vec3::ONE;
		p.leaf_offset = 51;
		let l = LeafDescriptor {
			geometry: LEAF_GEOMETRY_PALM_FROND,
			origin: p.root,
			size_m: 1.,
			axis_x: Vec3::X,
			..Default::default()
		};
		for count in [8, 96] {
			p.leaf_count = count;
			assert_eq!(sel.foliage_bucket(&p, &l, 51, 0), Some(2));
			assert_eq!(sel.foliage_bucket(&p, &l, 53, 0), None);
		}
		p.branch_count = 1;
		assert!(sel.foliage_bucket(&p, &l, 59, 0).is_some());
	}

	#[test]
	fn projected_size_promotes_large_limbs_and_crowns_in_the_same_far_grove() {
		let plant = PlantDescriptor::inactive().with_active().with_authored_geometry();
		let branch =
			BranchDescriptor { p1: Vec3::NEG_Z * 500.0, root_radius_m: 5.0, ..Default::default() };
		let leaf = LeafDescriptor {
			geometry: LEAF_GEOMETRY_BALL,
			origin: branch.p1,
			size_m: 25.0,
			..Default::default()
		};
		for (height, expected) in [(1080., 0), (540., 1), (180., 2)] {
			let view = look_view(Vec3::ZERO, Vec3::NEG_Z, height);
			let selector = TreeSelector::from_view(view, &TreeFieldSettings::default());
			assert_eq!(selector.wood_bucket(&plant, &branch, 2, 1.0), Some(expected));
			assert_eq!(selector.foliage_bucket(&plant, &leaf, 0, 2), Some(expected));
		}
	}

	#[test]
	fn authored_lod_respects_screen_size_anchors_and_close_views() {
		let settings = TreeFieldSettings::default();
		let view = look_view(Vec3::ZERO, Vec3::NEG_Z, 1000.0);
		let selector = TreeSelector::from_view(view, &settings);
		let plant = PlantDescriptor::inactive().with_active().with_authored_geometry();
		let mut leaf = LeafDescriptor {
			geometry: LEAF_GEOMETRY_BALL,
			origin: Vec3::new(0.0, 0.0, -1000.0),
			..Default::default()
		};
		for (px, expected) in [(0.1, 2), (9.9, 2), (10.1, 1), (35.9, 1), (36.1, 0), (190.0, 0)] {
			leaf.size_m = px * 2.0 * 0.5_f32.tan();
			for geometry in [LEAF_GEOMETRY_BALL, LEAF_GEOMETRY_LAYERED_BALL] {
				leaf.geometry = geometry;
				for band in 0..=2 {
					assert_eq!(selector.foliage_bucket(&plant, &leaf, 0, band), Some(expected));
				}
			}
		}
		leaf.geometry = LEAF_GEOMETRY_HANGING;
		leaf.size_m = 0.1;
		assert_eq!(selector.foliage_bucket(&plant, &leaf, 2, 2), None);
		let mut shadow_view = view;
		shadow_view.resolution.w = 1.0;
		let shadow = TreeSelector::from_view(shadow_view, &settings);
		assert_eq!(shadow.foliage_bucket(&plant, &leaf, 2, 1), Some(1));
		// The same spray can be below the pixel threshold even inside
		// the 24 m wood contact range.
		leaf.origin = Vec3::NEG_Z * 20.0;
		assert_eq!(selector.foliage_bucket(&plant, &leaf, 2, 0), None);
		leaf.origin = Vec3::NEG_Z;
		assert_eq!(selector.foliage_bucket(&plant, &leaf, 2, 0), Some(0));
		// Rejected plants and absent visible spans cannot be revived by large clumps.
		let plant = PlantDescriptor::inactive();
		assert_eq!(selector.compact(&[plant], &[], &[leaf]).submitted_foliage, 0);
		assert_eq!(
			selector
				.compact_spans(&[plant.with_active()], &[], &[leaf], Some(&[]))
				.submitted_foliage,
			0
		);
	}

	#[test]
	fn resident_grove_keeps_wood_and_canopy_beyond_playground_range() {
		let settings = TreeFieldSettings::default();
		let patch = TreePatch::isolated(42, Vec3::ZERO, crate::TreeRecipe::storybook());
		let field = TreeField::rebuild([&patch], &settings);
		let camera = Vec3::new(0., 10., 600.);
		let mut view = look_view(camera, Vec3::new(0., 8., 0.), 720.);
		let transform =
			Transform::from_translation(camera).looking_at(Vec3::new(0., 8., 0.), Vec3::Y);
		let projection = PerspectiveProjection {
			fov: 1.,
			aspect_ratio: 16. / 9.,
			near: 0.1,
			far: 10000.,
			..Default::default()
		};
		view.clip_from_world = projection.get_clip_from_view() * transform.to_matrix().inverse();
		view.world_from_clip = view.clip_from_world.inverse();
		assert_eq!(TreeSelector::from_view(view, &settings).plant_bucket(&field.plants[0]), None);
		view.lod_distances.w = f32::MAX;
		let selector = TreeSelector::from_view(view, &settings);
		assert_eq!(selector.plant_bucket(&field.plants[0]), Some(2));
		let lists = selector.compact(&field.plants, &field.branches, &field.leaves);
		assert!(lists.submitted_wood > 0);
		assert!(lists.submitted_foliage > 0);
	}

	#[test]
	fn pruning_does_not_leave_floating_children() -> anyhow::Result<()> {
		let settings = TreeFieldSettings::default();
		let patch = TreePatch::grove(4, Vec3::ZERO, Vec2::splat(24.0), 12.0);
		let field = TreeField::rebuild([&patch], &settings);
		let selector = TreeSelector::from_view(
			look_view(Vec3::new(8.0, 7.0, 18.0), Vec3::new(8.0, 6.0, 8.0), 720.0),
			&settings,
		);
		let lists = selector.compact(&field.plants, &field.branches, &field.leaves);
		assert!(selector.pruning_preserves_parents(&field.plants, &field.branches, &lists));
		assert!(lists.submitted_wood > 0);
		assert!(lists.submitted_foliage > 0);
		Ok(())
	}

	#[test]
	fn far_lod_drops_twigs_but_keeps_trunks_and_limbs() -> anyhow::Result<()> {
		let settings = TreeFieldSettings::default();
		let patch = TreePatch::grove(6, Vec3::ZERO, Vec2::splat(24.0), 12.0);
		let field = TreeField::rebuild([&patch], &settings);
		let far = TreeSelector::from_view(
			look_view(Vec3::new(12.0, 18.0, 110.0), Vec3::new(12.0, 6.0, 12.0), 720.0),
			&settings,
		)
		.compact(&field.plants, &field.branches, &field.leaves);
		assert_eq!(far.wood_count(0), 0);
		for index in far.wood[2].iter().copied() {
			assert!(field.branches[index as usize].depth <= 1);
		}
		assert!(far.wood[2].iter().any(|&i| field.branches[i as usize].depth == 0));
		assert!(far.wood_count(2) > 0);
		assert!(far.foliage_count(2) > 0);
		Ok(())
	}

	#[test]
	fn directional_caster_beyond_near_plane_is_retained_but_side_planes_still_cull() {
		let settings = TreeFieldSettings::default();
		let mut view = look_view(Vec3::ZERO, Vec3::NEG_Z, 1024.0);
		view.clip_from_world = bevy::math::Mat4::IDENTITY;
		view.wind.w = 0.0;
		let mut plant = PlantDescriptor::inactive().with_active();
		plant.root = Vec3::new(0.0, 0.0, 10.0);
		plant.up = Vec3::Y;
		plant.height_m = 0.1;
		plant.crown_radius_m = 0.1;
		assert!(TreeSelector::from_view(view, &settings).plant_bucket(&plant).is_none());
		view.resolution.w = 1.0;
		assert!(TreeSelector::from_view(view, &settings).plant_bucket(&plant).is_some());
		plant.root.x = 10.0;
		assert!(TreeSelector::from_view(view, &settings).plant_bucket(&plant).is_none());
	}

	#[test]
	fn off_camera_shadow_view_keeps_casters() -> anyhow::Result<()> {
		let settings = TreeFieldSettings::default();
		let patch = TreePatch::isolated(
			2,
			Vec3::new(40.0, 0.0, 0.0),
			crate::recipe::TreeRecipe::storybook(),
		);
		let field = TreeField::rebuild([&patch], &settings);
		let camera = TreeSelector::from_view(
			look_view(Vec3::new(-40.0, 6.0, 0.0), Vec3::new(-80.0, 0.0, 0.0), 720.0),
			&settings,
		)
		.compact(&field.plants, &field.branches, &field.leaves);
		let mut shadow_view =
			look_view(Vec3::new(40.0, 14.0, 18.0), Vec3::new(40.0, 6.0, 0.0), 1024.0);
		shadow_view.resolution.w = 1.0;
		let shadow = TreeSelector::from_view(shadow_view, &settings).compact(
			&field.plants,
			&field.branches,
			&field.leaves,
		);
		assert_eq!(camera.submitted(), 0);
		assert!(shadow.submitted() > 0);
		Ok(())
	}

	#[test]
	fn lod_reduces_submitted_work() -> anyhow::Result<()> {
		let settings = TreeFieldSettings::default();
		let patch = TreePatch::grove(8, Vec3::ZERO, Vec2::splat(36.0), 12.0);
		let field = TreeField::rebuild([&patch], &settings);
		let near = TreeSelector::from_view(
			look_view(Vec3::new(6.0, 8.0, 14.0), Vec3::new(12.0, 6.0, 12.0), 720.0),
			&settings,
		)
		.compact(&field.plants, &field.branches, &field.leaves);
		let far = TreeSelector::from_view(
			look_view(Vec3::new(18.0, 22.0, 140.0), Vec3::new(18.0, 6.0, 18.0), 720.0),
			&settings,
		)
		.compact(&field.plants, &field.branches, &field.leaves);
		assert!(far.triangle_count() < near.triangle_count());
		Ok(())
	}

	#[test]
	fn culled_grove_span_list_is_zero_select_work() -> anyhow::Result<()> {
		let settings = TreeFieldSettings::default();
		let patch = TreePatch::isolated(1, Vec3::ZERO, crate::recipe::TreeRecipe::storybook());
		let field = TreeField::rebuild([&patch], &settings);
		let selector = TreeSelector::from_view(
			look_view(Vec3::new(6.0, 8.0, 14.0), Vec3::ZERO, 720.0),
			&settings,
		);
		let lists =
			selector.compact_spans(&field.plants, &field.branches, &field.leaves, Some(&[]));
		assert_eq!(lists.considered_wood, 0);
		assert_eq!(lists.considered_foliage, 0);
		assert_eq!(lists.submitted(), 0);
		Ok(())
	}

	#[test]
	fn destroyed_plants_leave_neither_wood_nor_foliage_in_a_retained_span() {
		use crate::{GroveId, TreeCatalogOp, TreePose, TreePoses, TreeRecipe};
		use std::sync::Arc;
		let settings = TreeFieldSettings::default();
		let patch = TreePatch::isolated(11, Vec3::ZERO, TreeRecipe::storybook());
		let field = Arc::new(TreeField::rebuild([&patch], &settings));
		let id = GroveId(7);
		let plant = field.plants[0].plant_id;
		let selector = TreeSelector::from_view(
			look_view(Vec3::new(6.0, 8.0, 14.0), Vec3::ZERO, 720.0),
			&settings,
		);
		let spans = [GroveVisibleSpan {
			branch_off: 0,
			leaf_off: 0,
			branch_count: field.branch_count(),
			leaf_count: field.leaf_count(),
			lod: 0,
		}];
		let mut catalog = TreeGroveCatalog::render();
		catalog.apply([TreeCatalogOp::Admit { id, field, truncated_plants: 0 }], 1);
		let initial = selector.compact_catalog(&catalog, Some(&spans));
		assert!(initial.submitted_wood > 0 && initial.submitted_foliage > 0);
		let mut poses = TreePoses::default();
		poses.set(id, plant, TreePose { destroyed: true, ..Default::default() });
		catalog.apply_poses(&mut poses, None, 0.5);
		assert_eq!(selector.compact_catalog(&catalog, Some(&spans)).submitted(), 0);
		assert!(catalog.active_bounds().is_none());
		assert!(catalog.pose_uploads[0].reselect);
		poses.set(id, plant, TreePose::default());
		catalog.apply_poses(&mut poses, None, 0.5);
		assert_eq!(selector.compact_catalog(&catalog, Some(&spans)), initial);
		assert!(catalog.active_bounds().is_some());
	}

	#[test]
	fn close_authored_frond_segments_stay_connected_across_multiple_groves() -> anyhow::Result<()> {
		use crate::{TreeCatalogOp, TreeGroveCatalog, TreePlant, TreeRecipe};
		use std::sync::Arc;
		use vegetation_grass_field::GroveId;
		let mut source =
			TreePlant::generate(7, 0, Vec3::ZERO, Vec3::Y, 1.0, &TreeRecipe::storybook());
		source.descriptor = source.descriptor.with_authored_geometry();
		for leaf in &mut source.leaves {
			leaf.geometry = crate::LEAF_GEOMETRY_FROND_SEGMENT;
			// Every segment must survive, even when generic density would drop it.
			leaf.density_rank = 1.0;
		}
		let part_count = source.branches.len().max(source.leaves.len()) as u32;
		let settings = TreeFieldSettings { max_per_lod: part_count, ..Default::default() };
		let field =
			Arc::new(TreeField::from_plants(vec![source], &settings).map_err(anyhow::Error::msg)?);
		let mut catalog = TreeGroveCatalog::default();
		catalog.apply(
			(0..3).map(|id| TreeCatalogOp::Admit {
				id: GroveId(id),
				field: Arc::clone(&field),
				truncated_plants: 0,
			}),
			3,
		);
		assert_eq!(catalog.live_grove_count(), 3);
		for band in 0..3 {
			let spans: Vec<_> = catalog
				.live_records()
				.map(|(_, record)| GroveVisibleSpan {
					branch_off: record.branch_off,
					branch_count: record.branch_count,
					leaf_off: record.leaf_off,
					leaf_count: record.leaf_count,
					lod: band,
				})
				.collect();
			let mut view = look_view(Vec3::new(6.0, 8.0, 14.0), Vec3::ZERO, 720.0);
			// refresh_tree_view grows each list to all visible work, independently
			// of the per-owner admission limit in TreeFieldSettings.
			view.counts.y = (3 * part_count) as f32;
			let lists =
				TreeSelector::from_view(view, &settings).compact_catalog(&catalog, Some(&spans));
			assert_eq!(lists.submitted_wood, 3 * field.branches.len() as u32);
			assert_eq!(lists.submitted_foliage, 3 * field.leaves.len() as u32);
			assert_eq!(lists.wood_overflow, [0; 3]);
			assert_eq!(lists.foliage_overflow, [0; 3]);
		}
		Ok(())
	}
}
