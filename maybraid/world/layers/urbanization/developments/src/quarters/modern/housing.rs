//! The old planted perimeter, with a continuous sill, fritted windbreak
//! and bronze cap. Slab movement is kept outside the two fitted rooms.
use super::*;

pub(super) struct CourtHouse {
	pub floors: usize,
	pub accent: u32,
	pub office: Option<bool>,
	pub phase: f32,
}

impl CourtHouse {
	pub fn build(&self, q: &mut Quarter) {
		let floors = self.floors;
		let height = floors as f32 * STOREY;
		let start = if self.office.is_some() { 2. * STOREY } else { STOREY };
		// Terminate the glass inside the roof slab. Its dark top face would
		// otherwise fight the coplanar radial triangles of the terrace.
		let top = height - 0.19;
		q.block(
			Vec3::Y * ((top + start) * 0.5),
			vec3(18.5, top - start, 10.7),
			Finish::Window.tint(0x204153),
		);
		if let Some(office) = self.office {
			self.first_floor(q, office);
		}
		// Splayed piers leave a shaded walk between the shop and the road.
		q.block(vec3(1.03, 1.8, 0.), vec3(13.45, 3.6, 8.12), Finish::Window.tint(0x214146));
		for side in [-1., 1.] {
			for i in 0..6 {
				let x = i as f32 * 2.66 - 5.6;
				q.block(vec3(x, 1.84, side * 4.13), vec3(0.12, 3.68, 0.16), brass(BRASS));
			}
			for x in [-8.7, 0., 8.7] {
				let a = vec3(x, 0., side * 5.3);
				let b = vec3(x * 1.13, 3.62, side * 6.35);
				q.beam(a, b, 0.48, cast(LIME));
				q.beam(a + Vec3::Z * side * 0.24, b + Vec3::Z * side * 0.24, 0.09, brass(BRASS));
				q.block(a + Vec3::Y * 0.17, vec3(0.85, 0.34, 0.91), alloy(INK));
			}
			for i in 0..10 {
				let x = 2.04 * i as f32 - 9.18;
				let width = if i % 3 == 1 { 0.43 } else { 0.135 };
				q.block(
					vec3(x, (start + height) * 0.5, 5.49 * side),
					vec3(width, height - start, 0.54),
					if i % 3 == 1 { cast(self.accent) } else { brass(BRASS) },
				);
			}
			for i in 0..7 {
				let z = 1.69 * i as f32 - 5.07;
				q.block(
					vec3(side * 9.36, (start + height) * 0.5, z),
					vec3(0.47, height - start, 0.19),
					alloy(0x604334),
				);
			}
		}
		for floor in 1..=floors {
			let y = floor as f32 * STOREY;
			let wave = self.phase + floor as f32 * 0.64;
			let landing = floor == 1 && self.office.is_some();
			let reach = if landing { 1. } else { 1. + 0.069 * wave.cos() };
			let turn = if floor == 1 { 0. } else { 0.13 * wave.sin() };
			q.section(Vec3::Y * y, turn, |q| {
				for (skin, finish) in [
					(if landing { PalmSkin::Landing } else { PalmSkin::Balcony }, cast(CHALK)),
					(
						PalmSkin::Parapet,
						if floor % 3 == 1 { cast(self.accent) } else { cast(LIME) },
					),
					(PalmSkin::Shutter, glass(0x234349)),
					(PalmSkin::Soffit, brass(0x9f6b39)),
					(PalmSkin::Rail, brass(0xbb8d57)),
				] {
					q.instance(
						Form::Palm(skin),
						Vec3::ZERO,
						vec3(reach, 1., 1.),
						Quat::IDENTITY,
						finish,
					);
				}
				// Shutters hang from the rim above the gallery. Group them at
				// alternate corners so there is always an open side to each room.
				if floor >= 2 {
					for side in [0., PI] {
						let centre = side + if floor % 3 == 0 { 1.39 } else { 1.88 };
						for j in -2..=2 {
							let a = centre + j as f32 * 0.177;
							let outer = |a| terrace(a) * vec3(reach, 1., 1.);
							let tangent = outer(a + 0.0885) - outer(a - 0.0885);
							let yaw = Quat::from_rotation_y((-tangent.z).atan2(tangent.x));
							let at = outer(a) + yaw * Vec3::Z * 0.12 - Vec3::Y * 0.09;
							let size =
								vec3(tangent.length() * 0.99, 3.1 - 0.36 * (j as f32).abs(), 1.);
							let colour = if floor % 3 == 0 {
								self.accent
							} else if j == 0 {
								OCEAN
							} else {
								SHADE
							};
							for (part, finish) in
								[(PalmSkin::Vane, cast(colour)), (PalmSkin::Selvedge, brass(BRASS))]
							{
								q.instance(Form::Palm(part), at, size, yaw, finish);
							}
						}
					}
				}
				// The uprights return into the concrete below the glass.
				for i in 0..20 {
					let a = i as f32 * TAU / 20.;
					let p = terrace(a);
					let at = (p - p.normalize() * 0.14) * vec3(reach, 1., 1.);
					q.block(at + Vec3::Y * 0.81, vec3(0.115, 0.52, 0.124), alloy(0x544433));
				}
				for side in [0., PI] {
					let a = wave.sin() * 0.24 + side + 0.55;
					for i in 0..10 {
						let t = a + 0.069 * i as f32;
						let p = terrace(t);
						let at = (p - p.normalize() * 0.82) * vec3(reach, 1., 1.);
						let j = (floor + i) % 4;
						// Trailing fronds spill over only the planted bays.
						if j != 1 {
							let leaf = (p + p.normalize() * 0.087) * vec3(reach, 1., 1.);
							for k in 0..3 {
								let u = t + k as f32 * 1.9 + wave * 1.8;
								q.foliage(
									leaf + vec3(
										0.156 * u.cos(),
										0.91 - 0.104 * k as f32,
										0.136 * u.sin(),
									),
									vec3(
										0.215,
										0.43 + 0.13 * k as f32 + 0.18 * (5.3 * u).cos(),
										0.199,
									),
									Quat::from_rotation_y(t)
										* Quat::from_rotation_z(2.86 + 0.64 * u.sin()),
									[0x42834d, 0x829537, 0x2d6353][k],
								);
							}
						}
						q.foliage(
							at + Vec3::Y * (0.91 + 0.14 * (5. * t).sin()),
							vec3(0.73, 0.43 + j as f32 * 0.091, 0.6),
							Quat::from_rotation_y(t),
							[0x4e7036, 0x7a8e43, 0x254f36, 0x385f42][j],
						);
					}
				}
			});
			if !landing {
				q.block(Vec3::Y * (y - 0.22), vec3(19., 0.43, 11.2), cast(LIME));
			}
		}
		// Recess the roof plant behind a sloped shell and leave a narrow
		// air gap under its cap. The louvers face the sides of the house.
		q.batter(Vec3::Y * (height + 1.17), vec3(10.2, 2.4, 6.23), 0.72, cast(self.accent));
		q.batter(Vec3::Y * (height + 2.74), vec3(7.07, 0.89, 4.17), 0.96, alloy(INK));
		q.batter(Vec3::Y * (height + 3.21), vec3(9.5, 0.38, 5.5), 0.84, alloy(OCEAN));
		for i in 0..3 {
			q.block(
				Vec3::Y * (height + 2.44 + 0.23 * i as f32),
				vec3(7.54, 0.055, 4.36),
				brass(BRASS),
			);
		}
	}

