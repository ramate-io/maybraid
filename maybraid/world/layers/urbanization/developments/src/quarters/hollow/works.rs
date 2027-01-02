//! Party-wall housing for Meridian Works. Each address keeps the guarded
//! alley stairs, furnishings and room selection. A rear door opens
//! directly onto a shared service alley or wash court.
use super::*;
use houses::{Style, EAVES};

/// One address. The front door faces local -Z before `yaw` is applied.
#[derive(Clone, Copy, Debug)]
pub(in crate::quarters) struct Lot {
	pub at: Vec3,
	pub yaw: f32,
	pub a: f32,
	pub b: f32,
	pub side: f32,
	pub lofts: u8,
	pub rear: bool,
	pub tone: u32,
	pub trim: u32,
	pub shop: bool,
	/// Storey height and stair shape, fixed by [`settle`].
	pub rise: f32,
	pub corner: bool,
}

impl Lot {
	fn home(self) -> Home {
		Home {
			style: Some(Style::Canal),
			at: self.at,
			yaw: self.yaw,
			a: self.a,
			b: self.b,
			side: self.side,
			court: if self.rear { 1. } else { 0. },
			raised: false,
			loft_count: Some(self.lofts.clamp(1, 4)),
			bridge: None,
			alley: None,
		}
	}
	pub fn roof(self) -> f32 {
		EAVES + f32::from(self.lofts.clamp(1, 4)) * self.rise
	}
	pub fn world(self, x: f32, y: f32, z: f32) -> Vec3 {
		self.home().world(x, y, z)
	}
	/// From outside the front door up to the first loft.
	pub fn climb(self) -> Vec<Vec3> {
		let (start, turn) = (-self.b + 0.86, self.b - 0.86);
		let up = self.a - if self.corner { 0.82 } else { 0.76 };
		let mut path = vec![
			self.world(0., 0., -self.b - 1.4),
			self.world(0., 0., start),
			self.world(up, 0., start),
			self.world(up, EAVES * 0.5, turn),
		];
		if self.corner {
			let (exit, aisle) = (-self.a + 1., self.b - 2.35);
			path.extend([
				self.world(exit, EAVES, turn),
				self.world(exit, EAVES, aisle),
				self.world(-0.67, EAVES, aisle),
				self.world(-0.67, EAVES, 0.5),
			]);
		} else {
			let down = self.a - 2.03;
			path.extend([
				self.world(down, EAVES * 0.5, turn),
				self.world(down, EAVES, start),
				self.world(-0.67, EAVES, start),
				self.world(-0.67, EAVES, -0.5),
			]);
		}
		path
	}
	/// Straight through the ground floor and out of the rear door.
	pub fn through(self) -> Vec<Vec3> {
		vec![
			self.world(0., 0., -self.b - 1.4),
			self.world(0., 0., -self.b + 0.6),
			self.world(-0.67, 0., -self.b + 1.6),
			self.world(-0.67, 0., self.b + 1.2),
		]
	}
}

fn plan(seed: u32, lots: &[Lot]) -> HollowPlan {
	HollowPlan { seed, homes: lots.iter().map(|l| l.home()).collect(), chime: None }
}

/// Copy each address's storey height from the shared room plan.
pub(in crate::quarters) fn settle(seed: u32, mut lots: Vec<Lot>) -> Vec<Lot> {
	let plan = plan(seed, &lots);
	for (id, lot) in plan.rooms().zip(lots.iter_mut()) {
		lot.rise = plan.home(id).lofts(plan.hash(id)).1;
		lot.corner = stairs::Plan::for_home(plan.home(id), plan.hash(id)) == stairs::Plan::Corner;
	}
	lots
}

pub(in crate::quarters) fn build(q: &mut Quarter, seed: u32, lots: &[Lot], far: bool) {
	let plan = plan(seed, lots);
	for (id, &lot) in plan.rooms().zip(lots) {
		let k = plan.hash(id);
		q.section(lot.at, lot.yaw, |q| house(q, lot, k, far));
	}
	if !far {
		q.hollow = Some(plan);
	}
}

