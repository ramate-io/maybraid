//! Starter Kit: the shared inventory layout in read-only mode.

use bevy::prelude::*;
use bevy::ui_widgets::Button;
use character_creation_menus::{
	inventory_paint_state, InventoryLayout, InventoryPaint, INVENTORY_CAPTURE_TIMEOUT,
};
use character_items::{catalog_key_uses_yellow_silhouette, Inventory, InventoryItem};
use character_ui_menu::{InventoryDrawerMode, InventoryRegion, InventorySection};
use item_icons::{
	request_inventory_icons, CaptureClient, ItemCaptureSubjects, ItemIconCache, ItemIconDiscovery,
	ItemIconPlugin, PoseCaptureSubjects,
};
use maybraid_character_ui_menu_renderer::{
	fill_inventory_loading, fill_inventory_screen, spawn_starter_kit_shell, InventoryMenuSession,
	MenuThumbnailContext,
};
use maybraid_menu_controller::{MenuController, MenuStartPolicy};
use menu_components::InputPromptDevice;
use menu_components::{
	spawn_hud_action, spawn_hud_text, HudFonts, HudMenu, HudMenuItem, HudOverlayMenu,
	HudScrollViewport, KeyboardMenuNav, MenuComponentsPlugin, ScreenBack, TextMenuInputLock,
	MENU_CLEAR, RIVER_PAPER,
};
use menu_components::{MenuAction, MenuActionImpulse, MenuNav, MenuNavImpulse};
use std::time::Duration;
use tanz_user::request_inventory_tanz_icons;

use crate::input::add_menu_input;
use crate::show::{add_menu_show_systems, MenuScreens, MenuShowRequest};
use crate::MenuScreen;

mod celebration;

const STARTER_KIT_FOOTER_HEIGHT: f32 = 56.0;

/// Queue a Starter Kit spawn. Pair with [`SpinRevealItems`].
#[derive(Component, Debug, Clone, Copy)]
#[require(MenuShowRequest = MenuShowRequest::next())]
pub struct RequestShowSpinReveal;

/// Granted items shown on the Starter Kit.
#[derive(Resource, Clone, Debug)]
pub struct SpinRevealItems(pub Vec<InventoryItem>);

/// Hosts bind catalog art here. The layout is the only view; do not spawn a
/// live inspect mesh or camera on this screen.
#[derive(Resource, Clone, Debug)]
pub struct SpinRevealCurrent {
	pub items: Vec<InventoryItem>,
	pub revealed: bool,
}

/// Marker on the spawned Starter Kit root.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct SpinRevealScreen;

/// Scroll viewport that owns Starter Kit focus.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct StarterKitViewport;

impl StarterKitViewport {
	fn initial_session() -> InventoryMenuSession {
		InventoryMenuSession {
			region: InventoryRegion::Drawer,
			folder_navigation: false,
			..default()
		}
	}
}

/// Continue footer. Activate finishes the grant.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct StarterKitContinue;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
struct StarterKitRenderedView {
	section: InventorySection,
	drawer: InventoryDrawerMode,
}

/// Continue from the saved character’s Starter Kit to the gallery.
#[derive(Clone, Copy, Debug, Default, Message, Component, PartialEq, Eq)]
pub enum SpinRevealChoice {
	#[default]
	Advance,
}

/// Fired once the player continues from the Starter Kit.
#[derive(Message, Clone, Debug)]
pub struct SpinRevealFinished {
	pub items: Vec<InventoryItem>,
}

pub fn request_show_spin_reveal(commands: &mut Commands, items: Vec<InventoryItem>) {
	commands.insert_resource(SpinRevealItems(items));
	commands.spawn(RequestShowSpinReveal);
}

