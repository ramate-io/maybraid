//! The through hall. Enter from the low street, climb past occupied floors
//! and leave by an upper door onto the high street. An outdoor switchback
//! climbs the same rise beside it.
use super::*;
use crate::quarters::hall::{Hall, Partition, FACE};

const S: f32 = CROWN_STOREY;
/// Hall centre. The hall turns to face -Z, so its local (x, z) maps to
/// (HX - x, HZ - z). Its stair keeps one hand, so this block is not mirrored.
const HX: f32 = -8.;
const HZ: f32 = -5.;
const EXIT: f32 = -7.3;
pub(super) const FRONT: f32 = HX;
pub(super) const REAR: f32 = HX - EXIT;
const BACK: f32 = HZ + FACE;
const FORE: f32 = HZ - FACE;

fn wall(c: u32) -> u32 {
	ashlar(c)
}

pub(super) fn build(k: &mut Kit) {
	k.hand = 1.;
	let n = k.block.storeys().clamp(2, 3);
	let rise = f32::from(n) * S;
	let levels = n + 1 + u8::from(k.block.rank >= 2);
	let roof = f32::from(levels) * S;
	let at = |x: f32, y: f32, z: f32| v(HX - x, y, HZ - z);

	// Forecourt on the low street and the upper court behind the hall.
	k.terrace(vec2(-22., -22.), vec2(2., FORE), 0.);
	k.terrace(vec2(-22., FORE), vec2(2., BACK), 0.);
	k.terrace(vec2(-22., BACK), vec2(2., 22.), rise);

	let mut path = vec![v(HX, 0., -22.), at(0., 0., 4.), at(0., 0., 0.3)];
	for i in 0..n {
		let y = f32::from(i) * S;
		path.extend([
			at(-4.8, y, 0.3),
			at(-4.8, y, -2.4),
			at(0.9, y + S * 0.5, -2.4),
			at(0.9, y + S * 0.5, -4.6),
			at(-4.8, y + S, -4.6),
		]);
		if i + 1 < n {
			path.extend([at(-4.8, y + S, 0.3), at(0., y + S, 0.3)]);
		}
	}
	path.extend([at(EXIT, rise, -4.6), at(EXIT, rise, -9.), v(REAR, rise, 22.)]);
	k.route("through hall", true, &path);
	k.door(at(0., 0., 8.), at(0., 0., 5.));
	k.door(at(EXIT, rise, -8.), at(EXIT, rise, -4.6));
	k.view("lower door", at(-3., 1.7, 16.5), at(0., 4., 6.));
	k.view("upper door", at(EXIT + 1., rise + 1.7, -20.), at(EXIT, rise + 2.2, -6.));
	k.view("upper landing", at(EXIT + 0.4, rise + 1.7, -5.2), at(-1., rise + 0.4, 4.));
	k.view("lookout", at(-5.9, rise + 2.2, 7.4), at(-5.9, rise - 14., 60.));
	k.view("hall interior", at(9., S + 1.9, 5.2), at(-3., S + 0.8, -3.));
	k.top(roof + 12.);

	// Outdoor switchback. Each leg crosses the strip one bay further uphill.
	let (x0, x1) = (6., 18.);
	let bay = 4.2;
	let z0 = -14.;
	k.terrace(vec2(2., -22.), vec2(22., z0), 0.);
	let mut out = vec![v(HX, 0., -19.), v(4., 0., -17.), v(4., 0., z0 + bay * 0.5)];
	for i in 0..n {
		let (za, zb) = (z0 + bay * f32::from(i), z0 + bay * f32::from(i + 1));
		let zc = (za + zb) * 0.5;
		let (ya, yb) = (f32::from(i) * S, f32::from(i + 1) * S);
		let east = i % 2 == 0;
		let (lo, hi) = if east { (x0, x1) } else { (x1, x0) };
		let (la, lb) = if east { ((2., x0), (x1, 22.)) } else { ((x1, 22.), (2., x0)) };
		k.terrace(vec2(la.0, za), vec2(la.1, zb), ya);
		k.terrace(vec2(lb.0, za), vec2(lb.1, zb), yb);
		k.flight(v(lo, ya, zc), v(hi, yb, zc), bay);
		k.rail(v(lo, ya, za + 0.2), v(hi, yb, za + 0.2));
		k.rail(v(lb.0, yb, za + 0.2), v(lb.1, yb, za + 0.2));
		if i > 0 && east {
			k.rail(v(2.2, ya, za), v(2.2, ya, zb));
		}
		let end = (lb.0 + lb.1) * 0.5;
		out.extend([v(lo, ya, zc), v(hi, yb, zc), v(end, yb, zc)]);
		if i + 1 < n {
			out.push(v(end, yb, zc + bay));
		} else {
			out.extend([v(end, yb, 16.), v(REAR, rise, 18.), v(REAR, rise, 22.)]);
		}
	}
	k.route("switchback", false, &out);
	let ztop = z0 + bay * f32::from(n);
	k.terrace(vec2(2., ztop), vec2(22., 22.), rise);
	// Guard the exposed downhill edge of the upper court, leaving the last landing open.
	let (g0, g1) = if n % 2 == 1 { (2., x1) } else { (x0, 22.) };
	k.rail(v(g0, rise, ztop + 0.2), v(g1, rise, ztop + 0.2));
	if ztop < BACK {
		k.rail(v(2.2, rise, ztop), v(2.2, rise, BACK));
	} else {
		k.rail(v(1.8, rise, BACK), v(1.8, rise, ztop));
	}
	k.view("switchback", v(12., rise + 7., -30.), v(12., rise * 0.5, -10.));

	// Attached wing closing the party line.
	let tone = TONES[(k.h.unit(4) * 5.99) as usize];
	k.massing(v(-22., 0., FORE), v(-18., rise + S, BACK), tone, Roof::Gable);

	// Homes along the upper court.
	for (i, x) in [-17.8, -9.8].into_iter().enumerate() {
		let lofts = 1 + k.block.rank.min(2) + (k.h.unit(20 + i as u32) * 1.5) as u8;
		k.home(v(x, rise, 9.5), Vec2::Y, vec2(4., 4.4), lofts, Dress::Tenement);
	}
	k.home(v(10., rise, 8.5), Vec2::Y, vec2(4., 4.4), 2, Dress::Townhouse);
	k.walk(v(-19., rise, 17.5), v(19., rise, 17.5), 0.7);
	// Residents on the floor between the two doors.
	k.walk(at(-8., S, 2.2), at(1.6, S, 2.2), 0.6);
	k.walk(v(-19., 0., -17.), v(0., 0., -17.), 0.7);
	k.stall(v(-17., 0., FORE - 1.7), PI, 0);
	k.stall(v(-1., 0., FORE - 1.7), PI, 1);
	for x in [-4., 4.] {
		k.lamp(at(x, 0., 14.5));
	}
	k.prop(v(16.2, rise, 8.), 0., furniture_kit::basin);
	k.prop(v(16.2, rise, 11.5), PI, furniture_kit::seat);
	k.tree(v(10., rise, ztop + 2.2));
	k.tree(v(16., rise, ztop + 2.2));

	if !k.drawn() {
		return;
	}
	let far = k.far();
	let style = k.block.style;
	let dye = [0x2a6462, 0x8e3f30, 0x2f4a68][(k.h.unit(8) * 2.99) as usize];
	let base = 0xd9c2a0;
	let seed = k.seed;
	k.q.section(v(HX, 0., HZ), PI, |q| {
		if far {
			q.block(Vec3::Y * roof * 0.5, v(20., roof, 2. * FACE), base);
			q.block(v(0., 1.6, FACE), v(3.6, 3.2, 0.3), 0x3a2a24);
			q.block(v(EXIT, rise + 1.5, -FACE), v(3., 3., 0.3), 0x3a2a24);
			for l in 0..levels {
				let y = f32::from(l) * S;
				for s in [-1., 1.] {
					q.block(v(s * 5.9, y + 2., FACE), v(7.6, 1.8, 0.3), 0x33444a);
				}
				q.block(v(0., y + S - 0.3, FACE), v(20.4, 0.5, 0.6), dye);
			}
		} else {
			hall(q, levels, n, base, dye, seed);
		}
		crown_roof(q, roof, style, dye, far);
	});
}

