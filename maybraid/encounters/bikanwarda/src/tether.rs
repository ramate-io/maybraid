//! The encounter's pillar-to-leg tether, with one skeleton for motion and hits.

use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use bikanwarda_character::{anchors::names::CHAIN_ANCHOR_NEG_Z, BikanwardaChainAnchor};
use damage::Health;
use doric_column::placeholder::DoricColumnPlaceholderPlugin;
use material_ref::MaterialRefRoot;
use world_materials::chain::{
	mythical_chain_ref_with, skinned_tube_mesh_with_joints, ChainFlowStyle, ChainHalo,
	ContinuousTubeSpec, MythicalChainScalars, OwnedChainMaterial, DEFAULT_SEED,
};

use crate::chains::{
	spawn_chain_colliders, update_chain_joints, ChainAnchor, ChainColliderConfig, ChainEndpoint,
	ChainMotion, ChainRoot, ChainTensionMode,
};
use crate::locomotion::BOSS_TETHER_RADIUS;
use crate::presentation::{
	attach_column_visual, ground_column, BossActor, BossColumnVisual, BossEncounterRoot,
};

const LINK_COUNT: u16 = 10;
const TETHER_RADIUS: f32 = 0.075;

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct BossTetherChain;

/// Orient the tube cross-sections along its moving centerline.
#[derive(Component)]
pub(crate) struct FollowChainTangent;

#[derive(Component)]
struct RearLegSocket {
	actor: Entity,
	bone: Option<Entity>,
}

/// Use the animated shin from the Epiphant rig when its scene is ready. The
/// actor-owned rear anchor supplies a pose during scene loading.
fn follow_rear_leg(
	children: Query<&Children>,
	bones: Query<(&Name, &GlobalTransform), Without<RearLegSocket>>,
	actors: Query<&GlobalTransform, Without<RearLegSocket>>,
	mut sockets: Query<(&mut RearLegSocket, &Transform, &mut GlobalTransform)>,
) {
	for (mut socket, local, mut pose) in &mut sockets {
		if socket.bone.is_none_or(|bone| !bones.contains(bone)) {
			socket.bone = children.iter_descendants(socket.actor).find(|&bone| {
				bones.get(bone).is_ok_and(|(name, _)| name.as_str() == "posterior_shin.L")
			});
		}
		if let Some((_, joint)) = socket.bone.and_then(|bone| bones.get(bone).ok()) {
			*pose = *joint;
		} else if let Ok(actor) = actors.get(socket.actor) {
			*pose = actor.mul_transform(*local);
		}
	}
}

