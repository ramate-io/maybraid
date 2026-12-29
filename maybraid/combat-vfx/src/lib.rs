//! Combat impacts and spiritual arrival/retirement in the shared VFX library.

mod impact;
mod knobs;
mod spawn_in;
mod spirit;
mod tint;

use bevy::prelude::*;
use bevy::transform::TransformSystems;
use character_ragdoll::CharacterRagdollSystems;
use damage::DamageSystems;
use maybraid_session::WorldPlaySessionEnded;

pub use impact::{CombatOozeTint, DEFAULT_OOZE_TINT};
pub use knobs::{ooze_intensity, spirit_intensity};
pub use spawn_in::{SpiritMaterialize, SPIRIT_SPAWN_REVEAL, SPIRIT_SPAWN_SECS};
pub use spirit::{SpiritDissolveStarted, SPIRIT_DISSOLVE_SECS};
pub use tint::{SpiritTint, DEFAULT_SPIRIT_TINT};

#[derive(Component)]
pub(crate) enum CombatEffect {
	Impact,
	Spirit,
}

pub struct CombatVfxPlugin;

impl Plugin for CombatVfxPlugin {
	fn build(&self, app: &mut App) {
		app.add_message::<WorldPlaySessionEnded>()
			.add_systems(
				PostUpdate,
				impact::spawn_ooze_on_damage
					.after(DamageSystems::Apply)
					// Damage targets still carry their actor markers here.
					.before(DamageSystems::Down)
					.after(TransformSystems::Propagate),
			)
			.add_systems(
				PostUpdate,
				(
					spawn_in::begin_spirit_materialize,
					spawn_in::finish_spirit_materialize,
					spirit::begin_spirit_dissolve,
					clear_effects_at_session_end,
				)
					.chain()
					.after(TransformSystems::Propagate)
					.after(CharacterRagdollSystems::Handoff),
			);
	}
}

fn clear_effects_at_session_end(
	mut ended: MessageReader<WorldPlaySessionEnded>,
	effects: Query<Entity, With<CombatEffect>>,
	mut commands: Commands,
) {
	if ended.read().count() != 0 {
		for effect in &effects {
			commands.entity(effect).try_despawn();
		}
	}
}