fn hall(q: &mut Quarter, levels: u8, exit: u8, base: u32, dye: u32, seed: u32) {
	let hall = Hall { rise: S, wall, base, dye, levels };
	let cap = f32::from(levels) * S;
	q.block(Vec3::Y * (cap - 0.12), v(20., 0.24, 2. * FACE), OAK);
	for s in [-1., 1.] {
		q.block(v(s * 9.86, cap * 0.5, 0.), v(0.28, cap, 2. * FACE), wall(base));
		q.block(v(s * 1.75, cap * 0.5, 6.12), v(0.36, cap, 0.4), TIMBER);
	}
	for l in 0..levels {
		let y = f32::from(l) * S;
		let part = if l == 0 || l == exit { Partition::Open } else { Partition::Counter };
		q.landings.push(Landing {
			at: q.point(Vec3::Y * y),
			rotation: q.rotation,
			level: l,
			levels,
			rise: S,
			stairs: Stairs::Court { deck: CourtDeck::Return, x: -8. },
		});
		q.section(Vec3::Y * y, 0., |q| {
			hall.floor(q, l, part, l == 0);
			q.group(Detail::Circulation, |q| hall.detail(q, l, part));
			// Rear wall, opened beside the stair on the exit floor.
			if l == exit {
				cuboid(q, v(-10., 0., -6.3), v(EXIT - 1.4, S, -5.92), wall(base));
				cuboid(q, v(EXIT + 1.4, 0., -6.3), v(10., S, -5.92), wall(base));
				cuboid(q, v(EXIT - 1.4, 2.9, -6.3), v(EXIT + 1.4, S, -5.92), wall(base));
				portal(q, v(EXIT, 0., -6.3), PI, 1.4, dye);
				for x in [-3., 2., 7.] {
					rear_window(q, x);
				}
			} else {
				cuboid(q, v(-10., 0., -6.3), v(10., S, -5.92), wall(base));
				if l > exit {
					q.instance(
						Form::Arcade(Arcade::Rear),
						v(0., 2., -6.3),
						v(18., 2., 0.3),
						Quat::IDENTITY,
						PANE,
					);
				}
			}
			// Mullions over the open front bays.
			for s in [-1., 1.] {
				for j in 0..4 {
					q.block(v(s * (3.4 + 2. * j as f32), 2.2, 6.14), v(0.18, 2.3, 0.22), TIMBER);
				}
				q.block(v(s * 5.9, 2.75, 6.14), v(8.2, 0.14, 0.2), TIMBER);
				q.block(v(s * 9.6, S * 0.5, 6.3), v(0.8, S, 0.7), IVORY);
				if l > 0 {
					q.block(v(s * 5.9, 0., 6.7), v(8., 0.2, 1.), COPE);
					q.instance(
						Form::Arcade(Arcade::Rail),
						v(s * 5.9, 0.55, 7.15),
						v(8., 0.9, 0.15),
						Quat::IDENTITY,
						IRON,
					);
					q.block(v(s * 5.9, 1.02, 7.15), v(8., 0.08, 0.14), BRONZE);
				}
			}
			q.group(Detail::Workroom, |q| furnish(q, l, l == exit, dye, seed));
		});
	}
	portal(q, v(0., 0., FACE), 0., 1.6, dye);
}

