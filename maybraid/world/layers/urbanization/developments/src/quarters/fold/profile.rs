//! Sections of the cast shells. The renderer sweeps each profile once per
//! material at two resolutions. The walking probes use the same sections.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FoldSkin {
	Vane,
	Return,
	Conductor,
	Edge,
	Deck,
	Flank,
	Fin,
	Eave,
	Hood,
	Skylight,
	Soffit,
	Fork,
	Cable,
	Rib,
	Brace,
	Bridge,
}

fn section(a: Vec3, b: Vec3, depth: Vec3) -> [Vec3; 4] {
	[a - depth, b - depth, b + depth, a + depth]
}

impl FoldSkin {
	pub fn closed(self) -> bool {
		matches!(self, Self::Hood | Self::Skylight | Self::Soffit)
	}

	pub fn steps(self, coarse: bool) -> usize {
		use FoldSkin::*;
		let fine = match self {
			Hood | Skylight | Soffit => 48,
			Vane | Return | Conductor | Edge => 36,
			Fin | Flank | Deck | Eave => 28,
			_ => 20,
		};
		if coarse {
			fine / 2
		} else {
			fine
		}
	}

	pub fn section(self, t: f32) -> [Vec3; 4] {
		use FoldSkin::*;
		match self {
			// A return conductor follows the inside of the field blade.
			// The pair exchanges banks above the flight line, passing on
			// opposite sides of the bridge with a gap between the tips.
			Vane | Return | Conductor | Edge => {
				let bow = (t * PI).sin();
				let tip = t.powi(5);
				let x = 13.25 - 2.85 * (t * TAU).sin() - 17.8 * tip;
				let z = 2.55 + 1.55 * t - 1.95 * tip;
				let width = 0.16 + 1.95 * (1. - t) + 1.85 * bow * bow;
				let p = |f: f32| v(x + width * f, t, z + f * 0.47 * bow);
				let thickness = 0.079 + 1.03 * (1. - t) + 0.48 * bow;
				let d = Vec3::Z * thickness;
				match self {
					Vane => section(p(-0.45), p(0.71), d),
					Edge => section(p(0.68), p(0.79), d * 1.06),
					Return => section(p(-1.18 - 0.42 * bow), p(-0.83 - 0.39 * bow), d * 0.62),
					_ => section(p(-1.24 - 0.42 * bow), p(-1.16 - 0.42 * bow), d * 0.44),
				}
			}
			// Flared apron around the occupied half ellipse. It folds up
			// at the two shoulders and drops under the projecting nose.
			Deck | Flank | Fin | Eave => {
				let a = (t - 0.5) * PI;
				let (s, c) = a.sin_cos();
				let flare = 0.125 * c.powi(4) + 0.105 * (3. * a).sin().powi(2);
				let lip = 0.95 + 1.25 * s.powi(6) - 0.61 * c.powi(6) + 0.38 * (a * 3.).sin();
				let p =
					|u: f32, y: f32| v(-c * (1. + u * (0.056 + flare)), y, s * (1. + 0.079 * u));
				match self {
					Deck => [p(-0.32, -0.44), p(0.92, -0.48), p(0.99, -0.1), p(-0.32, -0.1)],
					Flank => [p(-0.05, -0.46), p(0.57, -0.67), p(1., lip), p(0.81, lip)],
					Fin => [
						p(0.78, lip - 0.025),
						p(1.04, lip - 0.025),
						p(1.06, lip + 0.092),
						p(0.78, lip + 0.092),
					],
					_ => [p(0.04, -0.46), p(0.41, -0.89), p(0.49, -0.91), p(0.74, -0.47)],
				}
			}
			// An eccentric light well cut through a swept, hollow cowl.
			// The rim rises to a windward point above the stair.
			Hood | Skylight | Soffit => {
				let (s, c) = (TAU * t).sin_cos();
				let crest = (0.5 + 0.5 * c).powi(4);
				let rim = v(0.91 * c + 0.11, 0.18 + 0.82 * crest, 0.94 * s);
				let well = v(0.46 * c - 0.14, 0.27 + 0.33 * crest, 0.43 * s);
				let base = v(0.85 * c, 0., 0.86 * s);
				match self {
					Hood => [well, rim, rim - Vec3::Y * 0.082, well - Vec3::Y * 0.082],
					Skylight => [
						well - Vec3::Y * 0.21,
						well * v(0.93, 1., 0.92) - Vec3::Y * 0.21,
						well * v(0.93, 1., 0.92) + Vec3::Y * 0.025,
						well + Vec3::Y * 0.025,
					],
					_ => [
						rim - Vec3::Y * 0.054,
						base,
						base * 0.94,
						rim * v(0.94, 1., 0.94) - Vec3::Y * 0.054,
					],
				}
			}
			// Hoist spars fork away from the drum and curl over the yard.
			Fork | Cable | Rib => {
				let bow = (PI * t).sin();
				let x = 3.85 - 11.4 * t.powi(3) + 1.57 * bow;
				let w = 0.065 + 1.97 * (1. - t) + 1.2 * bow;
				let at = |u: f32| v(x + w * u, t, 0.8 * bow * u);
				let d = Vec3::Z * (0.072 + 1.31 * (1. - t));
				match self {
					Fork => section(at(-0.72), at(1.), d),
					Cable => section(at(-0.85), at(-0.69), d * 1.03),
					_ => section(at(-1. - 1.46 * bow), at(-0.88 - 1.26 * bow), d * 0.59),
				}
			}
			// An elbow turns through a quarter circle to carry the roof.
			Brace => {
				let a = t * FRAC_PI_2;
				let p = |r: f32| v(1. - a.cos() * r, a.sin() * r, 0.);
				section(p(1.08), p(0.94), Vec3::Z * 0.26)
			}
			Bridge => {
				let x = 2. * t - 1.;
				let keel = 0.42 + 0.59 * (1. - x * x);
				let p = |y, z| v(x, y, z);
				[p(-keel, 0.41), p(-0.12, 1.), p(-0.12, -1.), p(-keel, -0.41)]
			}
		}
	}
}
