//! Real-time VFX: particles, flipbooks, mesh lobes, and short-lived composite hosts.
//!
//! Domain shaders and world materials stay in their crates. This lib is the
//! effect graph — concepts land here before they are wired into firearms or world.
//!
//! First delivery ([#945](https://github.com/ramate-io/maybraid/issues/945)):
//! reusable flash / fireball / smoke / sparks layers and the composed
//! `fiery_explosion`.

// Allow the derive to use the same absolute path inside this crate and in examples/tests.
extern crate self as maybraid_vfx;

pub mod composition;
pub mod effects;
pub mod flipbook_ref;
pub mod inspection;
pub mod layers;
pub mod library;
pub mod lifecycle;
pub mod membership;
pub mod mesh_ref;
pub mod motion;
pub mod names;
pub mod palette;
pub mod parts;
pub mod seed;
pub mod spawn;
pub mod volume_flipbook_ref;

pub use maybraid_vfx_macros::EffectRecipe;

pub use bevy_hanabi::prelude::EffectProperties;
pub use composition::{
	EffectDefinition, EffectLayer, EffectLayerGroup, EffectPart, EffectRecipe, FlipbookPart,
	LightPulse, LobeKind, LobeSpec, MeshLayout, MeshPart, ParticlePart, ParticleShade,
	SoundwavePart, VolumeFlipbookPart,
};
pub use effects::dust::Dust;
pub use effects::fiery_explosion::FieryExplosion;
pub use effects::ooze_burst::OozeBurst;
pub use effects::soundwave::Soundwave;
pub use effects::spirit_dissolve::SpiritDissolve;
pub use effects::spirit_spawn::SpiritSpawn;
pub use flipbook_ref::FlipbookRef;
pub use inspection::{VfxLayerInfo, VfxLoadFailure};
pub use layers::dust::DustLayer;
pub use layers::soundwave::{
	attach_soundwave_trail, fade_trail, SOUNDWAVE_STREAK_NAME, SOUNDWAVE_WISP_NAME,
};
pub use layers::spirit::SPIRIT_DISSOLVE_SECS;
pub use layers::spirit_spawn::{SPIRIT_SPAWN_REVEAL, SPIRIT_SPAWN_SECS};
pub use library::{canonicalize_effect_name, VfxLibrary};
pub use mesh_ref::MeshRef;
pub use motion::{Easing, LayerMotion, LayerVariation, ScalarCurve};
pub use names::{
	DUST, FIERY_EXPLOSION, FIREBALL, FLASH, OOZE_BURST, SMOKE, SOUNDWAVE, SPARKS, SPIRIT_DISSOLVE,
	SPIRIT_SPAWN,
};
pub use palette::ExplosionPalette;
pub use parts::flipbook_card::{DustMaterial, DustPlugin, VfxDust};
pub use parts::god_beam::GodBeamAssets;
pub use parts::lobe::{LobeMaterial, LobeMaterialPlugin};
pub use parts::packaged::{
	PackagedFlipbook, PackagedVfxPlugin, PackagedVolumeFlipbook, StaticVolume,
	VolumeFlipbookManifest,
};
pub use parts::particle::burst::ParticleBurst;
pub use parts::particle::{FlipbookAsset, VfxFlipbooks};
pub use parts::soundwave::{
	soundwave_torus_mesh, soundwave_trail_transform, soundwave_transform, soundwave_wake_mesh,
	soundwave_wake_transform, SoundwaveMaterial, SoundwaveMaterialPlugin, SOUNDWAVE_MAJOR,
	SOUNDWAVE_MINOR, SOUNDWAVE_WAKE_ALONG,
};
pub use parts::toon_dissolve::{
	DissolveNoise, MeshDissolve, NoiseOctave, ToonDissolve, ToonDissolveMaterial,
	ToonDissolvePlugin,
};
pub use parts::volume_flipbook::{VfxVolumeFlipbook, VolumeFlipbookMaterial, VolumeFlipbookPlugin};
pub use spawn::{
	spawn_vfx, Effect, SpawnVfxExt, Vfx, VfxInstance, VfxSpawn, MAX_PLAYBACK, MIN_PLAYBACK,
};
pub use volume_flipbook_ref::VolumeFlipbookRef;

use bevy::prelude::*;
use bevy_hanabi::HanabiPlugin;

use crate::library::setup_vfx_library;
use crate::lifecycle::vfx_lifecycle_plugin;

/// Registers Hanabi, the lobe material, compiled definitions, and instance cleanup.
pub struct VfxPlugin;

impl Plugin for VfxPlugin {
	fn build(&self, app: &mut App) {
		if !app.is_plugin_added::<PackagedVfxPlugin>() {
			app.add_plugins(PackagedVfxPlugin);
		}
		if !app.is_plugin_added::<parts::live_density::LiveDensityPlugin>() {
			app.add_plugins(parts::live_density::LiveDensityPlugin);
		}
		if !app.is_plugin_added::<VolumeFlipbookPlugin>() {
			app.add_plugins(VolumeFlipbookPlugin);
		}
		if !app.is_plugin_added::<DustPlugin>() {
			app.add_plugins(DustPlugin);
		}
		if !app.is_plugin_added::<HanabiPlugin>() {
			app.add_plugins(HanabiPlugin);
		}
		if !app.is_plugin_added::<LobeMaterialPlugin>() {
			app.add_plugins(LobeMaterialPlugin);
		}
		if !app.is_plugin_added::<ToonDissolvePlugin>() {
			app.add_plugins(ToonDissolvePlugin);
		}
		if !app.is_plugin_added::<SoundwaveMaterialPlugin>() {
			app.add_plugins(SoundwaveMaterialPlugin);
		}
		app.init_resource::<parts::particle::burst::BurstAssets>();
		app.add_systems(Startup, setup_vfx_library);
		vfx_lifecycle_plugin(app);
	}
}