/// Drop an in-flight reveal so Back cannot rebuild the screen on top of gallery.
pub fn cancel_spin_reveal(commands: &mut Commands) {
	commands.remove_resource::<SpinRevealCurrent>();
	commands.remove_resource::<StarterKitIconWait>();
	commands.remove_resource::<SpinRevealItems>();
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpinRevealSystems {
	Apply,
}

pub struct SpinRevealScreenPlugin;

impl Plugin for SpinRevealScreenPlugin {
	fn build(&self, app: &mut App) {
		add_menu_input(app);
		if !app.is_plugin_added::<MenuComponentsPlugin>() {
			app.add_plugins(MenuComponentsPlugin);
		}
		if !app.is_plugin_added::<ItemIconPlugin>() {
			app.add_plugins(ItemIconPlugin);
		}
		app.add_message::<SpinRevealChoice>()
			.add_message::<SpinRevealFinished>()
			.add_observer(click_starter_kit_continue)
			.add_observer(select_starter_kit_continue)
			.add_observer(advance_starter_kit)
			.add_systems(
				Update,
				(
					enter_starter_kit_continue,
					finish_spin_reveal,
					drop_stale_gallery,
					reveal_starter_kit_icons,
					sync_starter_kit_inventory,
				)
					.chain()
					.in_set(SpinRevealSystems::Apply),
			);
		add_menu_show_systems(app, apply_show_spin_reveal);
		celebration::configure(app);
	}
}

fn apply_show_spin_reveal(
	mut commands: Commands,
	requests: Query<(), With<RequestShowSpinReveal>>,
	screens: MenuScreens,
	items: Option<Res<SpinRevealItems>>,
	assets: Res<AssetServer>,
	time: Res<Time>,
	mut discovery: ResMut<ItemIconDiscovery>,
	mut subjects: ResMut<ItemCaptureSubjects>,
	mut poses: ResMut<PoseCaptureSubjects>,
	mut cache: ResMut<ItemIconCache>,
	mut client: CaptureClient,
) {
	if screens.take(&mut commands, &requests).is_none() {
		return;
	}
	let Some(items) = items else {
		return;
	};
	let bag = Inventory { items: items.0.clone(), ..Inventory::default() };
	request_inventory_icons(&bag, &mut discovery, &mut subjects, &mut client, &mut cache);
	request_inventory_tanz_icons(&bag, &mut discovery, &mut poses, &mut client, &mut cache);
	spawn_starter_kit(&mut commands, &items, &HudFonts::load(assets.as_ref()), time.elapsed());
}

/// If another screen replaced the Starter Kit, drop the current-item binding so
/// hosts do not keep painting catalog art over the new screen.
fn drop_stale_gallery(
	mut commands: Commands,
	current: Option<Res<SpinRevealCurrent>>,
	screens: Query<Entity, With<SpinRevealScreen>>,
) {
	if current.is_none() || !screens.is_empty() {
		return;
	}
	commands.remove_resource::<SpinRevealCurrent>();
	commands.remove_resource::<StarterKitIconWait>();
}

fn spawn_starter_kit(
	commands: &mut Commands,
	items: &SpinRevealItems,
	fonts: &HudFonts,
	started: Duration,
) {
	commands.insert_resource(SpinRevealCurrent { items: items.0.clone(), revealed: false });
	commands.insert_resource(StarterKitIconWait { started, revealed: false });
	let layout = InventoryLayout::starter_kit(items.0.clone());
	let mut viewport = Entity::PLACEHOLDER;
	let mut continue_parent = Entity::PLACEHOLDER;
	let mut controller = MenuController::default();
	controller.start = MenuStartPolicy::Continue;
	commands
		.spawn((
			SpinRevealScreen,
			MenuScreen,
			controller,
			BackgroundColor(MENU_CLEAR),
			Node {
				position_type: PositionType::Absolute,
				left: Val::Px(0.0),
				top: Val::Px(0.0),
				width: Val::Percent(100.0),
				height: Val::Vh(100.0),
				min_height: Val::Px(0.0),
				flex_direction: FlexDirection::Column,
				padding: UiRect::bottom(Val::Px(STARTER_KIT_FOOTER_HEIGHT)),
				overflow: Overflow::clip(),
				..default()
			},
			Pickable::IGNORE,
		))
		.with_children(|root| {
			viewport = spawn_starter_kit_shell(
				root,
				fonts,
				layout.title,
				RIVER_PAPER,
				(StarterKitViewport, StarterKitViewport::initial_session()),
			);
			let mut footer = root.spawn((
				Node {
					position_type: PositionType::Absolute,
					left: Val::Px(0.0),
					right: Val::Px(0.0),
					bottom: Val::Px(0.0),
					height: Val::Px(STARTER_KIT_FOOTER_HEIGHT),
					align_items: AlignItems::Center,
					justify_content: JustifyContent::Center,
					..default()
				},
				ZIndex(2),
				Pickable::IGNORE,
			));
			continue_parent = footer.id();
			footer.with_children(|footer| {
				footer
					.spawn((
						Button,
						bevy::picking::hover::Hovered::default(),
						ScreenBack,
						Node {
							position_type: PositionType::Absolute,
							left: Val::Px(24.0),
							padding: UiRect::all(Val::Px(6.0)),
							..default()
						},
					))
					.with_children(|back| {
						spawn_hud_text(
							back,
							fonts.item(22.0),
							"Back",
							RIVER_PAPER,
							bevy::text::Justify::Left,
						);
					});
			});
		});
	fill_inventory_loading(commands, viewport, fonts);
	let count = 0;
	if let Ok(mut footer) = commands.get_entity(continue_parent) {
		footer.with_children(|footer| {
			spawn_hud_action(
				footer,
				fonts,
				"Continue",
				JustifyContent::Center,
				(StarterKitContinue, HudMenuItem { index: count, menu: viewport }),
			);
		});
	}
	if let Ok(mut entity) = commands.get_entity(viewport) {
		entity.insert((HudMenu::retain(count + 1, None), HudOverlayMenu));
	}
}

#[derive(Resource, Debug)]
struct StarterKitIconWait {
	started: Duration,
	revealed: bool,
}

struct CatalogThumbs<'a> {
	icons: Option<&'a ItemIconCache>,
}

