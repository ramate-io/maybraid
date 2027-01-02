//! The fine grain of the workers' districts: narrow attached houses,
//! wash courts, small workshops and garden suburbs.
use super::*;
use hollow::works::{self as row, Lot};

const BRICKS: [u32; 6] = [0x9c5a42, 0x8a4e3c, 0xa86c4c, 0xb08a62, 0x7e5a4e, 0xc0a888];
const TRIMS: [u32; 5] = [0x2c5a58, 0x7a2e2a, 0x2e4460, 0x4a5a34, 0xa8742c];

struct Rows {
	h: SeededHash,
	lots: Vec<Lot>,
	base: u8,
}

impl Rows {
	fn new(seed: u32, base: u8) -> Self {
		Self { h: SeededHash::new(seed), lots: Vec::new(), base: base.clamp(1, 4) }
	}
	/// Fill a straight run between `from` and `to` on the front line.
	/// `inward` points from the front door toward the back of the house.
	#[allow(clippy::too_many_arguments)]
	fn run(
		&mut self,
		from: Vec2,
		to: Vec2,
		inward: Vec2,
		depth: f32,
		count: usize,
		shop: f32,
		rear: bool,
	) {
		let step = (to - from) / count as f32;
		let yaw = inward.x.atan2(inward.y);
		let family = (self.h.unit(900 + self.lots.len() as u32) * 5.99) as usize;
		for i in 0..count {
			let key = self.lots.len() as u32 * 13;
			let c = from + step * (i as f32 + 0.5) + inward * depth * 0.5;
			let jitter = self.h.unit(key);
			let lofts = (i32::from(self.base)
				+ if jitter < 0.25 {
					-1
				} else if jitter > 0.8 {
					1
				} else {
					0
				})
			.clamp(1, 4) as u8;
			let tone = if self.h.unit(key + 1) < 0.7 {
				BRICKS[family]
			} else {
				BRICKS[(self.h.unit(key + 2) * 5.99) as usize]
			};
			self.lots.push(Lot {
				at: v(c.x, 0., c.y),
				yaw,
				a: step.length() * 0.5,
				b: depth * 0.5,
				side: if self.h.unit(key + 3) < 0.5 { -1. } else { 1. },
				lofts,
				rear,
				tone,
				trim: TRIMS[(self.h.unit(key + 4) * 4.99) as usize],
				shop: self.h.unit(key + 5) < shop,
				rise: 2.8,
				corner: false,
			});
		}
	}
	fn done(self, seed: u32) -> Vec<Lot> {
		row::settle(seed, self.lots)
	}
}

fn lofts(kind: WorksBlock) -> u8 {
	match kind {
		WorksBlock::Terrace(n) | WorksBlock::Court(n) => n,
		_ => 1,
	}
}

// Terrace: three rows. The front row faces the street and backs onto a
// service alley. A second row faces an inner lane and shares that alley.
// The third row closes the block across the lane. Offset passages make
// the way through turn twice.
const PASS: f32 = 2.;
const SHIFT: f32 = 8.;

fn terrace_lots(seed: u32, n: u8) -> Vec<Lot> {
	let mut r = Rows::new(seed, n);
	// Front row, z -22..-13, passage at x=0.
	r.run(vec2(-24., -22.), vec2(-PASS, -22.), Vec2::Y, 9., 3, 0.7, true);
	r.run(vec2(PASS, -22.), vec2(24., -22.), Vec2::Y, 9., 3, 0.7, true);
	// Middle row faces +Z onto the lane, z -8..1, passage at x=SHIFT.
	r.run(vec2(-24., 1.), vec2(SHIFT - PASS, 1.), -Vec2::Y, 9., 4, 0.3, true);
	r.run(vec2(SHIFT + PASS, 1.), vec2(24., 1.), -Vec2::Y, 9., 2, 0.3, true);
	// Back row faces -Z, z 8..17, passage at x=-SHIFT.
	r.run(vec2(-24., 8.), vec2(-SHIFT - PASS, 8.), Vec2::Y, 9., 2, 0.3, true);
	r.run(vec2(-SHIFT + PASS, 8.), vec2(24., 8.), Vec2::Y, 9., 4, 0.3, true);
	r.done(seed)
}

