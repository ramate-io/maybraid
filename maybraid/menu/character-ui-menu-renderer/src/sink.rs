//! Forward contract from the [`MenuNode`] IR to Maybraid HUD widgets.

use bevy::prelude::*;
use bevy::ui_widgets::Button;
use character_ui_menu::{
	AssetChoice, AssetThumbnailDisplay, EquipmentChoice, GridCatalogChoice, InventoryRegion,
	ItemRow, MenuNode, OrderedEquipmentRow, PreviewColor, StatCard, StatTone, SwatchChoice,
	ThumbnailRequest,
};
use menu_components::{
	equipped_pane_fill, spawn_asset_tile, spawn_grid_catalog_tile, spawn_group_label,
	spawn_header_line, spawn_hud_action, spawn_hud_plain, spawn_hud_text, spawn_labeled_row,
	spawn_section_header, spawn_short_text_button, spawn_stepper, spawn_swatch, spawn_swatch_row,
	spawn_tile_grid, spawn_tile_grid_columns, CursorRow, HudFonts, HudMenu, HudMenuItem,
	ShortTextField, ShortTextKey, MENU_LIST_PAD, MENU_LIST_RADIUS, PANEL_BLOCK_FONT_SIZE,
	PANEL_HEADER_FONT_SIZE, PANEL_ITEM_FONT_SIZE, PANEL_LABEL_FONT_SIZE, PANEL_ROW_GAP, RIVER_MIST,
	RIVER_PAPER, TEXT_LIGHT_BLUE, TEXT_LIME, TEXT_SALMON,
};

use crate::justify::MenuJustify;
use crate::overlay::{labeled_values_preview, overlay_summary_value, primary_select};
use crate::widgets::{EquippedOrderControls, InventoryItemKey, MenuButton, OpenSelectKey};

/// Renderer-owned thumbnail bridge. The host adapts this to its cache.
pub trait MenuThumbnailContext {
	fn image_for_asset(
		&mut self,
		label: &'static str,
		asset_path: &'static str,
		color: Color,
		camera: character_ui_menu::ThumbnailCamera,
	) -> Option<Handle<Image>>;

	fn image_for_key(&mut self, _key: u64) -> Option<Handle<Image>> {
		None
	}

	/// Hosts with both shaded and silhouette images must supply the mask here.
	fn silhouette_for_key(&mut self, key: u64) -> Option<Handle<Image>> {
		self.image_for_key(key)
	}

	/// Multiply the catalog PNG. White preserves shaded art.
	fn tint_for_key(&mut self, _key: u64) -> Color {
		Color::WHITE
	}

	/// Off-screen [`Camera2d`] for a catalog [`bevy::ui::widget::ViewportNode`].
	fn viewport_for_key(&mut self, _key: u64) -> Option<Entity> {
		None
	}
}

/// Thumbnail context that never returns an image.
#[derive(Default)]
pub struct NoThumbnails;

impl MenuThumbnailContext for NoThumbnails {
	fn image_for_asset(
		&mut self,
		_label: &'static str,
		_asset_path: &'static str,
		_color: Color,
		_camera: character_ui_menu::ThumbnailCamera,
	) -> Option<Handle<Image>> {
		None
	}
}

/// Per-rebuild rendering state shared across the whole node tree.
pub struct RenderContext<'a, T> {
	pub fonts: &'a HudFonts,
	pub thumbnails: &'a mut T,
	pub asset_thumbnails: AssetThumbnailDisplay,
	pub prewarm: &'a mut Vec<ThumbnailRequest>,
	pub hud_menu: Entity,
	pub hud_item_count: usize,
	/// When false, catalogs still paint current values but omit activate extras.
	pub interactive: bool,
	/// Saved-character HUD: appearance headers use a dampened yellow.
	pub lock_appearance: bool,
	/// Inventory uses four columns; appearance pickers stay at three.
	pub catalog_columns: u16,
	pub catalog_thumb_px: f32,
	/// Follow this bag item after a rebuild. Overlay-only.
	pub retain_key: Option<crate::widgets::InventoryItemKey>,
	pub retained_index: Option<usize>,
}