impl MenuThumbnailContext for CatalogThumbs<'_> {
	fn image_for_asset(
		&mut self,
		_label: &'static str,
		_asset_path: &'static str,
		_color: Color,
		_camera: character_ui_menu::ThumbnailCamera,
	) -> Option<Handle<Image>> {
		None
	}

	fn image_for_key(&mut self, key: u64) -> Option<Handle<Image>> {
		let icons = self.icons?;
		if catalog_key_uses_yellow_silhouette(key) {
			icons.silhouette_for_key(key)
		} else {
			icons.catalog_for_key(key)
		}
	}

	fn silhouette_for_key(&mut self, key: u64) -> Option<Handle<Image>> {
		self.icons?.silhouette_for_key(key)
	}

	fn tint_for_key(&mut self, key: u64) -> Color {
		if catalog_key_uses_yellow_silhouette(key) {
			RIVER_PAPER
		} else {
			Color::WHITE
		}
	}
}

fn reveal_starter_kit_icons(
	mut commands: Commands,
	time: Res<Time>,
	assets: Res<AssetServer>,
	device: Res<InputPromptDevice>,
	cache: Option<Res<ItemIconCache>>,
	current: Option<Res<SpinRevealCurrent>>,
	wait: Option<ResMut<StarterKitIconWait>>,
	viewports: Query<Entity, With<StarterKitViewport>>,
	sessions: Query<&InventoryMenuSession, With<StarterKitViewport>>,
	continues: Query<Entity, With<StarterKitContinue>>,
	screens: Query<Entity, With<SpinRevealScreen>>,
	mut celebrations: MessageWriter<celebration::StarterKitRevealed>,
) {
	let Some(mut wait) = wait else {
		return;
	};
	if wait.revealed {
		return;
	}
	let Some(current) = current else {
		return;
	};
	let Ok(viewport) = viewports.single() else {
		return;
	};
	let layout = InventoryLayout::starter_kit(current.items.clone());
	let icons = cache.as_deref();
	let reports = layout.captures.iter().map(|need| {
		icons.is_some_and(|cache| cache.catalog_need_is_terminal(need.key, need.silhouette))
	});
	let waited = time.elapsed().saturating_sub(wait.started);
	if inventory_paint_state(reports, waited, INVENTORY_CAPTURE_TIMEOUT) != InventoryPaint::Ready {
		return;
	}
	if waited >= INVENTORY_CAPTURE_TIMEOUT
		&& !layout.captures.iter().all(|need| {
			icons.is_some_and(|cache| cache.catalog_need_is_terminal(need.key, need.silhouette))
		}) {
		warn!(
			waited_secs = waited.as_secs_f32(),
			"starter kit icons timed out; showing the layout without every capture"
		);
	}
	let fonts = HudFonts::load(assets.as_ref());
	let session = sessions.get(viewport).copied().unwrap_or_default();
	paint_starter_kit_inventory(
		&mut commands,
		viewport,
		&fonts,
		assets.as_ref(),
		*device,
		&layout,
		&session,
		icons,
		&continues,
	);
	wait.revealed = true;
	commands.insert_resource(SpinRevealCurrent { items: current.items.clone(), revealed: true });
	if let Ok(screen) = screens.single() {
		celebrations.write(celebration::StarterKitRevealed(screen));
	}
}

fn sync_starter_kit_inventory(
	mut commands: Commands,
	assets: Res<AssetServer>,
	device: Res<InputPromptDevice>,
	cache: Option<Res<ItemIconCache>>,
	current: Option<Res<SpinRevealCurrent>>,
	sessions: Query<
		(Entity, &InventoryMenuSession, Option<&StarterKitRenderedView>),
		With<StarterKitViewport>,
	>,
	continues: Query<Entity, With<StarterKitContinue>>,
) {
	if !current.as_ref().is_some_and(|current| current.revealed) {
		return;
	}
	let icons = cache.as_deref();
	let fonts = HudFonts::load(assets.as_ref());
	for (viewport, session, rendered) in &sessions {
		if rendered.is_some_and(|rendered| {
			rendered.section == session.section && rendered.drawer == session.drawer
		}) {
			continue;
		}
		let layout = InventoryLayout::starter_kit(
			current.as_ref().map(|current| current.items.clone()).unwrap_or_default(),
		);
		paint_starter_kit_inventory(
			&mut commands,
			viewport,
			&fonts,
			assets.as_ref(),
			*device,
			&layout,
			&session,
			icons,
			&continues,
		);
	}
}

