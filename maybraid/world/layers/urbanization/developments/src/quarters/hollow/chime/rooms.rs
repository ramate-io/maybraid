//! Both wings of a merchant household have street doors. Customers use
//! the shop, deliveries use the store. Upstairs they share one kitchen.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Program {
	Ordinary,
	Kitchen,
	Chamber,
	Studio,
}
pub(super) fn program(p: &HollowPlan, id: HollowRoom) -> Program {
	let i = id.0 as usize;
	let pattern = p.chime.unwrap();
	if pattern.house(i) {
		if i % 2 == 1 {
			Program::Kitchen
		} else {
			Program::Chamber
		}
	} else if !pattern.classic && p.home(id).lofts(p.hash(id)).0 > 0 && p.hash(id).unit(1372) < 0.23
	{
		Program::Studio
	} else {
		Program::Ordinary
	}
}

pub(super) fn furnish(q: &mut Quarter, p: &HollowPlan, id: HollowRoom, usage: Program) {
	let h = p.home(id);
	let k = p.hash(id);
	let trade = p.trade(id);
	if usage == Program::Ordinary {
		confluence::fit(q, h, Style::Ridge, k, trade);
		return;
	}
	if usage == Program::Chamber {
		// Tall stores down one side leave a straight delivery aisle to
		// the bench between the two addresses.
		q.group(Detail::Hall, |q| {
			for j in -1..=1 {
				let z = j as f32 * 1.12;
				let x = (0.51 - h.a) * h.side;
				for dx in [-0.285, 0.285] {
					q.block(v(x + dx, 1.12, z - 0.54), v(0.061, 2.22, 0.065), POST);
				}
				for y in [0.24, 0.89, 1.54, 2.13] {
					q.block(v(x, y, z), v(0.68, 0.069, 1.12), WOOD);
					if y > 2. {
						continue;
					}
					if j == 0 || y < 0.4 {
						q.block(v(x, y + 0.218, z), v(0.58, 0.37, 0.91), wood(0x945332));
						for dz in [-0.32, 0.32] {
							q.block(v(x, y + 0.218, z + dz), v(0.593, 0.383, 0.054), RIM);
						}
					} else {
						for t in [-0.24, 0.24] {
							shop::stock(q, v(x, y + 0.036, z + t), trade, k);
						}
					}
				}
			}
		});
		confluence::living_floor(q, h, Style::Ridge, k, trade);
		// Half screens at the ends of the bed. Keep the connecting
		// gallery visible from the stair.
		q.group(Detail::Fittings, |q| {
			for z in [-1.22, 1.] {
				let x = h.side * (0.61 - h.a);
				q.block(v(x, EAVES + 0.87, z), v(0.96, 1.74, 0.065), POST);
				q.block(v(x, EAVES + 1.01, z), v(0.85, 1.24, 0.083), cloth(0xb98055));
				for j in -2..=2 {
					q.block(v(x + j as f32 * 0.16, EAVES + 1.01, z), v(0.031, 1.31, 0.093), POST);
				}
			}
		});
		return;
	}
	confluence::shop_floor(q, h, k, trade);
	q.group(Detail::Hall, |q| {
		q.section(Vec3::Y * EAVES, 0., |q| {
			let x = (0.59 - h.a) * h.side;
			let s = h.side;
			q.block(v(-0.67 * s, 0.012, 0.), v(1.01, 0.024, 2.84), Finish::Brocade.tint(0x875146));
			if usage == Program::Kitchen {
				let hearth = v(x, 0., 0.87);
				q.block(hearth + Vec3::Y * 0.36, v(0.86, 0.72, 1.6), stone(0x9c5842));
				q.block(hearth + Vec3::Y * 0.742, v(0.91, 0.066, 1.68), TILE);
				q.section(hearth + Vec3::Y * 0.776, -s * FRAC_PI_2, |q| {
					q.batter(v(0., 0.29, 0.), v(1.42, 0.58, 0.78), 0.86, stone(0xc0784c));
					q.batter(v(0., 0.79, 0.08), v(1.23, 0.44, 0.57), 0.52, stone(0xd2a676));
					q.block(v(0., 0.2, -0.385), v(0.69, 0.4, 0.072), matte(0x392322));
					q.arc(
						v(0., 0.2, -0.436),
						v(0.48, 0.34, 0.067),
						Quat::IDENTITY,
						180,
						73,
						wood(0x694030),
					);
					for j in -2..=2 {
						q.rock(
							v(j as f32 * 0.116, 0.053, -0.451),
							v(0.086, 0.042, 0.046),
							Quat::IDENTITY,
							matte(0xd97736),
						);
					}
				});
				let table = v(x, 0., -0.94);
				for t in [-0.52, 0.52] {
					q.block(table + v(0., 0.324, t), v(0.6, 0.648, 0.095), POST);
				}
				q.block(table + Vec3::Y * 0.69, v(0.84, 0.088, 1.39), WOOD);
				for t in [-0.33, 0.33] {
					shop::stock(q, table + v(0., 0.735, t), if t < 0. { 0 } else { 1 }, k);
				}
				q.block(v(0.22 * s, 0.23, 0.6), v(0.23, 0.46, 1.98), POST);
				q.block(v(0.22 * s, 0.49, 0.6), v(0.28, 0.08, 2.02), cloth(0x386466));
			} else {
				// A cutter's long bench and rails for lengths of cloth.
				q.block(v(x, 0.38, 0.), v(0.76, 0.76, 2.85), POST);
				q.block(v(x, 0.79, 0.), v(0.93, 0.09, 3.15), WOOD);
				for y in [1.14, 1.88] {
					q.block(v(x - 0.24 * s, y, 0.), v(0.11, 0.082, 3.26), POST);
				}
				for i in -2..=2 {
					let z = i as f32 * 0.58;
					let tint =
						cloth([0x3d5e60, 0x9c4436, 0xd5aa6b, 0x664452, 0x598988][(i + 2) as usize]);
					let drop = 0.48 + k.unit((611 + i) as u32) * 0.42;
					q.block(v(x - 0.17 * s, 1.9 - drop / 2., z), v(0.039, drop, 0.49), tint);
					q.block(v(x - 0.14 * s, 1.98 - drop, z), v(0.029, 0.054, 0.49), IVORY);
					q.block(v(x, 0.87, z), v(0.54, 0.066, 0.45), tint);
				}
			}
		})
	});
}

pub(super) fn views(q: &mut Quarter, p: &HollowPlan) {
	for id in p.rooms() {
		let h = p.home(id);
		let name = match program(p, id) {
			Program::Ordinary => continue,
			Program::Chamber => "chamber",
			Program::Kitchen => "kitchen",
			Program::Studio => "studio",
		};
		if q.views.iter().any(|v| v.name == name) {
			continue;
		}
		q.view(
			name,
			h.world(-0.48, EAVES + 1.46, 0.46 - h.b),
			h.world(-1.39, EAVES + 1., 0.54),
			1.46,
		);
		if name == "chamber" {
			q.view("stores", h.world(-0.44, 1.58, 0.42 - h.b), h.world(-1.38, 1.1, 0.6), 1.51);
			q.view(
				"merchant",
				h.world(-0.67, 1.58, h.b - 0.8),
				h.world(-0.67, 1.21, h.b + 2. * h.court + 0.8),
				1.44,
			);
		}
	}
}
