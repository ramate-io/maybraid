//! Character gallery: pick a saved character or start a new one.

use bevy::prelude::*;
use bevy::scene::prelude::{bsn, Scene};
use character_model_user::{list_summaries, CharacterSummary};
use character_persist::{load_active, CharacterId, SaveRoot};
use maybraid_menu_controller::MenuController;
use menu_components::single_select::republish_menu_activate;
use menu_components::{
	gallery_action_prompts_scene, GalleryHudMenu, GalleryPromptKind, InputPromptDevice,
	MenuBackRequested, MenuNav, MenuNavImpulse, MenuObjectiveKind, RotaryMenu, ScreenBackPressed,
	ScreenEditPressed, TextCursorRow, TextMenu, TextMenuItem, TextMenuPlugin,
};

use crate::input::add_menu_input;
use crate::show::{add_menu_show_systems, MenuScreens, MenuShowRequest};
use crate::MenuScreen;

/// Queue a gallery spawn (despawns any existing menu screen first).
#[derive(Component, Debug, Clone, Copy)]
#[require(MenuShowRequest = MenuShowRequest::next())]
pub struct RequestShowGallery;

/// Marker on the spawned gallery root.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct GalleryScreen;

/// Gallery destinations. Each pickable row stamps this as a component.
#[derive(Clone, Copy, Debug, Default, Message, Component, PartialEq, Eq)]
pub enum GalleryChoice {
	/// Not a roster row. Footer Start / **N** emit this to open the editor.
	#[default]
	New,
	Select(CharacterId),
	/// Not a roster row. Footer Delete / pad View emit this to open confirmation.
	Delete,
}

impl GalleryChoice {
	pub fn saved_id(self) -> Option<CharacterId> {
		match self {
			Self::Select(id) => Some(id),
			Self::New | Self::Delete => None,
		}
	}
}

pub fn request_show_gallery(commands: &mut Commands) {
	commands.spawn(RequestShowGallery);
}

pub struct GalleryScreenPlugin;

impl Plugin for GalleryScreenPlugin {
	fn build(&self, app: &mut App) {
		add_menu_input(app);
		app.add_plugins(TextMenuPlugin::<GalleryChoice>::default());
		add_menu_show_systems(app, apply_show_gallery);
		app.add_observer(emit_gallery_prompt_on_click)
			.add_observer(browse_gallery)
			.add_systems(Update, sync_gallery_character_prompts)
			.add_systems(PostUpdate, sync_position);
	}
}

fn apply_show_gallery(
	mut commands: Commands,
	requests: Query<(), With<RequestShowGallery>>,
	screens: MenuScreens,
	save_root: Option<Res<SaveRoot>>,
	device: Option<Res<InputPromptDevice>>,
) {
	if screens.take(&mut commands, &requests).is_none() {
		return;
	}
	let summaries = save_root.as_ref().map(|root| list_summaries(root)).unwrap_or_default();
	let active = save_root.as_ref().and_then(|root| load_active(root));
	let device = device.as_deref().copied().unwrap_or_default();
	commands.spawn_scene(gallery_scene(&summaries, active, device));
}

/// Index of the active saved character, or 0 when the roster is empty / unmatched.
fn gallery_selected_index(summaries: &[CharacterSummary], active: Option<CharacterId>) -> usize {
	active
		.and_then(|id| summaries.iter().position(|summary| summary.id == id))
		.unwrap_or(0)
}

impl GalleryScreen {
	/// Roster choice under the text-menu cursor, if the gallery is live.
	pub fn highlighted_choice(
		screens: &Query<Entity, With<Self>>,
		menus: &Query<(Entity, &TextMenu)>,
		items: &Query<(Entity, &TextMenuItem, &GalleryChoice, &ChildOf)>,
		child_of: &Query<&ChildOf>,
	) -> Option<GalleryChoice> {
		let screen = screens.single().ok()?;
		menus.iter().find_map(|(entity, menu)| {
			Self::owns(screen, entity, child_of)
				.then(|| menu.selected_action(entity, items, child_of))
				.flatten()
		})
	}

	fn owns(screen: Entity, entity: Entity, child_of: &Query<&ChildOf>) -> bool {
		std::iter::once(entity)
			.chain(child_of.iter_ancestors(entity))
			.any(|ancestor| ancestor == screen)
	}
}

fn gallery_rows(
	summaries: &[CharacterSummary],
	active: Option<CharacterId>,
) -> Vec<TextCursorRow<GalleryChoice>> {
	summaries
		.iter()
		.map(|summary| {
			let row = TextCursorRow::new(summary.name.clone(), GalleryChoice::Select(summary.id))
				.with_subtext(summary.species_title);
			if Some(summary.id) == active {
				row.with_objective(MenuObjectiveKind::Selected)
			} else {
				row.with_hidden_objective(MenuObjectiveKind::Selected)
			}
		})
		.collect()
}

