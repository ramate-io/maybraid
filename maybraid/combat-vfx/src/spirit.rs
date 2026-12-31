//! Dissolve the settled visual while shared damage cleanup owns its lifetime.

use bevy::prelude::*;
use character_ragdoll::Corpse;
use characters::CharacterRoot;
use damage::DespawnAfter;
use maybraid_session::WorldGameplayEnabled;
use maybraid_vfx::{EffectRecipe, SpawnVfxExt, VfxInstance, VfxLibrary, VfxSpawn};

use crate::tint::resolve_spirit_palette;
use crate::{CombatEffect, SpiritTint};

#[derive(Component)]
pub struct SpiritDissolveStarted;

#[derive(Component)]
pub(crate) struct CorpseSettleClock(Timer);

pub use maybraid_vfx::SPIRIT_DISSOLVE_SECS;

// Match the ragdoll solver's normal simulation window. An already-expiring
// corpse keeps its original deadline and can begin a little sooner.
const SETTLE_SECS: f32 = 1.5;
// Let the emitter establish its first visible wisps over the resting pose.
#[derive(Component)]
pub(crate) struct SpiritOverlap(Entity);

const MAX_ACTIVE_DISSOLVES: usize = 12;

pub(crate) fn begin_spirit_dissolve(
	time: Res<Time>,
	gameplay: Option<Res<WorldGameplayEnabled>>,
	library: Option<Res<VfxLibrary>>,
	mut corpses: Query<
		(Entity, &ChildOf, &GlobalTransform, Option<&mut CorpseSettleClock>),
		(With<Corpse>, With<CharacterRoot>, Without<SpiritDissolveStarted>),
	>,
	queued: Query<&DespawnAfter>,
	tints: Query<&SpiritTint>,
	effects: Query<&CombatEffect>,
	overlaps: Query<(Entity, &SpiritOverlap)>,
	instances: Query<&VfxInstance>,
	mut commands: Commands,
) {
	let Some(library) = library else { return };
	if gameplay.is_some_and(|gameplay| !gameplay.0) {
		return;
	}
	for (visual, overlap) in &overlaps {
		// Use the effect clock. A cold GPU pipeline can spend several frames
		// preparing its emitters. If it fails, normal corpse cleanup still runs.
		if instances.get(overlap.0).is_ok_and(|fx| fx.armed && fx.age >= 0.32) {
			commands.entity(visual).remove::<SpiritOverlap>().try_insert(Visibility::Hidden);
		}
	}
	let mut remaining = MAX_ACTIVE_DISSOLVES
		.saturating_sub(effects.iter().filter(|kind| matches!(kind, CombatEffect::Spirit)).count());
	for (visual, parent, pose, clock) in &mut corpses {
		let origin = pose.translation();
		if !origin.is_finite() {
			continue;
		}
		let Ok(despawn) = queued.get(parent.parent()) else { continue };
		let Some(mut clock) = clock else {
			commands
				.entity(visual)
				.try_insert(CorpseSettleClock(Timer::from_seconds(SETTLE_SECS, TimerMode::Once)));
			continue;
		};
		if !clock.0.tick(time.delta()).is_finished()
			&& despawn.remaining_secs() > SPIRIT_DISSOLVE_SECS
		{
			continue;
		}
		if remaining == 0 {
			continue;
		}
		let effect = commands.spawn_vfx(
			&library.spirit_dissolve.effect_definition(),
			VfxSpawn {
				transform: Transform::from_translation(origin + Vec3::Y * 0.4),
				intensity: crate::spirit_intensity(),
				palette: Some(resolve_spirit_palette(parent.parent(), &tints)),
				seed: Some(visual.to_bits() ^ 0x5a17_d15c),
				..default()
			},
		);
		commands.entity(effect).try_insert(CombatEffect::Spirit);
		commands
			.entity(visual)
			.try_insert((SpiritDissolveStarted, SpiritOverlap(effect)));
		remaining -= 1;
		debug!(?visual, ?effect, "retiring corpse dispersed as spirit wisps");
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::impact::tests::stub_library;
	use bevy::time::TimeUpdateStrategy;
	use std::time::Duration;

	#[test]
	fn dissolve_preserves_the_normal_parent_and_corpse_deadline() {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, TransformPlugin))
			.insert_resource(stub_library())
			.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
			.add_systems(PostUpdate, begin_spirit_dissolve)
			.add_systems(Last, damage::tick_queued_despawns);
		let body = app.world_mut().spawn(DespawnAfter::seconds(2.0)).id();
		let visual = app
			.world_mut()
			.spawn((
				Corpse { source: None, point: Vec3::ZERO, inherited_velocity: Vec3::ZERO },
				CharacterRoot,
				GlobalTransform::IDENTITY,
				ChildOf(body),
			))
			.id();
		app.update();
		app.update();
		assert!(app.world().get::<SpiritDissolveStarted>(visual).is_some());
		assert_eq!(app.world().get::<ChildOf>(visual).map(ChildOf::parent), Some(body));
		assert!(app
			.world()
			.get::<DespawnAfter>(body)
			.is_some_and(|clock| clock.remaining_secs() < 2.0));
		assert_ne!(app.world().get::<Visibility>(visual), Some(&Visibility::Hidden));
		for _ in 0..4 {
			app.update();
		}
		assert_ne!(app.world().get::<Visibility>(visual), Some(&Visibility::Hidden));
		let effect = app.world().get::<SpiritOverlap>(visual).unwrap().0;
		let mut fx = app.world_mut().get_mut::<VfxInstance>(effect).unwrap();
		fx.armed = true;
		fx.age = 0.32;
		app.update();
		assert_eq!(app.world().get::<Visibility>(visual), Some(&Visibility::Hidden));
		for _ in 0..22 {
			app.update();
		}
		assert!(app.world().get_entity(body).is_err());
		assert!(app.world().get_entity(visual).is_err());
	}
}
