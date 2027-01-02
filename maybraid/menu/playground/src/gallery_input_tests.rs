//! Drive gallery Select / Back / Edit / Delete / Create through the real pad and keyboard path.

use anyhow::{Context as ContextExt, Result};
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::input::{ButtonState, InputPlugin};
use bevy::prelude::*;
use bevy::scene::ScenePlugin;
use character_persist::{CharacterId, SaveRoot};
use maybraid_menu_controller::MenuControllerPlugin;
use maybraid_virtual_pad_controller::PadHidPolicy;
use menu_components::{
	GalleryPromptKind, MenuModalId, MenuModalStack, RotaryCaption, RotaryCard, RotaryLayout,
	RotaryPortrait, ScreenBack, ScreenEdit, TextCursorScroll, TextMenu,
};
use menu_screens::{
	request_show_gallery, GalleryChoice, GalleryScreen, RequestShowCreateCharacter, RequestShowHome,
};

use crate::character::RequestShowCharacter;
use crate::session::{
	save_editing_character, ActiveCharacter, CharacterSessionPlugin, EditingCharacter,
};
use crate::{CharacterMenuState, GalleryLineupFigure};

fn scratch_root() -> SaveRoot {
	SaveRoot::at(std::env::temp_dir().join(format!(
		"maybraid-gallery-input-{}-{}",
		std::process::id(),
		CharacterId::new().to_hex()
	)))
}

fn save_named(root: &SaveRoot, id: CharacterId, name: &str) -> Result<()> {
	let mut menu = CharacterMenuState::default();
	menu.0.name = name.into();
	save_editing_character(root, id, &menu.0)?;
	Ok(())
}

fn spawn_gallery_app(root: SaveRoot) -> Result<App> {
	let mut app = App::new();
	app.insert_resource(PadHidPolicy::External);
	app.add_plugins((
		MinimalPlugins,
		InputPlugin,
		AssetPlugin::default(),
		ScenePlugin,
		bevy::window::WindowPlugin { primary_window: None, ..default() },
	));
	app.init_asset::<Font>().init_asset::<Image>();
	app.init_resource::<bevy::picking::hover::HoverMap>();
	app.insert_resource(root);
	app.init_resource::<CharacterMenuState>();
	app.add_plugins((MenuControllerPlugin, CharacterSessionPlugin));
	app.add_systems(
		Update,
		crate::editor_back
			.after(menu_components::TextMenuSystems::Navigate)
			.after(maybraid_controllers_core::PadDeliverySystems),
	);
	let gamepad = app.world_mut().spawn(Gamepad::default()).id();
	app.insert_resource(TestGamepad(gamepad));
	request_show_gallery(&mut app.world_mut().commands());
	app.world_mut().flush();
	app.update();
	app.update();
	anyhow::ensure!(
		app.world_mut()
			.query_filtered::<(), With<GalleryScreen>>()
			.iter(app.world())
			.next()
			.is_some(),
		"gallery screen should spawn"
	);
	Ok(app)
}

fn gallery_app(root: SaveRoot, active: CharacterId) -> Result<App> {
	character_persist::save_active(&root, active)?;
	spawn_gallery_app(root)
}

#[derive(Resource, Clone, Copy)]
struct TestGamepad(Entity);

fn gamepad_button(app: &mut App, button: GamepadButton, down: bool) -> Result<()> {
	let gamepad = app.world().resource::<TestGamepad>().0;
	let mut device = app.world_mut().get_mut::<Gamepad>(gamepad).context("gamepad")?;
	if down {
		device.digital_mut().press(button);
	} else {
		device.digital_mut().release(button);
	}
	app.update();
	Ok(())
}

fn tap_pad(app: &mut App, button: GamepadButton) -> Result<()> {
	gamepad_button(app, button, true)?;
	gamepad_button(app, button, false)?;
	for _ in 0..3 {
		app.update();
	}
	Ok(())
}

fn key(app: &mut App, key_code: KeyCode, state: ButtonState) {
	app.world_mut().write_message(KeyboardInput {
		key_code,
		logical_key: Key::Unidentified(NativeKey::Unidentified),
		state,
		text: None,
		repeat: false,
		window: Entity::PLACEHOLDER,
	});
}

