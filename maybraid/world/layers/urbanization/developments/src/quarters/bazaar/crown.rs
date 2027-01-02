//! Saffron merchant houses, stalls and vaults for a stepped trading quarter.
//! Each house is about 7.6 m wide and 8 m deep, with its shop facing +Z.
use super::*;

pub(in crate::quarters) struct Merchants {
	plan: ExchangePlan,
	distant: bool,
}

impl Merchants {
	pub const STOREY: f32 = RISE;

	pub fn new(distant: bool) -> Self {
		Self { plan: ExchangePlan { houses: Vec::new() }, distant }
	}

	pub fn add(
		&mut self,
		q: &mut Quarter,
		at: Vec3,
		yaw: f32,
		width: f32,
		levels: u8,
		passage: bool,
		h: SeededHash,
	) {
		let house = House {
			at,
			yaw,
			width,
			levels: levels.clamp(1, 4),
			front: if passage { Front::Passage } else { Front::Shop },
			trade: (h.unit(605) * 99.) as u8,
			bridge: false,
		};
		if self.distant {
			let top = f32::from(house.levels) * RISE;
			let plaster = PLASTERS[(h.unit(3) * 5.99) as usize];
			let dye = DYES[(h.unit(13) * 5.99) as usize];
			q.section(at, yaw, |q| {
				q.block(Vec3::Y * top * 0.5, vec3(width, top, 7.6), plaster);
				q.block(vec3(0., 1.6, 3.8), vec3(width - 2.4, 3.2, 0.2), 0x5a3a2c);
				for j in 1..house.levels {
					q.block(
						vec3(0., f32::from(j) * RISE + 2., 3.85),
						vec3(width - 1.2, 1.8, 0.3),
						dye,
					);
				}
				q.block(Vec3::Y * (top + 0.3), vec3(width + 0.2, 0.6, 7.9), 0xc99a6c);
				if h.unit(47) <= 0.35 {
					q.ball(vec3(0., top + 1., -0.6), vec3(2.2, 2.4, 2.2), dye);
				} else {
					q.rot(
						Vec3::Y * (top + 2.2),
						vec3(width - 1.4, 0.12, 3.6),
						Quat::from_rotation_z(0.18),
						dye,
					);
				}
			});
			return;
		}
		q.section(at, yaw, |q| merchant_house(q, h, house));
		self.plan.houses.push(house);
	}

	pub fn finish(self, q: &mut Quarter) {
		if !self.distant && !self.plan.houses.is_empty() {
			q.exchange = Some(Box::new(self.plan));
		}
	}
}

pub(in crate::quarters) fn booth(q: &mut Quarter, h: SeededHash, index: usize) {
	stall(q, h, index);
}

/// One 5 m bay of the covered market, 9.6 m between its columns.
pub(in crate::quarters) fn bay(q: &mut Quarter, index: u32, distant: bool) {
	if distant {
		q.vault(Vec3::Y * 3.8, vec3(9.8, 4.9, 5.), 0xc9a27a);
		for s in [-1., 1.] {
			q.block(vec3(s * 4.78, 1.9, 2.5), vec3(0.6, 3.8, 0.6), 0xe9ca93);
		}
	} else {
		vault(q, 0., index);
	}
}

/// Solid domed landmark tower. Keep `r` below 4.
pub(in crate::quarters) fn minaret(q: &mut Quarter, at: Vec3, r: f32, h: f32, distant: bool) {
	if distant {
		q.cone(at + Vec3::Y * (h - 6.) * 0.5, r * 1.24, r * 0.79, h - 6., 0xe69f60);
		q.cylinder(at + Vec3::Y * (h - 1.5), r * 0.95, 9., 0xf3bf74);
		q.cylinder(at + Vec3::Y * (h - 6.), r * 1.1, 0.6, JADE);
		q.ball(at + Vec3::Y * (h + 3. + r * 0.3), vec3(r, r * 1.15, r), JADE);
	} else {
		tower(q, at, r, h);
	}
}

pub(in crate::quarters) fn cupola(q: &mut Quarter, at: Vec3, r: f32, color: u32) {
	dome(q, at, r, color);
}

pub(in crate::quarters) fn lamp(q: &mut Quarter, at: Vec3, ceiling: f32) {
	pendant(q, at, ceiling, 0.8);
}

pub(in crate::quarters) fn wares(q: &mut Quarter, kind: u8, at: Vec3, seed: u32) {
	goods(q, kind % 4, at, seed);
}

pub(in crate::quarters) fn bolts(q: &mut Quarter, at: Vec3, k: usize, n: usize) {
	textiles(q, at, k, n);
}