pub(super) fn terrace_gates() -> Vec<Vec2> {
	vec![vec2(0., -24.), vec2(-SHIFT, 24.), vec2(24., -10.5), vec2(-24., -10.5)]
}

pub(super) fn terrace_route(kind: WorksBlock, seed: u32) -> Vec<Vec3> {
	let lots = terrace_lots(seed, lofts(kind));
	let through = lots[2].through();
	let mut path = vec![v(through[0].x, 0., -23.5)];
	path.extend(through);
	let out = path[path.len() - 1];
	path.extend([
		v(out.x, 0., -10.5),
		v(SHIFT, 0., -10.5),
		v(SHIFT, 0., 4.5),
		v(-SHIFT, 0., 4.5),
		v(-SHIFT, 0., 23.5),
	]);
	path
}

fn passage(k: &mut Kit, x: f32, z: f32, depth: f32, top: f32) {
	// Rooms bridge the passage above head height. They are sealed.
	let top = top.max(6.);
	k.span(v(x - PASS, 3.4, z - depth * 0.5), v(x + PASS, top, z + depth * 0.5), BRICK);
	k.b(v(x, top + 0.15, z), v(PASS * 2., 0.3, depth + 0.3), SLATE);
	for e in [-1., 1.] {
		k.d(v(x, 4.8, z + e * (depth * 0.5 + 0.02)), v(1.6, 1.5, 0.1), GLASS);
		k.d(v(x, 3.45, z + e * (depth * 0.5 + 0.05)), v(PASS * 2., 0.4, 0.2), BONE);
	}
	k.d(v(x, 3.3, z), v(0.4, 0.2, 0.4), LAMP);
}

fn laundry(k: &mut Kit, a: Vec3, b: Vec3, key: u32) {
	if k.far {
		return;
	}
	k.q.beam(a, b, 0.04, IRON);
	let d = b - a;
	let r = Quat::from_rotation_y(d.x.atan2(d.z));
	for i in 0..4 {
		let c = k.pick(key + i, &[0xd8ccb0, 0x6a8aa0, 0xa85a48, 0xc8a050]);
		k.q.rot(
			a.lerp(b, 0.2 + 0.2 * i as f32) - Vec3::Y * 0.45,
			v(0.04, 0.9, d.length() * 0.15),
			r,
			cloth(c),
		);
	}
}

pub(super) fn terrace(k: &mut Kit, n: u8) {
	let lots = terrace_lots(k.seed, n);
	row::build(k.q, k.seed, &lots, k.far);
	let top = lots[2].roof().min(lots[3].roof());
	passage(k, 0., -17.5, 9., top);
	passage(k, SHIFT, -3.5, 9., lots[9].roof().min(lots[10].roof()));
	passage(k, -SHIFT, 12.5, 9., lots[13].roof().min(lots[14].roof()));
	// Service alley: coal stores against the party lines, clear of doors.
	for lot in lots.iter().take(12) {
		let p = lot.world(lot.a - 0.9, 0., lot.b + 0.45);
		k.d(p + Vec3::Y * 0.5, v(1.2, 1., 0.7), IRON);
	}
	k.paint(-24., 24., -10.6, -10.4, 0., PLINTH);
	for (i, x) in [-16., 0., 16.].into_iter().enumerate() {
		laundry(k, v(x, 5.2, 1.), v(x + 1.5, 5.2, 8.), 50 + i as u32 * 4);
	}
	// Rear yards with sheds and a tree.
	for (i, x) in [-19., 0., 10., 19.].into_iter().enumerate() {
		if i % 2 == 0 {
			k.b(v(x, 1.2, 22.), v(3., 2.4, 2.4), TIMBER);
			k.b(v(x, 2.5, 22.), v(3.4, 0.2, 2.8), SLATE);
		} else {
			k.planter(v(x, 0., 21.5), 1.3);
		}
	}
	k.stroll(v(-20., 0., 4.5), v(20., 0., 4.5), 1.);
	if !k.far {
		let l = lots[2];
		k.q.view(
			"works-loft",
			l.world(0.6, houses::EAVES + 1.6, -l.b + 0.6),
			l.world(-1.6, houses::EAVES + 0.8, l.b),
			1.4,
		);
		k.q.view("works-lane", v(-22., 1.7, 4.5), v(10., 4., 4.5), 1.2);
	}
}