	fn first_floor(&self, q: &mut Quarter, office: bool) {
		for k in 0..21 {
			let y = STOREY * (k + 1) as f32 / 21.;
			q.block(vec3(-8., y * 0.5, 3. - k as f32 * 0.3), vec3(1.95, y, 0.301), cast(LIME));
		}
		// Follow the stair pitch with a slim handrail and a low stringer.
		let step = |k: f32| vec3(-8.94, STOREY * (k + 1.) / 21., 3. - k * 0.3);
		for k in [0., 5., 10., 15., 20.] {
			let p = step(k);
			q.beam(p - Vec3::Y * 0.10, p + Vec3::Y * 0.91, 0.064, alloy(INK));
		}
		for (rise, width, finish) in [(0.91, 0.094, brass(BRASS)), (-0.1, 0.22, cast(SHADE))] {
			q.beam(step(0.) + Vec3::Y * rise, step(20.) + Vec3::Y * rise, width, finish);
		}
		for (x, z, dx, dz) in [
			(-9.48, 0., 0.96, 12.42),
			(1.61, 0., 17.22, 12.42),
			(-8., -4.68, 2., 3.06),
			(-8., 4.68, 2., 3.06),
		] {
			q.block(vec3(x, STOREY - 0.19, z), vec3(dx, 0.36, dz), cast(LIME));
		}
		q.block(vec3(0., STOREY * 1.5, -5.57), vec3(18.5, STOREY, 0.32), cast(self.accent));
		q.block(vec3(0., STOREY * 2. - 0.4, 0.), vec3(18.9, 0.08, 11.11), wood(0x905b40));
		for side in [-1., 1.] {
			for i in 0..15 {
				let z = -5.24 + 0.39 * i as f32;
				q.rot(
					vec3(side * 10., 1.5 * STOREY, z),
					vec3(0.38, STOREY, 0.08),
					Quat::from_rotation_y(0.52 * side),
					wood(0x684332),
				);
			}
		}
		for i in -5..=5 {
			q.block(
				vec3(i as f32 * 1.73, STOREY * 1.5, 5.67),
				vec3(0.105, STOREY, 0.18),
				brass(BRASS),
			);
		}
		q.section(Vec3::Y * STOREY, 0., |q| suite(q, office));
	}
}

