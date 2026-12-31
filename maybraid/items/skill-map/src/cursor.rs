//! Hold state and timed feed input. Spatial maps only accept world contacts.

use bevy::prelude::*;

use crate::controller::{skill_map_steer_held, RoutedSkillMapFlickEvent, SkillMapFlick};
use crate::feed::FeedState;
use crate::user::{SkillMapHeld, SkillMapSteerLock, SkillMapUser};
use crate::{SkillKind, SkillMapEnabled, SkillMapEvent};
use maybraid_character_controller::{ActorControlStatus, RoutedActorControl};

pub const WATER_LOCK_SECS: f32 = 2.0;
#[derive(Component)]
pub struct SkillMapCursor;

pub fn sync_skill_map_held(
	enabled: Res<SkillMapEnabled>,
	mut users: Query<(Entity, &mut SkillMapHeld, Option<&RoutedActorControl>), With<SkillMapUser>>,
) {
	for (entity, mut slot, routed) in &mut users {
		let held = enabled.0
			&& routed.is_some_and(|routed| {
				routed.addresses(entity) && routed.payload().is_some_and(skill_map_steer_held)
			});
		if slot.0 != held {
			slot.0 = held;
		}
	}
}

pub fn tick_steer_lock(
	time: Res<Time>,
	mut locks: Query<&mut SkillMapSteerLock, With<SkillMapUser>>,
) {
	let dt = time.delta_secs();
	for mut lock in &mut locks {
		if lock.remaining > 0.0 {
			lock.remaining = (lock.remaining - dt).max(0.0);
		}
	}
}

type FlickUsers<'w, 's> = Query<
	'w,
	's,
	(
		Entity,
		&'static SkillMapUser,
		&'static SkillMapSteerLock,
		&'static SkillMapHeld,
		Option<&'static ActorControlStatus>,
	),
>;

pub fn apply_flicks(
	enabled: Res<SkillMapEnabled>,
	mut flicks: MessageReader<SkillMapFlick>,
	users: FlickUsers,
	mut feeds: Query<&mut FeedState>,
	mut events: MessageWriter<SkillMapEvent>,
) {
	for flick in flicks.read() {
		if enabled.0 {
			apply_one_flick(*flick, &users, &mut feeds, &mut events);
		}
	}
}

pub fn apply_routed_flick(
	event: On<RoutedSkillMapFlickEvent>,
	enabled: Res<SkillMapEnabled>,
	users: FlickUsers,
	mut feeds: Query<&mut FeedState>,
	mut events: MessageWriter<SkillMapEvent>,
) {
	if enabled.0 {
		apply_one_flick(*event.input.payload(), &users, &mut feeds, &mut events);
	}
}

