//! Right-justified character-creator panel over the playground camera.

use bevy::prelude::*;
use character_creation_menus::{
	inventory_paint_state, CharacterMenu, InventoryLayout, InventoryPaint, MenuEvent,
	INVENTORY_CAPTURE_TIMEOUT, INVENTORY_LABEL,
};
use character_items::{catalog_key_uses_yellow_silhouette, Inventory};
use character_ui_menu::{AssetThumbnailDisplay, InventoryRegion, MenuComponent};
use item_icons::{
	request_inventory_icons, request_self_lubikan_icon, CaptureClient, IconCatalogProgress,
	ItemCaptureSubjects, ItemIconCache, ItemIconDiscovery, ItemIconPlugin, ItemIconSystems,
	PoseCaptureSubjects,
};
use maybraid_character_ui_menu_renderer::{
	fill_inventory_layout, fill_inventory_loading, find_overlay_node, overlay_closes_on_pick,
	spawn_overlay_shell, CharacterHudSystems, CharacterMenuEvent, InventoryFocusHint,
	InventoryInteraction, InventoryItemKey, InventoryMenuSession, InventorySlotEvent,
	MaybraidCharacterMenuRendererPlugin, MaybraidMenuSink, MenuButton, MenuJustify, MenuSink,
	MenuThumbnailContext, OverlayClose, OverlayOpen, OverlaySelectRoot, OverlaySelectViewport,
	RenderContext,
};
use maybraid_menu_controller::MenuController;
use maybraid_skill_map::{SkillMapSpinRevealHud, SkillMapTileMaterialPlugin};
use menu_components::theme::{
	character_screen_grid_node, menu_region_wash, CORNER_BOTTOM, CORNER_INSET, MENU_LIST_PAD,
};
use menu_components::{
	spawn_corner_action, spawn_scroll_pane, ActiveOverlayKey, HudFonts, HudMenu, HudMenuItem,
	HudOverlayMenu, InputPromptDevice, MenuActivate, MenuFocus, MenuModalId, MenuModalLayer,
	MenuModalStack, ScreenBack, ShortTextChange, CATALOG_THUMB_PX, PANEL_ROW_GAP,
	PANEL_TILE_COLUMNS, RIVER_MIST, RIVER_PAPER,
};
use menu_screens::{
	add_menu_show_systems, MenuScreen, MenuScreens, MenuShowRequest, SpinRevealItems,
};
use std::time::Duration;
use tanz_user::request_inventory_tanz_icons;

use crate::drop_prompt::CharacterDropPromptPlugin;
use crate::leave_prompt::CharacterLeavePromptPlugin;

/// Queue a character-panel spawn (despawns any existing menu screen first).
#[derive(Component, Debug, Clone, Copy)]
#[require(MenuShowRequest = MenuShowRequest::next())]
pub struct RequestShowCharacter;

/// Marker on the spawned character-panel root.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct CharacterScreen;

#[derive(Resource, Clone, Debug, PartialEq)]
pub struct CharacterMenuState(pub CharacterMenu);

impl Default for CharacterMenuState {
	fn default() -> Self {
		Self::kin(CharacterMenu::default())
	}
}

impl CharacterMenuState {
	pub fn for_create(items: Vec<character_items::InventoryItem>) -> Self {
		Self::kin(CharacterMenu::for_create(items))
	}
	fn kin(mut menu: CharacterMenu) -> Self {
		menu.braidman.kin_editor = true;
		menu.braidman.kin = Some(characters::kin::KinRecipe::dressed());
		Self(menu)
	}
}

/// Snapshot of a saved character when the editor opened (or last saved).
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct CharacterEditBaseline {
	pub appearance: characters::CharacterAppearance,
	pub name: String,
	pub inventory: Inventory,
	pub lubikans: lubikans::LubikanOrder,
}

impl CharacterEditBaseline {
	pub fn capture(menu: &CharacterMenu) -> Self {
		Self {
			appearance: menu.appearance(),
			name: menu.saved_name(),
			inventory: menu.inventory.clone().unwrap_or_default(),
			lubikans: menu.lubikans.clone(),
		}
	}

	pub fn is_dirty(&self, menu: &CharacterMenu) -> bool {
		if self.appearance != menu.appearance()
			|| menu.saved_name() != self.name
			|| menu.lubikans != self.lubikans
		{
			return true;
		}
		match menu.inventory.as_ref() {
			Some(inventory) => !self.inventory.same_catalog_identity(inventory),
			None => self.inventory != Inventory::default(),
		}
	}

	/// Put the editor back to the snapshot taken when it opened or last saved.
	pub fn restore_into(&self, menu: &mut CharacterMenu) {
		*menu =
			CharacterMenu::for_saved(self.name.clone(), &self.appearance, self.inventory.clone());
		menu.lubikans.clone_from(&self.lubikans);
	}

	/// Remove an already-accepted bag index without adopting the live
	/// selection queues. Discard can still restore earlier equip changes.
	pub fn apply_accepted_drop(&mut self, index: usize) {
		let _ = self.inventory.try_drop(index, character_items::ACCEPTED_DROP_REMOVAL);
	}
}

/// Create always offers Save Character. Saved characters offer Save Changes once dirty.
pub fn save_chrome(
	menu: &CharacterMenu,
	baseline: Option<&CharacterEditBaseline>,
) -> Option<&'static str> {
	if menu.is_create() {
		Some("Save Character")
	} else if baseline.is_some_and(|baseline| baseline.is_dirty(menu)) {
		Some("Save Changes")
	} else {
		None
	}
}

#[derive(Resource, Default)]
pub(crate) struct CharacterUiSyncState {
	pub(crate) menu_dirty: bool,
	save_label: Option<&'static str>,
	icon_progress: IconCatalogProgress,
}

#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OverlaySelectState {
	pub(crate) open: Option<&'static str>,
}

#[derive(Resource, Default)]
pub(crate) struct OverlayUiSyncState {
	open: Option<&'static str>,
	pub(crate) menu_dirty: bool,
	icon_progress: IconCatalogProgress,
	wait_started: Option<Duration>,
	showing_loading: bool,
}

#[derive(Resource, Default, Clone, Copy)]
pub(crate) struct CharacterInventorySession {
	pub(crate) state: InventoryMenuSession,
	rendered_section: Option<character_ui_menu::InventorySection>,
	rendered_slot: Option<usize>,
	icon_batch: Option<(IconCatalogProgress, u8)>,
	rendered_height: f32,
	rendered_device: Option<InputPromptDevice>,
	rendered_drawer: Option<character_ui_menu::InventoryDrawerMode>,
	rendered_expanded_section: Option<Option<character_ui_menu::InventorySection>>,
}

impl CharacterInventorySession {
	// The input router captures a menu entity. Avoid replacing that target
	// every frame as individual thumbnail jobs finish. A quiet interval also
	// flushes partial results if a capture never completes.
	fn icons_ready_to_paint(&mut self, progress: IconCatalogProgress) -> bool {
		if progress.all_terminal() {
			return true;
		}
		let (previous, quiet) = self.icon_batch.get_or_insert((progress, 0));
		if *previous != progress {
			*previous = progress;
			*quiet = 0;
		}
		*quiet = quiet.saturating_add(1);
		*quiet >= 8
	}

	pub(crate) fn remap_after_drop(&mut self, index: usize) {
		self.state.remap_after_drop(index);
	}
}

#[derive(Component)]
struct CharacterPanelViewport;

#[derive(Component)]
struct CharacterPanelBody;

/// Inventory host whose reserved preview rectangle frames the live character camera.
#[derive(Component)]
pub struct CharacterInventoryViewport;

/// Left grid cell. Overlay pickers spawn here so they cannot cover the HUD.
#[derive(Component)]
pub(crate) struct CharacterOverlaySlot;

#[derive(Component)]
struct CharacterSaveCorner;

#[derive(Component)]
struct CharacterBackCorner;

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
			icons.catalog_entry(key, true).and_then(|entry| entry.ready_image())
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

	fn viewport_for_key(&mut self, _key: u64) -> Option<Entity> {
		None
	}
}