impl<T> RenderContext<'_, T> {
	pub fn stamp_hud_item(&mut self) -> HudMenuItem {
		let item = HudMenuItem { index: self.hud_item_count, menu: self.hud_menu };
		self.hud_item_count += 1;
		item
	}

	fn note_inventory_key(&mut self, key: crate::widgets::InventoryItemKey, index: usize) {
		if self.retain_key == Some(key) {
			self.retained_index = Some(index);
		}
	}

	pub fn hud_menu(&self, previous: Option<HudMenu>) -> HudMenu {
		HudMenu::retain(self.hud_item_count, previous)
	}

	pub fn header_color(&self, label: &str) -> Color {
		if self.lock_appearance
			&& !matches!(
				label,
				"Inventory"
					| "Starter Kit" | "Clothing"
					| "Weapons" | "Tools"
					| "Skill Maps" | "Tanzes"
					| "Equipped" | "Lubikan"
					| "Loadout"
			) {
			RIVER_MIST
		} else {
			RIVER_PAPER
		}
	}

	pub fn face_color(&self) -> Color {
		if self.interactive {
			RIVER_PAPER
		} else {
			RIVER_MIST
		}
	}
}

/// Position in a normalized field. The menu host converts pointer motion to its event type.
#[derive(Component)]
pub struct SliderTrack<E: Copy + Send + Sync + 'static>(pub E, pub f32);

/// Forward dispatcher over [`MenuNode`] trees.
pub trait MenuSink<E: Copy + Send + Sync + 'static> {
	fn render_node<C: MenuThumbnailContext>(
		&self,
		node: &MenuNode<E>,
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
	);

	fn render_nodes<C: MenuThumbnailContext>(
		&self,
		nodes: &[MenuNode<E>],
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
	) {
		for node in nodes {
			self.render_node(node, parent, context);
		}
	}
}

/// Maybraid HUD implementation of the menu forward contract.
#[derive(Clone, Copy, Debug, Default)]
pub struct MaybraidMenuSink {
	pub justify: MenuJustify,
	/// When true, catalogs paint inline (inside an overlay). The panel path
	/// only stamps headers that open a picker.
	pub interior: bool,
}

impl MaybraidMenuSink {
	pub fn new(justify: MenuJustify) -> Self {
		Self { justify, interior: false }
	}

	pub fn overlay(justify: MenuJustify) -> Self {
		Self { justify, interior: true }
	}
}

