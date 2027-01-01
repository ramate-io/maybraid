use super::{frame::Frame, Palette};
use bevy_math::{vec2, vec3, Vec3};
use procedural_common::SeededHash;
use std::f32::consts::{PI, TAU};

// The second arch stays open from the landing to the back wall.
// Set the hoops outside a two-metre cross aisle, with the wheel shaft
// occupying the last bay on the riverside.
fn vats(hash: SeededHash) -> [(f32, f32); 3] {
	// Draw three of the five usable stations without replacement. The
	// order also determines which dye is in each vat.
	let mut sites = [(-5.4, 2.), (-5.4, -2.), (1.8, -2.), (1.8, 2.), (5.4, -2.)];
	for i in 0..3 {
		let remaining = sites.len() - i;
		let pick = (hash.unit(405 + i as u32) * remaining as f32) as usize;
		sites.swap(i, i + pick.min(remaining - 1));
	}
	[sites[0], sites[1], sites[2]]
}

impl Frame {
	pub fn workshop(&mut self, c: &Palette, hash: SeededHash) {
		self.block(vec3(0., -0.92, 0.), vec3(15., 1.84, 8.), &c.stone);
		self.block(vec3(0., 1.68, -3.71), vec3(14.8, 3.36, 0.36), &c.lime);
		self.block(vec3(0., 3.43, 0.), vec3(15.2, 0.34, 8.2), &c.oak);
		// Four open working bays with segmented masonry arches.
		for i in 0..=4 {
			let x = -7.2 + 3.6 * i as f32;
			for (y, h, w, material) in [
				(0.35, 0.7, 0.81, &c.stone),
				(1.24, 1.08, 0.54, &c.lime),
				(1.75, 0.18, 0.76, &c.cedar),
				(1.91, 0.14, 0.87, &c.stone),
			] {
				self.block(vec3(x, y, 3.55), vec3(w, h, w), material);
			}
			if i == 4 {
				break;
			}
			let center = vec3(x + 1.8, 1.91, 3.55);
			for j in 0..13 {
				let a = (j as f32 + 0.5) * PI / 13.;
				let r = vec3(1.58 * a.cos(), 1.21 * a.sin(), 0.);
				let normal = (a.sin() * 1.58).atan2(a.cos() * 1.21);
				let key = j == 6;
				self.radial(
					center + r,
					vec3(if key { 0.6 } else { 0.46 }, 0.42, if key { 0.89 } else { 0.67 }),
					normal,
					if key { &c.stone } else { &c.lime },
				);
			}
			// Spandrels occupy just the corners, clear of the arch opening.
			for side in [-1., 1.] {
				for k in 0..5 {
					let offset: f32 = 0.18 + 0.36 * k as f32;
					let low = 1.93 + 1.265 * (1. - ((offset + 0.10) / 1.76).powi(2)).sqrt();
					self.block(
						center + vec3(side * offset, (3.3 + low) * 0.5 - 1.91, 0.),
						vec3(0.36, 3.3 - low, 0.51),
						&c.lime,
					);
				}
			}
		}
		for side in [-1., 1.] {
			let x = 7.17 * side;
			self.block(vec3(x, 0.56, -0.2), vec3(0.5, 1.12, 7.1), &c.stone);
			for z in [-3.5, -1.15, 1.15, 3.5] {
				self.block(vec3(x, 2.12, z), vec3(0.44, 2.3, 0.44), &c.lime);
			}
			self.block(vec3(x, 3.03, 0.), vec3(0.5, 0.52, 7.), &c.lime);
		}
		// Open dye vats, hooped with dark ironwood.
		for (index, (x, z)) in vats(hash).into_iter().enumerate() {
			for i in 0..12 {
				let a = i as f32 * TAU / 12.;
				let n = vec3(a.cos(), 0., a.sin());
				let next = a + TAU / 12.;
				let tangent = vec3(next.cos(), 0., next.sin());
				for (r, y, mat) in [(0.88, 0.19, &c.oak), (0.88, 0.94, &c.oak)] {
					let mid = vec3(x, y, z);
					self.beam(mid + n * r, mid + tangent * r, 0.104, mat);
				}
				self.stave(vec3(x, 0.51, z) + n * 0.84, -a, &c.cedar);
			}
			self.block(vec3(x, 0.48, z), vec3(1.25, 0.94, 1.25), &c.cloth[index]);
			self.beam(vec3(x, 0.68, z), vec3(x + 0.6, 2.07, z + 0.26), 0.075, &c.cedar);
		}
		// Washing pier along the working bays. Leave the wheel race clear.
		// Short piers stop at the second piling, still spanning the entry arch.
		let short = hash.unit(402) < 0.35;
		let first = if short { 9 } else { 0 };
		let cut = first as f32 * 0.324;
		self.block(vec3(-2.7 + cut * 0.5, -0.16, 5.15), vec3(9.75 - cut, 0.26, 2.38), &c.oak);
		for i in first..30 {
			self.band(vec3(-7.4 + i as f32 * 0.324, 0., 5.15), vec3(0.31, 0.1, 2.41), &c.cedar);
		}
		let posts = [-7.4, -4.4, -1.4, 1.85];
		for &x in &posts[usize::from(short)..] {
			self.block(vec3(x, -0.69, 6.18), vec3(0.31, 2.63, 0.31), &c.oak);
			self.band(vec3(x, 0.44, 6.18), vec3(0.35, 0.14, 0.35), &c.cedar);
		}
	}

