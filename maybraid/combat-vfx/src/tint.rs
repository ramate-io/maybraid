//! Per-body hues for arrival and departure strokes.

use bevy::prelude::*;
use maybraid_vfx::ExplosionPalette;

/// Base pigment for this character’s spirit effect.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct SpiritTint(pub Color);

pub const DEFAULT_SPIRIT_TINT: Color = Color::srgb(0.16, 0.82, 0.96);

impl Default for SpiritTint {
	fn default() -> Self {
		Self(DEFAULT_SPIRIT_TINT)
	}
}

impl SpiritTint {
	pub fn palette(self) -> ExplosionPalette {
		ExplosionPalette::spirit_burst(self.0)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn spirit_burst_tracks_tint() {
		let cyan = SpiritTint(DEFAULT_SPIRIT_TINT).palette();
		let rose = SpiritTint(Color::srgb(1.0, 0.22, 0.55)).palette();
		assert!(rose.fire_hot.red > cyan.fire_hot.red + 0.15);
		assert!(cyan.fire_hot.blue > rose.fire_hot.blue + 0.1);
	}
}
