//! Kinematic split so overlapping NPC capsules steer apart on XZ.

use bevy::prelude::*;
use characters::LocomotionCapsule;

use crate::body::CharacterController;
use crate::identity::Npc;
use crate::motor::MotorIntent;
use crate::spawn::CAPSULE_RADIUS;

/// Horizontal distance that starts a kinematic bump between NPC capsules.
///
/// Matches plant occupancy without taking a `poi-intelligence` dependency.
pub const NPC_SEPARATION: f32 = 2.0;

/// Fraction of a unit wish applied at full overlap.
const BUMP_GAIN: f32 = 0.85;
// Steering uses a circle enclosing the horizontal body span. The smaller
// vertical motor capsule alone lets a snout run through the preceding tail.
fn steering_radius(hull: &LocomotionCapsule) -> f32 {
	hull.hit_capsule()
		.map_or(hull.radius, |hit| (hit.radius + 0.5 * hit.length).max(hull.radius))
}

/// Kinematic XZ split between overlapping NPC capsules.
///
/// Declared as a [`MotorIntent`] separation modifier after drive and before
/// apply so pack-mates start steering apart; capsule contacts still shove
/// if they close.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoftBump {
	pub min_separation: f32,
	pub gain: f32,
}

impl Default for SoftBump {
	fn default() -> Self {
		Self { min_separation: NPC_SEPARATION, gain: BUMP_GAIN }
	}
}

impl SoftBump {
	/// Opposing XZ pushes when `left` and `right` are closer than the pair gap.
	///
	/// Coincident poses use a deterministic heading from the entity bits so the
	/// split does not depend on physics.
	pub fn pair_push(
		self,
		left: Vec2,
		right: Vec2,
		left_radius: f32,
		right_radius: f32,
		left_id: Entity,
		right_id: Entity,
	) -> Option<(Vec2, Vec2)> {
		let min_sep = self.min_separation.max(left_radius + right_radius);
		if min_sep <= 0.0 {
			return None;
		}
		let delta = left - right;
		let dist = delta.length();
		if dist >= min_sep {
			return None;
		}
		let dir = if dist < 1e-4 { split_dir(left_id, right_id) } else { delta / dist };
		let weight = ((min_sep - dist) / min_sep).clamp(0.0, 1.0) * self.gain;
		let push = dir * weight;
		Some((push, -push))
	}

	/// Blend in a passing side as agents line up. Preserve the radial push so
	/// a follower also slows down. Switching abruptly from push to sidestep at
	/// one angle causes alternating yaw corrections in a moving group.
	pub fn apply_to_wish(wish: &mut Vec3, push: Vec2) {
		if push.length_squared() < 1e-8 {
			return;
		}
		let heading = wish.xz().normalize_or_zero();
		let alignment = heading.dot(push.normalize());
		let steer = push + push.perp() * alignment.powi(4);
		wish.x += steer.x;
		wish.z += steer.y;
	}
}

fn mix_bits(bits: u64) -> u64 {
	let mut z = bits.wrapping_add(0x9E37_79B9_7F4A_7C15);
	z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
	z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
	z ^ (z >> 31)
}

fn split_dir(left: Entity, right: Entity) -> Vec2 {
	let bits = mix_bits(left.to_bits() ^ mix_bits(right.to_bits().rotate_left(17)));
	let unit = (bits >> 40) as u32 as f32 / 16_777_216.0;
	Vec2::from_angle(unit * core::f32::consts::TAU)
}

// World XZ steering disk and the vertical interval occupied by the capsule.
type Agent = (Entity, Vec2, f32, Vec2);

