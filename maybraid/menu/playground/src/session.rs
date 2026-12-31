//! Live character session: Users plus save/load for the gallery editor.

use bevy::prelude::*;
use character_creation_menus::{CharacterMenu, MenuEvent};
use character_inventory_user::{spawn_bag, InventoryUser, InventoryUserPlugin};
use character_items::{clothing::Wardrobe, Inventory, InventoryItem, ItemRng};
use character_model_user::{
	list_summaries, spawn_model, CharacterModel, CharacterModelUser, CharacterModelUserPlugin,
};
use character_persist::{CharacterId, PersistError, SaveRoot};
use menu_components::info::description::{set_description_for_menu, TextMenuDescription};
use menu_components::{
	MenuAction, MenuActionImpulse, MenuActivate, MenuObjectiveMarker, ScreenEditPressed, TextMenu,
	TextMenuItem,
};
use menu_screens::{
	request_show_create_character_id, request_show_gallery, request_show_in_game,
	CreateCharacterReady, GalleryChoice, GalleryScreen, GalleryScreenPlugin, MenuScreenSystems,
};

use crate::character::{
	request_show_character, CharacterEditBaseline, CharacterMenuState, CharacterScreen,
};

/// Host entity for the character currently being created or edited.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct CharacterSession;

/// Id of the character open in the editor.
#[derive(Resource, Clone, Copy, Debug)]
pub struct EditingCharacter {
	pub id: CharacterId,
}

/// Character shown on home and in the gallery pane.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActiveCharacter {
	pub id: CharacterId,
}

/// Where Back goes after the character editor closes.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CharacterEditorReturn {
	#[default]
	Gallery,
	InGame,
}

impl CharacterEditorReturn {
	/// Pause-menu edit shows the live world player instead of a preview mesh.
	pub fn uses_live_world_player(self) -> bool {
		matches!(self, Self::InGame)
	}

	fn request_leave(self, commands: &mut Commands) {
		match self {
			Self::InGame => request_show_in_game(commands),
			Self::Gallery => request_show_gallery(commands),
		}
	}
}

/// Open the saved-character editor. `inventory` overrides the disk bag so the
/// in-game pause menu can edit the live loadout.
#[derive(Message, Clone, Debug)]
pub struct RequestEditCharacter {
	pub id: CharacterId,
	pub return_to: CharacterEditorReturn,
	pub inventory: Option<Inventory>,
	/// Live account order only; the editor never owns charge or activation.
	pub lubikans: Option<lubikans::LubikanOrder>,
}

pub struct CharacterSessionPlugin;

impl Plugin for CharacterSessionPlugin {
	fn build(&self, app: &mut App) {
		if !app.is_plugin_added::<InventoryUserPlugin>() {
			app.add_plugins(InventoryUserPlugin);
		}
		if !app.is_plugin_added::<CharacterModelUserPlugin>() {
			app.add_plugins(CharacterModelUserPlugin);
		}
		if !app.is_plugin_added::<GalleryScreenPlugin>() {
			app.add_plugins(GalleryScreenPlugin);
		}
		if !app.world().contains_resource::<SaveRoot>() {
			app.insert_resource(SaveRoot::workspace());
		}
		app.add_plugins(crate::delete_prompt::CharacterDeletePlugin)
			.add_message::<RequestEditCharacter>()
			.add_message::<CreateCharacterReady>()
			.add_observer(on_save_character)
			.add_observer(open_gallery_context_action)
			.add_systems(Startup, load_active_character)
			.add_systems(
				Update,
				(
					open_gallery_choice,
					open_gallery_edit,
					open_requested_character_editor,
					open_create_character_hud,
					sync_gallery_active_caption,
					sync_gallery_selected_tag,
					sync_gallery_lineup_roster,
				),
			)
			.add_systems(PostUpdate, finish_character_editor_exit.after(MenuScreenSystems::Show));
	}
}

type SessionQuery<'w, 's> = Query<
	'w,
	's,
	(Entity, &'static CharacterModelUser, &'static InventoryUser),
	With<CharacterSession>,
>;

/// Set while the editor HUD is being torn down. Cleared once
/// [`CharacterScreen`] is gone so [`CharacterEditorReturn`] can stay live
/// until then — dropping it earlier makes preview / pause look treat the
/// still-open in-game editor as a gallery spawn and panic on dead entities.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CharacterEditorExit;

