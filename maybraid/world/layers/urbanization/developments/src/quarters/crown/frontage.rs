//! Stepped frontage. Rows of homes follow the contour on separate
//! terraces, each with its own threshold, joined by one public stair.
use super::*;

pub(super) fn gate(block: CrownBlock, seed: u32) -> f32 {
	let h = SeededHash::new(seed);
	let side = if block.flip { -1. } else { 1. };
	side * (4. + 8. * h.unit(71))
}

/// Attached or spaced homes between x0 and x1.
#[allow(clippy::too_many_arguments)]
fn row(k: &mut Kit, x0: f32, x1: f32, y: f32, z: f32, out: f32, depth: f32, gap: f32, salt: u32) {
	let len = x1 - x0;
	let (dress, base, spread) = match k.block.form {
		CrownForm::Tenements => (Dress::Tenement, 2 + k.block.rank.min(1), 1.9),
		CrownForm::Townhouses => (Dress::Townhouse, 1 + k.block.rank.min(1), 1.6),
		_ => (Dress::Orchard, 0, 1.7),
	};
	let count = if len < 7. {
		0
	} else {
		((len + gap) / (7.8 + gap)).round().min(((len + gap) / (7. + gap)).floor()) as u32
	};
	if count == 0 {
		if len > 3. && gap == 0. {
			let tone = TONES[(salt % 6) as usize];
			k.massing(v(x0, y, z - depth), v(x1, y + 5.5, z + depth), tone, Roof::Gable);
		} else if len > 4. {
			k.tree(v((x0 + x1) * 0.5, y, z));
		}
		return;
	}
	let w = (len - gap * (count - 1) as f32) / count as f32;
	let w_home = w.min(8.6);
	for i in 0..count {
		let r = k.h.unit(salt * 17 + i);
		let n = (base + (r * spread) as u8).min(4);
		let dress = if dress == Dress::Townhouse && r > 0.72 { Dress::Mixed } else { dress };
		let x = x0 + (w + gap) * i as f32 + w * 0.5;
		let set = if gap > 0. { (k.h.unit(salt * 31 + i) - 0.5) * 1.2 } else { 0. };
		k.home(v(x, y, z + set), vec2(0., out), vec2(w_home * 0.5, depth), n, dress);
	}
}

pub(super) fn build(k: &mut Kit) {
	match k.block.form {
		CrownForm::EastRidge => east_ridge(k),
		CrownForm::Orchard => orchard(k),
		_ => terraces(k),
	}
}

fn terraces(k: &mut Kit) {
	let half = k.block.half();
	let (w, d) = (half.x, half.y);
	let rise = k.block.rise();
	let g = gate(k.block, k.seed);
	let dense = k.block.form == CrownForm::Tenements;
	let gap = if dense { 0. } else { 0.8 + 1.5 * f32::from(2 - k.block.rank.min(2)) };
	// Two terraces. The lower row faces the low street; the upper row faces
	// the high street. The stair climbs between them.
	let split = 0.;
	let lane = 4.;
	let depth = ((d - lane - 0.6) * 0.5).min(5.);
	k.terrace(vec2(-w, -d), vec2(w, split), 0.);
	let sw = 2.;
	k.terrace(vec2(-w, split), vec2(g - sw, d), rise);
	k.terrace(vec2(g + sw, split), vec2(w, d), rise);
	// Cut the stair into the upper terrace so it lands on the rear lane.
	let run = run_for(rise);
	let head = (split + run).min(d - lane);
	let foot = head - run;
	k.flight(v(g, 0., foot), v(g, rise, head), 2. * sw);
	k.terrace(vec2(g - sw, head), vec2(g + sw, d), rise);
	for s in [-1., 1.] {
		k.rail(v(g + s * (sw + 0.2), rise, split), v(g + s * (sw + 0.2), rise, head - 1.));
	}
	k.route(
		"stepped lane",
		false,
		&[v(g, 0., -d), v(g, 0., foot), v(g, rise, head), v(g, rise, d)],
	);
	let zl = -d + lane + depth;
	let zu = d - lane - depth;
	let m = sw + 1.6;
	row(k, -w, g - m, 0., zl, -1., depth, gap, 1);
	row(k, g + m, w, 0., zl, -1., depth, gap, 2);
	row(k, -w, g - m, rise, zu, 1., depth, gap, 3);
	row(k, g + m, w, rise, zu, 1., depth, gap, 4);
	if dense && k.drawn() && foot > zl + 3. {
		let far = k.far();
		k.q.section(v(g, 0., zl), 0., |q| gateway(q, sw + 0.2, 3.4, 6., TONES[2], far));
	}
	k.walk(v(-w + 3., 0., -d + 1.8), v(w - 3., 0., -d + 1.8), 0.5);
	if dense {
		k.walk(v(-w + 3., rise, d - 1.8), v(w - 3., rise, d - 1.8), 0.5);
	}
}

