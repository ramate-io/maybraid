//! Authored encounter body on the shared mob member and support lifecycle.

use std::sync::Arc;

use bevy::prelude::*;
use bevy::transform::TransformSystems;
use bikanwarda_attacks::BikanwardaMouthSocket;
use bikanwarda_character::{
	encounter_meters, spawn_bikanwarda_encounter, BikanwardaActorRecipe, BikanwardaAnchors,
};
use characters::{CharacterRecipe, LocomotionCapsule};
use encounters::{EncounterInstance, EncounterProgressStore, EncounterSystems};
use maybraid_spawns_support::{register_actor_support, PendingActorSupport, PlacementSearch};
use mob_characters::materialize_mob_body;
use mob_intelligence::RosterRef;
use mob_scenes::{register_member_scene_recipe, MemberPlacement, MemberSceneRecipe};
use spotting_intelligence::{InterestLayers, SpotDirective, SpottingSettings, SpottingUser};

use crate::locomotion::actor_spawn_offset;
use crate::presentation::{BossActor, BossEncounterRoot, RequestBossAssembly};

fn body_hull(recipe: &RequestBossAssembly) -> LocomotionCapsule {
	BikanwardaActorRecipe::from_spec(recipe.spec.clone())
		.components()
		.scaled_locomotion_capsule()
}

/// Eye height on the scaled encounter hull (authored 15 m on the 20 m boss).
pub fn boss_eye_offset() -> Vec3 {
	Vec3::Y * encounter_meters(15.0)
}

/// Hostile sight radius. A clear probe still has to earn a combat contact.
pub const fn boss_spotting_range() -> f32 {
	100.0
}

/// Queue one member for an accepted encounter host. Generic encounter progress
/// retains authority over completed and rare-reentry occurrences.
pub fn spawn_boss_assemblies(
	mut commands: Commands,
	requests: Query<
		(Entity, &RequestBossAssembly, Option<&EncounterInstance>),
		(With<BossEncounterRoot>, Without<BossActor>),
	>,
	progress: Option<Res<EncounterProgressStore>>,
) {
	for (host, recipe, instance) in &requests {
		if let (Some(progress), Some(instance)) = (&progress, instance) {
			if !progress
				.get(instance.id)
				.is_some_and(|record| record.instance == Some(host) && !record.is_finished())
			{
				continue;
			}
		}
		commands.spawn((
			Name::new("boss-roster-slot"),
			ChildOf(host),
			RosterRef::new(Arc::new(recipe.clone()), 0, actor_spawn_offset(body_hull(recipe))),
		));
		commands.entity(host).remove::<RequestBossAssembly>();
	}
}

impl MemberSceneRecipe for RequestBossAssembly {
	type Host = BossEncounterRoot;
	const AUTHORED: bool = true;

	fn spawn_member(&self, commands: &mut Commands, at: MemberPlacement) -> Entity {
		let body = spawn_bikanwarda_encounter(
			commands,
			&self.spec,
			Transform::from_translation(at.local_offset),
		);
		let hull = body_hull(self);
		let center = at.world_position;
		let mut support = PendingActorSupport::new(center, hull, None);
		support.observe_search(Some(PlacementSearch::outdoor_hint(
			center.xz(),
			center.y - hull.spawn_height(),
			hull,
		)));
		materialize_mob_body(commands, body, hull, 1.0, 1.0);
		commands.entity(body).insert((
			ChildOf(at.host),
			support,
			attacks::AttackUser::default(),
			SpottingUser::new(
				boss_eye_offset(),
				[SpotDirective::new(InterestLayers::CHARACTER, boss_spotting_range())],
			)
			.with_settings(SpottingSettings {
				memory_secs: crate::combat::BOSS_CONTACT_MEMORY_SECS,
				..default()
			}),
		));

		let anchors = BikanwardaAnchors::for_capsule(hull);
		let mouth_transform = anchors
			.get(bikanwarda_character::anchors::names::MOUTH_EMIT)
			.copied()
			.unwrap_or(Transform::from_translation(Vec3::Y * 1.5));
		commands.spawn((
			Name::new("bikanwarda_mouth_socket"),
			BikanwardaMouthSocket,
			ChildOf(body),
			mouth_transform,
		));
		commands.entity(at.host).insert(BossActor(body));
		body
	}
}