/// Dense housing on the outer blocks. Pairs of floors sit inside one
/// deep concrete reveal, separated by a recessed copper shutter rail.
pub(super) fn tenement(q: &mut Quarter, floors: usize, hue: u32) {
	let h = floors as f32 * STOREY;
	q.block(Vec3::Y * h * 0.5, vec3(24., h, 12.), Finish::Window.tint(0x1d363f));
	for i in -3..=3 {
		let x = i as f32 * 3.82;
		let lift = if i == -2 || i == 3 { 3.2 } else { 0. };
		q.block(vec3(x, (h + lift) * 0.5, 0.), vec3(1.03, h + lift, 15.7), cast(hue));
		if i == -2 {
			q.block(vec3(x - 1.43, h * 0.5, 0.), vec3(2.22, h + 2.2, 15.3), cast(hue));
		}
	}
	for i in 0..=floors {
		let y = i as f32 * STOREY;
		let deep = i % 2 == 0;
		q.block(
			Vec3::Y * y,
			vec3(24., if deep { 0.61 } else { 0.29 }, if deep { 14.7 } else { 12.8 }),
			if deep { cast(hue) } else { alloy(0x895039) },
		);
		for side in [-1., 1.] {
			if i < floors {
				for k in 0..5 {
					let x = -5.73 + 3.82 * k as f32;
					q.block(vec3(x, y + 1.9, side * 6.18), vec3(0.085, 3.8, 0.26), brass(BRASS));
					if (i + 2 * k) % 5 == 1 {
						q.block(
							vec3(x, y + 2.56, side * 6.56),
							vec3(2.81, 1.89, 0.15),
							cast(0x92424b),
						);
					}
				}
			}
		}
	}
}

/// The two towers on the bend grow outwards above a sheltered arcade.
/// Storeys slide along a raked axis. Brass jambs run from one slab to
/// the next, following the glass wall even where the section changes.
pub(super) fn fan(q: &mut Quarter, side: f32, n: usize) {
	let section = |i: usize| {
		let t = i as f32 / n as f32;
		let r = 7.5 + 3.62 * t + 0.63 * (TAU * t).sin();
		(vec3(side * (1.6 - 5.5 * t), i as f32 * STOREY, 0.), r)
	};
	let shell = if side < 0. { 0x285462 } else { 0x722e42 };
	for i in 0..n {
		let (a, r) = section(i);
		let (b, end) = section(i + 1);
		// The opaque heart is set back from the rim of the tilted bays.
		q.cone(
			a.midpoint(b),
			r,
			end,
			STOREY,
			Finish::Window.tint(if i % 3 == 1 { 0x284f58 } else { 0x16313b }),
		);
		for j in 0..26 {
			let angle = TAU * j as f32 / 26.;
			let out = vec3(angle.sin(), 0., angle.cos());
			q.beam(
				a + out * (r + 0.23),
				b + out * (end + 0.23),
				if j % 3 == 1 { 0.33 } else { 0.14 },
				if j % 3 == 1 { cast(LIME) } else { brass(BRASS) },
			);
		}
		let patio = i % 3 == 0 || i == n - 1;
		let lip = end + if patio { 2.4 } else { 0.62 };
		q.cone(b - Vec3::Y * 0.26, lip - 0.54, lip, 0.52, cast(if patio { CHALK } else { shell }));
		q.cylinder(b, lip + 0.04, 0.092, brass(BRASS));
		if patio {
			let turn = Quat::from_rotation_y(-side * (0.6 + i as f32 * 0.11))
				* Quat::from_rotation_x(FRAC_PI_2);
			for (y, h, finish) in
				[(0.27, 0.54, cast(shell)), (0.75, 0.48, glass(OCEAN)), (1.02, 0.084, brass(BRASS))]
			{
				q.arc(b + Vec3::Y * y, vec3(lip, lip, h), turn, 208, 98, finish);
			}
			for j in -12..=12 {
				let f = j as f32 * 0.13;
				let p = b + turn * vec3(f.sin(), f.cos(), 0.) * (lip - 0.87);
				q.foliage(
					p + Vec3::Y * 0.96,
					vec3(0.89, 0.44 + 0.22 * (f * 7. + i as f32).cos(), 0.84),
					Quat::from_rotation_y(f * 3.4),
					if j % 3 == 0 { 0x748e42 } else { 0x335332 },
				);
			}
		}
	}
	let (top, r) = section(n);
	for k in 0..3 {
		q.cone(
			top + Vec3::Y * (0.53 + k as f32),
			r - 1.2 - k as f32,
			r - 2. - k as f32,
			1.,
			alloy(0x594738),
		);
	}
	for k in -2..=2 {
		let h = STOREY * n as f32;
		let x = side * 7.6;
		let z = k as f32 * 2.15;
		let a = vec3(x + side * 4.7, 0., z);
		let b = vec3(x - side * 0.4, h + 6. - 0.51 * (k * k) as f32, z);
		q.beam(a, b, 1.31, cast(0x9f8873));
		q.beam(a + side * Vec3::X * 0.69, b + side * Vec3::X * 0.69, 0.19, brass(BRASS));
	}
}
