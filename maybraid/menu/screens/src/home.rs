//! Maybraid home screen: the Sun and the available destinations.

use bevy::prelude::*;
use bevy::scene::prelude::{bsn, Scene};
use bevy::text::FontSourceTemplate;
use bevy::ui_widgets::Button;
use character_model_user::list_summaries;
use character_persist::SaveRoot;
use item_icons::RequestPruneItemIconCache;
use maybraid_menu_controller::MenuController;
use menu_components::single_select::{republish_menu_activate, MenuFocus};
use menu_components::theme::{RIVER_GOLD, RIVER_PAPER, RIVER_RULE, RIVER_TITLE};
use menu_components::{TextMenu, TextMenuItem, TextMenuItemLabel, TextMenuPlugin};

use crate::input::add_menu_input;
use crate::show::{add_menu_show_systems, MenuScreens, MenuShowRequest};
use crate::MenuScreen;

/// Queue a home-screen spawn (despawns any existing home UI first).
#[derive(Component, Debug, Clone, Copy)]
#[require(MenuShowRequest = MenuShowRequest::next())]
pub struct RequestShowHome;

/// Marker on the spawned home-screen root.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct HomeScreen;

/// Home destinations. Each pickable row stamps this as a component.
///
/// In-screen: [`MenuFocus<Self>`] / [`menu_components::MenuActivate<Self>`] bubble
/// to this root. Outside the screen: [`republish_menu_activate`] copies activate
/// as a [`Message`].
#[derive(Clone, Copy, Debug, Default, Message, Component, PartialEq, Eq)]
pub enum HomeMenuChoice {
	#[default]
	Discovery,
	Reliquary,
	Characters,
	TrainingGround,
	Settings,
}

impl HomeMenuChoice {
	pub const ALL: [Self; 5] =
		[Self::Discovery, Self::Reliquary, Self::Characters, Self::TrainingGround, Self::Settings];

	pub fn label(self) -> &'static str {
		match self {
			Self::Discovery => "Discovery",
			Self::Reliquary => "Reliquary",
			Self::Characters => "Characters",
			Self::TrainingGround => "Training Ground",
			Self::Settings => "Settings",
		}
	}

	// The menu and its input indices come from the same list. A fresh save
	// starts on Characters, a returning player can go straight to Discovery.
	fn available(has_characters: bool) -> impl Iterator<Item = Self> {
		Self::ALL.into_iter().filter(move |choice| match choice {
			Self::Reliquary | Self::TrainingGround => false,
			Self::Discovery => has_characters,
			Self::Characters | Self::Settings => true,
		})
	}

	fn destination(self, index: usize) -> impl Scene + 'static {
		let label = self.label();
		let marker = if index == 0 { Visibility::Inherited } else { Visibility::Hidden };
		let children: Vec<Box<dyn Scene>> = vec![
			Box::new(bsn! {
				~{SunCursor(self)}
				~{marker}
				Node { position_type: PositionType::Absolute, left: vw(-2.0), width: vw(0.83), height: vw(0.83) }
				~{UiTransform { rotation: Rot2::degrees(45.), ..default() }}
				BackgroundColor(RIVER_GOLD)
				Pickable::IGNORE
			}),
			Box::new(bsn! {
				~{Text::new(label)}
				TextMenuItemLabel
				TextFont { font: FontSourceTemplate::Handle(RIVER_TITLE), font_size: FontSize::Vw(2.12) }
				TextColor(RIVER_PAPER)
				Pickable::IGNORE
			}),
		];
		bsn! {
			Button
			~{bevy::picking::hover::Hovered::default()}
			~{TextMenuItem::yellow(index)}
			~{self}
			Node {
				align_items: AlignItems::Center, padding: UiRect::vertical(vw(0.9)),
				width: percent(100), border: UiRect::bottom(px(1)),
			}
			~{BorderColor::all(RIVER_RULE.with_alpha(0.22))}
			Children [ {children} ]
		}
	}
}

#[derive(Component, Default, Clone, Copy)]
struct SunCursor(HomeMenuChoice);

