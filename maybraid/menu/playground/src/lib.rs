//! Command-driven playground for Maybraid HUD menu screens.

pub mod character;
pub mod commands;
mod delete_prompt;
mod drop_prompt;
mod leave_prompt;
mod loading_demo;
mod preview;
mod session;
mod ui;
mod weapon_gallery;

#[cfg(test)]
mod gallery_input_tests;

pub use character::{
	request_show_character, CharacterEditBaseline, CharacterMenuState, CharacterScreen,
	CharacterScreenPlugin, RequestShowCharacter,
};
pub use commands::{PlaygroundCommand, PLAYGROUND_CLI_NAME};
pub use drop_prompt::CharacterDropPrompt;
pub use game_commands::command::PendingStartupCommand;
pub use leave_prompt::CharacterLeavePrompt;
pub use preview::{
	CharacterPreviewLight, CharacterPreviewPlugin, CharacterPreviewRoot, GalleryLineupFigure,
};
pub use session::{
	end_character_editor, leave_character_editor, save_editing_character, ActiveCharacter,
	CharacterEditorReturn, CharacterSession, CharacterSessionPlugin, EditingCharacter,
	RequestEditCharacter,
};
pub use weapon_gallery::{request_show_weapons, WeaponGalleryPlugin, WeaponGalleryScreen};

use bevy::prelude::*;
use camera_controls::look::{CameraLookConfig, CameraLookPlugin};
use character_creation_menus::MenuEvent;
use characters::{CharacterHostsPlugin, StandaloneCharacterMaterialRefPlugin};
use characters_playground::camera;
use game_commands::command::{CommandConsoleOutput, GameCommandPlugin};
use game_commands::ui::GameCommandDrawerConfig;
use lod::LodViewer;
use maybraid_character_ui_menu_renderer::CharacterMenuEvent;
use maybraid_menu_controller::MenuControllerPlugin;
use maybraid_virtual_pad_controller::VirtualPadPlugin;
use menu_components::MenuNavPad;
use menu_components::{consume_screen_back, MenuModalStack, ScreenBackPressed, TextMenuSystems};
use menu_screens::{
	cancel_pending_create, request_show_gallery, request_show_home, request_show_in_game,
	request_show_in_game_settings, CreateCharacterPlugin, GalleryChoice, GalleryScreen,
	HomeMenuChoice, HomeScreen, HomeScreenPlugin, InGameMenuChoice, InGameScreenPlugin,
	InGameSettingsChoice, InGameSettingsScreen, LoadingScreenPlugin, LoadingScreenSystems,
	SpinRevealScreen,
};

pub struct MenuPlaygroundPlugin;

impl Plugin for MenuPlaygroundPlugin {
	fn build(&self, app: &mut App) {
		app.add_plugins(
			GameCommandPlugin::<PlaygroundCommand>::with_config(ui::ui_config())
				.with_drawer_config(GameCommandDrawerConfig {
					open_at_start: false,
					toggle_keys: vec![KeyCode::F1, KeyCode::KeyY],
					..default()
				}),
		)
		.add_plugins(StandaloneCharacterMaterialRefPlugin)
		.add_plugins(CharacterHostsPlugin)
		.add_plugins(CameraLookPlugin::new(CameraLookConfig {
			enabled_at_start: false,
			toggle_keys: Vec::new(),
			..CameraLookConfig::default()
		}))
		.add_plugins(VirtualPadPlugin::default())
		.add_plugins((
			HomeScreenPlugin,
			InGameScreenPlugin,
			LoadingScreenPlugin,
			CreateCharacterPlugin,
			CharacterSessionPlugin,
			CharacterScreenPlugin,
			CharacterPreviewPlugin,
			WeaponGalleryPlugin,
			MenuControllerPlugin,
		))
		.add_systems(
			Startup,
			(camera::setup_camera, add_lod_viewer_to_camera.after(camera::setup_camera)),
		)
		.add_systems(
			Update,
			(
				camera::camera_controller.run_if(character_screen_closed),
				echo_home_choice,
				echo_in_game_choice,
				echo_in_game_settings_choice,
				echo_character_menu,
				echo_gallery_choice,
				editor_back
					.after(TextMenuSystems::Navigate)
					.after(maybraid_controllers_core::PadDeliverySystems),
				loading_demo::run_loading_demo.before(LoadingScreenSystems::Apply),
				ui::sync_command_status_text.before(game_commands::ui::update_debug_ui),
			),
		);
	}
}

