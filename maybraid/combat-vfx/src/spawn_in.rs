//! Celestial wisps converge when a supported actor has its character art.

use bevy::prelude::*;
use character_ragdoll::Corpse;
use characters::{ActorBodyRig, CharacterRoot, PendingCharacterAssembly};
use damage::Downed;
use maybraid_session::WorldGameplayEnabled;
use maybraid_spawns_support::PendingActorSupport;
use maybraid_vfx::{EffectRecipe, SpawnVfxExt, VfxInstance, VfxLibrary, VfxSpawn};
use player::{Npc, Player};
use world_player::AwaitingTerrainSurface;

use crate::tint::resolve_spirit_palette;
use crate::{CombatEffect, SpiritTint};

/// The visible body is framed by a materialization effect for this instance.
#[derive(Component, Clone, Copy, Debug)]
pub struct SpiritMaterialize {
	pub effect: Entity,
}

#[derive(Component)]
pub(crate) struct SpiritSpawnPlayed;

pub use maybraid_vfx::{SPIRIT_SPAWN_REVEAL, SPIRIT_SPAWN_SECS};

const MAX_ACTIVE_ARRIVALS: usize = 8;
const ARRIVAL_VISIBILITY_RADIUS: f32 = 48.0;

type ReadyCombatants<'w, 's> = Query<
	'w,
	's,
	(Entity, &'static Children, Has<Player>),
	(
		With<ActorBodyRig>,
		Or<(With<Player>, With<Npc>)>,
		Without<PendingActorSupport>,
		Without<AwaitingTerrainSurface>,
		Without<Downed>,
		Without<SpiritSpawnPlayed>,
	),
>;

pub(crate) fn begin_spirit_materialize(
	gameplay: Option<Res<WorldGameplayEnabled>>,
	library: Option<Res<VfxLibrary>>,
	bodies: ReadyCombatants,
	viewers: Query<&GlobalTransform, With<Player>>,
	visuals: Query<
		&GlobalTransform,
		(With<CharacterRoot>, Without<PendingCharacterAssembly>, Without<Corpse>),
	>,
	tints: Query<&SpiritTint>,
	effects: Query<&CombatEffect>,
	mut commands: Commands,
) {
	let Some(library) = library else { return };
	if gameplay.is_some_and(|gameplay| !gameplay.0) {
		return;
	}
	let mut remaining = MAX_ACTIVE_ARRIVALS
		.saturating_sub(effects.iter().filter(|kind| matches!(kind, CombatEffect::Spirit)).count());
	for (body, children, player) in &bodies {
		let Some((visual, pose)) = children
			.iter()
			.find_map(|visual| visuals.get(visual).ok().map(|pose| (visual, pose)))
		else {
			continue;
		};
		let origin = pose.translation();
		commands.entity(body).try_insert(SpiritSpawnPlayed);
		let near = player
			|| viewers.iter().any(|viewer| {
				viewer.translation().distance_squared(origin) <= ARRIVAL_VISIBILITY_RADIUS.powi(2)
			});
		if !origin.is_finite() || !near || remaining == 0 {
			continue;
		}
		let effect = commands.spawn_vfx(
			&library.spirit_spawn.effect_definition(),
			VfxSpawn {
				transform: Transform::from_translation(origin + Vec3::Y * 0.4),
				intensity: crate::spirit_intensity(),
				palette: Some(resolve_spirit_palette(body, &tints)),
				seed: Some(body.to_bits() ^ visual.to_bits() ^ 0x5a17_5ca4),
				..default()
			},
		);
		commands.entity(effect).try_insert(CombatEffect::Spirit);
		commands.entity(visual).try_insert(SpiritMaterialize { effect });
		remaining = remaining.saturating_sub(1);
		debug!(?body, ?effect, "combatant materialized with spirit wisps");
	}
}

pub(crate) fn finish_spirit_materialize(
	materializing: Query<(Entity, &SpiritMaterialize)>,
	instances: Query<&VfxInstance>,
	mut commands: Commands,
) {
	for (visual, materialize) in &materializing {
		if !instances.contains(materialize.effect) {
			commands.entity(visual).try_remove::<SpiritMaterialize>();
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::impact::tests::stub_library;

	#[test]
	fn waits_for_a_bound_ready_actor_then_plays_once_without_hiding_it() -> anyhow::Result<()> {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, TransformPlugin))
			.insert_resource(stub_library())
			.add_systems(
				PostUpdate,
				(begin_spirit_materialize, finish_spirit_materialize)
					.chain()
					.after(bevy::transform::TransformSystems::Propagate),
			);
		let at = Vec3::new(1750.0, -350.0, 1005.0);
		app.world_mut().spawn((Player, Transform::from_translation(at)));
		let body = app.world_mut().spawn((Npc, Transform::from_translation(at))).id();
		let visual = app
			.world_mut()
			.spawn((CharacterRoot, ChildOf(body), Transform::IDENTITY, Visibility::Inherited))
			.id();
		app.update();
		assert!(app.world().get::<SpiritMaterialize>(visual).is_none());

		let rig = app.world_mut().spawn(ChildOf(visual)).id();
		app.world_mut().entity_mut(body).insert(ActorBodyRig::of(rig));
		app.update();
		let effect = app
			.world()
			.get::<SpiritMaterialize>(visual)
			.ok_or_else(|| anyhow::anyhow!("ready actor materialization"))?
			.effect;
		assert_eq!(app.world().get::<Visibility>(visual), Some(&Visibility::Inherited));
		let effect_pose = app
			.world()
			.get::<Transform>(effect)
			.ok_or_else(|| anyhow::anyhow!("effect pose"))?;
		assert_eq!(effect_pose.translation, at + Vec3::Y * 0.4);

		app.world_mut().despawn(effect);
		app.update();
		assert!(app.world().get::<SpiritMaterialize>(visual).is_none());
		assert_eq!(app.world().get::<Visibility>(visual), Some(&Visibility::Inherited));
		Ok(())
	}
}
