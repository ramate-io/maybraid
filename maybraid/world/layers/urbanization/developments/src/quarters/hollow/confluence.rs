//! Fit the original mixed shopfronts from the inside out. The ground
//! floor and each roof keep their own datum. Only a full loft gets stairs.
use super::*;
use houses::{Style, EAVES};
const CLAY: u32 = 0xb36b41;
const STRAW: u32 = 0xe0ba79;
const CREAM: u32 = 0xead7ad;
const PINE: u32 = wood(0x67452f);
const POT: u32 = glaze(0x50847c);
const IVORY: u32 = glaze(0xe9dbbe);
const COPPER: u32 = brass(0xad6c38);

pub(super) fn build(q: &mut Quarter, h: Home, style: Style, k: SeededHash, trade: u32) {
	let wall = style.wall(k, trade);
	houses::build_lofts(q, k, h.a * 2., h.b * 2., trade, style, true, h.lofts(k));
	finish(q, h, style, k, trade, wall);
}

/// Party-wall rows share stair flights, rear openings and interior floors
/// with the detached houses. The street facade is supplied by the caller.
pub(super) fn finish(q: &mut Quarter, h: Home, style: Style, k: SeededHash, trade: u32, wall: u32) {
	let (a, b, s) = (h.a, h.b, h.side);
	let (n, rise) = h.lofts(k);
	let facing = Finish::WornLime.tint(wall);
	q.group(Detail::Facade, |q| {
		shop::frontage(q, k, b * 2., trade);
	});
	// A low threshold keeps the original work aisle open to a yard.
	let gap = if h.court > 0. { 0.63 } else { 0. };
	for end in [-1., 1.] {
		let edge = -0.67 * s + end * gap;
		q.block(
			v((edge + end * a) * 0.5, 1.16, b - 0.05),
			v((end * a - edge).abs(), 2.32, 0.10),
			wall,
		);
	}
	// Meet the loft even where the stair opening exposes the rear wall.
	let lintel = EAVES - 2.32;
	q.block(v(0., EAVES - lintel * 0.5, b - 0.05), v(2. * a, lintel, 0.1), wall);
	if h.court > 0. {
		house::court(q, h, PINE);
		q.block(v(-0.67 * s, 2.3, b - 0.08), v(1.57, 0.14, 0.23), DARK);
	}
	let roof = EAVES + rise * n as f32;
	q.block(v(0., roof - 0.086, 0.), v(2. * a, 0.172, 2. * b), wood(0x916243));
	for j in 0..n {
		let y = EAVES + j as f32 * rise;
		let base = if j == 0 { 0. } else { y - rise };
		q.section(Vec3::Y * base, 0., |q| {
			if h.loft_count.is_some() {
				stairs::Plan::for_home(h, k).build(q, h, y - base, j == 0, j + 1 == n);
			} else {
				house::stair(q, h, y - base, j + 1 == n);
			}
		});
		// The original shutters face the street. A real opening onto the
		// back court brings light to the desk or sleeping platform.
		let x = -s * a * 0.47;
		let width = (a * 0.61).min(1.67);
		let sill = 0.75;
		let head = (rise - 0.44).min(2.03);
		for side in [-1., 1.] {
			q.block(v(side * (a - 0.057), y + rise * 0.5, 0.), v(0.114, rise, b * 2.), facing);
			let edge = x + side * width * 0.5;
			q.block(
				v((edge + side * a) * 0.5, y + rise * 0.5, b - 0.05),
				v((side * a - edge).abs(), rise, 0.1),
				wall,
			);
		}
		q.block(v(0., y + rise * 0.5, -b + 0.04), v(a * 2., rise, 0.08), facing);
		q.block(v(x, y + sill * 0.5, b - 0.05), v(width, sill, 0.1), wall);
		q.block(v(x, y + (head + rise) * 0.5, b - 0.05), v(width, rise - head, 0.1), wall);
		q.block(v(x, y + sill, b - 0.075), v(width + 0.19, 0.09, 0.36), PINE);
		q.block(v(x, y + head, b), v(width + 0.31, 0.12, 0.36), PINE);
		for i in -2..=2 {
			if style == Style::Rain && i == 0 {
				continue;
			}
			q.block(
				v(x + i as f32 * width / 5., y + (sill + head) * 0.5, b),
				v(0.043, head - sill, 0.062),
				if style == Style::Canal { COPPER } else { DARK },
			);
		}
		if style == Style::Rain && j == 0 {
			// The raised mud curb returns from the parapet to the outer wall.
			q.batter(v(0., roof - 0.024, 0.), v(a * 2. + 0.09, 0.21, b * 2. + 0.09), 0.94, CLAY);
		}
	}
	if style == Style::Rain {
		// A clay rain chain threads through a row of salvaged cup bases
		// and drains into the jar at the foot of the tall pier.
		let hand = if k.unit(424) < 0.5 { -1. } else { 1. };
		let jar = v(hand * (a - 0.36), 0.84, -b - 0.32);
		let spout = jar.with_y(EAVES + 1.33 + 3.42 * k.unit(448) + 0.17);
		q.beam(spout + v(0., 0.07, 0.70), spout, 0.113, PINE);
		q.beam(jar, spout, 0.025, COPPER);
		q.group(Detail::Facade, |q| {
			for i in 1..=8 {
				let foot = jar.lerp(spout, i as f32 / 9.);
				q.cone(
					foot,
					0.033,
					if i % 3 == 0 { 0.119 } else { 0.081 },
					0.122,
					if i % 3 == 0 { POT } else { glaze(0x97442d) },
				);
				q.torus(
					foot + Vec3::Y * 0.058,
					if i % 3 == 0 { 0.119 } else { 0.081 },
					0.012,
					Quat::IDENTITY,
					COPPER,
				);
			}
			// Three hand-painted strokes mark the last high water.
			for j in 0..3 {
				q.block(
					v(-hand * (a - 0.36), 0.48 + 0.096 * j as f32, -b - 0.176),
					v(0.41 - 0.084 * j as f32, 0.046, 0.036),
					[0x28635e, CREAM, 0x28635e][j],
				);
			}
		});
	}
}