fn add_lod_viewer_to_camera(
	mut commands: Commands,
	cameras: Query<Entity, (With<Camera3d>, Without<LodViewer>)>,
) {
	for entity in &cameras {
		commands.entity(entity).insert(LodViewer);
	}
}

fn character_screen_closed(
	screens: Query<
		(),
		Or<(With<CharacterScreen>, With<SpinRevealScreen>, With<HomeScreen>, With<GalleryScreen>)>,
	>,
) -> bool {
	screens.is_empty()
}

fn echo_home_choice(
	mut choices: MessageReader<HomeMenuChoice>,
	mut console: ResMut<CommandConsoleOutput>,
	mut commands: Commands,
) {
	for choice in choices.read() {
		console.0 = format!("home: {}", choice.label());
		if *choice == HomeMenuChoice::Characters {
			request_show_gallery(&mut commands);
		}
	}
}

fn echo_in_game_choice(
	mut choices: MessageReader<InGameMenuChoice>,
	active: Option<Res<ActiveCharacter>>,
	mut edits: MessageWriter<crate::RequestEditCharacter>,
	mut console: ResMut<CommandConsoleOutput>,
	mut commands: Commands,
) {
	for choice in choices.read() {
		console.0 = format!("in-game: {}", choice.label());
		match *choice {
			InGameMenuChoice::Settings => request_show_in_game_settings(&mut commands),
			InGameMenuChoice::Character => {
				if let Some(active) = active.as_ref() {
					edits.write(crate::RequestEditCharacter {
						id: active.id,
						return_to: crate::CharacterEditorReturn::InGame,
						inventory: None,
						lubikans: None,
					});
				}
			}
			_ => {}
		}
	}
}

fn echo_in_game_settings_choice(
	mut choices: MessageReader<InGameSettingsChoice>,
	mut console: ResMut<CommandConsoleOutput>,
) {
	for choice in choices.read() {
		console.0 = format!("in-game settings: {}", choice.label());
	}
}

fn echo_character_menu(
	mut events: MessageReader<CharacterMenuEvent<MenuEvent>>,
	menu_state: Res<CharacterMenuState>,
	mut console: ResMut<CommandConsoleOutput>,
) {
	for event in events.read() {
		match event {
			CharacterMenuEvent::Menu(_) => {
				console.0 = format!("character: {}", menu_state.0.species.value.label());
			}
			CharacterMenuEvent::CameraFocus(focus) => {
				console.0 = format!("character focus: {focus:?}");
			}
		}
	}
}

fn echo_gallery_choice(
	mut choices: MessageReader<GalleryChoice>,
	mut console: ResMut<CommandConsoleOutput>,
) {
	for choice in choices.read() {
		console.0 = match choice {
			GalleryChoice::New => String::from("gallery: create a character"),
			GalleryChoice::Delete => String::from("gallery: delete selected character"),
			GalleryChoice::Select(id) => format!("gallery: {}", id.to_hex()),
		};
	}
}

/// Back on every screen except the character editor, whose leave prompt owns it.
fn editor_back(
	mut commands: Commands,
	nav: Res<MenuNavPad>,
	stack: Res<MenuModalStack>,
	mut backs: MessageReader<ScreenBackPressed>,
	return_to: Option<Res<CharacterEditorReturn>>,
	character: Query<(), With<CharacterScreen>>,
	spin: Query<(), With<SpinRevealScreen>>,
	gallery: Query<(), With<GalleryScreen>>,
	weapons: Query<(), With<WeaponGalleryScreen>>,
	settings: Query<&InGameSettingsScreen>,
) {
	if !consume_screen_back(&nav, &stack, &mut backs) {
		return;
	}
	if let Ok(screen) = settings.single() {
		if !screen.request_parent(&mut commands) {
			request_show_in_game(&mut commands);
		}
		return;
	}
	if !character.is_empty() {
		// Leave without writing; [`save_editing_character`] is Save-only.
		leave_character_editor(&mut commands, return_to.as_deref().copied());
		return;
	}
	if !spin.is_empty() {
		cancel_pending_create(&mut commands);
		request_show_gallery(&mut commands);
		return;
	}
	if !gallery.is_empty() {
		request_show_home(&mut commands);
		return;
	}
	if !weapons.is_empty() {
		request_show_home(&mut commands);
	}
}