pub fn spawn_tether_chain(
	mut commands: Commands,
	hosts: Query<
		(Entity, &BossActor, &Children),
		(With<BossEncounterRoot>, Without<BossTetherChain>),
	>,
	children: Query<&Children>,
	columns: Query<&BossColumnVisual>,
	boss_anchors: Query<&BikanwardaChainAnchor>,
	meshes: Option<ResMut<Assets<Mesh>>>,
	bindposes: Option<ResMut<Assets<SkinnedMeshInverseBindposes>>>,
) {
	let mut meshes = meshes;
	let mut bindposes = bindposes;
	for (host, actor, parts) in &hosts {
		let Some(column) = parts.iter().find_map(|part| columns.get(part).ok()) else {
			continue;
		};
		let start = column.tether_socket;
		let end = children.iter_descendants(actor.0).find(|&entity| {
			boss_anchors.get(entity).is_ok_and(|anchor| anchor.name == CHAIN_ANCHOR_NEG_Z)
		});
		let Some(end) = end else {
			continue;
		};

		let chain = commands
			.spawn((
				Name::new("boss-spiritual-tether"),
				BossTetherChain,
				FollowChainTangent,
				// Keep the low-slung rope above level ground even at full extension.
				ChainMotion { mode: ChainTensionMode::Catenary { sag_ratio: 36 }, active: true },
				Health::from_max(500.0),
				Transform::IDENTITY,
				Visibility::Inherited,
				ChildOf(host),
			))
			.id();
		let joints: Vec<_> = (0..LINK_COUNT)
			.map(|index| {
				commands
					.spawn((
						Name::new(format!("tether-joint-{index}")),
						Transform::IDENTITY,
						Visibility::Inherited,
						ChildOf(chain),
					))
					.id()
			})
			.collect();
		commands.entity(chain).insert(ChainRoot {
			link_count: u32::from(LINK_COUNT),
			rest_length_m: BOSS_TETHER_RADIUS,
			joint_entities: joints.clone(),
		});
		if let (Some(meshes), Some(bindposes)) = (meshes.as_deref_mut(), bindposes.as_deref_mut()) {
			let spec = ContinuousTubeSpec {
				radius: TETHER_RADIUS,
				length: BOSS_TETHER_RADIUS,
				..default()
			};
			let (mesh, inverses) = skinned_tube_mesh_with_joints(spec, LINK_COUNT);
			let material = mythical_chain_ref_with(
				MythicalChainScalars::default()
					.with_link_count(f32::from(LINK_COUNT))
					.with_spiritual()
					.with_flow(ChainFlowStyle {
						speed_mps: 4.5,
						wavelength_m: 4.7,
						baseline: 0.62,
						peak: 1.45,
						halo_width_m: 0.062,
						halo_gain: 1.06,
					}),
				DEFAULT_SEED,
			);
			commands.spawn((
				Name::new("spiritual-tether-mesh"),
				Mesh3d(meshes.add(mesh)),
				SkinnedMesh {
					inverse_bindposes: bindposes.add(SkinnedMeshInverseBindposes::from(inverses)),
					joints: joints.clone(),
				},
				MaterialRefRoot(material),
				OwnedChainMaterial,
				ChainHalo,
				NoFrustumCulling,
				Transform::IDENTITY,
				Visibility::Inherited,
				ChildOf(chain),
			));
		}
		commands
			.entity(start)
			.insert(ChainAnchor { endpoint: ChainEndpoint::Start, chain_root: chain });
		commands.entity(end).insert((
			ChainAnchor { endpoint: ChainEndpoint::End, chain_root: chain },
			RearLegSocket { actor: actor.0, bone: None },
		));
		spawn_chain_colliders(
			&mut commands,
			chain,
			&joints,
			ChainColliderConfig { radius: 0.15, half_length: 0.4 },
		);
		commands.entity(host).insert(BossTetherChain);
	}
}

pub struct BossTetherPlugin;

