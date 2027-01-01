//! Eclipse. A tiled shell, open to the sky, with two stairways inside
//! its supporting drum. Local +Z faces the bridge.
use super::*;
use bevy_math::vec3 as v;
mod court;
mod halls;
mod lower;
mod plan;
mod spire;
pub use plan::{EclipseHall, EclipsePlan, EclipseRoom};
mod precinct;
mod sky;

const WHITE: u32 = marble(0xfff6df);
const CHALK: u32 = Finish::Cast.tint(0xf1dabe);
const INK: u32 = Finish::Slate.tint(0x1b2b3b);
const JADE: u32 = glaze(0x195354);
const GOLD: u32 = brass(0xe7a650);
const COPPER: u32 = brass(0xa95e36);
const LIGHT: u32 = glow(0xffbb5d);
const BLUE: u32 = glow(0x9fe9db);
const ABOVE: f32 = 9.72;
const ORIGIN: Vec3 = Vec3::new(0., 5.84, -5.);

pub use sky::sky_profile;

#[derive(Clone, Copy)]
struct Plan {
	seed: u32,
	wings: [precinct::Wing; 2],
	weave: u32,
	hand: f32,
	hall: EclipseHall,
	dark: bool,
	split: bool,
}

impl From<EclipsePlan> for Plan {
	fn from(recipe: EclipsePlan) -> Self {
		let seed = recipe.seed;
		let h = SeededHash::new(seed);
		Self {
			seed,
			wings: [precinct::Wing::new(&h, 0), precinct::Wing::new(&h, 1)],
			hall: recipe.hall,
			dark: h.unit(122) < 0.5,
			split: h.unit(123) > 0.5,
			weave: (h.unit(111) * 2.999) as u32,
			hand: if h.unit(115) < 0.5 { -1. } else { 1. },
		}
	}
}

fn polar(deg: f32, r: f32, y: f32) -> Vec3 {
	let (s, c) = deg.to_radians().sin_cos();
	v(s * r, y, c * r)
}

// Positive bearings run clockwise from the bridge. Horizontal arcs
// have local +Z pointing down, so heights refer to the upper surface.
fn band(
	q: &mut Quarter,
	bearing: f32,
	arc: u16,
	r: f32,
	inner: u8,
	top: f32,
	depth: f32,
	mat: u32,
) {
	q.arc(
		Vec3::Y * (top - depth * 0.5),
		v(r, r, depth),
		Quat::from_rotation_y(bearing.to_radians()) * Quat::from_rotation_x(FRAC_PI_2),
		arc,
		inner,
		mat,
	);
}

pub(super) fn build(q: &mut Quarter, seed: u32) {
	build_plan(q, EclipsePlan::new(seed));
}
fn build_plan(q: &mut Quarter, recipe: EclipsePlan) {
	q.eclipse = Some(recipe);
	// Follow the east lane even when the bridge has a split deck.
	q.public_walk = Some([ORIGIN + v(3.43, 0., 55.), ORIGIN + v(3.43, 0., 27.)]);
	let plan = Plan::from(recipe);
	q.section(ORIGIN, 0., |q| {
		precinct::build(q, plan);
		court::build(q, plan);
		spire::build(q, plan);
		halls::build(q, plan);
		sky::build(q, plan);
	});
	// Keep the review cameras at the same height above the raised deck.
	q.section(Vec3::Y * (ORIGIN.y - 2.), 0., |q| {
		q.view("eclipse", v(-39., 39., 86.), v(0., 20., -5.), 0.94);
		q.view("relic", v(4., 4.1, 34.), v(0., 18., -5.), 1.23);
		q.view("apse", v(-0.8, 3.73, 5.9), v(0., 5., -12.), 1.21);
		q.view("portal", v(1.2, 3.76, 15.), v(0., 5.4, -3.), 1.1);
		q.view("eclipse-rise", v(-4., 5., 66.), v(0., 21., -6.), 0.97);
		q.view("eclipse-lake", v(67., 43., 84.), v(0., 19., -4.), 0.85);
		q.view("eclipse-map", v(0., 116., 1.), v(0., 0., 0.), 0.85);
		q.view("eclipse-bridge", v(1.4, 3.64, 48.), v(0., 16., -9.), 1.31);
		q.view("eclipse-loom", v(17., 24., 20.), v(7., 24., 1.), 1.09);
	});
}

#[cfg(test)]
mod checks;