impl CharacterSession {
	pub(crate) fn despawn_hosts(commands: &mut Commands, sessions: &SessionQuery) {
		for (host, model_user, inventory_user) in sessions.iter() {
			commands.entity(model_user.model).try_despawn();
			commands.entity(inventory_user.bag).try_despawn();
			commands.entity(host).try_despawn();
		}
	}
}

fn spawn_session(
	commands: &mut Commands,
	sessions: &SessionQuery,
	id: CharacterId,
	name: String,
	appearance: characters::CharacterAppearance,
	inventory: Inventory,
) {
	CharacterSession::despawn_hosts(commands, sessions);
	let host = commands.spawn(CharacterSession).id();
	spawn_model(commands, host, CharacterModel::new(id, name, appearance));
	spawn_bag(commands, host, inventory);
}

/// Write appearance and inventory. The Save chrome and the Start leave
/// prompt call this; Back / discard leave without writing.
pub fn save_editing_character(
	root: &SaveRoot,
	id: CharacterId,
	menu: &CharacterMenu,
) -> Result<(), PersistError> {
	persist_character(root, id, menu).map(|_| ())
}

fn persist_character(
	root: &SaveRoot,
	id: CharacterId,
	menu: &CharacterMenu,
) -> Result<Option<Vec<InventoryItem>>, PersistError> {
	let appearance = menu.appearance();
	let inventory = if menu.is_create() {
		let wardrobe = match &appearance {
			characters::CharacterAppearance::Braidman(config) if config.kin.is_some() => {
				Wardrobe::Kin
			}
			_ => Wardrobe::Classic,
		};
		// Retry a failed save with exactly the same grant for this character.
		let mut rng = ItemRng::from_seed(id.0 as u64 ^ (id.0 >> 64) as u64);
		rng.starter_inventory(wardrobe)
	} else {
		menu.inventory.clone().unwrap_or_default()
	};
	let model = CharacterModel::new(id, menu.saved_name(), appearance);
	character_model_user::save(root, &model)?;
	character_inventory_user::save(root, id, &inventory)?;
	Ok(menu.is_create().then_some(inventory.items))
}

/// Both Save and Start show exactly the items persisted for a new character.
pub(crate) fn save_and_activate_character(
	commands: &mut Commands,
	root: &SaveRoot,
	id: CharacterId,
	menu: &CharacterMenu,
) -> Result<(), PersistError> {
	let grant = persist_character(root, id, menu)?;
	set_active_character(commands, root, id);
	if let Some(items) = grant {
		end_character_editor(commands);
		menu_screens::request_show_spin_reveal(commands, items);
	}
	Ok(())
}

/// Close the editor without writing. Gallery is the default; pause-menu edits
/// return in-game. [`CharacterEditorReturn`] stays until the HUD is gone.
pub fn leave_character_editor(commands: &mut Commands, return_to: Option<CharacterEditorReturn>) {
	match return_to {
		Some(return_to) => return_to.request_leave(commands),
		None => request_show_gallery(commands),
	}
	end_character_editor(commands);
}

/// Drop the editing session once the HUD is gone, without routing to another
/// screen. For hosts that tear the menu down themselves (unpause, leave world).
pub fn end_character_editor(commands: &mut Commands) {
	commands.insert_resource(CharacterEditorExit);
}

pub(crate) fn finish_character_editor_exit(
	screens: Query<(), With<CharacterScreen>>,
	exit: Option<Res<CharacterEditorExit>>,
	sessions: SessionQuery,
	mut commands: Commands,
) {
	if exit.is_none() || !screens.is_empty() {
		return;
	}
	CharacterSession::despawn_hosts(&mut commands, &sessions);
	commands.remove_resource::<CharacterEditorReturn>();
	commands.remove_resource::<CharacterEditorExit>();
	commands.remove_resource::<EditingCharacter>();
	commands.remove_resource::<CharacterEditBaseline>();
}

/// Delete a saved character and persist a valid replacement before changing UI state.
pub(crate) fn delete_saved_character(
	root: &SaveRoot,
	id: CharacterId,
	active: Option<CharacterId>,
) -> Result<Option<CharacterId>, PersistError> {
	root.list_ids()?; // Surface roster I/O failures instead of treating them as an empty roster.
	let remaining = character_model_user::list_summaries(root)
		.into_iter()
		.filter(|summary| summary.id != id)
		.collect::<Vec<_>>();
	let next = active
		.filter(|active| remaining.iter().any(|summary| summary.id == *active))
		.or_else(|| remaining.first().map(|summary| summary.id));
	root.delete_and_select(id, next)?;
	Ok(next)
}

