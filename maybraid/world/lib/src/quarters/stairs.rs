//! A resident patrol owns an adjacent pair of landings. Decks and flights
//! stream with the geometry. Only occupied lanes carry an AI host.
use super::{
	residents::{group, ResidentOf},
	*,
};
use avian3d::prelude::{Collider, RigidBody};
use lod_avian::PhysicsInteractionLayer;
use mob_characters::brenal::CrowdPatch;
use mob_intelligence::MemberOf;
use mob_scenes::MobKind;
use player::{MotorIntent, MotorSample};
use std::f32::consts::PI;
use threat_management_intelligence::{ThreatManagementIntelligence, ThreatTactic};
use urbanization_developments::quarters::{CourtDeck, Landing, Stairs};

type Shape = (Vec3, Quat, Collider);

fn slab(parts: &mut Vec<Shape>, center: Vec3, width: f32, depth: f32) {
	parts.push((center - Vec3::Y * 0.10, Quat::IDENTITY, Collider::cuboid(width, 0.2, depth)));
}

fn ramp(parts: &mut Vec<Shape>, start: Vec3, end: Vec3, width: f32) {
	let delta = end - start;
	let dir = delta.normalize();
	let right = Vec3::Y.cross(dir).normalize();
	let rotation = Quat::from_mat3(&Mat3::from_cols(right, dir.cross(right), dir));
	parts.push((
		(start + end) * 0.5 - rotation * Vec3::Y * 0.08,
		rotation,
		Collider::cuboid(width, 0.16, delta.length()),
	));
}

pub(super) fn tread(q: &Quarter, part: &Instance) -> bool {
	let Some(first) = q.landings.first() else { return false };
	let s = part.scale;
	match first.stairs {
		Stairs::Crossing => s == Vec3::new(1.94, 0.206, 0.4),
		Stairs::Court { deck: CourtDeck::Return, .. } => s == Vec3::new(0.30, 0.22, 2.2),
		Stairs::Court { .. } => s == Vec3::new(1.98, 0.192, 0.30),
		Stairs::Shop { .. } => s == Vec3::new(1.45, 0.21, 5.03 / 21.),
		Stairs::Drum => false,
		Stairs::Flight(..) => part.form == Form::Block && s.y == Stairs::FLIGHT_TREAD,
	}
}

// Own just the slopes and intermediate switchback. The rendered plates
// already have colliders on the exterior page, including the stair cutouts.
fn shapes(l: Landing) -> Vec<Shape> {
	let mut parts = Vec::new();
	let up = l.level + 1 < l.levels;
	let h = l.rise;
	let v = Vec3::new;
	match l.stairs {
		Stairs::Court { deck, x } => {
			if up && deck == CourtDeck::Return {
				ramp(&mut parts, v(-3.4, 0., -2.4), v(-0.1, h * 0.5, -2.4), 2.2);
				if l.level > 0 {
					slab(&mut parts, v(0.85, h * 0.5, -3.5), 1.9, 4.4);
				}
				ramp(&mut parts, v(-0.1, h * 0.5, -4.6), v(-3.4, h, -4.6), 2.2);
			} else if up {
				ramp(&mut parts, v(x, 0., 3.15), v(x, h, -3.15), 1.98);
			}
		}
		Stairs::Shop { width } => {
			let x = 1.075 - width * 0.5;
			if up {
				ramp(&mut parts, v(x, 0., 2.50), v(x, h, -2.53), 1.45);
			}
		}
		Stairs::Crossing => {
			for sign in [-1., 1.] {
				ramp(
					&mut parts,
					v(sign * 5.5, 0., sign * 10.42),
					v(sign * 5.5, h, sign * 2.02),
					1.94,
				);
			}
		}
		Stairs::Drum => {}
		Stairs::Flight(run, width, _) => {
			ramp(&mut parts, Vec3::ZERO, v(0., h, run), width);
		}
	}
	parts
}

fn spiral(l: Landing) -> Collider {
	let mut vertices = Vec::new();
	let mut triangles = Vec::new();
	let steps = if l.level + 1 < l.levels { 24 } else { 4 };
	for j in 0..=steps {
		let dir = Quat::from_rotation_y((j as f32 - 2.) * PI / 12.) * Vec3::Z;
		let height = l.rise * (j as f32 - 4.).max(0.) / 20.;
		for r in [1.908, 3.6] {
			vertices.push(dir * r + Vec3::Y * height);
		}
		if j > 0 {
			let a = 2 * j - 2;
			triangles.extend([[a, a + 1, a + 2], [a + 2, a + 1, a + 3]]);
		}
	}
	Collider::trimesh(vertices, triangles)
}