fn paint_starter_kit_inventory(
	commands: &mut Commands,
	viewport: Entity,
	fonts: &HudFonts,
	assets: &AssetServer,
	device: InputPromptDevice,
	layout: &InventoryLayout,
	session: &InventoryMenuSession,
	icons: Option<&ItemIconCache>,
	continues: &Query<Entity, With<StarterKitContinue>>,
) {
	let mut thumbnails = CatalogThumbs { icons };
	let slots = fill_inventory_screen(
		commands,
		viewport,
		fonts,
		assets,
		device,
		&layout.node,
		false,
		session,
		&mut thumbnails,
	);
	commands
		.entity(viewport)
		.insert(StarterKitRenderedView { section: session.section, drawer: session.drawer });
	populate_starter_kit_preview(commands, slots.preview, fonts);
	commands
		.entity(viewport)
		.remove::<HudMenu>()
		.remove::<HudOverlayMenu>()
		.remove::<HudScrollViewport>();
	let drawer = slots.menus[0];
	let count = slots.item_count[0];
	if drawer != Entity::PLACEHOLDER {
		let selected = slots.focused_index[0].unwrap_or(0).min(count);
		commands.entity(drawer).insert(HudMenu { selected, item_count: count + 1 });
		for entity in continues {
			commands.entity(entity).insert(HudMenuItem { index: count, menu: drawer });
		}
	} else {
		commands.entity(viewport).insert((HudMenu::retain(1, None), HudOverlayMenu));
		for entity in continues {
			commands.entity(entity).insert(HudMenuItem { index: 0, menu: viewport });
		}
	}
}

fn populate_starter_kit_preview(commands: &mut Commands, preview: Entity, fonts: &HudFonts) {
	if preview == Entity::PLACEHOLDER {
		return;
	}
	commands.entity(preview).with_children(|preview| {
		preview
			.spawn(Node {
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				flex_direction: FlexDirection::Column,
				align_items: AlignItems::Center,
				justify_content: JustifyContent::Center,
				row_gap: Val::Px(12.0),
				..default()
			})
			.with_children(|summary| {
				spawn_hud_text(
					summary,
					fonts.item(32.0),
					"Your Starter Kit",
					RIVER_PAPER,
					bevy::text::Justify::Center,
				);
				spawn_hud_text(
					summary,
					fonts.item(20.0),
					"Your character has received these items.",
					RIVER_PAPER,
					bevy::text::Justify::Center,
				);
			});
	});
}

fn click_starter_kit_continue(
	click: On<PointerClick>,
	lock: Res<TextMenuInputLock>,
	continues: Query<(), With<StarterKitContinue>>,
	mut choices: MessageWriter<SpinRevealChoice>,
) {
	if lock.0 || continues.get(click.entity).is_err() {
		return;
	}
	choices.write(SpinRevealChoice::Advance);
}

fn select_starter_kit_continue(
	impulse: On<MenuNavImpulse>,
	lock: Res<TextMenuInputLock>,
	menus: Query<&HudMenu, With<HudOverlayMenu>>,
	items: Query<(&HudMenuItem, Option<&StarterKitContinue>)>,
	mut choices: MessageWriter<SpinRevealChoice>,
) {
	if lock.0 || impulse.event().nav != MenuNav::Select {
		return;
	}
	let Ok(menu) = menus.get(impulse.entity) else {
		return;
	};
	if items.iter().any(|(item, cont)| {
		item.menu == impulse.entity && item.index == menu.selected && cont.is_some()
	}) {
		choices.write(SpinRevealChoice::Advance);
	}
}

fn advance_starter_kit(
	action: On<MenuActionImpulse>,
	lock: Res<TextMenuInputLock>,
	screens: Query<(), With<SpinRevealScreen>>,
	parents: Query<&ChildOf>,
	mut choices: MessageWriter<SpinRevealChoice>,
) {
	if lock.0 || action.action != MenuAction::Continue {
		return;
	}
	if std::iter::once(action.entity)
		.chain(parents.iter_ancestors(action.entity))
		.any(|entity| screens.contains(entity))
	{
		choices.write(SpinRevealChoice::Advance);
	}
}

fn enter_starter_kit_continue(
	keyboard: Res<ButtonInput<KeyCode>>,
	keyboard_nav: Res<KeyboardMenuNav>,
	lock: Res<TextMenuInputLock>,
	menus: Query<(Entity, &HudMenu), With<HudOverlayMenu>>,
	items: Query<(&HudMenuItem, Option<&StarterKitContinue>)>,
	mut choices: MessageWriter<SpinRevealChoice>,
) {
	if !keyboard_nav.is_enabled() || lock.0 || !keyboard.just_pressed(KeyCode::Enter) {
		return;
	}
	let Some((menu_entity, menu)) = menus.iter().next() else {
		return;
	};
	if items.iter().any(|(item, cont)| {
		item.menu == menu_entity && item.index == menu.selected && cont.is_some()
	}) {
		choices.write(SpinRevealChoice::Advance);
	}
}

