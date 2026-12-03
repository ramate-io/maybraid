//! Sparse runtime grains assembled from shared particle bursts.
use crate::{EffectLayerGroup, ParticleBurst};
use bevy::prelude::*;

/// Sparse grain choreography. Only initial distributions are authored; Hanabi
/// evaluates motion at runtime using the owning instance's seed and playback.
#[derive(Clone, Debug)]
pub struct DustGrains {
	pub count: u32,
	pub bursts: u32,
	pub radius: f32,
	pub direction: Vec3,
	pub strength: f32,
	pub delay: f32,
	pub interval: f32,
	pub color: Color,
}

impl Default for DustGrains {
	fn default() -> Self {
		Self {
			count: 28,
			bursts: 4,
			radius: 0.6,
			direction: Vec3::Z,
			strength: 1.0,
			delay: 0.2,
			interval: 0.3,
			color: Color::linear_rgb(0.65, 0.44, 0.25),
		}
	}
}

impl DustGrains {
	pub fn layers(&self) -> EffectLayerGroup {
		let bursts = self.bursts.min(self.count).min(32);
		EffectLayerGroup::from_groups((0..bursts).map(|index| {
			let count = self.count / bursts + u32::from(index < self.count % bursts);
			ParticleBurst {
				count,
				spawn_radius: self.radius,
				direction: self.direction,
				spread: 0.7,
				speed: Vec2::new(0.15, 0.7) * self.strength,
				upward_speed: Vec2::new(0.1, 0.5) * self.strength,
				lifetime: Vec2::new(0.45, 1.1),
				size: Vec2::new(0.008, 0.018),
				gravity: Vec3::new(0.0, -0.5, 0.0),
				color: self.color,
			}
			.layer()
			.with_name(format!("grain burst {}", index + 1))
			.into_group()
			.delayed(self.delay + index as f32 * self.interval)
		}))
	}
}
