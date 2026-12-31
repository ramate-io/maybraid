//! Local +Z faces the street. Leave the same rectangular well in every
//! slab. The two flights meet on a half landing inside that opening.
use super::*;
use rooms::Trade;
const SCREEN: f32 = 3.05;

const RUN: f32 = 3.;
const LEFT: f32 = -3.4;
const TURN: f32 = LEFT + RUN;
const END: f32 = TURN + 2.2;
const NEAR: f32 = -1.3;
const FAR: f32 = -5.7;
const MIDDLE: f32 = (NEAR + FAR) * 0.5;
const STEPS: usize = 10;
const RISER: f32 = FLOOR / (STEPS as f32 * 2.);

pub(super) fn base(q: &mut Quarter, row: Row, trade: Trade) {
	let cap = row.deck() + FLOOR;
	q.block(Vec3::Y * (cap - 0.12), vec3(20., 0.24, 12.6), wood(0x6a3b31));
	for sign in [-1., 1.] {
		q.block(vec3(sign * 9.86, cap * 0.5, 0.), vec3(0.28, cap, 12.6), stone_face(IRON));
	}
	q.block(vec3(0., cap * 0.5, -6.11), vec3(20., cap, 0.38), stone_face(IRON));
	let reach = (row.threshold() - row.x).abs() - FACE;
	q.block(vec3(0., QUAY * 0.5, FACE + reach * 0.5), vec3(3.6, QUAY, reach), flagstone(0x886856));
	for level in 0..=row.storeys {
		let top = level == row.storeys;
		q.section(Vec3::Y * (QUAY + level as f32 * FLOOR), 0., |q| {
			slab(q, level as usize, matches!(trade, Trade::Pump) && level == 1);
			shell(
				q,
				trade.pigment(),
				level == 0
					|| (top && row.front == Front::Canal)
					|| (row.z == ROWS[0].z && level == ROWS[0].storeys)
					|| (level == 2 && trade.has_balcony()),
			);
			rooms::views(q, trade, level as usize, top);
		});
	}
}

pub(super) fn detail(q: &mut Quarter, trade: Trade, level: usize, top: bool) {
	let pigment = trade.pigment();
	let well = matches!(trade, Trade::Pump) && level == 1;
	q.block(vec3(-4.8, 1.1, -5.88), vec3(2.6, 0.068, 0.11), glow(EMBER));
	if !top {
		flights(q);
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
	if well {
		for z in [-2.42, 1.72] {
			guard(q, vec3(SCREEN, 0., z), vec3(9.76, 0., z));
		}
		guard(q, vec3(SCREEN, 0., -2.42), vec3(SCREEN, 0., 1.72));
	} else if level == 0
		&& matches!(
			trade,
			Trade::Market
				| Trade::Exchange
				| Trade::Kitchen
				| Trade::Pottery
				| Trade::Tailor
				| Trade::Glass
		) {
		q.block(vec3(SCREEN, 0.47, 0.), vec3(0.34, 0.94, 5.4), stone_face(pigment));
		q.block(vec3(SCREEN, 1., 0.), vec3(0.55, 0.12, 5.5), wood(0xb8723d));
		q.block(vec3(SCREEN, 2.91, 0.), vec3(0.25, 0.67, 5.4), cloth(pigment));
	} else if level != 0
		|| !matches!(
			trade,
			Trade::Pump
				| Trade::Inn | Trade::School
				| Trade::Clock
				| Trade::Loom
				| Trade::Signal
				| Trade::Survey
		) {
		q.block(vec3(SCREEN, 1.76, 0.), vec3(0.27, 3.52, 5.4), stone_face(pigment));
		q.block(vec3(SCREEN - 0.16, 1.42, 0.), vec3(0.08, 0.09, 5.31), brass(GILT));
	}
	for side in [-1., 1.] {
		q.block(vec3(SCREEN, 1.8, side * 2.7), vec3(0.36, 3.6, 0.13), brass(GILT));
	}
	q.block(vec3(-0.36, 3.32, 2.1), vec3(19.6, 0.25, 0.34), wood(0x694134));
	q.block(vec3(-1.1, 3.16, 2.1), vec3(3.9, 0.056, 0.14), glow(EMBER));
	q.light(vec3(-1.25, 2.93, 2.1), 0xffd69b, 4300., 8.5);
	rooms::fit(q, trade, level, top);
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

fn flights(q: &mut Quarter) {
	q.block(
		vec3((TURN + END) * 0.5, FLOOR * 0.5 - 0.11, MIDDLE),
		vec3(END - TURN, 0.22, NEAR - FAR),
		wood(0x875537),
	);
	for (x, z, y, dir) in [(LEFT, -2.4, 0., 1.), (TURN, -4.6, FLOOR * 0.5, -1.)] {
		let tread = RUN / STEPS as f32;
		for j in 0..STEPS {
			let p = vec3(x + dir * tread * (j as f32 + 0.5), y + RISER * (j as f32 + 1.), z);
			q.block(
				p - Vec3::Y * 0.11,
				vec3(tread, 0.22, 2.2),
				if j == 0 || j == STEPS - 1 { brass(GILT) } else { stone_face(0x735557) },
			);
		}
		for side in [-1., 1.] {
			let p = vec3(x, y + 0.09, z + side * 1.03);
			let end = p + vec3(dir * RUN, FLOOR * 0.5, 0.);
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

fn shell(q: &mut Quarter, pigment: u32, open: bool) {
	for side in [-1., 1.] {
		let x = side * 5.9;
		q.block(vec3(x, 0.52, 6.14), vec3(8.2, 1.04, 0.32), stone_face(IRON));
		q.block(vec3(x, 1.07, 6.13), vec3(8.2, 0.08, 0.42), brass(GILT));
		q.block(vec3(side * 1.68, 1.8, 6.12), vec3(0.32, FLOOR, 0.36), alloy(0x925136));
		if open {
			q.block(vec3(side * 1.51, 1.83, 6.28), vec3(0.047, 2.38, 0.07), glow(EMBER));
		}
	}
	if !open {
		q.block(vec3(0., 0.55, 6.14), vec3(3.6, 1.1, 0.32), stone_face(pigment));
	}
	q.block(vec3(0., 3.22, 6.14), vec3(20., 0.4, 0.32), stone_face(pigment));
}
