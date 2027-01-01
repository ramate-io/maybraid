//! Ground-level route probes. Drive the production humanoid using normal motor
//! requests, never set a transform after spawning. Only active for opt-in walks.
use super::*;
use avian3d::prelude::{Collider, RigidBody};
use lod_avian::PhysicsInteractionLayer;
use player::{Grounded, LocomotionCapsule, MotorIntent, MotorSample, SpeedCapRequest};
use std::{io::Write, time::Instant};

#[derive(Component)]
pub(super) struct Walker;

const SETTLE: usize = 240;
pub(super) const PADS: &[(f32, f32, f32)] = &[
	(21636., 20764., 0.),
	(21626., 20792., std::f32::consts::FRAC_PI_2),
	(21641., 20792., -std::f32::consts::FRAC_PI_2),
	(21642., 20805., std::f32::consts::PI),
	(21632., 20770., 1.14),
	(21638., 20786., -1.14),
	(21620., 20780., 0.73),
];

// The example normally starts with only the menu shell. Without simulation
// participation, the world filter suppresses even valid motor requests.
pub(super) fn start_simulation(mut session: ResMut<maybraid_session::SessionCapabilities>) {
	if std::env::var_os("MAYBRAID_QUARTER_ROUTE").is_some() {
		eprintln!("SESSION simulation before play={}", session.simulation_active());
		session.install_play(true);
	}
}

const HULL: LocomotionCapsule = LocomotionCapsule::HUMANOID;

// Build fixed compound colliders only for the street storey. These belong to the
// page that supplies its geometry and disappear when the page is evicted.
pub(super) fn collision(commands: &mut Commands, q: &Quarter, owner: Entity) {
	let mut cells = std::collections::BTreeMap::<(i32, i32), Vec<_>>::new();
	for part in &q.parts {
		let p = part.center;
		let s = part.scale;
		let r = part.rotation;
		let half_y = (r.inverse() * Vec3::Y).abs().dot(s) * 0.5;
		if p.y - half_y > 3. || p.y + half_y < -0.2 || s.min_element() <= 0. {
			continue;
		}
		let shape = match part.form {
			Form::Block | Form::Batter(_) if s.max_element() >= 0.32 && s.min_element() >= 0.06 => {
				Collider::cuboid(s.x, s.y, s.z)
			}
			Form::Frustum(1000) if s.x >= 0.08 && s.y >= 0.08 => Collider::cylinder(s.x, s.y),
			_ => continue,
		};
		let key = ((p.x / 8.).floor() as i32, (p.z / 8.).floor() as i32);
		cells.entry(key).or_default().push((p, r, shape));
	}
	if !cells.is_empty() {
		eprintln!(
			"COLLISION compounds={} shapes={}",
			cells.len(),
			cells.values().map(Vec::len).sum::<usize>()
		);
	}
	for parts in cells.into_values() {
		commands.spawn((
			ChildOf(owner),
			Transform::IDENTITY,
			RigidBody::Static,
			PhysicsInteractionLayer::fixed_layers(),
			Collider::compound(parts),
		));
	}
}

