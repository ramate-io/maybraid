//! One side of the rain vault swells into a high intake. The projecting
//! mouth and its lining share stations so the bronze arris stays attached.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RainSkin {
	Vault,
	Strap,
	Collar,
	Edge,
	Lining,
	Cup,
	Lip,
}
impl RainSkin {
	pub fn steps(self, coarse: bool) -> usize {
		let n = match self {
			Self::Cup | Self::Lip => 36,
			_ => 24,
		};
		if coarse {
			n / 2
		} else {
			n
		}
	}
	pub fn section(self, t: f32) -> [Vec3; 4] {
		use RainSkin::*;
		if matches!(self, Cup | Lip) {
			// Open horseshoe surrounding the centre of a bearing.
			let a = (t - 0.5) * PI * 1.77;
			let (s, c) = a.sin_cos();
			let p = |r: f32, z: f32| v(r * s, r * c, z - 0.19 * c);
			let end = (PI * t).sin();
			let (outer, inner, z, d) = if self == Cup {
				(1., 0.85 - 0.23 * end, 0., 0.42)
			} else {
				(1.02, 0.96, -0.39, 0.08)
			};
			return [p(outer, z + d), p(outer, z - d), p(inner, z - d), p(inner, z + d)];
		}
		let a = PI * (t - 0.5);
		let (s, c) = a.sin_cos();
		let ridge = c * (0.68 + 0.54 * s);
		let point = |r: f32, z: f32| {
			let flare = (0.5 + 0.5 * s).powi(3);
			v(
				s * r,
				(ridge + 0.13) * r - 0.13 - 0.17 * (z + 1.) * c,
				z - (1. - z) * (0.052 * c + 0.092 * flare),
			)
		};
		let (r, i, front, back) = match self {
			Strap => (1.012, 0.96, -0.41, -0.36),
			Collar => (1.012, 0.96, 0.33, 0.39),
			Vault => (1., 0.934, -1., 1.),
			Edge => (1.014, 0.934, -1.018, -0.955),
			_ => (0.935, 0.857, -1.008, -0.54),
		};
		[point(r, back), point(r, front), point(i, front), point(i, back)]
	}
}
