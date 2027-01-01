use super::{
	footwork::Footwork,
	gpu::{Binding, Wash, JOINTS},
	pose, KinPreview,
};
use crate::{
	mailbox_apply_allows, AnimMailbox, AnimateBones, CharacterMembers, CharacterRig,
	CharacterRigRole, ConceptSpecies, MailboxApplySet, SuspendAnimation,
};
use bevy::{
	asset::LoadState, ecs::relationship::RelationshipTarget, mesh::MeshTag, prelude::*,
	render::storage::ShaderBuffer,
};
use character_rigs::rigs::{humanoid_v0::HumanoidV0Rig, quadruped_v0::QuadrupedV0Rig};

#[derive(Component)]
pub(super) struct Request {
	pub species: ConceptSpecies,
	pub member: u8,
	pub binding: Option<Handle<Binding>>,
}

enum HandPose {
	Gun([Transform; 2]),
	Melee { targets: [Transform; 2], chest: Quat },
}

/// Show only the followed player's arms in the combined Kin skin.
#[derive(Component)]
pub struct FirstPersonArms;

// The low bits index the matrix palette. The top bit selects the arm
// weights in skin.wesl without modifying meshes shared with other actors.
const ARMS_ONLY: u32 = 1 << 31;

/// A weighted look retargeted from an existing body host.
#[derive(Component)]
pub struct KinAnimated {
	modular: bool,
	grip: Vec3,
	// Consumed once per render, so holstering never freezes the last grip.
	hands: Option<HandPose>,
	footwork: Option<Box<Footwork>>,
	body: Entity,
	matrices: [Mat4; JOINTS],
}

impl KinAnimated {
	pub fn has_gun_hands(&self) -> bool {
		self.modular
	}

	/// Both sockets are supplied together in this mesh's local space.
	pub fn aim_at(&mut self, trigger: Vec3, support: Vec3) {
		if self.modular && trigger.is_finite() && support.is_finite() {
			let bore = Quat::from_rotation_arc(Vec3::Z, (support - trigger).normalize_or(Vec3::Z));
			self.hands = Some(HandPose::Gun(
				[trigger, support].map(|p| Transform::from_translation(p).with_rotation(bore)),
			));
		}
	}

	/// Per-wrist sockets in normalized Kin space. Rig joints run right first.
	pub fn wield(&mut self, left: Transform, right: Transform, chest: Quat) {
		if self.modular {
			self.hands = Some(HandPose::Melee { targets: [right, left], chest });
		}
	}

	/// Right hand in the normalized bind space of this model.
	pub fn grip(&self) -> Vec3 {
		self.matrices[11].transform_point3(self.grip)
	}
}

#[derive(Resource)]
pub(super) struct Pool {
	material: Handle<Wash>,
	buffer: Handle<ShaderBuffer>,
}
pub(super) fn setup(
	mut commands: Commands,
	mut buffers: ResMut<Assets<ShaderBuffer>>,
	mut materials: ResMut<Assets<Wash>>,
) {
	let buffer = buffers.add(ShaderBuffer::from(vec![Mat4::IDENTITY; JOINTS]));
	let material = materials.add(Wash { palette: buffer.clone() });
	commands.insert_resource(Pool { material, buffer });
}

pub(super) fn bind(
	mut commands: Commands,
	assets: Res<AssetServer>,
	pool: Res<Pool>,
	bindings: Res<Assets<Binding>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut pending: Query<(Entity, &ChildOf, &KinPreview, &mut Request), Without<Mesh3d>>,
	roots: Query<&CharacterMembers>,
	rigs: Query<(&CharacterRig, &AnimMailbox)>,
) {
	for (entity, parent, look, mut req) in &mut pending {
		let path = format!("characters/kin/{}-{}.weights", req.species.label(), req.member);
		let handle = req.binding.get_or_insert_with(|| assets.load(path.clone()));
		if let LoadState::Failed(e) = assets.load_state(handle.id()) {
			warn!("Kin binding failed for {path}, keeping original: {e}");
			commands.entity(entity).try_despawn();
			continue;
		}
		if let LoadState::Failed(e) = assets.load_state(look.mesh.id()) {
			warn!("Kin mesh load failed, keeping original: {e}");
			commands.entity(entity).try_despawn();
			continue;
		}
		let Some(binding) = bindings.get(&*handle) else { continue };
		let Some(mesh) = meshes.get(&look.mesh) else { continue };
		if !Binding::attached(mesh) && !binding.attach(&mut meshes.get_mut(&look.mesh).unwrap()) {
			warn!("Kin binding does not match {path}, keeping original");
			commands.entity(entity).try_despawn();
			continue;
		}
		let Ok(members) = roots.get(parent.parent()) else { continue };
		let Some(body) = members.iter().find(|&id| {
			rigs.get(id).is_ok_and(|(rig, m)| rig.role == CharacterRigRole::Body && m.posed)
		}) else {
			continue;
		};
		commands.entity(entity).insert((
			KinAnimated {
				modular: req.species.family() == crate::ConceptSpeciesFamily::Humanoid,
				grip: binding.pivots[11],
				hands: None,
				footwork: None,
				body,
				matrices: [Mat4::IDENTITY; JOINTS],
			},
			Mesh3d(look.mesh.clone()),
			MeshMaterial3d(pool.material.clone()),
			MeshTag::new(0),
		));
	}
}

