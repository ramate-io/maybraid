//! CPU selection matching the compute shader. Tests drive this path end to end.

use bevy::math::{Mat4, Vec3, Vec4};
use vegetation_shaders::wesl::{
	lod_bucket, nested_keep, BladeDescriptor, DrawIndexedIndirect, GeometryLod, GrassPatchHeader,
	GrassViewUniform, LodThresholds, GRASS_LOD_COUNT,
};

use crate::field::GrassFieldSettings;
use crate::grove_catalog::GrassGroveCatalog;
use crate::grove_record::GroveVisibleSpan;

/// Clip-space frustum matching `select.wesl`. Shared by grass compute and the bush follow-up.
#[derive(Clone, Copy, Debug)]
pub struct WorldFrustum {
	pub clip_from_world: Mat4,
	/// Gribb/Hartmann planes, retained for the bush follow-up's coarse patch culling.
	pub planes: [Vec4; 6],
}

impl WorldFrustum {
	/// World-space planes from a clip-from-world matrix (Gribb/Hartmann rows).
	pub fn from_clip(clip_from_world: Mat4) -> Self {
		let row = |i: usize| clip_from_world.row(i);
		Self {
			clip_from_world,
			planes: [
				row(3) + row(0),
				row(3) - row(0),
				row(3) + row(1),
				row(3) - row(1),
				row(3) + row(2),
				row(3) - row(2),
			],
		}
	}

	/// Matches `select.wesl` clip-space sphere test (includes wind slack).
	pub fn contains_sphere(self, center: Vec3, radius: f32) -> bool {
		let clip = self.clip_from_world;
		let p = clip * center.extend(1.0);
		let slack = radius * clip.x_axis.truncate().length() + 0.05;
		let w = p.w + slack;
		w > 0.0 && p.x.abs() <= w && p.y.abs() <= w && p.z >= -slack && p.z <= w
	}

	/// Conservative AABB vs frustum: reject only when the p-vertex is outside a plane.
	pub fn contains_aabb(self, aabb_min: Vec3, aabb_max: Vec3) -> bool {
		for plane in self.planes {
			let p = Vec3::new(
				if plane.x >= 0.0 { aabb_max.x } else { aabb_min.x },
				if plane.y >= 0.0 { aabb_max.y } else { aabb_min.y },
				if plane.z >= 0.0 { aabb_max.z } else { aabb_min.z },
			);
			if plane.truncate().dot(p) + plane.w < 0.0 {
				return false;
			}
		}
		true
	}
}

/// Distance from `point` to the closest point on the AABB (zero if inside).
pub fn aabb_nearest_distance(aabb_min: Vec3, aabb_max: Vec3, point: Vec3) -> f32 {
	point.distance(point.clamp(aabb_min, aabb_max))
}

/// Gribb/Hartmann world-space frustum planes from a clip-from-world matrix.
pub fn frustum_planes(clip_from_world: Mat4) -> [Vec4; 6] {
	WorldFrustum::from_clip(clip_from_world).planes
}

/// Compacted per-LOD instance lists plus overflow counts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompactedLists {
	pub indices: [Vec<u32>; GRASS_LOD_COUNT],
	pub overflow: [u32; GRASS_LOD_COUNT],
	pub considered: u32,
	pub submitted: u32,
}

impl CompactedLists {
	pub fn instance_count(&self, lod: usize) -> u32 {
		self.indices[lod].len() as u32
	}

	pub fn triangle_count(&self) -> u32 {
		GeometryLod::Near.index_count() / 3 * self.instance_count(0)
			+ GeometryLod::Mid.index_count() / 3 * self.instance_count(1)
			+ GeometryLod::Card.index_count() / 3 * self.instance_count(2)
	}

