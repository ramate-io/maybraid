//! One shared mesh per finish and bay assembly. All facade pieces
//! fit a unit box, so a change in frontage needs no new templates.
use super::palm::Sweep;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};
use urbanization_developments::quarters::Arcade;

pub(super) fn mesh(kind: Arcade) -> Mesh {
	use Arcade::*;
	let mut m = Sweep::default();
	match kind {
		Merlons(count) => {
			for i in 0..count {
				let z = (i as f32 + 0.5) / count as f32 - 0.5;
				m.rail(2, false, |u| {
					let y = u - 0.5;
					let w = 0.5 - 0.095 * u;
					let d = 0.55 * w / count as f32;
					[
						Vec3::new(-w, y, z - d),
						Vec3::new(w, y, z - d),
						Vec3::new(w, y, z + d),
						Vec3::new(-w, y, z + d),
					]
				});
			}
		}
		Cage => {
			for j in 0..5 {
				let turn = Quat::from_rotation_y(j as f32 * TAU / 5.);
				m.rail(2, false, |u| {
					let y = u - 0.5;
					let z = 0.452 - 0.196 * u;
					[
						Vec3::new(-0.029, y, z - 0.029),
						Vec3::new(0.029, y, z - 0.029),
						Vec3::new(0.029, y, z + 0.029),
						Vec3::new(-0.029, y, z + 0.029),
					]
					.map(|p| turn * p)
				});
			}
		}
		Ribs => {
			for j in 0..8 {
				let turn = Quat::from_rotation_y(j as f32 * TAU / 8.);
				m.rail(12, false, |u| {
					let a = u * FRAC_PI_2;
					let p = Vec3::new(0., 0.16 + 1.12 * a.sin(), a.cos());
					let d = Vec3::new(0., a.sin(), a.cos()) * 0.018;
					let w = Vec3::X * 0.012;
					[p - d - w, p - d + w, p + d + w, p + d - w].map(|v| turn * v)
				});
			}
		}
		Rail => {
			for j in -6..=6 {
				let x = j as f32 * 0.081;
				m.rail(6, false, |t| {
					let y = t - 0.5;
					let z = (t * TAU * 0.5).sin() * 0.33;
					let w = 0.0035 + 0.006 * (t * TAU).cos().powi(4);
					[
						Vec3::new(x - w, y, z - 0.15),
						Vec3::new(x + w, y, z - 0.15),
						Vec3::new(x + w, y, z + 0.15),
						Vec3::new(x - w, y, z + 0.15),
					]
				});
			}
			slab(&mut m, 0., -0.31, 1., 0.055, 0.32);
		}
		Mark => {
			for i in -2..=2 {
				let x = i as f32 * 0.196;
				let height = 0.89 - 0.18 * (i as f32).abs();
				slab(&mut m, x, 0.4 - height * 0.5, 0.066, height, 0.68);
				slab(&mut m, x, 0.4 - height, 0.125, 0.079, 1.);
			}
			slab(&mut m, 0., 0.41, 0.97, 0.048, 0.81);
		}
		Wall => {
			// Full-depth returns and a shallow arched head over each opening.
			slab(&mut m, 0., -0.36, 1., 0.28, 1.);
			for k in -1..=1 {
				let x = k as f32 / 3.;
				for s in [-1., 1.] {
					slab(&mut m, x + s * (1. / 6. - 0.044), 0.14, 0.088, 0.72, 1.);
				}
				m.rail(12, false, |t| {
					let a = (t - 0.5) * 2. * FRAC_PI_2;
					let x = x + (1. / 6. - 0.088) * a.sin();
					let bottom = 0.194 + 0.117 * a.cos();
					[
						Vec3::new(x, bottom, -0.5),
						Vec3::new(x, bottom, 0.5),
						Vec3::new(x, 0.5, 0.5),
						Vec3::new(x, 0.5, -0.5),
					]
				});
			}
		}
		Shutters | Frame | Rear => {
			for k in -1..=1 {
				let x = k as f32 / 3.;
				match kind {
					Shutters => {
						for side in [-1., 1.] {
							let edge = x + side * 0.119;
							slab(&mut m, edge, -0.05, 0.067, 0.78, 0.7);
							for y in [-0.32, 0.2] {
								slab(&mut m, edge, y, 0.075, 0.038, 1.);
							}
						}
					}
					Rear => {
						slab(&mut m, x, 0., 0.158, 0.9, 0.65);
						slab(&mut m, x, 0., 0.009, 0.93, 1.);
						slab(&mut m, x, 0.47, 0.193, 0.06, 1.);
					}
					_ => {
						slab(&mut m, x, -0.412, 0.298, 0.033, 1.);
						slab(&mut m, x, -0.01, 0.009, 0.85, 0.69);
						for side in [-1., 1.] {
							slab(&mut m, x + side * 0.079, -0.072, 0.007, 0.68, 0.87);
						}
						m.rail(14, false, |t| {
							let (s, c) = ((t - 0.5) * FRAC_PI_2 * 2.).sin_cos();
							let at = |r, z| Vec3::new(x + s * 0.079 * r, 0.259 + c * 0.203 * r, z);
							[at(0.94, -0.46), at(0.94, 0.46), at(1.07, 0.46), at(1.07, -0.46)]
						});
					}
				}
			}
		}
	}
	m.finish()
}
fn slab(m: &mut Sweep, x: f32, y: f32, w: f32, h: f32, d: f32) {
	m.rail(1, false, |t| {
		let x = x + w * (t - 0.5);
		let (a, b) = (y - h * 0.5, y + h * 0.5);
		let z = d * 0.5;
		[Vec3::new(x, a, -z), Vec3::new(x, a, z), Vec3::new(x, b, z), Vec3::new(x, b, -z)]
	});
}
