//! A house keeps its street pose and trade. Only nearby rooms expand
//! into flights, furniture, work lights and stock.
use super::*;

pub(super) const RISE: f32 = 3.95;
#[derive(Debug, PartialEq, Clone, Copy)]
pub(super) enum Front {
	Shop,
	Passage,
	Yard,
}
#[derive(Debug, PartialEq, Clone, Copy)]
pub(super) struct House {
	pub at: Vec3,
	pub yaw: f32,
	pub width: f32,
	pub levels: u8,
	pub trade: u8,
	pub bridge: bool,
	pub front: Front,
}
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct ShopFloor {
	lot: u8,
	level: u8,
}
#[derive(Debug, PartialEq)]
pub struct ExchangePlan {
	pub(super) houses: Vec<House>,
}
impl ExchangePlan {
	pub const LIMIT: usize = 8;
	pub fn floors(&self) -> impl Iterator<Item = ShopFloor> + '_ {
		self.houses.iter().enumerate().flat_map(|(lot, h)| {
			(0..h.levels).map(move |level| ShopFloor { lot: lot as u8, level })
		})
	}
	pub fn select(&self, eye: Vec3, previous: &[ShopFloor]) -> Vec<ShopFloor> {
		let mut near = Vec::with_capacity(Self::LIMIT + 1);
		for (lot, h) in self.houses.iter().enumerate() {
			let p = Quat::from_rotation_y(-h.yaw) * (eye - h.at);
			let horizontal = (p.x.abs() - h.width * 0.5).max(0.).powi(2)
				+ ((p.z - 0.22).abs() - 4.05).max(0.).powi(2);
			if horizontal > 22. * 22. {
				continue;
			}
			for level in 0..h.levels {
				let key = ShopFloor { lot: lot as u8, level };
				let dy = ((level as f32 + 0.5) * RISE - p.y).abs();
				let distance = horizontal + (dy - RISE * 0.5).max(0.).powi(2);
				if distance > 22. * 22. || (distance > 18. * 18. && !previous.contains(&key)) {
					continue;
				}
				let i = near.partition_point(|&(d, _)| d <= distance);
				if i < Self::LIMIT {
					near.insert(i, (distance, key));
					near.truncate(Self::LIMIT);
				}
			}
		}
		near.into_iter().map(|(_, id)| id).collect()
	}
	pub fn detail(&self, id: ShopFloor) -> Quarter {
		let h = self.houses[id.lot as usize];
		let mut q = Quarter {
			origin: h.at + Vec3::Y * RISE * id.level as f32,
			rotation: Quat::from_rotation_y(h.yaw),
			..Quarter::default()
		};
		q.landings.push(Landing {
			at: q.origin,
			rotation: q.rotation,
			level: id.level,
			levels: h.levels,
			rise: RISE,
			stairs: Stairs::Shop { width: h.width },
		});
		h.fit(&mut q, id.level);
		q
	}
}
impl House {
	pub(super) fn layout(self, level: u8) -> u8 {
		// Independent rotations through the households break up repeated
		// stacks of the same trade. No per-floor records are needed.
		let phase = if self.at.x < 0. { 3 } else { 5 };
		(self.trade + phase * level) % 7
	}
	fn alcove(self, q: &mut Quarter, layout: u8, dye: u32) {
		// The stair return on the west stays open. Light filters through
		// a cedar screen into a narrow workroom along the outside wall.
		let split = if layout == 5 { -0.29 } else { 0.11 };
		q.group(Detail::Workroom, |q| {
			for z in [-2.58, 0.92] {
				q.block(vec3(split, 1.83, z), vec3(0.14, 3.66, 0.17), CEDAR);
			}
			q.block(vec3(split, 0.45, -0.83), vec3(0.14, 0.9, 3.5), wood(0x764131));
			q.block(vec3(split, 2.96, -0.83), vec3(0.18, 0.12, 3.62), GOLD);
			for i in 0..7 {
				q.rot(
					vec3(split, 1.93, -2.33 + i as f32 * 0.5),
					vec3(0.07, 2.03, 0.37),
					Quat::from_rotation_y(0.56),
					CEDAR,
				);
			}
			q.block(vec3(2.99, 1.8, -0.81), vec3(0.07, 2.65, 3.83), cloth(dye));
		});
		q.group(Detail::Fittings, |q| {
			match layout {
				4 => {
					// A pair of day beds faces a narrow shared aisle.
					for z in [-2.48, 0.47] {
						q.block(vec3(1.56, 0.27, z), vec3(2.29, 0.54, 1.08), CEDAR);
						q.instance(
							Form::Palm(PalmSkin::Cushion),
							vec3(1.56, 0.64, z),
							vec3(2.33, 0.22, 1.08),
							Quat::IDENTITY,
							linen(LIME),
						);
						q.block(vec3(1.93, 0.77, z), vec3(1.34, 0.07, 1.1), cloth(dye));
					}
				}
				5 => {
					// Long cutting table and a rack of bolts.
					q.section(vec3(2., 0., -0.85), FRAC_PI_2, |q| {
						furniture::table(q);
						for i in 0..3 {
							textiles(q, vec3(i as f32 - 1., 0.93, 0.), i, 3);
						}
					});
				}
				_ => {
					q.block(vec3(2.39, 0.52, -0.74), vec3(0.96, 1.04, 3.46), CEDAR);
					q.block(vec3(2.39, 1.07, -0.74), vec3(1.12, 0.08, 3.52), marble(LIME));
					for i in 0..4 {
						ware(
							q,
							Ware::Flask,
							vec3(2.34, 1.11, i as f32 * 0.74 - 1.82),
							0.24,
							0.62,
							glaze(if i % 2 == 0 { JADE } else { MADDER }),
						);
					}
				}
			}
		});
	}

