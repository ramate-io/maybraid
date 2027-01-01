//! East Ridge. A lower shop can have its garden a whole storey uphill.
//! The garden door and the opposite stair share a clear longitudinal aisle.
use super::*;
use houses::{Style, EAVES};
const BEAM: u32 = wood(0x462e2a);
const COPPER: u32 = brass(0xb8804b);
const MILK: u32 = Finish::Porcelain.tint(0xb3dfc9);
const BLUE: u32 = glaze(0x244f57);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Roof {
	Flat,
	Tile,
	Terrace,
}

pub(super) fn roof(h: Home, k: SeededHash) -> Roof {
	// Keep the original flat-roof draw. Sixteen risers must stay below 20 cm.
	if k.unit(112) < 0.38 {
		Roof::Flat
	} else if h.raised && h.lofts(k).1 < 3.18 && k.unit(788) < 0.69 {
		Roof::Terrace
	} else {
		Roof::Tile
	}
}

pub(super) fn build(q: &mut Quarter, h: Home, k: SeededHash, trade: u32) {
	let (a, b) = (h.a, h.b);
	let lime = Finish::WornLime.tint(Style::Ridge.wall(k, trade));
	let (_, rise) = h.lofts(k);
	let top = if h.raised { EAVES + rise } else { EAVES };
	old_city::timber_front(q, k, a * 2., b * 2., trade, true, lime, k.unit(844) < 0.57);
	q.group(Detail::Facade, |q| {
		shop::frontage(q, k, b * 2., trade);
	});
	let roof = roof(h, k);
	if roof == Roof::Tile {
		q.block(v(0., top - 0.086, 0.), v(2. * a, 0.172, 2. * b), wood(0x8b5a3b));
	}
	let back = -0.67 * h.side;
	let yard = h.court > 0.;
	if yard && !h.raised {
		door(q, a, b - 0.05, EAVES, back, lime);
	} else {
		q.block(v(0., EAVES * 0.5, b - 0.05), v(2. * a, EAVES, 0.1), lime);
	}
	if h.raised {
		house::stair(q, h, EAVES, roof != Roof::Terrace);
		if roof == Roof::Terrace {
			q.section(Vec3::Y * EAVES, 0., |q| house::stair(q, h, rise, true));
		}
		q.section(Vec3::Y * EAVES, 0., |q| {
			for side in [-1., 1.] {
				let x = side * (a - 0.057);
				q.block(v(x, rise * 0.5, 0.), v(0.114, rise, 2. * b), lime);
				for z in [-b, 0., b] {
					q.block(v(side * a, rise * 0.5, z), v(0.145, rise, 0.15), BEAM);
				}
				q.block(v(side * a, rise - 0.31, 0.), v(0.22, 0.16, 2. * b), BEAM);
				q.block(v(side * a, 0.12, 0.), v(0.23, 0.18, 2. * b), wood(0x77452e));
				q.section(v(side * a, 0., 0.), -side * FRAC_PI_2, |q| {
					for bay in [-1., 1.] {
						if bay * side == h.side && k.unit(846) < 0.68 {
							let r = (b * 0.25).min(0.69);
							let c = v(bay * b * 0.5, 1.34, -0.036);
							q.ball(c, v(r, r, 0.057), glaze(0x1f4d53));
							old_city::port(q, c, r);
							continue;
						}
						let height = if bay * side == h.side { 0.65 } else { 1.09 };
						let x = bay * b * 0.5;
						let w = b - 0.54;
						q.block(v(x, 1.93 - height * 0.5, -0.037), v(w, height, 0.082), BLUE);
						q.group(Detail::Facade, |q| {
							q.block(v(x, 1.825, -0.084), v(w, 0.19, 0.03), MILK);
							for y in [1.93 - height, 1.72, 1.93] {
								q.block(v(x, y, -0.095), v(w + 0.18, 0.066, 0.19), BEAM);
							}
							for i in [-2., -1., 0., 1., 2.] {
								q.block(
									v(x + i * w * 0.246, 1.93 - height * 0.5, -0.11),
									v(0.051, height, 0.082),
									wood(0x894b2b),
								);
							}
						});
					}
				});
			}
			if yard {
				door(q, a, b - 0.05, rise, back, lime);
			} else {
				window(q, a, b, rise, back, 1.57, lime);
			}
			if h.bridge.is_some() {
				door(q, a, -b + 0.05, rise, 0., lime);
				for hand in [-1., 1.] {
					let x = hand * (a + 0.86) * 0.5;
					q.block(v(x, 1.33, -b - 0.028), v(a - 1.14, 1.2, 0.07), BLUE);
					for y in [0.71, 1.61, 1.95] {
						q.block(v(x, y, -b - 0.077), v(a - 1.01, 0.066, 0.11), BEAM);
					}
				}
			} else {
				if k.unit(847) < 0.55 {
					// The annular reveal overlaps the wall inside its thickness.
					// Leave the middle open for a view out from the landing.
					let center = v(-0.53 * h.side, 1.34, -b + 0.05);
					for s in [-1., 1.] {
						let x = center.x + 0.76 * s;
						q.block(
							v((x + a * s) * 0.5, rise * 0.5, center.z),
							v(a - s * x, rise, 0.1),
							lime,
						);
						let y = center.y + 0.76 * s;
						let edge = if s > 0. { rise } else { 0. };
						q.block(
							center.with_y((edge + y) * 0.5),
							v(1.52, (edge - y).abs(), 0.1),
							lime,
						);
					}
					q.arc(center, v(1.08, 1.08, 0.085), Quat::IDENTITY, 360, 60, alloy(0x425763));
					old_city::port(q, center - Vec3::Z * 0.08, 0.81);
					q.block(v(0., 0.51, -b - 0.03), v(a * 2., 0.104, 0.15), BEAM);
				} else {
					window(q, a, -b, rise, 0., 2. * a - 0.86, lime);
				}
			}
		});
	}
	if yard {
		// The open shutter hangs on the long side of the garden door.
		let level = if h.raised { EAVES } else { 0. };
		q.section(v(0., level, b), 0., |q| {
			let x = h.side * 0.74;
			q.block(v(0., 2.29, 0.087), v(3.14, 0.093, 0.18), BEAM);
			q.block(v(x, 1.1, 0.039), v(1.23, 2.06, 0.073), wood(0x874931));
			q.group(Detail::Facade, |q| {
				for i in [-2., -1., 0., 1., 2.] {
					q.block(v(x + i * 0.24, 1.1, 0.08), v(0.034, 2.06, 0.04), BEAM);
				}
				for y in [0.18, 1.46, 2.03] {
					q.block(v(x, y, 0.107), v(1.26, 0.079, 0.052), BLUE);
				}
				for dx in [-0.47, 0.47] {
					q.block(v(x + dx, 2.155, 0.15), v(0.06, 0.29, 0.061), COPPER);
				}
			});
		});
		garden(q, h, k);
	}
	let tile = [0x273346, 0x305558, 0x414654, 0x614444][(k.unit(11) * 3.99) as usize];
	match roof {
		Roof::Flat => old_city::roof_deck(q, k, 2. * a, 2. * b, top, lime),
		Roof::Tile => q.giwa(Vec3::Y * top, 2. * a + 0.57, 2. * b + 0.57, 1.49, tile),
		Roof::Terrace => {
			q.section(Vec3::Y * top, 0., |q| terrace(q, h));
			wings(q, h, top + 2.06, tile, k);
		}
	}
}

