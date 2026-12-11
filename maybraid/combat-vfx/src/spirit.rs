//! Dissolve the settled visual while shared damage cleanup owns its lifetime.

use bevy::prelude::*;
use character_ragdoll::Corpse;
use characters::CharacterRoot;
use damage::DespawnAfter;
use maybraid_session::WorldGameplayEnabled;
use maybraid_vfx::{EffectRecipe, SpawnVfxExt, VfxLibrary, VfxSpawn};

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
	mut commands: Commands,
) {
	let Some(library) = library else { return };
	if gameplay.is_some_and(|gameplay| !gameplay.0) {
		return;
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
		commands.entity(visual).try_insert((SpiritDissolveStarted, Visibility::Hidden));
		let effect = commands.spawn_vfx(
			&library.spirit_dissolve.effect_definition(),
			VfxSpawn {
				intensity: crate::spirit_intensity(),
				palette: Some(resolve_spirit_palette(parent.parent(), &tints)),
				seed: Some(visual.to_bits() ^ 0x5a17_d15c),
				..default()
			},
		);
		commands.entity(effect).try_insert((
			CombatEffect::Spirit,
			Transform::from_translation(origin + Vec3::Y * 0.4),
		));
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
	fn dissolve_preserves_the_normal_parent_and_corpse_deadline() -> anyhow::Result<()> {
		let mut app = App::new();
		app.add_plugins((
			MinimalPlugins,
			AssetPlugin::default(),
			bevy::scene::ScenePlugin,
			TransformPlugin,
		))
		.insert_resource(stub_library())
		.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
		.add_systems(PostUpdate, begin_spirit_dissolve)
		.add_systems(Last, damage::tick_queued_despawns);
		let body = app.world_mut().spawn(DespawnAfter::seconds(2.0)).id();
		let origin = Vec3::new(30.0, -2.0, 15.0);
		let visual = app
			.world_mut()
			.spawn((
				Corpse { source: None, point: Vec3::ZERO, inherited_velocity: Vec3::ZERO },
				CharacterRoot,
				GlobalTransform::from(
					Transform::from_translation(origin)
						.with_rotation(Quat::from_rotation_x(0.8))
						.with_scale(Vec3::splat(2.0)),
				),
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
		assert_eq!(app.world().get::<Visibility>(visual), Some(&Visibility::Hidden));
		let pose = app
			.world_mut()
			.query_filtered::<&Transform, With<maybraid_vfx::VfxInstance>>()
			.single(app.world())?;
		assert_eq!(*pose, Transform::from_translation(origin + Vec3::Y * 0.4));
		for _ in 0..22 {
			app.update();
		}
		assert!(app.world().get_entity(body).is_err());
		assert!(app.world().get_entity(visual).is_err());
		Ok(())
	}
}
