use bevy::prelude::*;

use crate::{SkyClock, SkyMood, SKY_PHASE_NIGHT};

/// A short-lived lighting treatment layered on the current sky clock sample.
#[derive(Resource, Default)]
pub struct SkyLightingPulse {
	active: Option<Pulse>,
}

struct Pulse {
	style: PulseStyle,
	timer: Timer,
}

#[derive(Clone, Copy)]
enum PulseStyle {
	Tint { tint: Vec3, brightness: f32 },
	Night,
}

impl SkyLightingPulse {
	pub fn start(&mut self, tint: Vec3, brightness: f32, seconds: f32) {
		self.active = Some(Pulse {
			style: PulseStyle::Tint { tint, brightness },
			timer: Timer::from_seconds(seconds, TimerMode::Once),
		});
	}

	/// Blend the rendered scene into the authored midnight mood. The original
	/// clock continues to run or stay paused independently.
	pub fn start_night(&mut self, seconds: f32) {
		self.active = Some(Pulse {
			style: PulseStyle::Night,
			timer: Timer::from_seconds(seconds, TimerMode::Once),
		});
	}

	pub fn clear(&mut self) {
		self.active = None;
	}

	pub fn is_active(&self) -> bool {
		self.active.is_some()
	}

	pub(crate) fn apply(&mut self, mut mood: SkyMood, delta: std::time::Duration) -> SkyMood {
		let Some(pulse) = self.active.as_mut() else { return mood };
		pulse.timer.tick(delta);
		if pulse.timer.is_finished() {
			self.clear();
			return mood;
		}
		let age = pulse.timer.elapsed_secs();
		let weight = (age / 0.40)
			.clamp(0.0, 1.0)
			.min((pulse.timer.remaining_secs() / 1.6).clamp(0.0, 1.0));
		let weight = weight * weight * (3.0 - 2.0 * weight);
		let (tint, brightness) = match pulse.style {
			PulseStyle::Night => {
				let night = SkyClock { phase: SKY_PHASE_NIGHT, ..SkyClock::golden() }.sample();
				return mood.lerp(night, weight);
			}
			PulseStyle::Tint { tint, brightness } => (tint, brightness),
		};
		let tint = Vec3::ONE.lerp(tint, weight);
		let brightness = 1.0 + (brightness - 1.0) * weight;
		mood.clear = modulate(mood.clear, tint * brightness);
		mood.zenith = modulate(mood.zenith, tint * brightness);
		mood.horizon = modulate(mood.horizon, tint * brightness);
		mood.nadir = modulate(mood.nadir, tint * brightness);
		mood.fog = modulate(mood.fog, tint * brightness);
		mood.sun_color = modulate(mood.sun_color, tint);
		mood.fill_color = modulate(mood.fill_color, tint);
		mood.sun_illuminance *= brightness;
		mood.fill_illuminance *= brightness;
		mood.ambient *= brightness;
		mood
	}
}

fn modulate(color: Color, tint: Vec3) -> Color {
	let linear = color.to_linear();
	Color::from(LinearRgba::new(
		linear.red * tint.x,
		linear.green * tint.y,
		linear.blue * tint.z,
		linear.alpha,
	))
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::time::Duration;

	#[test]
	fn lighting_expires_without_replacing_the_current_clock_pose() {
		let mut effect = SkyLightingPulse::default();
		let mut clock = SkyClock::default();
		effect.start(Vec3::new(0.5, 0.6, 1.0), 0.35, 3.0);
		let mood = clock.sample();
		let darkened = effect.apply(mood, Duration::from_secs(1));
		assert!(darkened.ambient < mood.ambient);
		assert_eq!(darkened.sun_pose(), mood.sun_pose());
		clock.phase += 0.05;
		let current = clock.sample();
		let restored = effect.apply(current, Duration::from_secs(2));
		assert_eq!(restored.ambient, current.ambient);
		assert_eq!(restored.sun_pose(), current.sun_pose());
		assert!(!effect.is_active());
	}

	#[test]
	fn midnight_pulse_affects_actual_sky_and_restores_the_advancing_clock() {
		let mut effect = SkyLightingPulse::default();
		let mut clock =
			SkyClock { phase: crate::SKY_PHASE_NOON, paused: false, ..SkyClock::golden() };
		effect.start_night(4.4);
		let mood = clock.sample();
		let night = effect.apply(mood, Duration::from_secs(1));
		assert!(night.sun_illuminance < mood.sun_illuminance * 0.02);
		assert!(night.ambient < mood.ambient * 0.06);
		assert!(!night.sun_above_horizon());
		assert!(night.day_weight < 0.05);
		clock.advance(5.0);
		let current = clock.sample();
		let restored = effect.apply(current, Duration::from_secs(4));
		assert_eq!(restored.phase, current.phase);
		assert_eq!(restored.ambient, current.ambient);
		assert_eq!(restored.sun_pose(), current.sun_pose());
		assert!(!effect.is_active());
	}
}
