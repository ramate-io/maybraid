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

/// Bind-space measurements shared by the held mesh, IK and strike sweep.
/// Only referenced triangles count (traveler studies contain hidden props).
#[derive(Default)]
struct Reach {
	center: Vec3,
	palms: [Vec3; 2],
	support_roll: f32,
	spread: f32,
	eye: Vec3,
	portrait: (Vec3, Vec3),
	body_bounds: (Vec3, Vec3),
}

impl Reach {
	fn measure(mesh: &Mesh, binding: &Binding) -> Self {
		use bevy::mesh::VertexAttributeValues::{Float32x3, Uint8x4};
		let shoulder = (binding.pivots[9] + binding.pivots[12]) * 0.5;
		let head = binding.pivots[2];
		let spread =
			((binding.pivots[9].x - binding.pivots[12].x).abs() * 0.5 - 0.09).clamp(0., 0.17);
		// The bind joints are wrist pivots. Measure the solid part of each
		// hand separately, excluding the blended cuff and hidden props.
		let mut hands = [(Vec3::MAX, Vec3::MIN); 2];
		let mut front = 0.0_f32;
		let mut nose = head.z;
		let mut min = head;
		let mut max = head;
		let mut low = head;
		let mut high = head;
		if let (Some(Float32x3(points)), Some(Uint8x4(ids))) =
			(mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.attribute(super::gpu::IDS))
		{
			let mut sample = |i: usize| {
				let [_, y, z] = points[i];
				let p = Vec3::from_array(points[i]);
				low = low.min(p);
				high = high.max(p);
				match ids[i][0] {
					0 | 1 | 18 if (shoulder.y - 0.21..=shoulder.y + 0.035).contains(&y) => {
						front = front.max(z)
					}
					joint @ (11 | 14)
						if ids[i][1] == 0
							&& p.distance_squared(binding.pivots[joint as usize])
								< (0.076 + spread * 0.44).powi(2) =>
					{
						let (lo, hi) = &mut hands[usize::from(joint == 14)];
						*lo = lo.min(p);
						*hi = hi.max(p);
					}
					2 | 17 => {
						min = min.min(p);
						max = max.max(p);
						nose = nose.max(z);
					}
					_ => {}
				}
			};
			if let Some(indices) = mesh.indices() {
				indices.iter().for_each(sample);
			} else {
				for i in 0..points.len() {
					sample(i);
				}
			}
		}
		// A projecting muzzle and a barrel cannot share the centre line.
		// Bias the grip toward the trigger shoulder and clear the lower jaw.
		let center = Vec3::new(
			-0.014 - spread * 0.52,
			(shoulder.y - 0.035 - spread * 0.44).clamp(0.32, 0.67),
			(front + 0.076 + spread * 0.40).max(0.149),
		);
		let eye = Vec3::new(0., head.y + 0.096, (nose + 0.015).max(center.z - 0.06));
		let palms = std::array::from_fn(|i| {
			let (lo, hi) = hands[i];
			if lo.cmple(hi).all() {
				((lo + hi) * 0.5 - binding.pivots[11 + i * 3]).clamp_length_max(0.036)
			} else {
				Vec3::ZERO
			}
		});
		// On folded arms the fingers already point inward. Roll that palm
		// up around the barrel instead of turning the fingertips down.
		let folded = ((binding.pivots[13].x - binding.pivots[14].x - 0.065) / 0.06).clamp(0., 1.);
		let support_roll = 0.98 - 1.89 * folded;
		Self {
			center,
			palms,
			support_roll,
			spread,
			eye,
			portrait: (min, max),
			body_bounds: (low, high),
		}
	}
	fn wrist(&self, hand: usize, mut grasp: Transform) -> Transform {
		grasp.translation -= grasp.rotation * self.palms[hand];
		grasp
	}
	fn blade(&self, mut grip: Transform) -> Transform {
		grip.translation.y += self.center.y - 0.557;
		// Keep even the inside of a cross cut in front of the breastplate.
		grip.translation.z += self.center.z - 0.149;
		grip.translation.x *= 1. + self.spread * 6.;
		grip
	}
}

/// A weighted look retargeted from an existing body host.
#[derive(Component)]
pub struct KinAnimated {
	modular: bool,
	grip: Vec3,
	reach: Reach,
	// Consumed once per render, so holstering never freezes the last grip.
	hands: Option<HandPose>,
	footwork: Option<Box<Footwork>>,
	body: Entity,
	matrices: [Mat4; JOINTS],
}

impl KinAnimated {
	/// Extents of the visible, fitted skin in bind space. A fixed frame
	/// avoids following each gesture or breath of the preview animation.
	pub fn preview_bounds(&self, head: bool) -> (Vec3, Vec3) {
		if head && (self.reach.portrait.1 - self.reach.portrait.0).length_squared() > 0.001 {
			self.reach.portrait
		} else {
			self.reach.body_bounds
		}
	}
	pub fn weapon_anchor(&self) -> Vec3 {
		self.reach.center
	}
	/// Larger hands need more room between the trigger and forward grip.
	/// Keep the optic at authored size when it is viewed through the sight.
	pub fn firearm_scale(&self) -> f32 {
		1. + self.reach.spread * 3.5
	}
	pub fn sight_origin(&self) -> Vec3 {
		self.reach.eye
	}
	pub fn fit_blade(&self, grip: Transform) -> Transform {
		self.reach.blade(grip)
	}