fn terrace(q: &mut Quarter, h: Home) {
	for side in [-1., 1.] {
		for z in [-h.b, h.b] {
			let p = v(side * h.a, 1.03, z);
			q.block(p, v(0.137, 2.06, 0.137), BEAM);
			q.block(p + Vec3::Y * 0.79, v(0.165, 0.12, 0.165), COPPER);
		}
		// Outboard rails leave the full stair landing clear.
		for (w, d, angle) in [(h.a, h.b, 0.), (h.b, h.a, FRAC_PI_2)] {
			q.section(Vec3::ZERO, angle, |q| {
				let z = side * (d + 0.04);
				q.block(v(0., -0.074, z), v(w * 2. + 0.31, 0.22, 0.18), BEAM);
				q.block(v(0., 0.28, z), v(2. * w, 0.55, 0.10), BLUE);
				q.block(v(0., 0.58, z), v(2. * w, 0.047, 0.103), COPPER);
				q.block(v(0., 0.96, z), v(2. * w + 0.25, 0.093, 0.16), alloy(0x82979c));
				for x in [-0.5, 0., 0.5] {
					q.block(v(w * x, 0.46, z), v(0.064, 0.92, 0.11), BEAM);
				}
			});
		}
	}
	let seat = v(-h.side * (h.a - 0.39), 0.193, 0.);
	q.block(seat, v(0.52, 0.386, 2.34), BEAM);
	q.block(seat + Vec3::Y * 0.23, v(0.57, 0.085, 2.42), wood(0xb37648));
}