#[derive(Resource)]
pub(super) struct Route {
	site: Transform,
	view: View,
	goals: [Vec2; 2],
	leg: usize,
	frames: usize,
	best: f32,
	stalled: usize,
	last: Instant,
	csv: Vec<u8>,
	pos: Vec3,
	grounded: bool,
	screenshots: bool,
}
impl Route {
	pub fn start(commands: &mut Commands, site: Transform, view: View) {
		let (from, to) = match view.name {
			"sun-cross" => (view.eye.xz(), view.target.xz()),
			"iron-nave" => (Vec2::new(1.14, 21.), Vec2::new(1.14, -15.)),
			"lane" => (Vec2::new(0., 29.), Vec2::new(0., -9.)),
			"palm-stop" => (Vec2::new(-4.4, 32.), Vec2::new(-4.4, 0.)),
			"sun-gate" => (Vec2::new(view.eye.x, 54.), Vec2::new(view.eye.x, 87.)),
			_ => unreachable!(),
		};
		let (from, to) = if let Ok(segment) = std::env::var("MAYBRAID_ROUTE_XZ") {
			let [x, z, u, v]: [f32; 4] = segment
				.split(',')
				.map(|s| s.parse::<f32>().expect("route coordinate"))
				.collect::<Vec<_>>()
				.try_into()
				.expect("x,z,u,v");
			assert!(
				[x, z, u, v].into_iter().all(f32::is_finite)
					&& Vec2::new(x, z).distance(Vec2::new(u, v)) > 1.
			);
			(Vec2::new(x, z), Vec2::new(u, v))
		} else {
			(from, to)
		};
		let pos = Vec3::new(from.x, HULL.spawn_height() + 0.12, from.y);
		let body = commands
			.spawn((Walker, Transform::from_translation(site.transform_point(pos))))
			.id();
		player::apply_character_controller(commands, body, HULL);
		eprintln!("ROUTE {} {from:?} -> {to:?} -> {from:?}", view.name);
		commands.insert_resource(Self {
			site,
			view,
			goals: [to, from],
			leg: 0,
			frames: 0,
			best: f32::INFINITY,
			stalled: 0,
			last: Instant::now(),
			csv: b"frame,leg,ms,x,y,z,grounded,tiles,pages,parts,floors,width,height\n".to_vec(),
			pos,
			grounded: false,
			screenshots: std::env::var_os("MAYBRAID_ROUTE_STILLS").is_some(),
		});
	}
	pub fn snapshot(&self) -> Option<String> {
		(self.screenshots && self.frames >= SETTLE && (self.frames - SETTLE) % 150 == 0)
			.then(|| format!("route-{:04}.png", self.frames))
	}
	pub fn camera(&self) -> View {
		let eye = self.pos + Vec3::Y * (1.62 - HULL.half_height());
		let d = (self.goals[self.leg] - eye.xz()).normalize_or_zero();
		View { eye, target: eye + Vec3::new(d.x, 0.09, d.y), fov: 1.18, ..self.view }
	}
	pub fn sample(
		&mut self,
		output: &Path,
		size: UVec2,
		ready: usize,
		scene: &lod::Scene,
		floors: usize,
	) -> Option<AppExit> {
		let now = Instant::now();
		let ms = now.duration_since(self.last).as_secs_f64() * 1000.;
		self.last = now;
		self.frames += 1;
		if self.frames <= SETTLE {
			return None;
		}
		if self.frames == SETTLE + 1 || ms > 30. {
			let now = std::time::SystemTime::now()
				.duration_since(std::time::UNIX_EPOCH)
				.unwrap()
				.as_secs_f64();
			eprintln!("INTERVAL {} {now:.6} {ms:.3}", self.frames - SETTLE);
		}
		let p = self.pos;
		let parts = scene.pages.values().map(|p| p.parts.len()).sum::<usize>();
		writeln!(
			self.csv,
			"{},{},{ms:.6},{:.4},{:.4},{:.4},{},{ready},{},{parts},{floors},{},{}",
			self.frames - SETTLE,
			self.leg,
			p.x,
			p.y,
			p.z,
			self.grounded as u8,
			scene.pages.len(),
			size.x,
			size.y
		)
		.unwrap();
		let distance = p.xz().distance(self.goals[self.leg]);
		if distance < self.best - 0.05 {
			self.best = distance;
			self.stalled = 0;
		} else {
			self.stalled += 1;
		}
		let hit = distance < 0.24;
		if hit && self.leg == 0 {
			self.leg = 1;
			self.best = f32::INFINITY;
			self.stalled = 0;
		} else if hit || self.stalled >= 120 || p.y < -0.1 || self.frames > 3000 {
			eprintln!(
				"END reached={hit} frame={} position={p:?} remaining={distance}",
				self.frames
			);
			std::fs::write(
				output.join(if self.screenshots { "unscored.csv" } else { "walk.csv" }),
				&self.csv,
			)
			.expect("save route");
			return Some(if hit { AppExit::Success } else { AppExit::error() });
		}
		None
	}
}
pub(super) fn drive(
	route: Option<ResMut<Route>>,
	mut body: Query<
		(
			&Transform,
			Has<Grounded>,
			&mut MotorIntent,
			&player::MoveWish,
			&avian3d::prelude::LinearVelocity,
		),
		With<Walker>,
	>,
) {
	let Some(mut r) = route else { return };
	let Ok((t, grounded, mut intent, wish, velocity)) = body.single_mut() else { return };
	r.pos = r.site.rotation.inverse() * (t.translation - r.site.translation);
	r.grounded = grounded;
	if r.frames == SETTLE + 15 {
		eprintln!(
			"MOTOR at {:?} wish={:?} velocity={:?} grounded={grounded}",
			r.pos, wish.0, velocity.0
		);
	}
	let delta = if r.frames >= SETTLE {
		(r.goals[r.leg] - r.pos.xz()).normalize_or_zero()
	} else {
		Vec2::ZERO
	};
	let mut sample = MotorSample::translation(r.site.rotation * Vec3::new(delta.x, 0., delta.y));
	sample.speed_cap = SpeedCapRequest::Set(3.6);
	intent.set_standard(sample);
}