pub fn request_show_character(commands: &mut Commands) {
	commands.spawn(RequestShowCharacter);
}

pub struct CharacterScreenPlugin;

impl Plugin for CharacterScreenPlugin {
	fn build(&self, app: &mut App) {
		app.add_plugins(MaybraidCharacterMenuRendererPlugin::<MenuEvent>::default());
		if !app.is_plugin_added::<SkillMapTileMaterialPlugin>() {
			app.add_plugins(SkillMapTileMaterialPlugin);
		}
		if !app.is_plugin_added::<CharacterLeavePromptPlugin>() {
			app.add_plugins(CharacterLeavePromptPlugin);
		}
		if !app.is_plugin_added::<CharacterDropPromptPlugin>() {
			app.add_plugins(CharacterDropPromptPlugin);
		}
		if !app.is_plugin_added::<ItemIconPlugin>() {
			app.add_plugins(ItemIconPlugin);
		}
		app.init_resource::<CharacterMenuState>()
			.init_resource::<CharacterUiSyncState>()
			.init_resource::<OverlaySelectState>()
			.init_resource::<OverlayUiSyncState>()
			.init_resource::<CharacterInventorySession>()
			.add_observer(on_overlay_open)
			.add_observer(on_overlay_close)
			.add_observer(on_menu_activate)
			.add_observer(on_menu_focus)
			.add_observer(on_short_text_change)
			.add_systems(Update, release_face_focus.in_set(CharacterHudSystems::Input))
			.add_systems(Update, discover_menu_item_icons.in_set(ItemIconSystems::Discover))
			.add_systems(
				Update,
				(
					drag_build_slider,
					sync_character_ui,
					sync_inventory_overlay,
					sync_overlay_select,
					sync_spin_reveal_item_icon,
				)
					.chain()
					.in_set(CharacterHudSystems::Sync),
			);
		add_menu_show_systems(app, apply_show_character);
	}
}

fn apply_show_character(
	mut commands: Commands,
	asset_server: Res<AssetServer>,
	requests: Query<(), With<RequestShowCharacter>>,
	screens: MenuScreens,
	menu_state: Res<CharacterMenuState>,
	baseline: Option<Res<CharacterEditBaseline>>,
	mut sync_state: ResMut<CharacterUiSyncState>,
	mut overlay: ResMut<OverlaySelectState>,
	mut overlay_sync: ResMut<OverlayUiSyncState>,
	mut active_overlay: ResMut<ActiveOverlayKey>,
	mut stack: ResMut<MenuModalStack>,
	icons: Option<Res<ItemIconCache>>,
) {
	if screens.take(&mut commands, &requests).is_none() {
		return;
	}
	overlay.open = None;
	overlay_sync.open = None;
	overlay_sync.menu_dirty = false;
	active_overlay.0 = None;
	stack.close(MenuModalId::OVERLAY_SELECT);
	sync_state.menu_dirty = false;
	sync_state.save_label = save_chrome(&menu_state.0, baseline.as_deref());
	sync_state.icon_progress = character_icon_progress(&menu_state.0, icons.as_deref());
	let (viewport, save_corner, back_corner) =
		spawn_character_ui_shell(&mut commands, asset_server.as_ref(), menu_state.0.is_create());
	rebuild_character_ui_panel(
		&mut commands,
		&HudFonts::load(asset_server.as_ref()),
		menu_state.as_ref(),
		baseline.as_deref(),
		[viewport],
		Some(save_corner),
		Some(back_corner),
		&[],
		icons.as_deref(),
	);
}

fn sync_character_ui(
	mut commands: Commands,
	asset_server: Res<AssetServer>,
	screens: Query<Entity, With<CharacterScreen>>,
	menu_state: Res<CharacterMenuState>,
	baseline: Option<Res<CharacterEditBaseline>>,
	mut sync_state: ResMut<CharacterUiSyncState>,
	viewports: Query<(Entity, Option<&HudMenu>), With<CharacterPanelViewport>>,
	save_corners: Query<Entity, With<CharacterSaveCorner>>,
	back_corners: Query<Entity, With<CharacterBackCorner>>,
	icons: Option<Res<ItemIconCache>>,
) {
	if screens.is_empty() {
		return;
	}
	let save_label = save_chrome(&menu_state.0, baseline.as_deref());
	let icon_progress = character_icon_progress(&menu_state.0, icons.as_deref());
	if !sync_state.menu_dirty
		&& !menu_state.is_changed()
		&& sync_state.save_label == save_label
		&& sync_state.icon_progress == icon_progress
	{
		return;
	}
	sync_state.menu_dirty = false;
	sync_state.save_label = save_label;
	sync_state.icon_progress = icon_progress;
	let previous: Vec<(Entity, Option<HudMenu>)> =
		viewports.iter().map(|(entity, menu)| (entity, menu.copied())).collect();
	let save_corner = save_corners.iter().next();
	let back_corner = back_corners.iter().next();
	rebuild_character_ui_panel(
		&mut commands,
		&HudFonts::load(asset_server.as_ref()),
		menu_state.as_ref(),
		baseline.as_deref(),
		previous.iter().map(|(entity, _)| *entity),
		save_corner,
		back_corner,
		&previous,
		icons.as_deref(),
	);
}

fn spawn_character_ui_shell(
	commands: &mut Commands,
	assets: &AssetServer,
	creating: bool,
) -> (Entity, Entity, Entity) {
	// Start belongs to the leave prompt. Selecting the highlighted row as
	// well would change a slider or hairstyle while saving.
	let mut controller = MenuController::default();
	controller.start = maybraid_menu_controller::MenuStartPolicy::Shell;
	let mut viewport = Entity::PLACEHOLDER;
	let mut save_corner = Entity::PLACEHOLDER;
	let mut back_corner = Entity::PLACEHOLDER;
	commands
		.spawn((
			CharacterScreen,
			MenuScreen,
			controller,
			Node {
				position_type: PositionType::Absolute,
				width: percent(100),
				height: percent(100),
				min_height: px(0),
				..default()
			},
			Pickable::IGNORE,
		))
		.with_children(|root| {
			root.spawn((character_screen_grid_node(), Pickable::IGNORE))
				.with_children(|grid| {
					grid.spawn((
						CharacterOverlaySlot,
						Node {
							grid_row: GridPlacement::start(1),
							grid_column: GridPlacement::start(1),
							width: Val::Percent(100.0),
							height: Val::Percent(100.0),
							min_width: Val::Px(0.0),
							min_height: Val::Px(0.0),
							..default()
						},
						Pickable::IGNORE,
					));
					grid.spawn((
						CharacterPanelBody,
						Node {
							grid_row: GridPlacement::start(1),
							grid_column: GridPlacement::start(2),
							width: Val::Percent(100.0),
							height: Val::Percent(100.0),
							min_width: Val::Px(0.0),
							min_height: px(0),
							padding: UiRect::all(Val::Px(MENU_LIST_PAD)),
							flex_direction: FlexDirection::Column,
							overflow: Overflow::clip(),

							..default()
						},
						BackgroundColor(menu_region_wash()),
						Pickable::IGNORE,
					))
					.with_children(|shell| {
						shell.spawn((
							Text::new(if creating { "Create character" } else { "Character" }),
							TextFont {
								font: assets.load(menu_components::RIVER_TITLE).into(),
								font_size: FontSize::Px(35.),
								..default()
							},
							TextColor(menu_components::RIVER_GOLD),
							Node { margin: UiRect::new(px(8), px(0), px(0), px(12)), ..default() },
							Pickable::IGNORE,
						));
						shell.spawn((
							Node {
								width: percent(100),
								height: px(1),
								margin: UiRect::bottom(px(10)),
								..default()
							},
							BackgroundColor(menu_components::theme::RIVER_RULE),
							Pickable::IGNORE,
						));
						viewport = spawn_scroll_pane(
							shell,
							CharacterPanelViewport,
							AlignItems::FlexEnd,
							PANEL_ROW_GAP,
						);
					});
				});
			save_corner = root
				.spawn((
					CharacterSaveCorner,
					GlobalZIndex(90),
					Node {
						position_type: PositionType::Absolute,
						right: Val::Px(CORNER_INSET),
						bottom: Val::Px(CORNER_BOTTOM),
						flex_direction: FlexDirection::Column,
						align_items: AlignItems::FlexEnd,
						..default()
					},
				))
				.id();
			back_corner = root
				.spawn((
					CharacterBackCorner,
					GlobalZIndex(90),
					Node {
						position_type: PositionType::Absolute,
						left: Val::Px(CORNER_INSET),
						bottom: Val::Px(CORNER_BOTTOM),
						flex_direction: FlexDirection::Column,
						align_items: AlignItems::FlexStart,
						..default()
					},
				))
				.id();
		});
	(viewport, save_corner, back_corner)
}