fn finish_spin_reveal(
	mut commands: Commands,
	mut choices: MessageReader<SpinRevealChoice>,
	mut finished: MessageWriter<SpinRevealFinished>,
	items: Option<Res<SpinRevealItems>>,
) {
	if choices.read().last() != Some(&SpinRevealChoice::Advance) {
		return;
	}
	let Some(items) = items else {
		return;
	};
	finished.write(SpinRevealFinished { items: items.0.clone() });
	commands.remove_resource::<SpinRevealItems>();
	commands.remove_resource::<SpinRevealCurrent>();
	commands.remove_resource::<StarterKitIconWait>();
}

impl SpinRevealScreen {
	pub fn layout(items: &[InventoryItem]) -> InventoryLayout {
		InventoryLayout::starter_kit(items.to_vec())
	}
}

#[cfg(test)]
mod tests {
	use super::{
		drop_stale_gallery, enter_starter_kit_continue, finish_spin_reveal, SpinRevealChoice,
		SpinRevealCurrent, SpinRevealFinished, SpinRevealItems, SpinRevealScreen,
		StarterKitContinue, StarterKitViewport,
	};
	use bevy::ecs::system::RunSystemOnce;
	use bevy::prelude::*;
	use character_creation_menus::{InventoryLayoutMode, STARTER_KIT_LABEL};
	use character_items::{ClothingMaterial, ClothingMesh, InventoryItem, ItemColor};
	use character_ui_menu::MenuNode;

	fn pants() -> InventoryItem {
		InventoryItem::clothing(ClothingMesh::Pants, ClothingMaterial::Cloth, ItemColor::Red)
	}

	#[test]
	fn a_replaced_gallery_drops_the_current_binding() -> Result<(), Box<dyn std::error::Error>> {
		let mut world = World::new();
		world.insert_resource(SpinRevealCurrent { items: vec![pants()], revealed: true });
		world
			.run_system_once(drop_stale_gallery)
			.map_err(|error| format!("{error:?}"))?;
		world.flush();
		if world.get_resource::<SpinRevealCurrent>().is_some() {
			return Err("the current binding should end once the gallery is gone".into());
		}
		Ok(())
	}

	#[test]
	fn a_live_gallery_keeps_the_current_binding() -> Result<(), Box<dyn std::error::Error>> {
		let mut world = World::new();
		world.spawn(SpinRevealScreen);
		world.insert_resource(SpinRevealCurrent { items: vec![pants()], revealed: true });
		world
			.run_system_once(drop_stale_gallery)
			.map_err(|error| format!("{error:?}"))?;
		world.flush();
		if world.get_resource::<SpinRevealCurrent>().is_none() {
			return Err("a live gallery must keep its current binding".into());
		}
		Ok(())
	}

	#[test]
	fn starter_kit_back_and_continue_share_the_reserved_footer() -> anyhow::Result<()> {
		let mut world = World::new();
		world
			.run_system_once(|mut commands: Commands| {
				let fonts = super::HudFonts {
					black: Handle::default(),
					semibold: Handle::default(),
					regular: Handle::default(),
					logo: Handle::default(),
				};
				super::spawn_starter_kit(
					&mut commands,
					&SpinRevealItems(vec![pants()]),
					&fonts,
					std::time::Duration::ZERO,
				);
			})
			.map_err(|error| anyhow::anyhow!("{error}"))?;
		let back = world.query_filtered::<&ChildOf, With<super::ScreenBack>>().single(&world)?;
		let footer = back.parent();
		let advance =
			world.query_filtered::<&ChildOf, With<StarterKitContinue>>().single(&world)?;
		assert_eq!(advance.parent(), footer);
		let node = world.get::<Node>(footer).ok_or_else(|| anyhow::anyhow!("footer layout"))?;
		assert_eq!(node.position_type, PositionType::Absolute);
		assert_eq!(node.bottom, Val::Px(0.0));
		let footer_height = node.height;
		let screen = world.query_filtered::<&Node, With<SpinRevealScreen>>().single(&world)?;
		assert_eq!(screen.height, Val::Vh(100.0));
		assert_eq!(screen.padding.bottom, footer_height);
		Ok(())
	}