/// Declare overlapping NPC pushes on [`MotorIntent`]. Apply composes them.
pub(crate) fn declare_npc_soft_bump(
	poses: Query<
		(Entity, &Transform, Option<&LocomotionCapsule>),
		(With<Npc>, With<CharacterController>),
	>,
	mut intents: Query<&mut MotorIntent, (With<Npc>, With<CharacterController>)>,
) {
	let mut agents: Vec<Agent> = poses
		.iter()
		.map(|(entity, transform, hull)| {
			let half = hull.unwrap_or(&LocomotionCapsule::HUMANOID).half_height();
			let y = transform.translation.y;
			(
				entity,
				transform.translation.xz(),
				hull.map_or(CAPSULE_RADIUS, steering_radius),
				Vec2::new(y - half, y + half),
			)
		})
		.collect();
	agents.sort_by_key(|(entity, ..)| entity.to_bits());

	let pushes = separation_pushes(&agents);
	for (i, push) in pushes.into_iter().enumerate() {
		if push.length_squared() < 1e-8 {
			continue;
		}
		let Ok(mut intent) = intents.get_mut(agents[i].0) else {
			continue;
		};
		intent.add_separation(push);
	}
}

/// Preserve the original entity-pair order, including floating-point summation
/// and the deterministic direction chosen for coincident centers.
fn separation_pushes(agents: &[Agent]) -> Vec<Vec2> {
	// Specialize both loops so the pair calculation stays inline even
	// when an entire pack overlaps in a single bucket.
	if agents.len() <= 128 {
		accumulate_pushes::<true>(agents)
	} else {
		accumulate_pushes::<false>(agents)
	}
}

fn accumulate_pushes<const SMALL: bool>(agents: &[Agent]) -> Vec<Vec2> {
	let mut pushes = vec![Vec2::ZERO; agents.len()];
	let bump = SoftBump::default();
	let apply = |i: usize, j: usize| {
		let (a, left, ra, ya) = agents[i];
		let (b, right, rb, yb) = agents[j];
		// The spatial hash is planar, but occupants on separate storeys
		// must never push one another off their stair or landing.
		if ya.y <= yb.x || yb.y <= ya.x {
			return;
		}
		if let Some((l, r)) = bump.pair_push(left, right, ra, rb, a, b) {
			pushes[i] += l;
			pushes[j] += r;
		}
	};

	// A one-axis sweep degenerates into all pairs for a column of animals.
	// Use the widest possible pair gap as the cell size on both axes.
	let max_radius = agents.iter().map(|a| a.2).filter(|r| r.is_finite()).fold(0.0, f32::max);
	let width = bump.min_separation.max(2. * max_radius);
	if SMALL {
		bitset_pairs(agents, width, apply);
	} else {
		grid_pairs(agents, width, apply);
	}
	pushes
}

fn bitset_pairs(agents: &[Agent], width: f32, mut apply: impl FnMut(usize, usize)) {
	// For up to 128 agents, keep one bit per agent in each axis
	// bucket. Wrapping only adds distant candidates, which pair_push rejects.
	// Reading low bits first preserves the entity order without sorting.
	let mut columns = [0_u128; 64];
	let mut rows = [0_u128; 64];
	let mut cells = [(0, 0); 128];
	let mut valid = 0_u128;
	for (i, &(_, center, radius, _)) in agents.iter().enumerate() {
		if !center.is_finite() || !radius.is_finite() {
			continue;
		}
		let key = (center / width).floor().as_ivec2();
		let (x, z) = (key.x as usize & 63, key.y as usize & 63);
		cells[i] = (x, z);
		columns[x] |= 1 << i;
		rows[z] |= 1 << i;
		valid |= 1 << i;
	}
	let neighbors =
		|bins: &[u128; 64], at: usize| bins[(at + 63) & 63] | bins[at] | bins[(at + 1) & 63];
	while valid != 0 {
		let i = valid.trailing_zeros() as usize;
		valid &= valid - 1;
		let (x, z) = cells[i];
		let mut nearby = valid & neighbors(&columns, x) & neighbors(&rows, z);
		while nearby != 0 {
			apply(i, nearby.trailing_zeros() as usize);
			nearby &= nearby - 1;
		}
	}
}