fn roster_has_characters(save_root: Option<&SaveRoot>) -> bool {
	save_root.is_some_and(|root| !list_summaries(root).is_empty())
}

impl HomeScreen {
	pub fn scene(has_characters: bool) -> impl Scene + 'static {
		let mut rows: Vec<Box<dyn Scene>> = HomeMenuChoice::available(has_characters)
			.enumerate()
			.map(|(i, choice)| Box::new(choice.destination(i)) as Box<dyn Scene>)
			.collect();
		let count = rows.len();
		// Keep the wordmark clear of the outer stones on smaller displays.
		rows.insert(
			0,
			Box::new(bsn! {
				~{Text::new("Maybraid")}
				TextFont { font: FontSourceTemplate::Handle(RIVER_TITLE), font_size: FontSize::Vw(5.0) }
				TextColor(RIVER_PAPER)
				Node { margin: UiRect::bottom(px(16)) }
				Pickable::IGNORE
			}),
		);
		rows.insert(
			1,
			Box::new(bsn! {
				BackgroundColor(RIVER_RULE)
				Node { width: percent(100), height: px(1), margin: UiRect::bottom(px(8)) }
				Pickable::IGNORE
			}),
		);
		bsn! {
			HomeScreen
			MenuScreen
			MenuController::default()
			Node {
				width: percent(100),
				height: percent(100),
				align_items: AlignItems::Center,
				padding: UiRect::left(percent(10)),
			}
			Pickable::IGNORE
			on(sync_sun_cursor)
			on(republish_menu_activate::<HomeMenuChoice>)
			Children [
				~{TextMenu::new(count)}
				Node { flex_direction: FlexDirection::Column, align_items: AlignItems::FlexStart }
				Children [ {rows} ]
			]
		}
	}
}

pub fn request_show_home(commands: &mut Commands) {
	commands.spawn(RequestShowHome);
	commands.spawn(RequestPruneItemIconCache);
}

pub struct HomeScreenPlugin;

impl Plugin for HomeScreenPlugin {
	fn build(&self, app: &mut App) {
		add_menu_input(app);
		app.add_plugins(TextMenuPlugin::<HomeMenuChoice>::default());
		add_menu_show_systems(app, apply_show_home);
	}
}

fn apply_show_home(
	mut commands: Commands,
	requests: Query<(), With<RequestShowHome>>,
	screens: MenuScreens,
	save_root: Option<Res<SaveRoot>>,
) {
	if screens.take(&mut commands, &requests).is_none() {
		return;
	}
	let has_characters = roster_has_characters(save_root.as_deref());
	commands.spawn_scene(HomeScreen::scene(has_characters));
}

fn sync_sun_cursor(
	focus: On<MenuFocus<HomeMenuChoice>>,
	mut markers: Query<(&SunCursor, &mut Visibility)>,
) {
	for (cursor, mut visibility) in &mut markers {
		*visibility = if cursor.0 == focus.event().choice {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
}

#[cfg(test)]
mod tests {
	use super::{roster_has_characters, HomeMenuChoice};

	#[test]
	fn fresh_roster_starts_on_characters() {
		use HomeMenuChoice::*;
		assert_eq!(HomeMenuChoice::available(false).collect::<Vec<_>>(), [Characters, Settings]);
	}

	#[test]
	fn returning_player_starts_on_discovery() {
		use HomeMenuChoice::*;
		assert_eq!(
			HomeMenuChoice::available(true).collect::<Vec<_>>(),
			[Discovery, Characters, Settings]
		);
	}

	#[test]
	fn missing_save_root_is_an_empty_roster() {
		assert!(!roster_has_characters(None));
	}

	#[test]
	fn showing_home_also_requests_an_icon_cache_prune() {
		let mut world = bevy::prelude::World::new();
		let mut commands = world.commands();
		super::request_show_home(&mut commands);
		world.flush();
		assert_eq!(world.query::<&super::RequestShowHome>().iter(&world).count(), 1);
		assert_eq!(world.query::<&item_icons::RequestPruneItemIconCache>().iter(&world).count(), 1);
	}
}