impl<E: Copy + Send + Sync + 'static> MenuSink<E> for MaybraidMenuSink {
	fn render_node<C: MenuThumbnailContext>(
		&self,
		node: &MenuNode<E>,
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
	) {
		match node {
			MenuNode::Fragment(children) => self.render_nodes(children, parent, context),
			MenuNode::Section { label, children } => self.section(label, children, parent, context),
			MenuNode::SectionSelect { label, groups, children } => {
				if self.interior {
					self.select_grid(groups, parent, context);
				} else {
					self.header(parent, context, label, Some(overlay_summary_value(node)));
					self.render_nodes(children, parent, context);
				}
			}
			MenuNode::LabeledCycle { label, value, minus, plus } => {
				self.labeled_control(parent, context, label, |row, context| {
					if context.interactive {
						spawn_stepper(
							row,
							context.fonts,
							"<",
							">",
							value,
							(MenuButton(*minus), context.stamp_hud_item()),
							(MenuButton(*plus), context.stamp_hud_item()),
						);
					} else {
						spawn_hud_text(
							row,
							context.fonts.item(PANEL_ITEM_FONT_SIZE),
							value,
							context.face_color(),
							bevy::text::Justify::Left,
						);
					}
				});
			}
			MenuNode::LabeledSlider { label, value, decrease, increase } => {
				self.labeled_control(parent, context, label, |row, context| {
					if context.interactive
						&& matches!(
							*label,
							"Chest" | "Belly" | "Hips" | "Butt" | "Back" | "Head size"
						) {
						row.spawn((
							Node {
								width: px(214),
								align_items: AlignItems::Center,
								justify_content: JustifyContent::SpaceBetween,
								..default()
							},
							Pickable::IGNORE,
						))
						.with_children(|strip| {
							menu_components::spawn_text_button(
								strip,
								context.fonts,
								"−",
								(MenuButton(*decrease), context.stamp_hud_item()),
							);
							strip
								.spawn((
									Node {
										width: px(124),
										height: px(30),
										align_items: AlignItems::Center,
										..default()
									},
									bevy::ui::RelativeCursorPosition::default(),
									SliderTrack(*increase, *value),
								))
								.with_children(|track| {
									track.spawn((
										Node {
											width: percent(100),
											height: px(4),
											border_radius: BorderRadius::all(px(2)),
											..default()
										},
										BackgroundColor(RIVER_MIST),
										Pickable::IGNORE,
									));
									track.spawn((
										Node {
											position_type: PositionType::Absolute,
											left: px(0),
											width: percent(100. * *value),
											height: px(5),
											..default()
										},
										BackgroundColor(Color::srgb(0.35, 0.83, 0.75)),
										Pickable::IGNORE,
									));
									track.spawn((
										Node {
											position_type: PositionType::Absolute,
											left: px(*value * 124. - 7.),
											width: px(14),
											height: px(18),
											border_radius: BorderRadius::all(px(7)),
											..default()
										},
										BackgroundColor(Color::srgb(1., 0.82, 0.46)),
										Pickable::IGNORE,
									));
								});
							menu_components::spawn_text_button(
								strip,
								context.fonts,
								"+",
								(MenuButton(*increase), context.stamp_hud_item()),
							);
						});
					} else if context.interactive {
						spawn_stepper(
							row,
							context.fonts,
							"−",
							"+",
							&format!("{value:.2}"),
							(MenuButton(*decrease), context.stamp_hud_item()),
							(MenuButton(*increase), context.stamp_hud_item()),
						);
					} else {
						spawn_hud_text(
							row,
							context.fonts.item(PANEL_ITEM_FONT_SIZE),
							&format!("{value:.2}"),
							context.face_color(),
							bevy::text::Justify::Left,
						);
					}
				});
			}
			MenuNode::LabeledSwatch { label, choices } => {
				self.labeled_control(parent, context, label, |row, context| {
					self.swatch_row(row, context, choices);
				});
			}
			MenuNode::BlockAsset { label, preview, choices } => {
				if self.interior {
					let preview = bevy_color(*preview);
					spawn_tile_grid(parent, self.justify.content(), |grid| {
						for choice in choices {
							let thumbnail = asset_thumbnail(choice, preview, context);
							self.choice_tile(
								grid,
								context,
								choice.label,
								choice.selected,
								thumbnail,
								choice.event,
							);
						}
					});
				} else {
					self.header(parent, context, label, Some(overlay_summary_value(node)));
				}
			}
			MenuNode::ItemMultiSelect { label, rows } => {
				if self.interior {
					for row in rows {
						self.item_row(row, parent, context);
					}
				} else {
					self.header(parent, context, label, Some(overlay_summary_value(node)));
				}
			}
			MenuNode::GridCatalog { label, choices, .. } => {
				if self.interior {
					self.grid_catalog(choices, parent, context);
				} else {
					self.header(parent, context, label, Some(overlay_summary_value(node)));
				}
			}
			MenuNode::OrderedEquipment { rows } => {
				if self.interior {
					self.ordered_equipment(rows, parent, context);
				} else {
					self.header(parent, context, "Equipped", Some(overlay_summary_value(node)));
				}
			}
			MenuNode::ShortText { label, value, max_len } => {
				self.short_text(parent, context, label, value, *max_len);
			}
			MenuNode::Action { label, event } => {
				spawn_hud_action(
					parent,
					context.fonts,
					label,
					self.justify.content(),
					(MenuButton(*event), context.stamp_hud_item()),
				);
			}
			MenuNode::LabeledValue { label, value } => {
				self.stat_line(parent, context, label, value, StatTone::from_text(value));
			}
			MenuNode::StatGrid { cards } => self.stat_grid(cards, parent, context),
		}
	}
}

impl MaybraidMenuSink {
	fn short_text<C>(
		&self,
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
		label: &'static str,
		value: &str,
		max_len: usize,
	) {
		spawn_short_text_button(
			parent,
			context.fonts,
			label,
			value,
			false,
			self.justify.content(),
			(
				ShortTextKey(label),
				ShortTextField { value: value.to_string(), max_len, editing: false },
				context.stamp_hud_item(),
			),
		);
	}

	fn header<C>(
		&self,
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
		label: &'static str,
		value: Option<String>,
	) {
		spawn_section_header(
			parent,
			context.fonts,
			label,
			value.as_deref(),
			self.justify.content(),
			context.header_color(label),
			(OpenSelectKey(label), context.stamp_hud_item()),
		);
	}