// A shared street datum on adjacent pads. The gate and the centre aisle align.
// Keep the same detail intervals as in the standalone hall.
pub(super) fn annex(q: &mut Quarter, seed: u32) {
	let mut hall = Quarter::generate(QuarterKind::IronHall, seed);
	let offset = annex_offset(q);
	let base = q.parts.len();
	for part in &mut hall.parts {
		part.center += offset;
	}
	for range in &mut hall.details {
		range.parts.start += base;
		range.parts.end += base;
	}
	for lamp in &mut hall.lamps {
		lamp.at += offset;
	}
	for tree in hall.trees.iter_mut().chain(&mut hall.saplings) {
		*tree += offset;
	}
	q.parts.extend(hall.parts);
	q.details.extend(hall.details);
	q.lamps.extend(hall.lamps);
	q.trees.extend(hall.trees);
	q.saplings.extend(hall.saplings);
}
pub(super) fn annex_offset(q: &Quarter) -> Vec3 {
	let gate = q.views.iter().find(|v| v.name == "sun-gate").unwrap();
	Vec3::new(gate.eye.x, 0., 67.5 + 37.)
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn adjacent_hall_keeps_its_detail_ranges_and_lines_up_with_gate() {
		for seed in [7, 17, 73] {
			let mut sun = Quarter::generate(QuarterKind::Sanctuary, seed);
			let hall = Quarter::generate(QuarterKind::IronHall, seed);
			let base = sun.parts.len();
			let ranges = sun.details.len();
			let offset = annex_offset(&sun);
			annex(&mut sun, seed);
			assert_eq!(sun.parts.len(), base + hall.parts.len());
			assert_eq!(sun.details.len(), ranges + hall.details.len());
			for (a, b) in sun.details[ranges..].iter().zip(&hall.details) {
				assert_eq!(a.layer, b.layer);
				assert_eq!(a.parts, (base + b.parts.start)..(base + b.parts.end));
			}
			assert_eq!(sun.parts[base].center, hall.parts[0].center + offset);
			assert_eq!(sun.parts[base].center.z - 0.5 * sun.parts[base].scale.z, 67.5);
			assert_eq!(
				sun.parts[base].center.x,
				sun.views.iter().find(|v| v.name == "sun-gate").unwrap().eye.x
			);
		}
	}
	#[test]
	fn controller_probe_installs_the_character_motor() {
		let mut world = World::new();
		let q = Quarter::generate(QuarterKind::IronHall, 73);
		let view = *q.views.iter().find(|v| v.name == "iron-nave").unwrap();
		Route::start(&mut world.commands(), Transform::IDENTITY, view);
		world.flush();
		let mut bodies=world.query_filtered::<(&RigidBody,&Collider,&MotorIntent), (With<Walker>,With<player::CharacterController>)>();
		assert_eq!(*bodies.single(&world).unwrap().0, RigidBody::Dynamic);
	}
}

// macOS compiles the first visible variants synchronously. Include off-axis
// meshes in view specialization briefly during loading. Keep normal visibility,
// layers, distance ranges and GPU clipping, then restore CPU culling well
// before the first sample. Never remove a flag owned by another plugin.
pub(super) fn prime_view(
	mut commands: Commands,
	camera: Query<(Entity, &Camera, Has<bevy::camera::visibility::NoCpuCulling>), With<Camera3d>>,
	study: Res<Study>,
	mut active: Local<u32>,
	mut owned: Local<Option<Entity>>,
) {
	use bevy::camera::visibility::NoCpuCulling;
	if !cfg!(target_os = "macos") || *active > 16 || !study.controller {
		return;
	}
	let Ok((entity, camera, unculled)) = camera.single() else { return };
	if !camera.is_active {
		return;
	}
	*active += 1;
	if *active == 12 && !unculled && std::env::var_os("MAYBRAID_QUARTER_NO_PRIME").is_none() {
		commands.entity(entity).insert(NoCpuCulling);
		*owned = Some(entity);
		eprintln!("Start district view warmup");
	} else if *active == 16 {
		if let Some(id) = owned.take() {
			commands.entity(id).remove::<NoCpuCulling>();
			eprintln!("Restored district view culling");
		}
	}
}