// Court: a perimeter of rented rooms around a wash yard, open on all
// four sides.
fn court_lots(seed: u32, n: u8) -> Vec<Lot> {
	let mut r = Rows::new(seed, n);
	for e in [-1., 1.] {
		let inward = vec2(0., -e);
		r.run(
			vec2(-22., e * 22.),
			vec2(-2.5, e * 22.),
			inward,
			9.,
			3,
			if e < 0. { 0.6 } else { 0.2 },
			true,
		);
		r.run(
			vec2(2.5, e * 22.),
			vec2(22., e * 22.),
			inward,
			9.,
			3,
			if e < 0. { 0.6 } else { 0.2 },
			true,
		);
	}
	for e in [-1., 1.] {
		let inward = vec2(-e, 0.);
		r.run(vec2(e * 22., -12.5), vec2(e * 22., -2.5), inward, 9., 1, 0.2, true);
		r.run(vec2(e * 22., 2.5), vec2(e * 22., 12.5), inward, 9., 1, 0.2, true);
	}
	// Corner houses back onto the side rows.
	for lot in &mut r.lots {
		if lot.world(-0.67, 0., lot.b).x.abs() > 12. && lot.at.z.abs() > 13. {
			lot.rear = false;
		}
	}
	r.done(seed)
}

pub(super) fn court_route(kind: WorksBlock, seed: u32) -> Vec<Vec3> {
	let lots = court_lots(seed, lofts(kind));
	let mut path = lots[2].through();
	let out = path[3];
	path.extend([v(out.x, 0., -11.), v(-11., 0., -11.), v(-11., 0., 0.), v(-23.5, 0., 0.)]);
	path
}

pub(super) fn court(k: &mut Kit, n: u8) {
	// The side rows face outward; their rear doors open on the court.
	let lots = court_lots(k.seed, n);
	row::build(k.q, k.seed, &lots, k.far);
	for e in [-1., 1.] {
		let i = if e < 0. { 2 } else { 8 };
		passage(k, 0., e * 17.5, 9., lots[i].roof().min(lots[i + 1].roof()));
		for s in [-1., 1.] {
			k.span(v(s * 2., 0., e * 17.5 - 4.5), v(s * 2.5, 3.4, e * 17.5 + 4.5), BRICK);
			k.span(v(s * 2., 3.4, e * 17.5 - 4.5), v(s * 2.5, 6., e * 17.5 + 4.5), BRICK);
		}
	}
	// Wash house and troughs in the quadrants, leaving the cross clear.
	for (i, (x, z)) in [(-7., -7.), (7., -7.), (-7., 7.), (7., 7.)].into_iter().enumerate() {
		let p = v(x, 0., z);
		match (i + (k.seed % 4) as usize) % 4 {
			0 => {
				for (dx, dz) in [(-2.5, -2.5), (2.5, -2.5), (-2.5, 2.5), (2.5, 2.5)] {
					k.b(p + v(dx, 1.5, dz), v(0.25, 3., 0.25), IRON);
				}
				k.q.cone(p + Vec3::Y * 3.8, 4., 0.4, 1.6, TEAL);
				k.b(p + Vec3::Y * 0.45, v(3., 0.9, 1.4), CONCRETE);
				k.d(p + Vec3::Y * 0.92, v(2.6, 0.05, 1.), WATER);
			}
			1 => k.planter(p, 2.),
			2 => {
				for dz in [-1.5, 1.5] {
					for dx in [-2.8, 2.8] {
						k.d(p + v(dx, 1.3, dz), v(0.12, 2.6, 0.12), IRON);
					}
					laundry(
						k,
						p + v(-2.8, 2.5, dz),
						p + v(2.8, 2.5, dz),
						70 + (dz + 2.) as u32 * 5,
					);
				}
			}
			_ => {
				k.near(|q| {
					q.section(p, 0., |q| {
						furniture::table(q);
						furniture::benches(q);
						furniture::meal(q);
					})
				});
			}
		}
	}
	k.post_lamp(v(3.2, 0., 3.2));
	if !k.far {
		k.q.court_walks.push([
			v(-11., 0., -11.),
			v(0., 0., -11.),
			v(11., 0., -11.),
			v(11., 0., 0.),
			v(11., 0., 11.),
			v(0., 0., 11.),
			v(-11., 0., 11.),
			v(-11., 0., 4.),
			v(-11., 0., 0.),
			v(-11., 0., -5.),
		]);
	}
	k.q.view("works-court", v(-10., 1.7, -10.), v(8., 4., 8.), 1.3);
}

