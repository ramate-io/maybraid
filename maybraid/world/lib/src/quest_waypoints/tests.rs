use bevy::ecs::{entity_disabling::Disabled, system::RunSystemOnce};
use encounters::{EncounterInstance, EncounterSignal, EncountersPlugin};
use lod::gen::Id;

use super::*;

const SITE: QuestSite = QuestSite { position: [1400.0, 17.0, -2300.0], terrain_y: 4.0 };

#[derive(Default, Resource)]
struct Reseeds(usize);

fn quest_app(root: &SaveRoot) -> App {
	let mut app = App::new();
	let mut session = SessionCapabilities::default();
	session.install_play(true);
	app.add_plugins((MinimalPlugins, EncountersPlugin))
		.add_message::<WorldPlaySessionEnded>()
		.insert_resource(root.clone())
		.insert_resource(session)
		.init_resource::<QuestWaypointOwner>()
		.init_resource::<Reseeds>();
	configure(&mut app);
	register_session_seed(&mut app, |mut count: ResMut<Reseeds>| count.0 += 1);
	app
}

fn write_known_site(root: &SaveRoot, id: CharacterId, tracked: bool) -> Result<(), PersistError> {
	write_quest_file(root, id, Some(BikanwardaQuest { site: SITE, tracked, completed: false }))
}

fn install_character(app: &mut App, id: CharacterId) {
	app.insert_resource(QuestWaypointOwner(Some(id)));
	app.insert_resource(WorldPlayerLoadout::new(id.to_hex(), default(), default()));
}

fn host(app: &mut App, position: Vec3) -> (Entity, Entity) {
	let host = app
		.world_mut()
		.spawn((
			BossEncounterRoot,
			EncounterInstance::new(chained_encounter_id()),
			GlobalTransform::from_translation(SITE.position()),
		))
		.id();
	let body = app
		.world_mut()
		.spawn((BikanwardaEncounter, GlobalTransform::from_translation(position), ChildOf(host)))
		.id();
	app.world_mut().entity_mut(host).insert(BossActor(body));
	(host, body)
}

fn target(app: &mut App) -> anyhow::Result<Option<(Vec3, Option<Entity>)>> {
	app.world_mut()
		.run_system_once(|targets: QuestWaypointTargets| {
			targets.bikanwarda().map(|target| (target.position, target.body))
		})
		.map_err(|error| anyhow::anyhow!("{error:?}"))
}

fn toggle(app: &mut App) -> anyhow::Result<()> {
	let message = app
		.world()
		.resource::<QuestWaypoints>()
		.toggle_request(QuestWaypointId::Bikanwarda)
		.ok_or_else(|| anyhow::anyhow!("Bikanwarda objective is unavailable"))?;
	app.world_mut().write_message(message);
	app.update();
	Ok(())
}

#[test]
fn rollout_quest_is_available_before_discovery_and_tracking_is_opt_in() -> anyhow::Result<()> {
	let directory = tempfile::tempdir()?;
	let root = SaveRoot::at(directory.path());
	let owner = CharacterId(1);
	let mut app = quest_app(&root);
	app.update();
	assert_eq!(app.world().resource::<QuestWaypoints>().iter().count(), 0);

	// A selected character in the Home menu has no world body or loadout yet.
	app.insert_resource(QuestWaypointOwner(Some(owner)));
	app.update();
	let available = app.world().resource::<QuestWaypoints>().iter().next();
	assert_eq!(
		available,
		Some(QuestWaypoint { id: QuestWaypointId::Bikanwarda, tracked: false, completed: false }),
	);
	assert_eq!(target(&mut app)?, None);
	assert!(app.world().resource::<ActiveQuestSite>().site.is_none());
	assert!(!root.quest_path(owner).exists());
	toggle(&mut app)?;
	assert!(load_bikanwarda(&root, owner).is_some_and(|quest| quest.tracked));
	assert!(app.world().resource::<ActiveQuestSite>().site.is_none());

	install_character(&mut app, owner);
	app.update();
	let site = ROLLOUT_BIKANWARDA_QUEST.site;
	assert_eq!(target(&mut app)?, Some((site.position(), None)));
	let reseeds = app.world().resource::<Reseeds>().0;
	toggle(&mut app)?;
	assert_eq!(target(&mut app)?, None);
	assert_eq!(app.world().resource::<Reseeds>().0, reseeds);
	let authored = app
		.world()
		.resource::<HcsgStorage>()
		.try_entry::<AuthoredBossSpawns>(Id::Universal)
		.map_err(|_| anyhow::anyhow!("authored storage unavailable"))?
		.ok_or_else(|| anyhow::anyhow!("rollout placement missing"))?;
	assert_eq!(authored.value.position, Some(site.position()));
	assert_eq!(authored.value.terrain_y, Some(site.terrain_y));
	Ok(())
}