pub(super) fn collision(commands: &mut Commands, q: &Quarter, owner: Entity) {
	for &l in &q.landings {
		let parts = shapes(l);
		let mut add = |shape| {
			commands.spawn((
				ChildOf(owner),
				Transform::from_translation(l.at).with_rotation(l.rotation),
				RigidBody::Static,
				PhysicsInteractionLayer::fixed_layers(),
				shape,
			));
		};
		if !parts.is_empty() {
			add(Collider::compound(parts));
		}
		if l.stairs == Stairs::Drum {
			add(spiral(l));
		}
	}
}

// Traverse from the upper room to the lower landing and back. Keep an
// explicit turn on every switchback. No straight-line shortcuts across voids.
fn path(l: Landing) -> Vec<Vec3> {
	let h = l.rise;
	let v = Vec3::new;
	let mut stops = match l.stairs {
		Stairs::Court { deck: CourtDeck::Return, .. } => vec![
			v(-4.7, h, -2.4),
			v(-4.7, h, -4.6),
			v(0.75, h * 0.5, -4.6),
			v(0.75, h * 0.5, -2.4),
			v(-4.7, 0., -2.4),
			v(-4.7, 0., 0.),
		],
		Stairs::Court { deck, x } => {
			let lane = if deck == CourtDeck::Pylon { 0.65 } else { x + 1.86 };
			vec![v(lane, h, -4.03), v(x, h, -4.03), v(x, 0., 4.21), v(lane, 0., 4.21)]
		}
		Stairs::Shop { width } => {
			let x = 1.075 - width * 0.5;
			let lane = 2.34 - width * 0.5;
			vec![
				v(0., h, 2.95),
				v(lane, h, 2.95),
				v(lane, h, -3.),
				v(x, h, -3.),
				v(x, 0., 2.95),
				v(lane, 0., 2.95),
			]
		}
		Stairs::Crossing => vec![v(1.5, h, 0.), v(5.5, h, 0.), v(5.5, 0., 11.1), v(3., 0., 11.1)],
		Stairs::Flight(run, ..) => vec![v(0., h, run + 1.), v(0., 0., -1.)],
		Stairs::Drum => {
			let mut p = vec![v(0., h, 0.84)];
			for j in (0..=24).rev() {
				let y = h * ((j as f32 - 2.) / 20.).clamp(0., 1.);
				p.push(Quat::from_rotation_y(j as f32 * PI / 12.) * v(0., y, 2.8));
			}
			p.push(v(0., 0., 0.84));
			p
		}
	};
	for p in &mut stops {
		*p = l.at + l.rotation * *p;
	}
	stops
}

// Keep lane assignments stable when neighbouring room pages are re-sorted.
#[derive(Default)]
pub struct Storeys {
	pages: Vec<(Entity, Landing)>,
	active: [Option<(Entity, Landing)>; 3],
	last: Option<Vec3>,
}

