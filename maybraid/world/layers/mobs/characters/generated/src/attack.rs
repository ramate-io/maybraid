//! Pack hunters use the same granted, spotted enemies as firearm users.
//! A swing belongs to one body incarnation, independent of its render tier.
use avian3d::prelude::{ShapeCaster, SpatialQuery};
use bevy::prelude::*;
use characters::{CharacterHeading, CharacterRoot, LocomotionCapsule};
use combat_targeting::{
	CombatContact, CombatTargeting, CombatTargetingSystems, SpottingTargetingSettings, TargetSource,
};
use damage::{Downed, Health, Hit};
use mob_intelligence::{MobId, MobSlot};
use movement_intelligence::{
	MovementIntelligence, MovementIntelligenceSystems, MovementLocation, MovementObjective,
	ReplanMovement, ReplanThreshold,
};
use player::PlayerSystems;

use crate::{CharacterBrains, CharacterSceneRecipe, CharacterSpecies};

const RECOVERY: f32 = 0.38;
const REST: f32 = 0.65;

#[derive(Component)]
pub(crate) struct PackAttack {
	reach: f32,
	damage: f32,
	windup: f32,
	swing: Option<Swing>,
}

struct Swing {
	target: Entity,
	facing: Vec3,
	elapsed: f32,
}

impl PackAttack {
	/// Reach in Kin bind heights includes the extension of the strike.
	fn new(recipe: &CharacterSceneRecipe, hull: LocomotionCapsule) -> Option<Self> {
		if recipe.brains != CharacterBrains::PackHunter {
			return None;
		}
		let (reach, damage, windup) = match recipe.species {
			CharacterSpecies::Brenal => (1.22, 16., 0.30),
			CharacterSpecies::Claber => (1.82, 21., 0.40),
			CharacterSpecies::Croconot => (2.40, 26., 0.50),
			_ => return None,
		};
		Some(Self {
			reach: reach * (hull.half_height() + hull.preview_aabb().max.y),
			damage: damage + f32::from(recipe.sheet().damage),
			windup,
			swing: None,
		})
	}

	/// One is the impact marker, two is the end of the return to rest.
	pub(crate) fn phase(&self) -> f32 {
		let Some(swing) = &self.swing else { return 0. };
		if swing.elapsed < self.windup {
			swing.elapsed / self.windup
		} else if swing.elapsed < self.windup + RECOVERY {
			1. + (swing.elapsed - self.windup) / RECOVERY
		} else {
			0.
		}
	}

	fn advance(&mut self, dt: f32) -> Option<Entity> {
		let swing = self.swing.as_mut()?;
		let winding = swing.elapsed < self.windup;
		swing.elapsed += dt;
		if winding && swing.elapsed >= self.windup {
			return Some(swing.target);
		}
		if swing.elapsed >= self.windup + RECOVERY + REST {
			self.swing = None;
		}
		None
	}
}

pub(crate) fn install(
	commands: &mut Commands,
	body: Entity,
	recipe: &CharacterSceneRecipe,
	hull: LocomotionCapsule,
) {
	if let Some(attack) = PackAttack::new(recipe, hull) {
		commands.entity(body).insert((
			attack,
			CombatTargeting::default(),
			SpottingTargetingSettings::default(),
		));
	}
}

pub(crate) fn configure(app: &mut App) {
	app.add_message::<Hit>()
		.add_systems(
			Update,
			pursue
				.after(CombatTargetingSystems::Rank)
				.before(MovementIntelligenceSystems::Replan),
		)
		.add_systems(Update, strike.after(PlayerSystems::Locomotion).after(pursue));
}

fn enemy(targeting: &CombatTargeting, subject: Entity) -> Option<&CombatContact> {
	let sources = targeting.active_target(subject)?.active_sources();
	if !targeting.enabled
		|| !sources.contains(TargetSource::ENEMYSHIP)
		|| sources.contains(TargetSource::ALLY)
	{
		return None;
	}
	targeting.contact(subject)
}

fn prey(targeting: &CombatTargeting) -> Option<&CombatContact> {
	targeting.ranked.iter().find_map(|rank| enemy(targeting, rank.entity))
}

// Stable approach disks around the target avoid a single-file pursuit. Each
// disk contains the target and stays inside the original melee distance. A
// hunter already beside its prey need not cross through it to reach its slot.
fn approach(target: Vec3, reach: f32, id: MobId, slot: MobSlot) -> MovementLocation {
	let rotation =
		(poi_intelligence::mix_seed(id.0) >> 40) as f32 * (std::f32::consts::TAU / 16_777_216.);
	let direction = Vec2::from_angle(rotation + f32::from(slot.0) * 2.399_963_1);
	let offset = Vec3::new(direction.x, 0., direction.y) * (reach * 0.40);
	MovementLocation::new(target + offset, reach * 0.46)
}