fn rebuild_character_ui_panel(
	commands: &mut Commands,
	fonts: &HudFonts,
	menu_state: &CharacterMenuState,
	baseline: Option<&CharacterEditBaseline>,
	viewports: impl IntoIterator<Item = Entity>,
	save_corner: Option<Entity>,
	back_corner: Option<Entity>,
	previous: &[(Entity, Option<HudMenu>)],
	icons: Option<&ItemIconCache>,
) {
	let mut prewarm = Vec::new();
	for viewport in viewports {
		let keep = previous
			.iter()
			.find(|(entity, _)| *entity == viewport)
			.and_then(|(_, menu)| *menu);
		let Ok(mut entity) = commands.get_entity(viewport) else {
			continue;
		};
		entity.despawn_related::<Children>();
		let mut item_count = 0;
		entity.with_children(|panel| {
			item_count = populate_character_ui_panel(
				panel,
				fonts,
				menu_state,
				viewport,
				&mut prewarm,
				icons,
			);
		});
		drop(entity);
		if let Some(corner) = back_corner {
			if let Ok(mut corner) = commands.get_entity(corner) {
				corner.despawn_related::<Children>();
				corner.with_children(|corner| {
					spawn_corner_action(corner, fonts, "Back", ScreenBack);
				});
			}
		}
		if let Some(corner) = save_corner {
			if let Ok(mut corner) = commands.get_entity(corner) {
				corner.despawn_related::<Children>();
				if let Some(label) = save_chrome(&menu_state.0, baseline) {
					corner.with_children(|corner| {
						spawn_corner_action(
							corner,
							fonts,
							label,
							(
								MenuButton(MenuEvent::Save),
								HudMenuItem { index: item_count, menu: viewport },
							),
						);
					});
					item_count += 1;
				}
			}
		}
		if let Ok(mut entity) = commands.get_entity(viewport) {
			entity.insert(HudMenu::retain(item_count, keep));
		}
	}
}

fn populate_character_ui_panel(
	panel: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	menu_state: &CharacterMenuState,
	hud_menu: Entity,
	prewarm: &mut Vec<character_ui_menu::ThumbnailRequest>,
	icons: Option<&ItemIconCache>,
) -> usize {
	let mut thumbnails = CatalogThumbs { icons };
	let mut context = RenderContext {
		fonts,
		thumbnails: &mut thumbnails,
		asset_thumbnails: AssetThumbnailDisplay::None,
		prewarm,
		hud_menu,
		hud_item_count: 0,
		interactive: true,
		lock_appearance: menu_state.0.appearance_locked(),
		catalog_columns: PANEL_TILE_COLUMNS,
		catalog_thumb_px: CATALOG_THUMB_PX,
		retain_key: None,
		retained_index: None,
	};
	MaybraidMenuSink::new(MenuJustify::Left).render_nodes(
		&menu_state.0.menu_nodes(),
		panel,
		&mut context,
	);
	context.hud_item_count
}

fn sync_overlay_select(
	mut commands: Commands,
	asset_server: Res<AssetServer>,
	time: Res<Time>,
	mut slots: Query<(Entity, &mut Node), With<CharacterOverlaySlot>>,
	overlays: Query<Entity, With<OverlaySelectRoot>>,
	viewports: Query<(Entity, Option<&HudMenu>), With<OverlaySelectViewport>>,
	menu_state: Res<CharacterMenuState>,
	overlay: Res<OverlaySelectState>,
	mut overlay_sync: ResMut<OverlayUiSyncState>,
	icons: Option<Res<ItemIconCache>>,
	prompt_device: Res<InputPromptDevice>,
	focus: Res<InventoryFocusHint>,
) {
	if overlay.open == Some(INVENTORY_LABEL) {
		return;
	}
	let Ok((slot, mut picker)) = slots.single_mut() else {
		for entity in &overlays {
			commands.entity(entity).try_despawn();
		}
		return;
	};
	// Fit and palette editors replace the main controls. Keep the model in the same place
	// and use the left column for the full catalog pickers as before.
	let column = GridPlacement::start(
		if matches!(overlay.open, Some("Colors" | "Features" | "Build" | "Dress" | "Armory")) {
			2
		} else {
			1
		},
	);
	if picker.grid_column != column {
		picker.grid_column = column;
	}
	let icon_progress = overlay_icon_progress(&menu_state.0, overlay.open, icons.as_deref());
	let menu_changed = overlay_sync.menu_dirty
		|| menu_state.is_changed()
		|| overlay_sync.icon_progress != icon_progress;
	let open_changed = overlay_sync.open != overlay.open;
	let inventory_ready = inventory_overlay_ready(
		&menu_state.0,
		overlay.open,
		icons.as_deref(),
		overlay_sync.wait_started,
		time.elapsed(),
	);
	if inventory_overlay_should_warn_timeout(
		overlay_sync.showing_loading,
		&menu_state.0,
		overlay.open,
		icons.as_deref(),
		overlay_sync.wait_started,
		time.elapsed(),
	) {
		let waited = overlay_sync
			.wait_started
			.map(|started| time.elapsed().saturating_sub(started))
			.unwrap_or(Duration::ZERO);
		warn!(
			waited_secs = waited.as_secs_f32(),
			"inventory icons timed out; showing the layout without every capture"
		);
	}
	let loading_flip = overlay_sync.showing_loading && inventory_ready;
	if !open_changed && !menu_changed && !loading_flip {
		return;
	}
	overlay_sync.open = overlay.open;
	overlay_sync.menu_dirty = false;
	overlay_sync.icon_progress = icon_progress;

	let Some(key) = overlay.open else {
		for entity in &overlays {
			commands.entity(entity).try_despawn();
		}
		overlay_sync.wait_started = None;
		overlay_sync.showing_loading = false;
		return;
	};
	if open_changed && key == INVENTORY_LABEL {
		overlay_sync.wait_started = Some(time.elapsed());
	}

	let fonts = HudFonts::load(asset_server.as_ref());
	let nodes = menu_state.0.menu_nodes();
	let Some(node) = find_overlay_node(&nodes, key) else {
		for entity in &overlays {
			commands.entity(entity).try_despawn();
		}
		return;
	};

	if overlays.is_empty() || open_changed {
		for entity in &overlays {
			commands.entity(entity).try_despawn();
		}
		let mut viewport = Entity::PLACEHOLDER;
		let title_color = if menu_state.0.overlay_editable(key) { RIVER_PAPER } else { RIVER_MIST };
		let Ok(mut slot) = commands.get_entity(slot) else {
			return;
		};
		let prompts = (key == INVENTORY_LABEL).then_some((asset_server.as_ref(), *prompt_device));
		slot.with_children(|slot| {
			viewport = spawn_overlay_shell(slot, &fonts, key, title_color, prompts);
		});
		drop(slot);
		overlay_sync.showing_loading = !inventory_ready;
		populate_overlay_viewport(
			&mut commands,
			viewport,
			&fonts,
			node,
			None,
			focus.0,
			menu_state.0.overlay_editable(key),
			icons.as_deref(),
			inventory_ready,
		);
		return;
	}

	for (viewport, menu) in &viewports {
		overlay_sync.showing_loading = !inventory_ready;
		populate_overlay_viewport(
			&mut commands,
			viewport,
			&fonts,
			node,
			menu.copied(),
			focus.0,
			menu_state.0.overlay_editable(key),
			icons.as_deref(),
			inventory_ready,
		);
	}
}

