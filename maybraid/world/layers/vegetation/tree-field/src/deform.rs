//! CPU evaluation of deformed branch/leaf attachments. Matches the wood/foliage shaders.

use bevy::math::{Vec2, Vec3};
use vegetation_shaders::wesl::{
	attachment_frame, branch_rest_sample, deform_along_curve, leaf_surface_vertex, CurveSample,
	LocalFrame,
};

use crate::layout::{BranchDescriptor, LeafDescriptor, PlantDescriptor};

/// Bounded parent walk (max depth 3 + trunk). No recursive shader traversal.
pub const MAX_ATTACH_HOPS: u32 = 5;

impl PlantDescriptor {
	pub fn authored_wind(self, rest: Vec3, wind: Vec2) -> Vec3 {
		let h = ((rest.y - self.root.y) / (self.aabb_max.y - self.root.y).max(1.0)).clamp(0.0, 1.0);
		let compliance = if self.species < 2.5 {
			1.0
		} else if self.species < 4.5 {
			0.55
		} else {
			0.70
		};
		rest + Vec3::new(wind.x, -wind.length() * 0.08, wind.y) * (h * h * compliance)
	}
}

impl BranchDescriptor {
	/// Rest sample in the branch's authored space (world for a trunk, parent-local otherwise).
	pub fn rest_sample(self, t: f32) -> CurveSample {
		branch_rest_sample(self.p0, self.p1, self.p2, t)
	}

	/// World-space sample after composing parent attachments and wood stiffness.
	pub fn world_sample(
		self,
		branches: &[BranchDescriptor],
		plant: &PlantDescriptor,
		t: f32,
		wind_xz: Vec2,
	) -> CurveSample {
		if plant.is_authored() {
			let delta = self.p2 - self.p0;
			let a = if self.tangent_start.length_squared() > 1e-12 {
				self.tangent_start
			} else {
				delta
			};
			let b =
				if self.tangent_end.length_squared() > 1e-12 { self.tangent_end } else { delta };
			let sample = |t: f32| {
				let t2 = t * t;
				let t3 = t2 * t;
				let rest = self.p0 * (2.0 * t3 - 3.0 * t2 + 1.0)
					+ a * (t3 - 2.0 * t2 + t)
					+ self.p2 * (-2.0 * t3 + 3.0 * t2)
					+ b * (t3 - t2);
				plant.authored_wind(rest, wind_xz)
			};
			let position = sample(t);
			let mut tangent = self.p0 * (6.0 * t * t - 6.0 * t)
				+ a * (3.0 * t * t - 4.0 * t + 1.0)
				+ self.p2 * (-6.0 * t * t + 6.0 * t)
				+ b * (3.0 * t * t - 2.0 * t);
			let height = (plant.aabb_max.y - plant.root.y).max(1.0);
			// Rest-space derivative of the same shared deformation field.
			let rest = self.p0 * (2.0 * t * t * t - 3.0 * t * t + 1.0)
				+ a * (t * t * t - 2.0 * t * t + t)
				+ self.p2 * (-2.0 * t * t * t + 3.0 * t * t)
				+ b * (t * t * t - t * t);
			let h = (rest.y - plant.root.y) / height;
			if h > 0.0 && h < 1.0 {
				let compliance = if plant.species < 2.5 {
					1.0
				} else if plant.species < 4.5 {
					0.55
				} else {
					0.70
				};
				tangent += Vec3::new(wind_xz.x, -wind_xz.length() * 0.08, wind_xz.y)
					* (2.0 * h / height * compliance * tangent.y);
			}
			let frame = vegetation_shaders::wesl::stable_frame(tangent, Vec3::Y);
			return CurveSample { position, tangent: frame.along, frame };
		}
		let mut chain = [self; 5];
		let mut hops = 1u32;
		let mut current = self;
		while !current.is_trunk() && hops < MAX_ATTACH_HOPS {
			let Some(parent) = branches.get(current.parent_index as usize).copied() else {
				break;
			};
			chain[hops as usize] = parent;
			hops += 1;
			current = parent;
		}
		let trunk = chain[(hops - 1) as usize];
		let trunk_t = if hops == 1 { t } else { chain[(hops - 2) as usize].parent_t };
		let mut sample = deform_trunk(trunk, trunk.p0, trunk_t, wind_xz);
		if hops == 1 {
			return sample;
		}
		for i in (0..hops - 1).rev() {
			let child = chain[i as usize];
			let child_t = if i == 0 { t } else { chain[i as usize - 1].parent_t };
			sample = deform_child(child, child_t, sample, wind_xz);
		}
		sample
	}