pub(super) fn door(q: &mut Quarter, a: f32, z: f32, rise: f32, x: f32, lime: u32) {
	for side in [-1., 1.] {
		let edge = x + side * 0.65;
		q.block(v((edge + side * a) * 0.5, 1.1, z), v(a - edge * side, 2.2, 0.1), lime);
		q.block(v(edge, 1.1, z), v(0.103, 2.2, 0.18), BEAM);
	}
	q.block(v(0., (rise + 2.2) * 0.5, z), v(2. * a, rise - 2.2, 0.1), lime);
	q.block(v(x, 2.2, z), v(1.57, 0.136, 0.26), BEAM);
	q.block(v(x, 2.12, z), v(1.23, 0.025, 0.14), COPPER);
}

pub(super) fn window(q: &mut Quarter, a: f32, z: f32, rise: f32, x: f32, w: f32, lime: u32) {
	let out = z.signum();
	let face = z - 0.05 * out;
	for side in [-1., 1.] {
		let edge = x + side * w * 0.5;
		q.block(v((edge + side * a) * 0.5, rise * 0.5, face), v(a - edge * side, rise, 0.1), lime);
	}
	q.block(v(x, 0.35, face), v(w, 0.7, 0.1), lime);
	q.block(v(x, (rise + 2.03) * 0.5, face), v(w, rise - 2.03, 0.1), lime);
	let count = (w / 0.44).round() as usize;
	for i in 0..=count {
		let u = x + w * (i as f32 / count as f32 - 0.5);
		q.block(v(u, 1.38, z), v(0.054, 1.39, 0.098), BEAM);
	}
	for y in [0.716, 1.72, 2.04] {
		q.block(v(x, y, z), v(w + 0.2, 0.079, if y < 1. { 0.23 } else { 0.14 }), BEAM);
	}
	q.block(v(x, 1.88, face), v(w, 0.29, 0.042), MILK);
	q.block(v(x, 1.18, z), v(w, 0.038, 0.061), COPPER);
}

// Two scooped leaves collect runoff at the same low beam. A pale
// translucent strip turns up under the long lip, between the rafters.
fn wings(q: &mut Quarter, h: Home, top: f32, tile: u32, k: SeededHash) {
	let hand = h.side;
	let foot = v(-hand * h.a * 0.29, top + 0.29, 0.);
	let width = 2. * h.b + 0.54;
	q.beam(foot - Vec3::Z * width * 0.5, foot + Vec3::Z * width * 0.5, 0.19, BEAM);
	for long in [false, true] {
		let sign = if long { hand } else { -hand };
		let rise = if long { 1.38 + 0.29 * (k.unit(830) * 3.).floor() } else { 0.91 };
		let sag = if long { 0.48 } else { 0.23 };
		let tip = v((h.a + 0.27) * sign, foot.y + rise, 0.);
		q.arc_sail(foot, tip, width, sag, if long { glaze(tile) } else { glaze(0x477878) });
		let rib = |i: usize, s: f32| {
			let t = i as f32 / 8.;
			let bow = (PI * t).sin();
			foot.lerp(tip, t) + v(0., -sag * bow, s * width * 0.5 * (1. - 0.13 * bow))
		};
		for s in [-1., 1.] {
			for i in 0..8 {
				q.beam(rib(i, s), rib(i + 1, s), 0.085, BEAM);
			}
			let post = v(sign * h.a, top, s * h.b);
			q.beam(post, rib(7, s), 0.146, BEAM);
			q.beam(post, rib(5, s), 0.074, COPPER);
		}
		q.block(tip - Vec3::Y * 0.062, v(0.177, 0.275, width + 0.08), BEAM);
		q.group(Detail::Facade, |q| {
			q.block(tip - Vec3::Y * 0.19, v(0.195, 0.089, width + 0.11), BLUE);
			for i in [1, 3, 5, 7] {
				q.beam(rib(i, -1.), rib(i, 1.), 0.071, glaze(0x41676a));
			}
		});
		q.beam(rib(8, -1.) + Vec3::Y * 0.09, rib(8, 1.) + Vec3::Y * 0.09, 0.04, COPPER);
		if long {
			let a = rib(3, 0.) - Vec3::Y * 0.06;
			let b = rib(7, 0.) - Vec3::Y * 0.49;
			q.arc_sail(a, b, width * 0.89, 0.14, MILK);
			for s in [-1., 1.] {
				let end = b + Vec3::Z * s * width * 0.445;
				q.beam(end, rib(7, s), 0.055, COPPER);
			}
			q.beam(b - Vec3::Z * width * 0.445, b + Vec3::Z * width * 0.445, 0.09, BLUE);
		}
	}
}

