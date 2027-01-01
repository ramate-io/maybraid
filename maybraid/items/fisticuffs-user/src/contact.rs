//! Swept melee contacts. Measure effort in character space so camera turns,
//! locomotion, equipping and history gaps cannot manufacture a strike.
use crate::{sensor::is_descendant_of, FisticuffsImpact, FisticuffsUser, Side};
use avian3d::prelude::*;
use bevy::prelude::*;
use characters::CharacterRoot;
use damage::{Health, Hit, HurtboxOf};
use lod_avian::PhysicsInteractionLayer;
use maybraid_character_controller::{ActorControlStatus, RoutedActorControl};
use maybraid_controllers_core::RouteBinding;

#[derive(Clone, Debug, Default)]
pub(crate) struct Stroke {
	previous: Option<Transform>,
	travel: f32,
	cooldown: f32,
	consumed: bool,
}

impl Stroke {
	fn advance(&mut self, hand: Transform, length: f32, dt: f32) -> Option<(Transform, f32)> {
		let prev = self.previous.replace(hand)?;
		self.cooldown = (self.cooldown - dt).max(0.);
		let travel = tip(hand, length).distance(tip(prev, length));
		let speed = travel / dt.max(0.001);
		if speed < 1.15 {
			self.travel = 0.;
			self.consumed = false;
		} else {
			self.travel += travel;
		}
		(speed >= 2.6 && self.travel >= 0.14 && !self.consumed && self.cooldown == 0.)
			.then_some((prev, speed))
	}
}

#[derive(Clone, Debug, Default)]
pub(crate) struct History {
	last: Option<(Option<RouteBinding>, u64)>,
	strokes: [Stroke; 2],
}

fn tip(tf: Transform, length: f32) -> Vec3 {
	tf.translation + tf.rotation * Vec3::Y * length
}

/// Snapshot before mutating stroke histories, so query order cannot change a parry.
pub(crate) struct Defense {
	owner: Entity,
	start: Vec3,
	end: Vec3,
	moving: bool,
	radius: f32,
}

impl Defense {
	// Project the incoming segment on the plane perpendicular to this blade.
	// Test the nearer of the projected intersection and either end cap.
	fn intercept(&self, origin: Vec3, dir: Vec3, reach: f32, radius: f32) -> Option<Contact> {
		let axis = self.end - self.start;
		let unit = axis.normalize_or_zero();
		let rel = origin - self.start;
		let lateral = dir - unit * dir.dot(unit);
		let t = (-rel.dot(lateral) / lateral.length_squared().max(1e-6)).clamp(0., reach);
		let u = (origin + t * dir - self.start).dot(unit).clamp(0., axis.length());
		let on_guard = self.start + unit * u;
		let depth = (on_guard - origin).dot(dir).clamp(0., reach);
		let diff = origin + depth * dir - on_guard;
		(diff.length_squared() <= (0.5 * (radius + self.radius) + 0.046).powi(2)).then_some(
			Contact {
				collider: self.owner,
				point: on_guard,
				normal: diff.normalize_or(-dir),
				depth,
				blocked: true,
				parry: self.moving,
			},
		)
	}
}

struct Contact {
	blocked: bool,
	parry: bool,
	collider: Entity,
	point: Vec3,
	normal: Vec3,
	depth: f32,
}

/// Trace successive radial segments in chronological order. A near solid
/// wins even when the blade tip has already passed through a thin wall.
fn sweep(
	spatial: &SpatialQuery,
	guards: &[Defense],
	parents: &Query<&ChildOf>,
	actor: Entity,
	root: &GlobalTransform,
	prev: Transform,
	now: Transform,
	blade: character_items::melee::BladeProfile,
) -> Option<Contact> {
	let mut filter = SpatialQueryFilter::from_mask([
		PhysicsInteractionLayer::Fixed,
		PhysicsInteractionLayer::Animated,
	]);
	filter.excluded_entities.insert(actor);
	let length = blade.length;
	let sphere = Collider::sphere(blade.radius);
	let mut config = ShapeCastConfig::from_max_distance(length - 0.12);
	config.compute_contact_on_penetration = true;
	config.ignore_origin_penetration = false;
	let distance = prev.rotation.angle_between(now.rotation) * length
		+ prev.translation.distance(now.translation);
	let steps = (distance / (blade.radius * 1.65)).ceil().clamp(1., 24.) as usize;
	for i in 1..=steps {
		let t = i as f32 / steps as f32;
		let dir = root.rotation() * prev.rotation.slerp(now.rotation, t) * Vec3::Y;
		let origin = root.transform_point(prev.translation.lerp(now.translation, t)) + dir * 0.12;
		let mut nearest: Option<Contact> = None;
		spatial.shape_hits_callback(
			&sphere,
			origin,
			Quat::IDENTITY,
			Dir3::new(dir).ok()?,
			&config,
			&filter,
			|hit| {
				if !is_descendant_of(hit.entity, actor, parents)
					&& nearest.as_ref().is_none_or(|c| c.depth > hit.distance)
				{
					nearest = Some(Contact {
						blocked: false,
						parry: false,
						collider: hit.entity,
						point: hit.point1,
						normal: hit.normal1.normalize_or(-dir),
						depth: hit.distance,
					});
				}
				true
			},
		);
		for guard in guards.iter().filter(|g| g.owner != actor) {
			if let Some(c) = guard.intercept(origin, dir, length - 0.12, blade.radius) {
				if nearest.as_ref().is_none_or(|old| c.depth < old.depth) {
					nearest = Some(c);
				}
			}
		}
		if nearest.is_some() {
			return nearest;
		}
	}
	None
}