	pub(super) fn deck(self, q: &mut Quarter, j: u8) {
		let y = j as f32 * RISE - 0.12;
		let w = self.width;
		if j == self.levels && !self.bridge {
			q.block(vec3(0., y, 0.22), vec3(w + 0.15, 0.24, 8.1), CEDAR);
			return;
		}
		// The well is always on the left. Return along the aisle at its
		// open side, clear of the sales counter and the sleeping alcove.
		q.block(vec3(0.94, y, 0.22), vec3(w - 1.88, 0.24, 8.1), CEDAR);
		let x = -w * 0.5 + 0.94;
		for (z, length) in [(-3.18, 1.3), (3.385, 1.77)] {
			q.block(vec3(x, y, z), vec3(1.88, 0.24, length), CEDAR);
		}
	}
	pub(super) fn fit(self, q: &mut Quarter, level: u8) {
		let rim = self.width * 0.5;
		let flight = level + 1 < self.levels || self.bridge;
		let x = 1.88 - rim;
		let dye = DYES[(self.trade as usize + level as usize) % 6];
		q.group(Detail::Circulation, |q| {
			if level > 0 {
				rail(q, vec3(x, 0., -2.53), vec3(x, 0., 2.50));
				if !flight {
					rail(q, vec3(-rim + 0.31, 0., 2.50), vec3(x, 0., 2.50));
				}
			}
			if flight {
				let step = |k: f32| {
					vec3(-rim + 1.075, RISE * (k + 1.) / 21., 2.50 - (k + 0.5) * 5.03 / 21.)
				};
				for k in 0..21 {
					q.block(
						step(k as f32) - Vec3::Y * 0.105,
						vec3(1.45, 0.21, 5.03 / 21.),
						if k % 7 == 0 { wood(0xb16f45) } else { CEDAR },
					);
				}
				let post = |k| step(k) + vec3(0.70, 0.90, 0.);
				for k in [0., 10., 20.] {
					q.beam(post(k) - Vec3::Y * 0.98, post(k), 0.052, DARK);
				}
				q.beam(post(0.), post(20.), 0.075, GOLD);
			}
		});
		if self.front == Front::Yard {
			q.group(Detail::Workroom, |q| {
				let lamp = vec3(1.59, 2.62, 0.);
				q.light(lamp, 0xffcb87, 4200., 5.);
				pendant(q, lamp, 4.6, 0.81);
				q.block(vec3(2.32, 0.48, 0.), vec3(1.24, 0.96, 3.99), CEDAR);
				q.block(vec3(2.32, 1., 0.), vec3(1.36, 0.12, 4.08), stone(LIME));
			});
			q.group(Detail::Fittings, |q| {
				if self.trade == 1 {
					for (z, r) in [(-1.28, 0.38), (0., 0.52), (1.28, 0.41)] {
						ware(q, Ware::Storage, vec3(-2.51, 0.82, z), r, 1.78 * r, glaze(0xac5832));
					}
				}
				q.section(vec3(2.22, 1.06, 0.), -FRAC_PI_2, |q| {
					goods(q, self.trade, Vec3::ZERO, self.trade as u32)
				});
			});
			return;
		}
		let through = self.front == Front::Passage && level == 0;
		let bay = if through { vec3(1.45, 0., -0.32) } else { vec3(1., 0., -0.45) };
		q.group(Detail::Workroom, |q| {
			q.light(bay + vec3(0., 2.8, 0.88), 0xffcb87, 6000., 6.);
			pendant(q, bay + vec3(0., 2.81, 0.88), 3.71, 0.67);
			if through {
				q.block(vec3(3.16, 1.84, -0.32), vec3(0.06, 3., 3.65), cloth(dye));
				q.block(vec3(-0.43, 0.018, 0.), vec3(1.46, 0.036, 7.03), linen(dye));
				return;
			}
			q.block(bay + vec3(0., 1.82, -2.98), vec3(2.65, 2.91, 0.06), cloth(dye));
			q.block(bay + vec3(0., 3.3, -2.96), vec3(2.96, 0.06, 0.10), GOLD);
			q.block(bay + vec3(0., 0.016, 0.), vec3(3.56, 0.032, 4.41), linen(dye));
			for x in [-1.62, 1.62] {
				q.block(bay + vec3(x, 0.036, 0.), vec3(0.045, 0.015, 4.35), linen(0xe9b462));
			}
		});
		if level > 0 && self.layout(level) >= 4 {
			self.alcove(q, self.layout(level), dye);
			return;
		}
		q.group(Detail::Fittings, |q| {
			q.section(bay, if through { -FRAC_PI_2 } else { 0. }, |q| {
				if level == 0 {
					let kind = self.trade % 5;
					if kind == 4 {
						// Warehouse. A stack of wrapped bolts sits beside a loading bench.
						for i in 0..3 {
							textiles(
								q,
								vec3(-0.95 + i as f32, 0.04, -1.38),
								i as usize,
								5 - i as usize,
							);
						}
						q.block(vec3(0., 0.34, 0.7), vec3(2.84, 0.60, 0.83), CEDAR);
						for i in 0..3 {
							ware(
								q,
								Ware::Storage,
								vec3(i as f32 * 0.63 - 0.64, 0.64, 0.7),
								0.26,
								0.55,
								Finish::Enamel.tint(JADE),
							);
						}
					} else {
						q.batter(vec3(0., 0.48, 0.), vec3(3.16, 0.9, 0.85), 0.95, CEDAR);
						q.block(vec3(0., 0.96, 0.), vec3(3.34, 0.10, 1.04), marble(0xd3aa84));
						if kind == 3 {
							q.section(Vec3::Y * 0.07, 0., furniture::scrolls);
						} else {
							goods(q, kind, vec3(0., 1.01, 0.), self.trade as u32);
						}
						if through {
							return;
						}
						q.block(vec3(0., 1.1, -2.51), vec3(3.27, 0.1, 0.72), CEDAR);
						goods(q, (kind + 1) % 3, vec3(0., 1.15, -2.51), 1 + self.trade as u32);
					}
				} else {
					match self.layout(level) {
						0 => {
							furniture::table(q);
							furniture::benches(q);
							furniture::meal(q);
						}
						1 => {
							q.block(vec3(0., 0.31, -1.07), vec3(2.48, 0.54, 1.73), CEDAR);
							q.instance(
								Form::Palm(PalmSkin::Cushion),
								vec3(0., 0.67, -1.07),
								vec3(2.42, 0.25, 1.69),
								Quat::IDENTITY,
								linen(LIME),
							);
							q.block(vec3(0.47, 0.81, -1.07), vec3(1.35, 0.06, 1.78), cloth(dye));
							q.instance(
								Form::Palm(PalmSkin::Cushion),
								vec3(-0.83, 0.89, -1.07),
								vec3(0.49, 0.22, 1.24),
								Quat::IDENTITY,
								linen(LIME),
							);
							textiles(q, vec3(1., 0.04, 0.77), 2, 3);
						}
						2 => {
							furniture::table(q);
							furniture::scrolls(q);
							furniture::benches(q);
						}
						_ => {
							q.block(vec3(0., 0.24, -1.63), vec3(3., 0.42, 0.91), CEDAR);
							for i in -1..=1 {
								let x = i as f32 * 0.96;
								for (at, size, tilt) in [
									(vec3(x, 0.55, -1.63), vec3(0.96, 0.24, 0.91), 0.),
									(vec3(x, 0.98, -2.), vec3(0.94, 0.84, 0.26), -0.18),
								] {
									q.instance(
										Form::Palm(PalmSkin::Cushion),
										at,
										size,
										Quat::from_rotation_x(tilt),
										linen(dye),
									);
								}
							}
							q.cone(Vec3::Y * 0.28, 0.38, 0.22, 0.46, brass(SUN));
							q.cylinder(Vec3::Y * 0.56, 0.76, 0.10, marble(LIME));
							ware(
								q,
								Ware::Flask,
								Vec3::Y * 0.61,
								0.17,
								0.48,
								Finish::Enamel.tint(JADE),
							);
							for x in [-0.38, 0.38] {
								ware(
									q,
									Ware::Dish,
									vec3(x, 0.61, 0.1),
									0.13,
									0.14,
									Finish::Enamel.tint(LIME),
								);
							}
						}
					}
				}
			})
		});
	}
}
pub(super) fn rail(q: &mut Quarter, a: Vec3, b: Vec3) {
	for t in [0., 0.5, 1.] {
		let p = a.lerp(b, t);
		q.beam(p, p + Vec3::Y * 0.94, 0.063, DARK);
	}
	for (y, r, c) in [(0.37, 0.038, DARK), (0.94, 0.075, GOLD)] {
		q.beam(a + Vec3::Y * y, b + Vec3::Y * y, r, c);
	}
}

#[cfg(test)]
#[path = "checks.rs"]
mod checks;