fn inventory_details(
	menu: &CharacterMenu,
	inventory: &Inventory,
	assets: &AssetServer,
	height: f32,
	live: bool,
	section: character_ui_menu::InventorySection,
) -> maybraid_character_ui_menu_renderer::inventory::court::InventoryDetails {
	use character_items::{ClothingKind, InventoryItem, SkillMapKind};
	use maybraid_character_ui_menu_renderer::inventory::court::{
		InventoryDetails, ItemDetails, MapDetails,
	};
	let items = inventory
		.items
		.iter()
		.map(|item| {
			let mut stats = item.stat_rows();
			let blade = item.relic().map(|blade| {
				stats.truncate(2);
				stats.push((
					"Contact radius".into(),
					format!("{:.1} cm", blade.profile().radius * 100.),
				));
				blade.label()
			});
			let map = item
				.skill_map_spec()
				.filter(|_| section == character_ui_menu::InventorySection::Skills)
				.map(|spec| {
					let description = match spec.kind {
						SkillMapKind::Rockadder => {
							"Raise a wave of stone. The tallest blocks move outward from the seal."
						}
						SkillMapKind::Cosimo => {
							"Launch upward and strike nearby foes with a burst."
						}
						SkillMapKind::Fireball => "Cross a seal to send a fireball along your aim.",
						SkillMapKind::Dumbwave => {
							"Release a pulse that can make nearby enemies lose track of you."
						}
						SkillMapKind::RockadderFeed => {
							"Match each directional flick to its cue to raise a wave of stone."
						}
					};
					MapDetails {
						label: spec.kind.label(),
						title: spec.kind.display_name(),
						projection: maybraid_skill_map::inventory_projection(spec),
						description,
					}
				});
			let kind = match item {
				InventoryItem::Clothing { mesh, .. } => match mesh.kind() {
					ClothingKind::Upper => "Upper body",
					ClothingKind::Lower => "Lower body",
					ClothingKind::Full => "Full body",
					ClothingKind::Footwear => "Footwear",
				},
				InventoryItem::Firearm { .. } => "Firearm",
				InventoryItem::Grenade { .. } => "Charge",
				InventoryItem::Melee { .. } => "Blade",
				InventoryItem::Fisticuffs => "Unarmed",
				InventoryItem::Tanz { .. } => "Movement",
				InventoryItem::SkillMap { .. } => "Skill map",
			};
			let measures = item.relic().map(|r| {
				let p = r.profile();
				[p.length, p.recovery, p.radius * 100.]
			});
			let name = item.name();
			let short = match item {
				InventoryItem::Clothing { .. } | InventoryItem::Firearm { .. } => {
					let words = name.split_whitespace().collect::<Vec<_>>();
					words[words.len().saturating_sub(2)..].join(" ")
				}
				_ => name,
			};
			ItemDetails { stats, blade, map, kind, short, measures }
		})
		.collect();
	InventoryDetails {
		name: if menu.name.trim().is_empty() { "Unnamed".into() } else { menu.name.clone() },
		species: menu.species.value.label().into(),
		serif: Some(assets.load("fonts/noto/NotoSerif-Regular.ttf")),
		height,
		live,
		items,
	}
}

// Only visible thumbnails can invalidate the controller's current menu.
// A tanz finishing in the background must not replace a focused weapon row.
fn visible_inventory_icons(
	inventory: &Inventory,
	section: character_ui_menu::InventorySection,
	picker: bool,
) -> impl Iterator<Item = (u64, bool)> + '_ {
	use character_items::InventorySlot;
	use character_ui_menu::InventorySection;
	let slot = match section {
		InventorySection::Clothing => Some(InventorySlot::Clothing),
		InventorySection::Tools => Some(InventorySlot::Weapons),
		InventorySection::Tanzes => Some(InventorySlot::Tanzes),
		// Skill maps use static artwork. Lubikan accounts have a separate ledger.
		InventorySection::Skills | InventorySection::Lubikan => None,
	};
	inventory.items.iter().enumerate().filter_map(move |(i, item)| {
		if Some(item.slot()) != slot || (!picker && inventory.rank(i).is_none()) {
			return None;
		}
		if let Some(id) = item.tanz_id() {
			return Some((tanz_user::TanzPose(id).icon_catalog_key(), true));
		}
		Some((item.icon_catalog_key()?, item.catalog_thumb_is_silhouette()))
	})
}

fn sync_inventory_overlay(
	(windows, screens): (
		Query<&Window, With<bevy::window::PrimaryWindow>>,
		Query<Entity, With<CharacterScreen>>,
	),
	mut commands: Commands,
	assets: Res<AssetServer>,
	return_to: Option<Res<crate::session::CharacterEditorReturn>>,

	viewports: Query<Entity, With<CharacterInventoryViewport>>,
	sessions: Query<Ref<InventoryMenuSession>, With<CharacterInventoryViewport>>,
	mut panel_body: Query<
		&mut Visibility,
		(With<CharacterPanelBody>, Without<CharacterBackCorner>),
	>,
	mut save_corners: Query<
		&mut Visibility,
		(With<CharacterSaveCorner>, Without<CharacterBackCorner>, Without<CharacterPanelBody>),
	>,
	mut back_corners: Query<
		&mut Visibility,
		(With<CharacterBackCorner>, Without<CharacterPanelBody>),
	>,
	menu_state: Res<CharacterMenuState>,
	overlay: Res<OverlaySelectState>,
	mut overlay_sync: ResMut<OverlayUiSyncState>,
	mut remembered: ResMut<CharacterInventorySession>,
	icons: Option<Res<ItemIconCache>>,
	catalog: Option<Res<lubikans::LubikanCatalog>>,
	device: Res<InputPromptDevice>,
) {
	let open = overlay.open == Some(INVENTORY_LABEL);
	let beside_preview =
		matches!(overlay.open, Some("Colors" | "Features" | "Build" | "Dress" | "Armory"));
	if let Ok(mut body) = panel_body.single_mut() {
		*body = if open || beside_preview { Visibility::Hidden } else { Visibility::Inherited };
	}
	for mut visibility in &mut save_corners {
		*visibility =
			if open || beside_preview { Visibility::Hidden } else { Visibility::Inherited };
	}
	for mut visibility in &mut back_corners {
		*visibility =
			if open || beside_preview { Visibility::Hidden } else { Visibility::Inherited };
	}
	if !open {
		if let Some(session) = sessions.iter().next() {
			remembered.state = *session;
		}
		if !viewports.is_empty() || overlay_sync.open == Some(INVENTORY_LABEL) {
			for viewport in &viewports {
				commands.entity(viewport).try_despawn();
			}
			overlay_sync.open = None;
			overlay_sync.menu_dirty = false;
			overlay_sync.wait_started = None;
			overlay_sync.showing_loading = false;
		}
		return;
	}
	let Some(inventory) = menu_state.0.inventory.as_ref() else { return };
	let session = sessions.iter().next().map(|session| *session).unwrap_or(remembered.state);
	let ledger = session.section == character_ui_menu::InventorySection::Lubikan;
	let icon_progress = icons
		.as_deref()
		.map(|cache| {
			if ledger {
				let needs = InventoryLayout::capture_needs(
					inventory,
					&menu_state.0.lubikans,
					catalog.as_deref(),
				);
				cache.catalog_progress(needs.iter().map(|need| (need.key, need.silhouette)))
			} else {
				cache.catalog_progress(visible_inventory_icons(
					inventory,
					session.section,
					session.picker_source.is_some(),
				))
			}
		})
		.unwrap_or_default();
	let height = windows.single().map_or(720., Window::height);
	let slot = session.picker_source.map(|s| s.ordinal);
	let tool_slot = session
		.picker_source
		.filter(|_| session.section == character_ui_menu::InventorySection::Tools)
		.map(|source| source.ordinal);
	let open_changed = overlay_sync.open != overlay.open;
	let menu_changed = overlay_sync.menu_dirty
		|| menu_state.is_changed()
		|| (ledger && catalog.as_ref().is_some_and(|catalog| catalog.is_changed()))
		|| remembered.rendered_section != Some(session.section)
		|| remembered.rendered_slot != slot
		|| remembered.rendered_device != Some(*device)
		|| (remembered.rendered_height - height).abs() > 0.5
		|| remembered.rendered_drawer != Some(session.drawer)
		|| remembered.rendered_expanded_section != Some(session.expanded_section);
	// The editor remains usable during icon capture. Progress refreshes the thumbnails.
	if !open_changed
		&& !menu_changed
		&& (overlay_sync.icon_progress == icon_progress
			|| !remembered.icons_ready_to_paint(icon_progress))
	{
		remembered.state = session;
		return;
	}
	overlay_sync.open = overlay.open;
	overlay_sync.menu_dirty = false;
	overlay_sync.icon_progress = icon_progress;
	remembered.icon_batch = None;

	let fonts = HudFonts::load(assets.as_ref());
	let viewport = if let Some(viewport) = viewports.iter().next() {
		viewport
	} else {
		let Ok(screen) = screens.single() else { return };
		let mut viewport = Entity::PLACEHOLDER;
		let Ok(mut screen) = commands.get_entity(screen) else { return };
		screen.with_children(|screen| {
			viewport = spawn_inventory_viewport(screen, remembered.state);
		});
		viewport
	};
	commands.entity(viewport).insert(CharacterInventoryViewport);
	let live = return_to.is_some_and(|r| r.uses_live_world_player());
	let layout = InventoryLayout::for_picker(
		inventory,
		&menu_state.0.lubikans,
		catalog.as_deref(),
		tool_slot,
	);
	let mut thumbnails = CatalogThumbs { icons: icons.as_deref() };
	let session = sessions.get(viewport).map(|session| *session).unwrap_or(session);
	maybraid_character_ui_menu_renderer::inventory::fill_inventory_with_details(
		&mut commands,
		viewport,
		&fonts,
		assets.as_ref(),
		*device,
		&layout.node,
		menu_state.0.overlay_editable(INVENTORY_LABEL),
		&session,
		&mut thumbnails,
		&inventory_details(
			&menu_state.0,
			inventory,
			assets.as_ref(),
			height,
			live,
			session.section,
		),
	);
	remembered.state = session;
	remembered.rendered_section = Some(session.section);
	remembered.rendered_slot = slot;
	remembered.rendered_height = height;
	remembered.rendered_device = Some(*device);
	remembered.rendered_drawer = Some(session.drawer);
	remembered.rendered_expanded_section = Some(session.expanded_section);
	overlay_sync.showing_loading = false;
}