#[derive(Component, Clone, Default)]
struct RosterPosition;

#[derive(Component, Clone, Copy)]
struct Browse(MenuNav);

fn position_label(index: usize, count: usize) -> String {
	format!("{:02}   /   {count:02}", index + 1)
}

fn gallery_heading(selected: usize, count: usize) -> impl Scene + 'static {
	use bevy::text::FontSourceTemplate;
	use menu_components::theme::{
		BARLOW_SEMIBOLD, RIVER_GOLD, RIVER_PAPER, RIVER_RULE, RIVER_TITLE,
	};
	let mut controls: Vec<Box<dyn Scene>> = Vec::new();
	if count > 1 {
		for (direction, glyph) in [(MenuNav::Left, "‹"), (MenuNav::Right, "›")] {
			if direction == MenuNav::Right {
				controls.push(Box::new(bsn! {
					RosterPosition
					~{Text::new(position_label(selected, count))}
					TextFont {font: FontSourceTemplate::Handle(BARLOW_SEMIBOLD), font_size: px(20)}
					TextColor(RIVER_PAPER)
					Pickable::IGNORE
				}));
			}
			controls.push(Box::new(bsn! {
				bevy::ui_widgets::Button
				~{Browse(direction)}
				Node {
					width: px(48), height: px(48),
					justify_content: JustifyContent::Center, align_items: AlignItems::Center,
				}
				Children [
					~{Text::new(glyph)}
					TextFont {font: FontSourceTemplate::Handle(RIVER_TITLE), font_size: px(34)}
					TextColor(RIVER_GOLD)
					Pickable::IGNORE
				]
			}));
		}
	}
	bsn! {
		Node {
			position_type: PositionType::Absolute, top: percent(2), left: percent(4), right: percent(4),
			align_items: AlignItems::Center, column_gap: px(12),
		}
		ZIndex(200)
		Pickable::IGNORE
		Children [
			ImageNode {image: menu_components::theme::COURT_MARK, color: RIVER_GOLD}
			Node {width: px(42), height: px(42)} Pickable::IGNORE
			--
			~{Text::new("Characters")}
			TextFont {font: FontSourceTemplate::Handle(RIVER_TITLE), font_size: px(27)}
			TextColor(RIVER_PAPER) Pickable::IGNORE
			--
			Node {height: px(1), flex_grow: 1., margin: UiRect::horizontal(px(10))}
			BackgroundColor(RIVER_RULE) Pickable::IGNORE
			--
			Node {align_items: AlignItems::Center} Pickable::IGNORE Children [ {controls} ]
		]
	}
}

fn browse_gallery(
	mut click: On<PointerClick>,
	buttons: Query<&Browse>,
	parents: Query<&ChildOf>,
	screens: Query<Entity, With<GalleryScreen>>,
	menus: Query<Entity, With<TextMenu>>,
	mut commands: Commands,
) {
	let Ok(Browse(nav)) = buttons.get(click.entity) else { return };
	let Ok(screen) = screens.single() else { return };
	if let Some(menu) = menus.iter().find(|e| GalleryScreen::owns(screen, *e, &parents)) {
		click.propagate(false);
		commands.trigger(MenuNavImpulse::new(menu, *nav));
	}
}

fn sync_position(
	screens: Query<Entity, With<GalleryScreen>>,
	parents: Query<&ChildOf>,
	menus: Query<(Entity, &TextMenu), Changed<TextMenu>>,
	mut labels: Query<&mut Text, With<RosterPosition>>,
) {
	let Ok(screen) = screens.single() else { return };
	let Ok(mut label) = labels.single_mut() else { return };
	for (entity, menu) in &menus {
		if GalleryScreen::owns(screen, entity, &parents) {
			label.0 = position_label(menu.selected, menu.item_count);
		}
	}
}