#[test]
fn rollout_site_presents_a_boss_on_the_discovery_near_stream() -> anyhow::Result<()> {
	use bevy::scene::ScenePlugin;
	use bevy::state::app::StatesPlugin;
	use bikanwarda_encounter::{
		BikanwardaBossEncounter, BossAssemblyPlugin, BossEncounterPresentationPlugin,
	};
	use durham::{Durham, NearStream, StreamRing};
	use layer_stack::ActiveGenerationMode;
	use lod::hcsg::{hcsg_hosts, HcsgBoundsPlugin, SettlePresentation};
	use maybraid_game_mode_discover::{Discovery, InDiscovery};
	use terrain_layer_model::TerrainStreaming;

	type NearDiscovery = InDiscovery<StreamRing<NearStream>>;

	let directory = tempfile::tempdir()?;
	let mut app = quest_app(&SaveRoot::at(directory.path()));
	app.add_plugins((AssetPlugin::default(), ScenePlugin, StatesPlugin, TransformPlugin))
		.insert_state(ActiveGenerationMode::of::<Discovery>())
		.insert_resource(TerrainStreaming::<Durham>::new(false))
		.add_plugins((
			HcsgBoundsPlugin::<NearDiscovery>::default(),
			BossEncounterPresentationPlugin::<NearDiscovery>::default(),
			BossAssemblyPlugin,
		));

	let site = ROLLOUT_BIKANWARDA_QUEST.site.position();
	let viewer = app.world_mut().spawn((lod::LodViewer, Transform::from_translation(site))).id();
	let owner = CharacterId(1);
	app.insert_resource(QuestWaypointOwner(Some(owner)));
	app.update();
	assert!(hcsg_hosts::<BikanwardaBossEncounter>(&mut app).is_empty());

	install_character(&mut app, owner);
	app.world_mut().resource_mut::<TerrainStreaming<Durham>>().enabled = true;
	let settle = SettlePresentation::layer_integration(std::time::Duration::from_secs(10));
	let ready = |app: &mut App| {
		app.world_mut()
			.query_filtered::<Entity, With<BikanwardaEncounter>>()
			.iter(app.world())
			.count() == 1
	};
	settle.wait_until(&mut app, 24, ready)?;
	assert_eq!(hcsg_hosts::<BikanwardaBossEncounter>(&mut app).len(), 1);
	assert_eq!(target(&mut app)?, None, "tracking is independent of presentation");
	toggle(&mut app)?;
	let (_, first) = target(&mut app)?.ok_or_else(|| anyhow::anyhow!("waypoint unavailable"))?;
	let first =
		first.ok_or_else(|| anyhow::anyhow!("waypoint did not bind to the streamed boss"))?;

	app.world_mut().get_mut::<Transform>(viewer).unwrap().translation = site + Vec3::X * 3600.0;
	settle.settle(&mut app)?;
	assert!(hcsg_hosts::<BikanwardaBossEncounter>(&mut app).is_empty());
	assert_eq!(target(&mut app)?, Some((site, None)));

	app.world_mut().get_mut::<Transform>(viewer).unwrap().translation = site;
	settle.wait_until(&mut app, 24, ready)?;
	let (_, second) = target(&mut app)?.ok_or_else(|| anyhow::anyhow!("waypoint unavailable"))?;
	assert!(second.is_some_and(|body| body != first), "return must bind a new streamed body");

	app.world_mut()
		.write_message(EncounterSignal::chain_broken(chained_encounter_id(), None));
	app.update();
	assert_eq!(target(&mut app)?, None);
	assert!(app
		.world()
		.resource::<EncounterProgressStore>()
		.get(chained_encounter_id())
		.is_some_and(|record| record.outcome == Some(EncounterOutcome::Freed)));

	app.world_mut()
		.get_mut::<Transform>(viewer)
		.ok_or_else(|| anyhow::anyhow!("stream viewer"))?
		.translation = site + Vec3::X * 3600.0;
	settle.settle(&mut app)?;
	app.world_mut()
		.get_mut::<Transform>(viewer)
		.ok_or_else(|| anyhow::anyhow!("stream viewer"))?
		.translation = site;
	settle.settle(&mut app)?;
	let mut actors = app.world_mut().query_filtered::<(), With<BikanwardaEncounter>>();
	assert_eq!(actors.iter(app.world()).count(), 0, "finished occurrence must not present again");
	assert_eq!(target(&mut app)?, None);
	Ok(())
}