pub fn set_active_character(commands: &mut Commands, root: &SaveRoot, id: CharacterId) {
	commands.insert_resource(ActiveCharacter { id });
	if let Err(error) = character_persist::save_active(root, id) {
		warn!("failed to save active character {}: {error}", id.to_hex());
	}
}

fn load_active_character(mut commands: Commands, save_root: Res<SaveRoot>) {
	let roster = character_model_user::list_summaries(&save_root);
	if let Some(id) = character_persist::load_active(&save_root)
		.filter(|id| roster.iter().any(|entry| entry.id == *id))
	{
		commands.insert_resource(ActiveCharacter { id });
		return;
	}
	let Some(id) = roster.first().map(|entry| entry.id) else {
		return;
	};
	set_active_character(&mut commands, &save_root, id);
}

pub(crate) fn sync_gallery_lineup_roster(
	screens: Query<Entity, With<GalleryScreen>>,
	save_root: Res<SaveRoot>,
	figures: Query<(Entity, &crate::GalleryLineupFigure)>,
	mut commands: Commands,
) {
	if screens.is_empty() {
		for (entity, _) in &figures {
			commands.entity(entity).try_despawn();
		}
		return;
	}
	let summaries = list_summaries(&save_root);
	let desired: Vec<_> = summaries.iter().map(|summary| summary.id).collect();
	let mut current: Vec<_> = figures
		.iter()
		.map(|(entity, figure)| (figure.ordinal, figure.id, entity))
		.collect();
	current.sort_by_key(|(ordinal, _, _)| *ordinal);
	if current.len() == desired.len()
		&& current.iter().zip(&desired).all(|((_, id, _), want)| *id == *want)
	{
		return;
	}
	for (entity, _) in &figures {
		commands.entity(entity).try_despawn();
	}
	let count = desired.len();
	for (ordinal, id) in desired.into_iter().enumerate() {
		commands.spawn((
			crate::GalleryLineupFigure { id, ordinal, count },
			Transform::IDENTITY,
			Visibility::Inherited,
		));
	}
}

fn sync_gallery_active_caption(
	active: Option<Res<ActiveCharacter>>,
	save_root: Res<SaveRoot>,
	screens: Query<Entity, With<GalleryScreen>>,
	children: Query<&Children>,
	mut lines: Query<&mut Text, With<TextMenuDescription>>,
	mut last: Local<Option<(Entity, Option<CharacterId>)>>,
) {
	let Ok(root) = screens.single() else {
		*last = None;
		return;
	};
	let id = active.map(|active| active.id);
	if last.as_ref().is_some_and(|(entity, stored)| *entity == root && *stored == id) {
		return;
	}
	*last = Some((root, id));
	let caption = id
		.and_then(|id| character_model_user::load(&save_root, id).ok().map(|model| model.name))
		.unwrap_or_default();
	set_description_for_menu(root, caption, &children, &mut lines);
}

/// Keep the inline status on the active character. Remove hidden statuses
/// from layout so every species name still centers under its portrait.
fn sync_gallery_selected_tag(
	active: Option<Res<ActiveCharacter>>,
	screens: Query<(), With<GalleryScreen>>,
	items: Query<&GalleryChoice>,
	parents: Query<&ChildOf>,
	mut markers: Query<(Entity, &mut Visibility, &mut Node), With<MenuObjectiveMarker>>,
) {
	if screens.is_empty() {
		return;
	}
	let active_id = active.map(|active| active.id);
	for (entity, mut visibility, mut node) in &mut markers {
		let Some(GalleryChoice::Select(id)) =
			parents.iter_ancestors(entity).find_map(|parent| items.get(parent).ok())
		else {
			continue;
		};
		let show = Some(*id) == active_id;
		visibility.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
		let display = if show { Display::Flex } else { Display::None };
		if node.display != display {
			node.display = display;
		}
	}
}

fn open_gallery_choice(
	mut choices: MessageReader<GalleryChoice>,
	save_root: Res<SaveRoot>,
	mut commands: Commands,
) {
	let Some(choice) = choices.read().last().copied() else {
		return;
	};
	match choice {
		GalleryChoice::Delete => {} // The delete confirmation owns this intent.
		GalleryChoice::New => {
			let id = CharacterId::new();
			commands.insert_resource(EditingCharacter { id });
			commands.remove_resource::<CharacterEditBaseline>();
			request_show_create_character_id(&mut commands, id);
		}
		GalleryChoice::Select(id) => {
			if let Err(error) = character_model_user::load(&save_root, id) {
				warn!("failed to load character {}: {error}", id.to_hex());
				return;
			}
			set_active_character(&mut commands, &save_root, id);
		}
	}
}

