//! A through shop, an open rain court and a stair on the dry side.
//! The stair and the two public doors remain when the room page unloads.
use super::*;

const SILL: u32 = basalt(0x424149);
const WOOD: u32 = wood(0x703d30);
const PALE: u32 = Finish::Cast.tint(0xe4bd88);
const STEP: f32 = 0.30;
const COUNT: u32 = 20;
fn hand(h: SeededHash) -> f32 {
	if h.unit(13) < 0.5 {
		-1.
	} else {
		1.
	}
}

pub(super) fn rail(q: &mut Quarter, p: Vec3, length: f32) {
	q.block(p + Vec3::Y * 0.43, v(0.16, 0.86, length), JADE);
	q.block(p + Vec3::Y * 0.91, v(0.21, 0.1, length), GOLD);
}

pub(super) fn shell(q: &mut Quarter, plan: &OrraPlan, id: u8) {
	let h = plan.hash(id);
	let bank = plan.bank(id / 15);
	let lot = id % 15;
	let front = lot >= 6 && bank.bridges.contains(&(lot - 6));
	let back = bank.bridges.contains(&lot);
	let s = hand(h);
	let lip = [JADE, Finish::Enamel.tint(0x8f4136), INK, Finish::Enamel.tint(0x33526d)]
		[(h.unit(5) * 3.99) as usize];
	let wall = [CLAY, PALE, LIME, Finish::Cast.tint(0xb96b4d)][(h.unit(4) * 3.99) as usize];
	let roof = 7.16 + h.unit(6).powi(2) * 2.92;
	let dye = Finish::Sailcloth.tint(DYES[(h.unit(3) * 4.99) as usize]);
	// Three walls around the open shaft. The outer jambs carry
	// the gallery, leaving a continuous path below it.
	for side in [-1., 1.] {
		q.block(v(side * 3.88, roof * 0.5, 0.), v(0.39, roof, 13.6), wall);
		q.batter(v(side * 3.59, 1.74, -7.98), v(0.66, 3.48, 0.97), 0.59, SILL);
		q.block(v(side * 3.59, 0.44, -8.), v(0.76, 0.88, 1.11), lip);
		q.block(v(side * 3.59, (RISE + roof) * 0.5, -8.), v(0.27, roof - RISE, 0.37), GOLD);
		// Split lintels face one another through the house.
		for z in [-6.55, 6.55] {
			q.block(v(side * 2.51, 1.72, z), v(2.72, 3.44, 0.37), wall);
			q.block(
				v(side * 3.24, RISE + (roof - RISE) * 0.5, z),
				v(1.37, roof - RISE, 0.39),
				wall,
			);
			q.block(v(side * 1.83, RISE + 0.47, z), v(1.49, 0.94, 0.25), lip);
			q.block(v(side * 2.52, RISE + 1.52, z), v(0.115, 3., 0.26), WOOD);
		}
	}
	for z in [-6.55, 6.55] {
		q.block(v(0., 3.06, z), v(2.32, 0.7, 0.42), INK);
		q.block(v(0., roof - 0.25, z), v(5.27, 0.52, 0.46), wall);
	}
	if !back {
		q.block(v(0., RISE + 0.47, 6.55), v(2.28, 0.94, 0.27), lip);
	}
	q.arc(v(0., 2.08, -8.), v(3.64, 1.39, 0.73), Quat::IDENTITY, 180, 84, lip);
	q.arc(v(0., 2.08, -8.38), v(3.66, 1.42, 0.07), Quat::IDENTITY, 180, 94, GOLD);
	// Cut the full stair run and the rain court out of the slab.
	let floor = |q: &mut Quarter, x: f32, z: f32, w: f32, d: f32| {
		q.block(v(s * x, RISE - 0.13, z), v(w, 0.26, d), flagstone(0xc2956e))
	};
	floor(q, 0., -4.4, 7.79, 4.8);
	floor(q, 0., 5.4, 7.79, 2.8);
	floor(q, -0.44, 1., 2.92, 6.);
	floor(q, 2.45, -1.25, 2.9, 1.5);
	floor(q, 2.45, 3.3, 2.9, 1.4);
	q.block(v(0., RISE - 0.15, -7.57), v(PITCH, 0.3, 1.94), lip);
	let mut panel = |x, width| {
		q.block(v(x, RISE + 0.44, -8.43), v(width, 0.88, 0.19), tessera(0x25635d));
		q.block(v(x, RISE + 0.93, -8.43), v(width, 0.119, 0.27), GOLD);
	};
	if front {
		for x in [-2.6, 2.6] {
			panel(x, 3.);
		}
	} else {
		panel(0., PITCH);
	}
	for j in 0..COUNT {
		let top = (j + 1) as f32 * RISE / COUNT as f32;
		q.block(
			v(-s * 2.85, top * 0.5, 4. - (j as f32 + 0.5) * STEP),
			v(1.9, top, STEP),
			flagstone(0xb78663),
		);
	}
	q.beam(v(-s * 1.99, 0.94, 4.), v(-s * 1.99, RISE + 0.94, -2.), 0.11, GOLD);
	for (z, y) in [(4., 0.), (-2., RISE)] {
		q.block(v(-1.99 * s, y + 0.47, z), v(0.12, 0.94, 0.12), INK);
	}
	rail(q, v(-s * 1.94, RISE, 1.), 6.);
	rail(q, v(s, RISE, 1.05), 3.1);
	for z in [-0.55, 2.65] {
		q.block(v(s * 2.43, RISE + 0.45, z), v(2.87, 0.9, 0.145), wall);
	}
	let pool = v(s * 2.36, 0., 1.05);
	q.batter(pool + Vec3::Y * 0.21, v(2.42, 0.42, 2.64), 0.91, JADE);
	q.block(pool + Vec3::Y * 0.44, v(2.03, 0.07, 2.28), WATER);
	q.instance(
		Form::Ware(Ware::Storage),
		pool + v(s * 0.7, 0.44, 0.71),
		v(0.43, 1.01, 0.43),
		Quat::IDENTITY,
		GOLD,
	);
	// The long and short hoods face opposite streets. A flat bridge
	// roof keeps the stairs dry without closing over the courtyard.
	q.block(v(-s * 1.51, roof - 0.1, 1.05), v(5.02, 0.23, 3.24), lip);
	for (z, yaw, depth, high) in
		[(-4.29, 0., 3.81, 2.95 + 2.16 * h.unit(12)), (4.78, PI, 2.19, 2.18 + h.unit(11))]
	{
		let origin = v(0., roof, z);
		for (skin, tint) in
			[(RainSkin::Vault, lip), (RainSkin::Edge, GOLD), (RainSkin::Lining, PALE)]
		{
			q.instance(
				Form::Rain(skin),
				origin,
				v(4.07, high, depth),
				Quat::from_rotation_y(yaw),
				tint,
			);
		}
	}
	// Leave occasional open bays for light on the upper landing.
	if id % 4 != 0 {
		let a = v(-3.56, roof - 0.12, -8.);
		let b = v(3.56, roof - 0.12, -8.);
		q.arc_sail(a, b, 1.28, 0.4 + 0.81 * h.unit(7), dye);
		q.beam(a, b, 0.069, INK);
	}
	// A door is readable from across the water even without a room page.
	let trade = (plan.0 % 4 + id as u32) % 4;
	let stamp = lip_color(trade);
	// Exposed roof straps have a finer scale than the broad ceramic sheets.
	for strap in [RainSkin::Strap, RainSkin::Collar] {
		q.instance(
			Form::Rain(strap),
			v(0., roof, -4.29),
			v(4.07, 2.95 + 2.16 * h.unit(12), 3.81),
			Quat::IDENTITY,
			INK,
		);
	}
	let stall = v(-2.38 * s, 0., -7.38);
	q.batter(stall + Vec3::Y * 0.45, v(1.84, 0.9, 0.86), 0.84, stamp);
	q.block(stall + Vec3::Y * 0.94, v(2.01, 0.09, 1.01), WOOD);
	for j in [-1., 1.] {
		q.instance(
			Form::Ware(if trade == 1 { Ware::Dish } else { Ware::Storage }),
			stall + v(0.42 * j, 1., 0.),
			v(0.38, 0.48 + 0.12 * j, 0.38),
			Quat::IDENTITY,
			if j < 0. { glaze(0x69a899) } else { CLAY },
		);
	}
	let bracket = v(-s * 2.62, 2.61, -8.1);
	q.beam(bracket, bracket + v(-s * 1., 0., 0.), 0.085, GOLD);
	q.torus(bracket - Vec3::Y * 0.37, 0.36, 0.04, Quat::from_rotation_x(FRAC_PI_2), GOLD);
	q.ball(bracket - Vec3::Y * 0.37, v(0.22, 0.27, 0.08), stamp);
	for (facing, z) in [(-1., -6.81), (1., 6.81)] {
		for side in [-1., 1.] {
			q.block(v(side * 2.49, 0.36, z), v(2.68, 0.72, 0.18), SILL);
			q.block(v(side * 1.24, 1.42, z), v(0.18, 2.84, 0.24), GOLD);
		}
		q.block(v(0., 2.76, z), v(2.76, 0.21, 0.32), stamp);
		let window = v(2.48 * s, 1.78, z + facing * 0.07);
		q.arc(window, v(0.93, 1., 0.23), Quat::IDENTITY, 302, 81, stamp);
		q.ball(window, v(0.77, 0.88, 0.058), Finish::Window.tint(0x325461));
		q.block(window + v(0., -0.86, facing * 0.1), v(2.19, 0.21, 0.53), PALE);
	}
	// A rain head on the blind wall of each open court.
	if lot == 0 || lot == 6 || lot == bank.branch || lot == 6 + bank.branch || lot == 5 || lot == 14
	{
		let side = if lot == 5 || lot == 14 { -bank.sign } else { bank.sign };
		let anchor = v(4.14 * side, roof * 0.5, 0.);
		q.batter(anchor, v(0.61, roof, 1.52), 0.71, INK);
		q.block(anchor + v(0.34 * side, 0., 0.), v(0.12, roof, 0.18), GOLD);
		q.cone(anchor.with_y(roof), 0.55, 1.46, 1.4, JADE);
		q.torus(anchor.with_y(roof + 0.67), 1.46, 0.085, Quat::IDENTITY, GOLD);
		for z in [-4.4, 4.4] {
			q.block(anchor + Vec3::Z * z, v(0.39, roof, 0.58), lip);
		}
	}
	if id == ((4 - plan.0 % 4) % 4) as u8 {
		q.view("orra-counter", v(0., 1.68, -2.12), v(-s * 2.49, 1.18, -4.6), 1.18);
	}
	if id == 1 {
		let bed = if h.unit(15) > 0.5 { s } else { -s };
		q.view(
			"orra-rest",
			v(-bed * 1.27, RISE + 1.49, 4.82),
			v(bed * 2.62, RISE + 1.02, 5.29),
			1.19,
		);
		q.view("orra-shop", v(0., 1.71, -6.09), v(s * 1.81, 1.36, -3.22), 1.32);
		q.view("orra-gallery", v(-2.85, RISE + 1.55, -7.42), v(9., RISE + 1.69, -7.25), 1.18);
		q.view("orra-home", v(-s * 2.81, RISE + 1.56, -3.71), v(s * 1.1, RISE + 1.19, -6.22), 1.23);
		q.view("orra-court", v(0., 1.65, -4.01), v(1.33 * s, 2.35, 1.4), 1.24);
	}
}

