//! One mandible per decoded hunter template. It follows the neck through
//! the existing packed draw, including on the coarse mesh.
use super::Hide;
use crate::CharacterSpecies;
use bevy::prelude::*;

impl Hide {
	pub(super) fn add_jaw(&mut self, species: CharacterSpecies, far: bool) {
		let (length, width, depth, inset) = match species {
			CharacterSpecies::Brenal => (0.235, 0.058, 0.032, 0.036),
			CharacterSpecies::Croconot => (0.61, 0.218, 0.071, 0.058),
			_ => return,
		};
		// The nose tip is consistent across variants, in normalized bind space.
		let &[_, y, z] = self.points.iter().max_by(|a, b| a[2].total_cmp(&b[2])).unwrap();
		let pivot = Vec3::new(0., y - inset, z - length - 0.017);
		let hinge = [-pivot.z, pivot.y, 1., 0.];
		let mut panel = |points: [Vec3; 4], color: [f32; 3], moving: bool| {
			let start = self.points.len() as u32;
			for point in points {
				self.points.push((pivot + point).to_array());
				self.weights.push(if moving { hinge } else { [0., 0., 1., 0.] });
				self.colors.push([color[0], color[1], color[2], 0.]);
			}
			self.indices.extend([0, 1, 2, 0, 2, 3].map(|v| start + v));
		};
		let lip = [0.103, 0.027, 0.031];
		let gum = [0.36, 0.072, 0.057];
		let hide = if species == CharacterSpecies::Brenal {
			[0.58, 0.24, 0.099]
		} else {
			[0.43, 0.127, 0.053]
		};
		let ivory = [0.98, 0.79, 0.46];
		// Taper the chin into the cheek. Close the top with a dark mouth
		// lining so that the underside of the snout is never transparent.
		let rings = [
			(-0.18, 0.18, 0.1),
			(0.14, 1., 1.),
			(0.72, 0.94, 0.76),
			(0.96, 0.67, 0.46),
			(1., 0.12, 0.25),
		];
		let section = |(t, w, h): (f32, f32, f32)| {
			let x = w * width;
			let z = t * length;
			[
				Vec3::new(-x, 0., z),
				Vec3::new(x, 0., z),
				Vec3::new(x * 0.94, -depth * h * 0.33, z),
				Vec3::new(x * 0.53, -depth * h, z),
				Vec3::new(-x * 0.53, -depth * h, z),
				Vec3::new(-x * 0.94, -depth * h * 0.33, z),
			]
		};
		for [a, b] in rings.array_windows::<2>() {
			let (u, v) = (section(*a), section(*b));
			for (i, color) in [gum, lip, hide, ivory, hide, lip].into_iter().enumerate() {
				let j = (i + 1) % 6;
				panel([u[i], u[j], v[j], v[i]], color, true);
			}
		}
		if far {
			return;
		}
		let count = if species == CharacterSpecies::Brenal { 2 } else { 5 };
		for side in [-1., 1.] {
			for i in 0..count {
				let t = 0.84 - i as f32 * 0.55 / count as f32;
				let root = Vec3::new(side * width * (1. - 0.21 * t), 0., length * t);
				let size = depth * if i == 0 { 1.05 } else { 0.66 };
				for lower in [false, true] {
					let sign = if lower { 1. } else { -1. };
					let p = root
						+ Vec3::new(
							0.,
							-sign * depth * 0.18,
							if lower { -depth * 0.59 } else { 0. },
						);
					let tip = p + Vec3::new(0., sign * size, -size * 0.17);
					let d = Vec3::Z * depth * 0.25;
					let back = p - Vec3::X * side * depth * 0.45;
					for (a, b) in [(p - d, p + d), (p + d, back), (back, p - d)] {
						panel([a, b, tip, tip], ivory, lower);
					}
				}
			}
		}
	}
}