/// Every address in a residential block.
pub(super) fn lots(kind: WorksBlock, seed: u32) -> Vec<Lot> {
	match kind {
		WorksBlock::Terrace(n) => terrace_lots(seed, n),
		WorksBlock::Court(n) => court_lots(seed, n),
		WorksBlock::Suburb => suburb_lots(seed),
		WorksBlock::Row(n) => infill_lots(seed, n),
		_ => Vec::new(),
	}
}

// Workshops: four attached units. Shop counters face the street and wide
// loading doors face the rear service yard.
const UNITS: [f32; 4] = [-18., -8., 8., 18.];

pub(super) fn workshop_route() -> Vec<Vec3> {
	vec![v(0., 0., -19.5), v(-8., 0., -18.5), v(-8., 0., 12.), v(0., 0., 12.), v(0., 0., 19.5)]
}

fn sawtooth(k: &mut Kit, x0: f32, x1: f32, z0: f32, z1: f32, y: f32, teeth: usize, c: u32) {
	let d = (z1 - z0) / teeth as f32;
	let rise = d * 0.45;
	let (x, w) = ((x0 + x1) * 0.5, x1 - x0);
	for i in 0..teeth {
		let z = z0 + d * i as f32;
		k.q.rot(
			v(x, y + rise * 0.5, z + d * 0.5),
			v(w, 0.25, d.hypot(rise)),
			Quat::from_rotation_x(-rise.atan2(d)),
			c,
		);
		k.b(v(x, y + rise * 0.5, z + d - 0.1), v(w, rise, 0.15), GLASS);
		for e in [x0 + 0.15, x1 - 0.15] {
			k.b(v(e, y + rise * 0.3, z + d * 0.7), v(0.3, rise * 0.6, d * 0.6), BRICK);
		}
	}
}

