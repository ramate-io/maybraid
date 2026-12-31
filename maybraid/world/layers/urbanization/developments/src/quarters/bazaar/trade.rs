//! Brass measure, strung lamps, fired vessels and dyed cloth. Shapes
//! are shared by the street counters and the merchants' workrooms.
use super::*;

pub(super) const GOLD: u32 = brass(0xd49d50);
pub(super) const DARK: u32 = alloy(0x3d3339);
pub(super) const CEDAR: u32 = wood(0x663a30);
pub(super) const fn linen(c: u32) -> u32 {
	Finish::Linen.tint(c)
}

pub(super) fn ware(q: &mut Quarter, shape: Ware, foot: Vec3, r: f32, height: f32, finish: u32) {
	q.instance(Form::Ware(shape), foot, vec3(r, height, r), Quat::IDENTITY, finish);
}
pub(super) fn pendant(q: &mut Quarter, at: Vec3, ceiling: f32, s: f32) {
	let p = |x, y, z| at + vec3(x, y, z) * s;
	q.beam(p(0., 0.41, 0.), vec3(at.x, ceiling, at.z), 0.025 * s, DARK);
	ware(q, Ware::Lamp, p(0., -0.4, 0.), 0.193 * s, 0.78 * s, glow(0xffab56));
	q.cone(p(0., 0.36, 0.), 0.18 * s, 0.065 * s, 0.26 * s, GOLD);
	q.cone(p(0., -0.39, 0.), 0.043 * s, 0.23 * s, 0.19 * s, brass(0x9f613a));
	q.instance(
		Form::Arcade(Arcade::Cage),
		p(0., -0.01, 0.),
		vec3(0.48, 0.58, 0.48) * s,
		Quat::IDENTITY,
		DARK,
	);
	q.torus(p(0., -0.18, 0.), 0.235 * s, 0.022 * s, Quat::IDENTITY, GOLD);
	q.beam(p(0., -0.47, 0.), p(0., -0.69, 0.), 0.024 * s, GOLD);
	q.batter(p(0., -0.7, 0.), vec3(0.094, 0.13, 0.094) * s, 0.35, glaze(JADE));
}