// Compact in query order so teardown cannot leak palette slots. Keep the last
// sampled pose for hosts skipped by the stock animation budget.
pub(super) fn publish(
	time: Option<Res<Time>>,
	clips: Query<&crate::AnimRefRoot>,
	pool: Res<Pool>,
	mut buffers: ResMut<Assets<ShaderBuffer>>,
	bindings: Res<Assets<Binding>>,
	allowed: Option<Res<MailboxApplySet>>,
	mut actors: Query<(
		&Request,
		&Transform,
		&GlobalTransform,
		&mut KinAnimated,
		&mut MeshTag,
		Has<FirstPersonArms>,
		Option<&super::parts::Paint>,
	)>,
	rigs: Query<
		(&AnimMailbox, Option<&HumanoidV0Rig>, Option<&QuadrupedV0Rig>),
		(With<AnimateBones>, Without<SuspendAnimation>),
	>,
	mut staging: Local<Vec<Mat4>>,
) {
	if actors.is_empty() {
		return;
	}
	staging.clear();
	for (req, tf, root, mut state, mut tag, arms_only, paint) in &mut actors {
		if mailbox_apply_allows(allowed.as_deref(), state.body) {
			if let (Ok((mail, human, quad)), Some(binding)) =
				(rigs.get(state.body), req.binding.as_ref().and_then(|h| bindings.get(h)))
			{
				if mail.posed {
					state.matrices =
						pose::skin(req.species, &binding.pivots, mail, human, quad, tf.scale.y);
				}
			}
		}
		let offset = staging.len() as u32;
		tag.set_if_neq(MeshTag::new(if arms_only { offset | ARMS_ONLY } else { offset }));
		// Preserve the unsolved animation when the mailbox is on a budget.
		let hands = state.hands.take();
		if let Some(binding) = req
			.binding
			.as_ref()
			.and_then(|h| bindings.get(h))
			.filter(|_| hands.is_some() || state.footwork.is_some())
		{
			let mut posed = state.matrices;
			let chest = match hands {
				Some(HandPose::Melee { chest, .. }) => Some(chest),
				_ => None,
			};
			if chest.is_some() || state.footwork.is_some() {
				use crate::AnimId;
				let standing = clips.get(state.body).is_ok_and(|a| {
					matches!(
						a.0.clip.id(),
						AnimId::Still | AnimId::GroundedGait | AnimId::Walk | AnimId::Run
					)
				});
				if !standing
					|| matches!(hands, Some(HandPose::Gun(_)))
					|| !state.footwork.get_or_insert_with(Default::default).apply(
						&mut posed,
						&binding.pivots,
						*root,
						time.as_ref().map_or(0., |t| t.delta_secs()),
						chest,
					) {
					state.footwork = None;
				}
			}
			if let Some(HandPose::Gun(targets) | HandPose::Melee { targets, .. }) = hands {
				pose::aim_hands(&mut posed, &binding.pivots, targets, chest);
			}
			staging.extend_from_slice(&posed);
		} else {
			staging.extend_from_slice(&state.matrices);
		}
		if let Some(paint) = paint {
			staging.extend_from_slice(&paint.0);
		}
	}
	// Avoid an asset change (and GPU upload) when the animation budget
	// held the whole group or the sampled pose was unchanged.
	if buffers.get(&pool.buffer).and_then(|gpu| gpu.cast_slice::<Mat4>())
		== Some(staging.as_slice())
	{
		return;
	}
	if let Some(mut gpu) = buffers.get_mut(&pool.buffer) {
		gpu.clear();
		gpu.extend_from_slice(&staging);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn held_poses_follow_their_owner_when_the_buffer_compacts() {
		let mut app = App::new();
		let mut buffers = Assets::<ShaderBuffer>::default();
		let handle = buffers.add(ShaderBuffer::from(vec![Mat4::IDENTITY; JOINTS]));
		app.insert_resource(buffers)
			.insert_resource(Assets::<Binding>::default())
			.insert_resource(Pool { material: default(), buffer: handle.clone() })
			.add_systems(Update, publish);
		let mut spawn = |x| {
			app.world_mut()
				.spawn((
					Request { species: ConceptSpecies::Braidman, member: 0, binding: None },
					KinAnimated {
						modular: false,
						grip: Vec3::ZERO,
						hands: None,
						footwork: None,
						body: Entity::PLACEHOLDER,
						matrices: [Mat4::from_translation(Vec3::X * x); JOINTS],
					},
					MeshTag::new(0),
					Transform::IDENTITY,
				))
				.id()
		};
		let a = spawn(1.);
		let b = spawn(2.);
		let check = |world: &World, id: Entity, n: usize, value: f32| {
			let tag = world.get::<MeshTag>(id).unwrap().value;
			assert_eq!(tag & ARMS_ONLY != 0, world.get::<FirstPersonArms>(id).is_some());
			let tag = (tag & !ARMS_ONLY) as usize;
			let buf = world.resource::<Assets<ShaderBuffer>>().get(&handle).unwrap();
			let data = buf.cast_slice::<Mat4>().unwrap();
			assert_eq!(data.len(), JOINTS * n);
			assert_eq!(data[tag + JOINTS - 1].w_axis.x, value);
		};
		app.update();
		check(app.world(), a, 2, 1.);
		check(app.world(), b, 2, 2.);
		app.world_mut().entity_mut(b).insert(FirstPersonArms);
		app.update();
		check(app.world(), a, 2, 1.);
		check(app.world(), b, 2, 2.);
		app.world_mut().despawn(a);
		app.update();
		check(app.world(), b, 1, 2.);
		app.world_mut().entity_mut(b).remove::<FirstPersonArms>();
		app.update();
		check(app.world(), b, 1, 2.);
	}
}
