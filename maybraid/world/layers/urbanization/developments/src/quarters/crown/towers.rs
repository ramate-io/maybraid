//! Tower hill. Each tower stands on its own plinth along the contour.
//! A central stair and a cross gallery join lobbies at different levels,
//! and the gap between the towers keeps the sightline up the hill.
use super::*;

pub(super) fn build(k: &mut Kit) {
	let rise = k.block.rise();
	let mid = rise * 0.5;
	let rank = u32::from(k.block.rank);
	let style = k.block.style;
	let hand = k.hand;
	let jitter = |k: &Kit, i: u32| (k.h.unit(40 + i) * 3.) as u32;

	// Low plinth on the left, middle plinth on the right, high court behind.
	// The spine climbs in two flights with a landing that serves the middle lobby.
	let split = 2.;
	k.deck(-30., 30., -22., -18., 0.);
	k.deck(-30., -4., -18., split, 0.);
	k.deck(4., 30., -18., split, mid);
	k.deck(-30., 30., split, 22., rise);
	let (l0, l1) = (-9.5, -6.5);
	k.flight(k.p(0., 0., -18.), k.p(0., mid, l0), 8.);
	k.deck(-4., 4., l0, l1, mid);
	k.flight(k.p(0., mid, l1), k.p(0., rise, split), 8.);
	k.rail(k.p(-3.9, 0.35 * mid, -15.), k.p(-3.9, mid, l0));
	k.rail(k.p(-3.9, mid, l0), k.p(-3.9, mid, l1));
	k.rail(k.p(-3.9, mid, l1), k.p(-3.9, rise, split));
	k.rail(k.p(3.9, mid, l1), k.p(3.9, rise, split));
	k.rail(k.p(4.2, mid, -18.), k.p(4.2, mid, l0));
	k.rail(k.p(4., mid, -17.8), k.p(30., mid, -17.8));
	k.rail(k.p(-30., rise, split + 0.2), k.p(-4., rise, split + 0.2));
	k.rail(k.p(4., rise, split + 0.2), k.p(30., rise, split + 0.2));
	k.route(
		"tower stair",
		false,
		&[
			v(0., 0., -22.),
			v(0., 0., -18.),
			v(0., mid, l0),
			v(0., mid, l1),
			v(0., rise, split),
			v(0., rise, 22.),
		],
	);

	match style {
		CrownStyle::Ceremonial => {
			let a = 6 + rank * 2 + jitter(k, 0);
			let b = 6 + rank + jitter(k, 1);
			let c = 8 + rank * 2 + jitter(k, 2);
			k.route("lobby walk", false, &[k.p(0., mid, -8.), k.p(8., mid, -8.)]);
			k.drum(k.p(-14., 0., -8.), vec2(hand, 0.), a, true);
			k.drum(k.p(14., mid, -8.), vec2(-hand, 0.), b, true);
			k.drum(k.p(-15., rise, 12.), vec2(hand, 0.), c, true);
			k.drum(k.p(15., rise, 12.), vec2(-hand, 0.), 5 + rank + jitter(k, 3), true);
			if k.drawn() {
				let far = k.far();
				for (x, y, z) in
					[(-25., 0., -13.), (25., mid, -13.), (-25., rise, 17.), (25., rise, 7.)]
				{
					let at = k.p(x, y, z);
					pergola(k.q, at, vec2(2.6, 2.4), DYES[2], far);
				}
				for (x, y, z) in [(-26., 0., -2.), (26., mid, -2.), (26., rise, 18.)] {
					let at = k.p(x, y, z);
					spire(k.q, at, 20. + 4. * rank as f32, far);
				}
				// A closed high arch ties the rear pair together above the stair.
				let y = rise + 14.;
				k.q.block(v(0., y, 12.), v(22., 0.8, 2.6), IVORY);
				k.q.arc(v(0., y - 6.4, 12.), v(10.6, 6.2, 2.2), Quat::IDENTITY, 180, 88, IVORY);
				for e in [-1.2, 1.2] {
					k.q.block(v(0., y + 0.8, 12. + e), v(22., 0.8, 0.2), COBALT);
				}
			}
			for (x, y, z) in [(-7., 0., -15.), (7., mid, -15.), (-7., rise, 19.), (7., rise, 19.)] {
				let at = k.p(x, y, z);
				if k.near() {
					shrine_kit::urn_tree(k.q, at);
				} else {
					k.tree(at);
				}
			}
		}
		CrownStyle::Palm | CrownStyle::Loom => {
			let loom = style == CrownStyle::Loom;
			let mut c = Cluster::new(loom, k.far());
			let lv = |k: &Kit, i: u32, base: u32| (base + rank * 2 + jitter(k, i)) as u8;
			let main = if loom { Spire::Screen } else { Spire::Gallery };
			k.route(
				"lobby walk",
				false,
				&[k.p(0., mid, -8.), k.p(6., mid, -8.), k.p(6., mid, -1.), k.p(18.5, mid, -1.)],
			);
			// Front pair faces the low street and the middle landing.
			let n = lv(k, 0, 4);
			k.tower(&mut c, main, k.p(-17., 0., -8.5), Vec2::NEG_Y, n, 0);
			let n = lv(k, 1, 3);
			k.tower(&mut c, main, k.p(18.5, mid, -10.), Vec2::Y, n, 1);
			let n = lv(k, 2, 6);
			let rear = if loom { Spire::Fold } else { Spire::Screen };
			k.tower(&mut c, rear, k.p(-17., rise, 13.5), Vec2::NEG_Y, n, 2);
			let n = lv(k, 3, 3);
			k.tower(&mut c, main, k.p(17., rise, 13.5), Vec2::NEG_Y, n, 3);
			if k.drawn() {
				loom_kit::drape(
					k.q,
					v(-7., rise + 12., 13.),
					v(14., 5., 6.),
					(k.seed % 3) as usize,
				);
				c.finish(k.q);
			}
		}
	}
	k.walk(v(-24., 0., -20.), v(24., 0., -20.), 0.6);
	k.lamp(k.p(-5., rise, 20.5));
	k.view("tower hill", k.p(1.5, 1.7, -21.5), k.p(0., rise + 14., 14.));
}

/// Decorative needle spire on a stone shaft.
pub(super) fn spire(q: &mut Quarter, at: Vec3, h: f32, far: bool) {
	q.section(at, 0., |q| {
		q.cone(Vec3::Y * h * 0.3, 2.2, 1.5, h * 0.6, IVORY);
		q.cylinder(Vec3::Y * h * 0.6, 2.1, 0.6, COBALT);
		q.cylinder(Vec3::Y * (h * 0.6 + 1.6), 1.3, 3., if far { 0x5a4a44 } else { PANE });
		q.cylinder(Vec3::Y * (h * 0.6 + 3.2), 1.9, 0.4, BRONZE);
		q.cone(Vec3::Y * (h * 0.8 + 1.7), 1.8, 0.05, h * 0.4 - 3.4 + 4., COBALT);
		if !far {
			for i in 0..6 {
				let a = i as f32 * TAU / 6.;
				q.cylinder(v(a.cos() * 1.6, h * 0.6 + 1.6, a.sin() * 1.6), 0.16, 3., COPE);
			}
			q.ball(Vec3::Y * (h + 2.2), Vec3::splat(0.35), BRONZE);
		}
	});
}