fn open_gallery_context_action(
	impulse: On<MenuActionImpulse>,
	gallery: Query<(), With<GalleryScreen>>,
	mut edits: MessageWriter<ScreenEditPressed>,
	mut choices: MessageWriter<GalleryChoice>,
) {
	if gallery.is_empty() {
		return;
	}
	match impulse.action {
		MenuAction::Drop => {
			edits.write(ScreenEditPressed);
		}
		MenuAction::Delete => {
			choices.write(GalleryChoice::Delete);
		}
		MenuAction::Create => {
			choices.write(GalleryChoice::New);
		}
		MenuAction::Unequip | MenuAction::Continue => {}
	}
}

fn open_gallery_edit(
	mut edits: MessageReader<ScreenEditPressed>,
	gallery: Query<Entity, With<GalleryScreen>>,
	menus: Query<(Entity, &TextMenu)>,
	items: Query<(Entity, &TextMenuItem, &GalleryChoice, &ChildOf)>,
	child_of: Query<&ChildOf>,
	save_root: Res<SaveRoot>,
	mut menu_state: ResMut<CharacterMenuState>,
	mut commands: Commands,
	sessions: SessionQuery,
) {
	if gallery.is_empty() || edits.read().next().is_none() {
		return;
	}
	let Some(id) = GalleryScreen::highlighted_choice(&gallery, &menus, &items, &child_of)
		.and_then(GalleryChoice::saved_id)
	else {
		return;
	};
	open_saved_editor(
		&mut commands,
		&sessions,
		&mut menu_state,
		&save_root,
		id,
		None,
		None,
		CharacterEditorReturn::Gallery,
	);
}

fn open_requested_character_editor(
	mut requests: MessageReader<RequestEditCharacter>,
	save_root: Res<SaveRoot>,
	mut menu_state: ResMut<CharacterMenuState>,
	mut commands: Commands,
	sessions: SessionQuery,
) {
	let Some(request) = requests.read().last().cloned() else {
		return;
	};
	open_saved_editor(
		&mut commands,
		&sessions,
		&mut menu_state,
		&save_root,
		request.id,
		request.inventory,
		request.lubikans,
		request.return_to,
	);
}

fn open_saved_editor(
	commands: &mut Commands,
	sessions: &SessionQuery,
	menu_state: &mut CharacterMenuState,
	save_root: &SaveRoot,
	id: CharacterId,
	inventory: Option<Inventory>,
	lubikans: Option<lubikans::LubikanOrder>,
	return_to: CharacterEditorReturn,
) {
	let model = match character_model_user::load(save_root, id) {
		Ok(model) => model,
		Err(error) => {
			warn!("failed to load character {}: {error}", id.to_hex());
			return;
		}
	};
	let inventory = match inventory {
		Some(inventory) => inventory,
		None => match character_inventory_user::load(save_root, id) {
			Ok(inventory) => inventory,
			Err(error) => {
				warn!("failed to load inventory {}: {error}", id.to_hex());
				return;
			}
		},
	};
	commands.insert_resource(EditingCharacter { id });
	commands.insert_resource(return_to);
	commands.remove_resource::<CharacterEditorExit>();
	spawn_session(
		commands,
		sessions,
		id,
		model.name.clone(),
		model.appearance.clone(),
		inventory.clone(),
	);
	menu_state.0 = CharacterMenu::for_saved(model.name, &model.appearance, inventory);
	menu_state.0.lubikans = lubikans.unwrap_or_default();
	commands.insert_resource(CharacterEditBaseline::capture(&menu_state.0));
	request_show_character(commands);
}

fn open_create_character_hud(
	mut ready: MessageReader<CreateCharacterReady>,
	mut menu_state: ResMut<CharacterMenuState>,
	mut commands: Commands,
	sessions: SessionQuery,
) {
	let Some(ready) = ready.read().last() else {
		return;
	};
	*menu_state = CharacterMenuState::for_create(Vec::new());
	commands.insert_resource(EditingCharacter { id: ready.id });
	commands.remove_resource::<CharacterEditBaseline>();
	commands.remove_resource::<CharacterEditorExit>();
	spawn_session(
		&mut commands,
		&sessions,
		ready.id,
		menu_state.0.saved_name(),
		menu_state.0.appearance(),
		Inventory::default(),
	);
	request_show_character(&mut commands);
}

