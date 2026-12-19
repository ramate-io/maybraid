//! Rigid motion is independent of the immutable world-space source descriptors.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::layout::{pack_f32, pack_u32, pack_vec3};
use crate::{GroveId, PlantDescriptor, TreeBounds};

/// Interpolated world-space delta about the authored root. Replaying the same
/// pose is idempotent. Destruction suppresses both wood and foliage.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TreePose {
	pub translation: Vec3,
	pub rotation: Quat,
	pub destroyed: bool,
}

impl TreePose {
	pub fn transform_point(self, root: Vec3, point: Vec3) -> Vec3 {
		root + self.translation + self.rotation * (point - root)
	}

	pub(crate) fn bounds(self, plant: &PlantDescriptor, wind: f32) -> TreeBounds {
		if self.destroyed {
			return TreeBounds::empty();
		}
		let bounds = TreeBounds::from_plant(plant, wind)
			.union(TreeBounds { min: plant.aabb_min, max: plant.aabb_max });
		if self == Self::default() {
			return bounds;
		}
		let center = self.transform_point(plant.root, (bounds.min + bounds.max) * 0.5);
		let half = (bounds.max - bounds.min) * 0.5;
		let axes = Mat3::from_quat(self.rotation);
		let extent =
			axes.x_axis.abs() * half.x + axes.y_axis.abs() * half.y + axes.z_axis.abs() * half.z;
		TreeBounds { min: center - extent, max: center + extent }
	}

	// Mirrors the shader. Moving plants use the whole grove band so that
	// individual twig and leaf distances cannot invalidate retained lists.
	pub(crate) fn state(self) -> u32 {
		if self.destroyed {
			2
		} else {
			u32::from(self != Self::default())
		}
	}

	/// Tail of the plant storage record. No extra storage binding on devices
	/// already at the foliage selector's binding limit.
	pub(crate) fn bytes(self) -> [u8; 32] {
		let mut out = [0; 32];
		for (i, value) in self.rotation.to_array().into_iter().enumerate() {
			pack_f32(&mut out, 4 * i, value);
		}
		pack_vec3(&mut out, 16, self.translation);
		pack_u32(&mut out, 28, self.state());
		out
	}
}

/// Latest requested pose per visible owner and stable plant ID. Submit changes
/// before [`crate::collect_catalog_ops`] and replay on owner admission. Delayed
/// admissions retain the last request. The producer owns persistence on eviction.
#[derive(Resource, Default)]
pub struct TreePoses(pub(crate) HashMap<(GroveId, u32), TreePose>);

impl TreePoses {
	pub fn set(&mut self, id: GroveId, plant_id: u32, pose: TreePose) {
		if pose.translation.is_finite() && pose.rotation.is_normalized() {
			self.0.insert((id, plant_id), pose);
		}
	}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PoseUpload {
	pub id: GroveId,
	pub plant_id: u32,
	pub slot: u32,
	pub pose: TreePose,
	pub reselect: bool,
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{
		TreeCatalogOp, TreeField, TreeFieldSettings, TreeGroveCatalog, TreePlant, TreeRecipe,
	};
	use std::sync::Arc;

	#[test]
	fn rotation_bounds_cover_the_crown_and_root_away_from_the_origin() {
		let mut plant = PlantDescriptor::inactive().with_active().with_authored_geometry();
		plant.root = Vec3::new(130., 5., -90.);
		plant.aabb_min = plant.root - Vec3::new(3., 4., 5.);
		plant.aabb_max = plant.root + Vec3::new(6., 100., 7.);
		let pose = TreePose {
			translation: Vec3::new(2., 1., 3.),
			rotation: Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2),
			destroyed: false,
		};
		let bounds = pose.bounds(&plant, 0.5);
		assert!(bounds.contains_deformed(plant.root + pose.translation));
		assert!(bounds.contains_deformed(plant.root + pose.translation + Vec3::X * 100.));
		assert!(bounds.max.y < 14.);
		for x in [plant.aabb_min.x, plant.aabb_max.x] {
			for y in [plant.aabb_min.y, plant.aabb_max.y] {
				for z in [plant.aabb_min.z, plant.aabb_max.z] {
					assert!(bounds
						.contains_deformed(pose.transform_point(plant.root, Vec3::new(x, y, z))));
				}
			}
		}
		assert_eq!(&pose.bytes()[16..20], &2f32.to_le_bytes());
		assert_eq!(&pose.bytes()[28..32], &1u32.to_le_bytes());
		assert_eq!(&plant.to_std430_bytes()[96..], &TreePose::default().bytes());
	}