	pub fn wheel(&mut self, c: &Palette) {
		let axle = vec3(5.16, 1.12, 5.26);
		self.block(axle - Vec3::Z * 1.79, vec3(0.52, 0.52, 5.62), &c.oak);
		self.radial(axle + Vec3::Z * 0.85, vec3(0.81, 0.81, 0.42), PI * 0.25, &c.cedar);
		self.block(axle + Vec3::Z * 1.08, Vec3::splat(0.34), &c.gilt);
		for i in 0..32 {
			let a = i as f32 * TAU / 32.;
			let n = vec3(a.cos(), a.sin(), 0.);
			self.radial(axle + n * 2.43, vec3(0.41, 0.105, 1.51), a, &c.cedar);
			for side in [-0.63, 0.63] {
				let p = axle + Vec3::Z * side;
				self.radial(p + n * 2.26, vec3(0.3, 0.48, 0.19), a, &c.oak);
				if i % 4 == 0 {
					self.radial(p + n * 1.17, vec3(2.35, 0.19, 0.21), a, &c.cedar);
					self.radial(p + n * 2.25, Vec3::splat(0.3), a, &c.gilt);
				}
			}
		}
	}

	pub fn gallery(&mut self, c: &Palette, hash: SeededHash, tower: f32) {
		self.block(vec3(0., 5.22, -3.61), vec3(14.54, 3.24, 0.27), &c.lime);
		self.block(vec3(tower * 4.6, 5.22, -0.54), vec3(4.26, 3.24, 4.32), &c.lime);
		for side in [-1., 1.] {
			let z = 3.75 * side;
			for y in [3.76, 4.58, 6.82] {
				self.block(vec3(0., y, z), vec3(14.92, 0.15, 0.18), &c.vermilion);
				self.block(vec3(7.21 * side, y, 0.), vec3(0.15, 0.15, 7.6), &c.vermilion);
			}
			for i in 0..=6 {
				let x = -7.2 + i as f32 * 2.4;
				self.block(vec3(x, 5.33, z), vec3(0.21, 3.5, 0.21), &c.oak);
				self.band(vec3(x, 6.63, z), vec3(0.37, 0.15, 0.37), &c.gilt);
				for d in [-1., 1.] {
					self.beam(vec3(x, 6.07, z), vec3(x + d * 0.83, 6.9, z), 0.13, &c.cedar);
				}
				self.beam(vec3(x, 6.15, z), vec3(x, 6.96, z + side * 1.13), 0.17, &c.oak);
				if i == 6 {
					break;
				}
				for j in 1..7 {
					self.band(
						vec3(x + j as f32 * 0.343, 4.17, z),
						vec3(0.076, 0.83, 0.08),
						&c.cedar,
					);
				}
			}
			for i in 1..3 {
				self.block(
					vec3(7.2 * side, 5.31, -3.75 + i as f32 * 2.5),
					vec3(0.2, 3.6, 0.2),
					&c.oak,
				);
			}
		}
		self.block(vec3(0., 6.52, 4.19), vec3(15.47, 0.09, 0.09), &c.cedar);
		for i in 0..6 {
			let x = -6. + i as f32 * 2.4;
			let length = if i == 1 || i == 4 { 1.49 } else { 2.33 + hash.unit(i + 100) * 1.43 };
			let dye = &c.cloth[[0, 2, 1, 0, 3, 2][i as usize]];
			// A loosely slung bolt clears the rail and falls past the floor.
			let tilt = 0.08 + hash.unit(i + 130) * 0.12;
			let end = vec3(x, 6.52 - length * tilt.cos(), 4.19 + length * tilt.sin());
			self.drape(vec3(x, 6.52, 4.19).midpoint(end), vec3(1.38, length, 0.045), tilt, dye);
			for j in 0..9 {
				self.band(
					end + vec3(-0.63 + j as f32 * 0.157, -0.056, 0.),
					vec3(0.045, 0.13, 0.05),
					&c.gilt,
				);
			}
		}
		self.hip(c, vec3(0., 7.04, 0.), vec2(8.54, 5.04), 2.9);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn workshop_keeps_pier_and_cross_aisle_open() {
		assert_eq!(vats(SeededHash::new(73)), [(-5.4, 2.), (-5.4, -2.), (1.8, -2.)]);
		let mut seen = Vec::new();
		for seed in 0..128 {
			let plan = vats(SeededHash::new(seed));
			let mut footprint = plan;
			footprint.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
			if !seen.contains(&footprint) {
				seen.push(footprint);
			}
			for (i, &(x, z)) in plan.iter().enumerate() {
				// Allow 0.95 m for the staves, hoops and stirring paddle.
				assert!((x + 1.8).abs() >= 1.95 && z.abs() >= 1.95);
				assert!(x.abs() + 0.95 < 6.92 && z.abs() + 0.95 < 3.1);
				assert!(x < 3.8 || z < 0.);
				for &(a, b) in &plan[..i] {
					assert!((a - x).hypot(b - z) > 1.9);
				}
			}
		}
		assert_eq!(seen.len(), 10);
	}
}