/// Convert an owned catalog choice into assignment at the AIOP-selected position.
fn inventory_slot_event(
	event: MenuEvent,
	section: character_ui_menu::InventorySection,
	position: usize,
) -> Option<MenuEvent> {
	use character_items::InventorySlot;
	use character_ui_menu::InventorySection;
	match event {
		MenuEvent::EquipInventory(index) | MenuEvent::UnequipInventory(index) => {
			let slot = match section {
				InventorySection::Clothing => InventorySlot::Clothing,
				InventorySection::Tools => InventorySlot::Weapons,
				InventorySection::Skills => InventorySlot::Skills,
				InventorySection::Tanzes => InventorySlot::Tanzes,
				InventorySection::Lubikan => return None,
			};
			let (position, hand) = if slot == InventorySlot::Weapons {
				use character_items::ToolHand;
				(
					position / 2,
					Some(if position % 2 == 0 { ToolHand::Left } else { ToolHand::Right }),
				)
			} else {
				(position, None)
			};
			Some(MenuEvent::AssignInventorySlot { slot, position, hand, index })
		}
		MenuEvent::MoveLubikan { account, .. }
			if section == InventorySection::Lubikan && !account.is_self() =>
		{
			Some(MenuEvent::AssignLubikanSlot { position, account })
		}
		_ => None,
	}
}

fn spawn_inventory_viewport(
	parent: &mut ChildSpawnerCommands,
	session: InventoryMenuSession,
) -> Entity {
	parent
		.spawn((
			CharacterInventoryViewport,
			InventorySlotEvent(inventory_slot_event),
			OverlaySelectRoot,
			session,
			Node {
				position_type: PositionType::Absolute,
				left: Val::Px(0.0),
				top: Val::Px(0.0),
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				..default()
			},
			BackgroundColor(Color::srgba(0.06, 0.13, 0.16, 0.09)),
			Pickable::IGNORE,
		))
		.id()
}

fn inventory_overlay_ready(
	menu: &CharacterMenu,
	open: Option<&'static str>,
	icons: Option<&ItemIconCache>,
	wait_started: Option<Duration>,
	now: Duration,
) -> bool {
	if open != Some(INVENTORY_LABEL) {
		return true;
	}
	let Some(inventory) = menu.inventory.as_ref() else {
		return true;
	};
	let captures = InventoryLayout::capture_needs(inventory, &menu.lubikans, None);
	inventory_captures_ready(&captures, icons, wait_started, now)
}

fn inventory_captures_ready(
	captures: &[character_creation_menus::InventoryIconNeed],
	icons: Option<&ItemIconCache>,
	wait_started: Option<Duration>,
	now: Duration,
) -> bool {
	let reports = captures.iter().map(|need| {
		icons.is_some_and(|cache| cache.catalog_need_is_terminal(need.key, need.silhouette))
	});
	let waited = wait_started
		.map(|started| now.saturating_sub(started))
		.unwrap_or(Duration::ZERO);
	inventory_paint_state(reports, waited, INVENTORY_CAPTURE_TIMEOUT) == InventoryPaint::Ready
}

fn inventory_overlay_should_warn_timeout(
	showing_loading: bool,
	menu: &CharacterMenu,
	open: Option<&'static str>,
	icons: Option<&ItemIconCache>,
	wait_started: Option<Duration>,
	now: Duration,
) -> bool {
	if !showing_loading || open != Some(INVENTORY_LABEL) {
		return false;
	}
	let Some(inventory) = menu.inventory.as_ref() else {
		return false;
	};
	let layout = InventoryLayout::character_menu(inventory);
	let waited = wait_started
		.map(|started| now.saturating_sub(started))
		.unwrap_or(Duration::ZERO);
	waited >= INVENTORY_CAPTURE_TIMEOUT
		&& !layout.captures.iter().all(|need| {
			icons.is_some_and(|cache| cache.catalog_need_is_terminal(need.key, need.silhouette))
		})
}

fn inventory_icon_needs(inventory: &Inventory) -> Vec<(u64, bool)> {
	InventoryLayout::character_menu(inventory)
		.captures
		.iter()
		.map(|need| (need.key, need.silhouette))
		.collect()
}

fn character_icon_progress(
	menu: &CharacterMenu,
	icons: Option<&ItemIconCache>,
) -> IconCatalogProgress {
	let Some(inventory) = menu.inventory.as_ref() else {
		return IconCatalogProgress::default();
	};
	overlay_progress(icons, &inventory_icon_needs(inventory))
}

fn overlay_icon_progress(
	menu: &CharacterMenu,
	open: Option<&'static str>,
	icons: Option<&ItemIconCache>,
) -> IconCatalogProgress {
	if open != Some(INVENTORY_LABEL) {
		return IconCatalogProgress::default();
	}
	let Some(inventory) = menu.inventory.as_ref() else {
		return IconCatalogProgress::default();
	};
	overlay_progress(icons, &inventory_icon_needs(inventory))
}

fn overlay_progress(icons: Option<&ItemIconCache>, needs: &[(u64, bool)]) -> IconCatalogProgress {
	icons
		.map(|cache| cache.catalog_progress(needs.iter().copied()))
		.unwrap_or_default()
}

