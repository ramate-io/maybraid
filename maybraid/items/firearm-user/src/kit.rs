//! Catalog [`FirearmSpec`] → assembled [`FirearmKit`], with authored relic surfaces.

use character_items::{
	FirearmBarrel, FirearmGrip, FirearmKitSpec, FirearmMesh, FirearmSight, FirearmSpec,
	FirearmStock, FirearmTriggerBox,
};
use firearms::{
	BarrelMesh, BodyMesh, FirearmComponents, FirearmKit, GripMesh, Layers, PartNode, RigNode,
	SightMesh, StockMesh, TriggerBoxMesh,
};
use lod::scene::LodSceneLevel;

/// Inventory kit shared by held weapons, menu previews and HUD captures.
/// Keep the receiver and accessory IDs for the rig and gameplay stats only.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GeneratedFirearm {
	pub spec: FirearmSpec,
	pub kit: FirearmKit,
}

impl GeneratedFirearm {
	pub fn from_spec(spec: FirearmSpec) -> Self {
		Self { spec, kit: kit_from_spec(spec) }
	}

	/// Every relic has a visible barrel, even for a receiver rolled without one.
	pub fn icon_pose(self) -> firearms::FirearmPose {
		let mut pose = self.kit.icon_pose();
		pose.barrel = firearms::pose::BoneFit::BIND;
		pose
	}
}

/// Map a rolled catalog spec onto the combat [`FirearmKit`].
pub fn kit_from_spec(spec: FirearmSpec) -> FirearmKit {
	kit_from_parts(spec.kit)
}

fn kit_from_parts(kit: FirearmKitSpec) -> FirearmKit {
	FirearmKit {
		body: match kit.body {
			FirearmMesh::Bullpup => BodyMesh::Bullpup,
			FirearmMesh::Silopup => BodyMesh::Silopup,
			FirearmMesh::Reltor => BodyMesh::Reltor,
			FirearmMesh::Samsonist => BodyMesh::Samsonist,
			FirearmMesh::Snailer => BodyMesh::Snailer,
		},
		barrel: match kit.barrel {
			FirearmBarrel::None => BarrelMesh::None,
			FirearmBarrel::Bullpup => BarrelMesh::Bullpup,
			FirearmBarrel::Laznard => BarrelMesh::Laznard,
		},
		trigger_box: match kit.trigger_box {
			FirearmTriggerBox::None => TriggerBoxMesh::None,
			FirearmTriggerBox::Keelripe => TriggerBoxMesh::Keelripe,
			FirearmTriggerBox::Paddle => TriggerBoxMesh::Paddle,
			FirearmTriggerBox::Reltor => TriggerBoxMesh::Reltor,
		},
		grip: match kit.grip {
			FirearmGrip::None => GripMesh::None,
			FirearmGrip::BumpHandle => GripMesh::BumpHandle,
		},
		stock: match kit.stock {
			FirearmStock::None => StockMesh::None,
		},
		sight: match kit.sight {
			FirearmSight::None => SightMesh::None,
			FirearmSight::Holorand => SightMesh::Holorand,
			FirearmSight::Leskop => SightMesh::Leskop,
		},
	}
}

impl FirearmComponents for GeneratedFirearm {
	fn rig_nodes_for_level(&self, level: LodSceneLevel) -> Layers<RigNode> {
		self.kit.rig_nodes_for_level(level)
	}

	fn body_nodes_for_level(&self, _: LodSceneLevel) -> Layers<PartNode> {
		Layers::from_labeled(
			"body",
			vec![PartNode::body(self.spec.label(), self.spec.path()).with_asset_material()],
		)
	}

	fn barrel_nodes_for_level(&self, _: LodSceneLevel) -> Layers<PartNode> {
		let house = self.spec.label();
		Layers::from_labeled(
			"barrel",
			vec![PartNode::barrel(house, format!("items/guns/relics/{house}-barrel.glb"))
				.with_asset_material()],
		)
	}

	// The grip and trigger are modeled into the receiver.
	fn trigger_box_nodes_for_level(&self, _: LodSceneLevel) -> Layers<PartNode> {
		Layers::new()
	}

	fn grip_nodes_for_level(&self, _: LodSceneLevel) -> Layers<PartNode> {
		Layers::new()
	}

	fn stock_nodes_for_level(&self, _: LodSceneLevel) -> Layers<PartNode> {
		Layers::new()
	}

