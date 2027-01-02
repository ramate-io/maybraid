//! Liminal infill for the spaces left between developments.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorksUse {
	/// Benches, a lamp and a tree on a small square.
	Rest,
	/// A food kiosk with tables.
	Kiosk,
	/// Fenced service yard with stores.
	Service,
	/// Walled park with paths and a pond.
	Park,
	/// Allotment beds and sheds.
	Allotment,
	/// A single detached cottage in its garden.
	Cottage,
	/// A lone repair shed.
	Shed,
}

/// Local -Z faces the adjoining street.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorksLot {
	pub at: Vec3,
	pub yaw: f32,
	pub half: Vec2,
	pub seed: u32,
	pub kind: WorksUse,
}

impl WorksLot {
	pub fn build(self, q: &mut Quarter) {
		q.lowest_floor = q.lowest_floor.min(self.at.y - 1.);
		let mut k = Kit { q, far: false, h: SeededHash::new(self.seed), seed: self.seed };
		let (x, z) = (self.half.x, self.half.y);
		k.at(self.at, self.yaw, |k| {
			let green =
				matches!(self.kind, WorksUse::Park | WorksUse::Allotment | WorksUse::Cottage);
			k.slab(
				-x,
				x,
				-z,
				z,
				0.,
				5.,
				if green {
					LAWN
				} else if self.kind == WorksUse::Service {
					APRON
				} else {
					SETTS
				},
			);
			match self.kind {
				WorksUse::Rest => {
					k.planter(v(0., 0., z * 0.3), (x.min(z) * 0.3).clamp(0.8, 2.));
					if x > 4. {
						k.bench(v(-x * 0.55, 0., 0.), -FRAC_PI_2);
						k.bench(v(x * 0.55, 0., 0.), FRAC_PI_2);
					}
					k.post_lamp(v(x - 1., 0., -z + 1.));
				}
				WorksUse::Kiosk => {
					let h = k.h;
					let id = self.seed as usize % 6;
					k.q.section(v(0., 0., z - 2.2), PI, |q| bazaar::booth_front(q, h, id));
					if x > 6. && z > 6. {
						k.q.section(v(0., 0., -z * 0.4), 0., |q| {
							furniture::table(q);
							furniture::benches(q);
							furniture::meal(q);
						});
					}
					k.post_lamp(v(-x + 1., 0., -z + 1.));
				}
				WorksUse::Service => {
					let n = ((x * 2. - 2.) / 4.).floor().max(1.) as usize;
					for i in 0..n {
						let cx = -x + 2.5 + i as f32 * 4.;
						if z > 4. && k.u(i as u32) < 0.75 {
							let levels = 1 + (k.u(50 + i as u32) * 1.9) as usize;
							k.crate_stack(v(cx, 0., z - 3.8), 100 + i as u32 * 9, levels);
						}
					}
					k.span(v(-x, 0., z - 0.3), v(x, 2.4, z), IRON);
				}
				WorksUse::Park => park(k, x, z),
				WorksUse::Allotment => allotment(k, x, z),
				WorksUse::Cottage => {
					homes::cottage(k, -z + 4.);
					k.paint(-1., 1., -z, -z + 4., 0., SETTS);
					k.tree(v(x - 2.5, 0., z - 2.5));
					k.tree(v(-x + 2.5, 0., z - 3.));
					for s in [-1., 1.] {
						k.b(
							v(s * (x * 0.5 + 0.7), 0.5, -z + 0.6),
							v(x - 1.6, 1., 0.8),
							matte(0x4e6e3a),
						);
					}
				}
				WorksUse::Shed => {
					let (w, d) = ((x - 1.5).min(6.), (z - 2.).min(6.));
					let c = v(0., 0., 1.);
					k.wall_x(-w, w, c.z - d, 0.3, 0., 4.5, &[(0., 1.8, 3.2)], BRICK);
					k.wall_x(-w, w, c.z + d, 0.3, 0., 4.5, &[], BRICK);
					for s in [-1., 1.] {
						k.wall_z(c.z - d, c.z + d, s * w, 0.3, 0., 4.5, &[], BRICK);
					}
					k.q.vault(c + Vec3::Y * 4.5, v(w * 2. + 0.6, 2.2, d * 2. + 0.6), TEAL);
					k.b(c + v(0., 0.5, d - 1.2), v(w * 1.4, 1., 1.2), TIMBER);
					k.q.cylinder(c + v(w - 1.2, 5., d - 1.), 0.5, 10., IRON);
					k.b(c + v(0., 3.7, -d - 0.2), v(4.4, 0.6, 0.2), SAFETY);
					for s in [-1., 1.] {
						k.b(c + v(s * (w + 0.16), 2.6, 0.), v(0.1, 1.6, d), GLASS);
					}
				}
			}
		});
	}
}

