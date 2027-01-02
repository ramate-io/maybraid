use bevy_math::{vec2, Vec2};

// Project lots and lanes onto both pairs of axes. A setback from the
// corners alone would miss long stairs crossing a narrow service court.
#[derive(Clone, Copy)]
pub struct Strip {
	pub p: Vec2,
	pub dir: Vec2,
	pub half: Vec2,
}
impl Strip {
	pub fn between(a: Vec2, b: Vec2, width: f32) -> Self {
		Self { p: a.midpoint(b), dir: (b - a).normalize(), half: vec2(a.distance(b) * 0.5, width) }
	}
	pub fn hits(self, b: Self) -> bool {
		let reach =
			|a: Self, d: Vec2| a.dir.dot(d).abs() * a.half.x + a.dir.perp_dot(d).abs() * a.half.y;
		[self.dir, self.dir.perp(), b.dir, b.dir.perp()]
			.into_iter()
			.all(|d| (self.p - b.p).dot(d).abs() < reach(self, d) + reach(b, d))
	}
}
