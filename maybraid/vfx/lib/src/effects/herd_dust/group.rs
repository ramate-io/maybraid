//! Non-contact rear formation using caller-measured world support extents.
use crate::{
	effects::herd_dust::emission::{Birth, EmitterInput},
	effects::runtime_dust::{simulation::mix32, MotionPreset},
};
use bevy::math::DVec3;

#[derive(Clone, Copy, Debug)]
pub struct BodyExtent {
	pub height: f64,
	pub footprint: f64,
}
#[derive(Default)]
pub struct Group {
	previous: Vec<(u32, DVec3, bool)>,
	direction: DVec3,
	credit: f64,
	sequence: u32,
	pub representative_height: f64,
}
pub struct Formation {
	pub birth: Birth,
	pub size: f64,
	pub life: f64,
}
impl Group {
	pub fn sample(
		&mut self,
		time: f64,
		dt: f64,
		actors: &[(EmitterInput, BodyExtent)],
		seed: u32,
		enabled: bool,
		coverage: f64,
		preset: MotionPreset,
	) -> Vec<Formation> {
		let mut members = Vec::with_capacity(20);
		let mut velocity = DVec3::ZERO;
		let mut distance = 0.;
		for (e, extent) in actors {
			let previous =
				self.previous.iter().find(|(id, _, _)| *id == e.id).map(|(_, p, m)| (*p, *m));
			let n = e.ground.normal.normalize_or(DVec3::Y);
			let horizontal = e.velocity - n * e.velocity.dot(n);

			if e.discontinuous
				|| !e.ground.grounded
				|| horizontal.length() < if previous.is_some_and(|(_, m)| m) { 0.12 } else { 0.22 }
			{
				continue;
			}
			let Some((old, _)) = previous else {
				continue;
			};
			let delta = e.position - old;
			if delta.length() > 8. * dt + 1e-6 {
				continue;
			}
			members.push((*e, *extent));
			velocity += horizontal;
			distance += (delta - n * delta.dot(n)).length();
		}
		let previous = std::mem::take(&mut self.previous);
		self.previous = actors
			.iter()
			.map(|(e, _)| {
				let moving =
					previous.iter().find(|(id, _, _)| *id == e.id).is_some_and(|(_, _, m)| *m);
				(
					e.id,
					e.position,
					!e.discontinuous
						&& e.ground.grounded
						&& (e.velocity
							- e.ground.normal.normalize_or(DVec3::Y)
								* e.velocity.dot(e.ground.normal.normalize_or(DVec3::Y)))
						.length() >= if moving { 0.12 } else { 0.22 },
				)
			})
			.collect();
		if members.is_empty() || !enabled {
			self.credit = 0.;
			return Vec::new();
		}
		let target =
			(velocity * DVec3::new(1., 0., 1.)).normalize_or(self.direction.normalize_or(DVec3::Z));
		self.direction = self.direction.lerp(target, 1. - (-3. * dt).exp()).normalize_or(target);
		let n = members[0].0.ground.normal.normalize_or(DVec3::Y);
		let side = n.cross(self.direction).normalize_or(DVec3::X);
		let mut heights = members.iter().map(|(_, b)| b.height).collect::<Vec<_>>();
		heights.sort_by(f64::total_cmp);
		let height = heights[heights.len() / 2];
		self.representative_height = height;
		let centre = members.iter().map(|(e, _)| e.position).sum::<DVec3>() / members.len() as f64;
		let mut projections = members
			.iter()
			.map(|(e, _)| (e.position - centre).dot(self.direction))
			.collect::<Vec<_>>();
		projections.sort_by(f64::total_cmp);
		let rear_cut = projections[(projections.len() - 1) / 2];
		let mut regions = [(DVec3::ZERO, 0.); 4];
		for (e, body) in &members {
			let rel = e.position - centre;
			if rel.dot(self.direction) > rear_cut + body.footprint * 0.25 {
				continue;
			}
			let bin = if rel.dot(side) < 0. { 0 } else { 1 }
				+ if rel.dot(self.direction) < -height * 0.45 { 0 } else { 2 };
			let weight = (e.velocity.length() / height.max(0.1)).clamp(0.2, 2.);
			regions[bin].0 +=
				(e.position - self.direction * (body.footprint + height * 0.22)) * weight;
			regions[bin].1 += weight;
		}
		// Saturating concentration: doubling actors reinforces coverage, never doubles births.
		let credit = (distance / members.len() as f64) / height.max(0.1)
			* 5. * coverage
			* (1. + (members.len() as f64).sqrt() * 0.12);
		// Worst-case active groups remain below the controller budget, including
		// the occasional third lobe. Keep the original A emission untouched.
		self.credit += match preset {
			MotionPreset::A => credit,
			MotionPreset::B => credit.min(5.1 * dt),
			MotionPreset::C => (1.10 * credit).min(4.35 * dt),
		};
		self.credit = self.credit.min(2.);
		let mut out = Vec::with_capacity(3);
		if self.credit < 1. {
			return out;
		}
		self.credit -= 1.;
		let index = self.sequence as usize % 4;
		let mut region = regions[index];
		if region.1 == 0. {
			if let Some(r) = regions.iter().find(|r| r.1 > 0.) {
				region = *r;
			} else {
				return out;
			}
		}
		let key = mix32(seed ^ self.sequence.wrapping_mul(0x9e3779b9));
		self.sequence = self.sequence.wrapping_add(1);
		let region_centre = region.0 / region.1;
		let p = match preset {
			MotionPreset::A => region_centre,
			MotionPreset::B => {
				let lateral = (region_centre - centre).dot(side);
				region_centre + side * (lateral * 0.54 + lateral.signum() * height * 0.14)
			}
			MotionPreset::C => region_centre - self.direction * height * 0.20,
		};
		let size = height * 0.48 * coverage.sqrt();
		for (i, factor, offset, life) in [
			(0, 1., DVec3::ZERO, 1.8),
			(1, 0.72, side * height * 0.48 + n * height * 0.12, 1.45),
			(2, 0.48, -side * height * 0.45 - self.direction * height * 0.25, 2.3),
		] {
			if i == 2 && key % 3 != 0 {
				continue;
			}
			let mut position = p + offset + n * height * 0.025;
			let mut velocity = velocity / members.len() as f64 * 0.15;
			let mut size = size * factor;
			let mut life = life;
			match preset {
				MotionPreset::A => {}
				MotionPreset::B => {
					position += side * offset.dot(side) * 0.30;
					size *= 1.12;
					life *= 0.84;
				}
				MotionPreset::C => {
					if i == 0 {
						size *= 1.14;
						life *= 1.12;
					} else {
						position -= self.direction * height * (0.31 + 0.20 * i as f64);
						velocity -= self.direction * (0.69 + 0.26 * i as f64);
						life *= 1.04;
					}
				}
			}
			out.push(Formation {
				birth: Birth { time, position, velocity, seed: mix32(key ^ i) },
				size,
				life,
			});
		}
		out
	}
}