pub(super) fn workshops(k: &mut Kit) {
	let (z0, z1) = (-16., 6.);
	for (i, &x) in UNITS.iter().enumerate() {
		let key = i as u32 * 20;
		let hw = if i == 0 || i == 3 { 6. } else { 4. };
		let (x0, x1) = if i == 0 {
			(-24., -12.)
		} else if i == 3 {
			(12., 24.)
		} else {
			(x - hw, x + hw)
		};
		let top = 5. + (k.u(key) * 2.9).floor() * 1.5;
		let skin = ashlar(k.pick(key + 1, &BRICKS));
		let trim = lacquer(k.pick(key + 2, &TRIMS));
		k.wall_x(x0, x1, z0, 0.4, 0., top, &[(x, 1.3, 2.8)], skin);
		k.wall_x(x0, x1, z1, 0.4, 0., top, &[(x, 2.4, 3.8)], skin);
		for e in [x0 + 0.15, x1 - 0.15] {
			k.wall_z(z0, z1, e, 0.3, 0., top, &[], skin);
		}
		sawtooth(k, x0, x1, z0, z1, top, 3, k.pick(key + 3, &[ROOF, SLATE, TEAL]));
		// Shop front.
		k.b(v(x, 3.3, z0 - 0.3), v(hw * 2. - 1., 0.8, 0.2), trim);
		k.q.rot(
			v(x, 2.95, z0 - 1.),
			v(hw * 2. - 1.5, 0.1, 1.8),
			Quat::from_rotation_x(-0.2),
			cloth(k.pick(key + 2, &TRIMS)),
		);
		for s in [-1., 1.] {
			k.b(v(x + s * (hw * 0.5 + 0.7), 1.5, z0 - 0.22), v(hw - 2.2, 1.6, 0.1), GLASS);
			k.d(v(x + s * (hw * 0.5 + 0.7), 0.4, z0 - 0.5), v(hw - 2.4, 0.8, 0.6), TIMBER);
		}
		// Loading door.
		k.b(v(x, 4.2, z1 + 0.4), v(5.6, 0.8, 0.6), Finish::BandedAlloy.tint(0x56646a));
		for s in [-1., 1.] {
			k.d(v(x + s * 2.6, 1.9, z1 + 0.3), v(0.3, 3.8, 0.3), SAFETY);
		}
		if i == 0 || i == 3 {
			let out = x.signum() * 22.;
			if k.u(key + 4) < 0.6 {
				k.stack(v(out, 0., z1 + 3.), 1.1, 16. + k.u(key + 5) * 8.);
			} else {
				k.crate_stack(v(out, 0., 16.6), key + 6, 1);
			}
		} else {
			k.crate_stack(
				v(x.signum() * 13., 0., 16.6),
				key + 6,
				1 + (k.u(key + 5) * 1.9) as usize,
			);
		}
		if k.far {
			continue;
		}
		// Work benches along both side walls.
		for s in [-1., 1.] {
			let bx = if s < 0. { x0 + 1. } else { x1 - 1. };
			k.b(v(bx, 0.45, -8.), v(1.1, 0.9, 6.), TIMBER);
			k.b(v(bx, 0.95, -8.), v(1.2, 0.1, 6.1), STEEL);
			k.b(v(bx, 1.2, -9.), v(0.6, 0.4, 0.8), RUST);
			k.q.cylinder(
				v(bx, 1., 1.),
				0.7,
				2.,
				if (i % 2 == 0) == (s < 0.) { TEAL } else { IRON },
			);
		}
		if i % 2 == 1 {
			k.d(v(x1 - 1., 1.2, 0.3), v(0.5, 0.5, 0.1), FORGE);
		}
		k.lamp(v(x, 4., -5.), 7000., 12.);
		k.b(v(x, 4.4, -5.), v(1.5, 0.12, 0.4), LAMP);
	}
	// Covered way between the pairs.
	k.b(v(0., 5., -5.), v(8., 0.3, 14.), TEAL);
	k.paint(-24., 24., 9., 9.2, 0., SAFETY);
	if k.seed.is_multiple_of(2) {
		k.stroll(v(-20., 0., -18.8), v(20., 0., -18.8), 0.5);
	}
	k.q.view("works-shops", v(-14., 1.7, -19.5), v(0., 3., -14.), 1.2);
}

pub(super) fn foundry_route() -> Vec<Vec3> {
	vec![v(0., 0., -12.5), v(0., 0., 12.5)]
}

/// The old foundry stands alone where the market street divides.
pub(super) fn foundry(k: &mut Kit) {
	let skin = ashlar(0x7a5040);
	let (w, d, top) = (8., 10., 8.);
	for e in [-1., 1.] {
		k.wall_x(-w, w, e * d, 0.8, 0., top, &[(0., 2.2, 4.2)], skin);
		k.wall_z(-d, d, e * w, 0.8, 0., top, &[], skin);
		k.q.arc(v(0., 3.4, e * (d + 0.3)), v(3., 2., 0.6), Quat::IDENTITY, 180, 75, BONE);
		k.q.rot(
			v(e * 4.2, top + 2.2, 0.),
			v(9.8, 0.4, d * 2. + 1.),
			Quat::from_rotation_z(-e * 0.5),
			tile(0x7a3e2e),
		);
		for i in 0..4 {
			k.b(v(0., top + 0.55 + i as f32 * 1.05, e * d), v(15. - i as f32 * 4., 1.1, 0.7), skin);
		}
		k.near(|q| {
			let r = Quat::from_rotation_x(FRAC_PI_2);
			q.instance(
				Form::Frustum(1000),
				v(0., top + 1.2, e * (d + 0.4)),
				v(1.3, 0.2, 1.3),
				r,
				FORGE,
			);
		});
		for z in [-6., 0., 6.] {
			k.b(v(e * (w + 0.42), 4.5, z), v(0.1, 3.5, 2.2), GLASS);
		}
		// Furnaces either side of the through aisle.
		k.q.cone(v(e * 5., 2., 0.), 2.2, 1.2, 4., PLINTH);
		k.d(v(e * 2.9, 1.2, 0.), v(0.3, 1., 1.2), FORGE);
		k.d(v(e * 5., 0.5, -6.), v(1., 1., 2.), IRON);
		k.lamp(v(e * 2.5, 3., 2.), 8000., 12.);
	}
	k.q.cylinder(v(5., 8., 0.), 1., 10., IRON);
	k.stack(v(-5.5, 0., 7.), 1.4, 30.);
	k.q.view("works-foundry", v(0., 1.7, -12.5), v(0., 5., 0.), 1.3);
}