	#[test]
	fn delayed_admission_motion_detail_swap_and_retirement() -> anyhow::Result<()> {
		let a = TreePlant::generate(11, 0, Vec3::ZERO, Vec3::Y, 1., &TreeRecipe::storybook());
		let b = TreePlant::generate(11, 1, Vec3::Z * 12., Vec3::Y, 1., &TreeRecipe::storybook());
		let id = GroveId(19);
		let plant = b.descriptor.plant_id;
		let pack = |plants| {
			TreeField::from_plants(plants, &TreeFieldSettings::default())
				.map(Arc::new)
				.map_err(anyhow::Error::msg)
		};
		let field = pack(vec![a.clone(), b.clone()])?;
		let digest = field.descriptor_digest();
		let admit = |field| TreeCatalogOp::Admit { id, field, truncated_plants: 0 };
		let mut catalog = TreeGroveCatalog::render();
		let mut poses = TreePoses::default();
		let mut pose = TreePose { translation: Vec3::X * 100., ..Default::default() };
		poses.set(id, plant, pose);
		let delayed = catalog.apply([admit(field.clone())], 0).leftover;
		catalog.apply_poses(&mut poses, Some(&delayed), 0.5);
		assert_eq!(catalog.pose_upload_bytes(), 0);
		catalog.apply(delayed, 1);
		catalog.apply_poses(&mut poses, None, 0.5);
		assert_eq!(catalog.pose_upload_bytes(), 32);
		assert_eq!(catalog.pose_uploads[0].slot, 1);
		assert!(catalog.pose_uploads[0].reselect);
		assert!(catalog.active_bounds().is_some_and(|(_, max)| max.x > 100.));
		let generation = catalog.generation;

		catalog.apply([], 1);
		poses.set(id, plant, pose);
		catalog.apply_poses(&mut poses, None, 0.5);
		assert_eq!(catalog.pose_upload_bytes(), 0);
		pose.rotation = Quat::from_rotation_z(0.17);
		poses.set(id, plant, pose);
		pose.rotation = Quat::from_rotation_z(0.35);
		poses.set(id, plant, pose);
		catalog.apply_poses(&mut poses, None, 0.5);
		assert_eq!(catalog.pose_upload_bytes(), 32);
		assert_eq!(catalog.pose_uploads[0].pose, pose);
		assert!(!catalog.pose_uploads[0].reselect);
		assert!(catalog.last_uploads.is_empty());
		assert_eq!(catalog.generation, generation);
		assert_eq!(field.descriptor_digest(), digest);
		assert!(catalog.source(id).is_some_and(|arc| Arc::ptr_eq(arc, &field)));

		catalog.apply([admit(pack(vec![b, a])?)], 1);
		catalog.apply_poses(&mut poses, None, 0.5);
		let source = catalog.sources().next().ok_or_else(|| anyhow::anyhow!("missing detail"))?;
		assert_eq!(source.poses, &[pose, TreePose::default()]);
		assert_eq!(catalog.pose_uploads[0].slot, source.plant_off);

		catalog.apply([TreeCatalogOp::Retire { id }, admit(field)], 1);
		catalog.apply_poses(&mut poses, None, 0.5);
		assert_eq!(catalog.pose_upload_bytes(), 0);
		assert!(catalog.sources().all(|source| source.poses.is_empty()));
		Ok(())
	}
}