#[test]
fn quest_waypoint_restores_site_and_rebinds_without_reseeding_on_tracking_or_retirement(
) -> anyhow::Result<()> {
	let directory = tempfile::tempdir()?;
	let root = SaveRoot::at(directory.path());
	let owner = CharacterId(1);
	write_known_site(&root, owner, true)?;
	let mut app = quest_app(&root);
	install_character(&mut app, owner);
	app.update();

	let mut reseeds = app.world().resource::<Reseeds>().0;
	assert!(reseeds > 0, "the restored site must use normal authored reseeding");
	let authored = app
		.world()
		.resource::<HcsgStorage>()
		.try_entry::<AuthoredBossSpawns>(Id::Universal)
		.map_err(|_| anyhow::anyhow!("authored storage unavailable"))?
		.ok_or_else(|| anyhow::anyhow!("authored placement missing"))?;
	assert_eq!(authored.value.position, Some(SITE.position()));
	assert_eq!(authored.value.terrain_y, Some(SITE.terrain_y));
	assert_eq!(target(&mut app)?, Some((SITE.position(), None)));

	let first_position = SITE.position() + Vec3::X * 15.0;
	let (first_host, first_body) = host(&mut app, first_position);
	app.update();
	assert_eq!(target(&mut app)?, Some((first_position, Some(first_body))));

	app.world_mut().entity_mut(first_host).insert(Disabled);
	app.update();
	assert_eq!(target(&mut app)?, Some((SITE.position(), None)));
	toggle(&mut app)?;
	assert_eq!(target(&mut app)?, None);
	assert!(!load_bikanwarda(&root, owner).is_some_and(|quest| quest.tracked));
	assert_eq!(app.world().resource::<Reseeds>().0, reseeds);

	// Rebuild the app from disk, including restoring an authored site while tracking is off.
	let mut app = quest_app(&root);
	install_character(&mut app, owner);
	app.update();
	assert_eq!(target(&mut app)?, None);
	reseeds = app.world().resource::<Reseeds>().0;
	assert!(reseeds > 0);
	toggle(&mut app)?;
	assert_eq!(target(&mut app)?, Some((SITE.position(), None)));
	let next_position = SITE.position() - Vec3::X * 11.0;
	let (_, next_body) = host(&mut app, next_position);
	app.update();
	assert_eq!(target(&mut app)?, Some((next_position, Some(next_body))));
	assert_eq!(app.world().resource::<Reseeds>().0, reseeds);
	Ok(())
}

#[test]
fn quest_waypoint_isolated_from_a_previous_character_at_the_same_site() -> anyhow::Result<()> {
	let directory = tempfile::tempdir()?;
	let root = SaveRoot::at(directory.path());
	let a = CharacterId(1);
	let b = CharacterId(2);
	write_known_site(&root, a, true)?;
	write_known_site(&root, b, true)?;
	let mut app = quest_app(&root);
	install_character(&mut app, a);
	app.update();

	let (old_host, old_body) = host(&mut app, SITE.position() + Vec3::X);
	app.update();
	assert_eq!(target(&mut app)?.and_then(|(_, body)| body), Some(old_body));
	let stale_toggle = app
		.world()
		.resource::<QuestWaypoints>()
		.toggle_request(QuestWaypointId::Bikanwarda)
		.ok_or_else(|| anyhow::anyhow!("character A must have an active waypoint"))?;

	// Home selects B while A's body and loadout still exist.
	app.insert_resource(QuestWaypointOwner(Some(b)));
	app.world_mut().write_message(stale_toggle);
	app.update();
	assert_eq!(target(&mut app)?, None);
	let quests = app.world().resource::<QuestWaypoints>();
	assert!(quests.iter().any(|quest| quest.tracked && !quest.completed));

	install_character(&mut app, b);
	app.update();
	assert_eq!(target(&mut app)?, Some((SITE.position(), None)));
	app.world_mut().write_message(EncounterResolved::new(
		chained_encounter_id(),
		EncounterOutcome::Freed,
		Some(old_host),
		None,
	));
	app.update();
	assert_eq!(target(&mut app)?, Some((SITE.position(), None)));

	app.world_mut().despawn(old_host);
	app.update();
	let (_, new_body) = host(&mut app, SITE.position() - Vec3::X);
	app.update();
	assert_eq!(target(&mut app)?.and_then(|(_, body)| body), Some(new_body));
	app.world_mut()
		.write_message(EncounterSignal::chain_broken(chained_encounter_id(), None));
	app.update();
	assert_eq!(target(&mut app)?, None);
	assert!(load_bikanwarda(&root, b).is_some_and(|quest| quest.completed && !quest.tracked));
	assert!(load_bikanwarda(&root, a).is_some_and(|quest| !quest.completed && quest.tracked));

	let mut reopened = quest_app(&root);
	install_character(&mut reopened, b);
	reopened.update();
	assert_eq!(target(&mut reopened)?, None);
	assert!(reopened
		.world()
		.resource::<QuestWaypoints>()
		.iter()
		.any(|quest| quest.completed));
	assert!(reopened
		.world()
		.resource::<QuestWaypoints>()
		.toggle_request(QuestWaypointId::Bikanwarda)
		.is_none());
	assert!(reopened
		.world()
		.resource::<EncounterProgressStore>()
		.get(chained_encounter_id())
		.is_none());
	Ok(())
}

#[test]
fn quest_waypoint_sidecar_checks_its_owner_and_is_deleted_with_the_character() -> anyhow::Result<()>
{
	let directory = tempfile::tempdir()?;
	let root = SaveRoot::at(directory.path());
	let a = CharacterId(1);
	let b = CharacterId(2);
	write_known_site(&root, a, true)?;
	fs::copy(root.quest_path(a), root.quest_path(b))?;
	assert!(load_bikanwarda(&root, b).is_none());
	root.delete(a)?;
	assert!(!root.quest_path(a).exists());
	assert!(root.quest_path(b).exists());
	Ok(())
}