impl Storeys {
	pub(super) fn add(&mut self, page: Entity, q: &Quarter) {
		self.pages.extend(q.landings.iter().map(|&l| (page, l)));
		self.last = None;
	}
	pub(super) fn remove(&mut self, page: Entity) {
		self.pages.retain(|(p, _)| *p != page);
		self.last = None;
	}
	fn connected(&self, l: Landing) -> bool {
		if let Stairs::Flight(.., patrol) = l.stairs {
			return patrol;
		}
		l.stairs == Stairs::Crossing
			|| (l.level + 1 < l.levels
				&& self.pages.iter().any(|(_, upper)| {
					upper.level == l.level + 1
						&& upper.at.distance_squared(l.at + Vec3::Y * l.rise) < 0.001
				}))
	}
	pub(super) fn update(
		&mut self,
		commands: &mut Commands,
		root: Entity,
		site: Transform,
		eye: Vec3,
		seed: u32,
	) {
		if self.last.is_some_and(|p| p.distance_squared(eye) < 1.) {
			return;
		}
		self.last = Some(eye);
		let distance = |l: Landing| (l.at + Vec3::Y * l.rise - eye).length_squared();
		for i in 0..self.active.len() {
			if let Some((host, l)) = self.active[i] {
				if distance(l) > 34. * 34.
					|| !self.pages.iter().any(|(_, p)| *p == l)
					|| !self.connected(l)
				{
					commands.entity(host).try_despawn();
					self.active[i] = None;
				}
			}
		}
		if self.pages.is_empty() || self.active.iter().all(Option::is_some) {
			return;
		}
		if std::env::var_os("MAYBRAID_HCSG_QUARTER").is_some()
			&& std::env::var("MAYBRAID_QUARTER_RESIDENTS").as_deref() == Ok("off")
		{
			return;
		}
		for i in 0..self.active.len() {
			if self.active[i].is_some() {
				continue;
			}
			let Some(l) =
				self.pages
					.iter()
					.map(|(_, l)| *l)
					.filter(|&l| {
						distance(l) < 26. * 26.
							&& self.connected(l) && !self.active.iter().flatten().any(|(_, other)| {
							other.at.xz().distance_squared(l.at.xz()) < 1.
								&& other.level.abs_diff(l.level) <= 1
						})
					})
					.min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
			else {
				break;
			};
			let points: Vec<_> = path(l).into_iter().map(|p| site.transform_point(p)).collect();
			let at = points[0];
			let role = if l.stairs == Stairs::Crossing { MobKind::Guard } else { MobKind::Pleb };
			let Some(mob) =
				group(role, seed.wrapping_add(u32::from(l.level) * 31 + i as u32), &[at])
			else {
				continue;
			};
			let host = mob
				.into_scene()
				.with_high_radius(60.)
				.with_retain_radius(75.)
				.spawn(commands, Transform::from_translation(at));
			commands.entity(host).insert((
				ResidentOf(root),
				CrowdPatch::new(root, 4 + i),
				GlobalTransform::from_translation(at),
				Patrol { points, level: l.level, kind: l.stairs },
			));
			self.active[i] = Some((host, l));
		}
	}
}

#[derive(Component)]
pub(super) struct Patrol {
	points: Vec<Vec3>,
	level: u8,
	kind: Stairs,
}

#[derive(Component, Default)]
pub(super) struct Progress {
	target: usize,
	back: bool,
	pause: f32,
	ticks: u32,
}

pub(super) fn bind(
	mut commands: Commands,
	hosts: Query<&Patrol>,
	bindings: Query<&mob_intelligence::RosterBinding, Added<mob_intelligence::RosterBinding>>,
) {
	for b in &bindings {
		if let Ok(route) = hosts.get(b.host) {
			commands.entity(b.body).insert((
				Progress::default(),
				mob_intelligence::MobRespawnSupport::new(
					poi_intelligence::PoiSupport::Floor,
					Some(route.points[0].y),
				),
			));
		}
	}
}

