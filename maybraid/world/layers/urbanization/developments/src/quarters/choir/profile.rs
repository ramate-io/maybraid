//! Each side of the lower casing lifts towards the balcony, leaving a
//! crescent of open sky. The brass edge uses the same stations as the shell.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PodSkin {
	Mantle,
	Hem,
	Brow,
	Shade,
	Rim,
	Keel,
	Lace,
}
impl PodSkin {
	pub fn closed(self) -> bool {
		matches!(self, Self::Shade | Self::Rim | Self::Keel | Self::Lace)
	}
	pub fn steps(self, coarse: bool) -> usize {
		if coarse {
			36
		} else {
			72
		}
	}
	pub fn section(self, t: f32) -> [Vec3; 4] {
		use PodSkin::*;
		let a = if self.closed() { t * TAU } else { 0.82 + t * (TAU - 1.64) };
		let r = ray(a);
		let edge = |radius: f32, y: f32| r * radius + Vec3::Y * y;
		let wall = |radius: f32, y: f32, w: f32, h: f32| {
			[edge(radius, y), edge(radius, y + h), edge(radius - w, y + h), edge(radius - w, y)]
		};
		let wave = (3. * a + 0.75).sin();
		let billow = (9. * a + 0.36).cos();
		let lip = 3.19 + 0.41 * wave + 0.09 * billow;
		let eave = 0.947 + 0.102 * (3. * a).cos() + 0.066 * billow;
		let rise = (PI * t).sin().max(0.).powf(0.73);
		let hem = 0.42 + 1.64 * rise + 0.63 * (2. * a + 0.8).sin() * rise;
		let toe = 0.868 + 0.026 * wave;
		match self {
			Mantle => [edge(toe, 0.), edge(0.965, hem), edge(0.924, hem), edge(toe - 0.034, 0.)],
			Hem => wall(0.974, hem - 0.064, 0.059, 0.093),
			Brow => [
				edge(0.994, 3.48 - 0.66 * rise + 0.32 * wave),
				edge(0.95, 3.75),
				edge(0.887, 3.75),
				edge(0.953, 3.48 - 0.66 * rise + 0.32 * wave),
			],
			Shade => [
				edge(eave, lip),
				edge(0.308, 4.91),
				edge(0.29, 4.67),
				edge(eave - 0.014, lip - 0.13),
			],
			Rim => wall(eave + 0.009, lip - 0.152, 0.038, 0.187),
			Keel => [edge(0.34, -1.79), edge(0.91, -0.22), edge(0.86, -0.1), edge(0.32, -1.49)],
			Lace => wall(0.913, -0.28, 0.046, 0.09),
		}
	}
}