fn tap_key(app: &mut App, key_code: KeyCode) {
	key(app, key_code, ButtonState::Pressed);
	app.update();
	key(app, key_code, ButtonState::Released);
	for _ in 0..3 {
		app.update();
	}
}

fn count<T: Component>(app: &mut App) -> usize {
	app.world_mut().query_filtered::<(), With<T>>().iter(app.world()).count()
}

fn active_id(app: &App) -> Option<CharacterId> {
	app.world().get_resource::<ActiveCharacter>().map(|active| active.id)
}

fn highlighted_index(app: &mut App) -> Result<usize> {
	app.world_mut()
		.query::<&TextMenu>()
		.iter(app.world())
		.next()
		.map(|menu| menu.selected)
		.context("gallery text menu")
}

fn tap_stick(app: &mut App, x: f32, y: f32) -> Result<()> {
	let gamepad = app.world().resource::<TestGamepad>().0;
	{
		let mut device = app.world_mut().get_mut::<Gamepad>(gamepad).context("gamepad")?;
		device.analog_mut().set(GamepadAxis::LeftStickX, x);
		device.analog_mut().set(GamepadAxis::LeftStickY, y);
	}
	app.update();
	{
		let mut device = app.world_mut().get_mut::<Gamepad>(gamepad).context("gamepad")?;
		device.analog_mut().set(GamepadAxis::LeftStickX, 0.0);
		device.analog_mut().set(GamepadAxis::LeftStickY, 0.0);
	}
	for _ in 0..3 {
		app.update();
	}
	Ok(())
}

fn delete_open(app: &App) -> bool {
	app.world().resource::<MenuModalStack>().contains(MenuModalId::CHARACTER_DELETE)
}

fn two_character_app() -> Result<(App, SaveRoot, CharacterId, CharacterId)> {
	let root = scratch_root();
	let jeff = CharacterId(11);
	let roamer = CharacterId(12);
	save_named(&root, jeff, "Jeff")?;
	save_named(&root, roamer, "Roamer")?;
	let app = gallery_app(root.clone(), jeff)?;
	Ok((app, root, jeff, roamer))
}

fn empty_gallery_app() -> Result<(App, SaveRoot)> {
	let root = scratch_root();
	std::fs::create_dir_all(&root.path)?;
	let app = spawn_gallery_app(root.clone())?;
	Ok((app, root))
}

fn prompt_visibility(app: &mut App, kind: GalleryPromptKind) -> Result<Visibility> {
	app.world_mut()
		.query::<(&GalleryPromptKind, &Visibility)>()
		.iter(app.world())
		.find(|(prompt, _)| **prompt == kind)
		.map(|(_, visibility)| *visibility)
		.context("gallery prompt")
}

