//! Saffron steps. Merchant houses from the Exchange line two trading
//! terraces joined by a broad stair under a vaulted bay.
use super::*;
use saffron_kit::Merchants;

pub(super) fn build(k: &mut Kit) {
	let rise = k.block.rise();
	let mid = rise * 0.5;
	let mut shops = Merchants::new(k.far());
	let drawn = k.drawn();
	let far = k.far();
	let rank = k.block.rank;

	// Lower court, middle court and the upper landing.
	k.terrace_with(vec2(-26., -22.), vec2(26., -6.), 0., PAVE);
	k.terrace_with(vec2(-26., -6.), vec2(26., 12.), mid, PAVE);
	k.terrace_with(vec2(-26., 12.), vec2(26., 22.), rise, PAVE);

	// Central stair in two flights.
	let run1 = run_for(mid);
	let run2 = run_for(rise - mid);
	k.flight(v(0., 0., -6. - run1), v(0., mid, -6.), 6.);
	k.flight(v(0., mid, 12. - run2), v(0., rise, 12.), 6.);
	for s in [-1., 1.] {
		k.rail(v(s * 3.1, 0., -6. - run1 + 1.), v(s * 3.1, mid, -6.));
		k.rail(v(s * 3.1, mid, 12. - run2 + 1.), v(s * 3.1, rise, 12.));
		k.rail(v(s * 3., mid, -5.8), v(s * 26., mid, -5.8));
		k.rail(v(s * 3., rise, 12.2), v(s * 26., rise, 12.2));
	}
	k.route(
		"saffron stair",
		false,
		&[
			v(0., 0., -22.),
			v(0., 0., -6. - run1),
			v(0., mid, -6.),
			v(0., mid, 12. - run2),
			v(0., rise, 12.),
			v(0., rise, 22.),
		],
	);

	let mut add = |k: &mut Kit, at: Vec3, out: Vec2, i: u32, passage: bool| {
		let h = k.lot(500 + i);
		let levels = 2 + u8::from(h.unit(5) < 0.5) + u8::from(rank >= 3 && h.unit(6) < 0.5);
		let o = v(out.x, 0., out.y);
		k.door(at + o * 5.4, at + o * 3.1);
		k.top(at.y + f32::from(levels) * Merchants::STOREY + 3.);
		if drawn {
			shops.add(k.q, at, out.x.atan2(out.y), 7.6, levels, passage, h);
		}
	};
	let mut i = 0;
	for s in [-1., 1.] {
		// Lower court: a row against the retaining wall and one on the flank.
		for x in [11.5, 19.5] {
			add(k, v(s * x, 0., -10.2), Vec2::NEG_Y, i, false);
			i += 1;
		}
		// Middle court faces inward across a cross lane.
		for x in [12., 20.] {
			add(k, v(s * x, mid, 7.6), Vec2::NEG_Y, i, false);
			i += 1;
		}
		// Upper landing.
		add(k, v(s * 21.5, rise, 17.), vec2(-s, 0.), i, false);
		i += 1;
		if s == k.hand {
			k.stall(v(s * 11., rise, 14.5), 0., i);
		}
		k.stall(v(s * 9., 0., -19.5), 0., i + 1);
		k.stall(v(s * 16., mid, -3.8), 0., i + 2);
		k.walk(v(s * 8., mid, 0.3), v(s * 23., mid, 0.3), 0.6);
	}
	k.walk(v(-22., 0., -16.6), v(-5., 0., -16.6), 0.5);
	// Domed landmark on the upper landing.
	let tower = k.p(-11., rise, 17.5);
	k.top(rise + 26.);
	if drawn {
		saffron_kit::minaret(k.q, tower, 2.6, 17. + 3. * f32::from(rank), far);
		// Vaulted bay over the head of the stair.
		k.q.section(v(0., rise, 15.), 0., |q| saffron_kit::bay(q, 1, far));
		if !far {
			for (z, base, dye) in [(-19., 0., 0), (0., mid, 1)] {
				let y = base + 8.;
				k.q.arc_sail(v(-6., y, z), v(6., y, z), 3.4, 1.2, cloth(DYES[dye]));
				for s in [-1., 1.] {
					k.q.block(v(s * 6., base + 4., z), v(0.24, 8., 0.24), TIMBER);
				}
			}
		}
	}
	k.prop(k.p(7.5, rise, 19.5), 0., furniture_kit::basin);
	shops.finish(k.q);
	k.view("saffron steps", v(2., 1.7, -21.5), v(0., rise + 2., 14.));
}
