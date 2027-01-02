//! Civic summit. A processional axis crosses the crown of the hill between
//! the council hall and the tallest towers in the city.
use super::*;

pub(super) fn build(k: &mut Kit) {
	let rank = u32::from(k.block.rank);
	let hand = k.hand;
	let far = k.far();
	k.terrace_with(vec2(-38., -38.), vec2(38., 38.), 0., PAVE);
	// Cross axis so an independent street can leave by either flank.
	k.route("summit axis", false, &[v(0., 0., -38.), v(0., 0., 38.)]);
	k.route("summit cross", false, &[v(-38., 0., -14.), v(38., 0., -14.)]);
	if k.drawn() {
		// Buttresses and a cornice break up the exposed plinth.
		k.q.block(v(0., -0.9, 0.), v(76.8, 0.8, 76.8), COPE);
		k.q.block(v(0., -1.6, 0.), v(76.4, 0.6, 76.4), TEAL);
		for i in -4..=4 {
			let t = i as f32 * 9.;
			for s in [-1., 1.] {
				for (x, z, yaw) in [(t, s * 38., 0.), (s * 38., t, FRAC_PI_2)] {
					// Leave the four approaches clear.
					if (yaw == 0. && t.abs() < 6.) || (yaw != 0. && (t + 14.).abs() < 7.) {
						continue;
					}
					k.q.section(v(x, 0., z), yaw, |q| {
						q.batter(v(0., -9., 0.), v(3., 14., 3.), 0.6, DARKWALL);
					});
				}
			}
		}
		for s in [-1., 1.] {
			k.q.block(v(s * 3.2, 0.01, 0.), v(0.4, 0.02, 76.), tessera(0x2c4a78));
			k.q.block(v(0., 0.01, -14. + s * 3.), v(76., 0.02, 0.4), tessera(0x2c4a78));
		}
	}
	let tall = 10 + rank * 2;
	match k.block.style {
		CrownStyle::Ceremonial => {
			// Council hall on one flank, the great drum and its consorts on the other.
			let at = k.p(-22., 0., 14.);
			k.top(28.);
			if k.drawn() {
				shrine_kit::temple(k.q, at, PI, far);
			}
			k.route(
				"council hall",
				true,
				&[
					k.p(-22., 0., -14.),
					k.p(-22., 0., -6.8),
					k.p(-22., 1.2, -3.),
					k.p(-22., 1.2, 14.),
				],
			);
			k.drum(k.p(20., 0., 14.), vec2(-hand, 0.), tall + 2, true);
			k.drum(k.p(12., 0., 28.), Vec2::NEG_Y, tall - 4, true);
			k.drum(k.p(30., 0., 0.), vec2(-hand, 0.), tall - 6, true);
			k.drum(k.p(28., 0., 29.), vec2(-hand, 0.), tall - 2, true);
			if k.drawn() {
				for s in [-1., 1.] {
					towers::spire(k.q, v(s * 7., 0., -33.), 22., far);
					towers::spire(k.q, v(s * 7., 0., 34.), 18., far);
				}
				// Ceremonial gate over the approach.
				k.q.arc(v(0., 9., -33.), v(6., 5., 2.), Quat::IDENTITY, 180, 82, IVORY);
				for s in [-1., 1.] {
					k.q.block(v(s * 5.5, 4.5, -33.), v(1.2, 9., 2.), IVORY);
				}
				if !far {
					shrine_kit::sun_disc(k.q, v(0., 17., -33.), 2.6);
				}
				for s in [-1., 1.] {
					pergola(k.q, v(s * 24., 0., -27.), vec2(6., 4.), DYES[0], far);
				}
			}
			for s in [-1., 1.] {
				for z in [-26., -21.] {
					let at = v(s * 8., 0., z);
					if k.near() {
						shrine_kit::urn_tree(k.q, at);
					} else {
						k.tree(at);
					}
				}
			}
		}
		CrownStyle::Palm | CrownStyle::Loom => {
			let loom = k.block.style == CrownStyle::Loom;
			let mut c = Cluster::new(loom, far);
			let t = tall as u8;
			if loom {
				k.top(70.);
				if k.drawn() {
					loom_kit::gate(k.q, v(0., 0., 16.), &mut c);
				}
				k.tower(&mut c, Spire::Screen, v(-27., 0., 14.), Vec2::X, t - 2, 0);
				k.tower(&mut c, Spire::Screen, v(27., 0., 14.), Vec2::NEG_X, t - 4, 1);
				k.tower(&mut c, Spire::Fold, v(-22., 0., -28.), Vec2::Y, t - 6, 2);
				k.tower(&mut c, Spire::Gallery, v(22., 0., -28.), Vec2::Y, t - 5, 3);
			} else {
				k.tower(&mut c, Spire::Fan, v(-18., 0., 16.), Vec2::X, t + 1, 0);
				k.tower(&mut c, Spire::Fan, v(18., 0., 22.), Vec2::NEG_X, t - 2, 1);
				k.tower(&mut c, Spire::Gallery, v(20., 0., -1.), Vec2::NEG_Y, t - 5, 2);
				k.tower(&mut c, Spire::Gallery, v(-22., 0., -28.), Vec2::Y, t - 6, 3);
				k.tower(&mut c, Spire::Fold, v(22., 0., -28.), Vec2::Y, t - 7, 4);
			}
			if k.drawn() {
				loom_kit::drape(k.q, v(-10., 14., -28.), v(20., 5., 7.), 1);
				c.finish(k.q);
			}
			for s in [-1., 1.] {
				for z in [-8., 0.] {
					if s < 0. || loom {
						k.tree(v(s * 7., 0., z));
					}
				}
			}
		}
	}
	if k.block.style != CrownStyle::Palm {
		k.prop(k.p(14., 0., -5.), 0., furniture_kit::globe);
	}
	k.walk(v(-30., 0., -14.), v(-6., 0., -14.), 1.);
	k.walk(v(6., 0., -14.), v(30., 0., -14.), 1.);
	if k.near() {
		k.q.public_walk = Some([v(0., 0., -30.), v(0., 0., -16.)]);
	}
	k.view("summit", v(2., 1.8, -37.), v(0., 16., 14.));
}