fn garden(q: &mut Quarter, h: Home, k: SeededHash) {
	let d = h.court;
	let level = if h.raised { EAVES } else { 0. };
	q.section(v(-0.67 * h.side, level, h.b), 0., |q| {
		q.block(v(0., -0.115, d * 0.5), v(2.5, 0.23, d), Finish::StreetFlags.tint(0xb89770));
		for sign in [-1., 1.] {
			let x = sign * 1.13;
			let depth = if h.raised { 5.85 } else { 3.87 };
			q.block(v(x, -depth * 0.5, d - 0.19), v(0.18, depth, 0.24), BEAM);
			q.block(v(x, -0.22, d * 0.5), v(0.174, 0.24, d), BEAM);
			q.beam(v(x, -1.54, d - 0.19), v(x, -0.25, d - 1.42), 0.14, BEAM);
			for z in [0.13, d - 0.19] {
				q.block(v(x, 0.52, z), v(0.13, 1.04, 0.14), BEAM);
			}
			for y in [0.26, 0.57, 0.97] {
				q.block(v(x, y, d * 0.5), v(0.12, 0.085, d), if y == 0.57 { COPPER } else { BEAM });
			}
			let planted = sign == h.side || k.unit(810) < 0.42;
			// An oblique exit needs room to turn before the rail ends.
			let run = if h.alley.is_some() { d - 0.59 } else { d };
			let p = v(sign * 0.91, 0., 0.5 * run);
			let len = run - 0.59;
			q.batter(
				p + Vec3::Y * 0.208,
				v(0.51, 0.416, len),
				0.94,
				if planted { BLUE } else { BEAM },
			);
			if planted {
				q.block(p + Vec3::Y * 0.412, v(0.405, 0.03, len * 0.89), matte(0x49332b));
				for i in 0..5 {
					let turn = k.unit(811 + i);
					let root = p + v(0., 0.57, (i as f32 - 2.) * len * 0.162);
					q.foliage(
						root,
						v(0.245, 0.22 + 0.31 * turn, 0.31),
						Quat::from_rotation_z(turn - 0.5),
						[0x618151, 0x305a53, 0x9f994a][i as usize % 3],
					);
					q.blade(
						root + Vec3::Y * 0.25,
						v(0.066, 0.27, 0.072),
						Quat::from_rotation_z(turn * 2. - 1.),
						matte(if turn < 0.4 { 0xd78347 } else { 0xb9ba72 }),
					);
				}
			} else {
				q.block(p + Vec3::Y * 0.452, v(0.53, 0.075, len), wood(0xb48358));
			}
		}
		if h.alley.is_none() {
			q.block(v(0., 0.48, d - 0.126), v(2.29, 0.96, 0.149), Finish::WornLime.tint(0xc9986b));
			q.block(v(0., 0.99, d - 0.126), v(2.36, 0.082, 0.26), BLUE);
		}
	});
}

pub(super) fn crossing(q: &mut Quarter, a: Vec3, b: Vec3, k: SeededHash) {
	let delta = b - a;
	let len = delta.xz().length();
	q.section(a, delta.x.atan2(delta.z), |q| {
		let steps = (delta.y.abs() / 0.17).ceil() as usize + 2;
		for i in 0..steps {
			let t = i as f32 / (steps - 1) as f32;
			let run = len / steps as f32;
			q.block(
				v(0., delta.y * t - 0.105, run * (i as f32 + 0.5)),
				v(1.71, 0.21, run + 0.014),
				wood(0x996544),
			);
		}
		for s in [-1., 1.] {
			let p = v(s * 0.79, 0., 0.14);
			let end = p + v(0., delta.y, len - 0.28);
			for y in [-0.19, 0.41, 0.97, 2.25] {
				q.beam(p + Vec3::Y * y, end + Vec3::Y * y, if y < 0. { 0.19 } else { 0.098 }, BEAM);
			}
			for i in 0..=4 {
				let at = p.lerp(end, i as f32 / 4.);
				q.beam(
					at,
					at + Vec3::Y * 2.25,
					if i % 2 == 0 { 0.096 } else { 0.044 },
					if i % 2 == 0 { BEAM } else { COPPER },
				);
			}
		}
		let shade = if k.unit(891) < 0.5 { 0x345352 } else { 0x713e32 };
		q.arc_sail(v(0., 2.47, 0.), v(0., 2.47 + delta.y, len), 2.14, 0.19, glaze(shade));
		let mid = v(0., delta.y * 0.5 - 0.277, len * 0.5);
		q.block(mid, v(1.29, 0.082, 0.23), BEAM);
		q.block(mid - Vec3::Y * 0.054, v(1.22, 0.031, 0.15), AMBER);
		q.light(mid - Vec3::Y * 0.14, 0xffbf78, 170., 3.);
	});
}