	/// Count the parent walk this branch takes, including itself. Capped at [`MAX_ATTACH_HOPS`].
	pub fn attachment_hops(self, branches: &[BranchDescriptor]) -> u32 {
		let mut hops = 1u32;
		let mut current = self;
		while !current.is_trunk() && hops < MAX_ATTACH_HOPS {
			let Some(parent) = branches.get(current.parent_index as usize).copied() else {
				break;
			};
			hops += 1;
			current = parent;
		}
		hops
	}
}

impl LeafDescriptor {
	pub fn world_base(
		self,
		branches: &[BranchDescriptor],
		plant: &PlantDescriptor,
		wind_xz: Vec2,
	) -> (Vec3, LocalFrame) {
		if self.is_authored() {
			return (
				self.origin,
				LocalFrame {
					across: self.axis_x.normalize_or(Vec3::X),
					along: self.axis_y.normalize_or(Vec3::Y),
					facing: self.axis_z.normalize_or(Vec3::Z),
				},
			);
		}
		let Some(parent) = branches.get(self.parent_branch as usize).copied() else {
			return (plant.root, LocalFrame::from_tangent(plant.up, Vec3::Y));
		};
		let sample = parent.world_sample(branches, plant, self.attach_t, wind_xz);
		(sample.position, attachment_frame(sample, self.twist))
	}

	pub fn world_vertex(
		self,
		branches: &[BranchDescriptor],
		plant: &PlantDescriptor,
		wind_xz: Vec2,
		u: f32,
		v: f32,
	) -> Vec3 {
		let (origin, frame) = self.world_base(branches, plant, wind_xz);
		leaf_surface_vertex(origin, frame, self.size_m, u, v, self.fold)
	}
}

fn deform_trunk(branch: BranchDescriptor, root: Vec3, t: f32, wind_xz: Vec2) -> CurveSample {
	let rest = branch.rest_sample(t);
	let position = deform_along_curve(rest.position, root, t, wind_xz, branch.stiffness);
	let rest_hi = branch.rest_sample((t + 0.02).min(1.0));
	let hi =
		deform_along_curve(rest_hi.position, root, (t + 0.02).min(1.0), wind_xz, branch.stiffness);
	let tangent = hi - position;
	let frame = vegetation_shaders::wesl::stable_frame(tangent, Vec3::Y);
	CurveSample { position, tangent: frame.along, frame }
}

