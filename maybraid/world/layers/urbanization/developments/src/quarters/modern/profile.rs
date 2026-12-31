//! The same profiles drive the full-sized court and the architect's maquette.
use super::*;

/// Each skin is a separate, instanced mesh so the edge metal can have a
/// different finish from the structural concrete and the laminated screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PalmSkin {
	Deck(CourtDeck),
	Ribs,
	Runoff,
	Port,
	Lancet,
	Keel,
	Eye,
	Mantle(Drape),
	Border(Drape),
	Warp,
	Weft,
	Rim,
	Gutter,
	Basin,
	Landing,
	Parapet,
	Rail,
	Shutter,
	Cushion,
}

/// Position and outward vector on the meridian of the collector. The first
/// half shelters the concourse. The open crown leans towards the river.
pub fn collector(t: f32, a: f32) -> (Vec3, Vec3) {
	let v = (2. * t - 1.).max(0.);
	let u = (1. - 2. * t).max(0.);
	let out = vec3(a.sin(), 0., a.cos());
	let radius =
		6.85 + 5.25 * u * u + 4.2 * u.powi(12) + v.powf(2.45) * (11.2 + 1.6 * (a * 2. + 0.4).cos());
	let lift = v.powi(3) * (9.6 * a.sin() - 3.6 * a.cos() + 2.3 * (a * 2.).cos());
	(out * radius + vec3(3.8 * v * v, 51. * t + lift, 0.), out)
}

/// A deep, curling balcony at diagonally opposite corners. The straight
/// portions of the rear wall still clear the rectangular rooms inside.
pub fn terrace(a: f32) -> Vec3 {
	let (s, c) = a.sin_cos();
	let r = (s.powi(6) + c.powi(6)).powf(-1. / 6.);
	let lobe = (2. * a + 0.64).sin();
	vec3(12.55 * s * r, 0., 8.73 * c * r) * (1. + 0.123 * lobe + 0.029 * (3. * a).cos())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Drape {
	Taut,
	Loose,
	Runner,
}

impl Drape {
	/// The cloth mesh and its four attachment points share this surface.
	/// U runs from the wall to the street, V across the bolt of fabric.
	pub fn point(self, u: f32, v: f32) -> Vec3 {
		let a = (PI * u).sin();
		let b = (PI * v).sin();
		// Extra slack along both grain directions leaves all four corners fixed.
		let sag = match self {
			Self::Runner => {
				// The long edges sweep across the entire lane. Draw the
				// selvedges in slightly and let the middle pleats hang low.
				let fold = 0.038 * (v * 4. * TAU + 0.48 * a).cos();
				return vec3(
					u,
					(u - 0.5) * 0.48 + (fold - 0.98) * a - 0.12 * a * b,
					(v - 0.5) * (1. - 0.17 * a) + 0.14 * a,
				);
			}
			Self::Taut => 0.,
			Self::Loose => 0.26 * a + 0.18 * b,
		};
		let crease = (v * TAU * 7. + u * 2.).cos() * 0.023 * a;
		vec3(
			u + 0.27 * (0.5 - u) * b,
			u + v - 2. * u * v - 0.31 * a - 0.21 * b - sag + crease,
			(v - 0.5) * (1. - 0.25 * a) - 0.21 * u,
		)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_lower_drape_keeps_its_anchors_and_clears_the_benches() {
		for u in [0., 1.] {
			for v in [0., 1.] {
				assert!(Drape::Loose.point(u, v).distance(Drape::Taut.point(u, v)) < 1e-5);
			}
		}
		let drop = (Drape::Taut.point(0.5, 0.5).y - Drape::Loose.point(0.5, 0.5).y) * 5.2;
		assert!((2.2..2.4).contains(&drop));
		for i in 0..=24 {
			for j in 0..=32 {
				let y = Drape::Loose.point(i as f32 / 24., j as f32 / 32.).y;
				assert!(11.65 + 5.2 * y > 8.);
			}
		}
	}
}