/// Install the encounter's authored member recipe on the shared roster pass.
pub struct BossAssemblyPlugin;

impl Plugin for BossAssemblyPlugin {
	fn build(&self, app: &mut App) {
		register_actor_support(app);
		register_member_scene_recipe::<RequestBossAssembly>(app);
		app.add_systems(
			PostUpdate,
			spawn_boss_assemblies
				.after(EncounterSystems::Resolve)
				.after(TransformSystems::Propagate),
		);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use bikanwarda_character::BikanwardaSpec;
	use mob_characters::CharacterSceneRecipe;
	use mob_intelligence::{Mob, MobId, MobSlot, RosterBinding};

	#[test]
	fn shared_roster_attaches_one_local_body_and_mouth_socket() -> anyhow::Result<()> {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, TransformPlugin, BossAssemblyPlugin));
		let site = Vec3::new(1746.8, -348.56537, 1002.9);
		let transform = Transform::from_translation(site)
			.with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4));
		let recipe = RequestBossAssembly { spec: BikanwardaSpec::encounter() };
		let offset = actor_spawn_offset(body_hull(&recipe));
		let body_world = transform.transform_point(offset);
		let host = app.world_mut().spawn((BossEncounterRoot, recipe, transform)).id();
		register_member_scene_recipe::<CharacterSceneRecipe>(&mut app);
		let generated_host = app
			.world_mut()
			.spawn((Mob::new(12.0), MobId(9), Transform::from_xyz(10.0, 2.0, 4.0)))
			.id();
		let generated_stub = app
			.world_mut()
			.spawn((
				ChildOf(generated_host),
				RosterRef::new(Arc::new(CharacterSceneRecipe::default()), 0, Vec3::ZERO),
			))
			.id();
		for _ in 0..4 {
			app.update();
		}

		let world = app.world_mut();
		let body = world.get::<BossActor>(host).ok_or_else(|| anyhow::anyhow!("boss actor"))?.0;
		let mut bindings = world.query::<(Entity, &RosterBinding)>();
		let (stub, binding) = bindings
			.iter(world)
			.find(|(_, binding)| binding.host == host)
			.ok_or_else(|| anyhow::anyhow!("authored roster binding"))?;
		assert_eq!(binding.body, body);
		let generated = world
			.get::<RosterBinding>(generated_stub)
			.ok_or_else(|| anyhow::anyhow!("generated roster binding"))?;
		assert_eq!(generated.host, generated_host);
		assert_eq!(world.get::<MobSlot>(generated.body), Some(&MobSlot(0)));
		assert!(world.get::<ChildOf>(generated.body).is_none());
		assert_eq!(world.get::<ChildOf>(body).map(ChildOf::parent), Some(host));
		assert!(world
			.get::<Transform>(body)
			.is_some_and(|pose| pose.translation.distance(offset) < 0.001));
		assert!(world
			.get::<GlobalTransform>(body)
			.is_some_and(|pose| pose.translation().distance(body_world) < 0.001));
		assert!(world.get::<PendingActorSupport>(body).is_some());
		assert!(world.get::<RequestBossAssembly>(host).is_none());
		let mut sockets = world.query_filtered::<&ChildOf, With<BikanwardaMouthSocket>>();
		assert_eq!(sockets.single(world)?.parent(), body);

		assert!(world.despawn(stub));
		app.update();
		assert!(!app.world().entities().contains(body));
		assert!(app.world().entities().contains(host));
		Ok(())
	}
}