pub(crate) fn resolve(
	spatial: Option<SpatialQuery>,
	mut guards: Local<Vec<Defense>>,
	mut actors: Query<(
		Entity,
		&mut FisticuffsUser,
		Option<&RoutedActorControl>,
		Option<&ActorControlStatus>,
		Option<&Children>,
	)>,
	visuals: Query<&GlobalTransform, With<CharacterRoot>>,
	parents: Query<&ChildOf>,
	health: Query<&Health>,
	hurtboxes: Query<&HurtboxOf>,
	mut impacts: MessageWriter<FisticuffsImpact>,
	mut hits: MessageWriter<Hit>,
) {
	let Some(spatial) = spatial else { return };
	guards.clear();
	for (actor, user, input, status, kids) in actors.iter() {
		let Some(hands) = user.guard.hands else { continue };
		if status.is_some_and(|s| !s.is_delivered()) {
			continue;
		}
		let Some(input) = input.and_then(|c| c.get()) else { continue };
		let Some(root) = kids.and_then(|c| c.iter().find_map(|id| visuals.get(id).ok())) else {
			continue;
		};
		let sample = input.payload();
		for (i, h) in hands.into_iter().enumerate() {
			let Some(relic) = user.guard.blades[i] else { continue };
			let blade = relic.profile();
			let l = blade.length;
			let moving = user.guard.history.last
				== Some((input.binding(), sample.sequence().wrapping_sub(1)))
				&& user.guard.history.strokes[i].previous.is_some_and(|old| {
					tip(old, l).distance(tip(h, l)) > 3.5 * sample.delta().as_secs_f32()
				});
			guards.push(Defense {
				owner: actor,
				radius: blade.radius,
				start: root.transform_point(tip(h, 0.12)),
				end: root.transform_point(tip(h, l)),
				moving,
			});
		}
	}
	for (actor, mut user, input, status, kids) in &mut actors {
		let Some(hands) = user.guard.hands else { continue };
		if status.is_some_and(|s| !s.is_delivered()) {
			continue;
		}
		let Some(input) = input.and_then(|c| c.get()) else { continue };
		let Some(root) =
			kids.and_then(|children| children.iter().find_map(|id| visuals.get(id).ok()))
		else {
			continue;
		};
		let sample = input.payload();
		let blades = user.guard.blades;
		let history = &mut user.guard.history;
		if history.last != Some((input.binding(), sample.sequence().wrapping_sub(1))) {
			*history = default();
		}
		history.last = Some((input.binding(), sample.sequence()));
		for (i, hand) in hands.into_iter().enumerate() {
			let stroke = &mut history.strokes[i];
			let Some(relic) = blades[i] else { continue };
			let blade = relic.profile();
			let length = blade.length;
			let Some((prev, speed)) = stroke.advance(hand, length, sample.delta().as_secs_f32())
			else {
				continue;
			};
			let Some(c) = sweep(&spatial, &guards, &parents, actor, root, prev, hand, blade) else {
				continue;
			};
			stroke.consumed = true;
			stroke.cooldown = if c.parry { 0.42 } else { blade.recovery };
			let collider = c.collider;
			let hurtbox = hurtboxes.get(collider).ok().map(HurtboxOf::host);
			let parent = parents.get(collider).ok().map(|p| p.parent());
			let owner = Health::entity_or_hurtbox_or_parent(
				collider,
				hurtbox,
				parent,
				health.contains(collider),
				hurtbox.is_some_and(|id| health.contains(id)),
				parent.is_some_and(|id| health.contains(id)),
			);
			let target = (!c.blocked && owner != actor && health.contains(owner)).then_some(owner);
			let side = if i == 0 { Side::Left } else { Side::Right };
			impacts.write(FisticuffsImpact {
				attacker: actor,
				side,
				collider,
				target,
				point: c.point,
				normal: c.normal,
			});
			if let Some(target) = target {
				hits.write(Hit {
					target,
					source: Some(actor),
					amount: (7. + speed * 1.42).min(28.),
					point: c.point,
					allow_self: false,
				});
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn a_crossing_blade_intercepts_but_a_low_guard_does_not() {
		let guard = Defense {
			owner: Entity::PLACEHOLDER,
			start: Vec3::new(-0.4, 0., 0.6),
			end: Vec3::new(0.4, 0., 0.6),
			moving: true,
			radius: 0.104,
		};
		let c = guard.intercept(Vec3::ZERO, Vec3::Z, 1., 0.104).unwrap();
		assert!(c.blocked && c.parry);
		assert!(guard.intercept(Vec3::Y, Vec3::Z, 1., 0.104).is_none());
		assert!(guard.intercept(Vec3::ZERO, Vec3::Z, 0.15, 0.104).is_none());
	}
	#[test]
	fn one_contact_per_stroke_until_settled_and_recovered() {
		let mut s = Stroke::default();
		let high = Transform::IDENTITY;
		let thrust = Transform::from_rotation(Quat::from_rotation_x(1.57));
		assert!(s.advance(high, 1., 0.016).is_none());
		assert!(s.advance(thrust, 1., 0.016).is_some());
		s.consumed = true;
		s.cooldown = 0.2;
		assert!(s.advance(high, 1., 0.016).is_none());
		assert!(s.advance(high, 1., 0.016).is_none());
		assert!(s.advance(thrust, 1., 0.016).is_none());
		assert!(s.advance(thrust, 1., 0.2).is_none());
		assert!(s.advance(high, 1., 0.016).is_some());
	}
}