fn on_save_character(
	activate: On<MenuActivate<MenuEvent>>,
	screens: Query<Entity, With<CharacterScreen>>,
	menu_state: Res<CharacterMenuState>,
	save_root: Res<SaveRoot>,
	editing: Option<Res<EditingCharacter>>,
	baseline: Option<ResMut<CharacterEditBaseline>>,
	mut commands: Commands,
) {
	if screens.is_empty() || activate.event().choice != MenuEvent::Save {
		return;
	}
	let Some(editing) = editing else {
		warn!("save character: no editing id");
		return;
	};
	if let Err(error) =
		save_and_activate_character(&mut commands, &save_root, editing.id, &menu_state.0)
	{
		warn!("failed to save character {}: {error}", editing.id.to_hex());
		return;
	}
	if menu_state.0.is_create() {
		return;
	}
	if let Some(mut baseline) = baseline {
		*baseline = CharacterEditBaseline::capture(&menu_state.0);
	} else {
		commands.insert_resource(CharacterEditBaseline::capture(&menu_state.0));
	}
}

#[cfg(test)]
mod tests {
	use super::{
		finish_character_editor_exit, leave_character_editor, save_editing_character,
		CharacterEditorExit, CharacterEditorReturn, CharacterSession, CharacterSessionPlugin,
		SessionQuery,
	};
	use crate::character::{CharacterEditBaseline, CharacterMenuState, CharacterScreen};
	use bevy::ecs::system::RunSystemOnce;
	use bevy::prelude::*;
	use character_inventory_user::InventoryUser;
	use character_items::{Inventory, InventoryItem};
	use character_model_user::CharacterModelUser;
	use character_persist::{CharacterId, SaveRoot};

	fn scratch_root() -> SaveRoot {
		let dir =
			std::env::temp_dir().join(format!("maybraid-session-{}", CharacterId::new().to_hex()));
		SaveRoot::at(dir)
	}

	#[test]
	fn session_plugin_keeps_a_discovered_save_root() -> Result<(), Box<dyn std::error::Error>> {
		let root = scratch_root();
		let mut app = App::new();
		app.insert_resource(root.clone()).add_plugins(CharacterSessionPlugin);
		let kept = app.world().get_resource::<SaveRoot>().ok_or("no save root")?;
		assert_eq!(kept.path, root.path);
		Ok(())
	}

	#[test]
	fn grant_uses_final_appearance_and_is_not_repeated_on_edit(
	) -> Result<(), Box<dyn std::error::Error>> {
		use character_creation_menus::{CharacterMenu, ConceptSpecies, MenuEvent};
		use menu_screens::SpinRevealItems;

		let root = scratch_root();
		let mut menu = CharacterMenuState::for_create(Vec::new()).0;
		menu.braidman.kin = Some(characters::kin::KinRecipe::dressed());
		menu.name = "Fern".into();
		assert!(menu.inventory.as_ref().unwrap().items.is_empty());
		for (species, kin) in [(ConceptSpecies::Brodler, false), (ConceptSpecies::Braidman, true)] {
			assert!(menu.apply(MenuEvent::SetSpecies(species)));
			let id = CharacterId::new();
			let mut world = World::new();
			super::save_and_activate_character(&mut world.commands(), &root, id, &menu)?;
			world.flush();
			let model = character_model_user::load(&root, id)?;
			assert_eq!(model.appearance, menu.appearance());
			assert_eq!(model.name, "Fern");
			let mut bag = character_inventory_user::load(&root, id)?;
			let grant = world.remove_resource::<SpinRevealItems>().ok_or("missing grant")?;
			assert_eq!(grant.0, bag.items);
			assert_eq!(bag.worn_items().count(), 2);
			assert!(bag.items.iter().filter_map(InventoryItem::mesh).all(|mesh| mesh.is_kin()
				&& (kin || character_items::ClothingMesh::FITTED_STARTERS.contains(&mesh))));
			assert_eq!(world.resource::<super::ActiveCharacter>().id, id);

			assert!(bag.unequip(0));
			let saved = CharacterMenu::for_saved(model.name, &model.appearance, bag.clone());
			super::save_and_activate_character(&mut world.commands(), &root, id, &saved)?;
			world.flush();
			assert!(!world.contains_resource::<SpinRevealItems>());
			assert_eq!(character_inventory_user::load(&root, id)?, bag);
		}
		std::fs::remove_dir_all(&root.path)?;
		Ok(())
	}