#[cfg(test)]
mod tests {
	use super::editor_back;
	use crate::character::CharacterScreen;
	use crate::leave_prompt::{CharacterLeavePrompt, CharacterLeavePromptPlugin};
	use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
	use bevy::input::{ButtonState, InputPlugin, InputSystems};
	use bevy::prelude::*;
	use maybraid_menu_controller::{
		dispatch, InputRouter, MenuController, MenuNavCapture, RoutingEvent,
	};
	use maybraid_virtual_pad_controller::{
		produce::keyboard::KeyboardPad, PadButton, PrimaryVirtualPad, VirtualPadController,
		VirtualPadEvent, VirtualPadSystems,
	};
	use menu_components::MenuNavPad;
	use menu_components::{
		HudMenu, HudMenuItem, MenuComponentsPlugin, ShortTextField, ShortTextKey, ShortTextModal,
		TextMenuSystems,
	};
	use menu_screens::RequestShowGallery;

	/// Physical pad buttons held this frame.
	#[derive(Resource, Default)]
	struct HeldPad(Vec<PadButton>);

	/// Exercise the real value mapping and source-owned held state without installing HID.
	fn produce_fixture_frame(
		held: Res<HeldPad>,
		keyboard: Res<ButtonInput<KeyCode>>,
		primary: Res<PrimaryVirtualPad>,
		mut sources: Query<&mut VirtualPadController>,
		mut sequence: Local<u64>,
		mut events: MessageWriter<VirtualPadEvent>,
	) {
		let Ok(mut source) = sources.get_mut(primary.0) else {
			return;
		};
		let policy = source.policy;
		let config = source.config.clone();
		source.pad.begin_frame();
		for button in &held.0 {
			source.pad.hold_digital(*button);
		}
		KeyboardPad::apply(&keyboard, policy, &mut source.pad);
		if policy.suppress_gameplay() {
			source.pad.suppress_gameplay();
		}
		source.pad.apply_trigger_digital(config.trigger_press_threshold);
		source.pad.finish_digital();
		source.pad.tick_holds(1.0 / 60.0);
		*sequence += 1;
		events.write(VirtualPadEvent {
			source: primary.0,
			sequence: *sequence,
			delta: std::time::Duration::from_secs_f32(1.0 / 60.0),
			pad: source.pad.clone(),
		});
	}