// Feed the regular controller only when tactical AI has no active response.
// The motor, gravity and collision solver own all displacement.
pub(super) fn drive(
	time: Res<Time>,
	hosts: Query<&Patrol>,
	mut walkers: Query<
		(
			&MemberOf,
			&Transform,
			&mut Progress,
			&mut MotorIntent,
			Option<&ThreatManagementIntelligence>,
			&player::LocomotionCapsule,
			Has<player::Grounded>,
		),
		(Without<damage::Downed>, Without<maybraid_spawns_support::PendingActorSupport>),
	>,
	mut trace: Local<Option<bool>>,
) {
	let trace = *trace.get_or_insert_with(|| std::env::var_os("MAYBRAID_HCSG_QUARTER").is_some());
	for (member, t, mut state, mut motor, threat, hull, grounded) in &mut walkers {
		let Ok(route) = hosts.get(member.mob) else { continue };
		if threat.is_some_and(|v| v.tactic != ThreatTactic::Ignore) {
			continue;
		}
		let p = t.translation - Vec3::Y * hull.half_height();
		let points = &route.points;
		let delta = points[state.target] - p;
		state.ticks += 1;
		if trace && state.ticks % 120 == 1 {
			eprintln!("STAIR host={:?} kind={:?} level={} tick={} target={} feet={p:?} goal={:?} grounded={grounded}",member.mob,route.kind,route.level,state.ticks,state.target,points[state.target]);
		}
		let mut wish = Vec3::ZERO;
		if state.pause > 0. {
			state.pause -= time.delta_secs();
		} else if delta.xz().length() < 0.18 && delta.y.abs() < 0.38 {
			let last = points.len() - 1;
			if state.target == 0 || state.target == last {
				if trace {
					eprintln!("LANDING host={:?} kind={:?} level={} tick={} upper={} feet={p:?} grounded={grounded}",member.mob,route.kind,route.level,state.ticks,state.target==0);
				}
				state.back = state.target == last;
				state.pause = 0.65;
			}
			if state.back {
				state.target -= 1;
			} else {
				state.target += 1;
			}
		} else {
			wish = delta.with_y(0.).normalize_or_zero() * 0.7;
		}
		// An outdoor plan can request a jump or a lateral escape into the
		// stairwell while a resident is deliberately waiting on a landing.
		motor.set_recovery(player::MotorRecovery::default());
		motor.set_npc_if_neq(MotorSample::translation(wish));
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use avian3d::prelude::{PhysicsPlugins, SpatialQuery, SpatialQueryFilter};
	use bevy::ecs::system::RunSystemOnce;

	fn pair(stairs: Stairs, rise: f32) -> [Landing; 2] {
		let a = Landing {
			at: Vec3::new(-12., rise, 9.),
			rotation: Quat::from_rotation_y(1.3),
			level: 1,
			levels: 3,
			rise,
			stairs,
		};
		[a, Landing { at: a.at + Vec3::Y * rise, level: 2, ..a }]
	}

	#[test]
	fn upper_plates_beams_and_pillars_collide_without_interior_pages() {
		use urbanization_developments::quarters::PalmSkin;
		let mut q = Quarter::default();
		let at = Vec3::Y * 7.64;
		let turn = Quat::from_rotation_y(1.3);
		let beam = Vec3::new(24., 6., 0.);
		let post = Vec3::new(31., 6., 0.);
		let pot = Vec3::new(0.46, 0.49, 17.8);
		q.parts.extend([
			Instance {
				form: Form::Palm(PalmSkin::Deck(CourtDeck::Gallery)),
				center: at,
				scale: Vec3::ONE,
				rotation: turn,
				finish: 0,
			},
			Instance {
				form: Form::Block,
				center: beam,
				scale: Vec3::new(0.2, 8., 0.2),
				rotation: Quat::from_rotation_z(1.1),
				finish: 0,
			},
			Instance {
				form: Form::Frustum(1247),
				center: pot,
				scale: Vec3::new(0.73, 0.51, 0.73),
				rotation: Quat::IDENTITY,
				finish: 0,
			},
			Instance {
				form: Form::Frustum(500),
				center: post,
				scale: Vec3::new(0.5, 4., 0.5),
				rotation: Quat::IDENTITY,
				finish: 0,
			},
		]);
		let mut w = World::new();
		let owner = w.spawn(Transform::IDENTITY).id();
		super::super::collision(&mut w.commands(), &q, owner);
		w.flush();
		let mut shapes = w.query::<(&Transform, &Collider)>();
		let mut hit = |p: Vec3, dir: Vec3| {
			shapes.iter(&w).any(|(t, c)| {
				c.cast_ray(t.translation, t.rotation, p - dir * 0.5, dir, 1., true).is_some()
			})
		};
		for [a, b, c, d] in CourtDeck::Gallery.panels() {
			assert!(hit(at + turn * Vec3::new((a + b) * 0.5, 0., (c + d) * 0.5), Vec3::NEG_Y));
		}
		assert!(!hit(at + turn * Vec3::new(-8., 0., 0.), Vec3::NEG_Y));
		assert!(hit(beam + Quat::from_rotation_z(1.1) * Vec3::Y * 2., Vec3::Z));
		assert!(hit(post, Vec3::Z));
		assert!(!hit(pot, Vec3::Y));
		assert!(!hit(post + Vec3::new(0.43, 1.8, 0.), Vec3::Z));
		w.despawn(owner);
		assert_eq!(shapes.iter(&w).count(), 0);
	}

	#[test]
	fn rotated_flights_have_continuous_physical_support() {
		for (kind, rise) in [
			(Stairs::Court { deck: CourtDeck::Gallery, x: -8. }, 3.8),
			(Stairs::Court { deck: CourtDeck::Return, x: -8. }, 3.8),
			(Stairs::Court { deck: CourtDeck::Pylon, x: -1.77 }, 3.8),
			(Stairs::Shop { width: 7.5 }, 3.95),
			(Stairs::Drum, 3.6),
			(Stairs::Crossing, 3.78),
		] {
			let mut app = App::new();
			app.add_plugins((
				MinimalPlugins,
				TransformPlugin,
				PhysicsPlugins::default(),
				bevy::asset::AssetPlugin::default(),
				bevy::mesh::MeshPlugin,
			));
			// Avian registers collider diagnostics in Plugin::finish. A slow
			// first frame can advance the fixed schedule during update.
			app.finish();
			app.cleanup();
			let world = app.world_mut();
			let [lower, upper] = pair(kind, rise);
			let mut q = Quarter::default();
			q.landings.push(lower);
			if kind == Stairs::Crossing {
				world.spawn((
					Transform::from_translation(lower.at - Vec3::Y * 0.1),
					RigidBody::Static,
					Collider::cuboid(60., 0.2, 60.),
				));
			} else {
				q.landings.push(upper);
			}
			let root = world.spawn(Transform::IDENTITY).id();
			// Reproduce the exterior geometry that owns both decks.
			for l in [lower, upper] {
				let mut add = |form, center, scale| {
					q.parts.push(Instance {
						form,
						center: l.at + l.rotation * center,
						scale,
						rotation: l.rotation,
						finish: 0,
					})
				};
				match kind {
					Stairs::Court { deck, .. } => add(
						Form::Palm(urbanization_developments::quarters::PalmSkin::Deck(deck)),
						Vec3::ZERO,
						Vec3::ONE,
					),
					Stairs::Shop { width } => {
						add(
							Form::Block,
							Vec3::new(0.94, -0.12, 0.22),
							Vec3::new(width - 1.88, 0.24, 8.1),
						);
						for (z, d) in [(-3.18, 1.3), (3.385, 1.77)] {
							add(
								Form::Block,
								Vec3::new(0.94 - width * 0.5, -0.12, z),
								Vec3::new(1.88, 0.24, d),
							);
						}
					}
					Stairs::Crossing => {
						add(Form::Block, Vec3::Y * (rise - 0.14), Vec3::new(27., 0.28, 4.04))
					}
					Stairs::Flight(..) => {}
					Stairs::Drum => {
						add(Form::Frustum(1000), Vec3::NEG_Y * 0.13, Vec3::new(1.94, 0.26, 1.94))
					}
				}
			}
			super::super::collision(&mut world.commands(), &q, root);
			world.flush();
			app.update();
			app.update();
			app.world_mut()
				.run_system_once(move |rays: SpatialQuery| {
					for segment in path(lower).windows(2) {
						for i in 0..=64 {
							let p = segment[0].lerp(segment[1], i as f32 / 64.);
							let hit = rays.cast_ray(
								p + Vec3::Y * 1.1,
								Dir3::NEG_Y,
								2.2,
								true,
								&SpatialQueryFilter::default(),
							);
							assert!(hit.is_some(), "missing floor for {kind:?} at {p:?}");
						}
					}
				})
				.unwrap();
		}
	}

	#[test]
	fn both_pages_required_and_lane_retired_with_either_one() {
		let mut app = App::new();
		app.add_plugins((
			MinimalPlugins,
			bevy::asset::AssetPlugin::default(),
			bevy::scene::ScenePlugin,
		));
		let w = app.world_mut();
		let root = w.spawn(Transform::IDENTITY).id();
		let pages = [w.spawn_empty().id(), w.spawn_empty().id()];
		let pair = pair(Stairs::Shop { width: 8. }, 3.95);
		let mut stack = Storeys::default();
		for i in 0..2 {
			let mut q = Quarter::default();
			q.landings.push(pair[i]);
			stack.add(pages[i], &q);
			stack.update(&mut w.commands(), root, Transform::IDENTITY, pair[0].at, 73);
			w.flush();
			assert_eq!(stack.active.iter().flatten().count(), i);
		}
		let host = stack.active[0].unwrap().0;
		assert_eq!(w.get::<CrowdPatch>(host).unwrap().lane(0), 4);
		assert_eq!(w.get::<Transform>(host).unwrap().translation, path(pair[0])[0]);
		stack.remove(pages[1]);
		stack.update(&mut w.commands(), root, Transform::IDENTITY, pair[0].at, 73);
		w.flush();
		assert!(w.get_entity(host).is_err());
		assert!(stack.active.iter().all(Option::is_none));
	}
}