// Narrow return counter on the wall opposite the stair. The older
// equipment lives on this bench, turned to face the aisle.
pub(super) fn fit(q: &mut Quarter, h: Home, style: Style, k: SeededHash, trade: u32) {
	shop_floor(q, h, k, trade);
	living_floor(q, h, style, k, trade);
}

fn dye(trade: u32) -> u32 {
	[0x366053, 0xa4492d, 0x384967, 0x743e43][trade as usize]
}

pub(super) fn shop_floor(q: &mut Quarter, h: Home, k: SeededHash, trade: u32) {
	let (a, b, s) = (h.a, h.b, h.side);
	let n = h.lofts(k).0;
	let dye = dye(trade);
	let length = (b * 2. - 1.24).min(3.6);
	let edge = -s * (a - 0.51);
	q.group(Detail::Hall, |q| {
		q.section(v(edge, 0.034, 0.), -s * FRAC_PI_2, |q| {
			q.block(v(0., 0.406, 0.), v(length, 0.812, 0.62), PINE);
			for i in -1..=1 {
				let p = v(i as f32 * length / 3., 0.448, -0.322);
				q.block(p, v(length / 3. - 0.042, 0.57, 0.04), lacquer(dye));
				q.torus(
					p + v(0., 0.15, -0.044),
					0.054,
					0.011,
					Quat::from_rotation_x(FRAC_PI_2),
					COPPER,
				);
			}
			q.block(v(0., 0.85, 0.), v(length + 0.07, 0.085, 0.721), WOOD);
			q.block(v(0., 1.55, 0.322), v(length, 1.32, 0.081), wood(0x765137));
			for j in [-1., 1.] {
				q.block(v(j * length * 0.5, 1.54, 0.091), v(0.064, 1.31, 0.54), DARK);
			}
			q.block(v(0., 2.23, 0.09), v(length + 0.18, 0.113, 0.58), DARK);
			q.block(v(0., 2.16, 0.014), v(length - 0.16, 0.034, 0.084), glow(0xffca86));
			q.section(Vec3::Y * 0.894, 0., |q| match trade {
				0 => shop::coffee(q, length, k),
				1 => shop::oven(q, length, k),
				2 => shop::kiln(q, length, k),
				_ => {
					shop::dispensary(q, length, k);
					// A small pestle and a row of sprigs drying upside down.
					q.cone(v(0., 0.104, -0.13), 0.106, 0.183, 0.208, IVORY);
					q.torus(v(0., 0.21, -0.13), 0.177, 0.016, Quat::IDENTITY, POT);
					q.beam(v(0., 0.187, -0.13), v(0.21, 0.43, -0.15), 0.049, WOOD);
					for i in -2..=2 {
						let knot = v(0.245 * i as f32, 1.18, -0.18);
						q.beam(knot, knot + Vec3::Y * 0.14, 0.019, wood(0xaa8358));
						for j in -1..=1 {
							let tilt = Quat::from_rotation_z(PI + j as f32 * 0.36);
							let len = 0.19 + k.unit((23 + 3 * i + j) as u32) * 0.12;
							q.blade(
								knot + tilt * Vec3::Y * len * 0.45,
								v(0.061, len, 0.068),
								tilt,
								matte([0x698352, 0xa9a35b, 0x657a54][(1 + j) as usize]),
							);
						}
						q.torus(knot, 0.04, 0.012, Quat::IDENTITY, COPPER);
					}
				}
			});
		});
		// The reverse side of the stair partition is the shop's sample rail.
		if n > 0 && stairs::Plan::for_home(h, k) != stairs::Plan::Corner {
			let opening = if h.loft_count.is_some() { stairs::WIDTH } else { 2.06 };
			let rail = (a - opening - 0.065) * s;
			q.section(v(rail, 1.97, 0.24), s * FRAC_PI_2, |q| {
				q.block(Vec3::ZERO, v(2.17, 0.068, 0.077), PINE);
				for i in -1..=1 {
					let length = 0.64 + k.unit((i + 22) as u32) * 0.46;
					let p = Vec3::X * i as f32 * 0.45;
					let color = if i == 0 {
						dye
					} else {
						[0xcc803c, 0x536c65, 0xbb7848, 0x88a273][trade as usize]
					};
					q.block(p - Vec3::Y * length * 0.5, v(0.39, length, 0.028), cloth(color));
					for j in [0.04, 0.112] {
						q.block(
							p + v(0., j - length, -0.018),
							v(0.389, 0.029, 0.014),
							cloth(CREAM),
						);
					}
					q.rot(
						p + v(0., -0.31, -0.021),
						v(0.144, 0.144, 0.012),
						Quat::from_rotation_z(PI * 0.25),
						cloth(STRAW),
					);
				}
			});
		}
		let aisle = if n > 0 { -0.67 * s } else { 0. };
		mat(q, v(aisle, 0.044, 0.), dye);
		// The family of single-storey shops has room for customers.
		if n == 0 {
			let p = v(-edge, 0.034, 0.12);
			q.block(p + Vec3::Y * 0.207, v(0.72, 0.414, 2.28), PINE);
			q.block(p + Vec3::Y * 0.454, v(0.68, 0.08, 2.21), cloth(dye));
			q.block(p + Vec3::Y * 0.534, v(0.84, 0.08, 0.65), WOOD);
			shop::stock(q, p + Vec3::Y * 0.574, 0, k);
		}
		if h.court >= 3. && !h.raised {
			let p = v(-0.67 * s + 0.77, 0., b + 1.);
			q.block(p + Vec3::Y * 0.37, v(0.53, 0.74, 1.74), PINE);
			for i in -1..=1 {
				q.section(p + v(0., 0.74, i as f32 * 0.54), FRAC_PI_2, |q| {
					shop::stock(q, Vec3::ZERO, trade, k)
				});
			}
		}
	});
}