fn park(k: &mut Kit, x: f32, z: f32) {
	k.paint(-1.6, 1.6, -z, z, 0., SETTS);
	k.paint(-x, x, -1.6, 1.6, 0., SETTS);
	// Low boundary wall open at the four path mouths.
	for s in [-1., 1.] {
		k.wall_x(-x, x, s * (z - 0.3), 0.5, 0., 0.9, &[(0., 2.2, 1.)], BRICK);
		k.wall_z(-z, z, s * (x - 0.3), 0.5, 0., 0.9, &[(0., 2.2, 1.)], BRICK);
	}
	let pond = (k.seed % 4) as usize;
	for (i, (sx, sz)) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)].into_iter().enumerate() {
		let c = v(sx * x * 0.5, 0., sz * z * 0.5);
		let r = (x.min(z) * 0.5 - 3.).max(1.5);
		if i == pond {
			k.q.cylinder(c + Vec3::Y * 0.2, r, 0.4, BONE);
			k.q.cylinder(c + Vec3::Y * 0.42, r - 0.5, 0.05, WATER);
			k.q.cylinder(c + Vec3::Y * 1.2, 0.4, 2., COPPER);
			k.q.cone(c + Vec3::Y * 2.3, 0.5, 1.4, 0.5, COPPER);
		} else if i == (pond + 3) % 4 && r > 3.5 {
			// Bandstand.
			k.q.cylinder(c + Vec3::Y * 0.1, 3.6, 0.2, CONCRETE);
			for j in 0..6 {
				let a = j as f32 * TAU / 6.;
				k.b(c + v(a.sin() * 3.2, 1.7, a.cos() * 3.2), v(0.2, 3.4, 0.2), IRON);
			}
			k.q.cone(c + Vec3::Y * 4.4, 4.4, 0.3, 2.2, TEAL);
		} else {
			for j in 0..4 {
				let a = j as f32 * FRAC_PI_2 + k.u(10 + i as u32) * 3.;
				k.tree(c + v(a.sin(), 0., a.cos()) * r * 0.7);
			}
			k.q.ball(c + Vec3::Y * 0.4, v(1.6, 0.8, 1.6), matte(0x8a9a4a));
		}
		k.bench(v(sx * x * 0.5, 0., sz * 2.6), if sz > 0. { 0. } else { PI });
	}
	k.post_lamp(v(2.4, 0., 2.4));
	k.post_lamp(v(-2.4, 0., -2.4));
	if z > 8. {
		k.stroll(v(0., 0., -z + 2.), v(0., 0., z - 2.), 0.7);
	}
}

fn allotment(k: &mut Kit, x: f32, z: f32) {
	k.paint(-1.2, 1.2, -z, z, 0., SETTS);
	let rows = ((z * 2. - 4.) / 6.).floor().max(1.) as usize;
	for i in 0..rows {
		let cz = -z + 5. + i as f32 * 6.;
		for s in [-1., 1.] {
			let key = i as u32 * 2 + u32::from(s > 0.);
			let w = x - 4.;
			let cx = s * (2. + w * 0.5);
			if k.u(key) < 0.18 {
				k.b(v(cx, 1.2, cz), v(3., 2.4, 2.6), TIMBER);
				k.q.rot(
					v(cx, 2.6, cz),
					v(3.6, 0.15, 3.2),
					Quat::from_rotation_x(0.15),
					k.pick(key + 30, &[TEAL, RUST, SLATE]),
				);
				continue;
			}
			k.b(v(cx, 0.15, cz), v(w, 0.3, 4.), matte(0x6b4a32));
			let crop = k.pick(key + 60, &[0x6f9a3e, 0x4f7a3a, 0xa8a040, 0x8a5a6a]);
			for j in 0..3 {
				k.b(v(cx, 0.5, cz - 1.3 + j as f32 * 1.3), v(w - 0.8, 0.45, 0.6), matte(crop));
			}
		}
	}
	for s in [-1., 1.] {
		k.wall_x(-x, x, s * (z - 0.2), 0.15, 0., 1.1, &[(0., 1.6, 2.)], TIMBER);
		k.wall_z(-z, z, s * (x - 0.2), 0.15, 0., 1.1, &[], TIMBER);
	}
}