	fn labeled_control<C>(
		&self,
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
		label: &str,
		controls: impl FnOnce(&mut ChildSpawnerCommands, &mut RenderContext<'_, C>),
	) {
		spawn_labeled_row(parent, self.justify.content(), |row| {
			spawn_hud_text(
				row,
				context.fonts.item(PANEL_LABEL_FONT_SIZE),
				label,
				context.face_color(),
				bevy::text::Justify::Left,
			);
			controls(row, context);
		});
	}

	fn stat_grid<C>(
		&self,
		cards: &[StatCard],
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
	) {
		parent
			.spawn((
				Node {
					width: Val::Percent(100.0),
					flex_direction: FlexDirection::Row,
					flex_wrap: FlexWrap::Wrap,
					column_gap: Val::Px(16.0),
					row_gap: Val::Px(36.0),
					align_items: AlignItems::FlexStart,
					justify_content: self.justify.content(),
					..default()
				},
				Pickable::IGNORE,
			))
			.with_children(|grid| {
				for card in cards {
					self.stat_card(grid, context, card);
				}
			});
	}

	fn stat_card<C>(
		&self,
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
		card: &StatCard,
	) {
		parent
			.spawn((
				Node {
					width: Val::Percent(31.0),
					min_width: Val::Px(168.0),
					flex_direction: FlexDirection::Column,
					row_gap: Val::Px(18.0),
					padding: UiRect::vertical(Val::Px(8.0)),
					align_items: AlignItems::FlexStart,
					..default()
				},
				Pickable::IGNORE,
			))
			.with_children(|column| {
				spawn_hud_text(
					column,
					context.fonts.header(PANEL_BLOCK_FONT_SIZE),
					&card.title,
					RIVER_PAPER,
					bevy::text::Justify::Left,
				);
				for row in &card.rows {
					self.stat_line(column, context, &row.label, &row.value, row.tone);
				}
			});
	}

	fn stat_line<C>(
		&self,
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
		label: &str,
		value: &str,
		tone: StatTone,
	) {
		spawn_labeled_row(parent, self.justify.content(), |row| {
			if !label.is_empty() && label != "—" {
				spawn_hud_text(
					row,
					context.fonts.item(PANEL_LABEL_FONT_SIZE),
					label,
					RIVER_PAPER,
					bevy::text::Justify::Left,
				);
			}
			if !value.is_empty() {
				spawn_hud_plain(
					row,
					context.fonts.item(PANEL_ITEM_FONT_SIZE),
					value,
					stat_tone_color(tone),
					bevy::text::Justify::Left,
				);
			} else if label == "—" {
				spawn_hud_plain(
					row,
					context.fonts.item(PANEL_ITEM_FONT_SIZE),
					"—",
					RIVER_MIST,
					bevy::text::Justify::Left,
				);
			}
		});
	}

	fn interior_section_header<C>(
		&self,
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
		label: &'static str,
	) {
		parent
			.spawn((
				Button,
				bevy::picking::hover::Hovered::default(),
				CursorRow,
				context.stamp_hud_item(),
				Node {
					width: Val::Percent(100.0),
					padding: UiRect::axes(Val::Px(0.0), Val::Px(4.0)),
					flex_direction: FlexDirection::Row,
					justify_content: self.justify.content(),
					align_items: AlignItems::Center,
					..default()
				},
				BackgroundColor(Color::NONE),
			))
			.with_children(|row| {
				spawn_header_line(
					row,
					context.fonts,
					label,
					None,
					PANEL_HEADER_FONT_SIZE,
					RIVER_PAPER,
				);
			});
	}

	fn section<E: Copy + Send + Sync + 'static, C: MenuThumbnailContext>(
		&self,
		label: &'static str,
		children: &[MenuNode<E>],
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
	) {
		if self.interior {
			self.interior_section_header(parent, context, label);
			self.render_nodes(children, parent, context);
			return;
		}
		if label == "Colors" {
			// The eight current dyes are visible even when the picker is closed.
			let swatches = crate::overlay::flatten_nodes(children)
				.into_iter()
				.filter_map(|row| {
					if let MenuNode::LabeledSwatch { choices, .. } = row {
						choices.iter().find(|choice| choice.selected).map(|choice| choice.color_hex)
					} else {
						None
					}
				})
				.collect::<Vec<_>>();
			if !swatches.is_empty() {
				parent
					.spawn((
						Node { width: percent(100), align_items: AlignItems::Center, ..default() },
						Pickable::IGNORE,
					))
					.with_children(|row| {
						self.header(row, context, label, None);
						row.spawn((
							Node {
								position_type: PositionType::Absolute,
								right: px(14),
								column_gap: px(6),
								..default()
							},
							Pickable::IGNORE,
						))
						.with_children(|strip| {
							for hex in swatches {
								strip.spawn((
									Node {
										width: px(20),
										height: px(20),
										border_radius: BorderRadius::MAX,
										border: UiRect::all(px(1)),
										..default()
									},
									BorderColor::all(RIVER_PAPER.with_alpha(0.55)),
									BackgroundColor(menu_components::color_from_hex(hex)),
									Pickable::IGNORE,
								));
							}
						});
					});
				return;
			}
		}
		if label == "Features" {
			self.header(
				parent,
				context,
				label,
				children.iter().find_map(|node| match node {
					MenuNode::LabeledCycle { value, .. } => Some(value.to_string()),
					_ => None,
				}),
			);
			return;
		}
		let value = primary_select(children)
			.map(overlay_summary_value)
			.unwrap_or_else(|| labeled_values_preview(children));
		self.header(parent, context, label, (!value.is_empty()).then_some(value));
	}