	#[test]
	fn continue_finishes_every_granted_item() -> Result<(), Box<dyn std::error::Error>> {
		let items = vec![
			pants(),
			InventoryItem::clothing(
				ClothingMesh::TankTop,
				ClothingMaterial::Hawaiian,
				ItemColor::Blue,
			),
		];
		let mut world = World::new();
		world.init_resource::<Messages<SpinRevealChoice>>();
		world.init_resource::<Messages<SpinRevealFinished>>();
		world.insert_resource(SpinRevealItems(items.clone()));
		world
			.run_system_once(|mut writer: MessageWriter<SpinRevealChoice>| {
				writer.write(SpinRevealChoice::Advance);
				writer.write(SpinRevealChoice::Advance);
			})
			.map_err(|error| format!("{error:?}"))?;
		world
			.run_system_once(finish_spin_reveal)
			.map_err(|error| format!("{error:?}"))?;
		world.flush();
		let got = world
			.run_system_once(|mut reader: MessageReader<SpinRevealFinished>| {
				reader.read().next().map(|event| event.items.clone())
			})
			.map_err(|error| format!("{error:?}"))?;
		if got.as_ref() != Some(&items) {
			return Err("finished items must be the whole grant".into());
		}
		assert!(world.get_resource::<SpinRevealItems>().is_none());
		world.write_message(SpinRevealChoice::Advance);
		world
			.run_system_once(finish_spin_reveal)
			.map_err(|error| format!("{error:?}"))?;
		assert_eq!(world.resource_mut::<Messages<SpinRevealFinished>>().drain().count(), 1);
		Ok(())
	}

	#[test]
	fn start_advances_from_an_item_and_pointer_still_activates_continue() -> anyhow::Result<()> {
		use bevy::camera::NormalizedRenderTarget;
		use bevy::picking::{
			backend::HitData,
			pointer::{Location, PointerButton, PointerId},
		};
		use menu_components::{
			HudMenu, HudMenuItem, HudOverlayMenu, MenuAction, MenuActionImpulse,
		};

		let mut world = continue_world(false, false);
		world.add_observer(super::advance_starter_kit);
		world.add_observer(super::click_starter_kit_continue);
		let screen = world.spawn(SpinRevealScreen).id();
		let menu = world.query_filtered::<Entity, With<StarterKitViewport>>().single(&world)?;
		world
			.entity_mut(menu)
			.insert((ChildOf(screen), HudMenu::new(3), HudOverlayMenu));
		let footer = world.query_filtered::<Entity, With<StarterKitContinue>>().single(&world)?;
		assert_ne!(
			world.get::<HudMenu>(menu).map(|menu| menu.selected),
			world.get::<HudMenuItem>(footer).map(|item| item.index)
		);

		let unrelated = world.spawn_empty().id();
		world.trigger(MenuActionImpulse::new(unrelated, MenuAction::Continue));
		assert_eq!(continue_choices(&mut world), 0);
		world.trigger(MenuActionImpulse::new(menu, MenuAction::Continue));
		assert_eq!(continue_choices(&mut world), 1);
		world.trigger(PointerClick {
			entity: footer,
			pointer: Pointer::new(
				PointerId::Mouse,
				Location {
					target: NormalizedRenderTarget::None { width: 800, height: 600 },
					position: Vec2::ZERO,
				},
			),
			button: PointerButton::Primary,
			hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
			duration: std::time::Duration::ZERO,
			count: 1,
		});
		assert_eq!(continue_choices(&mut world), 1);
		Ok(())
	}

	fn continue_world(lock: bool, keyboard_nav: bool) -> World {
		use menu_components::{
			HudMenu, HudMenuItem, HudOverlayMenu, KeyboardMenuNav, TextMenuInputLock,
		};

		let mut world = World::new();
		world.insert_resource(TextMenuInputLock(lock));
		world.insert_resource(KeyboardMenuNav(keyboard_nav));
		world.init_resource::<Messages<SpinRevealChoice>>();
		let mut keys = ButtonInput::<KeyCode>::default();
		keys.press(KeyCode::Enter);
		world.insert_resource(keys);
		let menu = world
			.spawn((HudMenu { selected: 2, item_count: 3 }, HudOverlayMenu, StarterKitViewport))
			.id();
		world.spawn((HudMenuItem { index: 2, menu }, StarterKitContinue));
		world
	}

	fn continue_choices(world: &mut World) -> usize {
		world.resource_mut::<Messages<SpinRevealChoice>>().drain().count()
	}

	#[test]
	fn locked_text_input_does_not_advance_on_enter() -> Result<(), Box<dyn std::error::Error>> {
		let mut world = continue_world(true, true);
		world
			.run_system_once(enter_starter_kit_continue)
			.map_err(|error| format!("{error:?}"))?;
		if continue_choices(&mut world) != 0 {
			return Err("console / text lock must not activate Continue".into());
		}
		Ok(())
	}

	#[test]
	fn disabled_keyboard_nav_does_not_advance_on_enter() -> Result<(), Box<dyn std::error::Error>> {
		let mut world = continue_world(false, false);
		world
			.run_system_once(enter_starter_kit_continue)
			.map_err(|error| format!("{error:?}"))?;
		if continue_choices(&mut world) != 0 {
			return Err("controller-owned Enter must not be handled twice".into());
		}
		Ok(())
	}