pub(super) fn textiles(q: &mut Quarter, p: Vec3, k: usize, n: usize) {
	for i in 0..n {
		let c = DYES[(k + i / 2) % 6];
		q.section(
			p + vec3(0.021 * (i as f32).sin(), 0.069 + i as f32 * 0.129, 0.),
			0.12 * (k as f32 + i as f32 * 1.8).sin(),
			|q| {
				q.instance(
					Form::Palm(PalmSkin::Cushion),
					Vec3::ZERO,
					vec3(0.76, 0.14, 0.61),
					Quat::IDENTITY,
					linen(c),
				);
				q.block(vec3(-0.18, 0., 0.), vec3(0.055, 0.137, 0.612), linen(0xeac489));
			},
		);
	}
}
pub(super) fn goods(q: &mut Quarter, kind: u8, base: Vec3, seed: u32) {
	let h = SeededHash::new(seed);
	match kind {
		0 => {
			for (i, c) in [0xa63726, 0xd78422, 0x703344, 0xb05622, 0x858139].into_iter().enumerate()
			{
				let v = h.unit(i as u32);
				let p = base + vec3((i as f32 - 2.) * 0.63, 0., 0.21 * v - 0.12);
				let r = 0.265 + v * 0.05;
				let y = 0.17 + 0.12 * h.unit(22 + i as u32);
				ware(
					q,
					Ware::Dish,
					p,
					r,
					y,
					if i % 2 == 0 { brass(0xa56837) } else { Finish::Enamel.tint(0x365860) },
				);
				q.section(p + Vec3::Y * y * 0.89, v * TAU, |q| {
					ware(q, Ware::Spice, Vec3::ZERO, r * 0.93, 0.14 + v * 0.27, c)
				});
				if i == 1 || i == 4 {
					q.beam(
						p + vec3(0., y + 0.06, 0.),
						p + vec3(-0.16, y + 0.47, 0.11),
						0.033,
						GOLD,
					);
				}
			}
		}
		1 => {
			for i in 0..6 {
				let v = h.unit(i + 33);
				let p = base + vec3((i as f32 - 2.5) * 0.52, 0., 0.26 * (i % 2) as f32 - 0.14);
				let height = 0.42 + 0.52 * v;
				let neck = i % 3 != 0;
				let c = [JADE, 0xc99856, 0x3b7082, 0x9a4d32, 0x314551, LIME][i as usize];
				ware(
					q,
					if neck { Ware::Flask } else { Ware::Storage },
					p,
					0.19 + 0.055 * v,
					height,
					Finish::Enamel.tint(c),
				);
				if neck {
					q.cylinder(p + Vec3::Y * (0.91 * height), 0.079, 0.041, GOLD);
				}
			}
		}
		_ => {
			for i in 0..4 {
				textiles(
					q,
					base + Vec3::X * (i as f32 - 1.5) * 0.81,
					i as usize,
					2 + (h.unit(i) * 3.) as usize,
				);
			}
		}
	}
}
pub(super) fn stall(q: &mut Quarter, h: SeededHash, index: usize) {
	let trade = index % 3;
	let dye = [MADDER, JADE, INDIGO, 0xaa572c, 0x674059, 0x29545b]
		[(index + 3 * usize::from(h.unit(3) > 0.5)) % 6];
	let height = 3.25 + 0.23 * h.unit(37);
	for side in [-1., 1.] {
		let x = 1.89 * side;
		for (z, y) in [(-1.28, height), (1.64, height - 0.46)] {
			q.block(vec3(x, y * 0.5, z), vec3(0.094, y, 0.094), CEDAR);
			q.block(vec3(x, 0.23, z), vec3(0.17, 0.46, 0.17), DARK);
			q.block(vec3(x, y - 0.46, z), vec3(0.117, 0.071, 0.117), GOLD);
		}
		q.beam(vec3(x, height - 0.06, -1.30), vec3(x, height - 0.59, 1.75), 0.088, CEDAR);
	}
	q.block(vec3(0., height - 0.58, 1.66), vec3(4.04, 0.096, 0.102), CEDAR);
	q.instance(
		Form::Awning,
		Vec3::Y * height,
		Vec3::ONE,
		Quat::IDENTITY,
		Finish::Brocade.tint(dye),
	);
	q.block(vec3(0., 1.52, -1.24), vec3(3.81, 3.04, 0.11), CEDAR);
	q.block(vec3(0., 1.84, -1.16), vec3(3.34, 2.19, 0.05), linen(dye));
	q.batter(vec3(0., 0.45, 1.), vec3(3.53, 0.90, 0.83), 0.94, CEDAR);
	q.batter(vec3(0., 0.91, 1.), vec3(3.82, 0.13, 1.), 0.98, wood(0x432c2a));
	q.block(vec3(0., 0.85, 1.50), vec3(3.71, 0.042, 0.028), GOLD);
	// One short runner leaves the joinery and feet visible.
	let run = if index % 2 == 0 { -0.57 } else { 0.68 };
	q.block(vec3(run, 0.521, 1.53), vec3(1.38, 0.81, 0.034), cloth(dye));
	for x in [-1.49, 1.49] {
		q.block(vec3(x, 0.45, 1.43), vec3(0.14, 0.88, 0.13), DARK);
		q.block(vec3(x, 0.66, 1.5), vec3(0.15, 0.057, 0.035), GOLD);
	}
	q.group(Detail::Hall, |q| {
		for row in 0..2 {
			let y = 0.95 + row as f32 * 0.81;
			q.block(vec3(0., y, -0.81), vec3(3.55, 0.094, 0.66), CEDAR);
			for i in 0..6 {
				let v = h.unit(101 + row * 8 + i);
				if v < 0.15 {
					continue;
				}
				let x = (i as f32 - 2.5) * 0.56;
				let pos = vec3(x, y + 0.047, -0.78);
				if trade == 2 {
					if i < 4 {
						textiles(
							q,
							vec3((i as f32 - 1.5) * 0.83, pos.y, pos.z),
							i as usize,
							2 + row as usize,
						);
					}
					continue;
				}
				let c = [0x91532f, 0x23505a, 0xc18d62, 0x6e3236][(v * 3.99) as usize];
				ware(
					q,
					if row == 0 { Ware::Storage } else { Ware::Flask },
					pos,
					0.175 + 0.066 * v,
					0.32 + v * 0.36,
					Finish::Enamel.tint(c),
				);
			}
		}
		goods(q, trade as u8, vec3(0., 0.979, 1.), (h.unit(83) * 65535.) as u32);
	});
}
