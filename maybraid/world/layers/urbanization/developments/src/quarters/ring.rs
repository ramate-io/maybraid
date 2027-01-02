//! Ring Hall. Both markets share the +Z entrance and twenty bays per level.
use super::*;
use bevy_math::vec3 as v;
mod arcade;
#[cfg(test)]
mod checks;
mod circulation;
mod crown;
mod plan;
mod shop;
use plan::Trade;
pub use plan::{RingPlan, RingRoom, RingStyle};

const H: f32 = 4.5;
const ROOF: f32 = 3. * H;
const BONE: u32 = Finish::Cast.tint(0xf2d9b4);
const SHADE: u32 = Finish::Slate.tint(0x202438);
const BRONZE: u32 = brass(0x967042);
const GOLD: u32 = brass(0xe1a74d);
const PATINA: u32 = alloy(0x296562);
const DARK: u32 = glaze(0x103744);
const SAND: u32 = flagstone(0xc69973);
const LIGHT: u32 = glow(0xffc176);
const DYES: [u32; 5] = [0x923342, 0x156269, 0xc65630, 0x373153, 0xd39a39];

fn ray(angle: f32, r: f32, y: f32) -> Vec3 {
	let (s, c) = angle.to_radians().sin_cos();
	v(s * r, y, c * r)
}
fn arc(q: &mut Quarter, angle: f32, span: u16, r: f32, inner: u8, top: f32, depth: f32, mat: u32) {
	q.arc(
		Vec3::Y * (top - 0.5 * depth),
		v(r, r, depth),
		Quat::from_rotation_y(angle.to_radians()) * Quat::from_rotation_x(FRAC_PI_2),
		span,
		inner,
		mat,
	);
}
fn circle(q: &mut Quarter, r: f32, inner: u8, top: f32, depth: f32, mat: u32) {
	for a in [0., 180.] {
		arc(q, a, 180, r, inner, top, depth, mat);
	}
}
fn post(q: &mut Quarter, p: Vec3, h: f32) {
	q.batter(p + Vec3::Y * h * 0.5, v(0.56, h, 0.64), 0.63, DARK);
	q.block(p + Vec3::Y * 0.33, v(0.69, 0.66, 0.75), BRONZE);
	q.block(p + Vec3::Y * (h - 0.53), v(0.52, 0.16, 0.68), GOLD);
}

impl Quarter {
	pub fn ring(plan: RingPlan) -> Self {
		let mut q = Self::default();
		q.ring = Some(plan);
		q.public_walk = Some([v(0., 0., 26.), v(0., 0., 1.)]);
		match plan.style {
			RingStyle::Arcade => arcade::build(&mut q, plan),
			RingStyle::Suspended => suspended(&mut q, plan),
		}
		// Same lens and pose as the original three reviews.
		q.view("ring", v(24., 35., 39.), v(0., 7., 0.), 1.04);
		q.view("trading", v(2., 1.73, 9.4), v(0., 7.55, -8.), 1.28);
		q.view("landing", v(-8.12, 6.21, -5.78), v(5.5, 6.74, 1.8), 1.16);
		q.view("ring-skyline", v(38., 38., 58.), v(0., 10., 0.), 1.03);
		q.view("ring-approach", v(-3.8, 3.9, 47.), v(0., 10.61, 3.), 1.08);
		q.view("ring-entry", v(0., 1.62, 28.4), v(0., 3.9, 10.), 1.28);
		q.view("ring-court", v(-6.2, 1.62, 2.), v(1., 9., -6.2), 1.41);
		q.view("ring-map", v(0., 64., 0.3), v(0., 0., 0.), 1.06);

		q
	}
}

fn suspended(q: &mut Quarter, plan: RingPlan) {
	q.block(v(0., -2.53, 0.), v(58., 5., 66.), basalt(0x86634e));
	q.block(v(0., -0.24, 0.), v(57.6, 0.48, 65.6), SAND);
	q.cylinder(v(0., -0.16, 0.), 23.94, 0.34, Finish::MarketFlags.tint(0xd3ac80));
	for side in [-1., 1.] {
		for i in [-2, -1, 1, 2] {
			let p = v(26.65 * side, 0., i as f32 * 11.);
			q.cylinder(p + v(0., 0.32, 0.), 1.37, 0.64, DARK);
			q.cylinder(p + v(0., 0.65, 0.), 1.4, 0.09, GOLD);
			q.trees.push(p + Vec3::Y * 0.69);
		}
	}
	circulation::build(q, plan);
	for id in plan.rooms() {
		q.section(Vec3::Y * id.floor(), id.angle().to_radians(), |q| shop::shell(q, plan, id));
	}
	crown::build(q, plan);
	q.view("ring-stair", ray(35., 8.65, 1.62), ray(73., 8.65, 3.25), 1.34);
	q.view("ring-roof", v(0., ROOF + 1.62, 12.), v(0., ROOF + 2., -12.), 1.34);
	q.view("ring-street", ray(12., 12., H + 1.62), ray(38., 14., H + 1.8), 1.37);
	for (job, name) in [
		(Trade::Loom, "ring-loom"),
		(Trade::Auction, "ring-auction"),
		(Trade::Store, "ring-store"),
		(Trade::Ceramics, "ring-pottery"),
		(Trade::Wholesale, "ring-bales"),
		(Trade::Tea, "ring-tea"),
	] {
		if let Some(room) = plan.rooms().find(|&id| plan.trade(id) == job) {
			let y = room.floor() + plan.lift(room);
			q.section(Vec3::Y * y, room.angle().to_radians(), |q| {
				if job == Trade::Store {
					q.view(name, v(-0.21, 1.62, 17.54), v(1.62, 1.03, 19.17), 1.45);
				} else {
					q.view(name, v(-0.27, 1.62, 15.27), v(0.6, 1.32, 18.4), 1.45);
				}
			});
		}
	}
}
