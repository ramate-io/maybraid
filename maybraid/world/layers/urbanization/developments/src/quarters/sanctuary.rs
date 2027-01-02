//! Court of the Two Suns. A stair cut into a volcanic plug ends in
//! a high court between drums of unequal age and height.
use super::*;
use bevy_math::{vec3 as v, Vec2};

const IVORY: u32 = 0xead2ad;
const COBALT: u32 = 0x33346b;
const JADE: u32 = 0x317565;
const RED: u32 = 0x9a4434;
const GOLD: u32 = 0xcf9340;
const INK: u32 = 0x282536;
const ASH: [u32; 5] = [0x736257, 0x9c7963, 0xb8916b, 0x826c63, 0xa88c72];

mod ascent;
#[cfg(test)]
mod checks;
pub(super) mod crown;
mod drums;
mod streets;
mod village;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VaneSkin {
	Back,
	Lining,
	Fold,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SunCrown {
	Domes,
	Vanes,
}
impl Quarter {
	pub fn two_suns(seed: u32, crown: SunCrown) -> Self {
		let mut q = Self::default();
		crown.precinct(&mut q, seed);
		q
	}
}
pub(super) fn build(q: &mut Quarter, seed: u32) {
	let crown =
		if SeededHash::new(seed).unit(1487) < 0.5 { SunCrown::Domes } else { SunCrown::Vanes };
	crown.precinct(q, seed);
}
const LIP: u32 = brass(0xe7b470);
const SHADE: u32 = basalt(0x403742);
const OXIDE: u32 = alloy(0x194958);
const BLUE: u32 = tessera(0x154558);
const COURT: f32 = 24.;
const fn vein(c: u32) -> u32 {
	marble(c)
}
// Lay out the two foundations in plan space with the mountain on the
// left. Change banks by moving the anchors, never by reflecting meshes.
#[derive(Clone, Copy)]
struct Site {
	hand: f32,
	axis: f32,
	recess: f32,
	shrine: f32,
	elbow: bool,
}
impl Site {
	fn new(hash: SeededHash) -> Self {
		let elbow = hash.unit(5106) > 0.5;
		Self {
			hand: if hash.unit(5107) < 0.5 { 1. } else { -1. },
			axis: -11.75 - 2.25 * hash.unit(5101),
			recess: 4.8 * hash.unit(5102),
			// Leave space between the round foundation and the return row.
			shrine: 29.5 + hash.unit(5103) * if elbow { 1. } else { 6. },
			elbow,
		}
	}
	fn at(self, x: f32, z: f32) -> Vec3 {
		v(self.hand * x, 0., z)
	}
	fn mount(self) -> Vec3 {
		self.at(self.axis, -30.)
	}
}
pub(super) fn entrance(seed: u32) -> Vec2 {
	Vec2::new(Site::new(SeededHash::new(seed)).mount().x, 67.)
}
impl SunCrown {
	fn precinct(self, q: &mut Quarter, seed: u32) {
		let hash = SeededHash::new(seed);
		q.block(v(0., -2.5, 0.), v(135., 5., 135.), flagstone(0xc8a37b));
		// The windward side of the old precinct ends on a broken rock shelf.
		for i in 0..42 {
			let t = hash.unit(i + 944);
			let x = -61. + i as f32 * 3.;
			q.rock(
				v(x, 0.4, -62.4),
				v(3.45, 1.3 + 3.6 * t, 3.8),
				Quat::from_rotation_x(t * 0.71),
				basalt(ASH[(t * 4.99) as usize]),
			);
		}

		let site = Site::new(hash);
		q.section(site.mount(), 0., |q| mountain(q, hash, self));
		q.section(site.at(33., 4. - site.recess), 0., |q| {
			hall(q);
			q.view("temple", v(1.1, 3.1, 10.5), v(-0.2, 5.25, -6.), 0.99);
		});
		q.section(site.at(site.shrine, -47.), 0., north_court);
		q.section(site.at(0., -site.recess), 0., |q| paving(q, site.hand));
		precinct(q, self, site);
		village::build(q, hash, site);
		q.section(site.at(site.axis, 0.), 0., |q| {
			self.avenue(q, hash);
			q.view("sun-gate", v(0., 1.69, 61.5), v(0., 18., -12.), 1.22);
			q.view("stairs", v(0., 21., -7.), v(0., 35., -32.), 1.24);
			q.view("approach", v(-4., 1.83, 52.), v(6., 25., -10.), 1.19);
		});
		q.view("summit", v(site.hand * 57., 45., 128.), v(-site.hand * 3., 43., -6.), 0.99);
		q.view("district", v(site.hand * 67., 58., 123.), v(-site.hand * 3., 24., -6.), 0.89);
	}
	fn avenue(self, q: &mut Quarter, hash: SeededHash) {
		match self {
			Self::Domes => {
				// A long ceremonial avenue runs past the younger foundation.
				q.block(v(0., 0.035, 43.), v(25., 0.07, 48.), stone(0xe4c69c));
				for s in [-1., 1.] {
					q.block(v(s * 6., 0.08, 43.), v(0.38, 0.03, 48.), stone(COBALT));
					for i in 0..24 {
						q.rot(
							v(s * 5.24, 0.083, 20. + 2. * i as f32),
							v(0.7, 0.03, 0.7),
							Quat::from_rotation_y(PI / 4.),
							stone(RED),
						);
					}
				}
				// Pilgrim shades sail between standing stones, skipping the broken ones.
				for side in [-1., 1.] {
					let x = side * 14.;
					for i in 0..6 {
						let z = 15. + 9. * i as f32;
						let broken =
							hash.unit(200 + i + if side > 0. { 12 } else { 0 }) < 0.18 && i > 0;
						let h = if broken { 3.6 } else { 8.8 };
						let lean = 0.25 * hash.unit(275 + i) - 0.12;
						q.rock(
							v(x, h * 0.43, z),
							v(2.4, h * 0.72, 2.24),
							Quat::from_rotation_z(lean),
							stone(ASH[i as usize % 5]),
						);
						q.cone(v(x, h * 0.5, z), 1.88, 1.1, h, stone(0x83614e));
						if !broken {
							q.torus(
								v(x, h + 0.13, z),
								1.91,
								0.31,
								Quat::from_rotation_z(lean),
								stone(0xb9905d),
							);
							q.ball(v(x, h + 0.43, z), v(2.19, 0.93, 2.27), tile(COBALT));
							q.torus(v(x, h + 0.49, z), 2.19, 0.1, Quat::IDENTITY, glow(0x58daca));
							q.cone(v(x, h + 2.26, z), 0.71, 0.09, 3.3, GOLD);
							if i % 2 == 0
								&& hash.unit(201 + i + if side > 0. { 12 } else { 0 }) >= 0.18
							{
								q.arc_sail(
									v(x, 11.74, z),
									v(x, 11.74, z + 9.),
									2.6,
									2.14,
									cloth(if side > 0. { RED } else { JADE }),
								);
								q.arc_sail(
									v(x, 11.81, z),
									v(x, 11.81, z + 9.),
									0.28,
									2.14,
									cloth(GOLD),
								);
							}
							for j in 0..4 {
								q.rot(
									v(x - side * 2.14, 3. + j as f32 * 1.4, z),
									v(1.71, 0.89, 0.89),
									Quat::from_rotation_x(PI / 4.),
									tile(JADE),
								);
							}
						}
					}
				}
			}
			Self::Vanes => {
				// A long ceremonial avenue runs past the younger foundation.
				q.block(v(0., 0.035, 43.), v(25., 0.07, 48.), flagstone(0xe4c69c));
				for s in [-1., 1.] {
					q.block(v(s * 6., 0.08, 43.), v(0.38, 0.03, 48.), tessera(COBALT));
					q.block(v(s * 5.69, 0.079, 43.), v(0.21, 0.026, 48.), tessera(JADE));
					q.block(v(s * 0.44, 0.079, 46.3), v(0.065, 0.027, 41.4), brass(GOLD));
				}
				// Cut standing stones serve as shade anchors. The copper saddle
				// protects the fabric from the rough edge of the quarried basalt.
				for side in [-1., 1.] {
					let x = side * 14.;
					for bay in 0..3 {
						let z = 14. + bay as f32 * 17.;
						let high = 8.2 + hash.unit(200 + bay) * 2.4;
						for (dz, h) in [(0., high), (10., high - 1.35)] {
							q.batter(
								v(x, h * 0.5, z + dz),
								v(3.2, h, 2.18),
								0.45,
								basalt(0x60464a),
							);
							q.batter(
								v(x - side * 0.24, h * 0.55, z + dz),
								v(1.55, h * 1.1, 2.33),
								0.55,
								vein(0xc7946a),
							);
							q.block(v(x, h * 0.93, z + dz), v(1.87, 0.8, 2.4), tessera(COBALT));
							q.block(v(x, h * 1.1, z + dz), v(1.93, 0.17, 2.55), brass(GOLD));
						}
						let a = v(x, high * 1.1, z);
						let b = v(x, (high - 1.35) * 1.1, z + 10.);
						q.arc_sail(a, b, 3.8, 1.86, cloth(if side > 0. { RED } else { JADE }));
						q.arc_sail(
							a + Vec3::Y * 0.035,
							b + Vec3::Y * 0.035,
							0.18,
							1.86,
							cloth(IVORY),
						);
					}
				}
			}
		}
	}
}
fn mountain(q: &mut Quarter, hash: SeededHash, crown: SunCrown) {
	ascent::hollow(q, hash);
	// Tall natural needles were sleeved in glazed copper by later builders.
	for (i, (x, z, h, r)) in [
		(-23., 10., 29., 5.),
		(-20., 15., 18., 3.),
		(-29., 6., 12., 3.6),
		(20., 14., 16., 4.4),
		(24., 9., 23., 4.),
		(30., 3., 12., 3.5),
		(-12., -19., 26., 5.),
		(11., -18., 22., 4.),
	]
	.into_iter()
	.enumerate()
	{
		let at = v(x, h * 0.43, z);
		q.rock(
			at,
			v(r, h * 0.61, r * 1.19),
			Quat::from_rotation_z(0.13 - 0.24 * hash.unit(i as u32)),
			stone(ASH[(i + 3) % 5]),
		);
		q.cone(v(x, h * 0.91, z), r * 0.85, r * 0.44, h * 0.22, tile(COBALT));
		q.torus(v(x, h, z), r * 0.55, 0.23, Quat::IDENTITY, GOLD);
		q.section(v(x, h * 1.02, z), 0., |q| crown.cap(q, r * 0.53));
	}

	match crown {
		SunCrown::Vanes => ascent::stair(q, hash),
		SunCrown::Domes => {
			// The flight flares into the court, narrowing as the rock rises.
			for i in 0..132 {
				let h = (i + 1) as f32 * (24. / 132.);
				let z = 62.44 - (i as f32 + 0.5) * 0.37;
				let w = 5.1 + 3.3 * (1. - h / 24.).powi(2);
				q.block(
					v(0., h / 2., z),
					v(2. * w, h, 0.37),
					stone(if i % 10 == 9 { 0xf1ca88 } else { 0xd1aa7d }),
				);
				if i % 4 == 3 {
					for side in [-1., 1.] {
						let t = hash.unit((700 + i) as u32);
						let p = v(side * (w + 0.65), h * 0.5, z + 0.52);
						q.cone(p, 1.62, 0.84, h + 0.67, stone(0x925544));
						q.rock(
							p + Vec3::Y * (h * 0.5 + 0.26),
							v(1.13, 0.71 + t, 1.09),
							Quat::from_rotation_x(0.37),
							stone(0xefbd7c),
						);
						if i % 20 == 19 {
							q.cone(p + Vec3::Y * (h * 0.5 + 1.39), 0.55, 0.22, 1.74, tile(COBALT));
							q.ball(
								p + Vec3::Y * (h * 0.5 + 2.34),
								Vec3::splat(0.37),
								glow(0x4dfff7),
							);
						}
					}
				}
			}
		}
	}
	drums::build(q, crown, hash);
}
fn sun(q: &mut Quarter, at: Vec3, r: f32) {
	for i in 0..32 {
		let a = i as f32 * TAU / 32.;
		let axis = v(a.cos(), a.sin(), 0.);
		let rot = Quat::from_rotation_z(a);
		q.rot(
			at + axis * r,
			v(0.16, 0.223, 0.19) * r,
			rot,
			if i % 2 == 0 { GOLD } else { 0xe57e20 },
		);
		q.rot(at + axis * r * 0.875, v(0.08, 0.19, 0.16) * r, rot, JADE);
		if i % 2 == 0 {
			q.rot(at + axis * r * 1.19, v(0.34, 0.1, 0.12) * r, rot, GOLD);
			q.rot(at + axis * r * 0.67, v(0.36, 0.035, 0.04) * r, rot, GOLD);
		}
	}
	q.ball(at, v(0.55, 0.55, 0.18) * r, glow(0xff9e30));
}

// The lapis hall keeps the east and west aisles open for air. A raised
// gallery roof leaves a band of light above the painted archivolts.
fn hall(q: &mut Quarter) {
	q.block(v(0., 0.6, 0.), v(28., 1.2, 34.), stone(0xe6c192));
	for i in 0..6 {
		let h = (i + 1) as f32 * 0.2;
		q.block(v(0., h / 2., 20.3 - i as f32 * 0.6), v(18., h, 0.6), stone(IVORY));
	}
	for s in [-1., 1.] {
		q.block(v(11.8 * s, 1.32, 0.), v(3.4, 0.24, 33.4), stone(IVORY));
		q.block(v(s * 8., 9.95, 0.), v(9., 0.68, 31.), stone(COBALT));
		q.block(v(s * 8., 10.45, 0.), v(10., 0.33, 32.), tile(JADE));
		q.block(v(4. * s, 10., 0.), v(1., 0.8, 31.), wood(0x642922));
		// A high lantern over the nave. Open clerestory and a slot over the icon.
		q.block(v(4. * s, 12.1, 0.), v(1.3, 0.3, 30.8), stone(IVORY));
		q.block(v(4. * s, 12.35, 0.), v(1.45, 0.2, 31.), GOLD);
		q.block(v(4. * s, 12.7, 0.), v(1.85, 0.5, 31.4), tile(COBALT));
		for k in 0..11 {
			let z = 15. - 3. * k as f32;
			q.cylinder(v(s * 4., 11.15, z), 0.21, 1.7, RED);
			q.cylinder(v(s * 4., 11.78, z), 0.33, 0.3, GOLD);
		}
		for i in 0..6 {
			let z = 15. - 6. * i as f32;
			for x in [4. * s, 12. * s] {
				pillar(q, x, z);
			}
			arch(q, v(8. * s, 6.02, z), 4.);
		}
		for i in 0..5 {
			let z = 12. - 6. * i as f32;
			for x in [4. * s, 12. * s] {
				q.section(v(x, 0., z), FRAC_PI_2, |q| arch(q, v(0., 6.02, 0.), 3.));
			}
			// Reed screens behind the low side altars.
			if i % 2 == 1 {
				for j in -5..=5 {
					q.block(
						v(s * 12., 3.38, z + 0.44 * j as f32),
						v(0.16, 3.65, 0.09),
						wood(0x814432),
					);
				}
				q.block(v(s * 12., 5.22, z), v(0.27, 0.22, 5.44), RED);
				q.block(v(s * 11., 1.95, z), v(1.28, 0.78, 4.), stone(COBALT));
				q.block(v(s * 11., 2.4, z), v(1.42, 0.14, 4.2), GOLD);
			}
		}
	}
	for i in 0..6 {
		let z = 15. - 6. * i as f32;
		arch(q, v(0., 6.02, z), 4.);
		q.block(v(0., 10.15, z), v(25., 0.86, 1.2), stone(COBALT));
		q.block(v(0., 10.67, z), v(25.85, 0.22, 1.45), GOLD);
	}
	q.block(v(0., 12.58, 5.1), v(8., 0.53, 20.), tile(JADE));
	q.block(v(0., 12.58, -13.), v(8., 0.53, 4.), tile(JADE));
	for z in [-13., -4., -1., 2., 5., 8., 11., 14.] {
		q.block(v(0., 12.18, z), v(8.6, 0.3, 0.28), wood(RED));
	}
	// Patterned stone cornice and a pair of hanging temple banners.
	for i in -14..=14 {
		let x = i as f32 * 0.83;
		q.rot(
			v(x, 10.14, 15.63),
			v(0.51, 0.51, 0.13),
			Quat::from_rotation_z(PI / 4.),
			if i % 2 == 0 { IVORY } else { JADE },
		);
		q.ball(v(x, 10.14, 15.72), Vec3::splat(0.13), GOLD);
	}
	for s in [-1., 1.] {
		let x = s * 8.;
		q.block(v(x, 7.93, 15.91), v(1.65, 5.5, 0.09), cloth(RED));
		for y in [5.33, 5.57, 9.88] {
			q.block(v(x, y, 15.97), v(1.65, 0.11, 0.05), GOLD);
		}
		q.rot(v(x, 7., 15.99), v(1., 1., 0.06), Quat::from_rotation_z(PI / 4.), GOLD);
		q.rot(v(x, 7., 16.04), v(0.61, 0.61, 0.06), Quat::from_rotation_z(PI / 4.), COBALT);
		for z in [-12., 12.] {
			q.section(v(s * 9.5, 10.6, z), 0., |q| shrine(q, 0.39));
		}
	}
	q.section(v(0., 12.85, 4.), 0., |q| shrine(q, 0.77));
	for side in [-1., 1.] {
		// Pennants scoop up from the corner kiosks to the central drum.
		let mast = v(side * 9.5, 17.05, 12.);
		let center = v(side * 2.48, 20.1, 4.);
		q.arc_sail(mast, center, 1.55, 3.8, cloth(RED));
		q.arc_sail(mast + Vec3::Y * 0.04, center + Vec3::Y * 0.04, 0.22, 3.8, cloth(GOLD));
		q.arc_sail(v(side * 9.5, 17.05, -12.), center, 1.22, 3.6, cloth(IVORY));
	}
	altar(q);
}

fn pillar(q: &mut Quarter, x: f32, z: f32) {
	for (y, h, a, b, c) in [
		(1.2, 0.42, 0.91, 0.91, stone(COBALT)),
		(1.62, 0.23, 0.83, 0.66, stone(IVORY)),
		(1.85, 0.15, 0.66, 0.66, GOLD),
		(2., 2.85, 0.56, 0.42, stone(IVORY)),
		(4.85, 0.2, 0.49, 0.53, RED),
		(5.05, 0.14, 0.59, 0.59, GOLD),
		(5.19, 0.5, 0.52, 0.78, JADE),
		(5.69, 0.11, 0.78, 0.78, GOLD),
	] {
		q.cone(v(x, y + h * 0.5, z), a, b, h, c);
	}
	q.block(v(x, 5.91, z), v(1.48, 0.22, 1.48), stone(COBALT));
	for j in 0..8 {
		let a = TAU * j as f32 / 8.;
		let d = v(a.cos(), 0., a.sin());
		q.beam(v(x, 2., z) + d * 0.55, v(x, 3.12, z) + d * 0.495, 0.07, RED);
		q.ball(v(x, 3.12, z) + d * 0.495, Vec3::splat(0.088), GOLD);
	}
}

fn arch(q: &mut Quarter, at: Vec3, r: f32) {
	for i in 0..17 {
		let angle = PI * (i as f32 + 0.5) / 17.;
		let dir = v(angle.cos(), angle.sin(), 0.);
		let rot = Quat::from_rotation_z(angle);
		let key = i == 8;
		let c = if key {
			GOLD
		} else if i % 2 == 0 {
			stone(COBALT)
		} else {
			stone(IVORY)
		};
		q.rot(
			at + dir * (r - 0.15),
			v(if key { 0.9 } else { 0.61 }, r * 0.2, if key { 1.3 } else { 0.86 }),
			rot,
			c,
		);
		q.rot(at + dir * (r - 0.48), v(0.15, r * 0.18, 0.98), rot, JADE);
	}
	// Corbelled infill under the impost beam, with a gilt rosette in each spandrel.
	for s in [-1., 1.] {
		for j in 0..5 {
			let w = r / 5.;
			let dx = w * (j as f32 + 0.5);
			let low = ((r + 0.1).powi(2) - (dx - w * 0.5).powi(2)).sqrt();
			if low < 3.99 {
				q.block(at + v(s * dx, (4. + low) / 2., 0.), v(w, 4. - low, 0.6), stone(0xbd6038));
			}
		}
		q.rot(
			at + v(r * s * 0.85, 3.36, 0.),
			v(0.68, 0.68, 0.69),
			Quat::from_rotation_z(PI / 4.),
			GOLD,
		);
	}
}

// A circular pavilion under a ribbed, glazed, bell-shaped crown. The profile
// deliberately changes slope twice, breaking up the skyline against the stair.
fn shrine(q: &mut Quarter, k: f32) {
	q.ball(v(0., 10.71, 0.) * k, v(4.22, 3.72, 4.22) * k, tile(0x146688));
	for (height, r) in [(6.53, 5.46), (8.82, 4.21), (14.42, 1.45)] {
		q.torus(Vec3::Y * height * k, r * k, 0.18 * k, Quat::IDENTITY, GOLD);
	}
	for (y, h, a, b, c) in [
		(0., 0.64, 5., 5., stone(COBALT)),
		(0.64, 0.3, 4.75, 4.45, GOLD),
		(0.94, 0.41, 4.45, 4.45, stone(IVORY)),
		(5.65, 0.44, 4.55, 4.85, RED),
		(6.09, 0.3, 4.85, 5.3, GOLD),
		(6.39, 0.52, 5.32, 5.75, tile(COBALT)),
		(6.91, 1.84, 5.75, 4.25, tile(JADE)),
		(8.75, 0.32, 4.32, 4., GOLD),
		(9.07, 1.1, 3.95, 4.25, tile(COBALT)),
		(10.17, 1.9, 4.25, 3.62, tile(0x2163a0)),
		(12.07, 2.1, 3.62, 1.5, tile(0x2163a0)),
		(14.17, 1.3, 1.5, 0.47, tile(COBALT)),
		(15.47, 0.43, 0.79, 0.79, GOLD),
		(15.9, 3.8, 0.48, 0.06, GOLD),
	] {
		q.cone(v(0., y + h / 2., 0.) * k, a * k, b * k, h * k, c);
	}
	for j in 0..12 {
		let theta = j as f32 * TAU / 12.;
		let dir = v(theta.cos(), 0., theta.sin());
		let pos = dir * 3.94;
		for (y, h, r, c) in
			[(1.35, 0.42, 0.49, RED), (1.77, 3.37, 0.3, stone(IVORY)), (5.14, 0.51, 0.5, JADE)]
		{
			q.cylinder((pos + Vec3::Y * (y + h / 2.)) * k, r * k, h * k, c);
		}
		let rib = |y: f32, r: f32| (dir * r + Vec3::Y * y) * k;
		for ((y, a), (h, b)) in [
			((6.95, 5.76), (8.75, 4.25)),
			((9.07, 3.95), (10.17, 4.25)),
			((10.17, 4.25), (12.07, 3.62)),
			((12.07, 3.62), (14.17, 1.5)),
			((14.17, 1.5), (15.47, 0.47)),
		] {
			q.beam(rib(y, a), rib(h, b), 0.135 * k, GOLD);
		}
		q.ball(rib(6.52, 5.46), Vec3::splat(0.26 * k), GOLD);
	}
	for (h, r) in [(16.48, 0.65), (17.67, 0.38), (18.7, 0.25)] {
		q.ball(v(0., h * k, 0.), Vec3::splat(r * k), GOLD);
	}
}

fn altar(q: &mut Quarter) {
	// The light shaft through the open bay falls on a suspended bronze sun.
	q.block(v(0., 5.48, -15.), v(23., 8.56, 0.64), stone(COBALT));
	for i in -5..=5 {
		let x = i as f32 * 1.85;
		q.block(v(x, 5.48, -14.63), v(0.08, 8.4, 0.12), GOLD);
		for j in 0..4 {
			let y = 2.55 + j as f32 * 1.91;
			q.rot(
				v(x + 0.87, y, -14.59),
				v(1.03, 1.03, 0.12),
				Quat::from_rotation_z(PI / 4.),
				JADE,
			);
			q.ball(v(x + 0.87, y, -14.48), Vec3::splat(0.19), GOLD);
		}
	}
	for i in 0..4 {
		let w = 8. - 0.9 * i as f32;
		q.block(
			v(0., 1.31 + 0.22 * i as f32, -8.7),
			v(w, 0.22, w),
			stone(if i % 2 == 0 { IVORY } else { COBALT }),
		);
	}
	q.block(v(0., 2.55, -8.7), v(4., 0.95, 1.8), stone(RED));
	q.block(v(0., 3.1, -8.7), v(4.3, 0.18, 2.), GOLD);
	for x in [-0.92, 0.92] {
		q.cone(v(x, 3.51, -8.7), 0.42, 0.22, 0.68, GOLD);
	}
	sun(q, v(0., 5.7, -8.7), 2.05);
	q.light(v(0., 5.45, -7.8), 0xffad45, 82000., 13.);
	q.light(v(0., 7.1, 3.), 0xffdfa2, 105000., 14.);
	// A dyed runner, gilt borders and alternating serrated lozenges.
	q.block(v(0., 1.22, 5.65), v(3.5, 0.04, 20.4), cloth(0x9b2325));
	for s in [-1., 1.] {
		for x in [1.41, 1.64] {
			q.block(v(x * s, 1.249, 5.65), v(0.056, 0.018, 20.4), GOLD);
		}
	}
	for i in 0..9 {
		for (j, c) in [GOLD, COBALT, IVORY, RED].into_iter().enumerate() {
			let w = 1.36 - 0.33 * j as f32;
			q.rot(
				v(0., 1.248 + j as f32 * 0.006, -3. + 2.2 * i as f32),
				v(w, 0.013, w),
				Quat::from_rotation_y(PI / 4.),
				c,
			);
		}
	}
	// Individual wooden prayer stools, knee cushions and desks of votives.
	for s in [-1., 1.] {
		for i in 0..5 {
			let z = i as f32 * 2.6 - 0.5;
			let x = s * 2.72;
			for dx in [-0.42, 0.42] {
				q.block(v(x + dx, 1.405, z), v(0.13, 0.41, 0.58), wood(0x784036));
			}
			q.block(v(x, 1.65, z), v(1.23, 0.12, 0.64), wood(0x693021));
			q.block(v(x, 1.71, z + 0.32), v(1.23, 0.04, 0.05), GOLD);
			q.ball(v(x, 1.76, z), v(0.55, 0.13, 0.32), cloth(if i % 2 == 0 { RED } else { JADE }));
		}
		for z in [-3.6, 3., 9.] {
			let x = s * 5.85;
			for dx in [-0.8, 0.8] {
				q.block(v(x + dx, 1.67, z), v(0.2, 0.94, 0.72), wood(0x74382b));
			}
			q.block(v(x, 2.21, z), v(2.25, 0.14, 0.97), wood(0x582822));
			q.block(v(x, 1.98, z + 0.5), v(1.43, 0.62, 0.03), cloth(RED));
			for j in -2..=2 {
				let p = v(x + j as f32 * 0.39, 2.28, z);
				q.cone(p + Vec3::Y * 0.1, 0.08, 0.17, 0.2, GOLD);
				q.ball(p + Vec3::Y * 0.26, v(0.064, 0.14, 0.064), glow(0xffc950));
			}
		}
		// Chains, painted lanterns, suspended fringes.
		for z in [-4., 2., 8.] {
			let p = v(2.49 * s, 4.8, z);
			q.beam(p, p + Vec3::Y * 7.4, 0.035, wood(INK));
			q.ball(p, v(0.34, 0.55, 0.34), glow(0xff9931));
			for sign in [-1., 1.] {
				q.cylinder(p + Vec3::Y * (sign * 0.42), 0.32, 0.13, GOLD);
			}
			q.cone(p - Vec3::Y * 0.78, 0.11, 0.03, 0.63, RED);
			q.light(p, 0xff8d39, 7200., 5.5);
		}
	}
}

fn north_court(q: &mut Quarter) {
	for i in 0..4 {
		let r = 12. - i as f32;
		q.cone(v(0., 1. + 2. * i as f32, 0.), r + 0.64, r, 2., stone(ASH[i]));
		q.torus(v(0., 1.87 + 2. * i as f32, 0.), r + 0.12, 0.24, Quat::IDENTITY, stone(IVORY));
	}
	for i in 0..40 {
		let h = (i + 1) as f32 * 0.2;
		q.block(v(0., h / 2., 25.1 - i as f32 * 0.4), v(5.75, h, 0.4), stone(0xedbc7b));
	}
	for s in [-1., 1.] {
		for i in 0..3 {
			let z = 25. - i as f32 * 5.;
			let h = 10. + i as f32 * 1.8;
			q.block(v(s * 4.8, h / 2., z), v(2.7, h, 2.78), stone(0x52454b));
			q.block(v(s * 4.8, h + 0.34, z), v(3.2, 0.68, 3.2), stone(0xb78756));
			q.block(v(s * 3.4, h + 1.48, z), v(6.1, 1.6, 3.), stone(0x635054));
			q.block(v(s * 4.8, h - 2.1, z + 1.41), v(1.76, 3.36, 0.12), stone(0x943e29));
			q.rot(
				v(s * 4.8, h - 2.1, z + 1.48),
				v(1., 1., 0.12),
				Quat::from_rotation_z(PI / 4.),
				GOLD,
			);
		}
	}
	q.section(v(0., 8., 0.), 0., |q| shrine(q, 1.38));
}

// The rosette in the flagstones sets out the path to the later sanctuary.
fn paving(q: &mut Quarter, hand: f32) {
	q.block(v(hand * 25., 0.038, 32.5), v(46., 0.076, 22.), stone(0xdab189));
	q.block(v(hand * 10., 0.04, 13.), v(11., 0.08, 18.), stone(0xe5bf88));
	for i in 0..5 {
		let r = [9., 8.56, 8.14, 7.88, 5.82][i];
		q.cylinder(
			v(hand * 33., 0.08 + i as f32 * 0.01, 34.),
			r,
			0.02,
			stone([COBALT, IVORY, RED, IVORY, 0xe0b37e][i]),
		);
	}
	for i in 0..24 {
		let a = TAU * i as f32 / 24.;
		let dir = v(a.cos(), 0., -a.sin());
		let center = v(hand * 33., 0.126, 34.);
		q.rot(
			center + dir * 6.92,
			v(1.2, 0.02, 1.2),
			Quat::from_rotation_y(a + PI / 4.),
			stone(if i % 2 == 0 { JADE } else { RED }),
		);
		if i % 2 == 0 {
			q.rot(
				center + dir * 3.83,
				v(3.46, 0.028, 0.44),
				Quat::from_rotation_y(a),
				stone(COBALT),
			);
			q.rot(
				center + dir * 5.24,
				v(0.86, 0.04, 0.86),
				Quat::from_rotation_y(a + PI / 4.),
				stone(RED),
			);
		}
	}
	q.cylinder(v(hand * 33., 0.143, 34.), 2.3, 0.018, stone(COBALT));
	q.cylinder(v(hand * 33., 0.157, 34.), 1.83, 0.019, stone(GOLD));
	for s in [-1., 1.] {
		let x = hand * 33. + s * 12.;
		for z in [25., 41.] {
			q.cylinder(v(x, 0.38, z), 1.32, 0.6, stone(COBALT));
			q.cone(v(x, 1.87, z), 0.84, 0.52, 2.38, stone(IVORY));
			q.cylinder(v(x, 3.23, z), 0.82, 0.34, stone(RED));
			q.cone(v(x, 3.88, z), 0.59, 0.02, 1., GOLD);
		}
	}
}

// The circuit follows the rock ledge. The gate opening shares the centre
// line of the processional pavement all the way to the stair.
fn precinct(q: &mut Quarter, crown: SunCrown, site: Site) {
	let gate = site.mount().x;
	for (z, yaw, x, len) in [
		(65., 0., (gate - 72.) * 0.5, gate + 58.),
		(65., 0., (gate + 72.) * 0.5, 58. - gate),
		(-65., PI, 0., 130.),
		(0., FRAC_PI_2, 65., 130.),
		(0., -FRAC_PI_2, -65., 130.),
	] {
		q.section(v(x, 0., z), yaw, |q| {
			q.block(v(0., 1.46, 0.), v(len, 2.92, 1.34), stone(0xb57e59));
			q.block(v(0., 0.41, 0.), v(len, 0.82, 1.68), stone(0x825949));
			q.block(v(0., 2.79, 0.), v(len, 0.17, 1.45), JADE);
			q.block(v(0., 3.06, 0.), v(len, 0.31, 1.63), stone(0xf0c888));
			let bays = (len / 9.).ceil() as usize;
			for j in 1..bays {
				let x = len * (j as f32 / bays as f32 - 0.5);
				q.cone(v(x, 1.84, 0.), 1.46, 0.94, 3.68, stone(0xaa7050));
				q.torus(v(x, 3.55, 0.), 1., 0.13, Quat::IDENTITY, GOLD);
				q.ball(v(x, 3.67, 0.), v(1.13, 0.71, 1.13), tile(COBALT));
			}
		});
	}
	for s in [-1., 1.] {
		for z in [-64., 64.] {
			q.section(v(64. * s, 0., z), 0., |q| {
				q.cone(v(0., 2.54, 0.), 3.43, 2.63, 5.08, stone(0xaf754b));
				q.section(v(0., 5.08, 0.), 0., |q| crown.cap(q, 2.55));
			});
		}
		q.section(v(gate + s * 7., 0., 64.9), 0., |q| {
			q.cone(v(0., 3.68, 0.), 2.55, 2.12, 7.36, stone(0xc98753));
			for y in [1.07, 5.83, 7.15] {
				q.torus(v(0., y, 0.), 2.54 - y * 0.05, 0.17, Quat::IDENTITY, JADE);
			}
			q.section(v(0., 7.36, 0.), 0., |q| crown.cap(q, 2.325));
		});
		// These trees root in raised cisterns beyond the mosaic border.
		for i in 0..5 {
			let p = v(gate + s * 10.31, 0.07, 19.5 + 9. * i as f32);
			q.section(p, 0., orchard_tree);
		}
		for i in 0..3 {
			let p = site.at(33. + s * 15., 27. + 7. * i as f32 - site.recess);
			q.section(p, 0., orchard_tree);
		}
	}
	// A bronze half-ring and an unbroken procession beneath it.
	for i in 0..23 {
		let a = (i as f32 + 0.5) * PI / 23.;
		let r = v(a.cos(), a.sin(), 0.);
		let p = v(gate, 5.86, 64.9);
		q.rot(
			p + r * 5.9,
			v(1.37, 0.92, 2.12),
			Quat::from_rotation_z(a),
			stone(if i % 2 == 0 { IVORY } else { COBALT }),
		);
		q.rot(p + r * 5.16, v(0.19, 0.74, 2.24), Quat::from_rotation_z(a), GOLD);
	}
	q.torus(v(gate, 12.35, 64.9), 1.44, 0.17, Quat::from_rotation_x(FRAC_PI_2), GOLD);
	q.ball(v(gate, 12.35, 64.9), Vec3::splat(0.72), glow(0x50ecc9));
}

fn orchard_tree(q: &mut Quarter) {
	q.cone(v(0., 0.46, 0.), 1.14, 1.42, 0.92, stone(0xcc7045));
	q.torus(v(0., 0.81, 0.), 1.4, 0.13, Quat::IDENTITY, JADE);
	q.cylinder(v(0., 0.94, 0.), 1.29, 0.07, stone(0x635239));
	q.trees.push(q.point(Vec3::Y * 0.965));
}