fn populate_overlay_viewport<E: Copy + Send + Sync + 'static>(
	commands: &mut Commands,
	viewport: Entity,
	fonts: &HudFonts,
	node: &character_ui_menu::MenuNode<E>,
	previous: Option<HudMenu>,
	retain: Option<InventoryItemKey>,
	interactive: bool,
	icons: Option<&ItemIconCache>,
	ready: bool,
) {
	if ready {
		let mut thumbnails = CatalogThumbs { icons };
		fill_inventory_layout(
			commands,
			viewport,
			fonts,
			node,
			interactive,
			previous,
			retain,
			&mut thumbnails,
		);
	} else {
		fill_inventory_loading(commands, viewport, fonts);
	}
	if let Ok(mut entity) = commands.get_entity(viewport) {
		entity.insert(HudOverlayMenu);
	}
}

fn discover_menu_item_icons(
	menu_state: Res<CharacterMenuState>,
	spin_items: Option<Res<SpinRevealItems>>,
	mut discovery: ResMut<ItemIconDiscovery>,
	mut subjects: ResMut<ItemCaptureSubjects>,
	mut poses: ResMut<PoseCaptureSubjects>,
	mut cache: ResMut<ItemIconCache>,
	mut client: CaptureClient,
) {
	request_self_lubikan_icon(&mut discovery, &mut client, &mut cache);
	if let Some(inventory) = menu_state.0.inventory.as_ref() {
		request_inventory_icons(inventory, &mut discovery, &mut subjects, &mut client, &mut cache);
		request_inventory_tanz_icons(
			inventory,
			&mut discovery,
			&mut poses,
			&mut client,
			&mut cache,
		);
	}
	if let Some(spin) = spin_items.as_deref() {
		let bag = Inventory { items: spin.0.clone(), ..Inventory::default() };
		request_inventory_icons(&bag, &mut discovery, &mut subjects, &mut client, &mut cache);
		request_inventory_tanz_icons(&bag, &mut discovery, &mut poses, &mut client, &mut cache);
	}
}

/// The grant gallery paints every item on the screen. Hide the old single-item
/// catalog PNG so it cannot stack over the grid.
fn sync_spin_reveal_item_icon(mut hosts: Query<&mut Visibility, With<SkillMapSpinRevealHud>>) {
	for mut visibility in &mut hosts {
		*visibility = Visibility::Hidden;
	}
}

fn on_overlay_open(
	open: On<OverlayOpen>,
	mut overlay: ResMut<OverlaySelectState>,
	mut active_overlay: ResMut<ActiveOverlayKey>,
	mut stack: ResMut<MenuModalStack>,
	screens: Query<Entity, With<CharacterScreen>>,
) {
	if screens.is_empty() {
		return;
	}
	overlay.open = Some(open.event().key);
	active_overlay.0 = Some(open.event().key);
	stack.open(MenuModalLayer::OVERLAY_SELECT);
}

fn on_overlay_close(
	_close: On<OverlayClose>,
	mut overlay: ResMut<OverlaySelectState>,
	mut active_overlay: ResMut<ActiveOverlayKey>,
	mut stack: ResMut<MenuModalStack>,
	mut interaction: ResMut<InventoryInteraction>,
	mut focus: ResMut<InventoryFocusHint>,
	screens: Query<Entity, With<CharacterScreen>>,
) {
	if screens.is_empty() {
		return;
	}
	overlay.open = None;
	active_overlay.0 = None;
	*interaction = InventoryInteraction::Browse;
	focus.0 = None;
	stack.close(MenuModalId::OVERLAY_SELECT);
}

// Repainting a menu recreates its entities. Retain the field, not the
// previous track entity, until release, even outside the painted rail.
fn drag_build_slider(
	mouse: Option<Res<ButtonInput<MouseButton>>>,
	mut drag: Local<Option<character_creation_menus::CharacterField>>,
	tracks: Query<(
		Entity,
		&maybraid_character_ui_menu_renderer::sink::SliderTrack<MenuEvent>,
		&bevy::ui::RelativeCursorPosition,
	)>,
	mut commands: Commands,
) {
	let Some(mouse) = mouse else {
		return;
	};
	if !mouse.pressed(MouseButton::Left) {
		*drag = None;
		return;
	}
	for (entity, track, cursor) in &tracks {
		let MenuEvent::SliderDelta(field, _) = track.0 else {
			continue;
		};
		if mouse.just_pressed(MouseButton::Left) && cursor.cursor_over {
			*drag = Some(field);
		}
		if *drag != Some(field) {
			continue;
		}
		let Some(pos) = cursor.normalized else {
			continue;
		};
		let delta = (pos.x + 0.5).clamp(0., 1.) - track.1;
		if delta.abs() >= 0.005 {
			commands.trigger(MenuActivate { entity, choice: MenuEvent::SliderDelta(field, delta) });
		}
	}
}

fn on_menu_activate(
	mut activate: On<MenuActivate<MenuEvent>>,
	mut menu_state: ResMut<CharacterMenuState>,
	mut menu_events: MessageWriter<CharacterMenuEvent<MenuEvent>>,
	mut ui_sync: ResMut<CharacterUiSyncState>,
	mut overlay: ResMut<OverlaySelectState>,
	mut overlay_sync: ResMut<OverlayUiSyncState>,
	mut active_overlay: ResMut<ActiveOverlayKey>,
	mut stack: ResMut<MenuModalStack>,
	mut focus: ResMut<InventoryFocusHint>,
	screens: Query<Entity, With<CharacterScreen>>,
	parents: Query<&ChildOf>,
	mut inventory_sessions: Query<&mut InventoryMenuSession>,
) {
	if screens.is_empty() {
		return;
	}
	// This is a global observer: bubbling would apply the same domain edit
	// again at each tile/grid/pane ancestor (one move could reach the end).
	activate.propagate(false);
	let event = activate.event().choice;
	if !menu_state.0.apply(event) {
		// A rejected candidate leaves the picker usable for the next choice.
		if matches!(
			event,
			MenuEvent::AssignInventorySlot { .. } | MenuEvent::AssignLubikanSlot { .. }
		) {
			if let Some(viewport) = std::iter::once(activate.entity)
				.chain(parents.iter_ancestors(activate.entity))
				.find(|entity| inventory_sessions.contains(*entity))
			{
				if let Ok(mut session) = inventory_sessions.get_mut(viewport) {
					if let Some(source) = &mut session.picker_source {
						source.attempted_item = None;
					}
				}
			}
		}
		return;
	}
	match event {
		MenuEvent::AssignInventorySlot {
			slot: character_items::InventorySlot::Weapons,
			index,
			position,
			hand,
			..
		} => {
			// A transfer can close an earlier row. A clear has no equipped candidate
			// to acknowledge, so finish from the accepted model rather than waiting
			// for a tile at the previous ordinal.
			let Some(bag) = menu_state.0.inventory.as_ref() else { return };
			let rank = bag.rank(index);
			let row = rank.map(|r| usize::from(r - 1)).unwrap_or(position.min(bag.weapons.len()));
			let right = bag.weapons.get(row).map_or(
				hand == Some(character_items::ToolHand::Right),
				|tool| {
					let split =
						bag.items[tool.primary()].grip() == Some(character_items::Grip::OneHand);
					split
						&& if rank.is_some() {
							tool.hands()[1] == Some(index)
						} else {
							hand == Some(character_items::ToolHand::Right)
						}
				},
			);
			focus.0 = rank.map(|_| InventoryItemKey {
				index,
				equipped: true,
				region: InventoryRegion::Equipped,
			});
			if let Some(viewport) = std::iter::once(activate.entity)
				.chain(parents.iter_ancestors(activate.entity))
				.find(|entity| inventory_sessions.contains(*entity))
			{
				if let Ok(mut session) = inventory_sessions.get_mut(viewport) {
					session.picker_source = None;
					session.region = InventoryRegion::Equipped;
					session.focus_slot(
						character_ui_menu::InventorySection::Tools,
						row * 2 + usize::from(right),
						focus.0,
					);
				}
			}
		}
		MenuEvent::EquipInventory(index)
		| MenuEvent::AssignInventorySlot { index, .. }
		| MenuEvent::MoveEquippedInventory { index, .. } => {
			focus.0 =
				Some(InventoryItemKey { index, equipped: true, region: InventoryRegion::Equipped });
		}
		MenuEvent::MoveLubikan { account, .. } | MenuEvent::AssignLubikanSlot { account, .. } => {
			focus.0 = menu_state
				.0
				.inventory
				.as_ref()
				.and_then(|inventory| {
					character_creation_menus::InventoryLayout::lubikan_item_key(
						inventory,
						&menu_state.0.lubikans,
						account,
					)
				})
				.map(|index| InventoryItemKey {
					index,
					equipped: true,
					region: InventoryRegion::Equipped,
				});
		}
		MenuEvent::UnequipInventory(index) => {
			focus.0 =
				Some(InventoryItemKey { index, equipped: false, region: InventoryRegion::Drawer });
		}
		_ => {}
	}
	ui_sync.menu_dirty = true;
	overlay_sync.menu_dirty = true;
	menu_events.write(CharacterMenuEvent::Menu(event));
	if let Some(key) = overlay.open {
		let nodes = menu_state.0.menu_nodes();
		if find_overlay_node(&nodes, key).is_some_and(overlay_closes_on_pick) {
			overlay.open = None;
			active_overlay.0 = None;
			stack.close(MenuModalId::OVERLAY_SELECT);
		}
	}
}