/// One furnished house baked into the current section, for liminal lots
/// that share a cell and so cannot each own a room plan.
pub(in crate::quarters) fn cottage(q: &mut Quarter, seed: u32, lot: Lot) {
	let lots = settle(seed, vec![lot]);
	let plan = plan(seed, &lots);
	for id in plan.rooms() {
		let k = plan.hash(id);
		q.section(lot.at, lot.yaw, |q| house(q, lots[0], k, false));
		let fittings = plan.detail(id).parts;
		q.group(Detail::Fittings, |q| {
			for p in fittings {
				q.instance(p.form, p.center, p.scale, p.rotation, p.finish);
			}
		});
	}
}

fn house(q: &mut Quarter, lot: Lot, k: SeededHash, far: bool) {
	let h = lot.home();
	let (a, b, s) = (h.a, h.b, h.side);
	let n = h.loft_count.unwrap_or(1);
	let roof = lot.roof();
	let rise = lot.rise;
	let wall = ashlar(lot.tone);
	let trim = lacquer(lot.trim);
	let glass = Finish::Window.tint(0x22333c);
	let stone = Finish::Cast.tint(0xcbbba0);
	let iron = alloy(0x2a3238);
	let slate = Finish::Slate.tint([0x3a4048, 0x45404a, 0x34464a][(k.unit(7) * 2.99) as usize]);
	if far {
		q.block(v(0., roof * 0.5, 0.), v(2. * a, roof, 2. * b), lot.tone);
		q.block(v(0., 1.3, -b), v(a * 1.3, 2.4, 0.2), lot.trim);
		for i in 0..n {
			let y = EAVES + (f32::from(i) + 0.5) * rise;
			for e in [-b, b] {
				q.block(v(0., y, e), v(a * 1.4, 1.4, 0.2), 0x2a3640);
			}
		}
	} else {
		q.block(v(0., 0.017, 0.), v(a * 2., 0.034, b * 2.), wood(0x8f6446));
		for e in [-1., 1.] {
			q.block(v(e * (a - 0.08), roof * 0.5, 0.), v(0.16, roof, b * 2.), wall);
			let x = e * (a + 1.05) * 0.5;
			q.block(v(x, EAVES * 0.5, -b + 0.05), v(a - 1.05, EAVES, 0.1), wall);
			if lot.shop {
				q.block(v(x, 1.55, -b - 0.03), v(a - 1.5, 1.4, 0.1), glass);
				q.block(v(x, 0.4, -b - 0.06), v(a - 1.3, 0.8, 0.16), trim);
				q.block(v(x, 0.84, -b - 0.12), v(a - 1.3, 0.1, 0.3), stone);
			} else {
				q.block(v(x, 1.55, -b - 0.03), v(1.2, 1.4, 0.1), glass);
				q.block(v(x, 0.8, -b - 0.1), v(1.5, 0.12, 0.25), stone);
			}
			q.block(v(e * 1.1, 1.2, -b - 0.04), v(0.16, 2.4, 0.2), trim);
		}
		q.block(v(0., 2.6, -b + 0.05), v(2. * a, 0.44, 0.3), if lot.shop { trim } else { wall });
		q.block(v(0., 2.36, -b - 0.05), v(2.4, 0.16, 0.25), stone);
		if lot.shop {
			q.rot(
				v(0., 2.75, -b - 0.6),
				v(2. * a - 0.8, 0.08, 1.2),
				Quat::from_rotation_x(-0.25),
				cloth(lot.trim),
			);
		}
		// Rear wall with the service door on the work aisle.
		let gap = if lot.rear { 0.7 } else { 0. };
		let door = -0.67 * s;
		for e in [-1., 1.] {
			let edge = door + e * gap;
			q.block(
				v((edge + e * a) * 0.5, 1.2, b - 0.05),
				v((e * a - edge).abs(), 2.4, 0.1),
				wall,
			);
		}
		q.block(v(0., (2.4 + EAVES) * 0.5, b - 0.05), v(2. * a, EAVES - 2.4, 0.1), wall);
		if lot.rear {
			q.block(v(door, 2.45, b + 0.25), v(2., 0.1, 0.6), iron);
		}
		q.block(v(0., roof - 0.09, 0.), v(2. * a, 0.18, 2. * b), wood(0x7a5440));
		for j in 0..n {
			let y = EAVES + f32::from(j) * rise;
			let base = if j == 0 { 0. } else { y - rise };
			q.section(Vec3::Y * base, 0., |q| {
				stairs::Plan::for_home(h, k).build(q, h, y - base, j == 0, j + 1 == n)
			});
			q.block(v(0., y + rise * 0.5, -b + 0.05), v(a * 2., rise, 0.1), wall);
			q.block(v(0., y, -b - 0.04), v(a * 2., 0.18, 0.14), stone);
			for e in [-1., 1.] {
				let p = v(e * a * 0.48, y + 1.5, -b - 0.02);
				q.block(p, v(1.15, 1.6, 0.1), glass);
				q.block(p + v(0., 0.9, -0.04), v(1.45, 0.2, 0.16), stone);
				q.block(p + v(0., -0.86, -0.08), v(1.4, 0.1, 0.24), stone);
				q.block(p + v(0., 0., -0.06), v(1.15, 0.07, 0.05), trim);
			}
			// A real opening at the back lights the loft.
			let x = -s * a * 0.45;
			let width = 1.5;
			for e in [-1., 1.] {
				let edge = x + e * width * 0.5;
				q.block(
					v((edge + e * a) * 0.5, y + rise * 0.5, b - 0.05),
					v((e * a - edge).abs(), rise, 0.1),
					wall,
				);
			}
			q.block(v(x, y + 0.45, b - 0.05), v(width, 0.9, 0.1), wall);
			q.block(v(x, y + rise - 0.3, b - 0.05), v(width, 0.6, 0.1), wall);
			q.block(v(x, y + 1.55, b - 0.08), v(0.07, 1.4, 0.08), iron);
		}
		if n >= 2 && k.unit(31) < 0.4 {
			// Iron balcony over the door.
			let y = EAVES + rise;
			q.block(v(0., y, -b - 0.5), v(3.2, 0.14, 1.), iron);
			q.block(v(0., y + 0.95, -b - 0.98), v(3.2, 0.08, 0.08), iron);
			for i in -4..=4 {
				q.block(v(i as f32 * 0.4, y + 0.5, -b - 0.98), v(0.05, 0.9, 0.05), iron);
			}
		}
	}
	// Pitched slate roof and a chimney on the party wall.
	let pitch: f32 = 1.8;
	let slope = pitch.atan2(b);
	for e in [-1., 1.] {
		q.rot(
			v(0., roof + pitch * 0.5, e * b * 0.5),
			v(2. * a, 0.2, b.hypot(pitch) + 0.3),
			Quat::from_rotation_x(e * slope),
			slate,
		);
		for i in 0..3 {
			let f = 1. - (i as f32 + 0.5) / 3.;
			q.block(
				v(e * (a - 0.1), roof + pitch * (i as f32 + 0.5) / 3., 0.),
				v(0.2, pitch / 3., 2. * b * f),
				if far { lot.tone } else { wall },
			);
		}
	}
	q.block(v(a - 0.6, roof + 1.6, 0.4), v(0.9, 3.2, 1.4), if far { lot.tone } else { wall });
	if !far {
		for e in [-0.3, 0.3] {
			q.cylinder(v(a - 0.6, roof + 3.45, 0.4 + e), 0.16, 0.5, tile(0xa85a3a));
		}
	}
}