pub(super) fn living_floor(q: &mut Quarter, h: Home, style: Style, k: SeededHash, trade: u32) {
	let (n, rise) = h.lofts(k);
	if n == 0 {
		return;
	}
	let dye = dye(trade);
	q.group(Detail::Hall, |q| {
		for j in 0..n {
			let y = EAVES + j as f32 * rise;
			q.section(Vec3::Y * y, 0., |q| loft(q, h, style, k, trade, dye, rise, j + 1 == n));
		}
	});
}

fn mat(q: &mut Quarter, p: Vec3, dye: u32) {
	q.block(p, v(1.13, 0.018, 1.86), cloth(dye));
	for hand in [-1., 1.] {
		for t in [0.72, 0.82] {
			q.block(p + v(0., 0.011, t * hand), v(1.1, 0.005, 0.033), matte(STRAW));
		}
		for j in -2..=2 {
			q.rot(
				p + v(j as f32 * 0.18, 0.012, hand * 0.55),
				v(0.103, 0.006, 0.103),
				Quat::from_rotation_y(PI * 0.25),
				cloth(CREAM),
			);
		}
	}
}

fn loft(
	q: &mut Quarter,
	h: Home,
	style: Style,
	k: SeededHash,
	trade: u32,
	dye: u32,
	rise: f32,
	top: bool,
) {
	let (a, b, s) = (h.a, h.b, h.side);
	let x = -s * (a - 0.58);
	let plan = stairs::Plan::for_home(h, k);
	let corner = plan == stairs::Plan::Corner;
	// A corner stair owns the rear wall. Keep the exit and the route
	// past the packing shelf clear, and move the desk against the rail.
	let end = if corner { s * (a - stairs::EDGE - 1.1) } else { -s * a * 0.47 };
	let z = b - 0.398 - if corner { stairs::LANDING } else { 0. };
	let through = h.raised && h.court > 0.;
	let across = !corner && top && !through && k.unit(820) > 0.48;
	mat(q, v(-0.691 * s, 0.01, -0.21), if top { dye } else { 0x735046 });
	if top {
		let bed = if across { v(-1.03 * s, 0., b - 0.58) } else { v(x, 0., -0.12) };
		q.section(bed, if across { FRAC_PI_2 } else { 0. }, |q| {
			q.batter(
				v(0., 0.17, 0.),
				v(0.85, 0.34, 1.97),
				0.93,
				if style == Style::Rain { CLAY } else { PINE },
			);
			q.block(v(0., 0.395, 0.), v(0.84, 0.11, 1.94), cloth(CREAM));
			q.ball(v(0., 0.488, -0.64), v(0.36, 0.118, 0.238), cloth(0xefe2bc));
			q.block(v(0., 0.481, 0.36), v(0.86, 0.082, 1.23), Finish::Brocade.tint(dye));
			for j in 0..3 {
				q.block(
					v(0., 0.491, 0.52 + j as f32 * 0.105),
					v(0.858, 0.078, 0.035),
					cloth(STRAW),
				);
			}
		});
	}
	if !across && !through {
		q.block(v(end, 0.297, z), v(1.65, 0.594, 0.48), PINE);
		q.block(v(end, 0.63, z), v(1.72, 0.07, 0.55), WOOD);
		shop::stock(q, v(end, 0.666, z), if top { 0 } else { trade }, k);
		q.cone(v(end + 0.573, 0.788, z), 0.073, 0.12, 0.244, POT);
		for j in -2..=2 {
			let p = v(end + 0.573, 0.894, z);
			q.beam(
				p,
				p + v(0.087 * j as f32, 0.21 + k.unit((j + 17) as u32) * 0.29, 0.),
				0.015,
				wood(0xb88b5a),
			);
		}
	}
	if !top || across {
		// A packing shelf on intermediate levels, a footlocker in a bedroom.
		let y = if top { 0.49 } else { 0.76 };
		let center = v(x, 0., -0.27);
		q.block(center + Vec3::Y * (y * 0.5), v(0.68, y, 1.71), PINE);
		q.block(center + Vec3::Y * y, v(0.744, 0.064, 1.77), wood(0xa06f47));
		for i in [-1., 1.] {
			q.block(center + v(s * 0.34, y * 0.51, 0.56 * i), v(0.054, y, 0.094), COPPER);
			q.section(center + v(0., y + 0.033, 0.41 * i), -s * FRAC_PI_2, |q| {
				shop::stock(q, Vec3::ZERO, if top { 2 } else { trade }, k)
			});
		}
	}
	// A wall recess holds household vessels. At a rain house the water
	// measure is fired with the same green glaze as the drain cups.
	let plane = -s * (a - 0.166);
	q.section(v(plane, 1.13, 0.), -s * FRAC_PI_2, |q| {
		let color = if style == Style::Rain { 0x87452c } else { 0x834d37 };
		q.block(v(0., 0.25, 0.), v(1.24, 0.6, 0.10), color);
		q.arc(v(0., 0.55, 0.), v(0.62, 0.36, 0.105), Quat::IDENTITY, 180, 1, color);
		q.arc(v(0., 0.55, -0.07), v(0.676, 0.418, 0.114), Quat::IDENTITY, 180, 86, CREAM);
		for side in [-1., 1.] {
			q.block(v(0.646 * side, 0.279, -0.071), v(0.066, 0.56, 0.099), CREAM);
		}
		q.block(v(0., 0., -0.105), v(1.46, 0.088, 0.41), PINE);
		for i in -1..=1 {
			let p = v(i as f32 * 0.386, 0.045, -0.166);
			let y = if i == 0 { 0.31 } else { 0.18 };
			let tint = if i == 0 { POT } else { IVORY };
			q.cone(p + Vec3::Y * y * 0.5, 0.074, 0.13, y, tint);
			q.cone(p + Vec3::Y * (y + 0.046), 0.13, 0.055, 0.092, tint);
			q.torus(
				p + Vec3::Y * (y - 0.041),
				0.124,
				0.009,
				Quat::IDENTITY,
				if i == 0 { IVORY } else { POT },
			);
			q.torus(p + Vec3::Y * (y + 0.095), 0.057, 0.013, Quat::IDENTITY, COPPER);
		}
	});
	if !through {
		// Roll the household shade to a different height on each rear window.
		let width = (a * 0.61).min(1.67);
		let head = (rise - 0.44).min(2.03);
		let drop = 0.18 + k.unit(119) * 0.27;
		let roll = v(-s * a * 0.47, head - drop, b - 0.185);
		q.block(roll + Vec3::Y * drop * 0.5, v(width + 0.07, drop, 0.062), cloth(STRAW));
		q.rot(roll, v(width + 0.14, 0.119, 0.122), Quat::IDENTITY, cloth(0xd49e5d));
		for hand in [-1., 1.] {
			let p = roll + Vec3::X * hand * (width * 0.38);
			q.torus(p, 0.074, 0.016, Quat::from_rotation_z(FRAC_PI_2), DARK);
			q.beam(p - Vec3::Z * 0.069, p + v(0., drop + 0.04, -0.069), 0.023, DARK);
			if hand > 0. {
				q.beam(p, p - Vec3::Y * 0.19, 0.015, COPPER);
				q.ball(p - Vec3::Y * 0.20, Vec3::splat(0.04), POT);
			}
		}
	}
	// Exposed floor joists run short of the stairwell.
	let opening = if h.loft_count.is_some() { plan.width() } else { 2.06 };
	for j in -1..=1 {
		q.block(
			v(-s * opening * 0.5, rise - 0.223, j as f32 * 1.32),
			v(2. * a - opening - 0.03, 0.154, 0.162),
			PINE,
		);
	}
	let lamp = v(-s * (a - 0.59), rise.min(2.42) - 0.59, 0.97);
	q.beam(lamp, lamp.with_y(rise), 0.019, PINE);
	q.ball(lamp, v(0.142, 0.16, 0.142), glow(0xffcd83));
	for y in [-0.119, 0.119] {
		q.torus(lamp + Vec3::Y * y, 0.108, 0.018, Quat::IDENTITY, COPPER);
	}
}