#[test]
fn gallery_replaces_live_buttons_with_prompt_chips() -> Result<()> {
	let (mut app, root, _, _) = two_character_app()?;
	assert_eq!(count::<GalleryPromptKind>(&mut app), 5);
	assert_eq!(count::<ScreenBack>(&mut app), 0);
	assert_eq!(count::<ScreenEdit>(&mut app), 0);
	let create_rows = app
		.world_mut()
		.query::<&GalleryChoice>()
		.iter(app.world())
		.filter(|choice| **choice == GalleryChoice::New || **choice == GalleryChoice::Delete)
		.count();
	assert_eq!(create_rows, 0);
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn gallery_roster_is_a_full_screen_rotary_wheel() -> Result<()> {
	let (mut app, root, _, _) = two_character_app()?;
	assert_eq!(count::<TextCursorScroll>(&mut app), 0);
	assert_eq!(count::<RotaryCard>(&mut app), 2);
	assert_eq!(count::<RotaryLayout>(&mut app), 1);
	let layout = *app
		.world_mut()
		.query::<&RotaryLayout>()
		.iter(app.world())
		.next()
		.context("gallery rotary layout")?;
	assert_eq!(layout, RotaryLayout::INVENTORY.with_standing_portraits());
	assert_eq!(layout.min_scale, RotaryLayout::INVENTORY.min_scale);
	assert_eq!(layout.ease, RotaryLayout::INVENTORY.ease);
	assert_eq!(highlighted_index(&mut app)?, 0);
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn pad_dpad_and_stick_wrap_the_character_wheel() -> Result<()> {
	let counter = |app: &mut App, label: &str| {
		assert!(app.world_mut().query::<&Text>().iter(app.world()).any(|t| t.0 == label));
	};
	let (mut app, root, _, _) = two_character_app()?;
	assert_eq!(highlighted_index(&mut app)?, 0);
	counter(&mut app, "01   /   02");
	tap_pad(&mut app, GamepadButton::DPadDown)?;
	assert_eq!(highlighted_index(&mut app)?, 1);
	counter(&mut app, "02   /   02");
	tap_pad(&mut app, GamepadButton::DPadDown)?;
	assert_eq!(highlighted_index(&mut app)?, 0, "down wraps past the last card");
	counter(&mut app, "01   /   02");
	tap_pad(&mut app, GamepadButton::DPadUp)?;
	assert_eq!(highlighted_index(&mut app)?, 1);
	tap_pad(&mut app, GamepadButton::DPadRight)?;
	assert_eq!(highlighted_index(&mut app)?, 0);
	tap_pad(&mut app, GamepadButton::DPadLeft)?;
	assert_eq!(highlighted_index(&mut app)?, 1);
	tap_stick(&mut app, 0.0, -1.0)?;
	assert_eq!(highlighted_index(&mut app)?, 0, "left stick down advances the wheel");
	tap_stick(&mut app, -1.0, 0.0)?;
	assert_eq!(highlighted_index(&mut app)?, 1, "left stick left steps backward");
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn only_the_active_status_occupies_caption_space() -> Result<()> {
	let (mut app, root, jeff, roamer) = two_character_app()?;
	for id in [jeff, roamer] {
		app.insert_resource(ActiveCharacter { id });
		app.update();
		let mut markers = app
			.world_mut()
			.query_filtered::<(Entity, &Visibility, &Node), With<menu_components::MenuObjectiveMarker>>(
			);
		let world = app.world();
		assert_eq!(markers.iter(world).count(), 2);
		for (entity, visibility, node) in markers.iter(world) {
			let owner = std::iter::successors(Some(entity), |e| {
				world.get::<ChildOf>(*e).map(ChildOf::parent)
			})
			.find_map(|parent| world.get::<GalleryChoice>(parent))
			.context("status must belong to a gallery row")?;
			let active = owner.saved_id() == Some(id);
			assert_eq!(*visibility == Visibility::Inherited, active);
			assert_eq!(node.display == Display::Flex, active);
		}
	}
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn pad_a_selects_the_highlighted_character() -> Result<()> {
	let (mut app, root, jeff, roamer) = two_character_app()?;
	assert_eq!(active_id(&app), Some(jeff));
	tap_pad(&mut app, GamepadButton::DPadDown)?;
	tap_pad(&mut app, GamepadButton::South)?;
	assert_eq!(active_id(&app), Some(roamer));
	assert!(count::<RequestShowCharacter>(&mut app) == 0);
	assert!(!delete_open(&app));
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn pad_b_leaves_the_gallery() -> Result<()> {
	let (mut app, root, _, _) = two_character_app()?;
	tap_pad(&mut app, GamepadButton::East)?;
	assert!(count::<RequestShowHome>(&mut app) >= 1);
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn pad_x_edits_the_highlighted_character() -> Result<()> {
	let (mut app, root, jeff, roamer) = two_character_app()?;
	tap_pad(&mut app, GamepadButton::DPadDown)?;
	tap_pad(&mut app, GamepadButton::West)?;
	let editing = app.world().get_resource::<EditingCharacter>().context("edit should open")?;
	assert_eq!(editing.id, roamer);
	assert!(count::<RequestShowCharacter>(&mut app) >= 1);
	assert_eq!(active_id(&app), Some(jeff));
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn pad_select_opens_delete_and_b_cancels_without_deleting() -> Result<()> {
	let (mut app, root, jeff, _) = two_character_app()?;
	tap_pad(&mut app, GamepadButton::Select)?;
	assert!(delete_open(&app));
	assert!(root.character_path(jeff).is_file());
	tap_pad(&mut app, GamepadButton::East)?;
	assert!(!delete_open(&app));
	assert!(root.character_path(jeff).is_file());
	assert_eq!(character_persist::load_active(&root), Some(jeff));
	assert_eq!(active_id(&app), Some(jeff));
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn pad_select_confirm_deletes_the_highlighted_character() -> Result<()> {
	let (mut app, root, jeff, roamer) = two_character_app()?;
	tap_pad(&mut app, GamepadButton::Select)?;
	assert!(delete_open(&app));
	tap_pad(&mut app, GamepadButton::DPadDown)?;
	tap_pad(&mut app, GamepadButton::South)?;
	assert!(!delete_open(&app));
	assert!(!root.character_path(jeff).is_file());
	assert!(root.character_path(roamer).is_file());
	assert_eq!(character_persist::load_active(&root), Some(roamer));
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn keyboard_bindings_match_pad_select_back_edit_and_delete() -> Result<()> {
	let (mut app, root, _jeff, roamer) = two_character_app()?;
	tap_key(&mut app, KeyCode::ArrowDown);
	tap_key(&mut app, KeyCode::Enter);
	assert_eq!(active_id(&app), Some(roamer));
	tap_key(&mut app, KeyCode::KeyE);
	let editing = app.world().get_resource::<EditingCharacter>().context("E edits")?;
	assert_eq!(editing.id, roamer);
	std::fs::remove_dir_all(&root.path)?;

	let (mut app, root, _, _) = two_character_app()?;
	tap_key(&mut app, KeyCode::Escape);
	assert!(count::<RequestShowHome>(&mut app) >= 1);
	std::fs::remove_dir_all(&root.path)?;

	let (mut app, root, jeff, _) = two_character_app()?;
	tap_key(&mut app, KeyCode::Delete);
	assert!(delete_open(&app));
	assert!(root.character_path(jeff).is_file());
	tap_key(&mut app, KeyCode::Escape);
	assert!(!delete_open(&app));
	assert!(root.character_path(jeff).is_file());
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn pad_start_creates_a_character_without_selecting() -> Result<()> {
	let (mut app, root, jeff, _) = two_character_app()?;
	tap_pad(&mut app, GamepadButton::Start)?;
	assert!(count::<RequestShowCreateCharacter>(&mut app) >= 1);
	assert_eq!(active_id(&app), Some(jeff));
	assert!(!delete_open(&app));
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn keyboard_n_creates_a_character_and_enter_still_selects() -> Result<()> {
	let (mut app, root, jeff, _) = two_character_app()?;
	tap_key(&mut app, KeyCode::KeyN);
	assert!(count::<RequestShowCreateCharacter>(&mut app) >= 1);
	assert_eq!(active_id(&app), Some(jeff));
	std::fs::remove_dir_all(&root.path)?;

	let (mut app, root, _, roamer) = two_character_app()?;
	tap_key(&mut app, KeyCode::ArrowDown);
	tap_key(&mut app, KeyCode::Enter);
	assert_eq!(active_id(&app), Some(roamer));
	assert_eq!(count::<RequestShowCreateCharacter>(&mut app), 0);
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn empty_roster_only_offers_create_and_back() -> Result<()> {
	let (mut app, root) = empty_gallery_app()?;
	assert_eq!(prompt_visibility(&mut app, GalleryPromptKind::Edit)?, Visibility::Hidden);
	assert_eq!(prompt_visibility(&mut app, GalleryPromptKind::Delete)?, Visibility::Hidden);
	assert_eq!(prompt_visibility(&mut app, GalleryPromptKind::Create)?, Visibility::Inherited);
	assert_eq!(prompt_visibility(&mut app, GalleryPromptKind::Select)?, Visibility::Hidden);
	tap_pad(&mut app, GamepadButton::Start)?;
	assert!(count::<RequestShowCreateCharacter>(&mut app) >= 1);
	assert!(!delete_open(&app));
	std::fs::remove_dir_all(&root.path)?;

	let (mut app, root) = empty_gallery_app()?;
	tap_key(&mut app, KeyCode::KeyN);
	assert!(count::<RequestShowCreateCharacter>(&mut app) >= 1);
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn gallery_wheel_spawns_one_figure_per_saved_character() -> Result<()> {
	let (mut app, root, jeff, roamer) = two_character_app()?;
	let mut figures: Vec<_> = app
		.world_mut()
		.query::<&GalleryLineupFigure>()
		.iter(app.world())
		.map(|figure| (figure.ordinal, figure.id))
		.collect();
	figures.sort_by_key(|(ordinal, _)| *ordinal);
	assert_eq!(figures, vec![(0, jeff), (1, roamer)]);
	assert_eq!(count::<RotaryPortrait>(&mut app), 2);
	std::fs::remove_dir_all(&root.path)?;

	let (mut app, root) = empty_gallery_app()?;
	assert_eq!(count::<GalleryLineupFigure>(&mut app), 0);
	assert_eq!(count::<RotaryPortrait>(&mut app), 0);
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn gallery_wheel_omits_the_track_disc() -> Result<()> {
	let (mut app, root, _, _) = two_character_app()?;
	let mut fills = app.world_mut().query::<&BackgroundColor>();
	assert!(!fills.iter(app.world()).any(|color| RotaryCard::is_removed_track_fill(color.0)));
	let mut tracks = app.world_mut().query::<(&BackgroundColor, &UiTransform)>();
	assert!(!tracks.iter(app.world()).any(|(color, transform)| {
		RotaryCard::is_track_transform(transform) && color.0.alpha() > 0.0
	}));
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn gallery_labels_sit_under_each_character() -> Result<()> {
	let (mut app, root, _, _) = two_character_app()?;
	let portraits: Vec<_> = app
		.world_mut()
		.query::<(Entity, &RotaryPortrait)>()
		.iter(app.world())
		.map(|(entity, portrait)| (portrait.ordinal, entity))
		.collect();
	let captions: Vec<_> = app
		.world_mut()
		.query::<(Entity, &RotaryCaption)>()
		.iter(app.world())
		.map(|(entity, caption)| (caption.ordinal, entity))
		.collect();
	assert_eq!(portraits.len(), 2);
	assert_eq!(captions.len(), 2);
	for ordinal in [0, 1] {
		let portrait = portraits
			.iter()
			.find(|(slot, _)| *slot == ordinal)
			.map(|(_, entity)| *entity)
			.context("portrait")?;
		let caption = captions
			.iter()
			.find(|(slot, _)| *slot == ordinal)
			.map(|(_, entity)| *entity)
			.context("caption")?;
		let parent = app.world().get::<ChildOf>(portrait).context("portrait parent")?.parent();
		assert_eq!(app.world().get::<ChildOf>(caption).context("caption parent")?.parent(), parent);
		let node = app.world().get::<Node>(parent).context("card column")?;
		assert_eq!(node.flex_direction, FlexDirection::Column);
		assert_eq!(node.justify_content, JustifyContent::FlexEnd);
		assert_eq!(node.align_items, AlignItems::Center);
		let children = app.world().get::<Children>(parent).context("card children")?;
		let portrait_at =
			children.iter().position(|child| child == portrait).context("portrait idx")?;
		let caption_at =
			children.iter().position(|child| child == caption).context("caption idx")?;
		assert!(
			portrait_at < caption_at,
			"portrait {portrait_at} must sit above the label {caption_at}"
		);
	}
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}

#[test]
fn a_selects_and_view_does_not_delete_without_a_saved_row() -> Result<()> {
	let (mut app, root) = empty_gallery_app()?;
	tap_pad(&mut app, GamepadButton::Select)?;
	assert!(!delete_open(&app));
	tap_pad(&mut app, GamepadButton::South)?;
	assert_eq!(count::<RequestShowCreateCharacter>(&mut app), 0);
	std::fs::remove_dir_all(&root.path)?;
	Ok(())
}