	fn choice_tile<E: Copy + Send + Sync + 'static, C>(
		&self,
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
		label: &str,
		selected: bool,
		thumbnail: Option<Handle<Image>>,
		event: E,
	) {
		if context.interactive {
			spawn_asset_tile(
				parent,
				context.fonts,
				label,
				selected,
				thumbnail,
				false,
				(MenuButton(event), context.stamp_hud_item()),
			);
		} else {
			spawn_asset_tile(
				parent,
				context.fonts,
				label,
				selected,
				thumbnail,
				true,
				Pickable::IGNORE,
			);
		}
	}

	fn catalog_tile<E: Copy + Send + Sync + 'static, C>(
		&self,
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
		label: &str,
		detail: &str,
		selected: bool,
		rank: Option<u8>,
		thumbnail: Option<Handle<Image>>,
		thumbnail_tint: Color,
		viewport: Option<Entity>,
		swatch: Option<Color>,
		event: Option<E>,
		item_key: Option<InventoryItemKey>,
	) {
		let item = context.stamp_hud_item();
		if let Some(key) = item_key {
			context.note_inventory_key(key, item.index);
		}
		let thumb_px = context.catalog_thumb_px;
		let extra_key = item_key;
		if context.interactive {
			if let Some(event) = event {
				match extra_key {
					Some(key) => spawn_grid_catalog_tile(
						parent,
						context.fonts,
						label,
						detail,
						selected,
						rank,
						thumbnail,
						thumbnail_tint,
						viewport,
						swatch,
						false,
						thumb_px,
						(MenuButton(event), item, key),
					),
					None => spawn_grid_catalog_tile(
						parent,
						context.fonts,
						label,
						detail,
						selected,
						rank,
						thumbnail,
						thumbnail_tint,
						viewport,
						swatch,
						false,
						thumb_px,
						(MenuButton(event), item),
					),
				}
				return;
			}
		}
		// Read-only tiles stay in the focus list so pad / keyboard can
		// scroll them into view. Activate extras (equip / drop) stay off.
		match extra_key {
			Some(key) => spawn_grid_catalog_tile(
				parent,
				context.fonts,
				label,
				detail,
				selected,
				rank,
				thumbnail,
				thumbnail_tint,
				viewport,
				swatch,
				false,
				thumb_px,
				(item, key),
			),
			None => spawn_grid_catalog_tile(
				parent,
				context.fonts,
				label,
				detail,
				selected,
				rank,
				thumbnail,
				thumbnail_tint,
				viewport,
				swatch,
				false,
				thumb_px,
				item,
			),
		}
	}

	fn select_grid<E: Copy + Send + Sync + 'static, C: MenuThumbnailContext>(
		&self,
		groups: &[character_ui_menu::SelectGroup<E>],
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
	) {
		for group in groups {
			if let Some(group_label) = group.label {
				spawn_group_label(parent, context.fonts, group_label);
			}
			spawn_tile_grid(parent, self.justify.content(), |grid| {
				for choice in &group.choices {
					self.choice_tile(
						grid,
						context,
						choice.label,
						choice.selected,
						None,
						choice.event,
					);
				}
			});
		}
	}

	fn grid_catalog<E: Copy + Send + Sync + 'static, C: MenuThumbnailContext>(
		&self,
		choices: &[GridCatalogChoice<E>],
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
	) {
		spawn_tile_grid_columns(parent, self.justify.content(), context.catalog_columns, |grid| {
			for choice in choices {
				let viewport =
					choice.image_key.and_then(|key| context.thumbnails.viewport_for_key(key));
				let thumbnail = if viewport.is_some() {
					None
				} else {
					grid_catalog_thumbnail(choice, bevy_color(choice.preview), context)
				};
				let tint = catalog_tint(choice, context.thumbnails);
				let swatch = choice.path.is_empty().then_some(bevy_color(choice.preview));
				self.catalog_tile(
					grid,
					context,
					&choice.label,
					&choice.detail,
					choice.selected,
					choice.rank,
					thumbnail,
					tint,
					viewport,
					swatch,
					choice.event,
					choice.item_key.map(|index| InventoryItemKey {
						index,
						equipped: choice.selected,
						region: InventoryRegion::Drawer,
					}),
				);
			}
		});
	}

	fn ordered_equipment<E: Copy + Send + Sync + 'static, C: MenuThumbnailContext>(
		&self,
		rows: &[OrderedEquipmentRow<E>],
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
	) {
		parent
			.spawn((
				Node {
					width: Val::Percent(100.0),
					flex_direction: FlexDirection::Column,
					flex_grow: 0.0,
					flex_shrink: 0.0,
					row_gap: Val::Px(PANEL_ROW_GAP),
					padding: UiRect::all(Val::Px(MENU_LIST_PAD)),
					border_radius: BorderRadius::all(Val::Px(MENU_LIST_RADIUS)),
					..default()
				},
				BackgroundColor(equipped_pane_fill()),
				Pickable::IGNORE,
			))
			.with_children(|pane| {
				spawn_header_line(
					pane,
					context.fonts,
					"Equipped",
					None,
					PANEL_BLOCK_FONT_SIZE,
					RIVER_PAPER,
				);
				for row in rows {
					spawn_tile_grid_columns(
						pane,
						self.justify.content(),
						context.catalog_columns,
						|grid| {
							for choice in &row.choices {
								self.equipment_tile(grid, context, choice);
							}
						},
					);
				}
			});
	}

	fn equipment_tile<E: Copy + Send + Sync + 'static, C: MenuThumbnailContext>(
		&self,
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
		choice: &EquipmentChoice<E>,
	) {
		let tile = &choice.tile;
		let viewport = tile.image_key.and_then(|key| context.thumbnails.viewport_for_key(key));
		let thumbnail = if viewport.is_some() {
			None
		} else {
			grid_catalog_thumbnail(tile, bevy_color(tile.preview), context)
		};
		let tint = catalog_tint(tile, context.thumbnails);
		let swatch = tile.path.is_empty().then_some(bevy_color(tile.preview));
		let key = InventoryItemKey {
			index: choice.item_key,
			equipped: true,
			region: InventoryRegion::Equipped,
		};
		let item = context.stamp_hud_item();
		context.note_inventory_key(key, item.index);
		let thumb_px = context.catalog_thumb_px;
		let controls = EquippedOrderControls {
			unequip: choice.unequip,
			move_left: choice.move_left,
			move_right: choice.move_right,
		};
		if context.interactive {
			if let Some(event) = tile.event {
				spawn_grid_catalog_tile(
					parent,
					context.fonts,
					&tile.label,
					&tile.detail,
					tile.selected,
					tile.rank,
					thumbnail,
					tint,
					viewport,
					swatch,
					false,
					thumb_px,
					(MenuButton(event), item, key, controls),
				);
				return;
			}
		}
		spawn_grid_catalog_tile(
			parent,
			context.fonts,
			&tile.label,
			&tile.detail,
			tile.selected,
			tile.rank,
			thumbnail,
			tint,
			viewport,
			swatch,
			false,
			thumb_px,
			(item, key, controls),
		);
	}

	fn item_row<E: Copy + Send + Sync + 'static, C: MenuThumbnailContext>(
		&self,
		row: &ItemRow<E>,
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
	) {
		let thumbnail = asset_thumbnail(&row.asset, bevy_color(row.preview), context);
		parent
			.spawn((
				Node {
					width: Val::Percent(100.0),
					flex_direction: FlexDirection::Row,
					column_gap: Val::Px(PANEL_ROW_GAP),
					row_gap: Val::Px(PANEL_ROW_GAP),
					align_items: AlignItems::Center,
					justify_content: self.justify.content(),
					flex_wrap: FlexWrap::Wrap,
					..default()
				},
				Pickable::IGNORE,
			))
			.with_children(|item| {
				self.choice_tile(
					item,
					context,
					row.asset.label,
					row.asset.selected,
					thumbnail,
					row.asset.event,
				);
				self.swatch_row(item, context, &row.colors);
			});
	}

	fn swatch_row<E: Copy + Send + Sync + 'static, C>(
		&self,
		parent: &mut ChildSpawnerCommands,
		context: &mut RenderContext<'_, C>,
		choices: &[SwatchChoice<E>],
	) {
		spawn_swatch_row(parent, self.justify.content(), |row| {
			for choice in choices {
				if context.interactive {
					spawn_swatch(
						row,
						choice.color_hex,
						choice.selected,
						(MenuButton(choice.event), context.stamp_hud_item()),
					);
				} else {
					spawn_swatch(row, choice.color_hex, choice.selected, Pickable::IGNORE);
				}
			}
		});
	}
}