fn grid_pairs(agents: &[Agent], width: f32, mut apply: impl FnMut(usize, usize)) {
	let mut heads = bevy::platform::collections::HashMap::with_capacity(agents.len());
	let mut next = vec![agents.len(); agents.len()];
	let mut nearby = Vec::new();
	// Build back-to-front so the linked lists are in entity order. Only
	// later entities can contribute to this agent's remaining pairs.
	for (i, &(_, center, radius, _)) in agents.iter().enumerate().rev() {
		if center.is_finite() && radius.is_finite() {
			let key = (center / width).floor().as_ivec2();
			next[i] = heads.insert(key, i).unwrap_or(agents.len());
		}
	}
	for (i, &(_, center, radius, _)) in agents.iter().enumerate() {
		if !center.is_finite() || !radius.is_finite() {
			continue;
		}
		let key = (center / width).floor().as_ivec2();
		heads.insert(key, next[i]);
		nearby.clear();
		for z in -1..=1 {
			for x in -1..=1 {
				let Some(&head) = heads.get(&(key + IVec2::new(x, z))) else { continue };
				let mut j = head;
				while j < agents.len() {
					nearby.push(j);
					j = next[j];
				}
			}
		}
		nearby.sort_unstable();
		for &j in &nearby {
			apply(i, j);
		}
	}
}

#[cfg(test)]
mod tests {
	use bevy::ecs::system::RunSystemOnce;

	use super::*;
	use crate::body::MoveWish;
	use crate::identity::Player;
	use crate::motor::{
		apply_motor, compose_motor, MotorSample, MotorSelection, ResolvedMotorRequest,
	};

	fn entity(bits: u64) -> Entity {
		Entity::from_bits(bits)
	}

	#[test]
	fn crowd_pushes_match_all_pairs_in_entity_order() {
		for n in [0, 1, 12, 63, 64, 65, 127, 128, 129, 1024] {
			let agents: Vec<_> = (0..n)
				.map(|i| {
					let center = if i % 23 == 0 {
						Vec2::ZERO
					} else {
						Vec2::new((i * 37 % 89) as f32 - 44., (i * 47 % 71) as f32 - 35.) * 0.65
					};
					(entity(i + 1), center, if i % 7 == 0 { 2.8 } else { 0.4 }, Vec2::Y)
				})
				.collect();
			let mut expected = vec![Vec2::ZERO; agents.len()];
			for (i, &(a, p, ra, _)) in agents.iter().enumerate() {
				for (j, &(b, q, rb, _)) in agents.iter().enumerate().skip(i + 1) {
					if let Some((l, r)) = SoftBump::default().pair_push(p, q, ra, rb, a, b) {
						expected[i] += l;
						expected[j] += r;
					}
				}
			}
			assert_eq!(separation_pushes(&agents), expected);
		}
	}

	#[test]
	fn stacked_agents_only_push_when_their_capsules_overlap() {
		let mut agents = [
			(entity(1), Vec2::ZERO, 0.4, Vec2::new(0., 1.8)),
			(entity(2), Vec2::ZERO, 0.4, Vec2::new(3.8, 5.6)),
		];
		assert_eq!(separation_pushes(&agents), [Vec2::ZERO; 2]);
		agents[1].3 = Vec2::new(0.18, 1.98);
		assert_ne!(separation_pushes(&agents)[0], Vec2::ZERO);
	}

	#[test]
	fn wrapped_buckets_keep_neighbors_and_reject_distant_aliases() {
		let agents = [
			(entity(1), Vec2::new(-0.5, -0.5), 0.4, Vec2::Y),
			(entity(2), Vec2::new(0.5, 0.5), 0.4, Vec2::Y),
			(entity(3), Vec2::new(128.5, 128.5), 0.4, Vec2::Y),
		];
		let pushes = separation_pushes(&agents);
		assert_ne!(pushes[0], Vec2::ZERO);
		assert_eq!(pushes[0], -pushes[1]);
		assert_eq!(pushes[2], Vec2::ZERO);
	}