	fn editor_app() -> App {
		let mut app = App::new();
		maybraid_controllers_core::register_controllers_core(&mut app);
		let source = app
			.world_mut()
			.spawn(maybraid_virtual_pad_controller::VirtualPadController::new(Default::default()))
			.id();
		app.insert_resource(maybraid_virtual_pad_controller::PrimaryVirtualPad(source));
		app.add_observer(dispatch::interpret_menu_pad);
		app.add_plugins((
			MinimalPlugins,
			AssetPlugin::default(),
			InputPlugin,
			bevy::window::WindowPlugin { primary_window: None, ..default() },
		))
		.init_asset::<Font>()
		.init_asset::<Image>()
		.init_resource::<HeldPad>()
		.init_resource::<MenuNavPad>()
		.init_resource::<InputRouter>()
		.init_resource::<Messages<RoutingEvent>>()
		.init_resource::<MenuNavCapture>()
		.init_resource::<bevy::picking::hover::HoverMap>()
		.init_resource::<crate::CharacterMenuState>()
		.insert_resource(character_persist::SaveRoot::at(
			std::env::temp_dir().join(format!("maybraid-editor-back-{}", std::process::id())),
		))
		.add_plugins((MenuComponentsPlugin, CharacterLeavePromptPlugin))
		.add_plugins(menu_screens::MenuInputPlugin)
		.configure_sets(
			PreUpdate,
			(
				VirtualPadSystems::Produce,
				VirtualPadSystems::Derive.after(VirtualPadSystems::Produce),
			),
		)
		.add_systems(
			PreUpdate,
			(
				maybraid_menu_controller::primary::sync_primary_menu_host,
				maybraid_menu_controller::primary::sync_text_menu_capture,
			)
				.chain()
				.before(maybraid_controllers_core::PadPolicySystems),
		)
		.add_systems(
			PreUpdate,
			produce_fixture_frame.in_set(VirtualPadSystems::Produce).after(InputSystems),
		)
		.add_systems(
			Update,
			maybraid_menu_controller::primary::clear_primary_menu_frame
				.before(maybraid_controllers_core::PadDeliverySystems),
		)
		.configure_sets(
			Update,
			menu_components::PrimaryMenuFrameSystems
				.after(maybraid_controllers_core::PadDeliverySystems),
		)
		.add_systems(
			Update,
			(
				dispatch::refresh_menu_focus
					.in_set(maybraid_controllers_core::CaptureResolveSystems)
					.after(menu_components::MenuModalSystems::Sync),
				editor_back
					.after(TextMenuSystems::Navigate)
					.after(maybraid_controllers_core::PadDeliverySystems),
			),
		);
		let screen = app.world_mut().spawn((CharacterScreen, MenuController::default())).id();
		let menu = app.world_mut().spawn((HudMenu::new(1), ChildOf(screen))).id();
		app.world_mut().spawn((
			HudMenuItem { index: 0, menu },
			ShortTextKey("name"),
			ShortTextField { value: String::new(), max_len: 16, editing: false },
			ChildOf(menu),
		));
		app.update();
		app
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

	/// Press for one frame, release, then let a few frames settle.
	fn tap(app: &mut App, button: PadButton, key_code: Option<KeyCode>) {
		app.world_mut().resource_mut::<HeldPad>().0 = vec![button];
		if let Some(key_code) = key_code {
			key(app, key_code, ButtonState::Pressed);
		}
		app.update();
		app.world_mut().resource_mut::<HeldPad>().0.clear();
		if let Some(key_code) = key_code {
			key(app, key_code, ButtonState::Released);
		}
		for _ in 0..4 {
			app.update();
		}
	}

	fn left_editor(app: &mut App) -> bool {
		let gallery = app
			.world_mut()
			.query_filtered::<(), With<RequestShowGallery>>()
			.iter(app.world())
			.next()
			.is_some();
		gallery || app.world().resource::<CharacterLeavePrompt>().is_open()
	}

	fn open_keyboard(app: &mut App) {
		tap(app, PadButton::A, None);
		assert!(app.world().resource::<ShortTextModal>().is_open(), "A opens the name keyboard");
		assert!(!left_editor(app));
	}

	#[test]
	fn pad_b_on_the_name_keyboard_only_closes_the_keyboard() {
		let mut app = editor_app();
		open_keyboard(&mut app);
		tap(&mut app, PadButton::B, None);
		assert!(!app.world().resource::<ShortTextModal>().is_open());
		assert!(!left_editor(&mut app));
	}

	#[test]
	fn start_on_the_name_keyboard_only_submits() {
		let mut app = editor_app();
		open_keyboard(&mut app);
		tap(&mut app, PadButton::Start, None);
		assert!(!app.world().resource::<ShortTextModal>().is_open());
		assert!(!left_editor(&mut app));
	}

	#[derive(Resource, Default)]
	struct ActorModalEdges(Vec<PadButton>);

	fn record_actor_modal_edges(
		event: On<maybraid_controllers_core::ActorPadEvent>,
		mut edges: ResMut<ActorModalEdges>,
	) {
		for button in [PadButton::B, PadButton::Start] {
			if event.input.payload().frame.pad.just_pressed(button) {
				edges.0.push(button);
			}
		}
	}

	#[test]
	fn primary_modal_back_and_start_finish_in_the_delivery_frame_without_actor_edges() {
		for button in [PadButton::B, PadButton::Start] {
			let mut app = editor_app();
			open_keyboard(&mut app);
			app.init_resource::<ActorModalEdges>().add_observer(record_actor_modal_edges);
			let source = maybraid_controllers_core::InputSource::virtual_pad(
				app.world().resource::<PrimaryVirtualPad>().0,
			);
			let actor =
				maybraid_controllers_core::ActorTarget::new(app.world_mut().spawn_empty().id());
			app.world_mut().resource_mut::<InputRouter>().assign_actor(source, actor);
			app.world_mut().resource_mut::<HeldPad>().0 = vec![button];
			app.update();
			assert!(
				!app.world().resource::<ShortTextModal>().is_open(),
				"{button:?} must finish in the delivery frame"
			);
			assert!(app.world().resource::<ActorModalEdges>().0.is_empty());
			assert!(!left_editor(&mut app));
		}
	}

	#[test]
	fn typing_then_b_on_the_name_keyboard_only_closes_the_keyboard() {
		let mut app = editor_app();
		open_keyboard(&mut app);
		tap(&mut app, PadButton::A, None);
		tap(&mut app, PadButton::A, None);
		assert!(app.world().resource::<ShortTextModal>().is_open(), "A types on the keypad");
		tap(&mut app, PadButton::B, None);
		assert!(!app.world().resource::<ShortTextModal>().is_open());
		assert!(!left_editor(&mut app));
	}

	/// Real presses span several frames; the pad gate drops while the keyboard
	/// closes and must not turn the still-held button into a second press.
	fn hold(app: &mut App, button: PadButton) {
		app.world_mut().resource_mut::<HeldPad>().0 = vec![button];
		for _ in 0..30 {
			app.update();
		}
		app.world_mut().resource_mut::<HeldPad>().0.clear();
		for _ in 0..4 {
			app.update();
		}
	}

	#[test]
	fn held_b_on_the_name_keyboard_only_closes_the_keyboard() {
		let mut app = editor_app();
		open_keyboard(&mut app);
		hold(&mut app, PadButton::B);
		assert!(!app.world().resource::<ShortTextModal>().is_open());
		assert!(!left_editor(&mut app));
	}

	#[test]
	fn held_start_on_the_name_keyboard_only_submits() {
		let mut app = editor_app();
		open_keyboard(&mut app);
		hold(&mut app, PadButton::Start);
		assert!(!app.world().resource::<ShortTextModal>().is_open());
		assert!(!left_editor(&mut app));
	}

	#[test]
	fn key_b_on_the_name_keyboard_does_not_back() {
		let mut app = editor_app();
		open_keyboard(&mut app);
		key(&mut app, KeyCode::KeyB, ButtonState::Pressed);
		app.update();
		key(&mut app, KeyCode::KeyB, ButtonState::Released);
		for _ in 0..4 {
			app.update();
		}
		assert!(app.world().resource::<ShortTextModal>().is_open(), "B types; Escape backs");
		assert!(!left_editor(&mut app));
	}

	#[test]
	fn wasd_on_the_name_keyboard_does_not_steer_the_pad() -> anyhow::Result<()> {
		let mut app = editor_app();
		open_keyboard(&mut app);
		for key_code in [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD] {
			key(&mut app, key_code, ButtonState::Pressed);
		}
		app.update();
		let primary = app.world().resource::<PrimaryVirtualPad>();
		let source = app
			.world()
			.get::<VirtualPadController>(primary.0)
			.ok_or_else(|| anyhow::anyhow!("primary source"))?;
		let pad = &source.pad;
		assert_eq!(pad.move_stick, Vec2::ZERO);
		assert_eq!(pad.dpad, Vec2::ZERO);
		assert!(app.world().resource::<ShortTextModal>().is_open());
		assert!(!left_editor(&mut app));
		Ok(())
	}

	#[test]
	fn escape_on_the_name_keyboard_only_closes_the_keyboard() {
		let mut app = editor_app();
		open_keyboard(&mut app);
		tap(&mut app, PadButton::B, Some(KeyCode::Escape));
		assert!(!app.world().resource::<ShortTextModal>().is_open());
		assert!(!left_editor(&mut app));
	}
}
