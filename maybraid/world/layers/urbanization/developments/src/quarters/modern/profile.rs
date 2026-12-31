//! The same profiles drive the full-sized court and the architect's maquette.
use super::*;

/// Each skin is a separate, instanced mesh so the edge metal can have a
/// different finish from the structural concrete and the laminated screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PalmSkin {
	Ribs,
	Runoff,
	Port,
	Lancet,
	Keel,
	Mantle,
	Border,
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

/// The cloth mesh and its four attachment points share this surface.
/// U runs from the wall to the street, V across the bolt of fabric.
pub fn sail_point(u: f32, v: f32) -> Vec3 {
	let a = (PI * u).sin();
	let b = (PI * v).sin();
	let crease = (v * TAU * 7. + u * 2.).cos() * 0.023 * a;
	vec3(
		u + 0.27 * (0.5 - u) * b,
		u + v - 2. * u * v - 0.31 * a - 0.21 * b + crease,
		(v - 0.5) * (1. - 0.25 * a) - 0.21 * u,
	)
}
