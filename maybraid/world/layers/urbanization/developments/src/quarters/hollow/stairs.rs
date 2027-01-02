//! Alley houses reserve the same stair opening on every storey. Coordinates
//! here run from the shop door (-Z) towards the back wall (+Z), mirrored by
//! the house's hand. A quarter-turn returns through the room on the next floor.
use super::*;

const POST: u32 = wood(0x73402a);
const CAP: u32 = wood(0xc48a51);
pub(super) const LANDING: f32 = 1.64;
pub(super) const EDGE: f32 = 1.48;
pub(super) const EXIT: f32 = 1.84;
pub(super) const WIDTH: f32 = 2.68;
const DIVIDER: f32 = 1.39;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Plan {
	Switchback,
	Corner,
}

impl Plan {
	pub(super) fn for_home(h: Home, k: SeededHash) -> Self {
		// A house with a rear exit keeps that wall clear.
		if h.alley.is_some() {
			return Self::Switchback;
		}
		// Reserve seven full treads across the back plus both landings.
		if h.loft_count.is_some() && 2. * h.a >= EDGE + EXIT + 7. * 0.52 && k.unit(710) < 0.48 {
			Self::Corner
		} else {
			Self::Switchback
		}
	}

	pub(super) fn width(self) -> f32 {
		match self {
			Self::Corner => EDGE,
			Self::Switchback => WIDTH,
		}
	}

	pub(super) fn build(self, q: &mut Quarter, h: Home, height: f32, first: bool, top: bool) {
		let (a, b, s) = (h.a, h.b, h.side);
		let mid = height * 0.5;
		let z = b - LANDING;
		let inner = a - self.width();
		let corner = self == Self::Corner;
		let end = if corner { z } else { b };
		// The living floor and front landing meet at the cutout.
		q.block(
			v(-s * self.width() * 0.5, height - 0.109, (end - b) * 0.5),
			v(2. * a - self.width(), 0.218, end + b),
			WOOD,
		);
		q.block(
			v((inner + a) * 0.5 * s, height - 0.109, -b + LANDING * 0.5),
			v(self.width(), 0.218, LANDING),
			WOOD,
		);
		q.block(
			v((inner + a) * 0.5 * s, mid - 0.106, b - LANDING * 0.5),
			v(self.width(), 0.212, LANDING),
			DARK,
		);
		if corner {
			q.block(
				v((-a + EXIT * 0.5) * s, height - 0.109, b - LANDING * 0.5),
				v(EXIT, 0.218, LANDING),
				WOOD,
			);
		} else {
			q.block(
				v(s * inner, mid, LANDING * 0.5),
				v(0.09, height, 2. * b - LANDING),
				Finish::Cast.tint(0xc58e6a),
			);
		}

		let edge = if corner { inner } else { a - DIVIDER };
		let foot = v(edge * s, 0., -z);
		let turn = v(edge * s, mid, z);
		let exit = if corner { v((-a + EXIT) * s, height, z) } else { v(edge * s, height, -z) };
		q.group(Detail::Circulation, |q| {
			flight(q, foot, turn, Vec3::X * s * (a - edge - 0.12));
			let across = if corner { Vec3::Z * LANDING } else { -Vec3::X * s * (edge - inner) };
			flight(q, turn, exit, across);
			if first || corner {
				newel(q, foot);
			}
			newel(q, turn);
			newel(q, exit);
			// On intermediate floors a corner stair still leaves an
			// exposed edge under the upper flight of the next storey.
			if corner || top {
				let start = v(s * inner, height, -z);
				let far = v(s * inner, height, end);
				rail(q, start, far);
				if top {
					newel(q, start);
				}
				newel(q, far);
				if corner {
					rail(q, far, exit);
				} else {
					let wall = v(s * (a - 0.1), height, -z);
					rail(q, exit, wall);
					newel(q, wall);
				}
			}
		});
	}
}

fn newel(q: &mut Quarter, base: Vec3) {
	q.block(base + Vec3::Y * 0.49, v(0.105, 1.12, 0.105), POST);
	q.block(base + Vec3::Y * 1.07, v(0.14, 0.07, 0.14), CAP);
}

fn rail(q: &mut Quarter, start: Vec3, end: Vec3) {
	for (y, width, c) in [(0.43, 0.055, POST), (0.98, 0.084, CAP)] {
		let offset = Vec3::Y * y;
		q.beam(start + offset, end + offset, width, c);
	}
	for t in [0.25, 0.5, 0.75] {
		q.block(start.lerp(end, t) + Vec3::Y * 0.44, v(0.062, 1.04, 0.062), POST);
	}
}

// The lower and upper rails follow their own flight, sharing the newel at
// the turn. Keep the steps and both rails in the same visual detail group.
fn flight(q: &mut Quarter, start: Vec3, end: Vec3, across: Vec3) {
	let run = (end - start).with_y(0.) / 7.;
	let size = across.abs() + run.abs() * 1.004 + Vec3::Y * 0.196;
	for i in 0..7 {
		let y = start.y + (end.y - start.y) * (i + 1) as f32 / 8.;
		let center = start + run * (i as f32 + 0.5) + across * 0.5;
		q.block(center.with_y(y - 0.098), size, WOOD);
	}
	rail(q, start, end);
}