/// Name fields and overlay launchers have no MenuButton payload, so
/// emit_hud_focus cannot send a MenuFocus for them. A close-up must
/// still end when the selected row becomes one of these.
fn release_face_focus(
	panels: Query<(Entity, &HudMenu), (With<CharacterPanelViewport>, Changed<HudMenu>)>,
	buttons: Query<&HudMenuItem, With<MenuButton<MenuEvent>>>,
	menu_state: Res<CharacterMenuState>,
	mut events: MessageWriter<CharacterMenuEvent<MenuEvent>>,
) {
	for (entity, panel) in &panels {
		if !buttons.iter().any(|item| item.menu == entity && item.index == panel.selected) {
			events.write(CharacterMenuEvent::CameraFocus(menu_state.0.body_preview_focus()));
		}
	}
}

#[test]
fn returning_to_the_name_field_releases_the_face_camera() {
	let mut app = App::new();
	app.init_resource::<CharacterMenuState>()
		.add_message::<CharacterMenuEvent<MenuEvent>>()
		.add_systems(Update, release_face_focus);
	let menu = app
		.world_mut()
		.spawn((CharacterPanelViewport, HudMenu { selected: 1, item_count: 2 }))
		.id();
	app.world_mut().spawn((
		HudMenuItem { index: 1, menu },
		MenuButton(MenuEvent::Cycle(character_creation_menus::CharacterField::Nose, 1)),
	));
	app.update();
	assert!(app.world().resource::<Messages<CharacterMenuEvent<MenuEvent>>>().is_empty());
	app.world_mut().get_mut::<HudMenu>(menu).unwrap().selected = 0;
	app.update();
	let body = app.world().resource::<CharacterMenuState>().0.body_preview_focus();
	let mut events = app.world_mut().resource_mut::<Messages<CharacterMenuEvent<MenuEvent>>>();
	assert!(
		matches!(events.drain().next(),Some(CharacterMenuEvent::CameraFocus(focus)) if focus==body)
	);
}

fn on_menu_focus(
	focus: On<MenuFocus<MenuEvent>>,
	menu_state: Res<CharacterMenuState>,
	mut menu_events: MessageWriter<CharacterMenuEvent<MenuEvent>>,
	screens: Query<Entity, With<CharacterScreen>>,
) {
	if screens.is_empty() {
		return;
	}
	// Rows without a socket (name, swatches, body sliders) must release
	// the previous face close-up as soon as focus leaves that control.
	let camera = menu_state
		.0
		.camera_focus_for_event(focus.event().choice)
		.unwrap_or_else(|| menu_state.0.body_preview_focus());
	menu_events.write(CharacterMenuEvent::CameraFocus(camera));
}

fn on_short_text_change(
	change: On<ShortTextChange>,
	mut menu_state: ResMut<CharacterMenuState>,
	mut ui_sync: ResMut<CharacterUiSyncState>,
	baseline: Option<Res<CharacterEditBaseline>>,
	screens: Query<Entity, With<CharacterScreen>>,
) {
	if screens.is_empty() {
		return;
	}
	if change.event().key != "Name" {
		return;
	}
	let previous = save_chrome(&menu_state.0, baseline.as_deref());
	menu_state.bypass_change_detection().0.name = change.event().value.clone();
	if save_chrome(&menu_state.0, baseline.as_deref()) != previous {
		ui_sync.menu_dirty = true;
	}
}

#[cfg(test)]
mod tests {
	use super::{save_chrome, CharacterEditBaseline};
	use character_creation_menus::CharacterMenu;
	use character_items::Inventory;

	#[test]
	fn discard_restores_both_the_kin_build_and_gun_design() {
		use character_creation_menus::{CharacterField, MenuEvent};
		use character_items::{FirearmMesh, InventoryItem};
		let mut create =
			CharacterMenu::for_create(vec![InventoryItem::firearm(FirearmMesh::Bullpup)]);
		create.braidman.kin = Some(characters::kin::KinRecipe::dressed());
		let mut edit = CharacterMenu::for_saved(
			"Reed".into(),
			&create.appearance(),
			create.inventory.clone().unwrap(),
		);
		let baseline = CharacterEditBaseline::capture(&edit);
		for event in [
			MenuEvent::SliderDelta(CharacterField::KinChest, 0.23),
			MenuEvent::Cycle(CharacterField::WeaponFinish, 1),
		] {
			assert!(edit.apply(event));
			assert!(baseline.is_dirty(&edit));
			baseline.restore_into(&mut edit);
			assert!(!baseline.is_dirty(&edit));
		}
	}

	#[test]
	fn a_saved_traveler_snout_can_be_saved_or_discarded() {
		use character_creation_menus::{AssetValue, CharacterField, MenuEvent};
		use characters::{
			species::wumbus::{WumbusConfig, WumbusMouthMesh},
			CharacterAppearance,
		};
		let mut config = WumbusConfig::default_preview();
		config.snout = WumbusMouthMesh::CanineSnout;
		let mut edit = CharacterMenu::for_saved(
			"Aster".into(),
			&CharacterAppearance::Wumbus(config),
			Inventory::default(),
		);
		let original = CharacterEditBaseline::capture(&edit);
		assert!(edit.apply(MenuEvent::SetAsset(
			CharacterField::WumbusMouth,
			AssetValue::WumbusMouth(WumbusMouthMesh::Bovine)
		)));
		assert_eq!(save_chrome(&edit, Some(&original)), Some("Save Changes"));
		original.restore_into(&mut edit);
		assert_eq!(edit.appearance(), original.appearance);
		assert_eq!(save_chrome(&edit, Some(&original)), None);
	}

	#[test]
	fn save_chrome_create_and_dirty_saved() {
		let create = CharacterMenu::for_create(Vec::new());
		assert_eq!(save_chrome(&create, None), Some("Save Character"));

		let saved = CharacterMenu::for_saved(
			String::from("Misty"),
			&create.appearance(),
			Inventory::default(),
		);
		let baseline = CharacterEditBaseline::capture(&saved);
		assert_eq!(save_chrome(&saved, Some(&baseline)), None);

		let mut dirty = saved.clone();
		dirty.name = String::from("Mist");
		assert_eq!(save_chrome(&dirty, Some(&baseline)), Some("Save Changes"));
		assert!(baseline.is_dirty(&dirty));
		assert!(!baseline.is_dirty(&saved));

		baseline.restore_into(&mut dirty);
		assert_eq!(dirty.name, baseline.name);
		assert!(!baseline.is_dirty(&dirty));
	}