	fn sight_nodes_for_level(&self, _: LodSceneLevel) -> Layers<PartNode> {
		let house = self.spec.label();
		let cut = if self.kit.sight == SightMesh::Leskop { "scope" } else { "open" };
		Layers::from_labeled(
			"sight",
			vec![PartNode::sight(house, format!("items/guns/relics/{house}-{cut}.glb"), 0.10)
				.with_asset_material()],
		)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use character_items::firearm::Finish;
	use firearms::{SocketRef, StockMesh};

	#[test]
	fn kit_mapping_preserves_bullpup_concept_slots() {
		let kit = kit_from_spec(FirearmSpec::from_mesh(FirearmMesh::Bullpup));
		assert_eq!(kit.body, BodyMesh::Bullpup);
		assert_eq!(kit.barrel, BarrelMesh::Bullpup);
		assert_eq!(kit.grip, GripMesh::BumpHandle);
	}

	#[test]
	fn kit_mapping_preserves_holorand_sight() {
		let mut spec = FirearmSpec::from_mesh(FirearmMesh::Bullpup);
		spec.kit.sight = FirearmSight::Holorand;
		let kit = kit_from_spec(spec);
		assert_eq!(kit.sight, SightMesh::Holorand);
	}

	#[test]
	fn kit_mapping_preserves_reltor_trigger_box() {
		let kit = kit_from_spec(FirearmSpec::from_mesh(FirearmMesh::Reltor));
		assert_eq!(kit.body, BodyMesh::Reltor);
		assert_eq!(kit.trigger_box, TriggerBoxMesh::Reltor);
	}

	#[test]
	fn mesh_only_kits_use_complete_relics_even_without_rolled_barrels() {
		for &body in FirearmMesh::VALUES {
			let gun = GeneratedFirearm::from_spec(FirearmSpec::from_mesh(body));
			assert!(gun.spec.path().starts_with("items/guns/relics/"));
			assert_eq!(gun.icon_pose().barrel.length, firearms::pose::BoneFit::BIND.length);
			assert!(gun.grip_nodes_for_level(LodSceneLevel::High).flatten().is_empty());
			assert!(gun.trigger_box_nodes_for_level(LodSceneLevel::High).flatten().is_empty());
		}
	}

	#[test]
	fn icon_pose_collapses_empty_stock() {
		let rolled = GeneratedFirearm::from_spec(FirearmSpec::from_mesh(FirearmMesh::Snailer));
		assert_eq!(rolled.kit.stock, StockMesh::None);
		assert_eq!(rolled.icon_pose().stock.length, 0.0);
	}

	#[test]
	fn all_finishes_mount_an_open_frame_or_the_rolled_scope() {
		for finish in Finish::ALL {
			for roll in [FirearmSight::None, FirearmSight::Holorand, FirearmSight::Leskop] {
				let mut spec = FirearmSpec::from_mesh(FirearmMesh::Bullpup);
				spec.finish = finish;
				spec.kit.sight = roll;
				let rolled = GeneratedFirearm::from_spec(spec);
				let level = LodSceneLevel::High;
				let cut = if roll == FirearmSight::Leskop { "scope" } else { "open" };
				for (part, parts) in [
					("body", rolled.body_nodes_for_level(level)),
					("barrel", rolled.barrel_nodes_for_level(level)),
					(cut, rolled.sight_nodes_for_level(level)),
				] {
					let path = format!("items/guns/relics/{}-{part}.glb", finish.label());
					let nodes = parts.flatten();
					assert_eq!(nodes.len(), 1);
					assert_eq!(nodes[0].scene.path, path);
					assert!(nodes[0].material.is_none());
					assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
						.join("../../assets")
						.join(path)
						.is_file());
				}
				assert_eq!(rolled.spec.kit.sight, roll);
			}
		}
	}

	#[test]
	fn holorand_keeps_the_kit_sight_socket_and_rest_scale() {
		let mut spec = FirearmSpec::from_mesh(FirearmMesh::Bullpup);
		spec.kit.sight = FirearmSight::Holorand;
		let rolled = GeneratedFirearm::from_spec(spec);
		let sights = rolled.sight_nodes_for_level(LodSceneLevel::High).flatten();
		assert_eq!(
			sights[0].socket,
			Some(SocketRef::bone("sight_socket").with_local(bevy::prelude::Transform::from_scale(
				bevy::prelude::Vec3::splat(SightMesh::Holorand.rest_scale())
			)))
		);
	}
}
