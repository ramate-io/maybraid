//! Lane consumers for [`crate::cues`] emitted by [`crate::adapter`].
//!
//! | Cue | Provider | Status on `main` |
//! | --- | --- | --- |
//! | [`ParadeExplosionCue`] | `maybraid-vfx` `fiery_explosion` | wired |
//! | [`SpatialRumbleCue`] | `maybraid-spatial-rumble` | wired |
//! | [`BrayAnimationCue`] | `character-motion` `AnimClip::epiphant_bray` | wired ([#1141](https://github.com/ramate-io/maybraid/pull/1141)) |
//! | mouth / [`BikanwardaMouthSocket`] | `character_motion::sample_bray_mouth_emit` | wired |
//! | [`GodBeamVfxCue`] | `maybraid-vfx` God Beam column | wired |
//! | [`SonicWaveVfxCue`] | `maybraid-vfx` `soundwave` | wired (directional compression-edge shader) |
//! | [`EyeGlowCue`] | `characters::EyeGlowControl` | **pending** [#1152](https://github.com/ramate-io/maybraid/pull/1152) (`eye-glow` feature) |

mod bray_animation;
mod driven_vfx;
mod eye_glow;
mod mouth_emit;
mod parade_vfx;
mod rumble;
mod sound;

use bevy::prelude::*;

pub use crate::lanes::BikanwardaPresentationSystems;
pub use eye_glow::PendingEyeGlow;

/// Maps stable Bikanwarda cues onto landed presentation providers.
///
/// Requires `presentation-consumers` (default). Gameplay and the cue adapter stay
/// available without this plugin — encounters can subscribe manually.
pub struct BikanwardaPresentationConsumersPlugin {
	/// Present God Beam windup and the live damage column.
	pub god_beam: bool,
}

impl Default for BikanwardaPresentationConsumersPlugin {
	fn default() -> Self {
		Self { god_beam: true }
	}
}

impl Plugin for BikanwardaPresentationConsumersPlugin {
	fn build(&self, app: &mut App) {
		parade_vfx::plugin(app);
		rumble::plugin(app);
		sound::plugin(app);
		bray_animation::plugin(app);
		mouth_emit::plugin(app);
		eye_glow::plugin(app);
		driven_vfx::plugin(app, self.god_beam);
	}
}