	#[test]
	fn unlocked_enter_advances_when_continue_is_focused() -> Result<(), Box<dyn std::error::Error>>
	{
		let mut world = continue_world(false, true);
		world
			.run_system_once(enter_starter_kit_continue)
			.map_err(|error| format!("{error:?}"))?;
		if continue_choices(&mut world) != 1 {
			return Err("unlocked keyboard Enter should activate Continue".into());
		}
		Ok(())
	}

	#[test]
	fn painted_starter_kit_browses_without_a_picker_and_reaches_continue() -> anyhow::Result<()> {
		use bevy::asset::{AssetApp, AssetPlugin};
		use character_ui_menu::{InventoryDrawerMode, InventoryRegion};
		use maybraid_character_ui_menu_renderer::{
			InventoryMenuSession, InventoryScreenArea, InventoryScreenReadOnly,
		};
		use menu_components::{
			HudFonts, HudMenu, HudMenuItem, HudOverlayMenu, MenuModal, MenuModalStack, MenuNav,
			MenuNavImpulse, TextMenuInputLock,
		};
		for drawer_mode in [InventoryDrawerMode::Rotary, InventoryDrawerMode::Gallery] {
			let mut app = App::new();
			app.add_plugins((MinimalPlugins, AssetPlugin::default()));
			app.init_asset::<Image>();
			app.init_resource::<MenuModalStack>();
			app.init_resource::<TextMenuInputLock>();
			app.init_resource::<Messages<SpinRevealChoice>>();
			app.add_observer(maybraid_character_ui_menu_renderer::input::navigate_inventory_menu);
			app.add_observer(super::select_starter_kit_continue);
			let mut session = StarterKitViewport::initial_session();
			session.drawer = drawer_mode;
			let viewport = app.world_mut().spawn((StarterKitViewport, session)).id();
			let footer = app.world_mut().spawn(StarterKitContinue).id();
			app.world_mut()
				.run_system_once(
					move |mut commands: Commands,
					      assets: Res<AssetServer>,
					      continues: Query<Entity, With<StarterKitContinue>>| {
						let fonts = HudFonts {
							black: Handle::default(),
							semibold: Handle::default(),
							regular: Handle::default(),
							logo: Handle::default(),
						};
						super::paint_starter_kit_inventory(
							&mut commands,
							viewport,
							&fonts,
							&assets,
							menu_components::InputPromptDevice::Keyboard,
							&SpinRevealScreen::layout(&[pants()]),
							&session,
							None,
							&continues,
						);
					},
				)
				.map_err(|error| anyhow::anyhow!("Starter Kit paint: {error}"))?;
			app.world_mut().flush();
			assert!(app.world().get::<InventoryScreenReadOnly>(viewport).is_some());
			assert!(app.world().get::<MenuModal>(viewport).is_none());
			let drawer = app
				.world_mut()
				.query::<(Entity, &InventoryScreenArea, &HudMenu, &HudOverlayMenu)>()
				.iter(app.world())
				.find_map(|(entity, area, _, _)| {
					(area.0 == InventoryRegion::Drawer).then_some(entity)
				})
				.ok_or_else(|| anyhow::anyhow!("active Starter Kit drawer"))?;
			let continue_index = app
				.world()
				.get::<HudMenuItem>(footer)
				.ok_or_else(|| anyhow::anyhow!("Continue position"))?
				.index;
			assert_eq!(continue_index, 1);
			app.world_mut().trigger(MenuNavImpulse::new(drawer, MenuNav::Right));
			app.world_mut().flush();
			assert_eq!(
				app.world().get::<HudMenu>(drawer).map(|menu| menu.selected),
				Some(continue_index)
			);
			assert!(app
				.world()
				.get::<InventoryMenuSession>(viewport)
				.is_some_and(|session| session.picker_source.is_none()));
			app.world_mut().trigger(MenuNavImpulse::new(drawer, MenuNav::Select));
			app.world_mut().flush();
			assert_eq!(continue_choices(app.world_mut()), 1);
		}
		Ok(())
	}

