//! Reuse the hillside homes, stairs, fittings and room selection on a shared
//! landing. Four doors per row face the street or the interior court.
use super::*;
use houses::Style;

pub(in crate::quarters) fn build(q: &mut Quarter, kind: Housing, seed: u32, distant: bool) {
	let mut homes = Vec::new();
	let hash = SeededHash::new(seed);
	for (row, z) in [-22., -9., 9., 22.].into_iter().enumerate() {
		let inner = row == 1 || row == 2;
		// The shallow arcade keeps the two facing rows and the market passage.
		if kind == Housing::Arcade && !inner {
			continue;
		}
		let yaw = if row == 0 || row == 2 { 0. } else { PI };
		for (col, x) in [-18., -8., 8., 18.].into_iter().enumerate() {
			let id = (row * 4 + col) as u32;
			// One corner may open onto a planted court.
			if kind != Housing::Arcade
				&& inner && (col == 0 || col == 3)
				&& hash.unit(520 + id) < 0.35
			{
				q.trees.push(v(x, 0., z));
				continue;
			}
			let style = match (kind, hash.unit(72 + id)) {
				(Housing::RentalCourt, t) if t < 0.58 => Style::Canal,
				(Housing::ShopLane | Housing::Arcade, t) if t < 0.43 => Style::Ridge,
				(_, t) if t < 0.72 => Style::Clock,
				(_, t) if t < 0.86 => Style::Rain,
				_ => Style::Canal,
			};
			homes.push(Home {
				at: v(x, 0., z),
				yaw,
				style: Some(style),
				a: 3.85,
				b: 4.25,
				side: if hash.unit(321 + id) < 0.5 { -1. } else { 1. },
				court: 0.,
				raised: false,
				alley: None,
				bridge: None,
			});
		}
	}
	let plan = HollowPlan { seed, homes: homes.into_boxed_slice(), chime: None };
	for id in plan.rooms() {
		let h = plan.home(id);
		let Some(style) = h.style else { continue };
		let k = plan.hash(id);
		let trade = plan.trade(id);
		q.section(h.at, h.yaw, |q| {
			if !distant {
				confluence::build(q, h, style, k, trade);
				return;
			}
			let (n, rise) = h.lofts(k);
			let roof = houses::EAVES + rise * f32::from(n.max(u8::from(style == Style::Rain)));
			let trim = match style {
				Style::Rain => 0x984d32,
				Style::Canal => 0x367776,
				Style::Ridge => 0x28404d,
				Style::Clock => 0x804136,
			};
			q.block(v(0., roof * 0.5, 0.), v(h.a * 2., roof, h.b * 2.), style.wall(k, trade));
			q.block(v(0., roof + 0.2, 0.), v(8.6, 0.53, 9.4), trim);
			q.block(v(0., 1.51, -h.b), v(5.7, 2.2, 0.14), 0x452e2b);
			q.block(v(0., 2.67, -h.b - 0.4), v(7., 0.25, 1.1), trim);
			if n > 0 {
				q.block(v(0., roof - 1.32, -h.b), v(5.95, 1.35, 0.4), 0x304348);
			}
			if style == Style::Ridge || style == Style::Clock {
				for side in [-1., 1.] {
					q.rot(
						v(0., roof + 0.86, side * 2.3),
						v(9., 0.39, 5.12),
						Quat::from_rotation_x(side * 0.30),
						trim,
					);
				}
				q.block(v(0., roof + 1.65, 0.), v(9.3, 0.26, 0.36), 0x9f7352);
			} else {
				q.block(v(2.4, roof + 0.76, 1.6), v(2.65, 1.46, 2.65), style.wall(k, trade));
				q.block(v(2.4, roof + 1.46, 1.6), v(2.97, 0.23, 2.97), trim);
			}
			for side in [-1., 1.] {
				q.block(v(side * 3.4, 1.39, -h.b - 0.4), v(0.3, 2.78, 0.28), 0x60432e);
				q.block(v(side * h.a, 1.47, 0.), v(0.16, 1.37, 3.51), 0x5a493c);
				if n > 0 {
					q.block(v(side * h.a, roof - 1.26, 0.), v(0.26, 1.29, 5.71), 0x45545a);
					q.block(v(side * 1.65, roof - 1.26, h.b), v(2.16, 1.17, 0.25), 0x50463e);
				}
			}
		});
	}
	if !distant {
		q.hollow = Some(plan);
	}
}