pub(super) fn fit(q: &mut Quarter, plan: &OrraPlan, id: OrraRoom) {
	let h = plan.hash(id.house);
	let s = hand(h);
	let trade = (plan.0 % 4 + id.house as u32) % 4;
	let color = Finish::Brocade.tint(DYES[(h.unit(16) * 4.99) as usize]);
	let lamp = v(0., 2.64, -3.4);
	q.group(Detail::Fittings, |q| {
		// Brass tracks and woven screens mark the trade on the street.
		let x = s * 3.64;
		let panel = v(x, 1.72, -4.31);
		q.block(panel, v(0.12, 2.77, 3.28), WOOD);
		q.block(panel - v(s * 0.085, 0., 0.), v(0.07, 2.49, 3.12), color);
		for j in [-1., 1.] {
			q.block(panel + v(-s * 0.12, j * 1.14, 0.), v(0.055, 0.059, 3.13), GOLD);
			q.block(v(0.84 * j, 0.029, -3.91), v(0.056, 0.017, 4.84), cloth(0xe3b77d));
		}
		for j in -2..=2 {
			q.rot(
				panel + v(-s * 0.14, 0.56, 0.58 * j as f32),
				v(0.05, 0.31, 0.31),
				Quat::from_rotation_x(PI / 4.),
				GOLD,
			);
		}
		if !id.upper {
			let p = v(2.39 * s, 1.32, 1.11);
			q.torus(p, 0.84, 0.078, Quat::from_rotation_z(FRAC_PI_2), JADE);
			q.beam(p - Vec3::Y * 0.87, p + Vec3::Y * 1.78, 0.065, GOLD);
			for j in [-1., 1.] {
				let edge = p + Vec3::Z * 0.88 * j;
				q.beam(edge - Vec3::Y * 0.92, edge + Vec3::Y * 1.94, 0.12, INK);
			}
			q.block(v(2.58 * s, 1.34, 4.58), v(1.6, 0.13, 2.42), WOOD);
			for j in [-1., 0., 1.] {
				q.instance(
					Form::Ware(Ware::Flask),
					v(2.58 * s, 1.43, 4.58 + 0.63 * j),
					v(0.29, 0.69, 0.29),
					Quat::IDENTITY,
					glaze(0x6d9781),
				);
			}
		}
	});
	q.group(Detail::Hall, |q| {
		q.beam(lamp, lamp + Vec3::Y * if id.upper { 2.3 } else { 0.75 }, 0.05, GOLD);
		q.ball(lamp, v(0.19, 0.37, 0.19), glow(0xffcb77));
		q.torus(lamp, 0.25, 0.036, Quat::IDENTITY, GOLD);
		q.block(v(0., 0.012, -3.91), v(1.88, 0.024, 4.96), color);
	});
	q.light(lamp, 0xffbd75, 780., 4.8);
	if id.upper {
		// A screened sleeping bay behind the court, with the dining
		// table in the light from the street.
		let bed = if h.unit(15) > 0.5 { s } else { -s };
		q.group(Detail::Workroom, |q| {
			q.block(v(bed * 2.4, 0.22, 5.28), v(2., 0.44, 2.29), WOOD);
			q.instance(
				Form::Palm(PalmSkin::Cushion),
				v(bed * 2.4, 0.6, 5.28),
				v(2., 0.31, 2.29),
				Quat::IDENTITY,
				color,
			);
			q.block(v(bed * 2.4, 0.79, 6.), v(1.46, 0.17, 0.48), cloth(0xf1d597));
			q.block(v(-bed * 2.82, 0.59, 5.46), v(1.32, 1.18, 1.72), WOOD);
			q.arc_sail(v(bed * 1.09, 2.77, 4.03), v(bed * 3.73, 2.77, 4.03), 0.32, 1.37, color);
			q.section(v(s * 2.34, 0., -4.46), FRAC_PI_2, |q| {
				furniture::table(q);
				if trade % 2 == 0 {
					furniture::meal(q)
				} else {
					furniture::scrolls(q)
				}
			});
			q.block(v(1.19 * s, 0.22, -4.39), v(0.46, 0.44, 2.12), lip_color(trade));
			q.block(v(-2.61 * s, 0.45, -5.78), v(1.64, 0.9, 0.67), WOOD);
		});
	} else {
		q.group(Detail::Workroom, |q| {
			q.section(v(2.47 * s, 0., -4.16), s * FRAC_PI_2, |q| {
				furniture::table(q);
				match trade {
					0 => furniture::scrolls(q),
					1 => furniture::meal(q),
					_ => {
						for i in -1..=1 {
							q.instance(
								Form::Ware(if trade == 2 { Ware::Flask } else { Ware::Dish }),
								v(i as f32 * 1.08, 0.94, 0.),
								v(0.4, if trade == 2 { 0.73 } else { 0.27 }, 0.4),
								Quat::IDENTITY,
								lip_color(trade),
							);
						}
					}
				}
			});
			q.block(v(-2.46 * s, 0.49, -4.57), v(1.24, 0.98, 2.57), WOOD);
			q.block(v(2.58 * s, 0.66, 4.58), v(1.44, 1.32, 2.29), lip_color(trade));
		});
		q.group(Detail::Fittings, |q| {
			let a = v(-2.49 * s, 1.04, -4.6);
			if trade == 0 {
				// Folded lengths of cloth with the selvedges facing the aisle.
				for (j, dye) in [color, cloth(0xd2ab78), color].into_iter().enumerate() {
					let fold = a + v(s * 0.04 * j as f32, 0.16 * j as f32 + 0.02, -0.41);
					q.block(fold, v(0.95, 0.16, 1.42), dye);
					q.block(fold - Vec3::X * s * 0.48, v(0.022, 0.031, 1.42), cloth(0xf7db9b));
				}
				q.instance(
					Form::Ware(Ware::Flask),
					a + Vec3::Z * 0.81,
					v(0.32, 0.74, 0.32),
					Quat::IDENTITY,
					JADE,
				);
			} else {
				for j in [-1., 0., 1.] {
					q.instance(
						Form::Ware(Ware::Storage),
						a + Vec3::Z * 0.75 * j,
						v(0.31, 0.69 + 0.18 * j, 0.31),
						Quat::IDENTITY,
						color,
					);
				}
			}
		});
	}
}
fn lip_color(trade: u32) -> u32 {
	[JADE, CLAY, glaze(0x628791), INK][trade as usize]
}
