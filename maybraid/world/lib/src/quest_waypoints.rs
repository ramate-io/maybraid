//! Character-owned encounter objectives and their authored waypoint sites.

use std::fs;
use std::io;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bikanwarda_character::BikanwardaEncounter;
use bikanwarda_encounter::{
	chained_encounter_id, AuthoredBossSpawns, BossActor, BossEncounterRoot,
};
use character_persist::{CharacterId, PersistError, SaveRoot};
use encounters::{EncounterOutcome, EncounterProgressStore, EncounterResolved, EncounterSystems};
use lod::hcsg::{register_session_seed, universal_bounds, HcsgRestartRequest, HcsgStorage};
use lubikans::{LubikanAccountId, LubikanBodyOf, LubikanCatalog, LubikanLedger, LubikanSystems};
use maybraid_session::{SessionCapabilities, WorldPlaySessionEnded};
use serde::{Deserialize, Serialize};
use world_player::Player;

use crate::WorldPlayerLoadout;

const FILE_VERSION: u32 = 1;

/// Temporary rollout site with terrain-fit placement verified in Discovery.
/// Remove the default quest grant with the [rollout cleanup](https://github.com/ramate-io/maybraid/issues/1667).
const ROLLOUT_BIKANWARDA_QUEST: BikanwardaQuest = BikanwardaQuest {
	site: QuestSite { position: [1746.8, -348.56537, 1002.9], terrain_y: -352.06537 },
	tracked: false,
	completed: false,
};

/// Stable identity of a quest's current waypoint objective.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum QuestWaypointId {
	#[default]
	Bikanwarda,
}

impl QuestWaypointId {
	pub const fn label(self) -> &'static str {
		match self {
			Self::Bikanwarda => "Bikanwarda",
		}
	}

	pub const fn key(self) -> &'static str {
		match self {
			Self::Bikanwarda => "bikanwarda",
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuestWaypoint {
	pub id: QuestWaypointId,
	pub tracked: bool,
	pub completed: bool,
}

/// The game shell's selected character, including while browsing settings at Home.
/// Standalone world playgrounds keep an in-memory journal.
#[derive(Resource, Default)]
pub struct QuestWaypointOwner(pub Option<CharacterId>);

#[derive(Message, Clone, Copy, Debug)]
pub struct ToggleQuestWaypoint {
	id: QuestWaypointId,
	owner: Option<CharacterId>,
}

#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QuestWaypointSystems {
	Load,
	Track,
	Progress,
}

/// Journal owned by the selected character. The recorded site is stable across
/// encounter presentation changes and the encounter's separate combat lifetime.
#[derive(Resource, Default)]
pub struct QuestWaypoints {
	owner: Option<CharacterId>,
	bikanwarda: Option<BikanwardaQuest>,
	owned_lubikans: Vec<u64>,
	loaded_ledger: Option<Entity>,
	dirty: bool,
}