	#[test]
	fn invalid_agents_do_not_poison_pushes() {
		for n in [4, 129] {
			let mut agents: Vec<_> = (0..n)
				.map(|i| (entity(i + 1), Vec2::splat(10.0 * i as f32), 0.4, Vec2::Y))
				.collect();
			agents[1].1 = Vec2::X;
			agents[2].1.x = f32::NAN;
			agents[3].2 = f32::INFINITY;
			let pushes = separation_pushes(&agents);
			assert_eq!(&pushes[..2], separation_pushes(&agents[..2]).as_slice());
			assert!(pushes[2..].iter().all(|push| *push == Vec2::ZERO));
		}
	}

	#[test]
	fn pair_inside_separation_gets_opposing_pushes() {
		let bump = SoftBump::default();
		let Some((left, right)) =
			bump.pair_push(Vec2::ZERO, Vec2::X * 0.5, 0.4, 0.4, entity(1), entity(2))
		else {
			assert!(false, "overlap should produce a bump");
			return;
		};
		assert!(left.dot(right) < 0.0, "opposing {left:?} {right:?}");
		assert!((left + right).length() < 1e-5);
		assert!(left.x < 0.0);
		assert!(right.x > 0.0);
	}

	#[test]
	fn pair_beyond_separation_is_untouched() {
		let bump = SoftBump::default();
		assert!(bump
			.pair_push(Vec2::ZERO, Vec2::X * 5.0, 0.4, 0.4, entity(1), entity(2))
			.is_none());
	}

	#[test]
	fn coincident_pair_uses_entity_bits() {
		let bump = SoftBump::default();
		let first = bump.pair_push(Vec2::ZERO, Vec2::ZERO, 0.4, 0.4, entity(3), entity(9));
		let again = bump.pair_push(Vec2::ZERO, Vec2::ZERO, 0.4, 0.4, entity(3), entity(9));
		let other = bump.pair_push(Vec2::ZERO, Vec2::ZERO, 0.4, 0.4, entity(3), entity(11));
		assert!(first.is_some());
		assert_eq!(first, again);
		assert_ne!(first, other);
		if let Some((left, right)) = first {
			assert!((left + right).length() < 1e-5);
			assert!(left.length() > 1e-4);
		}
	}

	#[test]
	fn parallel_wish_adds_a_passing_side() {
		let mut wish = Vec3::X;
		SoftBump::apply_to_wish(&mut wish, Vec2::X * 0.5);
		assert!(wish.z.abs() > 1e-4, "{wish:?}");
		assert!(wish.y.abs() < 1e-6);
	}

	#[test]
	fn followers_slow_and_steer_continuously_around_the_leader() {
		let mut wish = Vec3::X;
		SoftBump::apply_to_wish(&mut wish, -Vec2::X * 0.35);
		assert!(wish.x < 1. && wish.z.abs() > 0.1);
		let mut previous = wish;
		for step in 1..=157 {
			let mut current = Vec3::X;
			let push = -Vec2::from_angle(step as f32 * 0.01) * 0.35;
			SoftBump::apply_to_wish(&mut current, push);
			assert!(current.distance(previous) < 0.02);
			previous = current;
		}
	}

	#[test]
	fn long_bodies_steer_before_their_upright_capsules_touch() {
		let quad = LocomotionCapsule::QUADRUPED;
		let radius = steering_radius(&quad);
		assert!(radius * 2. > NPC_SEPARATION);
		assert_eq!(
			steering_radius(&LocomotionCapsule::HUMANOID),
			LocomotionCapsule::HUMANOID.radius
		);
		assert!(SoftBump::default()
			.pair_push(Vec2::ZERO, Vec2::X * 2.5, radius, radius, entity(1), entity(2))
			.is_some());
	}