pub(super) fn views(q: &mut Quarter, plan: &HollowPlan) -> Option<()> {
	let hero = plan.rooms().max_by_key(|&id| {
		let h = plan.home(id);
		(h.raised, h.alley.is_some(), h.court > 0., h.bridge.is_some(), (100. * h.court) as usize)
	})?;
	let h = plan.home(hero);
	let first = if h.raised { EAVES } else { 0.034 };
	let shop = h.world(0., 1.654, -h.b + 0.50);
	q.view("hollow-shop", shop, h.world(-h.a + 0.55, 1.35, 0.67), 1.42);
	q.view(
		"hollow-stair",
		h.world(h.a - 0.595, 1.654, -h.b + 0.50),
		h.world(h.a - 0.595, 2.45, h.b),
		1.43,
	);
	let home = h.world(-0.67, first + 1.62, -h.b + 0.49);
	q.view("hollow-home", home, h.world(-1.11, first + 1.08, h.b - 0.38), 1.46);
	q.view("work-aisle", h.world(-0.67, 1.654, h.b - 0.6), h.world(0., 1.42, -h.b), 1.49);
	q.view("ridge-door", h.world(0., 1.62, -h.b - 1.91), h.world(0., 2.07, 0.), 1.45);
	if h.court > 0. {
		q.view("garden", h.world(-0.67, first + 1.62, h.b - 0.72), h.yard() + Vec3::Y * 1.12, 1.4);
		q.view("return", h.yard() + Vec3::Y * 1.62, h.world(-1.05, first + 1.04, -h.b), 1.33);
	}
	if let Some(exit) = h.alley {
		let end = match exit {
			Exit::Street(p) => p,
			Exit::Court(id) => plan.home(id).outlet(),
		};
		q.view("garden-lane", h.outlet() + Vec3::Y * 1.62, end + Vec3::Y * 0.95, 1.24);
	}
	if let Some(g) = plan.homes.iter().find(|g| g.bridge.is_some()) {
		let other = plan.home(g.bridge?);
		q.view(
			"ridge-span",
			g.world(0., EAVES + 1.62, -g.b + 0.42),
			other.world(0., EAVES + 1.25, 0.),
			1.3,
		);
		q.view(
			"bridge-lane",
			g.front().midpoint(other.front()) - g.axis().cross(Vec3::Y) * 3.3 - Vec3::Y * 1.24,
			g.front().midpoint(other.front()) + Vec3::Y * 0.54,
			1.44,
		);
	}
	if let Some(id) = plan.rooms().find(|&id| plan.trade(id) == 2) {
		let g = plan.home(id);
		q.view("potter", g.world(0., 1.62, -g.b - 0.87), g.world(-0.56, 1.25, 0.), 1.25);
	}
	if let Some(id) = plan.rooms().find(|&id| roof(plan.home(id), plan.hash(id)) == Roof::Terrace) {
		let g = plan.home(id);
		let top = EAVES + g.lofts(plan.hash(id)).1;
		q.view(
			"roof-stair",
			g.world(g.a - 0.595, EAVES + 1.62, -g.b + 0.495),
			g.world(g.a - 0.595, EAVES + 2.45, g.b),
			1.39,
		);
		q.view(
			"roof-seat",
			g.world(-0.67, top + 1.62, -g.b + 0.495),
			g.world(-g.a + 0.77, top + 0.97, g.b),
			1.44,
		);
		q.view("roof-line", g.world(-6., top + 2.75, -8.), g.world(0., top - 0.42, 0.), 1.21);
	}
	if let Some(id) = plan.rooms().find(|&id| {
		let h = plan.home(id);
		h.raised && h.bridge.is_none() && plan.hash(id).unit(847) < 0.55
	}) {
		let g = plan.home(id);
		q.view("port", g.world(-0.78, 1.74, -g.b - 3.38), g.world(0., 3.77, -g.b), 1.31);
		q.view(
			"port-in",
			g.world(-0.74, EAVES + 1.62, 0.56),
			g.world(-0.53, EAVES + 1.19, -g.b),
			1.16,
		);
	}
	q.view("east", v(-25., 16., -31.), v(0., 3., 3.), 1.05);
	Some(())
}
