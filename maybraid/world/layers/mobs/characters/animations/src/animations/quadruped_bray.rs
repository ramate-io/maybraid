//! Epiphant Bray: load onto the hind feet, rear and stomp, then settle.

use bevy::prelude::Vec3;

use crate::animations::smoothstep;
use crate::Progress;

/// Normalized forelimb touchdown. Attack windup ends at this marker.
pub const SONIC_EMIT_NORM: f32 = 0.64;

/// Epiphant head rig bone that carries the nose mesh (see `species/epiphant/recipe.rs`).
pub const MOUTH_EMIT_SOCKET: &str = "nose_socket";

/// Fallback mouth origin in the body neck's local space.
pub const MOUTH_EMIT_NECK_LOCAL: Vec3 = Vec3::new(0.0, 0.05, 0.55);

/// Bray intensity knobs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EpiphantBray {
	/// Head turn into the stomp (radians, `neck_turn`).
	pub flick_turn: f32,
	/// Upward neck nod at the stomp.
	pub flick_nod: f32,
	/// Anticipation pull-back before lifting the chest.
	pub anticipation: f32,
}

impl Default for EpiphantBray {
	fn default() -> Self {
		Self { flick_turn: 0.30, flick_nod: 0.19, anticipation: 0.18 }
	}
}

impl EpiphantBray {
	pub fn anticipation_weight(progress: f32) -> f32 {
		bump(progress, 0.0, 0.10, 0.24)
	}

	pub fn rear_weight(progress: f32) -> f32 {
		let t = Progress(progress).clamp();
		if t <= 0.43 {
			return smoothstep(((t - 0.12) / 0.24).clamp(0.0, 1.0));
		}
		let drop = ((t - 0.43) / (SONIC_EMIT_NORM - 0.43)).clamp(0.0, 1.0);
		1.0 - drop * drop
	}

	pub fn forelimb_tuck(progress: f32) -> f32 {
		bump(progress, 0.17, 0.37, SONIC_EMIT_NORM)
	}

	pub fn landing_weight(progress: f32) -> f32 {
		bump(progress, SONIC_EMIT_NORM, 0.70, 0.91)
	}

	pub fn flick_weight(progress: f32) -> f32 {
		bump(progress, 0.55, SONIC_EMIT_NORM, 0.85)
	}

	pub fn neck_turn(self, progress: f32) -> f32 {
		Self::flick_weight(progress) * self.flick_turn
	}

	pub fn neck_nod(self, progress: f32) -> f32 {
		-Self::anticipation_weight(progress) * self.anticipation
			+ Self::rear_weight(progress) * 0.16
			+ Self::flick_weight(progress) * self.flick_nod
	}
}

fn bump(t: f32, start: f32, peak: f32, end: f32) -> f32 {
	if t <= peak {
		smoothstep(((t - start) / (peak - start)).clamp(0.0, 1.0))
	} else {
		smoothstep(((end - t) / (end - peak)).clamp(0.0, 1.0))
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn sonic_emit_marks_touchdown_and_stomp() {
		assert!(EpiphantBray::rear_weight(0.38) > 0.99);
		assert!(EpiphantBray::rear_weight(SONIC_EMIT_NORM - 0.04) > 0.3);
		assert_eq!(EpiphantBray::rear_weight(SONIC_EMIT_NORM), 0.0);
		assert_eq!(EpiphantBray::forelimb_tuck(SONIC_EMIT_NORM), 0.0);
		assert_eq!(EpiphantBray::flick_weight(SONIC_EMIT_NORM), 1.0);
	}

	#[test]
	fn recovery_returns_neck_channels_toward_rest() {
		let bray = EpiphantBray::default();
		assert!(bray.neck_turn(SONIC_EMIT_NORM) > 0.15);
		assert_eq!(bray.neck_turn(1.0), 0.0);
		assert_eq!(bray.neck_nod(1.0), 0.0);
	}
}