impl Plugin for BossTetherPlugin {
	fn build(&self, app: &mut App) {
		if app.world().contains_resource::<Assets<Mesh>>()
			&& !app.is_plugin_added::<DoricColumnPlaceholderPlugin>()
		{
			app.add_plugins(DoricColumnPlaceholderPlugin);
		}
		app.add_systems(Update, (attach_column_visual, spawn_tether_chain).chain())
			.add_systems(
				PostUpdate,
				(ground_column, follow_rear_leg.before(update_chain_joints))
					.after(TransformSystems::Propagate),
			);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::chains::{BikanwardaChainPhysicsPlugin, ChainLinkId};
	use crate::presentation::BossColumn;
	use avian3d::prelude::Collider;

	#[test]
	fn tether_follows_only_its_host_anchors_and_retires_with_them() -> anyhow::Result<()> {
		let mut app = App::new();
		app.init_resource::<Assets<Mesh>>()
			.init_resource::<Assets<SkinnedMeshInverseBindposes>>()
			.add_plugins((
				MinimalPlugins,
				TransformPlugin,
				BossTetherPlugin,
				BikanwardaChainPhysicsPlugin,
			));
		let world = app.world_mut();
		let summon_anchor = world
			.spawn((
				BikanwardaChainAnchor { name: CHAIN_ANCHOR_NEG_Z },
				Transform::from_xyz(200.0, 0.0, 0.0),
			))
			.id();
		let host = world
			.spawn((
				BossEncounterRoot,
				Transform::from_xyz(1746.8, -348.5, 1002.9)
					.with_rotation(Quat::from_rotation_y(0.4)),
				Visibility::Inherited,
			))
			.id();
		let actor = world.spawn((ChildOf(host), Transform::IDENTITY, Visibility::Inherited)).id();
		let rear = world
			.spawn((
				ChildOf(actor),
				BikanwardaChainAnchor { name: CHAIN_ANCHOR_NEG_Z },
				Transform::from_xyz(0.0, -1.0, -2.0),
				Visibility::Inherited,
			))
			.id();
		let column = world
			.spawn((
				ChildOf(host),
				BossColumn,
				Transform::from_xyz(3.0, 1.0, 0.0),
				Visibility::Inherited,
			))
			.id();
		world.entity_mut(host).insert(BossActor(actor));
		app.update();
		app.update();

		let world = app.world_mut();
		assert!(world.get::<ChainAnchor>(summon_anchor).is_none());
		let chain = world
			.get::<ChainAnchor>(rear)
			.ok_or_else(|| anyhow::anyhow!("rear socket"))?
			.chain_root;
		assert_eq!(world.get::<ChildOf>(chain).map(ChildOf::parent), Some(host));
		let joints = world
			.get::<ChainRoot>(chain)
			.ok_or_else(|| anyhow::anyhow!("chain skeleton"))?
			.joint_entities
			.clone();
		let mesh = world.query::<(Entity, &SkinnedMesh)>().single(world)?.0;
		assert_eq!(world.get::<SkinnedMesh>(mesh).map(|skin| &skin.joints), Some(&joints));
		assert_eq!(world.get::<ChildOf>(mesh).map(ChildOf::parent), Some(chain));
		let start = world
			.get::<BossColumnVisual>(column)
			.ok_or_else(|| anyhow::anyhow!("Doric kit"))?
			.tether_socket;
		let kit = world
			.get::<ChildOf>(start)
			.ok_or_else(|| anyhow::anyhow!("socket parent"))?
			.parent();
		let spec = world
			.get::<doric_column::DoricColumnSpec>(kit)
			.ok_or_else(|| anyhow::anyhow!("column spec"))?;
		let socket = world.get::<Transform>(start).ok_or_else(|| anyhow::anyhow!("socket pose"))?;
		let layout = spec.layout();
		assert!(socket.translation.y > layout.plinth.height);
		assert!(socket.translation.y < layout.plinth.height + layout.shaft.height * 0.25);
		assert!(world.get::<ChainAnchor>(start).is_some_and(|anchor| {
			anchor.chain_root == chain && anchor.endpoint == ChainEndpoint::Start
		}));
		let first = joints[0];
		let last = joints[joints.len() - 1];
		let world_position = |world: &World, entity| {
			world.get::<GlobalTransform>(entity).map(GlobalTransform::translation)
		};
		assert!(world_position(world, first)
			.zip(world_position(world, start))
			.is_some_and(|(a, b)| a.distance(b) < 5e-4));
		assert!(world_position(world, last)
			.zip(world_position(world, rear))
			.is_some_and(|(a, b)| a.distance(b) < 5e-4));
		let mesh_root = world.spawn((ChildOf(actor), Transform::IDENTITY)).id();
		let shin = world
			.spawn((
				ChildOf(mesh_root),
				Name::new("posterior_shin.L"),
				Transform::from_xyz(18.0, -2.0, -3.0),
			))
			.id();
		app.update();
		let world = app.world_mut();
		assert!(world_position(world, last)
			.zip(world_position(world, shin))
			.is_some_and(|(a, b)| a.distance(b) < 5e-4));
		let span = |world: &World, joint| {
			world.get::<Transform>(joints[joint]).expect("joint transform").translation
		};
		let lower = span(world, 3).midpoint(span(world, 4));
		let upper = span(world, 5).midpoint(span(world, 4));
		let (hit, capsule) = world
			.query::<(&ChainLinkId, &Transform, &Collider)>()
			.iter(world)
			.find(|(id, _, _)| id.chain_root == chain && id.link_id == 4)
			.map(|(_, hit, shape)| {
				(*hit, shape.shape().as_capsule().expect("chain capsule").height())
			})
			.ok_or_else(|| anyhow::anyhow!("midspan collider"))?;
		assert!((capsule - lower.distance(upper)).abs() < 0.02);
		assert!(capsule > 0.8);
		assert!(hit.translation.distance(lower.midpoint(upper)) < 1e-4);
		let entities = world
			.get::<Children>(chain)
			.ok_or_else(|| anyhow::anyhow!("chain children"))?
			.iter()
			.collect::<Vec<_>>();
		assert!(world.despawn(host));
		for entity in entities.into_iter().chain([chain, kit, start, rear]) {
			assert!(!world.entities().contains(entity));
		}
		assert!(world.entities().contains(summon_anchor));
		Ok(())
	}
}