	/// Relaxed carry with the point clear of the ground and away from the leg.
	pub fn carry(&self, occupied: [bool; 2]) -> [Transform; 2] {
		std::array::from_fn(|i| {
			let sign = [1., -1.][i];
			self.fit_blade(if occupied[i] {
				Transform::from_xyz(sign * 0.16, [0.47, 0.59][i], 0.143).with_rotation(
					Quat::from_rotation_z(-sign * [2.50, 2.71][i]) * Quat::from_rotation_x(0.18),
				)
			} else {
				Transform::from_xyz(sign * 0.14, 0.49, 0.11)
			})
		})
	}
	pub fn has_gun_hands(&self) -> bool {
		self.modular
	}

	/// All three inputs are in mesh space. The forward rest sits higher
	/// than the trigger, so the line between them is not the barrel axis.
	pub fn aim_at(&mut self, trigger: Vec3, support: Vec3, bore: Quat) {
		if self.modular && trigger.is_finite() && support.is_finite() && bore.is_finite() {
			let up = bore * Vec3::Y;
			let breadth = self.reach.spread;
			let rear = Transform::from_translation(trigger - up * (0.004 + breadth * 0.09))
				.with_rotation(bore * Quat::from_rotation_x(-0.13));
			// Cup the fore-end from below, with the wrist on the support side.
			// Some hands hang open in bind pose. Turn the longer fingers
			// along the barrel rather than leaving them hanging off the rail.
			let curl = (-self.reach.palms[1].y * 60.).clamp(0., 1.);
			let front = Transform::from_translation(support - up * (0.014 + breadth * 0.19))
				.with_rotation(
					bore * Quat::from_rotation_z(self.reach.support_roll)
						* Quat::from_rotation_x(-1.22 * curl),
				);
			self.hands =
				Some(HandPose::Gun([self.reach.wrist(0, rear), self.reach.wrist(1, front)]));
		}
	}

	/// Per-wrist sockets in normalized Kin space. Rig joints run right first.
	pub fn wield(&mut self, left: Transform, right: Transform, chest: Quat) {
		if self.modular {
			self.hands = Some(HandPose::Melee {
				targets: [self.reach.wrist(0, right), self.reach.wrist(1, left)],
				chest,
			});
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
				reach: Reach::measure(meshes.get(&look.mesh).unwrap(), binding),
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
				if arms_only && chest.is_none() {
					// The same gun is held by very different sized hands.
					// Size the first-person sleeves around the actual sockets,
					// independent of the world-space scale of the wearer.
					let scale = (1.65
						/ root.affine().transform_vector3(Vec3::Y).length().max(0.01))
					.min(1.) / (1. + state.reach.spread * 5.);
					for (start, target) in [(9, targets[0]), (12, targets[1])] {
						let wrist = posed[start + 2].transform_point3(binding.pivots[start + 2]);
						let resize = Mat4::from_scale_rotation_translation(
							Vec3::splat(scale),
							Quat::IDENTITY,
							target.translation - wrist * scale,
						);
						for joint in &mut posed[start..start + 3] {
							*joint = resize * *joint;
						}
					}
				}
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
	fn bulky_wearers_clear_the_vest_and_hidden_props_do_not_move_the_sights() {
		use bevy::mesh::{Indices, PrimitiveTopology};
		let mut pivots = [Vec3::ZERO; JOINTS];
		pivots[9] = Vec3::new(-0.25, 0.69, 0.);
		pivots[12] = Vec3::new(0.25, 0.69, 0.);
		pivots[2] = Vec3::new(0., 0.74, 0.27);
		let binding = Binding {
			pivots,
			records: vec![1, 2, 2, 1]
				.into_iter()
				.flat_map(|id| [id, 0, 0, 0, 255, 0, 0, 0])
				.collect(),
		};
		let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default())
			.with_inserted_attribute(
				Mesh::ATTRIBUTE_POSITION,
				vec![[0_f32, 0.58, 0.3], [0., 0.8, 0.46], [0., 1., 0.3], [0., 0.58, 1.5]],
			)
			.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1_f32; 4]; 4])
			.with_inserted_indices(Indices::U32(vec![0, 1, 2]));
		assert!(binding.attach(&mut mesh));
		let fit = Reach::measure(&mesh, &binding);
		assert!((0.42..0.46).contains(&fit.center.z));
		assert!(fit.center.x < -0.08);
		assert_eq!(fit.body_bounds.1.z, 0.46);
		assert_eq!(fit.portrait.1.y, 1.0);
		assert!(fit.eye.z > 0.46);
		let wrist = fit.blade(Transform::from_xyz(-0.16, 0.5, 0.14)).translation;
		assert!(wrist.z > 0.3 && wrist.x < -0.25);
	}

	#[test]
	fn wrist_offsets_keep_rotated_palms_on_the_grasp() {
		let fit = Reach {
			palms: [Vec3::new(-0.014, 0.008, 0.), Vec3::new(0., -0.022, 0.01)],
			..default()
		};
		let socket = Transform::from_xyz(0.1, 0.48, 0.23).with_rotation(Quat::from_euler(
			EulerRot::YXZ,
			0.35,
			-0.58,
			1.2,
		));
		for (hand, palm) in fit.palms.iter().enumerate() {
			let wrist = fit.wrist(hand, socket);
			assert!(wrist.transform_point(*palm).distance(socket.translation) < 1e-6);
		}
	}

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
						reach: default(),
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
