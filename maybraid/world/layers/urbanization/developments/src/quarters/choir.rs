//! Vesper's raised orchard. The pod shell, well stair and street stay
//! together. Each furnished level can be generated from its own address.
use super::*;
use bevy_math::{vec3 as v, Vec2};

mod bridge;
#[cfg(test)]
mod checks;
mod home;
mod instrument;
mod plan;
mod profile;
mod stair;

pub use instrument::HornSkin;
use plan::{Layout, Pod, HALL};
pub use plan::{VesperPlan, VesperRoom};
pub use profile::PodSkin;

const INK: u32 = alloy(0x283442);
const JADE: u32 = Finish::Enamel.tint(0x256262);
const BONE: u32 = Finish::Cast.tint(0xedd6ae);
const AMBER: u32 = brass(0xdba254);
const PEARL: u32 = glow(0xffca82);
const WOOD: u32 = wood(0x744a38);
const RISE: f32 = 3.96;
const DYES: [u32; 5] = [0x863d3a, 0x36546a, 0x3c706b, 0x543e54, 0xb96132];

pub(super) fn entrance(seed: u32) -> Vec2 {
	let pod = VesperPlan::new(seed).layout().pods[0];
	// The bank continues below grade. Meet the tread at street height.
	Vec2::new(pod.at.x, pod.at.z - (pod.r - 0.54) - pod.at.y * 2.)
}

fn ray(angle: f32) -> Vec3 {
	v(angle.sin(), 0., angle.cos())
}
fn angle(d: Vec3) -> f32 {
	d.x.atan2(d.z)
}
fn arc(q: &mut Quarter, y: f32, r: f32, depth: f32, yaw: f32, deg: u16, inner: u8, finish: u32) {
	q.arc(
		Vec3::Y * y,
		v(r, r, depth),
		Quat::from_rotation_y(yaw) * Quat::from_rotation_x(FRAC_PI_2),
		deg,
		inner,
		finish,
	);
}

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let plan = VesperPlan::new(seed);
	let layout = plan.layout();
	// Cross the public hall's outer walk on a chord clear of the stairwell.
	let hall = layout.pods[HALL].at;
	q.public_walk = Some([hall + v(-6., 0., 7.), hall + v(6., 0., 7.)]);
	for (i, pod) in layout.pods.iter().copied().enumerate() {
		q.section(pod.at, pod.yaw, |q| {
			home::shell(q, pod);
			stair::build(q, pod);
			instrument::build(q, pod);
		});
		bridge::parapet(q, &layout, i);
	}
	for (i, j) in layout.edges() {
		bridge::span(q, layout.pods[i], layout.pods[j]);
	}
	bridge::approach(q, layout.pods[0]);
	plant(q, &layout);
	views(q, &layout);
	q.vesper = Some(Box::new(plan));
}

fn plant(q: &mut Quarter, layout: &Layout) {
	// Plant in the openings between the spokes. Leave both the main
	// approach and the long sight line to the central horn open.
	for (i, p) in layout.pods[..HALL].iter().enumerate() {
		let out = p.at.with_y(0.).normalize();
		if i != 0 {
			q.trees.push(out * (p.at.with_y(0.).length() + p.r + 11.2));
		}
		if !p.spoke && (2..=8).contains(&i) {
			// The hall sits off centre. A fixed inner radius can put a
			// flowering crown through a reading room or across a walk.
			let clear = |&root: &Vec3| {
				layout.pods.iter().all(|pod| root.distance(pod.at.with_y(0.)) >= pod.r + 6.2)
					&& layout.edges().all(|(a, b)| {
						let (start, end) = bridge::ends(layout.pods[a], layout.pods[b]);
						let axis = (end - start).with_y(0.);
						let delta = root - start.with_y(0.);
						let t = (delta.dot(axis) / axis.length_squared()).clamp(0., 1.);
						(delta - axis * t).length() >= 7.7
					})
			};
			if let Some(root) =
				[22., 20., 24., 18., 26., 16.].map(|r| out * r).into_iter().find(clear)
			{
				q.trees.push(root);
			}
		}
	}
}

fn views(q: &mut Quarter, l: &Layout) {
	q.view("vesper", v(65., 64., -91.), v(0., 14., 3.), 0.96);
	q.view("silk", v(0., 12., -65.), v(-6., 21., 10.), 0.92);
	let first = l.pods[0];
	q.view("vesper-landing", first.at + v(0., 0.28, -10.), first.at + v(-1.95, 1.35, -4.), 1.26);
	q.section(first.at, first.yaw, |q| {
		q.view("balcony", v(10., -2.4, 12.), v(0., -2.35, 0.), 0.9);
		q.view("vesper-stair", v(-0.53, 1.58, 2.29), v(2.22, -0.82, 0.97), 1.36);

		q.view("vesper-loft", v(0., 1.59 - RISE, 3.54), v(3.88, 1.48 - RISE, 2.42), 1.28);
		q.view("vesper-porch", v(-3., 1.55 - RISE, 3.75), v(1.6, 1.45 - RISE, 5.87), 1.31);
	});
	let hall = l.pods[HALL];
	q.section(hall.at, hall.yaw, |q| {
		q.view("choir", v(-32., 27., -91.), v(0., 13., -1.), 0.83);
		q.view("throat", v(2.8, 1.82, -6.25), v(-0.4, 1.46, 1.6), 1.21);
		q.view("vesper-hall", v(-4.2, 1.64 - RISE, 5.9), v(3.9, 1.12 - RISE, 5.6), 1.26);
	});
	let tall = l.pods.iter().find(|p| p.levels == 2 && p.id != HALL).unwrap();
	q.section(tall.at, tall.yaw, |q| {
		q.view("vesper-nest", v(3.6, -6.29, 1.11), v(0.87, -6.73, -4.4), 1.29);
		q.view("vesper-stack", v(3.9, -3.38, 13.1), v(0., -2., 0.), 1.13);
	});
	let (a, b) = (l.pods[9].at, hall.at);
	q.view("crossing", a.midpoint(b) + Vec3::Y * 1.62, b + Vec3::Y * 9.5, 1.27);
	q.view("vesper-walk", a.midpoint(b) + Vec3::Y * 1.64, b + Vec3::Y * 2.4, 1.24);
	q.view("vesper-roots", v(11., 2.45, -32.), v(-11., 9., -5.), 1.28);
	q.view("vesper-plan", v(0., 135., -0.1), Vec3::ZERO, 0.94);
	q.view("vesper-crown", v(-15., 37., -30.), v(-4., 23., 6.), 1.12);
}