// Let the usual movement planner and motor handle slopes, walls and separation.
fn pursue(
	mut commands: Commands,
	mut hunters: Query<
		(
			Entity,
			&PackAttack,
			&CombatTargeting,
			&mut MovementIntelligence,
			Option<(&MobId, &MobSlot)>,
		),
		Without<Downed>,
	>,
) {
	for (entity, attack, targeting, mut movement, membership) in &mut hunters {
		let Some(contact) = prey(targeting) else { continue };
		let goal = MovementObjective::Reach(match membership {
			Some((&id, &slot)) => approach(contact.position, attack.reach, id, slot),
			None => MovementLocation::new(contact.position, attack.reach * 0.86),
		});
		let threshold = ReplanThreshold {
			refresh_distance: 0.35,
			check_radius: true,
			check_vantage_weights: false,
		};
		if movement.objective.needs_replan(goal, threshold) {
			movement.objective = goal;
			commands.entity(entity).insert(ReplanMovement);
		}
	}
}

fn strike(
	time: Res<Time>,
	spatial: Option<SpatialQuery>,
	mut hits: MessageWriter<Hit>,
	mut hunters: Query<
		(Entity, &Children, &ShapeCaster, &CombatTargeting, &mut PackAttack),
		Without<Downed>,
	>,
	bodies: Query<
		(&Transform, &Health, &LocomotionCapsule),
		(Without<CharacterRoot>, Without<Downed>),
	>,
	mut heads: Query<(&mut CharacterHeading, &mut Transform), With<CharacterRoot>>,
) {
	let dt = time.delta_secs();
	for (hunter, children, caster, targeting, mut attack) in &mut hunters {
		let impact = attack.advance(dt);
		let Some(contact) = (match &attack.swing {
			Some(swing) => enemy(targeting, swing.target),
			None => prey(targeting),
		}) else {
			continue;
		};
		let target = contact.subject;
		if hunter == target || !contact.is_fresh(time.elapsed_secs(), 0.5) {
			continue;
		}
		let Ok((source, hp, _)) = bodies.get(hunter) else { continue };
		let Ok((victim, target_hp, hull)) = bodies.get(target) else { continue };
		let delta = victim.translation - source.translation;
		let range = attack.reach + hull.radius;
		if hp.current <= 0. || target_hp.current <= 0. || delta.length_squared() > range * range {
			continue;
		}
		let facing = delta.with_y(0.).normalize_or_zero();
		let Some(child) = children.iter().find(|&child| heads.contains(child)) else { continue };
		let Ok((mut heading, mut visual)) = heads.get_mut(child) else { continue };

		if let Some(swing) = &attack.swing {
			if swing.elapsed < attack.windup + RECOVERY {
				heading.set(&mut visual, swing.facing);
			}
			// Recheck the committed direction, subject, range and occlusion at
			// impact. No retargeting mid-swing or damage through fixed cover.
			if impact != Some(target) || facing.dot(swing.facing) < 0.8 {
				continue;
			}
			let Ok(direction) = Dir3::new(delta) else { continue };
			if spatial.as_ref().is_some_and(|world| {
				world
					.cast_ray(
						source.translation,
						direction,
						delta.length(),
						false,
						&caster.query_filter,
					)
					.is_some()
			}) {
				continue;
			}
			hits.write(Hit {
				target,
				source: Some(hunter),
				amount: attack.damage,
				point: victim.translation - facing * hull.radius,
				allow_self: false,
			});
		} else {
			heading.turn_toward(&mut visual, facing, dt);
			if heading.0.dot(facing) > 0.98 {
				attack.swing = Some(Swing { target, facing, elapsed: 0. });
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn hunters_have_distinct_stable_approaches_inside_striking_distance() {
		let prey = Vec3::new(12., 8., 3.);
		let reach = 2.;
		let first = approach(prey, reach, MobId(4), MobSlot(0));
		let second = approach(prey, reach, MobId(4), MobSlot(1));
		assert!(first.point.distance(second.point) > 1.);
		assert_eq!(first, approach(prey, reach, MobId(4), MobSlot(0)));
		for disk in [first, second] {
			assert!(disk.contains(prey));
			assert!(disk.point.distance(prey) + disk.radius <= reach);
			assert_eq!(disk.point.y, prey.y);
		}
	}
}