pub(crate) fn asset_thumbnail<E: Copy + Send + Sync + 'static, C: MenuThumbnailContext>(
	choice: &AssetChoice<E>,
	preview: Color,
	context: &mut RenderContext<'_, C>,
) -> Option<Handle<Image>> {
	thumbnail_image(choice.label, choice.path, choice.thumbnail_camera, preview, context)
}

pub(crate) fn catalog_art<E, C: MenuThumbnailContext>(
	choice: &GridCatalogChoice<E>,
	thumbnails: &mut C,
) -> Option<Handle<Image>> {
	let key = choice.image_key?;
	if choice.silhouette.is_some() {
		thumbnails.silhouette_for_key(key)
	} else {
		thumbnails.image_for_key(key)
	}
}

pub(crate) fn catalog_tint<E, C: MenuThumbnailContext>(
	choice: &GridCatalogChoice<E>,
	thumbnails: &mut C,
) -> Color {
	use character_ui_menu::SilhouetteInk;
	match choice.silhouette {
		Some(SilhouetteInk::Tanz) => menu_components::theme::TANZ_INK,
		Some(SilhouetteInk::Lubikan) => menu_components::theme::LUBIKAN_INK,
		None => choice.image_key.map(|key| thumbnails.tint_for_key(key)).unwrap_or(Color::WHITE),
	}
}