fn gallery_scene(
	summaries: &[CharacterSummary],
	active: Option<CharacterId>,
	device: InputPromptDevice,
) -> impl Scene + 'static {
	let rows = gallery_rows(summaries, active);
	let selected = gallery_selected_index(summaries, active);
	let mut roster = RotaryMenu::rows("Characters", rows)
		.with_selected(selected)
		.with_layout(menu_components::RotaryLayout::INVENTORY.with_standing_portraits());
	roster.header = None;
	let mut children: Vec<Box<dyn Scene>> = vec![
		Box::new(roster.scene()),
		Box::new(gallery_heading(selected, summaries.len())),
		Box::new(gallery_action_prompts_scene(device)),
	];
	{
		let tint = Color::WHITE.with_alpha(0.15);
		let bounds = Node {
			position_type: PositionType::Absolute,
			top: percent(7),
			left: percent(50),
			margin: UiRect::left(Val::Vh(-33.5)),
			width: Val::Vh(67.),
			height: Val::Vh(67.),
			..default()
		};
		children.insert(
			0,
			Box::new(
				bsn! {ImageNode { image: "menu/sun.png", color: tint } ~{bounds} Pickable::IGNORE},
			),
		);
	}
	if summaries.is_empty() {
		children.push(Box::new(bsn! {
			Node {
				position_type: PositionType::Absolute,
				top: percent(69),
				width: percent(100),
				justify_content: JustifyContent::Center,
			}
			Pickable::IGNORE
			Children [
				bevy::ui_widgets::Button
				~{GalleryPromptKind::Create}
				BackgroundColor(menu_components::RIVER_GOLD)
				Node {
					padding: UiRect::axes(px(20), px(10)),
					border_radius: BorderRadius::all(px(5)),
				}
				Children [
					~{Text::new("Create your first character")}
					TextFont {
						font: bevy::text::FontSourceTemplate::Handle(menu_components::theme::BARLOW_SEMIBOLD),
						font_size: px(22),
					}
					TextColor(menu_components::RIVER_INK)
					Pickable::IGNORE
				]
			]
		}));
	}
	bsn! {
		GalleryScreen
		GalleryHudMenu
		MenuScreen
		MenuController::default()
		BackgroundColor(menu_components::MENU_CLEAR)
		Node {
			width: percent(100),
			height: percent(100),
		}
		Pickable::IGNORE
		on(republish_menu_activate::<GalleryChoice>)
		Children [ {children} ]
	}
}

fn emit_gallery_prompt_on_click(
	mut click: On<PointerClick>,
	kinds: Query<&GalleryPromptKind>,
	parents: Query<&ChildOf>,
	screens: Query<Entity, With<GalleryScreen>>,
	menus: Query<Entity, With<TextMenu>>,
	mut backs: MessageWriter<ScreenBackPressed>,
	mut edits: MessageWriter<ScreenEditPressed>,
	mut choices: MessageWriter<GalleryChoice>,
	mut commands: Commands,
) {
	if screens.is_empty() {
		return;
	}
	let mut entity = click.entity;
	let kind = loop {
		if let Ok(kind) = kinds.get(entity) {
			break *kind;
		}
		let Ok(parent) = parents.get(entity) else {
			return;
		};
		entity = parent.parent();
	};
	click.propagate(false);
	match kind {
		GalleryPromptKind::Select => {
			let Ok(screen) = screens.single() else {
				return;
			};
			let Some(menu) = menus.iter().find(|menu| GalleryScreen::owns(screen, *menu, &parents))
			else {
				return;
			};
			commands.trigger(MenuNavImpulse::new(menu, MenuNav::Select));
		}
		GalleryPromptKind::Back => {
			backs.write(ScreenBackPressed);
			commands.trigger(MenuBackRequested::new(click.entity, None));
		}
		GalleryPromptKind::Edit => {
			edits.write(ScreenEditPressed);
		}
		GalleryPromptKind::Delete => {
			choices.write(GalleryChoice::Delete);
		}
		GalleryPromptKind::Create => {
			choices.write(GalleryChoice::New);
		}
	}
}

fn sync_gallery_character_prompts(
	screens: Query<Entity, With<GalleryScreen>>,
	menus: Query<(Entity, &TextMenu)>,
	items: Query<(Entity, &TextMenuItem, &GalleryChoice, &ChildOf)>,
	child_of: Query<&ChildOf>,
	mut prompts: Query<(&GalleryPromptKind, &mut Node, &mut Visibility)>,
) {
	if screens.is_empty() {
		return;
	}
	let show = GalleryScreen::highlighted_choice(&screens, &menus, &items, &child_of)
		.and_then(GalleryChoice::saved_id)
		.is_some();
	for (kind, mut node, mut visibility) in &mut prompts {
		if !kind.needs_character() {
			continue;
		}
		// Remove unavailable prompts from the flex layout as well as hiding them.
		visibility.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
		let display = if show { Display::Flex } else { Display::None };
		if node.display != display {
			node.display = display;
		}
	}
}

#[cfg(test)]
mod tests {
	use super::{gallery_rows, gallery_selected_index, GalleryChoice};
	use character_model_user::CharacterSummary;
	use character_persist::CharacterId;
	use menu_components::{MenuObjectiveKind, RotaryLayout, RotaryMenu};

