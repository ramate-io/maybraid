//! A two-bay hall shared by the court and canal districts. Local +Z faces
//! the street. The host supplies its finishes, entrances and floor height.
use super::*;

pub(super) const FACE: f32 = 6.3;
const IRON: u32 = 0x34323f;
const GILT: u32 = 0xcd8b4c;
const INK: u32 = 0x262438;
const EMBER: u32 = 0xffac56;
const SCREEN: f32 = 3.05;

const TREAD: f32 = 0.30;
const LEFT: f32 = -3.4;
const END: f32 = 1.8;
const NEAR: f32 = -1.3;
const FAR: f32 = -5.7;
const MIDDLE: f32 = (NEAR + FAR) * 0.5;
pub(super) fn stair_opening() -> (f32, f32, f32, f32) {
	(LEFT, END, FAR, NEAR)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Partition {
	Open,
	Counter,
	Screen,
	Well,
}

pub(super) struct Hall {
	pub rise: f32,
	pub wall: fn(u32) -> u32,
	pub base: u32,
	pub dye: u32,
	pub levels: u8,
}

impl Hall {
	pub fn envelope(&self, q: &mut Quarter) {
		let cap = self.rise * self.levels as f32;
		q.block(Vec3::Y * (cap - 0.12), vec3(20., 0.24, 12.6), wood(0x6a3b31));
		for sign in [-1., 1.] {
			q.block(
				vec3(sign * 9.86, cap * 0.5, 0.),
				vec3(0.28, cap, 12.6),
				(self.wall)(self.base),
			);
			// Continuous jambs belong to the envelope, not to each window.
			q.block(vec3(sign * 1.68, cap * 0.5, 6.12), vec3(0.32, cap, 0.36), alloy(0x925136));
		}
		q.block(vec3(0., cap * 0.5, -6.11), vec3(20., cap, 0.38), (self.wall)(self.base));
	}
	pub fn floor(&self, q: &mut Quarter, level: u8, partition: Partition, open: bool) {
		slab(q, level as usize, partition == Partition::Well);
		shell(q, self, open);
	}
	pub fn detail(&self, q: &mut Quarter, level: u8, partition: Partition) {
		let pigment = self.dye;
		let top = level + 1 == self.levels;
		let stone_face = self.wall;
		q.block(vec3(-4.8, 1.1, -5.88), vec3(2.6, 0.068, 0.11), glow(EMBER));
		if !top {
			flights(q, self);
		}
		// Guard the stair void and close off the unused flight at each end.
		guard(q, vec3(LEFT, 0., NEAR), vec3(END, 0., NEAR));
		guard(q, vec3(END, 0., NEAR), vec3(END, 0., FAR));
		if level == 0 || top {
			let z = if top { NEAR } else { FAR };
			guard(q, vec3(LEFT, 0., z), vec3(LEFT, 0., MIDDLE));
		}

		// Public counters open onto the stair hall. Upstairs, the
		// inspection walk looks back into the two-storey pump chamber.
		if partition == Partition::Well {
			for z in [-2.42, 1.72] {
				guard(q, vec3(SCREEN, 0., z), vec3(9.76, 0., z));
			}
			guard(q, vec3(SCREEN, 0., -2.42), vec3(SCREEN, 0., 1.72));
		} else if partition == Partition::Counter {
			q.block(vec3(SCREEN, 0.47, 0.), vec3(0.34, 0.94, 5.4), stone_face(pigment));
			q.block(vec3(SCREEN, 1., 0.), vec3(0.55, 0.12, 5.5), wood(0xb8723d));
			q.block(vec3(SCREEN, 2.91, 0.), vec3(0.25, 0.67, 5.4), cloth(pigment));
		} else if partition == Partition::Screen {
			q.block(
				vec3(SCREEN, self.rise * 0.5, 0.),
				vec3(0.27, self.rise - 0.08, 5.4),
				stone_face(pigment),
			);
			q.block(vec3(SCREEN - 0.16, 1.42, 0.), vec3(0.08, 0.09, 5.31), brass(GILT));
		}
		for side in [-1., 1.] {
			q.block(
				vec3(SCREEN, self.rise * 0.5, side * 2.7),
				vec3(0.36, self.rise, 0.13),
				brass(GILT),
			);
		}
		q.block(vec3(-0.36, self.rise - 0.28, 2.1), vec3(19.6, 0.25, 0.34), wood(0x694134));
		q.block(vec3(-1.1, self.rise - 0.44, 2.1), vec3(3.9, 0.056, 0.14), glow(EMBER));
		q.light(vec3(-1.25, 2.93, 2.1), 0xffd69b, 4300., 8.5);
	}
}

// Mirror the bay layout about its local centreline. Keep rotations
// right-handed so a mirrored assembly reuses the same front-facing meshes.
pub(super) fn handed(q: &mut Quarter, flipped: bool, build: impl FnOnce(&mut Quarter)) {
	let (parts, lamps, views) = (q.parts.len(), q.lamps.len(), q.views.len());
	build(q);
	if !flipped {
		return;
	}
	let axis = q.rotation * Vec3::X;
	let origin = q.origin;
	let reflect = |p: Vec3| p - 2. * axis * axis.dot(p - origin);
	for p in &mut q.parts[parts..] {
		p.center = reflect(p.center);
		let r = q.rotation.inverse() * p.rotation;
		p.rotation = q.rotation * Quat::from_xyzw(r.x, -r.y, -r.z, r.w);
	}
	for l in &mut q.lamps[lamps..] {
		l.at = reflect(l.at);
	}
	for v in &mut q.views[views..] {
		v.eye = reflect(v.eye);
		v.target = reflect(v.target);
	}
}

// Decks and walls share edges with the street and gallery. A change of
// flooring never adds a lip at an entrance.
fn slab(q: &mut Quarter, level: usize, well: bool) {
	let mut panel = |x0: f32, x1: f32, z0: f32, z1: f32| {
		q.block(
			vec3((x0 + x1) * 0.5, -0.12, (z0 + z1) * 0.5),
			vec3(x1 - x0, 0.24, z1 - z0),
			if level == 0 { flagstone(0x886856) } else { wood(0x805037) },
		);
	};
	if level == 0 {
		panel(-10., 10., -FACE, FACE);
		return;
	}
	panel(-10., SCREEN, NEAR, FACE);
	if well {
		panel(SCREEN, 10., 1.72, FACE);
		panel(SCREEN, 10., -FACE, -2.42);
	} else {
		panel(SCREEN, 10., -FACE, FACE);
	}
	panel(-10., LEFT, -FACE, NEAR);
	panel(END, SCREEN, -FACE, NEAR);
	panel(LEFT, END, -FACE, FAR);
}

fn flights(q: &mut Quarter, hall: &Hall) {
	let floor = hall.rise;
	let stone_face = hall.wall;
	// Keep the tread depth and share the spare run with the landing.
	let steps = (floor / (2. * 0.18)).ceil() as usize;
	let run = TREAD * steps as f32;
	let turn = LEFT + run;
	debug_assert!(END - turn >= 1.8, "insufficient landing depth");
	let riser = floor / (steps * 2) as f32;
	q.block(
		vec3((turn + END) * 0.5, floor * 0.5 - 0.11, MIDDLE),
		vec3(END - turn, 0.22, NEAR - FAR),
		wood(0x875537),
	);
	for (x, z, y, dir) in [(LEFT, -2.4, 0., 1.), (turn, -4.6, floor * 0.5, -1.)] {
		for j in 0..steps {
			let p = vec3(x + dir * TREAD * (j as f32 + 0.5), y + riser * (j as f32 + 1.), z);
			q.block(
				p - Vec3::Y * 0.11,
				vec3(TREAD, 0.22, 2.2),
				if j == 0 || j == steps - 1 { brass(GILT) } else { stone_face(0x735557) },
			);
		}
		for side in [-1., 1.] {
			let p = vec3(x, y + riser * 0.5, z + side * 1.03);
			let end = p + vec3(dir * run, floor * 0.5, 0.);
			for at in [p, end] {
				q.beam(at - Vec3::Y * 0.16, at + Vec3::Y * 0.94, 0.08, alloy(INK));
			}
			q.beam(p + Vec3::Y * 0.93, end + Vec3::Y * 0.93, 0.105, brass(GILT));
			q.beam(p - Vec3::Y * 0.18, end - Vec3::Y * 0.18, 0.22, alloy(IRON));
		}
	}
}

pub(super) fn guard(q: &mut Quarter, a: Vec3, b: Vec3) {
	for (y, width, c) in [(0.47, 0.09, alloy(IRON)), (0.98, 0.12, brass(GILT))] {
		q.beam(a + Vec3::Y * y, b + Vec3::Y * y, width, c);
	}
	for p in [a, a.midpoint(b), b] {
		q.beam(p, p + Vec3::Y, 0.092, alloy(IRON));
	}
}

fn shell(q: &mut Quarter, hall: &Hall, open: bool) {
	let stone_face = hall.wall;
	let pigment = hall.dye;
	for side in [-1., 1.] {
		let x = side * 5.9;
		q.block(vec3(x, 0.52, 6.14), vec3(8.2, 1.04, 0.32), stone_face(hall.base));
		q.block(vec3(x, 1.07, 6.13), vec3(8.2, 0.08, 0.42), brass(GILT));

		if open {
			q.block(vec3(side * 1.51, 1.83, 6.28), vec3(0.047, 2.38, 0.07), glow(EMBER));
		}
	}
	if !open {
		q.block(vec3(0., 0.55, 6.14), vec3(3.6, 1.1, 0.32), stone_face(pigment));
	}
	q.block(vec3(0., hall.rise - 0.38, 6.14), vec3(20., 0.4, 0.32), stone_face(pigment));
}

// A pair of pendants and a woven floor marking frame the work surface.
pub(super) fn work_lights(q: &mut Quarter, dye: u32) {
	q.block(vec3(0., 0.013, 0.), vec3(5.13, 0.02, 4.31), cloth(dye));
	for sign in [-1., 1.] {
		let x = sign * 2.24;
		q.block(vec3(x, 0.027, 0.), vec3(0.053, 0.01, 4.28), brass(GILT));
		q.beam(vec3(x, 3.06, 0.), vec3(x, 2.47, 0.), 0.045, brass(GILT));
		q.cone(vec3(x, 2.55, 0.), 0.36, 0.09, 0.28, alloy(0xb6783d));
		q.cylinder(vec3(x, 2.36, 0.), 0.24, 0.13, glow(0xffd891));
	}
}