	#[test]
	fn deleting_selected_other_and_last_characters_preserves_valid_selection(
	) -> Result<(), Box<dyn std::error::Error>> {
		let root = scratch_root();
		let ids = [CharacterId(1), CharacterId(2), CharacterId(3)];
		for (id, name) in ids.into_iter().zip(["First", "Second", "Third"]) {
			let mut menu = CharacterMenuState::default();
			menu.0.name = name.into();
			save_editing_character(&root, id, &menu.0)?;
		}
		character_persist::save_active(&root, ids[1])?;
		let next = super::delete_saved_character(&root, ids[0], Some(ids[1]))?;
		assert_eq!(next, Some(ids[1]));
		assert_eq!(character_persist::load_active(&root), next);
		let next = super::delete_saved_character(&root, ids[1], next)?;
		assert_eq!(next, Some(ids[2]));
		assert_eq!(character_persist::load_active(&root), next);
		let next = super::delete_saved_character(&root, ids[2], next)?;
		assert_eq!(next, None);
		assert!(character_model_user::list_summaries(&root).is_empty());
		assert_eq!(character_persist::load_active(&root), None);
		std::fs::remove_dir_all(&root.path)?;
		Ok(())
	}

	#[test]
	fn in_game_return_uses_the_live_world_player() {
		assert!(super::CharacterEditorReturn::InGame.uses_live_world_player());
		assert!(!super::CharacterEditorReturn::Gallery.uses_live_world_player());
	}

	#[test]
	fn leave_keeps_return_until_the_hud_is_gone() -> Result<(), Box<dyn std::error::Error>> {
		let mut world = World::new();
		world.insert_resource(CharacterEditorReturn::InGame);
		world.spawn(CharacterScreen);
		world
			.run_system_once(|mut commands: Commands| {
				leave_character_editor(&mut commands, Some(CharacterEditorReturn::InGame));
			})
			.map_err(|error| format!("{error:?}"))?;
		world.flush();
		if world.get_resource::<CharacterEditorReturn>().is_none() {
			return Err("return must stay until CharacterScreen despawns".into());
		}
		if world.get_resource::<CharacterEditorExit>().is_none() {
			return Err("leave should mark the editor as exiting".into());
		}
		world.clear_entities();
		world
			.run_system_once(finish_character_editor_exit)
			.map_err(|error| format!("{error:?}"))?;
		world.flush();
		if world.get_resource::<CharacterEditorReturn>().is_some() {
			return Err("return should clear once the HUD is gone".into());
		}
		Ok(())
	}

	#[test]
	fn despawn_hosts_ignores_missing_model_and_bag() -> Result<(), Box<dyn std::error::Error>> {
		let mut world = World::new();
		let model = world.spawn_empty().id();
		let bag = world.spawn_empty().id();
		world.spawn((
			CharacterSession,
			CharacterModelUser::of(model),
			InventoryUser::carrying(bag),
		));
		world.despawn(model);
		world.despawn(bag);
		world
			.run_system_once(|mut commands: Commands, sessions: SessionQuery| {
				CharacterSession::despawn_hosts(&mut commands, &sessions);
			})
			.map_err(|error| format!("{error:?}"))?;
		world.flush();
		world
			.run_system_once(|mut commands: Commands, sessions: SessionQuery| {
				CharacterSession::despawn_hosts(&mut commands, &sessions);
			})
			.map_err(|error| format!("{error:?}"))?;
		world.flush();
		Ok(())
	}

	#[test]
	fn finish_exit_drops_editing_resources() -> Result<(), Box<dyn std::error::Error>> {
		let mut world = World::new();
		world.insert_resource(CharacterEditorExit);
		world.insert_resource(CharacterEditorReturn::InGame);
		world.insert_resource(super::EditingCharacter { id: CharacterId(3) });
		world.insert_resource(CharacterEditBaseline {
			kin: None,
			name: String::from("Roamer"),
			inventory: Inventory::default(),
			lubikans: lubikans::LubikanOrder::default(),
		});
		world
			.run_system_once(finish_character_editor_exit)
			.map_err(|error| format!("{error:?}"))?;
		world.flush();
		if world.get_resource::<CharacterEditorReturn>().is_some()
			|| world.get_resource::<CharacterEditorExit>().is_some()
			|| world.get_resource::<super::EditingCharacter>().is_some()
			|| world.get_resource::<CharacterEditBaseline>().is_some()
		{
			return Err("exit should drop editor session resources".into());
		}
		Ok(())
	}
}