fn grid_catalog_thumbnail<E: Copy + Send + Sync + 'static, C: MenuThumbnailContext>(
	choice: &GridCatalogChoice<E>,
	preview: Color,
	context: &mut RenderContext<'_, C>,
) -> Option<Handle<Image>> {
	catalog_art(choice, context.thumbnails).or_else(|| {
		thumbnail_image(choice.path, choice.path, choice.thumbnail_camera, preview, context)
	})
}

fn thumbnail_image<C: MenuThumbnailContext>(
	label: &'static str,
	path: &'static str,
	camera: character_ui_menu::ThumbnailCamera,
	preview: Color,
	context: &mut RenderContext<'_, C>,
) -> Option<Handle<Image>> {
	if context.asset_thumbnails != AssetThumbnailDisplay::None && !path.is_empty() {
		context.prewarm.push(ThumbnailRequest::new(path, color_key(preview), camera));
	}
	match context.asset_thumbnails {
		AssetThumbnailDisplay::Inline => {
			context.thumbnails.image_for_asset(label, path, preview, camera)
		}
		_ => None,
	}
}

pub(crate) fn bevy_color(preview: PreviewColor) -> Color {
	Color::srgba(preview.red, preview.green, preview.blue, preview.alpha)
}

fn color_key(color: Color) -> [u8; 4] {
	let srgba = color.to_srgba();
	[
		(srgba.red * 255.0) as u8,
		(srgba.green * 255.0) as u8,
		(srgba.blue * 255.0) as u8,
		(srgba.alpha * 255.0) as u8,
	]
}

fn stat_tone_color(tone: StatTone) -> Color {
	match tone {
		StatTone::Plus => TEXT_LIME,
		StatTone::Minus => TEXT_SALMON,
		StatTone::Formula => TEXT_LIGHT_BLUE,
		StatTone::Neutral => RIVER_MIST,
	}
}