	#[test]
	fn catalog_thumbs_use_shaded_item_icons_when_ready() -> anyhow::Result<()> {
		use super::CatalogThumbs;
		use character_items::{FirearmMesh, InventoryItem};
		use item_icons::{CaptureId, ItemIconCache};
		use maybraid_character_ui_menu_renderer::MenuThumbnailContext;

		let item = InventoryItem::firearm(FirearmMesh::Bullpup);
		let key = item.icon_catalog_key().ok_or_else(|| anyhow::anyhow!("firearm catalog key"))?;
		let label = item.capture_id_label().ok_or_else(|| anyhow::anyhow!("firearm capture id"))?;
		let mut cache = ItemIconCache::default();
		cache.insert_shaded(CaptureId::new(label), bevy::prelude::Handle::default());
		let mut ready = CatalogThumbs { icons: Some(&cache) };
		if ready.image_for_key(key).is_none() {
			anyhow::bail!("ready catalog should show the shaded icon");
		}
		let mut pending = CatalogThumbs { icons: None };
		if pending.image_for_key(key).is_some() {
			anyhow::bail!("pending catalog should keep the placeholder");
		}
		Ok(())
	}

	#[test]
	fn catalog_thumbs_use_the_self_lubikan_silhouette() -> anyhow::Result<()> {
		use super::CatalogThumbs;
		use character_items::{self_lubikan_catalog_key, SELF_LUBIKAN_CAPTURE_LABEL};
		use item_icons::{CaptureId, ItemIconCache};
		use maybraid_character_ui_menu_renderer::MenuThumbnailContext;
		use menu_components::theme::RIVER_PAPER;

		let key = self_lubikan_catalog_key();
		let mut cache = ItemIconCache::default();
		cache.insert_silhouette(
			CaptureId::new(SELF_LUBIKAN_CAPTURE_LABEL),
			bevy::prelude::Handle::default(),
		);
		let mut ready = CatalogThumbs { icons: Some(&cache) };
		if ready.image_for_key(key).is_none() {
			anyhow::bail!("Self Lubikan tile should show the silhouette");
		}
		if ready.tint_for_key(key) != RIVER_PAPER {
			anyhow::bail!("Self Lubikan silhouette should tint yellow in the inventory");
		}
		let mut shaded_only = ItemIconCache::default();
		shaded_only.insert_shaded(
			CaptureId::new(SELF_LUBIKAN_CAPTURE_LABEL),
			bevy::prelude::Handle::default(),
		);
		let mut wrong = CatalogThumbs { icons: Some(&shaded_only) };
		if wrong.image_for_key(key).is_some() {
			anyhow::bail!("Self Lubikan tile must not use the shaded handle");
		}
		Ok(())
	}

	#[test]
	fn catalog_thumbs_use_the_fisticuffs_silhouette() -> anyhow::Result<()> {
		use super::CatalogThumbs;
		use character_items::{fisticuffs_catalog_key, FISTICUFFS_CAPTURE_LABEL};
		use item_icons::{CaptureId, ItemIconCache};
		use maybraid_character_ui_menu_renderer::MenuThumbnailContext;
		use menu_components::theme::RIVER_PAPER;

		let key = fisticuffs_catalog_key();
		let mut cache = ItemIconCache::default();
		cache.insert_silhouette(
			CaptureId::new(FISTICUFFS_CAPTURE_LABEL),
			bevy::prelude::Handle::default(),
		);
		let mut ready = CatalogThumbs { icons: Some(&cache) };
		if ready.image_for_key(key).is_none() {
			anyhow::bail!("Fisticuffs tile should show the silhouette");
		}
		if ready.tint_for_key(key) != RIVER_PAPER {
			anyhow::bail!("Fisticuffs silhouette should tint yellow in the inventory");
		}
		let mut shaded_only = ItemIconCache::default();
		shaded_only.insert_shaded(
			CaptureId::new(FISTICUFFS_CAPTURE_LABEL),
			bevy::prelude::Handle::default(),
		);
		let mut wrong = CatalogThumbs { icons: Some(&shaded_only) };
		if wrong.image_for_key(key).is_some() {
			anyhow::bail!("Fisticuffs tile must not use the shaded handle");
		}
		Ok(())
	}

	#[test]
	fn reopened_overlay_uses_existing_ready_entries() -> anyhow::Result<()> {
		use super::inventory_overlay_ready;
		use character_creation_menus::INVENTORY_LABEL;
		use character_items::{FirearmMesh, InventoryItem, SELF_LUBIKAN_CAPTURE_LABEL};
		use item_icons::{CaptureId, ItemIconCache};
		use std::time::Duration;

		let item = InventoryItem::firearm(FirearmMesh::Bullpup);
		let menu = CharacterMenu::for_create(vec![item.clone()]);
		let empty = ItemIconCache::default();
		if inventory_overlay_ready(
			&menu,
			Some(INVENTORY_LABEL),
			Some(&empty),
			Some(Duration::ZERO),
			Duration::from_millis(1),
		) {
			anyhow::bail!("missing entries must keep the overlay on the loading wheel");
		}

		let mut cache = ItemIconCache::default();
		cache.insert_silhouette(
			CaptureId::new(SELF_LUBIKAN_CAPTURE_LABEL),
			bevy::prelude::Handle::default(),
		);
		cache.insert_shaded(
			CaptureId::new(
				item.capture_id_label().ok_or_else(|| anyhow::anyhow!("firearm capture id"))?,
			),
			bevy::prelude::Handle::default(),
		);
		if !inventory_overlay_ready(
			&menu,
			Some(INVENTORY_LABEL),
			Some(&cache),
			Some(Duration::ZERO),
			Duration::from_millis(1),
		) {
			anyhow::bail!("ready entries should paint immediately on first open");
		}
		if !inventory_overlay_ready(
			&menu,
			Some(INVENTORY_LABEL),
			Some(&cache),
			Some(Duration::from_secs(12)),
			Duration::from_secs(12),
		) {
			anyhow::bail!("reopening must reuse the same ready entries, not wait again");
		}
		Ok(())
	}

	#[test]
	fn inventory_timeout_warns_only_on_loading_fallback() -> anyhow::Result<()> {
		use super::{inventory_overlay_ready, inventory_overlay_should_warn_timeout};
		use character_creation_menus::{INVENTORY_CAPTURE_TIMEOUT, INVENTORY_LABEL};
		use character_items::{FirearmMesh, InventoryItem};
		use std::time::Duration;

		let menu = CharacterMenu::for_create(vec![InventoryItem::firearm(FirearmMesh::Bullpup)]);
		let started = Some(Duration::ZERO);
		let now = INVENTORY_CAPTURE_TIMEOUT + Duration::from_secs(1);
		if !inventory_overlay_ready(&menu, Some(INVENTORY_LABEL), None, started, now) {
			anyhow::bail!("timeout must paint the fallback layout");
		}
		if !inventory_overlay_should_warn_timeout(
			true,
			&menu,
			Some(INVENTORY_LABEL),
			None,
			started,
			now,
		) {
			anyhow::bail!("loading -> timeout-fallback should warn once");
		}
		if inventory_overlay_should_warn_timeout(
			false,
			&menu,
			Some(INVENTORY_LABEL),
			None,
			started,
			now,
		) {
			anyhow::bail!("fallback already showing must not warn every frame");
		}
		Ok(())
	}

	#[test]
	fn spin_reveal_does_not_spawn_a_single_item_png() -> anyhow::Result<()> {
		use super::sync_spin_reveal_item_icon;
		use bevy::ecs::system::RunSystemOnce;
		use bevy::prelude::World;
		use maybraid_skill_map::SkillMapSpinRevealHudView;

		let mut world = World::new();
		world.run_system_once(sync_spin_reveal_item_icon).expect("sync");
		world.flush();
		let count = world.query::<&SkillMapSpinRevealHudView>().iter(&world).count();
		if count != 0 {
			anyhow::bail!("the grant gallery must not spawn the old single-item PNG, got {count}");
		}
		Ok(())
	}
}

#[cfg(test)]
mod ordered_inventory_tests;

#[cfg(test)]
mod inventory_screen_tests;
