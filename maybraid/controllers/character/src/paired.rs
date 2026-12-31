//! Actor-local claim on the two stick channels. The router still owns source
//! capture and shell delivery. Equipment installs this only for participating actors.
use bevy::prelude::*;
use maybraid_controllers_core::RouteBinding;

#[derive(Component, Default)]
pub struct PairedSticks {
	last: Option<(Option<RouteBinding>, u64)>,
	aligned: f32,
}

impl PairedSticks {
	/// Resolve a movement replacement without changing either hand sample.
	pub(crate) fn step(
		&mut self,
		binding: Option<RouteBinding>,
		seq: u64,
		dt: f32,
		[left, right]: [Vec2; 2],
	) -> Vec2 {
		if self.last != Some((binding, seq.wrapping_sub(1))) {
			self.aligned = 0.;
		}
		self.last = Some((binding, seq));
		let strength = left.length().min(right.length()).min(1.);
		let committed = self.aligned + f32::EPSILON >= 0.09;
		let angle: f32 = if committed { 45. } else { 30. };
		if strength < (if committed { 0.55 } else { 0.65 })
			|| left.normalize_or_zero().dot(right.normalize_or_zero()) < angle.to_radians().cos()
		{
			self.aligned = 0.;
			return Vec2::ZERO;
		}
		self.aligned += dt.min(0.05);
		if self.aligned + f32::EPSILON < 0.09 {
			return Vec2::ZERO;
		}
		(left + right).normalize_or_zero() * strength * 0.55
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn crossing_and_gaps_do_not_walk() {
		let mut state = PairedSticks::default();
		let mut tick = |n, a, b| state.step(None, n, 0.03, [a, b]);
		let y = Vec2::Y;
		let wide = Vec2::from_angle(36f32.to_radians()).rotate(y);
		assert_eq!(tick(1, y, wide), Vec2::ZERO);
		assert_eq!(tick(2, y, y), Vec2::ZERO);
		assert_eq!(tick(3, y, y), Vec2::ZERO);
		assert!(tick(4, y, y).abs_diff_eq(y * 0.55, 0.001));
		assert!(tick(5, y, wide).y > 0.);
		assert_eq!(tick(6, y, -y), Vec2::ZERO);
		assert_eq!(tick(7, y, y), Vec2::ZERO);
		assert_eq!(tick(8, y, y), Vec2::ZERO);
		assert_eq!(tick(10, y, y), Vec2::ZERO);
		assert_eq!(tick(11, y, y * 0.25), Vec2::ZERO);
	}
}
