//! Optional first-person inspection of the two high marble wings.
//! Sample the actual block tops, including all the stair treads. This is
//! scoped to the wings and does not use the game's physics controller.
use super::*;
use std::f32::consts::FRAC_PI_2;

struct Block {
	min: Vec3,
	max: Vec3,
}

pub(super) struct Walk {
	blocks: Vec<Block>,
	foot: Vec3,
	start: Vec3,
	hall: Vec3,
	yaw: f32,
	pitch: f32,
}

const EYE: f32 = 1.62;
const STEP: f32 = 0.2;

impl Walk {
	pub(super) fn new(q: &Quarter) -> Self {
		let pos = |name| q.views.iter().find(|v| v.name == name).unwrap().eye - Vec3::Y * EYE;
		let start = pos("meridian-landing");
		let hall = pos("meridian-screen");
		let mut blocks = Vec::new();
		let mut collect = |p: &Instance| {
			// Aligned blocks cover the floors, wall cores, parapets, posts,
			// furniture and the vertical stanchions on either side of each run.
			if p.form != Form::Block
				|| (p.rotation * Vec3::Y).y < 0.9999
				|| (p.rotation * Vec3::X).x.abs() < 0.9999
			{
				return;
			}
			let min = p.center - p.scale * 0.5;
			let max = p.center + p.scale * 0.5;
			if max.y >= start.y - STEP && min.y < hall.y + 2. && min.z <= 7.5 && max.z >= -47.5 {
				blocks.push(Block { min, max });
			}
		};
		q.parts.iter().for_each(&mut collect);
		// Only the upper rooms can affect this walk, even if their visual
		// detail hasn't streamed in yet.
		let plan = q.ports.as_deref().unwrap();
		for room in plan.rooms() {
			plan.detail(room).parts.iter().for_each(&mut collect);
		}
		let mut walk = Self { blocks, foot: start, start, hall, yaw: -FRAC_PI_2, pitch: 0. };
		walk.advance(Vec3::ZERO);
		walk.start = walk.foot;
		walk
	}

	fn advance(&mut self, delta: Vec3) {
		let p = self.foot + delta;
		// Each seed can put the first crossing in a different pier.
		// Keep the initial approach and its turn into the stair accessible.
		let x = p.x.abs();
		let crossing = p.y <= self.start.y + STEP
			&& (18.0..=35.3).contains(&x)
			&& (self.start.z - 3.2..=self.start.z + 1.1).contains(&p.z);
		let stairs = (24.4..=33.4).contains(&x) && (-17.1..=-2.).contains(&p.z);
		let gallery = x >= 33.4 && p.y >= self.hall.y - STEP;
		if !(crossing || stairs || gallery) {
			return;
		}
		let edge =
			|block: &Block| (block.min.xz() - p.xz()).max(p.xz() - block.max.xz()).max_element();
		// Choose support before testing headroom. On a rising flight the
		// nose of the next tread may already be inside the body radius.
		let top = self
			.blocks
			.iter()
			.filter(|b| (b.max.y - p.y).abs() <= STEP && edge(b) <= 0.)
			.map(|b| b.max.y)
			.fold(f32::NEG_INFINITY, f32::max);
		if top.is_finite()
			&& !self
				.blocks
				.iter()
				.any(|b| b.max.y > top + STEP && b.min.y < top + 1.81 && edge(b) <= 0.32)
		{
			self.foot = p.with_y(top);
		}
	}

	pub(super) fn view(&mut self, keys: &ButtonInput<KeyCode>, dt: f32) -> View {
		use KeyCode::*;
		if keys.just_pressed(KeyR) || keys.just_pressed(KeyF) || keys.just_pressed(Tab) {
			let side = self.foot.x.signum() * if keys.just_pressed(Tab) { -1. } else { 1. };
			self.foot = if keys.just_pressed(KeyF) { self.hall } else { self.start };
			self.foot.x *= side;
			self.pitch = 0.;
			self.yaw = if keys.just_pressed(KeyF) { -2. * side } else { -FRAC_PI_2 * side };
		}
		let axis = |a, b| (keys.pressed(a) as i32 - keys.pressed(b) as i32) as f32;
		let dt = dt.min(0.1);
		self.yaw += axis(ArrowLeft, ArrowRight) * dt * 1.75;
		self.pitch = (self.pitch + axis(ArrowUp, ArrowDown) * dt * 1.4).clamp(-1.4, 1.4);
		let turn = Quat::from_rotation_y(self.yaw);
		let stride =
			turn * vec3(axis(KeyD, KeyA), 0., axis(KeyS, KeyW)).normalize_or_zero() * (dt * 3.6);
		let n = (stride.length() / 0.065).ceil() as usize;
		for _ in 0..n {
			self.advance(Vec3::X * stride.x / n as f32);
			self.advance(Vec3::Z * stride.z / n as f32);
		}
		let eye = self.foot + Vec3::Y * EYE;
		View {
			name: "meridian-walk",
			eye,
			target: eye - turn * Quat::from_rotation_x(self.pitch) * Vec3::Z,
			fov: 1.23,
		}
	}
}

#[test]
fn walk_both_wings_from_the_crossing_and_back() {
	for seed in [0, 73, 114] {
		let mut walk = Walk::new(&Quarter::meridian(seed, MeridianVault::Marble));
		for side in [1., -1.] {
			let mut path = vec![(walk.start.x, walk.start.z), (26.4, walk.start.z), (26.4, -5.3)];
			for i in 0..4 {
				path.extend([(26.4, -16.6), (30.5, -16.6), (30.5, -5.)]);
				if i < 3 {
					path.push((26.4, -5.));
				}
			}
			path.extend([
				(38.6, -5.),
				(38.6, 4.),
				(48.48, 4.),
				(48.48, 6.6),
				(48.48, 4.),
				(38.6, 4.),
				(38.6, -44.),
				(48.48, -44.),
				(48.48, -46.6),
			]);
			walk.foot = walk.start;
			walk.foot.x *= side;
			for &(x, z) in path.iter().chain(path.iter().rev()) {
				let target = vec2(side * x, z);
				let d = target - walk.foot.xz();
				let n = (d.length() / 0.055).ceil() as usize;
				for _ in 0..n {
					walk.advance(vec3(d.x, 0., d.y) / n as f32);
				}
				assert!(
					walk.foot.xz().distance(target) < 0.01,
					"{:?} heading to {target:?}",
					walk.foot
				);
				if x > 34. {
					assert!((walk.foot.y - walk.hall.y).abs() < 0.05);
				}
			}
			assert!((walk.foot.y - walk.start.y).abs() < 0.01);
		}
	}
}

#[test]
fn wing_controls_follow_the_selected_side() {
	let mut walk = Walk::new(&Quarter::meridian(73, MeridianVault::Marble));
	let mut keys = ButtonInput::default();
	keys.press(KeyCode::KeyW);
	let first = walk.view(&keys, 0.1);
	assert!(first.eye.x > walk.start.x && first.target.x > first.eye.x);
	keys.reset_all();
	for (key, expected) in
		[(KeyCode::Tab, walk.start), (KeyCode::KeyF, walk.hall), (KeyCode::KeyR, walk.start)]
	{
		keys.press(key);
		let view = walk.view(&keys, 0.016);
		assert!(view.eye.distance(expected.with_x(-expected.x) + Vec3::Y * EYE) < 0.001);
		assert!(view.target.x < view.eye.x);
		keys.reset_all();
	}
}
