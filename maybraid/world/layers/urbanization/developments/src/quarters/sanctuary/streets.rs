//! Lay out the streets before subdividing their frontages. Coordinates in
//! this file look in from the gate, with the mountain on the left.
use super::*;
use village::Lot;

pub(super) struct Plan {
	pub streets: Vec<(Vec3, Vec3)>,
	pub lots: Vec<Lot>,
	lane: (Vec3, Vec3),
	turn: (Vec3, Vec3),
}

impl Plan {
	pub fn new(site: Site, hash: SeededHash) -> Self {
		let at = |x, z| site.at(x, z);
		let mut streets = Vec::new();
		let mut lots = Vec::new();
		let mut link = |a, b| streets.push((a, b));
		// The two strips just beyond the shade stones lead to the tunnels.
		let west = site.axis - 16.42;
		let east = site.axis + 16.42;
		let back = 61.1;
		for x in [west, east] {
			link(at(x, 9.), at(x, back));
		}

		// Houses against the rock shelf. Leave the first junction clear
		// so the market can turn in either direction below it.
		let ledge = -50.1;
		link(at(ledge, -56.), at(ledge, -1.5));
		let mut row = |id, from: Vec3, to: Vec3, depth: f32, garden| {
			let along = (to - from).normalize();
			let offset = along.cross(Vec3::Y) * depth * site.hand;
			village::frontage(
				&mut lots,
				hash,
				id,
				from + offset,
				to + offset,
				-offset.normalize(),
				garden,
			);
		};
		row(0, at(ledge, -56.), at(ledge, -3.), 7.8, true);

		// Split the market at a cross street. The deeper block may enclose
		// a transverse court. Its outside lane then bypasses the back wall.
		let cross = 22. + 13. * hash.unit(5104);
		let fold = hash.unit(5105) > 0.32;
		let mut spine = [0.; 2];
		let mut lane = (Vec3::ZERO, Vec3::ZERO);
		for i in 0..2 {
			let (lo, hi) = if i == 0 { (0., cross - 2.8) } else { (cross + 2.8, 57.) };
			let (start, end) = if i == 0 { (-1.5, cross) } else { (cross, back) };
			let across = fold && (i == 0) == (cross >= 28.5);
			let x = if across { -59.65 } else { -47.9 + 2. * hash.unit(5110 + i as u32) };
			spine[i] = x;
			link(at(x, start), at(x, end));
			let mid = (lo + hi) * 0.5;
			let (a, b) = if across {
				link(at(x, mid), at(west, mid));
				(at(-58.7, mid), at(-32.1, mid))
			} else {
				(at(x, lo), at(x, hi))
			};
			for (k, d) in [(0, 8.45), (1, -8.45)] {
				row(1 + 2 * i as u32 + k, a, b, d, k == 0);
			}
			if across || (!fold && i == 1) {
				let dir = (b - a).normalize();
				lane = (a + dir * 0.6, b + Vec3::Y * 1.2);
			}
		}
		link(at(ledge, -1.5), at(spine[0], -1.5));
		link(at(spine[0].min(spine[1]), cross), at(west, cross));
		link(at(spine[1], back), at(west, back));
		let turn = (at(west - 1., cross), at(spine[0].min(spine[1]), cross) + Vec3::Y * 1.6);

		// The hall-side lane can wrap around the end of the shrine, or
		// run straight up the wall. Its other end follows the rosette.
		let rim = 50.65 + hash.unit(5108) * 0.68;
		let front = 45. - 0.6 * site.recess;
		let elbow = site.elbow;
		let head = if elbow { -39. } else { -56. };
		if elbow {
			link(at(44.8, head), at(60., head));
			row(5, at(44.8, head), at(61.8, head), -9.5, false);
		}
		link(at(rim, head), at(rim, front));
		// The stair foot sits in the gap between the nave and the northern shrine.
		link(at(rim, -19.65), at(site.shrine, -19.65));
		link(at(site.shrine, -19.65), at(site.shrine, -21.2));
		row(6, at(rim, head + 1.), at(rim, front - 2.3), -6.95, true);

		// A cut between the last two groups connects the forecourt to
		// the gate lane. The two shopfronts can step back independently.
		let cut = 25. + 14. * hash.unit(5109);
		link(at(east, back), at(cut, back));
		link(at(cut, back), at(cut, front));
		link(at(east, front), at(59.5, front));
		link(at(33., front), at(33., 34. - site.recess));
		for (i, lo, hi) in [(7, 6., cut - 2.15), (8, cut + 2.15, 60.)] {
			let depth = 8.35 + 2.25 * hash.unit(5110 + i);
			row(i, at(lo, front), at(hi, front), depth, false);
		}
		Self { streets, lots, lane, turn }
	}

	pub fn pave(&self, q: &mut Quarter) {
		q.public_walk = Some([self.turn.0, self.turn.1.with_y(0.)]);
		for &(a, b) in &self.streets {
			let d = b - a;
			let centre = (a + b) * 0.5;
			let vertical = d.x.abs() < 0.01;
			let y = if vertical { 0.028 } else { 0.045 };
			let yaw = if vertical { 0. } else { FRAC_PI_2 };
			q.section(centre, yaw, |q| {
				q.block(v(0., y * 0.5, 0.), v(2.46, y, d.length() + 2.46), flagstone(0xd4ae82));
				for side in [-1., 1.] {
					q.block(v(side * 1.09, y, 0.), v(0.11, 0.016, d.length()), tessera(0x286063));
				}
			});
		}
		for (name, (from, to)) in [("sun-lane", self.lane), ("sun-cross", self.turn)] {
			q.view(
				name,
				from + Vec3::Y * (1.62 + if from.x == to.x { 0.028 } else { 0.045 }),
				to,
				1.26,
			);
		}
	}
}