	/// Matches `finalize.wesl`: per-LOD `draw_indexed_indirect` args, no CPU readback on GPU.
	pub fn indirect_args(&self) -> [DrawIndexedIndirect; GRASS_LOD_COUNT] {
		[
			DrawIndexedIndirect::empty(GeometryLod::Near.index_count())
				.with_instances(self.instance_count(0)),
			DrawIndexedIndirect::empty(GeometryLod::Mid.index_count())
				.with_instances(self.instance_count(1)),
			DrawIndexedIndirect::empty(GeometryLod::Card.index_count())
				.with_instances(self.instance_count(2)),
		]
	}
}

// A packed instance uses one tag bit, 25 bits of site index and six bits
// of blade identity. Keep in sync with select.wesl and blade.wesl.
pub(crate) const MAX_SITE_LANES: u32 = 64;

/// Mirrors `select.wesl`. Rank-based overflow keeps identity deterministic.
pub struct GrassSelector {
	pub view: GrassViewUniform,
	pub thresholds: LodThresholds,
	pub capacities: [u32; GRASS_LOD_COUNT],
	pub parting_strength_m: f32,
}

impl GrassSelector {
	pub fn from_view(view: GrassViewUniform, settings: &GrassFieldSettings) -> Self {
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
			capacities: [settings.max_per_lod; GRASS_LOD_COUNT],
			parting_strength_m: settings.parting.strength,
		}
	}

	pub fn classify(&self, blade: &BladeDescriptor) -> Option<u32> {
		self.classify_with_lod(blade, None)
	}

	fn classify_with_lod(&self, blade: &BladeDescriptor, grove_lod: Option<u32>) -> Option<u32> {
		if blade.height_m <= 0.0 {
			return None;
		}
		if let Some(lod) = grove_lod {
			let Some(bucket) = GeometryLod::from_bucket(lod).map(|lod| lod.bucket()) else {
				return None;
			};
			let density = match bucket {
				0 => self.thresholds.near_density,
				1 => self.thresholds.mid_density,
				_ => self.thresholds.card_density,
			};
			return nested_keep(blade.density_rank(), density).then_some(bucket);
		}
		let camera = self.view.world_position.truncate();
		let radius = blade
			.conservative_extent_with_parting_m(self.view.wind.w, self.parting_strength_m)
			+ (-blade.palette.w).max(0.0);
		let frustum = WorldFrustum::from_clip(self.view.clip_from_world);
		if !frustum.contains_sphere(blade.root + blade.normal * (blade.height_m * 0.5), radius) {
			return None;
		}
		let distance = camera.distance(blade.root);
		let bucket = lod_bucket(
			distance,
			blade.height_m,
			blade.density_rank(),
			self.view.render_height_px(),
			self.view.fov_y_radians(),
			self.thresholds,
		);
		GeometryLod::from_bucket(bucket).map(|lod| lod.bucket())
	}

	pub fn compact(
		&self,
		blades: &[BladeDescriptor],
		patches: &[GrassPatchHeader],
	) -> CompactedLists {
		self.compact_spans(blades, patches, None)
	}

	pub fn compact_catalog(
		&self,
		catalog: &GrassGroveCatalog,
		spans: Option<&[GroveVisibleSpan]>,
	) -> CompactedLists {
		if matches!(spans, Some(spans) if spans.is_empty()) {
			return CompactedLists::default();
		}
		let blade_total: u32 = match spans {
			Some(spans) => spans.iter().map(|span| span.branch_count).sum(),
			None => catalog.blade_slots() as u32,
		};
		let mut lists = CompactedLists::default();
		for source in catalog.sources() {
			let (grove_lod, ordinal_start) = match spans {
				None => (None, source.blade_off),
				Some(spans) => {
					let Some(span) = spans.iter().find(|span| span.branch_off == source.blade_off)
					else {
						continue;
					};
					(
						Some(span.lod),
						spans
							.iter()
							.take_while(|item| item.branch_off != source.blade_off)
							.map(|item| item.branch_count)
							.sum(),
					)
				}
			};
			self.append_field_blades(
				source.blades,
				source.blade_off,
				grove_lod,
				(ordinal_start, blade_total),
				&mut lists,
			);
		}
		lists
	}

	pub fn compact_spans(
		&self,
		blades: &[BladeDescriptor],
		patches: &[GrassPatchHeader],
		spans: Option<&[crate::grove_record::GroveVisibleSpan]>,
	) -> CompactedLists {
		if matches!(spans, Some(spans) if spans.is_empty()) {
			return CompactedLists::default();
		}
		let mut lists = CompactedLists::default();
		let blade_total = spans
			.map(|spans| spans.iter().map(|span| span.branch_count).sum::<u32>())
			.unwrap_or(blades.len() as u32);
		match spans {
			None => {
				for patch in patches {
					if !patch.is_active() {
						continue;
					}
					self.append_blades(
						blades,
						patch.blade_range(),
						None,
						(patch.blade_offset, blade_total),
						&mut lists,
					);
				}
			}
			Some(spans) => {
				let mut ordinal_start = 0;
				for span in spans {
					self.append_blades(
						blades,
						span.branch_range(),
						Some(span.lod),
						(ordinal_start, blade_total),
						&mut lists,
					);
					ordinal_start += span.branch_count;
				}
			}
		}
		lists
	}

	fn append_blades(
		&self,
		blades: &[BladeDescriptor],
		range: std::ops::Range<u32>,
		grove_lod: Option<u32>,
		candidates: (u32, u32),
		lists: &mut CompactedLists,
	) {
		let first = range.start;
		for index in range {
			let Some(blade) = blades.get(index as usize) else {
				continue;
			};
			lists.considered += 1;
			let Some(bucket) = self.classify_with_lod(blade, grove_lod) else {
				continue;
			};
			self.append_site(
				blade,
				index,
				bucket,
				(candidates.0 + index - first, candidates.1),
				lists,
			);
		}
	}

	/// Lane-major quotas are exact and independent of GPU invocation order.
	fn site_lane_budget(ordinal: u32, total: u32, capacity: u32) -> u32 {
		if total == 0 || ordinal >= total {
			return 0;
		}
		(capacity / total).min(MAX_SITE_LANES)
			+ u32::from(capacity / total < MAX_SITE_LANES && ordinal < capacity % total)
	}

	fn append_site(
		&self,
		blade: &BladeDescriptor,
		index: u32,
		bucket: u32,
		candidates: (u32, u32),
		lists: &mut CompactedLists,
	) {
		let tuft = blade.palette.w < 0.0;
		let lanes = if !tuft {
			1
		} else if blade.shape.x < 0.0 {
			MAX_SITE_LANES >> (2 * bucket)
		} else {
			8 >> bucket
		};
		let lod = bucket as usize;
		let lanes =
			lanes.min(Self::site_lane_budget(candidates.0, candidates.1, self.capacities[lod]));
		for lane in 0..lanes {
			if lists.indices[lod].len() as u32 >= self.capacities[lod] {
				lists.overflow[lod] += 1;
				continue;
			}
			lists.indices[lod].push(if tuft { 0x80000000 | (index << 6) | lane } else { index });
			lists.submitted += 1;
		}
	}

	fn append_field_blades(
		&self,
		blades: &[BladeDescriptor],
		blade_off: u32,
		grove_lod: Option<u32>,
		candidates: (u32, u32),
		lists: &mut CompactedLists,
	) {
		for (local, blade) in blades.iter().enumerate() {
			lists.considered += 1;
			let Some(bucket) = self.classify_with_lod(blade, grove_lod) else {
				continue;
			};
			self.append_site(
				blade,
				blade_off + local as u32,
				bucket,
				(candidates.0 + local as u32, candidates.1),
				lists,
			);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::field::{GrassField, GrassFieldSettings};
	use crate::patch::GrassPatch;
	use bevy::camera::CameraProjection;
	use bevy::math::{Vec2, Vec3Swizzles, Vec4};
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
			far: 200.0,
			..Default::default()
		};
		let clip = projection.get_clip_from_view() * view_from_world;
		GrassViewUniform {
			clip_from_world: clip,
			world_from_clip: clip.inverse(),
			world_position: origin.extend(0.0),
			prev_world_position: origin.extend(0.0),
			resolution: Vec4::new(1280.0, height_px, 1.0, 0.0),
			wind: Vec4::new(0.92, 0.38, 0.0, 0.22),
			lod_distances: {
				let t = LodThresholds::field_default();
				Vec4::new(0.85, t.near_m, t.mid_m, t.card_m)
			},
			lod_density: {
				let t = LodThresholds::field_default();
				Vec4::new(t.near_density, t.mid_density, t.card_density, t.min_height_px)
			},
			counts: Vec4::new(0.0, 65536.0, 0.0, 0.0),
			light_direction: Vec4::new(0.4, 0.8, 0.3, 0.0),
		}
	}

	#[test]
	fn compact_tuft_lanes_are_nested_bounded_and_decode_to_original_site() {
		let patch = GrassPatch::from_height_sites(7, [(Vec3::ZERO, 0.8)]).with_gpu_tufts();
		let settings = GrassFieldSettings::default();
		let field = GrassField::rebuild([&patch], &settings);
		assert_eq!(field.blades.len(), 1);
		let mut view = look_view(Vec3::new(0.0, 1.0, 4.0), Vec3::ZERO, 720.0);
		view.lod_density = Vec4::new(1.0, 1.0, 1.0, 0.0);
		let mut selector = GrassSelector::from_view(view, &settings);
		for (lod, expected) in [(0, 8), (1, 4), (2, 2)] {
			let span = GroveVisibleSpan {
				branch_off: 0,
				branch_count: 1,
				leaf_off: 0,
				leaf_count: 0,
				lod,
			};
			let lists = selector.compact_spans(&field.blades, &field.patches, Some(&[span]));
			assert_eq!(lists.submitted, expected);
			for (lane, packed) in lists.indices[lod as usize].iter().enumerate() {
				assert_eq!(packed & 0x80000000, 0x80000000);
				assert_eq!((packed & 0x7fffffff) >> 6, 0);
				assert_eq!(packed & 63, lane as u32);
			}
		}
		selector.capacities = [3; GRASS_LOD_COUNT];
		let mut lists = CompactedLists::default();
		selector.append_site(&field.blades[0], 123, 0, (0, 1), &mut lists);
		assert_eq!(lists.submitted, 3);
		assert_eq!(lists.overflow[0], 0);
		assert!(lists.indices[0].iter().all(|packed| (packed & 0x7fffffff) >> 6 == 123));
		assert_eq!(selector.compact_spans(&field.blades, &field.patches, Some(&[])).submitted, 0);
	}

	#[test]
	fn meadow_sites_use_nested_disks_without_uploading_extra_descriptors() {
		let patch = GrassPatch::from_height_sites(7, [(Vec3::ZERO, 0.8)]).with_ground_cover(2.15);
		let settings = GrassFieldSettings::default();
		let field = GrassField::rebuild([&patch], &settings);
		assert_eq!(field.blades.len(), 1);
		let blade = &field.blades[0];
		assert_eq!(blade.palette.w, -2.15);
		assert!(patch.bounds(&settings).max.x >= 2.15);
		let selector = GrassSelector::from_view(
			look_view(Vec3::new(0.0, 1.0, 4.0), Vec3::ZERO, 720.0),
			&settings,
		);
		for (bucket, count) in [(0, 64), (1, 16), (2, 4)] {
			let mut lists = CompactedLists::default();
			selector.append_site(blade, 123, bucket, (0, 1), &mut lists);
			assert_eq!(lists.submitted, count);
			for (i, packed) in lists.indices[bucket as usize].iter().enumerate() {
				assert_eq!(*packed, 0x80000000 | (123 << 6) | i as u32);
			}
		}
	}

	#[test]
	fn lane_quotas_bound_all_invocation_orders_and_sparse_span_offsets() {
		for total in [1, 3, 257, 1000] {
			for capacity in
				[0, 1, total - 1, total, total + 3, total * 64 - 1, total * 64, total * 128]
			{
				let forward: u32 =
					(0..total).map(|i| GrassSelector::site_lane_budget(i, total, capacity)).sum();
				let reverse: u32 = (0..total)
					.rev()
					.map(|i| GrassSelector::site_lane_budget(i, total, capacity))
					.sum();
				assert_eq!(forward, capacity.min(total * 64));
				assert_eq!(forward, reverse);
			}
		}
		let patch =
			GrassPatch::from_height_sites(7, [(Vec3::ZERO, 0.8), (Vec3::X, 0.8)]).with_gpu_tufts();
		let settings = GrassFieldSettings::default();
		let field = GrassField::rebuild([&patch], &settings);
		let mut view = look_view(Vec3::new(0.0, 1.0, 4.0), Vec3::ZERO, 720.0);
		view.lod_density = Vec4::new(1.0, 1.0, 1.0, 0.0);
		let mut selector = GrassSelector::from_view(view, &settings);
		selector.capacities = [5; GRASS_LOD_COUNT];
		let mut sparse = vec![field.blades[0]; 13];
		sparse[12] = field.blades[1];
		let spans = [
			GroveVisibleSpan {
				branch_off: 12,
				branch_count: 1,
				leaf_off: 0,
				leaf_count: 0,
				lod: 0,
			},
			GroveVisibleSpan { branch_off: 3, branch_count: 1, leaf_off: 0, leaf_count: 0, lod: 0 },
		];
		let lists = selector.compact_spans(&sparse, &[], Some(&spans));
		assert_eq!(lists.submitted, 5);
		assert_eq!(lists.overflow, [0; GRASS_LOD_COUNT]);
		assert_eq!(lists.indices[0].iter().filter(|i| (**i & 0x7fffffff) >> 6 == 12).count(), 3);
		assert_eq!(lists.indices[0].iter().filter(|i| (**i & 0x7fffffff) >> 6 == 3).count(), 2);
	}

	#[test]
	fn zero_blades_submits_nothing() -> anyhow::Result<()> {
		let settings = GrassFieldSettings::default();
		let selector = GrassSelector::from_view(
			look_view(Vec3::new(0.0, 2.0, 8.0), Vec3::ZERO, 720.0),
			&settings,
		);
		let lists = selector.compact(&[], &[]);
		assert_eq!(lists.submitted, 0);
		assert_eq!(lists.triangle_count(), 0);
		Ok(())
	}

	#[test]
	fn wind_then_parting_keeps_roots_and_does_not_reapply_arch() -> anyhow::Result<()> {
		use vegetation_shaders::wesl::{
			deform_along_curve, part_along_curve, PartingCapsule, WindInputs,
		};
		let root = Vec3::new(0.18, 0.0, 2.4);
		let rest = root + Vec3::Y * 0.6;
		let wind = vegetation_shaders::wesl::wind_field(root.xz(), WindInputs::gentle_botw(0.85));
		let winded = deform_along_curve(rest, root, 1.0, wind, 0.05);
		let capsule = PartingCapsule::character(Vec3::new(0.0, 0.9, 3.15));
		let part =
			capsule.sample_world(root, Vec3::new(0.0, 0.6, 0.0), Vec3::Z, Vec3::X, 0.85, 1.6, 0.22);
		let composed = part_along_curve(winded, root, 1.0, part, 0.05);
		let rooted = part_along_curve(winded, root, 0.0, part, 0.05);
		assert_eq!(rooted, root);
		assert!(composed.distance(winded) > 0.02, "tip should swath on top of wind");
		assert!((composed.y - winded.y).abs() < 0.08, "parting must not re-arch the rest curve");
		Ok(())
	}

	#[test]
	fn overflow_is_rank_stable() -> anyhow::Result<()> {
		let mut settings = GrassFieldSettings::default();
		settings.max_per_lod = 8;
		settings.max_blades = 64;
		let patch = GrassPatch::dense_field(3, Vec3::ZERO, Vec2::splat(6.0), 0.35);
		let field = GrassField::rebuild([&patch], &settings);
		let selector = GrassSelector::from_view(
			look_view(Vec3::new(3.0, 1.5, 10.0), Vec3::new(3.0, 0.0, 3.0), 720.0),
			&settings,
		);
		let a = selector.compact(&field.blades, &field.patches);
		let b = selector.compact(&field.blades, &field.patches);
		assert_eq!(a.indices, b.indices);
		assert!(a.instance_count(0) <= 8);
		Ok(())
	}

	#[test]
	fn lod_reduces_submitted_work() -> anyhow::Result<()> {
		let settings = GrassFieldSettings::default();
		let patch = GrassPatch::dense_field(5, Vec3::ZERO, Vec2::splat(10.0), 0.4);
		let field = GrassField::rebuild([&patch], &settings);
		let near = GrassSelector::from_view(
			look_view(Vec3::new(5.0, 1.2, 6.0), Vec3::new(5.0, 0.0, 5.0), 720.0),
			&settings,
		)
		.compact(&field.blades, &field.patches);
		let far = GrassSelector::from_view(
			look_view(Vec3::new(5.0, 12.0, 70.0), Vec3::new(5.0, 0.0, 5.0), 720.0),
			&settings,
		)
		.compact(&field.blades, &field.patches);
		assert!(far.triangle_count() < near.triangle_count());
		assert!(far.instance_count(0) < near.instance_count(0));
		Ok(())
	}

	#[test]
	fn off_camera_shadow_view_keeps_casters() -> anyhow::Result<()> {
		let settings = GrassFieldSettings::default();
		let patch = GrassPatch::isolated_clump(2, Vec3::new(40.0, 0.0, 0.0), 24);
		let field = GrassField::rebuild([&patch], &settings);
		let camera = GrassSelector::from_view(
			look_view(Vec3::new(-20.0, 2.0, 0.0), Vec3::new(-40.0, 0.0, 0.0), 720.0),
			&settings,
		)
		.compact(&field.blades, &field.patches);
		let mut shadow_view =
			look_view(Vec3::new(40.0, 4.0, 12.0), Vec3::new(40.0, 0.0, 0.0), 1024.0);
		shadow_view.resolution.w = 1.0;
		let shadow =
			GrassSelector::from_view(shadow_view, &settings).compact(&field.blades, &field.patches);
		assert_eq!(camera.submitted, 0);
		assert!(shadow.submitted > 0);
		Ok(())
	}

	#[test]
	fn reduced_resolution_drops_more_work() -> anyhow::Result<()> {
		let settings = GrassFieldSettings::default();
		let patch = GrassPatch::dense_field(8, Vec3::ZERO, Vec2::splat(12.0), 0.45);
		let field = GrassField::rebuild([&patch], &settings);
		let native = GrassSelector::from_view(
			look_view(Vec3::new(6.0, 8.0, 40.0), Vec3::new(6.0, 0.0, 6.0), 1080.0),
			&settings,
		)
		.compact(&field.blades, &field.patches);
		let half = GrassSelector::from_view(
			look_view(Vec3::new(6.0, 8.0, 40.0), Vec3::new(6.0, 0.0, 6.0), 540.0),
			&settings,
		)
		.compact(&field.blades, &field.patches);
		assert!(half.submitted <= native.submitted);
		Ok(())
	}

	#[test]
	fn nine_populated_groves_keep_upright_cards_within_lane_quotas() {
		let sites = 9 * crate::population::SLOTS as u32;
		let settings = GrassFieldSettings::default();
		let quota = GrassSelector::site_lane_budget(sites - 1, sites, settings.max_per_lod);
		let cards = MAX_SITE_LANES >> (2 * crate::GRASS_LOD_CARD);
		let expected = cards as f32 * LodThresholds::grove_grass().card_density;
		// Fractional rounding leaves two or three upright blades per bed
		// before the outer fade. The ground stroke uses a separate slot.
		assert!((2.0..3.0).contains(&expected));
		assert!(quota > cards);
	}

	#[test]
	fn grove_mid_and_card_keep_a_thinned_fraction() -> anyhow::Result<()> {
		let settings = GrassFieldSettings::default();
		let patch = GrassPatch::dense_field(9, Vec3::ZERO, Vec2::splat(12.0), 0.5);
		let field = GrassField::rebuild([&patch], &settings);
		assert!(field.blades.len() > 32);
		let mut view = look_view(Vec3::new(6.0, 4.0, 20.0), Vec3::new(6.0, 0.0, 6.0), 720.0);
		let t = LodThresholds::grove_grass();
		view.lod_distances = Vec4::new(0.0, t.near_m, t.mid_m, t.card_m);
		view.lod_density =
			Vec4::new(t.near_density, t.mid_density, t.card_density, t.min_height_px);
		let selector = GrassSelector::from_view(view, &settings);
		let n = field.blades.len() as u32;
		let span = |lod| crate::grove_record::GroveVisibleSpan {
			branch_off: 0,
			branch_count: n,
			leaf_off: 0,
			leaf_count: 0,
			lod,
		};
		let mid = selector.compact_spans(&field.blades, &field.patches, Some(&[span(1)]));
		let card = selector.compact_spans(&field.blades, &field.patches, Some(&[span(2)]));
		assert!(mid.considered > 0);
		assert!(card.considered > 0);
		assert!((mid.submitted as f32) / (mid.considered as f32) < 1.0);
		assert!((card.submitted as f32) / (card.considered as f32) < 1.0);
		assert!(card.submitted < mid.submitted);
		Ok(())
	}

	#[test]
	fn culled_grove_span_list_is_zero_select_work() -> anyhow::Result<()> {
		let settings = GrassFieldSettings::default();
		let patch = GrassPatch::isolated_clump(1, Vec3::ZERO, 12);
		let field = GrassField::rebuild([&patch], &settings);
		let lists = GrassSelector::from_view(
			look_view(Vec3::new(0.0, 1.5, 6.0), Vec3::ZERO, 720.0),
			&settings,
		)
		.compact_spans(&field.blades, &field.patches, Some(&[]));
		assert_eq!(lists.considered, 0);
		assert_eq!(lists.submitted, 0);
		Ok(())
	}

	#[test]
	fn indirect_draws_reach_the_tip_of_every_template() {
		let args = CompactedLists::default().indirect_args();
		for (bucket, draw) in args.iter().enumerate() {
			let lod = GeometryLod::from_bucket(bucket as u32).expect("valid grass bucket");
			let mesh = crate::template::BladeTemplate::for_lod(lod);
			assert_eq!(draw.instance_count, 0);
			assert_eq!(draw.index_count as usize, mesh.indices.len());
			let tip = mesh.indices[draw.index_count as usize - 1];
			assert_eq!(mesh.vertices[tip as usize].t, 1.0);
		}
		// A second hard-coded index count in the GPU finalizer used to
		// truncate near and middle ribbons to five and two segments.
		assert!(!include_str!("shaders/finalize.wesl").contains("index_count"));
	}

	#[test]
	fn compact_writes_tight_indirect_args() -> anyhow::Result<()> {
		let settings = GrassFieldSettings::default();
		let patch = GrassPatch::isolated_clump(1, Vec3::ZERO, 12);
		let field = GrassField::rebuild([&patch], &settings);
		let lists = GrassSelector::from_view(
			look_view(Vec3::new(0.0, 1.5, 6.0), Vec3::ZERO, 720.0),
			&settings,
		)
		.compact(&field.blades, &field.patches);
		let args = lists.indirect_args();
		assert_eq!(args[0].index_count, GeometryLod::Near.index_count());
		assert_eq!(args[0].instance_count, lists.instance_count(0));
		assert_eq!(args[0].to_bytes().len(), 20);
		assert_eq!(
			lists.triangle_count(),
			args.iter().map(|a| a.index_count / 3 * a.instance_count).sum::<u32>()
		);
		Ok(())
	}
}