fn east_ridge(k: &mut Kit) {
	let half = k.block.half();
	let (w, d) = (half.x, half.y);
	let rise = Lot::GARDEN;
	let g = gate(k.block, k.seed);
	// Shops open on the low lane. Their upper floors open through gardens
	// onto the high lane.
	let (zc, depth, garden) = (-3., 4., 4.);
	let back = zc + depth;
	let lane = back + garden;
	let sw = 1.8;
	k.terrace(vec2(-w, -d), vec2(w, back), 0.);
	k.terrace_with(vec2(-w, back), vec2(g - sw, lane), rise - 0.25, TURF);
	k.terrace_with(vec2(g + sw, back), vec2(w, lane), rise - 0.25, TURF);
	k.terrace(vec2(-w, lane), vec2(w, d), rise);
	let run = run_for(rise);
	let f0 = lane - run;
	k.flight(v(g, 0., f0), v(g, rise, lane), 2. * sw);
	k.route(
		"east ridge stair",
		false,
		&[v(g, 0., -d), v(g, 0., f0), v(g, rise, lane), v(g, rise, d)],
	);
	for (x0, x1) in [(-w, g - sw - 0.8), (g + sw + 0.8, w)] {
		let len = x1 - x0;
		let count = (len / 9.).floor() as i32;
		if count == 0 {
			if len > 3. {
				k.tree(v((x0 + x1) * 0.5, 0., zc));
			}
			continue;
		}
		let pitch = len / count as f32;
		for i in 0..count {
			let at = v(x0 + pitch * (i as f32 + 0.5), 0., zc);
			k.door(at - Vec3::Z * (depth + 1.2), at - Vec3::Z * (depth - 0.5));
			k.top(9.);
			if k.drawn() {
				let mut lot = Lot::new(at, 0., vec2(3.8, depth), 1, Dress::EastRidge);
				lot.garden = garden;
				lot.open = true;
				k.homes.add(lot);
			}
		}
	}
	k.walk(v(-w + 3., 0., -d + 2.), v(w - 3., 0., -d + 2.), 0.5);
}

fn orchard(k: &mut Kit) {
	let half = k.block.half();
	let (w, d) = (half.x, half.y);
	let rise = k.block.rise();
	// A loose pair of cottages on separate pads among fruit trees.
	let sw = 1.6;
	let run = run_for(rise);
	k.terrace_with(vec2(-w, -d), vec2(w, -run * 0.5), 0., TURF);
	k.terrace_with(vec2(-w, run * 0.5), vec2(w, d), rise, TURF);
	k.terrace_with(vec2(-w, -run * 0.5), vec2(-sw, run * 0.5), rise * 0.5, TURF);
	k.terrace_with(vec2(sw, -run * 0.5), vec2(w, run * 0.5), rise * 0.5, TURF);
	k.flight(v(0., 0., -run * 0.5), v(0., rise, run * 0.5), 2. * sw);
	if k.drawn() {
		k.q.block(v(0., 0.01, (-d - run * 0.5) * 0.5), v(3., 0.02, d - run * 0.5), FLAGS);
		k.q.block(v(0., rise + 0.01, (d + run * 0.5) * 0.5), v(3., 0.02, d - run * 0.5), FLAGS);
	}
	k.route(
		"orchard path",
		false,
		&[v(0., 0., -d), v(0., 0., -run * 0.5), v(0., rise, run * 0.5), v(0., rise, d)],
	);
	let hand = k.hand;
	let zf = -d + 4.6;
	let zb = d - 4.6;
	let n1 = (k.h.unit(3) * 1.8) as u8;
	let n2 = (k.h.unit(4) * 1.8) as u8;
	k.home(v(hand * 8., 0., zf), vec2(-hand, 0.), vec2(3.8, 3.9), n1, Dress::Orchard);
	k.home(v(-hand * 8., rise, zb), vec2(hand, 0.), vec2(3.8, 3.9), n2, Dress::Orchard);
	if k.block.rank > 0 {
		k.home(v(hand * 9., rise, zb), vec2(-hand, 0.), vec2(3.8, 3.9), 1, Dress::Orchard);
	} else {
		for i in 0..3 {
			k.tree(v(hand * (6. + 5.5 * i as f32), rise, zb));
		}
	}
	for i in 0..3 {
		for j in 0..2 {
			k.tree(v(-hand * (6. + 5.5 * i as f32), 0., -d + 2. + 4.5 * j as f32));
		}
	}
	k.tree(v(hand * 16.5, 0., zf));
	k.tree(v(-hand * 16.5, rise, zb));
	k.prop(v(-hand * 3., rise, d - 2.), hand * FRAC_PI_2, furniture_kit::seat);
}