	fn npc_intent(translation: Vec3) -> MotorIntent {
		let mut intent = MotorIntent::default();
		intent.set_npc(MotorSample::translation(translation));
		intent
	}

	#[test]
	fn overlapping_npcs_get_opposing_lateral_wishes() {
		let mut world = World::new();
		let a = world
			.spawn((
				Npc,
				CharacterController,
				Transform::from_xyz(0.0, 0.0, 0.0),
				MoveWish(Vec3::X),
				npc_intent(Vec3::X),
				MotorSelection::default(),
				ResolvedMotorRequest::default(),
				LocomotionCapsule::HUMANOID,
			))
			.id();
		let b = world
			.spawn((
				Npc,
				CharacterController,
				Transform::from_xyz(0.5, 0.0, 0.0),
				MoveWish(Vec3::X),
				npc_intent(Vec3::X),
				MotorSelection::default(),
				ResolvedMotorRequest::default(),
				LocomotionCapsule::HUMANOID,
			))
			.id();
		let player = world
			.spawn((
				Player,
				CharacterController,
				Transform::from_xyz(0.25, 0.0, 0.0),
				MoveWish(Vec3::X),
				{
					let mut intent = MotorIntent::default();
					intent.set_standard(MotorSample::translation(Vec3::X));
					intent
				},
				MotorSelection::default(),
				ResolvedMotorRequest::default(),
				LocomotionCapsule::HUMANOID,
			))
			.id();

		assert!(world.run_system_once(declare_npc_soft_bump).is_ok());
		assert!(world.run_system_once(compose_motor).is_ok());
		assert!(world.run_system_once(apply_motor).is_ok());

		let wish_a = world.get::<MoveWish>(a).map(|wish| wish.0);
		let wish_b = world.get::<MoveWish>(b).map(|wish| wish.0);
		let wish_player = world.get::<MoveWish>(player).map(|wish| wish.0);
		assert!(wish_a.is_some() && wish_b.is_some() && wish_player.is_some());
		if let (Some(wish_a), Some(wish_b), Some(wish_player)) = (wish_a, wish_b, wish_player) {
			assert!((wish_player - Vec3::X).length() < 1e-5, "{wish_player:?}");
			let delta_a = Vec2::new(wish_a.x - 1.0, wish_a.z);
			let delta_b = Vec2::new(wish_b.x - 1.0, wish_b.z);
			assert!(delta_a.length() > 1e-4, "{wish_a:?}");
			assert!(delta_a.dot(delta_b) < 0.0, "opposing {wish_a:?} {wish_b:?}");
			assert!(wish_a.y.abs() < 1e-6 && wish_b.y.abs() < 1e-6);
		}
	}

	#[test]
	fn distant_npcs_keep_their_wish() {
		let mut world = World::new();
		let a = world
			.spawn((
				Npc,
				CharacterController,
				Transform::from_xyz(0.0, 0.0, 0.0),
				MoveWish(Vec3::X),
				npc_intent(Vec3::X),
				MotorSelection::default(),
				ResolvedMotorRequest::default(),
				LocomotionCapsule::HUMANOID,
			))
			.id();
		let b = world
			.spawn((
				Npc,
				CharacterController,
				Transform::from_xyz(8.0, 0.0, 0.0),
				MoveWish(Vec3::Z),
				npc_intent(Vec3::Z),
				MotorSelection::default(),
				ResolvedMotorRequest::default(),
				LocomotionCapsule::HUMANOID,
			))
			.id();

		assert!(world.run_system_once(declare_npc_soft_bump).is_ok());
		assert!(world.run_system_once(compose_motor).is_ok());
		assert!(world.run_system_once(apply_motor).is_ok());

		let wish_a = world.get::<MoveWish>(a).map(|wish| wish.0);
		let wish_b = world.get::<MoveWish>(b).map(|wish| wish.0);
		assert_eq!(wish_a, Some(Vec3::X));
		assert_eq!(wish_b, Some(Vec3::Z));
	}
}
