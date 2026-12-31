use super::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HornSkin {
	Shell,
	Lip,
	Lining,
}

impl HornSkin {
	/// Angular and longitudinal coordinates on a common swept shell.
	/// Trace the bore backwards so that the three skins join at the lip.
	pub fn point(self, a: f32, u: f32) -> Vec3 {
		let (t, depth) = match self {
			Self::Shell => (u, 0.),
			Self::Lip => (1., u),
			Self::Lining => (1. - u, 1.),
		};
		let curl = a * 9. - t * 3.8;
		let flare = t.powi(4);
		let wave = (3. * a + 0.34).sin();
		let r = (0.129 + 0.22 * t * t + 0.651 * flare)
			* (1. + 0.083 * curl.cos() + 0.077 * wave * t)
			- 0.028 * depth;
		let y = t + flare * (0.074 * wave + 0.043 * curl.cos() + 0.15 * a.sin());
		v(r * a.cos(), y, r * a.sin())
	}
}

pub(super) fn build(q: &mut Quarter, p: Pod) {
	let origin = Vec3::Y * 5.2;
	let width = p.width;
	let height = p.rise - 4.;
	let tilt = Quat::from_rotation_x(-p.pitch);
	let axis = tilt * Vec3::Y;
	let size = v(width, height, width);
	let lining = if p.id == HALL {
		0x9e412f
	} else {
		[0xb45e37, 0x356661, 0x8d4244, 0xa57a42][p.trade as usize]
	};
	let shell = if p.id == HALL || p.levels == 1 { 0xe9d2a6 } else { 0x829994 };
	q.ball(origin, v(p.r * 0.33, 1.11, p.r * 0.33), Finish::Slate.tint(0x3a4754));
	q.torus(origin + Vec3::Y * 0.39, p.r * 0.312, 0.089, Quat::IDENTITY, AMBER);
	q.torus(origin + Vec3::Y * 0.18, p.r * 0.326, 0.046, Quat::IDENTITY, PEARL);
	q.group(Detail::Structure, |q| {
		for (skin, mat) in [
			(HornSkin::Shell, Finish::Nacre.tint(shell)),
			(HornSkin::Lip, AMBER),
			(HornSkin::Lining, Finish::Nacre.tint(lining)),
		] {
			q.instance(Form::Horn(skin), origin, size, tilt, mat);
		}
	});
	// A narrow metal arris follows the fluted rim down into the throat.
	// Each drop keeps its own suspension at the façade range.
	for j in 0..9 {
		let point = |t: f32| {
			let angle = (j as f32 * TAU + t * 3.8) / 9.;
			origin + tilt * (HornSkin::Shell.point(angle, t) * size)
		};
		let start = point(1.);
		let drop = start - Vec3::Y * width * (0.24 + 0.14 * (j % 3) as f32);
		q.group(Detail::Facade, |q| {
			for i in 0..9 {
				let t = |i: usize| 1. - (1. - i as f32 / 9.).powf(1.37);
				q.beam(point(t(i)), point(t(i + 1)), width * 0.014, AMBER);
			}
			q.beam(start, drop, 0.063, AMBER);
			let turn = Quat::from_rotation_y(angle(start - origin) + 0.4);
			q.instance(Form::Batter(44), drop, v(0.29, 0.94, 0.19), turn, JADE);
			q.ball(drop + Vec3::Y * 0.53, v(0.124, 0.24, 0.124), PEARL);
			q.rot(
				drop - Vec3::Y * 0.47,
				v(0.19, 0.19, 0.087),
				turn * Quat::from_rotation_z(PI * 0.25),
				AMBER,
			);
		});
	}
	let orb = origin + axis * height * 0.99;
	// The seed light is suspended from three points on the inside of
	// the shell. A thin open crescent shelters it from above.
	q.group(Detail::Facade, |q| {
		for j in 0..3 {
			let a = j as f32 * TAU / 3. + 0.28;
			let pin = origin + tilt * (HornSkin::Lining.point(a, 0.13) * size);
			q.beam(pin, orb, 0.046, AMBER);
			q.ball(pin, Vec3::splat(width * 0.033), JADE);
		}
	});
	q.ball(orb, v(0.084, 0.16, 0.084) * width, PEARL);
	q.arc(
		orb,
		v(width * 0.22, width * 0.23, 0.18),
		tilt * Quat::from_rotation_x(FRAC_PI_2) * Quat::from_rotation_z(0.63),
		236,
		94,
		AMBER,
	);
	if p.id == HALL {
		q.view(
			"clapper",
			orb + axis * width * 1.02 - Vec3::X * width * 0.35,
			orb - axis * 1.32,
			1.21,
		);
		q.light(orb, 0xffbd79, 27000., 21.);
	}
}
