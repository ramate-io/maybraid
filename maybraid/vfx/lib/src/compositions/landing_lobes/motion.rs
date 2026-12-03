//! Analytic landing motion adapted from 070e97 (the reference sampled by PR #1663).
use bevy::prelude::*;
#[derive(Clone, Debug)]
pub(crate) struct Puff {
	pub id: u32,
	pub seed: u32,
	pub variant: usize,
	pub birth: f64,
	pub lifetime: f64,
	angle: f64,
	yaw: f64,
	yaw_change: f64,
	angle_change: f64,
	start: f64,
	end: f64,
	scale: [f64; 3],
	dissolve: f64,
	curl: f64,
	central: bool,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct State {
	pub transform: Transform,
	pub age: f64,
	pub threshold: f32,
}
impl Puff {
	pub fn configure(&mut self, strength: f32, dissolve_offset: f32) {
		self.end = self.start + (self.end - self.start) * strength as f64;
		self.dissolve = (self.dissolve + dissolve_offset as f64).clamp(0.0, 0.95);
	}
	fn smooth(v: f64) -> f64 {
		let v = v.clamp(0., 1.);
		v * v * (3. - 2. * v)
	}
	fn mix32(mut x: u32) -> u32 {
		x ^= x >> 16;
		x = x.wrapping_mul(0x7feb352d);
		x ^= x >> 15;
		x = x.wrapping_mul(0x846ca68b);
		x ^= x >> 16;
		x
	}
	fn random(seed: u32, id: u32, channel: u32) -> f64 {
		Self::mix32(
			seed ^ (id + 1).wrapping_mul(0x9e3779b9) ^ (channel + 1).wrapping_mul(0x85ebca6b),
		) as f64 / 4294967296.
	}

	pub const DURATION: f64 = 1.05;
	pub fn table(seed: u32, count: u32) -> Vec<Self> {
		let count = count.min(64);
		let central_count = count.min(2);
		let trailing_count = if count >= 5 { 2 } else { 0 };
		let ring_count = count - central_count - trailing_count;
		let r = |i, k| Self::random(seed, i, k);
		let d = Self::DURATION;
		let tau = std::f64::consts::TAU;
		let pi = std::f64::consts::PI;
		let mut out = Vec::with_capacity(count as usize);
		for i in 0..central_count {
			out.push(Self {
				id: i,
				seed: Self::mix32(seed ^ (i + 1).wrapping_mul(0x27d4eb2d)),
				variant: ((i + (3. * r(i, 2)) as u32) % 3) as usize,
				birth: i as f64 * 0.018 * d,
				lifetime: d * (0.255 + 0.055 * r(i, 3)),
				angle: tau * r(i, 4),
				yaw: tau * r(i, 5),
				yaw_change: 0.,
				angle_change: 0.03 * (2. * r(i, 6) - 1.),
				start: 0.025 * r(i, 7),
				end: 0.075 + 0.025 * r(i, 8),
				scale: [0.095, 0.071, 0.092],
				dissolve: 0.31 + 0.05 * r(i, 9),
				curl: 0.,
				central: true,
			});
		}
		let weights: Vec<_> = (0..ring_count).map(|i| 0.70 + 0.60 * r(i, 0)).collect();
		let sum: f64 = weights.iter().sum();
		let mut angle = tau * r(91, 1);
		for j in 0..ring_count {
			let i = j + 2;
			let birth = d * (0.027 + 0.108 * r(i, 1));
			let size = 1. + 0.22 * (2. * r(i, 3) - 1.);
			out.push(Self {
				id: i,
				seed: Self::mix32(seed ^ (i + 1).wrapping_mul(0x27d4eb2d)),
				variant: ((j + (2. * r(i, 4)) as u32) % 3) as usize,
				birth,
				lifetime: (d * (0.735 + 0.175 * r(i, 2))).min(d - birth),
				angle,
				yaw: angle + pi * (0.38 + 0.22 * r(i, 5)),
				yaw_change: 0.075 * (2. * r(i, 6) - 1.),
				angle_change: 0.055 * (2. * r(i, 7) - 1.),
				start: 0.105 + 0.065 * r(i, 8),
				end: 1.25 * (0.62 + 0.11 * r(i, 9)),
				scale: [0.292 * size, 0.146 * (0.86 + 0.24 * r(i, 10)), 0.275 * size],
				dissolve: 0.57 + 0.09 * r(i, 11),
				curl: 0.008 + 0.008 * r(i, 12),
				central: false,
			});
			angle += tau * weights[j as usize] / sum;
		}
		if trailing_count > 0 {
			let first = (r(80, 0) * ring_count as f64) as usize;
			for (k, j) in
				[first, (first + (ring_count as usize * 7 / 12).max(1)) % ring_count as usize]
					.into_iter()
					.enumerate()
			{
				let p = &out[j + 2];
				let i = central_count + ring_count + k as u32;
				out.push(Self {
					id: i,
					seed: Self::mix32(seed ^ (i + 1).wrapping_mul(0x27d4eb2d)),
					variant: (p.variant + 1) % 3,
					birth: d * (0.143 + 0.036 * r(i, 1)),
					lifetime: d * (0.64 + 0.08 * r(i, 2)),
					angle: p.angle + 0.075 * (2. * r(i, 3) - 1.),
					yaw: p.yaw + 0.20,
					yaw_change: 0.095 * (2. * r(i, 4) - 1.),
					angle_change: 0.06 * (2. * r(i, 5) - 1.),
					start: 0.36 + 0.03 * r(i, 6),
					end: p.end + 0.025,
					scale: p.scale.map(|v| v * 0.72),
					dissolve: 0.56 + 0.055 * r(i, 7),
					curl: 0.025 + 0.010 * r(i, 8),
					central: false,
				});
			}
		}
		out.sort_by(|a, b| a.birth.total_cmp(&b.birth).then(a.id.cmp(&b.id)));
		out
	}
	pub fn state(&self, time: f64) -> Option<State> {
		let age = time - self.birth;
		if age < 0. || age >= self.lifetime {
			return None;
		}
		let a = age / self.lifetime;
		let u = (a / 0.84).clamp(0., 1.);
		let radius = self.start + (self.end - self.start) * (1. - (1. - u).powi(3));
		let theta = self.angle + self.angle_change * Self::smooth(a / 0.85);
		let growth = 0.035 + 0.965 * Self::smooth(a / if self.central { 0.29 } else { 0.245 });
		let mut scale = self.scale.map(|v| v * growth);
		scale[1] *= (0.88 + 0.12 * Self::smooth((a - 0.08) / 0.52))
			* (1. + self.curl * Self::smooth((a - 0.12) / 0.55) / 0.15);
		let yaw = self.yaw + self.yaw_change * Self::smooth(a / 0.75);
		Some(State {
			transform: Transform {
				translation: Vec3::new(
					(theta.cos() * radius) as f32,
					0.004,
					(theta.sin() * radius) as f32,
				),
				rotation: Quat::from_rotation_y(-yaw as f32),
				scale: Vec3::from_array(scale.map(|v| v as f32)),
			},
			age,
			threshold: (-0.02 + 1.04 * Self::smooth((a - self.dissolve) / (0.96 - self.dissolve)))
				as f32,
		})
	}
}