fn suburb_lots(seed: u32) -> Vec<Lot> {
	let mut r = Rows::new(seed, 1);
	let paired = r.h.unit(77) < 0.6;
	if paired {
		for x in [-12., 12.] {
			let z = -12. + r.h.unit(80 + (x + 20.) as u32) * 3.;
			r.run(vec2(x - 7.5, z), vec2(x + 7.5, z), Vec2::Y, 9., 2, 0., true);
		}
	} else {
		for x in [-15., 0., 15.] {
			let z = -13. + r.h.unit(80 + (x + 20.) as u32) * 4.;
			r.run(vec2(x - 4.2, z), vec2(x + 4.2, z), Vec2::Y, 9., 1, 0., true);
		}
	}
	for lot in &mut r.lots {
		lot.lofts = 1;
		if lot.tone == BRICKS[0] || lot.tone == BRICKS[1] {
			lot.tone = 0xc8b49a;
		}
	}
	r.done(seed)
}

fn infill_lots(seed: u32, n: u8) -> Vec<Lot> {
	let mut r = Rows::new(seed, n);
	r.run(vec2(-12., -7.), vec2(12., -7.), Vec2::Y, 10., 3, 0.6, true);
	r.done(seed)
}

pub(super) fn infill(k: &mut Kit, n: u8) {
	let lots = infill_lots(k.seed, n);
	row::build(k.q, k.seed, &lots, k.far);
	k.span(v(-12., 0., 8.6), v(12., 1.6, 9.), BRICK);
	k.planter(v(0., 0., 7.), 1.);
}

pub(super) fn through_route(kind: WorksBlock, seed: u32) -> Vec<Vec3> {
	let lots = lots(kind, seed);
	let mut path = vec![v(lots[0].at.x, 0., -kind.half().y + 0.5)];
	path.extend(lots[0].through());
	path
}

pub(super) fn suburb(k: &mut Kit) {
	let lots = suburb_lots(k.seed);
	row::build(k.q, k.seed, &lots, k.far);
	for (i, lot) in lots.iter().enumerate() {
		let x = lot.at.x;
		let front = lot.at.z - lot.b;
		k.slab(x - 1., x + 1., -22., front, 0.03, 0.03, SETTS);
		// Front hedge with a gap for the path.
		for s in [-1., 1.] {
			let w = lot.a - 1.4;
			k.b(v(x + s * (1.4 + w * 0.5), 0.5, -20.5), v(w, 1., 0.8), matte(0x4e6e3a));
		}
		// Kitchen garden behind.
		let back = lot.at.z + lot.b;
		k.b(v(x, 0.2, back + 9.), v(lot.a * 1.4, 0.4, 4.), wood(0x6a4a34));
		for j in 0..3 {
			k.d(
				v(x, 0.55, back + 7.7 + j as f32 * 1.3),
				v(lot.a * 1.2, 0.4, 0.6),
				matte(if (i + j) % 2 == 0 { 0x7d9a45 } else { 0x557a3c }),
			);
		}
		k.tree(v(x + lot.a * 0.4, 0., 17. + (i % 2) as f32 * 2.));
		if i % 2 == 0 {
			k.tree(v(x - lot.a + 1.2, 0., front - 3.5));
		}
	}
	k.span(v(-24., 0., 21.4), v(24., 1.1, 21.8), TIMBER);
	if k.seed.is_multiple_of(3) {
		k.stroll(v(-20., 0., 13.5), v(20., 0., 13.5), 0.8);
	}
}

/// A detached house in the same brick as the terraces.
pub(super) fn cottage(k: &mut Kit, front: f32) {
	let mut r = Rows::new(k.seed, 1);
	r.run(vec2(-4.2, front), vec2(4.2, front), Vec2::Y, 9., 1, 0., true);
	let mut lot = r.lots[0];
	lot.lofts = 1;
	row::cottage(k.q, k.seed, lot);
}
