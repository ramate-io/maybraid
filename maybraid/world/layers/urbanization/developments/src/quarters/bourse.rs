//! Overhang. Two cliff-like streets hold a changing skyline of inhabited
//! cantilevers. The older iron hall remains available as a separate study.
use super::*;
use bevy_math::vec3 as v;
#[cfg(test)]
mod checks;
mod iron;
mod plan;
mod rooms;
mod streets;
mod wings;
use plan::Use;
pub use plan::{OverhangPlan, Wing};

const H: f32 = 6.3;
const ROOT: f32 = 17.8;
const WALK: f32 = 20.1;
const STAIR: f32 = 24.5;
const TOP: u8 = 5;
const INK: u32 = alloy(0x172737);
const BONE: u32 = Finish::Cast.tint(0xf0dfbf);
const GILT: u32 = brass(0xf4b251);
const TEAL: u32 = glaze(0x166267);
const RUST: u32 = Finish::Enamel.tint(0xad4228);
const COPPER: u32 = brass(0xb47445);
const NIGHT: u32 = Finish::Slate.tint(0x303148);
const LAMP: u32 = glow(0xffca82);
const SEA: u32 = glow(0x93e0d8);
fn street(lot: u8) -> f32 {
	(lot as f32 - 1.5) * 15.
}
fn rail(q: &mut Quarter, a: Vec3, b: Vec3) {
	let n = (a.distance(b) / 3.).ceil().max(1.) as usize;
	for i in 0..=n {
		let p = a.lerp(b, i as f32 / n as f32);
		q.beam(p, p + Vec3::Y * 1.1, 0.075, COPPER);
	}
	for (h, t, m) in [(0.46, 0.3, INK), (1.1, 0.105, GILT)] {
		q.beam(a + Vec3::Y * h, b + Vec3::Y * h, t, m);
	}
}

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let plan = OverhangPlan(seed);
	q.overhang = Some(plan);
	streets::build(q, plan);
	for w in plan.rooms() {
		q.section(w.origin(), w.yaw(), |q| wings::build(q, plan, w));
	}
	q.view("hall", v(46., 52., 79.), v(0., 24., 0.), 1.07);
	q.view("overhang-rise", v(-9., 17., 55.), v(0., 29., 11.), 1.38);
	q.view("overhang-roofs", v(21., 67., 59.), v(0., 27., 4.), 1.22);
	q.view("nave", v(1.14, 1.68, 21.), v(0., 8., 3.), 1.32);
	q.view("fanlight", v(-6., 3., 49.), v(1., 17., 6.), 1.37);
	q.view("sheds", v(-WALK, 1.62, 28.), v(-18., 3., 12.), 1.21);
	q.view("overhang-cliff", v(-53., 31., 69.), v(0., 25., 1.), 1.15);
	q.view("overhang-lane", v(1., 1.62, 34.), v(0., 8., -5.), 1.32);
	q.view("overhang-stair", v(STAIR, 1.62, 25.), v(STAIR, 5.8, 10.), 1.23);
	q.view("overhang-high", v(WALK, TOP as f32 * H + 1.62, 28.4), v(WALK, 33., -8.), 1.35);
	q.view("overhang-street", v(-WALK, 3. * H + 1.62, 27.5), v(-17., 20.5, 4.), 1.33);
	let z = plan.promenade(4).unwrap();
	q.view("overhang-walk", v(-14., 4. * H + 1.62, z), v(6., 4. * H + 2.3, z), 1.43);
	q.view(
		"overhang-depth",
		v(0., 4. * H + 1.78, z - z.signum() * 1.54),
		v(5., 16., z - z.signum() * 23.),
		1.42,
	);
	q.view("overhang-map", v(0., 125., 0.1), v(0., 0., 0.), 0.91);
	for (job, name) in [
		(Use::Foundry, "overhang-press"),
		(Use::Survey, "overhang-office"),
		(Use::Council, "overhang-council"),
		(Use::Dining, "overhang-table"),
		(Use::Archive, "overhang-records"),
		(Use::Nursery, "overhang-garden"),
	] {
		if let Some(w) = plan
			.rooms()
			.filter(|&w| plan.job(w) == job)
			.max_by(|&a, &b| plan.length(a).total_cmp(&plan.length(b)))
		{
			q.section(w.origin(), w.yaw(), |q| {
				let l = plan.length(w);
				q.view(name, v(0., 1.62, 1.1), v(0.8, 1.72, 7.5), 1.46);
				if job == Use::Survey {
					q.view("overhang-bow", v(0., 1.62, l - 2.6), v(-1.7, 1.7, l + 3.), 1.5);
				}
			});
		}
	}
}
impl Quarter {
	pub fn iron_hall(seed: u32) -> Self {
		let mut q = Self::default();
		iron::build(&mut q, seed);
		q
	}
}
