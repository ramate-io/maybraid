use super::*;

const R: f32 = 20.8;
const HUB: Vec3 = Vec3::new(0., 24.6, 0.);

/// Radius and height of the unit shell, shared with the mesh builder.
pub fn sky_profile(t: f32) -> (f32, f32) {
	let (s, c) = (-36. + 114. * t).to_radians().sin_cos();
	(c, s)
}

pub(super) fn build(q: &mut Quarter, plan: Plan) {
	let h = SeededHash::new(plan.seed);
	q.instance(Form::Firmament, HUB, Vec3::splat(R), Quat::IDENTITY, Finish::Slate.tint(0x19243a));
	let mut ceramic = [
		tile(0x124654),
		tile(0x255666),
		tile(0x132e42),
		tile(0x21334d),
		glaze(0x236568),
		tile(0x28515c),
	];
	if plan.dark {
		ceramic = [
			tile(0x261e35),
			glaze(0x463044),
			tile(0x194650),
			tile(0x523548),
			tile(0x1c2735),
			glaze(0x3f4859),
		];
	}
	// Reduce the number of tiles around the smaller courses at the
	// crown. Brass and ivory follow a continuous fold across the joints.
	const ROWS: u32 = 32;
	let height = R * 114f32.to_radians() / ROWS as f32;
	for j in 0..ROWS {
		let (rr, y) = sky_profile((j as f32 + 0.5) / ROWS as f32);
		let n: u32 = if rr > 0.77 {
			96
		} else if rr > 0.51 {
			72
		} else {
			48
		};
		let width = R * rr * TAU / n as f32;
		// The pattern is part of the skyline. Share a visibility box
		// across eight adjacent tiles without culling them as trim.
		for start in (0..n).step_by(8) {
			q.group(Detail::Structure, |q| {
				for i in start..start + 8 {
					let angle = TAU * (i as f32 + 0.5 * (j % 2) as f32) / n as f32;
					let rot = Quat::from_rotation_y(angle) * Quat::from_rotation_x(-y.asin());
					let pitch = n / [6, 8, 12][plan.weave as usize];
					let d = (i % pitch).abs_diff(pitch / 2);
					let phase = (j + 24 - d + plan.weave) % 8;
					let reverse = (j + d + plan.weave) % 8;
					let k = 1000 + j * 100 + i;
					let tone = (h.unit(k) * 5.999) as usize;
					let seam = phase == 0 || j == 0 || j == 31 || (reverse == 0 && d < 3);
					let mat = if seam {
						if tone < 2 {
							COPPER
						} else {
							GOLD
						}
					} else if phase == 1 && (d < 2 || d == pitch / 2) {
						Finish::Nacre.tint(0xf4d99b)
					} else if phase == 7 {
						INK
					} else if phase == 2 && tone < 4 {
						tile(0x478784)
					} else if reverse == 1 && tone < 4 {
						brass(0xa27039)
					} else {
						ceramic[tone]
					};
					let r = R + if seam { 0.128 } else { 0.045 } + 0.034 * h.unit(k + 4000);
					q.rot(
						HUB + rot * Vec3::Z * r,
						v(width * 0.979, height * 0.975, 0.36),
						rot,
						mat,
					);
				}
			});
		}
	}
	// A few luminous points are visible on the inner face. The opening
	// itself shows the actual sky, including at grazing angles.
	q.group(Detail::Facade, |q| {
		for i in 0..246 {
			let t = h.unit(9000 + i);
			let a = TAU * h.unit(9300 + i);
			let (r, y) = sky_profile(t);
			let p = HUB + v(a.sin() * r, y, a.cos() * r) * (R * 0.982 - 0.076);
			let size = if i % 17 == 0 { 0.16 } else { 0.046 + h.unit(9600 + i) * 0.055 };
			q.rot(
				p,
				Vec3::splat(size),
				Quat::from_rotation_z(a),
				if i % 4 == 0 { LIGHT } else { BLUE },
			);
		}
	});
	// A single cascade of pendants at the rim of the open crown.
	for i in 0..24 {
		let a = 15. * i as f32;
		let p = HUB + polar(a, 4.29, 20.24);
		let tip = p - Vec3::Y * (2.5 + 1.65 * ((i % 6) as f32 - 3.).abs());
		q.beam(p, tip, 0.046, GOLD);
		q.instance(
			Form::Shard,
			tip,
			v(0.19, 1.02, 0.19),
			Quat::IDENTITY,
			if i % 3 == 0 { LIGHT } else { GOLD },
		);
	}
	q.torus(HUB + Vec3::Y * 20.26, 4.33, 0.22, Quat::IDENTITY, GOLD);
	q.torus(HUB + Vec3::Y * 19.98, 4.27, 0.079, Quat::IDENTITY, LIGHT);
	// The crescent is parallax between a dark disc and the luminous
	// face behind it. Its apparent width changes around the upper walk.
	let sun = v(0., 16.1, -6.1);
	let face = Quat::from_rotation_x(FRAC_PI_2);
	for (x, z, r, finish) in
		[(0., 0., 5.13, GOLD), (0., 0.21, 4.99, LIGHT), (0.94 * plan.hand, 0.66, 4.82, INK)]
	{
		q.instance(Form::Frustum(1000), sun + v(x, 0., z), v(r, 0.29, r), face, finish);
	}
	for x in [-2.1, 0., 2.1] {
		q.beam(sun + v(x, 3.7, 0.), v(x, 43.3, -6.1), 0.068, GOLD);
	}
	q.light(sun + Vec3::Z * 3.1, 0xffc477, 42000., 17.);
	q.view("eclipse-crescent", v(1., ABOVE + 1.62, 11.4), sun, 1.2);
	q.view("eclipse-eye", v(0., 1.68, 4.1), v(0., 26., 0.), 1.34);
	q.view("eclipse-sky", v(-8.15, ABOVE + 1.63, 5.9), v(2., 21., -4.), 1.45);
}