impl QuestWaypoints {
	pub fn iter(&self) -> impl Iterator<Item = QuestWaypoint> + '_ {
		self.bikanwarda.iter().map(|quest| QuestWaypoint {
			id: QuestWaypointId::Bikanwarda,
			tracked: quest.tracked,
			completed: quest.completed,
		})
	}

	pub fn toggle_request(&self, id: QuestWaypointId) -> Option<ToggleQuestWaypoint> {
		self.iter()
			.any(|quest| quest.id == id && !quest.completed)
			.then_some(ToggleQuestWaypoint { id, owner: self.owner })
	}

	#[cfg(feature = "debug-commands")]
	fn discover_bikanwarda(&mut self, site: QuestSite) {
		let quest = self.bikanwarda.get_or_insert(BikanwardaQuest {
			site,
			tracked: true,
			completed: false,
		});
		quest.site = site;
		self.dirty = true;
	}

	fn installed_site(&self) -> Option<InstalledSite> {
		self.bikanwarda
			.map(|quest| InstalledSite { owner: self.owner, site: quest.site })
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct QuestSite {
	position: [f32; 3],
	terrain_y: f32,
}

impl QuestSite {
	fn position(self) -> Vec3 {
		Vec3::from_array(self.position)
	}

	fn valid(self) -> bool {
		self.position().is_finite() && self.terrain_y.is_finite()
	}

	fn matches(self, at: Vec3) -> bool {
		self.position().distance_squared(at) <= 0.01
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct BikanwardaQuest {
	site: QuestSite,
	tracked: bool,
	completed: bool,
}

#[derive(Serialize, Deserialize)]
struct CharacterProgressFile {
	version: u32,
	id: CharacterId,
	bikanwarda: Option<BikanwardaQuest>,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	owned_lubikans: Vec<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct InstalledSite {
	owner: Option<CharacterId>,
	site: QuestSite,
}

/// Site currently registered with the world's existing encounter presentation.
#[derive(Resource, Default)]
pub(crate) struct ActiveQuestSite {
	site: Option<InstalledSite>,
	/// An old host can remain live while the previous HCSG epoch retires.
	previous_host: Option<Entity>,
}

#[derive(SystemParam)]
pub(crate) struct QuestOwnerContext<'w> {
	selected: Option<Res<'w, QuestWaypointOwner>>,
	loadout: Option<Res<'w, WorldPlayerLoadout>>,
	session: Option<Res<'w, SessionCapabilities>>,
}

impl QuestOwnerContext<'_> {
	pub(crate) fn selected(&self) -> Option<CharacterId> {
		self.selected.as_ref().and_then(|owner| owner.0)
	}

	fn matches_loadout(&self, owner: Option<CharacterId>) -> bool {
		if self.selected.is_none() {
			return owner.is_none();
		}
		self.selected() == owner
			&& self.loadout.as_ref().and_then(|loadout| CharacterId::from_hex(&loadout.key))
				== owner
	}

	pub(crate) fn matches_world(&self, owner: Option<CharacterId>) -> bool {
		self.matches_loadout(owner)
			&& self.session.as_ref().is_none_or(|session| session.streaming_enabled())
	}
}

pub(crate) fn configure(app: &mut App) {
	app.init_resource::<QuestWaypoints>()
		.init_resource::<ActiveQuestSite>()
		.add_message::<ToggleQuestWaypoint>()
		.add_systems(
			PreUpdate,
			(load_character_quests, restore_boss_site)
				.chain()
				.in_set(QuestWaypointSystems::Load),
		)
		.add_systems(
			PreUpdate,
			restore_owned_lubikans
				.after(QuestWaypointSystems::Load)
				.after(LubikanSystems::Owner),
		)
		.add_systems(Update, toggle_tracking.in_set(QuestWaypointSystems::Track))
		.add_systems(
			PostUpdate,
			(
				retire_previous_play_binding
					.after(EncounterSystems::Ingest)
					.before(EncounterSystems::Resolve),
				advance_quest
					.in_set(QuestWaypointSystems::Progress)
					.after(EncounterSystems::Resolve)
					.after(bevy::transform::TransformSystems::Propagate),
			),
		)
		.add_systems(Last, (record_owned_lubikans, save_changed_quests).chain());
	register_session_seed(app, seed_boss_site);
}

fn retire_previous_play_binding(
	mut ended: MessageReader<WorldPlaySessionEnded>,
	progress: Res<EncounterProgressStore>,
	mut installed: ResMut<ActiveQuestSite>,
) {
	if ended.read().last().is_some() {
		if let Some(host) = progress.get(chained_encounter_id()).and_then(|record| record.instance)
		{
			installed.previous_host = Some(host);
		}
	}
}

fn load_character_quests(
	context: QuestOwnerContext,
	root: Option<Res<SaveRoot>>,
	mut quests: ResMut<QuestWaypoints>,
) {
	let owner = context.selected();
	if quests.owner == owner {
		return;
	}
	if let Some(root) = root.as_deref() {
		save_quests_if_dirty(root, &mut quests);
	}
	let file = owner
		.zip(root.as_deref())
		.and_then(|(id, root)| load_character_progress(root, id));
	let bikanwarda = owner.map(|_| {
		file.as_ref()
			.and_then(|file| file.bikanwarda)
			.unwrap_or(ROLLOUT_BIKANWARDA_QUEST)
	});
	let owned_lubikans = file.map(|file| file.owned_lubikans).unwrap_or_default();
	*quests = QuestWaypoints { owner, bikanwarda, owned_lubikans, ..default() };
}

fn restore_owned_lubikans(
	context: QuestOwnerContext,
	catalog: Option<Res<LubikanCatalog>>,
	players: Query<&LubikanBodyOf, With<Player>>,
	mut ledgers: Query<&mut LubikanLedger>,
	mut progress: ResMut<QuestWaypoints>,
) {
	let Some(catalog) = catalog else { return };
	if progress.owner.is_none() || !context.matches_world(progress.owner) {
		return;
	}
	let Ok(body_of) = players.single() else { return };
	let holder = body_of.character();
	if progress.loaded_ledger == Some(holder) {
		return;
	}
	let Ok(mut ledger) = ledgers.get_mut(holder) else { return };
	ledger.restore_owned_accounts(
		&catalog,
		progress.owned_lubikans.iter().copied().map(LubikanAccountId::from_bits),
	);
	progress.loaded_ledger = Some(holder);
}

fn record_owned_lubikans(
	context: QuestOwnerContext,
	players: Query<&LubikanBodyOf, With<Player>>,
	ledgers: Query<&LubikanLedger>,
	mut progress: ResMut<QuestWaypoints>,
) {
	if progress.owner.is_none() || !context.matches_world(progress.owner) {
		return;
	}
	let Ok(body_of) = players.single() else { return };
	let holder = body_of.character();
	if progress.loaded_ledger != Some(holder) {
		return;
	}
	let Ok(ledger) = ledgers.get(holder) else { return };
	// Saved entitlements are permanent. Keep future catalog IDs parked on disk
	// even though this build cannot materialize them in the live ledger.
	for account in ledger.iter().filter(|account| !account.id().definition().is_self()) {
		let bits = account.id().to_bits();
		if let Err(index) = progress.owned_lubikans.binary_search(&bits) {
			progress.owned_lubikans.insert(index, bits);
			progress.dirty = true;
		}
	}
}

/// Restore genuine authored content through the normal session reseed. A
/// checkbox changes tracking only, so it can never enqueue a reseed.
fn restore_boss_site(
	context: QuestOwnerContext,
	quests: Res<QuestWaypoints>,
	mut progress: ResMut<EncounterProgressStore>,
	mut installed: ResMut<ActiveQuestSite>,
	mut restart: ResMut<HcsgRestartRequest>,
) {
	if context.selected.is_none() {
		return;
	}
	let previous_host = progress
		.get(chained_encounter_id())
		.and_then(|record| record.instance)
		.or(installed.previous_host);
	if installed.site.is_some_and(|site| !context.matches_loadout(site.owner)) {
		installed.site = None;
		installed.previous_host = previous_host;
		restart.request();
	}
	if !context.matches_world(quests.owner) {
		return;
	}
	let site = quests.installed_site();
	if installed.site != site {
		if installed.site.and_then(|site| site.owner) != quests.owner {
			// Carry only this owner's completion flag into a newly bound world.
			// The encounter's own scene admission still selects rare returns.
			let completed = quests.bikanwarda.is_some_and(|quest| quest.completed);
			progress.restore_site_completion(chained_encounter_id(), completed);
		}
		installed.site = site;
		installed.previous_host = previous_host;
		restart.request();
	}
}

fn seed_boss_site(
	context: QuestOwnerContext,
	installed: Res<ActiveQuestSite>,
	storage: Res<HcsgStorage>,
) {
	let site = installed
		.site
		.filter(|site| context.matches_loadout(site.owner))
		.map(|installed| installed.site);
	storage.seed(
		AuthoredBossSpawns {
			position: site.map(QuestSite::position),
			terrain_y: site.map(|site| site.terrain_y),
		},
		universal_bounds(),
	);
}

/// Called only after the existing authored debug site has been published.
#[cfg(feature = "debug-commands")]
pub(crate) fn record_authored_boss_site(
	context: &QuestOwnerContext,
	owner: Option<CharacterId>,
	quests: &mut ResMut<QuestWaypoints>,
	installed: &mut ActiveQuestSite,
	progress: Option<&EncounterProgressStore>,
	position: Vec3,
	terrain_y: f32,
) {
	let site = QuestSite { position: position.to_array(), terrain_y };
	if !site.valid() || quests.owner != owner || !context.matches_world(owner) {
		return;
	}
	if quests.bikanwarda.is_none_or(|quest| quest.site != site) {
		quests.discover_bikanwarda(site);
	}
	let site = quests.installed_site();
	if installed.site != site {
		installed.site = site;
		installed.previous_host = progress
			.and_then(|progress| progress.get(chained_encounter_id()))
			.and_then(|record| record.instance)
			.or(installed.previous_host);
	}
}

fn toggle_tracking(
	mut requests: MessageReader<ToggleQuestWaypoint>,
	mut quests: ResMut<QuestWaypoints>,
) {
	for request in requests.read() {
		if request.owner != quests.owner {
			continue;
		}
		match request.id {
			QuestWaypointId::Bikanwarda => {
				if quests.bikanwarda.is_some_and(|quest| !quest.completed) {
					if let Some(quest) = &mut quests.bikanwarda {
						quest.tracked = !quest.tracked;
					}
					quests.dirty = true;
				}
			}
		}
	}
}

fn advance_quest(
	mut resolved: MessageReader<EncounterResolved>,
	context: QuestOwnerContext,
	installed: Res<ActiveQuestSite>,
	mut quests: ResMut<QuestWaypoints>,
	progress: Res<EncounterProgressStore>,
	hosts: Query<&GlobalTransform, With<BossEncounterRoot>>,
) {
	for event in resolved.read() {
		if event.id != chained_encounter_id()
			|| !matches!(event.outcome, EncounterOutcome::Killed | EncounterOutcome::Freed)
			|| !context.matches_world(quests.owner)
			|| installed.site != quests.installed_site()
		{
			continue;
		}
		let Some(quest) = quests.bikanwarda else {
			continue;
		};
		let bound = progress.get(event.id).and_then(|record| record.instance);
		if quest.completed || event.instance != bound || event.instance == installed.previous_host {
			continue;
		}
		if event
			.instance
			.and_then(|host| hosts.get(host).ok())
			.is_some_and(|host| quest.site.matches(host.translation()))
		{
			quests.bikanwarda = Some(BikanwardaQuest { completed: true, tracked: false, ..quest });
			quests.dirty = true;
		}
	}
}

pub(crate) struct QuestWaypointTarget {
	pub position: Vec3,
	#[cfg(any(test, feature = "debug-commands"))]
	pub body: Option<Entity>,
}

/// The encounter progress owner registers the current host and the host binds
/// its body via BossActor. The journal projects that binding only at its exact
/// authored site for the current character.
#[derive(SystemParam)]
pub(crate) struct QuestWaypointTargets<'w, 's> {
	quests: Res<'w, QuestWaypoints>,
	context: QuestOwnerContext<'w>,
	installed: Res<'w, ActiveQuestSite>,
	progress: Res<'w, EncounterProgressStore>,
	hosts: Query<'w, 's, (&'static GlobalTransform, &'static BossActor), With<BossEncounterRoot>>,
	bodies: Query<'w, 's, (&'static GlobalTransform, &'static ChildOf), With<BikanwardaEncounter>>,
}

impl QuestWaypointTargets<'_, '_> {
	pub(crate) fn bikanwarda(&self) -> Option<QuestWaypointTarget> {
		let quest = self.quests.bikanwarda.filter(|quest| quest.tracked && !quest.completed)?;
		if !self.context.matches_world(self.quests.owner) {
			return None;
		}
		let fallback = QuestWaypointTarget {
			position: quest.site.position(),
			#[cfg(any(test, feature = "debug-commands"))]
			body: None,
		};
		if self.installed.site != self.quests.installed_site() {
			return Some(fallback);
		}
		let body = self
			.progress
			.get(chained_encounter_id())
			.filter(|record| !record.is_finished())
			.and_then(|record| record.instance)
			.filter(|host| Some(*host) != self.installed.previous_host)
			.and_then(|host| {
				let (transform, actor) = self.hosts.get(host).ok()?;
				let (position, parent) = self.bodies.get(actor.0).ok()?;
				let position = position.translation();
				(parent.parent() == host
					&& quest.site.matches(transform.translation())
					&& position.is_finite())
				.then_some(QuestWaypointTarget {
					position,
					#[cfg(any(test, feature = "debug-commands"))]
					body: Some(actor.0),
				})
			});
		body.or(Some(fallback))
	}
}

fn load_character_progress(root: &SaveRoot, id: CharacterId) -> Option<CharacterProgressFile> {
	let path = root.quest_path(id);
	let json = match fs::read(&path) {
		Ok(json) => json,
		Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
		Err(error) => {
			warn!("could not read quests for {}: {error}", id.to_hex());
			return None;
		}
	};
	let mut file = match serde_json::from_slice::<CharacterProgressFile>(&json) {
		Ok(file) if file.id == id && file.version == FILE_VERSION => file,
		_ => {
			warn!("ignoring invalid quests for {}", id.to_hex());
			return None;
		}
	};
	file.owned_lubikans.sort_unstable();
	file.owned_lubikans.dedup();
	Some(CharacterProgressFile {
		bikanwarda: file
			.bikanwarda
			.filter(|quest| quest.site.valid())
			.map(|quest| BikanwardaQuest { tracked: quest.tracked && !quest.completed, ..quest }),
		..file
	})
}

fn save_changed_quests(root: Option<Res<SaveRoot>>, mut quests: ResMut<QuestWaypoints>) {
	if let Some(root) = root.as_deref() {
		save_quests_if_dirty(root, &mut quests);
	}
}

fn save_quests_if_dirty(root: &SaveRoot, quests: &mut ResMut<QuestWaypoints>) {
	let Some(id) = quests.owner.filter(|_| quests.dirty) else {
		return;
	};
	let quests = quests.bypass_change_detection();
	let file = CharacterProgressFile {
		version: FILE_VERSION,
		id,
		bikanwarda: quests.bikanwarda,
		owned_lubikans: quests.owned_lubikans.clone(),
	};
	if let Err(error) = write_progress_file(root, &file) {
		warn!("failed to save character progress for {}: {error}", id.to_hex());
	} else {
		quests.dirty = false;
	}
}

fn write_progress_file(root: &SaveRoot, file: &CharacterProgressFile) -> Result<(), PersistError> {
	let bytes = serde_json::to_vec_pretty(file)?;
	fs::create_dir_all(root.quests_dir())?;
	let temp = root.quests_dir().join(format!(".{}.tmp", CharacterId::new().to_hex()));
	let result = fs::write(&temp, bytes).and_then(|()| fs::rename(&temp, root.quest_path(file.id)));
	if result.is_err() {
		let _ = fs::remove_file(&temp);
	}
	result?;
	Ok(())
}

#[cfg(test)]
mod tests;