#[cfg(test)]
mod tests {
	use crate::effects::herd_dust::{
		emission::{EmitterInput, Ground},
		group::{BodyExtent, Group},
	};
	use crate::effects::runtime_dust::MotionPreset;
	use bevy::math::DVec3;

	#[test]
	fn cloud_emits_at_rear_using_measured_height_and_ignores_teleport() {
		let mut group = Group::default();
		let mut births = Vec::new();
		let dt = 1. / 120.;
		let frame = |t: f64, discontinuous: bool| {
			(0..12)
				.map(|id| {
					let x = (id / 4) as f64 * 0.6 + t * 2.;
					(
						EmitterInput {
							id,
							position: DVec3::new(x, 0., (id % 4) as f64 * 0.6),
							velocity: DVec3::X * 2.,
							ground: Ground::default(),
							discontinuous,
						},
						BodyExtent { height: if id % 3 == 0 { 0.6 } else { 1.2 }, footprint: 0.21 },
					)
				})
				.collect::<Vec<_>>()
		};
		for i in 0..120 {
			let t = i as f64 * dt;
			let b = group.sample(t, dt, &frame(t, false), 13, true, 1., MotionPreset::A);
			assert!(b.iter().all(|f| f.birth.position.x < t * 2. + 0.8));
			births.extend(b);
		}
		assert!(!births.is_empty());
		assert_eq!(group.representative_height, 1.2);
		assert!(group
			.sample(1., dt, &frame(22., true), 13, true, 1., MotionPreset::A)
			.is_empty());
		assert!(group
			.sample(1. + dt, dt, &frame(22. + dt, false), 13, false, 1., MotionPreset::A)
			.is_empty());
	}
}
