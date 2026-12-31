//! Shared pressure hulls. Stations run from the nose to the exhaust.
//! X and Y are radii and Z is the full length.
use super::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hull {
	Spine,
	Cabin,
	Foil,
	Engine,
	Hold,
}
impl Hull {
	pub fn point(self, t: f32, angle: f32) -> Vec3 {
		let (w, h, lift, power) = match self {
			Self::Spine => (
				0.09 + 0.83 * (PI * t * 0.77).sin() + 0.08 * t,
				0.16 + 0.81 * (PI * t * 0.82).sin(),
				0.25 * (1. - t).powi(4),
				0.69,
			),
			Self::Cabin => (
				0.08 + 0.89 * (PI * t * 0.89).sin(),
				0.08 + 0.9 * (PI * t * 0.94).sin(),
				-0.22 * (1. - t),
				0.73,
			),
			Self::Foil => (
				0.02 + 0.93 * t.powf(0.67),
				0.09 + 0.87 * (PI * t).sin(),
				-0.4 + 1.7 * t.powi(3),
				0.73,
			),
			Self::Engine => (0.79 + 0.19 * (PI * t).sin(), 0.78 + 0.2 * (PI * t).sin(), 0., 0.82),
			Self::Hold => (0.74 + 0.25 * (PI * t).sin(), 0.77 + 0.2 * (PI * t).sin(), 0., 0.46),
		};
		let soft = |x: f32| x.signum() * x.abs().powf(power);
		v(w * soft(angle.cos()), lift + h * soft(angle.sin()), t - 0.5)
	}
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Class {
	Courier,
	Ferry,
	Hauler,
}

pub(super) fn build(q: &mut Quarter, class: Class, dye: usize) {
	let paint = Finish::HullPaint.tint([0xb4492b, 0x257275, 0xcc9847, 0x9d5349][dye]);
	let ivory = Finish::HullPaint.tint(0xe4c99e);
	let cargo = class == Class::Hauler;
	let slim = class == Class::Courier;
	let width = if slim { 1.57 } else { 1.99 };
	let len = if slim { 17.1 } else { 15.6 };
	// The boarding tongue ends at this sealed hatch.
	let sill = if slim { 1.42 } else { 1.81 };
	q.group(Detail::Facade, |q| {
		let axis = Quat::from_rotation_z(FRAC_PI_2);
		for (depth, r, mat) in [(0., 0.92, INK), (0.14, 0.83, COPPER), (0.177, 0.763, TEAL)] {
			q.instance(
				Form::Frustum(1000),
				v(-sill - depth, 0.193, -2.),
				v(r, if depth == 0. { 0.57 } else { 0.37 }, r),
				axis,
				mat,
			);
		}
		let face = v(-sill - 0.37, 0.193, -2.);
		q.block(face, v(0.055, 1.48, 0.051), INK);
		for s in [-1., 1.] {
			q.block(face + v(-0.04, 0., s * 0.14), v(0.085, 0.4, 0.042), BRASS);
			q.ball(face + v(-0.04, 0.435, s * 0.31), v(0.036, 0.069, 0.115), LAMP);
		}
	});
	let shape = |q: &mut Quarter, body, pos, size, rot, color| {
		q.instance(Form::Hull(body), pos, size, rot, color)
	};
	q.group(Detail::Structure, |q| {
		shape(q, Hull::Spine, v(0., 0., -0.5), v(width, 1.06, len), Quat::IDENTITY, paint);
		shape(
			q,
			Hull::Spine,
			v(0., -0.41, -0.38),
			v(width * 0.94, 0.89, len * 0.97),
			Quat::IDENTITY,
			INK,
		);
		let cockpit = if slim { 6.7 } else { 5.1 };
		shape(
			q,
			Hull::Cabin,
			v(0., 0.79, -2.7),
			v(1.12, 0.86, cockpit),
			Quat::IDENTITY,
			glaze(0x133540),
		);
		shape(
			q,
			Hull::Cabin,
			v(0., 1.02, -2.16),
			v(0.93, 0.73, cockpit * 0.81),
			Quat::IDENTITY,
			ivory,
		);
		shape(q, Hull::Hold, v(0., 0.76, 2.95), v(0.81, 0.55, 4.64), Quat::IDENTITY, INK);
	});
	// The heat shield wraps the blunt cut of the pressure hull.
	// Three deep louvers carry the central impulse exhaust.
	let tail = len * 0.5 - 0.5;
	let w = width * 0.72;
	q.group(Detail::Structure, |q| {
		for (z, r, h, c) in
			[(-0.17, 1.08, 0.87, BRONZE), (0.03, 1., 0.73, INK), (0.18, 0.84, 0.57, TEAL)]
		{
			shape(q, Hull::Hold, v(0., -0.08, tail + z), v(w * r, h, 0.51), Quat::IDENTITY, c);
		}
	});
	q.group(Detail::Facade, |q| {
		for j in -2..=2 {
			let x = w * (0.58 - 0.031 * (j * j) as f32);
			q.rot(
				v(0., -0.1 + 0.14 * j as f32, tail + 0.47),
				v(x * 2., 0.087, 0.26),
				Quat::from_rotation_x(-0.49),
				if j == 0 { COPPER } else { INK },
			);
			if j % 2 != 0 {
				q.block(
					v(0., -0.049 + 0.14 * j as f32, tail + 0.461),
					v(x * 1.76, 0.035, 0.024),
					LAMP,
				);
			}
		}
		for s in [-1., 1.] {
			q.beam(
				v(s * w * 0.61, 0.39, tail + 0.281),
				v(s * w * 0.76, -0.4, tail + 0.316),
				0.117,
				COPPER,
			);
			q.beam(v(s * 0.39, 1.27, 4.76), v(s * 0.73, 0.67, tail + 0.06), 0.133, BRONZE);
			q.block(v(s * w * 0.85, 0.15, tail + 0.254), v(0.12, 0.18, 0.14), LAMP);
		}
	});
	for s in [-1., 1.] {
		let pod = if slim { 2.18 } else { 2.52 };
		let aft = if slim { 4.45 } else { 5.19 };
		q.group(Detail::Structure, |q| {
			let cant = Quat::from_rotation_y(s * if slim { 0.59 } else { 0.72 })
				* Quat::from_rotation_z(s * 0.22);
			shape(
				q,
				Hull::Foil,
				v(1.91 * s, 0.01, 1.84),
				v(if slim { 0.85 } else { 1.72 }, 0.28, if slim { 9.7 } else { 8.49 }),
				cant,
				paint,
			);
			shape(q, Hull::Engine, v(s * pod, -0.07, aft), v(0.72, 0.82, 5.4), Quat::IDENTITY, INK);
			shape(
				q,
				Hull::Engine,
				v(s * pod, -0.03, aft - 0.68),
				v(0.81, 0.93, 3.67),
				Quat::IDENTITY,
				ivory,
			);
			shape(
				q,
				Hull::Foil,
				v(s * pod, 1.17, aft + 0.3),
				v(0.13, if slim { 1.56 } else { 0.87 }, 4.76),
				Quat::from_rotation_z(-s * if slim { 0.51 } else { 0.24 }),
				paint,
			);
			for k in 0..if cargo { 3 } else { 1 } {
				if cargo {
					shape(
						q,
						Hull::Hold,
						v(s * 2.16, 0.38, 0.94 + k as f32 * 1.63),
						v(1.03, 1.27, 1.56),
						Quat::IDENTITY,
						if k == 1 { TEAL } else { paint },
					);
				} else if !slim {
					shape(
						q,
						Hull::Cabin,
						v(s * 1.32, 0.48, 1.97),
						v(0.86, 0.89, 6.97),
						Quat::IDENTITY,
						ivory,
					);
					shape(
						q,
						Hull::Cabin,
						v(s * 1.55, 0.63, 1.94),
						v(0.72, 0.63, 6.44),
						Quat::IDENTITY,
						glaze(0x1c464c),
					);
				}
			}
		});
		q.group(Detail::Facade, |q| {
			// Louvers and a split slit keep the nozzles legible from astern.
			let axis = Quat::from_rotation_x(FRAC_PI_2);
			let jet = v(s * pod, -0.07, aft + 2.71);
			q.instance(Form::Frustum(840), jet, v(0.69, 0.61, 0.69), axis, BRONZE);
			q.instance(Form::Frustum(1000), jet + Vec3::Z * 0.31, v(0.51, 0.097, 0.51), axis, INK);
			for j in -2..=2 {
				let d = 0.82 - 0.087 * (j * j) as f32;
				q.rot(
					jet + v(0., j as f32 * 0.146, 0.389),
					v(d, 0.074, 0.104),
					Quat::from_rotation_x(0.37),
					if j % 2 == 0 { OPAL } else { COPPER },
				);
			}
			q.beam(v(s * 0.88, 0.03, aft + 0.6), v(s * pod, 0., aft + 0.42), 0.38, INK);
			q.beam(v(s * 0.83, 0.76, aft - 0.62), v(s * pod, 0.66, aft + 0.68), 0.124, COPPER);
			for j in 0..4 {
				let p = v(s * pod, 0.79, aft - 0.88 + j as f32 * 0.37);
				q.beam(p - v(s * 0.48, 0.21, 0.), p + v(s * 0.47, -0.21, 0.), 0.083, TEAL);
			}
			for i in 0..4 {
				q.torus(jet - Vec3::Z * (0.32 + i as f32 * 0.19), 0.64, 0.045, axis, BRONZE);
			}
			q.beam(v(s * 0.27, 0.22, -len * 0.48), v(s * 1.07, 0.41, -3.47), 0.075, COPPER);
			q.beam(v(s * 0.21, 0.04, -len * 0.51), v(s * 0.22, 0.073, -len * 0.586), 0.056, BRASS);
			q.ball(v(s * pod, 0.87, aft - 1.12), v(0.086, 0.089, 0.32), LAMP);
			for i in 0..6 {
				q.rot(
					v(s * 0.49, 1.29, 1.26 + i as f32 * 0.49),
					v(0.78, 0.11, 0.27),
					Quat::from_rotation_x(-0.22),
					BRONZE,
				);
			}
			if class == Class::Ferry {
				for i in 0..7 {
					q.beam(
						v(s * 1.49, 1.27, i as f32 * 0.66),
						v(s * 2.24, 0.43, i as f32 * 0.66 + 0.19),
						0.088,
						BRONZE,
					);
				}
			}
		});
	}
}