fn apply_one_flick(
	flick: SkillMapFlick,
	users: &FlickUsers,
	feeds: &mut Query<&mut FeedState>,
	events: &mut MessageWriter<SkillMapEvent>,
) {
	if flick.throw() == Vec2::ZERO {
		return;
	}
	for (actor, user, lock, held, status) in users {
		if !held.0
			|| lock.locked()
			|| !flick.addresses(actor, user.maps)
			|| status.is_some_and(|s| !s.is_delivered())
		{
			continue;
		}
		let Ok(mut feed) = feeds.get_mut(user.maps) else { continue };
		if feed.strike(flick.throw()) {
			events.write(SkillMapEvent::Claim { user: actor, kind: SkillKind::Rockadder });
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{SkillMapId, SkillMapMember, SkillMapViewportCamera};

	#[test]
	fn a_flick_never_pans_a_spatial_map() {
		use crate::user::{spawn_skill_maps, SkillMapMember};

		let mut app = App::new();
		app.add_plugins(MinimalPlugins)
			.init_resource::<SkillMapEnabled>()
			.add_message::<SkillMapFlick>()
			.add_message::<SkillMapEvent>()
			.add_systems(Update, apply_flicks);
		let user_a = app.world_mut().spawn_empty().id();
		let user_b = app.world_mut().spawn_empty().id();
		let maps_a = spawn_skill_maps(&mut app.world_mut().commands(), user_a);
		let maps_b = spawn_skill_maps(&mut app.world_mut().commands(), user_b);
		app.world_mut().flush();
		app.world_mut().entity_mut(user_a).insert(SkillMapHeld(true));
		app.world_mut().entity_mut(user_b).insert(SkillMapHeld(true));
		let cam_a = app
			.world_mut()
			.spawn((
				SkillMapId(0),
				SkillMapMember { user: user_a, session: maps_a },
				SkillMapViewportCamera,
				Transform::default(),
				Projection::Orthographic(OrthographicProjection::default_2d()),
			))
			.id();
		let cam_b = app
			.world_mut()
			.spawn((
				SkillMapId(1),
				SkillMapMember { user: user_b, session: maps_b },
				SkillMapViewportCamera,
				Transform::default(),
				Projection::Orthographic(OrthographicProjection::default_2d()),
			))
			.id();
		app.world_mut().write_message(SkillMapFlick::new(user_a, Some(maps_a), Vec2::X));
		app.update();
		let a = app.world().get::<Transform>(cam_a).expect("cam a").translation.xy();
		let b = app.world().get::<Transform>(cam_b).expect("cam b").translation.xy();
		assert_eq!(a, Vec2::ZERO);
		assert_eq!(b, Vec2::ZERO, "unrelated map must stay put");
	}

	fn feed_test_actor(world: &mut World) -> (Entity, Entity, Entity) {
		let session = world.spawn(crate::feed::FeedState::default()).id();
		let user = world
			.spawn((
				SkillMapUser::mapping(session),
				SkillMapHeld(true),
				SkillMapSteerLock::default(),
			))
			.id();
		let camera = world
			.spawn((
				SkillMapId(0),
				SkillMapMember { user, session },
				SkillMapViewportCamera,
				Transform::default(),
				Projection::Orthographic(OrthographicProjection::default_2d()),
			))
			.id();
		(user, session, camera)
	}

	#[test]
	fn feed_input_claims_only_addressed_prompt_and_never_pans() -> anyhow::Result<()> {
		let mut app = App::new();
		app.add_plugins(MinimalPlugins)
			.init_resource::<SkillMapEnabled>()
			.add_message::<SkillMapFlick>()
			.add_message::<SkillMapEvent>()
			.add_systems(Update, apply_flicks);
		let (user, session, camera) = feed_test_actor(app.world_mut());
		let (_, other_session, _) = feed_test_actor(app.world_mut());
		app.world_mut()
			.write_message(SkillMapFlick::new(user, Some(other_session), Vec2::NEG_X));
		app.update();
		assert!(app
			.world_mut()
			.resource_mut::<Messages<SkillMapEvent>>()
			.drain()
			.next()
			.is_none());
		app.world_mut()
			.get_mut::<FeedState>(session)
			.ok_or_else(|| anyhow::anyhow!("missing feed"))?
			.activate();
		app.world_mut()
			.write_message(SkillMapFlick::new(user, Some(session), Vec2::NEG_X));
		app.world_mut()
			.write_message(SkillMapFlick::new(user, Some(session), Vec2::NEG_X));
		app.update();
		let events: Vec<_> =
			app.world_mut().resource_mut::<Messages<SkillMapEvent>>().drain().collect();
		assert_eq!(events, vec![SkillMapEvent::Claim { user, kind: SkillKind::Rockadder }]);
		assert_eq!(
			app.world()
				.get::<Transform>(camera)
				.ok_or_else(|| anyhow::anyhow!("missing camera"))?
				.translation,
			Vec3::ZERO
		);
		assert!(!app
			.world()
			.get::<FeedState>(other_session)
			.ok_or_else(|| anyhow::anyhow!("missing other feed"))?
			.started());
		Ok(())
	}

	#[test]
	fn routed_feed_inputs_obey_enabled_and_held_gates() -> anyhow::Result<()> {
		use maybraid_controllers_core::{InputSource, Routed};
		let mut app = App::new();
		app.init_resource::<SkillMapEnabled>()
			.add_message::<SkillMapEvent>()
			.add_observer(apply_routed_flick);
		let (user, session, _) = feed_test_actor(app.world_mut());
		let input = Routed::to_actor(
			InputSource::local_pad(),
			user.into(),
			SkillMapFlick::new(user, Some(session), Vec2::NEG_X),
		);
		app.world_mut().resource_mut::<SkillMapEnabled>().0 = false;
		app.world_mut()
			.trigger(RoutedSkillMapFlickEvent { entity: user, input: input.clone() });
		app.world_mut().resource_mut::<SkillMapEnabled>().0 = true;
		app.world_mut().entity_mut(user).insert(SkillMapHeld(false));
		app.world_mut()
			.trigger(RoutedSkillMapFlickEvent { entity: user, input: input.clone() });
		assert!(!app
			.world()
			.get::<FeedState>(session)
			.ok_or_else(|| anyhow::anyhow!("missing feed"))?
			.started());
		app.world_mut().entity_mut(user).insert(SkillMapHeld(true));
		app.world_mut()
			.get_mut::<FeedState>(session)
			.ok_or_else(|| anyhow::anyhow!("missing feed"))?
			.activate();
		app.world_mut().trigger(RoutedSkillMapFlickEvent { entity: user, input });
		assert!(app
			.world()
			.get::<FeedState>(session)
			.ok_or_else(|| anyhow::anyhow!("missing feed"))?
			.started());
		assert_eq!(app.world_mut().resource_mut::<Messages<SkillMapEvent>>().drain().count(), 1);
		Ok(())
	}

	#[test]
	fn held_is_rb_while_the_map_is_on() {
		use bevy::ecs::system::RunSystemOnce;
		use maybraid_character_controller::{ActorControlSample, RoutedActorControl};
		use maybraid_controllers_core::{ActorTarget, InputSource, Routed};

		use crate::user::spawn_skill_maps;

		let mut world = World::new();
		world.init_resource::<SkillMapEnabled>();
		let user = world.spawn_empty().id();
		world
			.run_system_once(move |mut commands: Commands| spawn_skill_maps(&mut commands, user))
			.expect("spawn");
		world.flush();
		world.run_system_once(sync_skill_map_held).expect("held without pad");
		assert!(!world.get::<SkillMapHeld>(user).expect("slot").0);

		let mut control = RoutedActorControl::default();
		control.set(Routed::to_actor(
			InputSource::local_pad(),
			ActorTarget::new(user),
			ActorControlSample::default().with_bumpers(false, true),
		));
		world.entity_mut(user).insert(control);
		world.run_system_once(sync_skill_map_held).expect("held with rb");
		assert!(world.get::<SkillMapHeld>(user).expect("slot").0);
	}

	#[test]
	fn tanz_policy_requires_rb() {
		use bevy::ecs::system::RunSystemOnce;
		use maybraid_character_controller::{
			ActorControlSample, OrdinaryLocomotion, RoutedActorControl,
		};
		use maybraid_controllers_core::{ActorTarget, InputSource, Routed};

		use crate::user::spawn_skill_maps;

		let mut world = World::new();
		world.init_resource::<SkillMapEnabled>();
		let user = world.spawn_empty().id();
		world
			.run_system_once(move |mut commands: Commands| spawn_skill_maps(&mut commands, user))
			.expect("spawn");
		world.flush();
		world.entity_mut(user).insert(OrdinaryLocomotion(false));
		world.run_system_once(sync_skill_map_held).expect("held in tanz");
		assert!(
			!world.get::<SkillMapHeld>(user).expect("slot").0,
			"Tanzer without RB must leave the map collapsed"
		);

		let mut control = RoutedActorControl::default();
		control.set(Routed::to_actor(
			InputSource::local_pad(),
			ActorTarget::new(user),
			ActorControlSample::default().with_bumpers(false, true),
		));
		world.entity_mut(user).insert(control);
		world.run_system_once(sync_skill_map_held).expect("held with rb");
		assert!(world.get::<SkillMapHeld>(user).expect("slot").0);
	}
}