	#[test]
	fn arrow_clicks_move_only_the_roster_and_wrap() {
		use bevy::camera::NormalizedRenderTarget;
		use bevy::picking::{
			backend::HitData,
			pointer::{Location, PointerButton, PointerId},
		};
		use bevy::prelude::*;
		use menu_components::{apply_text_menu_nav, MenuNav, TextMenu};

		let mut world = World::new();
		world.add_observer(super::browse_gallery);
		world.add_observer(apply_text_menu_nav);
		let other = world.spawn(TextMenu::new(2)).id();
		let screen = world.spawn(super::GalleryScreen).id();
		let roster = world.spawn((TextMenu::new(9), ChildOf(screen))).id();
		for (direction, expected) in [(MenuNav::Left, 8), (MenuNav::Right, 0)] {
			let entity = world.spawn((super::Browse(direction), ChildOf(screen))).id();
			world.trigger(PointerClick {
				entity,
				pointer: Pointer::new(
					PointerId::Mouse,
					Location {
						target: NormalizedRenderTarget::None { width: 800, height: 600 },
						position: Vec2::ZERO,
					},
				),
				button: PointerButton::Primary,
				hit: HitData::new(Entity::PLACEHOLDER, 0., None, None),
				duration: std::time::Duration::ZERO,
				count: 1,
			});
			world.flush();
			assert_eq!(world.get::<TextMenu>(roster).unwrap().selected, expected);
			assert_eq!(world.get::<TextMenu>(other).unwrap().selected, 0);
		}
	}

	#[test]
	fn new_is_not_a_roster_row() {
		assert_eq!(GalleryChoice::default(), GalleryChoice::New);
		assert_ne!(GalleryChoice::Select(CharacterId(1)), GalleryChoice::New);
		assert!(gallery_rows(&[], None).is_empty());
		assert!(!gallery_rows(
			&[CharacterSummary {
				id: CharacterId(1),
				name: "Jeff".into(),
				species_title: "Braidman",
			}],
			None
		)
		.iter()
		.any(|row| row.action == GalleryChoice::New || row.label == "Create a Character"));
	}

	#[test]
	fn selected_row_follows_the_active_character() {
		let jeff = CharacterId(1);
		let unnamed = CharacterId(2);
		let summaries = [
			CharacterSummary { id: jeff, name: "Jeff".into(), species_title: "Braidman" },
			CharacterSummary { id: unnamed, name: "Unnamed".into(), species_title: "Braidman" },
		];
		assert_eq!(gallery_selected_index(&summaries, Some(jeff)), 0);
		assert_eq!(gallery_selected_index(&summaries, Some(unnamed)), 1);
		assert_eq!(gallery_selected_index(&summaries, None), 0);
		assert_eq!(gallery_selected_index(&summaries, Some(CharacterId(99))), 0);
		assert_eq!(gallery_selected_index(&[], None), 0);
	}

	#[test]
	fn delete_is_not_a_roster_row() {
		assert!(!gallery_rows(&[], None).iter().any(|row| row.action == GalleryChoice::Delete));
		let summaries = [CharacterSummary {
			id: CharacterId(1),
			name: "Jeff".into(),
			species_title: "Braidman",
		}];
		let rows = gallery_rows(&summaries, Some(CharacterId(1)));
		assert_eq!(rows.len(), 1);
		assert!(!rows.iter().any(|row| row.action == GalleryChoice::Delete));
		assert_eq!(GalleryChoice::Select(CharacterId(1)).saved_id(), Some(CharacterId(1)));
		assert_eq!(GalleryChoice::New.saved_id(), None);
		assert_eq!(GalleryChoice::Delete.saved_id(), None);
	}

	#[test]
	fn roster_uses_the_gallery_rotary_layout() {
		let summaries = [CharacterSummary {
			id: CharacterId(1),
			name: "Jeff".into(),
			species_title: "Braidman",
		}];
		let menu = RotaryMenu::rows("Characters", gallery_rows(&summaries, Some(CharacterId(1))))
			.with_selected(0)
			.with_layout(RotaryLayout::INVENTORY.with_standing_portraits());
		assert_eq!(menu.layout.min_scale, RotaryLayout::INVENTORY.min_scale);
		assert_eq!(menu.layout.ease, RotaryLayout::INVENTORY.ease);
		assert!(menu.layout.card_height > RotaryLayout::INVENTORY.card_height);
		assert_eq!(menu.items.len(), 1);
		assert_eq!(menu.selected, 0);
	}

	#[test]
	fn selected_chip_is_visible_only_on_the_active_row() {
		let jeff = CharacterId(1);
		let unnamed = CharacterId(2);
		let summaries = [
			CharacterSummary { id: jeff, name: "Jeff".into(), species_title: "Braidman" },
			CharacterSummary { id: unnamed, name: "Unnamed".into(), species_title: "Braidman" },
		];
		let rows = gallery_rows(&summaries, Some(jeff));
		assert_eq!(rows[0].objective, Some(MenuObjectiveKind::Selected));
		assert!(rows[0].objective_visible);
		assert_eq!(rows[1].objective, Some(MenuObjectiveKind::Selected));
		assert!(!rows[1].objective_visible);
	}
}