pub(super) fn views(q: &mut Quarter, plan: &HollowPlan) -> Option<()> {
	let pick = |id: HollowRoom| {
		let h = plan.home(id);
		let (n, _) = h.lofts(plan.hash(id));
		(
			n > 0,
			h.style == Some(Style::Rain),
			h.alley.is_some(),
			h.court > 0.,
			n,
			(h.a * 100.) as u32,
		)
	};
	let hero = plan.rooms().max_by_key(|&id| pick(id))?;
	let h = plan.home(hero);
	let (n, rise) = h.lofts(plan.hash(hero));
	let shop = |g: Home| g.world(0., 1.654, -g.b + 0.5);
	let aim = |g: Home| g.world(-g.a + 0.35, 1.32, 0.4);
	q.view("hollow-shop", shop(h), aim(h), 1.41);
	let upper = if n == 0 { 0.034 } else { EAVES + (n - 1) as f32 * rise };
	q.view(
		"hollow-home",
		h.world(-0.67, upper + 1.62, -h.b + 0.49),
		h.world(-1.18, upper + 1., h.b - 0.52),
		1.5,
	);
	q.view(
		"hollow-stair",
		h.world(h.a - 0.595, 1.654, -h.b + 0.5),
		h.world(h.a - 0.595, 2.45, h.b),
		1.45,
	);
	q.view("work-aisle", h.world(-0.67, 1.654, h.b - 0.6), h.world(0., 1.3, -h.b), 1.51);
	q.view("clay-door", h.world(0., 1.62, -h.b - 1.87), h.world(0., 1.85, 0.), 1.39);
	let hand = if plan.hash(hero).unit(424) < 0.5 { -1. } else { 1. };
	let x = (h.a - 0.36) * h.side * hand;
	q.view("rain-house", h.world(x * 1.39, 1.68, -h.b - 2.89), h.world(x * 0.21, 3.13, -h.b), 1.48);
	q.view("rain-chain", h.world(x * 0.51, 1.58, -h.b - 1.85), h.world(x, 2.04, -h.b - 0.34), 1.3);
	// Photograph both finishes at the same distance from the near jamb.
	for (banded, name) in [(true, "canal-bands"), (false, "canal-brush")] {
		if let Some(id) = plan.rooms().find(|&id| {
			plan.home(id).style == Some(Style::Canal) && Style::banded(plan.hash(id)) == banded
		}) {
			let g = plan.home(id);
			q.view(
				name,
				g.world(g.a - 1.4, 1.39, -g.b - 1.44),
				g.world(g.a - 0.26, 1.24, -g.b - 0.12),
				1.26,
			);
		}
	}
	for (trade, name) in ["roaster", "bread", "potter", "herbs"].into_iter().enumerate() {
		if let Some(id) = plan
			.rooms()
			.filter(|&id| plan.trade(id) == trade as u32)
			.max_by_key(|&id| pick(id))
		{
			let g = plan.home(id);
			q.view(name, g.world(0., 1.62, -g.b - 0.87), g.world(-0.56, 1.25, 0.), 1.25);
			q.view(["brew", "oven", "wheel", "drawers"][trade], shop(g), aim(g), 1.32);
		}
	}
	if let Some(id) = plan.rooms().find(|&id| pick(id).4 == 2) {
		let g = plan.home(id);
		q.view(
			"packing",
			g.world(-0.67, EAVES + 1.62, -g.b + 0.49),
			g.world(-1.25, EAVES + 0.97, g.b - 0.6),
			1.53,
		);
	}
	if let Some(g) = plan
		.homes
		.iter()
		.max_by_key(|g| (g.court * 100.) as u32)
		.filter(|g| g.court > 0.)
	{
		q.view("back-step", g.world(-0.67, 1.654, g.b - 0.51), g.yard() + Vec3::Y * 1.31, 1.36);
	}
	Some(())
}