fn rear_window(q: &mut Quarter, x: f32) {
	q.instance(Form::Arcade(Arcade::Rear), v(x, 1.9, -6.3), v(3.4, 1.8, 0.3), Quat::IDENTITY, PANE);
	q.instance(
		Form::Arcade(Arcade::Frame),
		v(x, 1.9, -6.4),
		v(3.4, 1.8, 0.2),
		Quat::IDENTITY,
		BRONZE,
	);
	q.block(v(x, 0.95, -6.45), v(3.8, 0.14, 0.4), COPE);
}

/// Framed doorway facing local +Z.
pub(super) fn portal(q: &mut Quarter, at: Vec3, yaw: f32, half: f32, dye: u32) {
	q.section(at, yaw, |q| {
		for s in [-1., 1.] {
			q.block(v(s * (half + 0.3), 1.5, 0.25), v(0.5, 3., 0.6), IVORY);
			q.ball(v(s * (half + 0.3), 2.3, 0.7), Vec3::splat(0.18), LAMP);
		}
		q.block(v(0., 3.15, 0.3), v(2. * half + 1.3, 0.4, 0.7), lacquer(dye));
		q.block(v(0., 3.45, 0.8), v(2. * half + 1.8, 0.2, 1.8), TIMBER);
		q.arc(v(0., 3.5, 0.2), v(half + 0.5, 1.2, 0.3), Quat::IDENTITY, 180, 70, BRONZE);
	});
}