fn deform_child(
	branch: BranchDescriptor,
	t: f32,
	parent_sample: CurveSample,
	wind_xz: Vec2,
) -> CurveSample {
	let attach = attachment_frame(parent_sample, branch.twist);
	let local = branch.rest_sample(t);
	let rest_world = parent_sample.position
		+ attach.across * local.position.x
		+ attach.along * local.position.y
		+ attach.facing * local.position.z;
	let position =
		deform_along_curve(rest_world, parent_sample.position, t, wind_xz, branch.stiffness);
	let local_hi = branch.rest_sample((t + 0.02).min(1.0));
	let rest_hi = parent_sample.position
		+ attach.across * local_hi.position.x
		+ attach.along * local_hi.position.y
		+ attach.facing * local_hi.position.z;
	let hi = deform_along_curve(
		rest_hi,
		parent_sample.position,
		(t + 0.02).min(1.0),
		wind_xz,
		branch.stiffness,
	);
	let frame = vegetation_shaders::wesl::stable_frame(hi - position, Vec3::Y);
	CurveSample { position, tangent: frame.along, frame }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn connected_hermite_segments_share_endpoint_tangent_and_wind() {
		let mut plant = PlantDescriptor::inactive().with_authored_geometry();
		plant.aabb_max = Vec3::splat(12.0);
		plant.species = 1.0;
		let tangent = Vec3::new(3.0, 4.0, 0.0);
		let a = BranchDescriptor {
			p0: Vec3::ZERO,
			p2: Vec3::new(0.0, 5.0, 0.0),
			root_radius_m: 0.4,
			tip_radius_m: 0.3,
			..Default::default()
		}
		.with_tangents(Vec3::Y * 5.0, tangent);
		let b = BranchDescriptor {
			p0: a.p2,
			p2: Vec3::new(5.0, 8.0, 0.0),
			root_radius_m: 0.3,
			tip_radius_m: 0.1,
			..Default::default()
		}
		.with_tangents(tangent, Vec3::X * 5.0);
		for wind in [Vec2::ZERO, Vec2::new(0.6, 0.2), Vec2::new(-0.4, -0.3)] {
			let end = a.world_sample(&[], &plant, 1.0, wind);
			let start = b.world_sample(&[], &plant, 0.0, wind);
			assert!((end.position - start.position).length() < 1e-5);
			assert!(end.tangent.dot(start.tangent) > 0.999);
			assert_eq!(a.world_sample(&[], &plant, 0.0, wind).position, Vec3::ZERO);
			for branch in [a, b] {
				let (min, max) = branch.authored_bounds();
				for i in 0..=100 {
					let point = branch.world_sample(&[], &plant, i as f32 / 100.0, wind).position;
					let pad = Vec3::splat(wind.length() * 1.2);
					assert!(point.cmpge(min - pad).all() && point.cmple(max + pad).all());
				}
			}
		}
	}

	#[test]
	fn hanging_spray_envelope_handles_rotated_nonuniform_frames() {
		use crate::{HANGING_LOCAL_MAX, HANGING_LOCAL_MIN, LEAF_GEOMETRY_HANGING};
		// Analytic extrema: rachis bow, paired blade span, sweep and fold. No CPU
		// centerline or foliage mesh is generated by the production descriptor path.
		let horizontal_max = 0.10 + 0.14 + 0.05 + 0.18 + 0.18 * 0.25 + 0.012;
		assert!(horizontal_max < HANGING_LOCAL_MAX.x);
		assert!(-1.0 - 0.075 >= HANGING_LOCAL_MIN.y);
		assert!(-0.075 * 0.48 + 0.045 <= HANGING_LOCAL_MAX.y);
		let rotation = bevy::math::Quat::from_rotation_y(0.73);
		let leaf = LeafDescriptor::authored(
			0,
			0,
			9,
			LEAF_GEOMETRY_HANGING,
			Vec3::new(4.0, 12.0, -2.0),
			rotation * Vec3::X * 2.7,
			Vec3::Y * 8.0,
			rotation * Vec3::Z * 1.6,
			Vec3::ONE,
		);
		let (min, max) = leaf.world_kit_bounds();
		for x in [HANGING_LOCAL_MIN.x, HANGING_LOCAL_MAX.x] {
			for y in [HANGING_LOCAL_MIN.y, HANGING_LOCAL_MAX.y] {
				for z in [HANGING_LOCAL_MIN.z, HANGING_LOCAL_MAX.z] {
					let world = leaf.origin + leaf.axis_x * x + leaf.axis_y * y + leaf.axis_z * z;
					assert!(world.cmpge(min - Vec3::splat(1e-5)).all());
					assert!(world.cmple(max + Vec3::splat(1e-5)).all());
				}
			}
		}
		for (segments, rows, lod) in
			[(6, 8, crate::WoodLod::Near), (4, 4, crate::WoodLod::Mid), (2, 2, crate::WoodLod::Far)]
		{
			assert!(3 * (segments * 6 + rows * 12) <= crate::LeafTemplate::index_count_for(lod));
		}
	}

	#[test]
	fn analytic_palm_endpoints_and_rotated_leaflet_envelope_are_bounded() {
		use crate::{PalmFrondParameters, MAX_PALM_LEAFLET_PAIRS};
		let p = PalmFrondParameters {
			origin: Vec3::new(4.0, 9.0, 2.0),
			axis_x: Vec3::new(2.0, 0.0, 1.0),
			axis_y: Vec3::new(0.3, 1.0, 0.0),
			axis_z: Vec3::new(0.5, 0.0, 3.0),
			length: 6.0,
			width: 0.8,
			arch_lift: 2.0,
			droop: 4.0,
			twist: 2.0,
			leaflet_count: 16,
			leaflet_length_scale: 3.2,
		};
		let leaf = LeafDescriptor::palm_frond(0, 0, 7, p, Vec3::ONE);
		assert!(p.leaflet_count <= MAX_PALM_LEAFLET_PAIRS);
		assert_eq!(leaf.palm_spine(0.0), p.origin);
		assert!(
			(leaf.palm_spine(1.0) - (p.origin + p.axis_x * p.length - p.axis_y * p.droop)).length()
				< 1e-5
		);
		let (min, max) = leaf.world_kit_bounds();
		for i in 0..=100 {
			let t = i as f32 / 100.0;
			let right = p.axis_z * (p.twist * t).cos() + p.axis_y * (p.twist * t).sin();
			let span = p.width * 0.5 * p.leaflet_length_scale * 1.1;
			for side in [-1.0, 1.0] {
				let blade =
					right * (side * span) + p.axis_x * (span * 0.32) - p.axis_y * (span * 0.26);
				for point in [
					leaf.palm_spine(t) + blade,
					leaf.palm_spine(t) + blade * 0.46
						- p.axis_y * (span * 0.020)
						- p.axis_x * (span * 0.19),
					leaf.palm_spine(t) + blade * 0.46 - p.axis_y * (span * 0.020)
						+ p.axis_x * (span * 0.19),
				] {
					assert!(
						point.cmpge(min - Vec3::splat(1e-5)).all()
							&& point.cmple(max + Vec3::splat(1e-5)).all()
					);
				}
			}
		}
	}
	use crate::recipe::TreeRecipe;
	use crate::topology::TreePlant;
	use bevy::math::Vec3Swizzles;
	use vegetation_shaders::wesl::{wind_field, WindInputs};

	#[test]
	fn authored_kit_vertices_preserve_affine_pose_and_bounds() {
		use crate::{
			LeafTemplate, WoodLod, LEAF_GEOMETRY_BALL, LEAF_GEOMETRY_FROND_SEGMENT,
			LEAF_GEOMETRY_FROND_TIP, LEAF_GEOMETRY_LAYERED_BALL,
		};
		let mut counts = Vec::new();
		for geometry in [
			LEAF_GEOMETRY_BALL,
			LEAF_GEOMETRY_LAYERED_BALL,
			LEAF_GEOMETRY_FROND_SEGMENT,
			LEAF_GEOMETRY_FROND_TIP,
		] {
			let leaf = LeafDescriptor::authored(
				0,
				0,
				12,
				geometry,
				Vec3::new(4.0, 11.0, -3.0),
				Vec3::Z * 5.0,
				Vec3::new(3.0, -2.0, 0.0),
				Vec3::X,
				Vec3::ONE,
			);
			let (min, max) = leaf.world_kit_bounds();
			for lod in [WoodLod::Near, WoodLod::Mid, WoodLod::Far] {
				for index in 0..LeafTemplate::index_count_for(lod) {
					let (local, _) =
						crate::foliage_kits::foliage_kit(geometry, lod.bucket(), index);
					let actual = leaf.world_kit_vertex(lod, index);
					let expected = leaf.origin
						+ leaf.axis_x * local.x
						+ leaf.axis_y * local.y
						+ leaf.axis_z * local.z;
					assert!((actual - expected).length() < 1e-5);
					assert!(actual.cmpge(min - Vec3::splat(1e-5)).all());
					assert!(actual.cmple(max + Vec3::splat(1e-5)).all());
				}
			}
			counts.push(leaf.world_kit_vertex(WoodLod::Near, 4));
		}
		assert_ne!(counts[0], counts[1], "cheap and layered ball preserve distinct kits");
		assert_ne!(counts[2], counts[3], "frond segment and tip preserve distinct silhouettes");
	}

	#[test]
	fn imported_root_branch_keeps_its_authored_anchor() {
		let plant = TreePlant::generate(1, 0, Vec3::ZERO, Vec3::Y, 1., &TreeRecipe::storybook());
		let mut branch = plant.branches[0];
		branch.p0 += Vec3::new(4., 9., -2.);
		branch.p1 += Vec3::new(4., 9., -2.);
		branch.p2 += Vec3::new(4., 9., -2.);
		branch.stiffness = 1.;
		let sample = branch.world_sample(&[branch], &plant.descriptor, 0., Vec2::new(3., 1.));
		assert!((sample.position - branch.p0).length() < 1e-4);
	}

	#[test]
	fn child_stays_welded_through_gusts() -> anyhow::Result<()> {
		let plant = TreePlant::generate(
			5,
			0,
			Vec3::new(3.0, 0.0, -2.0),
			Vec3::Y,
			1.0,
			&TreeRecipe::storybook(),
		);
		let wind = wind_field(plant.descriptor.root.xz(), WindInputs::botw_gust(1.85));
		for branch in &plant.branches {
			if branch.is_trunk() {
				continue;
			}
			let parent = plant.branches[branch.parent_index as usize];
			let attach =
				parent.world_sample(&plant.branches, &plant.descriptor, branch.parent_t, wind);
			let child_root = branch.world_sample(&plant.branches, &plant.descriptor, 0.0, wind);
			assert!(
				(child_root.position - attach.position).length() < 0.12,
				"child detached {} from parent {}",
				(child_root.position - attach.position).length(),
				branch.branch_id
			);
		}
		Ok(())
	}

	#[test]
	fn leaf_bases_stay_on_the_parent_curve() -> anyhow::Result<()> {
		let plant = TreePlant::generate(8, 2, Vec3::ZERO, Vec3::Y, 1.0, &TreeRecipe::storybook());
		let wind = wind_field(Vec2::ZERO, WindInputs::gentle_botw(0.85));
		for leaf in &plant.leaves {
			let (origin, _) = leaf.world_base(&plant.branches, &plant.descriptor, wind);
			let parent = plant.branches[leaf.parent_branch as usize];
			let sample =
				parent.world_sample(&plant.branches, &plant.descriptor, leaf.attach_t, wind);
			assert!((origin - sample.position).length() < 1e-3);
		}
		Ok(())
	}

	#[test]
	fn trunk_root_stays_pinned() -> anyhow::Result<()> {
		let plant = TreePlant::generate(
			1,
			0,
			Vec3::new(-4.0, 1.0, 6.0),
			Vec3::Y,
			1.0,
			&TreeRecipe::leafless_storybook(),
		);
		let trunk = plant.branches[0];
		let wind = Vec2::new(3.0, 1.0);
		let root = trunk.world_sample(&plant.branches, &plant.descriptor, 0.0, wind);
		assert!((root.position - plant.descriptor.root).length() < 1e-4);
		Ok(())
	}

	#[test]
	fn grove_patch_attachment_stays_within_hop_budget() -> anyhow::Result<()> {
		use crate::patch::TreePatch;
		let patch = TreePatch::grove(9, Vec3::ZERO, Vec2::splat(36.0), 12.0);
		for plant in patch.plants() {
			assert!(plant.attachment_is_bounded());
			for branch in &plant.branches {
				assert!(branch.attachment_hops(&plant.branches) <= MAX_ATTACH_HOPS);
				assert!(branch.depth <= crate::topology::MAX_BRANCH_DEPTH);
			}
		}
		Ok(())
	}

	#[test]
	fn degenerate_frames_stay_unit_and_welded() -> anyhow::Result<()> {
		let plant =
			TreePlant::generate(2, 0, Vec3::ZERO, Vec3::Y, 1.0, &TreeRecipe::leafless_storybook());
		let wind = Vec2::ZERO;
		for branch in &plant.branches {
			let sample = branch.world_sample(&plant.branches, &plant.descriptor, 0.5, wind);
			assert!((sample.frame.along.length() - 1.0).abs() < 1e-3);
			assert!((sample.frame.across.length() - 1.0).abs() < 1e-3);
			let near_tip = branch.world_sample(&plant.branches, &plant.descriptor, 0.999, wind);
			assert!(near_tip.frame.along.length() > 0.5);
		}
		Ok(())
	}
}