	#[test]
	fn painted_starter_kit_uses_character_creation_item_scale() -> anyhow::Result<()> {
		use bevy::asset::{AssetApp, AssetPlugin};
		use character_ui_menu::InventoryDrawerMode;
		use maybraid_character_ui_menu_renderer::{
			InventoryItemArt, InventoryItemMetrics, InventoryScreenArea, InventoryScreenReadOnly,
		};
		use menu_components::{HudFonts, RotaryLayout};

		let grant = InventoryItemMetrics::CHARACTER_CREATION;
		for drawer_mode in [InventoryDrawerMode::Rotary, InventoryDrawerMode::Gallery] {
			let mut app = App::new();
			app.add_plugins((MinimalPlugins, AssetPlugin::default()));
			app.init_asset::<Image>();
			let mut session = StarterKitViewport::initial_session();
			session.drawer = drawer_mode;
			let viewport = app.world_mut().spawn((StarterKitViewport, session)).id();
			app.world_mut()
				.run_system_once(
					move |mut commands: Commands,
					      assets: Res<AssetServer>,
					      continues: Query<Entity, With<StarterKitContinue>>| {
						let fonts = HudFonts {
							black: Handle::default(),
							semibold: Handle::default(),
							regular: Handle::default(),
							logo: Handle::default(),
						};
						super::paint_starter_kit_inventory(
							&mut commands,
							viewport,
							&fonts,
							&assets,
							menu_components::InputPromptDevice::Keyboard,
							&SpinRevealScreen::layout(&[pants()]),
							&session,
							None,
							&continues,
						);
					},
				)
				.map_err(|error| anyhow::anyhow!("Starter Kit paint: {error}"))?;
			app.world_mut().flush();
			assert_eq!(app.world().get::<InventoryItemMetrics>(viewport), Some(&grant));
			assert!(app.world().get::<InventoryScreenReadOnly>(viewport).is_some());
			let expected_art = match drawer_mode {
				InventoryDrawerMode::Rotary => grant.rotary_art_size,
				InventoryDrawerMode::Gallery => grant.gallery_art_size,
			};
			let drawer = app
				.world_mut()
				.query::<(Entity, &InventoryScreenArea)>()
				.iter(app.world())
				.find_map(|(entity, area)| {
					(area.0 == character_ui_menu::InventoryRegion::Drawer).then_some(entity)
				})
				.ok_or_else(|| anyhow::anyhow!("Starter Kit drawer"))?;
			let mut pending = vec![drawer];
			let mut arts = Vec::new();
			while let Some(entity) = pending.pop() {
				if let Some(art) = app.world().get::<InventoryItemArt>(entity) {
					arts.push(art.px);
				}
				if let Some(children) = app.world().get::<Children>(entity) {
					pending.extend(children.iter());
				}
			}
			assert!(!arts.is_empty(), "Starter Kit {drawer_mode:?} must stamp item art");
			assert!(
				arts.iter().all(|px| *px == expected_art),
				"Starter Kit {drawer_mode:?} art {arts:?} should be {expected_art}"
			);
			assert!(arts.iter().all(|px| *px > InventoryItemMetrics::PLAY.gallery_art_size));
			if drawer_mode == InventoryDrawerMode::Rotary {
				let layout =
					app.world_mut().query::<&RotaryLayout>().iter(app.world()).next().copied();
				assert_eq!(layout, Some(RotaryLayout::for_inventory(false)));
			} else {
				let mut grids = app.world_mut().query::<&Node>();
				assert!(grids.iter(app.world()).any(|node| {
					node.display == Display::Grid
						&& node.grid_template_columns.len() == grant.gallery_columns
						&& node.grid_auto_rows.first()
							== Some(&GridTrack::px(grant.gallery_row_height))
				}));
			}
		}
		Ok(())
	}

	#[test]
	fn grant_uses_the_read_only_starter_kit_layout() {
		use character_items::{ItemRng, BASE_STARTER_TANZES};

		let layout = SpinRevealScreen::layout(&[pants()]);
		assert_eq!(layout.title, STARTER_KIT_LABEL);
		assert_eq!(layout.mode, InventoryLayoutMode::ReadOnly);
		assert!(!layout.allows(character_creation_menus::MenuEvent::ToggleInventory(0)));
		assert!(!layout.allows(character_creation_menus::MenuEvent::DropInventory(0)));
		assert_eq!(
			layout.section_labels(),
			["Clothing", "Tools", "Skill Maps", "Tanzes", "Lubikan"]
		);

		let items = ItemRng::from_seed(42).random_starter_loadout();
		let grant = SpinRevealScreen::layout(&items);
		let MenuNode::Section { children, .. } = &grant.node else {
			panic!("starter kit must be a section");
		};
		let tanzes = children.iter().find_map(|child| match child {
			MenuNode::Section { label: "Tanzes", children } => children.first(),
			_ => None,
		});
		let Some(MenuNode::OrderedEquipment { rows }) = tanzes else {
			panic!("Tanzes equipped pane must be ordered rows");
		};
		let tanz_row = rows.iter().find(|row| row.label == "Tanzes").expect("Tanzes row");
		let equipped_ids: Vec<_> = tanz_row
			.choices
			.iter()
			.filter_map(|choice| items.get(choice.item_key).and_then(InventoryItem::tanz_id))
			.collect();
		assert_eq!(equipped_ids, BASE_STARTER_TANZES);
	}
}