fn furnish(q: &mut Quarter, l: u8, exit: bool, dye: u32, seed: u32) {
	let use_ = (u32::from(l) + seed % 3) % 3;
	q.section(v(6.6, 0., -0.6), 0., |q| {
		crate::quarters::hall::work_lights(q, DYES[(l as usize + 1) % 5]);
		match use_ {
			0 => {
				furniture::table(q);
				furniture::benches(q);
				furniture::meal(q);
			}
			1 => {
				furniture::table(q);
				furniture::scrolls(q);
				furniture::benches(q);
			}
			_ => {
				q.block(v(0., 0.45, 0.), v(3.4, 0.9, 1.), OAK);
				q.block(v(0., 0.95, 0.), v(3.6, 0.1, 1.15), marble(0xe0ccb0));
				saffron_kit::wares(q, l, v(0., 1., 0.), seed);
				saffron_kit::bolts(q, v(0., 0., -1.6), usize::from(l), 4);
			}
		}
	});
	// Shelving on the rear wall of the work bay.
	q.block(v(6.6, 1.2, -5.6), v(5., 2.4, 0.5), TIMBER);
	for j in 0..3 {
		q.block(v(6.6, 0.6 + 0.7 * j as f32, -5.3), v(4.8, 0.08, 0.3), OAK);
		for i in 0..6 {
			q.block(
				v(4.6 + 0.8 * i as f32, 0.85 + 0.7 * j as f32, -5.3),
				v(0.5, 0.4, 0.25),
				cloth(DYES[(i + j + l as usize) % 5]),
			);
		}
	}
	q.light(v(6.6, 3., 0.), 0xffd69b, 5000., 9.);
	saffron_kit::lamp(q, v(-6.5, 2.9, 3.), S - 0.24);
	if !exit {
		// Daybed in the quiet corner beyond the stair.
		q.block(v(-8.6, 0.25, -3.6), v(1.8, 0.5, 3.2), TIMBER);
		q.block(v(-8.6, 0.58, -3.6), v(1.7, 0.18, 3.1), cloth(0xe8d8b8));
		q.block(v(-8.6, 0.7, -3.), v(1.75, 0.08, 1.8), cloth(dye));
	}
	// Runner marking the public way.
	q.block(v(0., 0.012, 3.), v(1.6, 0.02, 5.), cloth(dye));
}

fn crown_roof(q: &mut Quarter, roof: f32, style: CrownStyle, dye: u32, far: bool) {
	q.block(Vec3::Y * (roof + 0.1), v(20.8, 0.4, 13.4), COPE);
	match style {
		CrownStyle::Ceremonial => {
			q.block(Vec3::Y * (roof + 1.), v(11., 1.8, 11.), IVORY);
			shrine_kit::crown(q, Vec3::Y * (roof + 1.9), 1.05, far);
			for s in [-1., 1.] {
				shrine_kit::crown(q, v(s * 7.8, roof + 0.3, 3.8), 0.36, far);
			}
		}
		_ => {
			for s in [-1., 1.] {
				q.block(v(0., roof + 0.7, s * 6.3), v(20.4, 1., 0.3), lacquer(dye));
				q.block(v(s * 10., roof + 0.7, 0.), v(0.3, 1., 12.6), lacquer(dye));
			}
			q.block(v(-3., roof + 2., -1.), v(9., 4., 7.), Finish::Cast.tint(0xd5bf9d));
			q.block(v(-3., roof + 2.2, 2.55), v(8., 2.2, 0.2), PANE);
			q.block(v(-3., roof + 4.2, -0.5), v(11., 0.4, 9.), lacquer(dye));
			for i in 0..3 {
				let h = 9. - 2.2 * i as f32;
				q.instance(
					Form::Palm(PalmSkin::Lancet),
					v(4. + 2.2 * i as f32, roof + h * 0.5, -2.),
					v(2.2, h, 2.4),
					Quat::from_rotation_y(0.3),
					Finish::Cast.tint(if i == 1 { dye } else { 0xd5bf9d }),
				);
			}
			if !far {
				for i in 0..8 {
					q.foliage(
						v(-8. + 2.3 * i as f32, roof + 1.4, 5.6),
						v(1.1, 0.7, 0.6),
						Quat::IDENTITY,
						0x4f7a48,
					);
				}
			}
		}
	}
}
