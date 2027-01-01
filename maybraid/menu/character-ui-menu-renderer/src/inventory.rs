//! Full-screen inventory presentation. Generic overlays and the read-only
//! Starter Kit continue to use the shared `MenuNode` sink.

use bevy::prelude::*;
pub mod court;
use bevy::ui_widgets::Button;
use character_ui_menu::{
	EquipmentChoice, GridCatalogChoice, InventoryDrawerMode, InventoryRegion, InventorySection,
	MenuNode,
};
use menu_components::{
	spawn_header_line, spawn_hud_text, spawn_inventory_action_prompts, spawn_text_button,
	HoverTile, HudFonts, HudMenu, HudMenuItem, HudOverlayMenu, HudScrollManual, HudScrollViewport,
	InputPromptDevice, InventoryHudMenu, RotaryCaption, RotaryCaptionGroup, RotaryCaptionText,
	RotaryCard, RotaryLayout, RotaryMotion, TileWrap, MENU_CLEAR, PANEL_HEADER_FONT_SIZE,
	PANEL_ITEM_FONT_SIZE, PROMPT_PAD_NEXT_SECTION, PROMPT_PAD_PREVIOUS_SECTION,
	PROMPT_PAD_TOGGLE_DRAWER, RIVER_MIST, RIVER_PAPER,
};

use crate::sink::MenuThumbnailContext;
use crate::widgets::{
	CloseOverlaySelect, EquippedOrderControls, InventoryControl, InventoryFolderHeader,
	InventoryItemKey, InventoryLeftFocus, InventoryMenuSession, MenuButton,
};

/// Region identity stamped on the independent Drawer and Equipped focus lists.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryScreenArea(pub InventoryRegion);

impl InventoryScreenArea {
	/// Backing wash used by the old AIOP / selection-drawer cards.
	pub fn has_backing_fill(color: Option<&BackgroundColor>) -> bool {
		color.is_some_and(|color| color.0.alpha() > 0.0)
	}
}

/// Presentation-only inventory browsing, without a slot assignment transaction.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct InventoryScreenReadOnly;

/// The drawer collapses out of the layout while the slot picker is closed.
#[derive(Component)]
pub(crate) struct InventoryDrawerPresentation;

/// Left equipped-items column. Content only; no backing card.
#[derive(Component)]
pub(crate) struct InventoryAIOPPanel;

/// Translucent wash over AIOP while the drawer owns input.
#[derive(Component)]
pub(crate) struct InventoryAIOPDim;

/// Catalog identity used by inventory navigation. Ordinals follow catalog order.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryTile {
	pub section: InventorySection,
	pub region: InventoryRegion,
	pub ordinal: usize,
}

/// AIOP slot identity, including empty capacity placeholders.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryAIOPSlot {
	pub section: InventorySection,
	pub ordinal: usize,
	pub capacity: usize,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
struct InventoryRankBadge(u8);

/// Rotary item position. Cards remain alive while focus moves.
pub type InventoryCarouselCard = RotaryCard;

/// Host attachment point for the existing live character preview camera.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct InventoryCharacterPreviewSlot;

/// Handles returned to the host. Menu indices are Drawer at 0, Equipped at 1.
#[derive(Clone, Copy, Debug)]
pub struct InventoryScreenSlots {
	pub preview: Entity,
	pub menus: [Entity; 2],
	pub item_count: [usize; 2],
	pub focused_index: [Option<usize>; 2],
}

/// Pixel size of an inventory thumbnail or live item viewport.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct InventoryItemArt {
	pub px: f32,
}

/// Item-tile metrics for one inventory screen.
///
/// Play inventory keeps compact tiles so the live character preview can occupy
/// the center pane. Character creation has no character there, so it uses a
/// larger scale that fills the reclaimed space.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct InventoryItemMetrics {
	pub gallery_columns: usize,
	pub gallery_row_height: f32,
	pub gallery_row_gap: f32,
	pub gallery_visible_rows: usize,
	pub gallery_art_size: f32,
	pub gallery_label_px: f32,
	pub gallery_rank_size: f32,
	pub gallery_drawer_height: f32,
	pub rotary_art_size: f32,
	pub rotary_label_px: f32,
	pub rotary_detail_px: f32,
	pub rotary_rank_size: f32,
	pub rotary_drawer_height: f32,
	pub equipped_row_height: f32,
	pub equipped_art_size: f32,
	pub equipped_label_px: f32,
	pub equipped_rank_size: f32,
	pub equipped_empty_min_height: f32,
	pub equipped_min_width: f32,
	pub equipped_panel_percent: f32,
	pub equipped_rank_floats: bool,
	pub drawer_grows: bool,
}

impl InventoryItemMetrics {
	/// In-game inventory overlay: compact tiles beside a live character.
	pub const PLAY: Self = Self {
		gallery_columns: 5,
		gallery_row_height: 74.0,
		gallery_row_gap: 4.0,
		gallery_visible_rows: 2,
		gallery_art_size: 40.0,
		gallery_label_px: 11.0,
		gallery_rank_size: 24.0,
		gallery_drawer_height: 196.0,
		rotary_art_size: 56.0,
		rotary_label_px: 14.0,
		rotary_detail_px: 11.0,
		rotary_rank_size: 26.0,
		rotary_drawer_height: 190.0,
		equipped_row_height: 58.0,
		equipped_art_size: 38.0,
		equipped_label_px: 12.0,
		equipped_rank_size: 40.0,
		equipped_empty_min_height: 48.0,
		equipped_min_width: 150.0,
		equipped_panel_percent: 26.0,
		equipped_rank_floats: false,
		drawer_grows: false,
	};

	/// Character-creation Starter Kit: no live character, so item art and
	/// slots scale up (~2× gallery/rotary art) and the drawer grows into the
	/// unused preview pane.
	pub const CHARACTER_CREATION: Self = Self {
		gallery_columns: 3,
		gallery_row_height: 148.0,
		gallery_row_gap: 8.0,
		gallery_visible_rows: 3,
		gallery_art_size: 96.0,
		gallery_label_px: 16.0,
		gallery_rank_size: 36.0,
		gallery_drawer_height: 420.0,
		rotary_art_size: 96.0,
		rotary_label_px: 16.0,
		rotary_detail_px: 13.0,
		rotary_rank_size: 32.0,
		rotary_drawer_height: 340.0,
		equipped_row_height: 72.0,
		equipped_art_size: 52.0,
		equipped_label_px: 12.0,
		equipped_rank_size: 40.0,
		equipped_empty_min_height: 48.0,
		equipped_min_width: 240.0,
		equipped_panel_percent: 32.0,
		equipped_rank_floats: true,
		drawer_grows: true,
	};

	pub const fn for_interactive(interactive: bool) -> Self {
		if interactive {
			Self::PLAY
		} else {
			Self::CHARACTER_CREATION
		}
	}

	pub const fn gallery_row_step(self) -> f32 {
		self.gallery_row_height + self.gallery_row_gap
	}

	pub const fn gallery_viewport_height(self) -> f32 {
		self.gallery_row_height * self.gallery_visible_rows as f32
			+ self.gallery_row_gap * self.gallery_visible_rows.saturating_sub(1) as f32
	}

	pub(crate) fn visible_gallery_rows(self, viewport: Option<&ComputedNode>) -> usize {
		if self.drawer_grows {
			if let Some(viewport) = viewport {
				let height = viewport.size().y * viewport.inverse_scale_factor();
				if height > 0.0 {
					let rows = (height + self.gallery_row_gap) / self.gallery_row_step();
					return rows.floor().max(1.0) as usize;
				}
			}
		}
		self.gallery_visible_rows
	}

	pub const fn drawer_height(self, drawer: InventoryDrawerMode) -> f32 {
		match drawer {
			InventoryDrawerMode::Rotary => self.rotary_drawer_height,
			InventoryDrawerMode::Gallery => self.gallery_drawer_height,
		}
	}

	pub fn gallery_content_height(self, rows: usize) -> f32 {
		rows as f32 * self.gallery_row_height + rows.saturating_sub(1) as f32 * self.gallery_row_gap
	}

	pub const fn rotary_layout(self) -> RotaryLayout {
		RotaryLayout::for_inventory(!self.drawer_grows)
	}

	pub fn drawer_node(self, drawer: InventoryDrawerMode, visible: bool) -> Node {
		let height = self.drawer_height(drawer);
		Node {
			display: if visible { Display::Flex } else { Display::None },
			width: Val::Percent(100.0),
			height: Val::Px(height),
			min_height: Val::Px(if self.drawer_grows { 0.0 } else { height }),
			flex_grow: if self.drawer_grows { 1.0 } else { 0.0 },
			flex_shrink: if self.drawer_grows { 1.0 } else { 0.0 },
			flex_direction: FlexDirection::Column,
			row_gap: Val::Px(4.0),
			padding: UiRect::all(Val::Px(6.0)),
			..default()
		}
	}

	pub fn gallery_viewport_node(self) -> Node {
		let height = self.gallery_viewport_height();
		Node {
			width: Val::Percent(100.0),
			height: Val::Px(height),
			min_height: Val::Px(if self.drawer_grows { 0.0 } else { height }),
			flex_grow: if self.drawer_grows { 1.0 } else { 0.0 },
			flex_shrink: if self.drawer_grows { 1.0 } else { 0.0 },
			overflow: Overflow::scroll_y(),
			scrollbar_width: 6.0,
			..default()
		}
	}

	pub fn equipped_panel_node(self) -> Node {
		Node {
			width: Val::Percent(self.equipped_panel_percent),
			min_width: Val::Px(self.equipped_min_width),
			min_height: Val::Px(0.0),
			flex_direction: FlexDirection::Column,
			row_gap: Val::Px(8.0),
			padding: UiRect::all(Val::Px(12.0)),
			..default()
		}
	}

	pub fn footer_back_node(self) -> Node {
		Node {
			width: Val::Percent(self.equipped_panel_percent),
			min_width: Val::Px(self.equipped_min_width),
			height: Val::Percent(100.0),
			align_items: AlignItems::Center,
			..default()
		}
	}
}

impl Default for InventoryItemMetrics {
	fn default() -> Self {
		Self::PLAY
	}
}

pub const INVENTORY_GALLERY_COLUMNS: usize = InventoryItemMetrics::PLAY.gallery_columns;
pub const INVENTORY_GALLERY_ROW_HEIGHT: f32 = InventoryItemMetrics::PLAY.gallery_row_height;
pub const INVENTORY_GALLERY_VISIBLE_ROWS: usize = InventoryItemMetrics::PLAY.gallery_visible_rows;
pub const INVENTORY_GALLERY_ROW_STEP: f32 = InventoryItemMetrics::PLAY.gallery_row_step();

/// The visible hand pair or map destinations, including only the next free slot.
#[derive(Component, Default)]
pub(crate) struct PickerTargets(pub Vec<crate::InventoryPickerSource>);

/// One selectable row index for an exclusive tool, two adjacent indices for
/// blades and empty slots. Use the same plan for rendering and controller focus.
struct EquippedLine<'a, E> {
	ordinal: usize,
	first: Option<&'a EquipmentChoice<E>>,
	second: Option<&'a EquipmentChoice<E>>,
	split: bool,
}
impl<E> EquippedLine<'_, E> {
	fn occupied(&self) -> bool {
		self.first.is_some() || self.second.is_some()
	}
}
fn equipped_lines<E>(
	section: InventorySection,
	choices: &[EquipmentChoice<E>],
	capacity: usize,
	interactive: bool,
) -> Vec<EquippedLine<'_, E>> {
	let hands = interactive && section == InventorySection::Tools;
	let mut remaining = choices.iter().peekable();
	(0..capacity)
		.map(|row| {
			let ordinal = if hands { row * 2 } else { row };
			let split = hands && remaining.peek().is_none_or(|choice| choice.tool_cell.is_some());
			if split {
				let first = remaining.next_if(|c| c.tool_cell == Some(ordinal));
				let second = remaining.next_if(|c| c.tool_cell == Some(ordinal + 1));
				EquippedLine { ordinal, first, second, split }
			} else {
				EquippedLine { ordinal, first: remaining.next(), second: None, split }
			}
		})
		.collect()
}

/// Rebuild the inventory shell and return its preview slot and two focus roots.
pub fn fill_inventory_screen<E: Copy + Send + Sync + 'static, C: MenuThumbnailContext>(
	commands: &mut Commands,
	viewport: Entity,
	fonts: &HudFonts,
	assets: &AssetServer,
	device: InputPromptDevice,
	node: &MenuNode<E>,
	interactive: bool,
	session: &InventoryMenuSession,
	thumbnails: &mut C,
) -> InventoryScreenSlots {
	fill_inventory_with_details(
		commands,
		viewport,
		fonts,
		assets,
		device,
		node,
		interactive,
		session,
		thumbnails,
		&court::InventoryDetails::default(),
	)
}

pub fn fill_inventory_with_details<E: Copy + Send + Sync + 'static, C: MenuThumbnailContext>(
	commands: &mut Commands,
	viewport: Entity,
	fonts: &HudFonts,
	assets: &AssetServer,
	device: InputPromptDevice,
	node: &MenuNode<E>,
	interactive: bool,
	session: &InventoryMenuSession,
	thumbnails: &mut C,
	details: &court::InventoryDetails,
) -> InventoryScreenSlots {
	let mut slots = InventoryScreenSlots {
		preview: Entity::PLACEHOLDER,
		menus: [Entity::PLACEHOLDER; 2],
		item_count: [0; 2],
		focused_index: [None; 2],
	};
	let (mut choices, equipment, capacity) =
		section_data(node, session.section).unwrap_or_default();
	let styled = interactive && details.height > 0.;
	if styled && session.section == InventorySection::Tools {
		choices.sort_by_key(|choice| {
			let info = choice.item_key.and_then(|i| details.items.get(i));
			(
				info.is_none_or(|i| i.blade.is_none()),
				info.filter(|i| i.blade.is_some()).map(|i| &i.short),
			)
		});
	}
	let data = InventorySection::ALL.map(|section| {
		let (_, equipment, capacity) = section_data(node, section).unwrap_or_default();
		(section, equipment, capacity)
	});
	let folders = data.each_ref().map(|(section, items, capacity)| {
		let lines = equipped_lines(*section, items, *capacity, interactive);
		let count = lines.iter().filter(|line| line.occupied()).count();
		(*section, lines, count)
	});
	let design = court::Design {
		assets,
		section: session.section,
		first: folders.each_ref().map(|(_, lines, _)| {
			lines.first().and_then(|line| line.first).map(|c| InventoryItemKey {
				index: c.item_key,
				region: InventoryRegion::Equipped,
				equipped: true,
			})
		}),
		details,
		face: &fonts.semibold,
		serif: details.serif.as_ref().unwrap_or(&fonts.semibold),
	};
	let mut metrics = InventoryItemMetrics::for_interactive(interactive);
	if interactive {
		metrics = court::metrics(metrics, session.section, details);
	}
	let Ok(mut root) = commands.get_entity(viewport) else {
		return slots;
	};
	root.despawn_related::<Children>();
	root.insert((
		crate::widgets::OverlaySelectViewport,
		InventoryMenuSession { folder_navigation: interactive, ..*session },
		metrics,
	));
	if interactive {
		root.insert(menu_components::MenuModal::OVERLAY_SELECT);
		root.remove::<InventoryScreenReadOnly>();
	} else {
		root.insert(InventoryScreenReadOnly);
	}
	let drawer_memory =
		session.section_memory[session.section.index()][InventoryRegion::Drawer.index()];
	let equipped_memory =
		session.section_memory[session.section.index()][InventoryRegion::Equipped.index()];
	let drawer_focus = drawer_memory
		.focused_item
		.filter(|key| key.region == InventoryRegion::Drawer)
		.and_then(|key| choices.iter().position(|choice| choice.item_key == Some(key.index)))
		.unwrap_or(0);
	let equipped_focus = equipped_memory
		.focused_item
		.filter(|key| key.region == InventoryRegion::Equipped)
		.and_then(|key| equipment.iter().position(|choice| choice.item_key == key.index))
		.unwrap_or(equipped_memory.focused_ordinal);
	// Dense domain orders can fill the next empty slot without creating holes.
	let picker_open = interactive && session.picker_source.is_some();
	let mut targets = PickerTargets::default();
	if let Some(source) = session.picker_source.filter(|_| interactive) {
		let (section, lines, occupied) = &folders[session.section.index()];
		for line in lines.iter().take(occupied + 1) {
			if *section != InventorySection::Skills
				&& !(*section == InventorySection::Tools
					&& line.split && line.ordinal / 2 == source.ordinal / 2)
			{
				continue;
			}
			for (side, item) in [line.first, line.second]
				.into_iter()
				.take(1 + usize::from(line.split))
				.enumerate()
			{
				targets.0.push(crate::InventoryPickerSource {
					ordinal: line.ordinal + side,
					item: item.map(|c| InventoryItemKey {
						index: c.item_key,
						region: InventoryRegion::Equipped,
						equipped: true,
					}),
					attempted_item: None,
				});
			}
		}
	}
	let can_cycle = targets.0.len() > 1;
	root.insert(targets);

	let drawer_visible = !interactive || picker_open;
	let aiop_focus_capacity = if interactive {
		(equipment.len() + 1).min(capacity)
	} else {
		equipment.len().min(capacity)
	};
	let mut left_rows = Vec::new();
	if interactive {
		for (section, lines, count) in &folders {
			left_rows.push(InventoryLeftFocus::Header(*section));
			if session.expanded_section == Some(*section) {
				for line in lines.iter().take(count + 1) {
					for ordinal in line.ordinal..=line.ordinal + usize::from(line.split) {
						left_rows.push(InventoryLeftFocus::Slot { section: *section, ordinal });
					}
				}
			}
		}
	}
	let left_count = if interactive { left_rows.len() } else { aiop_focus_capacity };
	let left_focus = if interactive {
		left_rows.iter().position(|row| *row == session.left_focus).unwrap_or_else(|| {
			left_rows
				.iter()
				.position(|row| *row == InventoryLeftFocus::Header(session.section))
				.unwrap_or(0)
		})
	} else {
		equipped_focus
	};
	root.with_children(|host_viewport| {
		let mut shell = host_viewport.spawn((
			Node {
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				min_width: Val::Px(0.0),
				min_height: Val::Px(0.0),
				flex_direction: FlexDirection::Column,
				position_type: PositionType::Relative,
				row_gap: Val::Px(0.),
				padding: UiRect::all(Val::Px(if interactive { 0. } else { 12. })),
				overflow: Overflow::clip(),
				..default()
			},
			Pickable::IGNORE,
		));
		shell.with_children(|screen| {
			let mut main = screen.spawn(Node {
				width: Val::Percent(100.0),
				min_height: Val::Px(0.0),
				flex_grow: 1.0,
				flex_direction: FlexDirection::Row,
				column_gap: Val::Px(12.0),
				..default()
			});
			main.with_children(|main| {
				let mut aiop = main.spawn((
					InventoryAIOPPanel,
					if interactive {
						court::rect(0., 0., 100., 100.)
					} else {
						metrics.equipped_panel_node()
					},
					Pickable::IGNORE,
				));
				slots.item_count[1] = left_count;
				slots.focused_index[1] = bounded_focus(left_focus, left_count);
				let equipped_count = format!("{}/{}", equipment.len().min(capacity), capacity);
				aiop.with_children(|aiop| {
					if interactive {
						let (_, lines, count) = &folders[session.section.index()];
						court::titles(aiop, &design, session, *count, lines.len());
					} else {
						spawn_header_line(
							aiop,
							fonts,
							"Equipped Items",
							(!interactive).then_some(equipped_count.as_str()),
							PANEL_ITEM_FONT_SIZE,
							RIVER_PAPER,
						);
					}
					let mut list_root = aiop.spawn((
						InventoryScreenArea(InventoryRegion::Equipped),
						InventoryHudMenu,
						HudMenu {
							selected: left_focus.min(left_count.saturating_sub(1)),
							item_count: left_count,
						},
						HudScrollViewport,
						ScrollPosition::default(),
						Node {
							width: Val::Percent(100.0),
							min_height: Val::Px(0.0),
							flex_grow: 1.0,
							flex_direction: FlexDirection::Column,
							row_gap: Val::Px(6.0),
							padding: UiRect::all(Val::Px(InventoryFolderHeader::focus_gutter())),
							overflow: Overflow::scroll_y(),
							..default()
						},
						Pickable::default(),
					));
					if session.region == InventoryRegion::Equipped {
						list_root.insert(HudOverlayMenu);
					}
					slots.menus[1] = list_root.id();
					list_root.with_children(|list| {
						let mut menu_index = 0;
						for (section, lines, count) in &folders {
							let capacity = lines.len();
							if interactive {
								court::category(
									list,
									&design,
									*section,
									session.expanded_section == Some(*section),
									slots.menus[1],
									menu_index,
								);
								menu_index += 1;
								if session.expanded_section != Some(*section) {
									continue;
								}
							} else if *section != session.section {
								continue;
							}
							let mut render_lines = |list: &mut ChildSpawnerCommands| {
								let weights = |line: &EquippedLine<E>| {
									if !line.occupied() {
										0.68
									} else if line.split {
										1.88
									} else {
										1.
									}
								};
								let budget =
									if *section == InventorySection::Tools { 0.565 } else { 0.631 };
								let total: f32 = lines.iter().take(count + 1).map(weights).sum();
								let unit = details.height
									* (budget / total.max(1.)).min(
										if *section == InventorySection::Tools {
											0.154
										} else {
											0.135
										},
									);
								for (row, line) in lines.iter().enumerate() {
									if interactive && row > *count {
										break;
									}
									let active = interactive && row <= *count;
									let mut metrics = metrics;
									if interactive
										&& *section == InventorySection::Tools
										&& line.occupied() && line.split
									{
										metrics.equipped_row_height *= 1.28;
									}
									let mut draw =
										|parent: &mut ChildSpawnerCommands,
										 side: usize,
										 choice: Option<&EquipmentChoice<E>>| {
											let ordinal = line.ordinal + side;
											if let Some(choice) = choice {
												spawn_equipped_slot(
													parent,
													fonts,
													choice,
													*section,
													ordinal,
													capacity,
													menu_index,
													interactive,
													metrics,
													thumbnails,
													slots.menus[1],
													styled.then_some(&design),
												);
											} else {
												spawn_empty_slot(
													parent,
													fonts,
													*section,
													ordinal,
													capacity,
													menu_index,
													slots.menus[1],
													active,
													metrics,
													line.split,
													styled.then_some(&design),
													!line.occupied(),
												);
											}
											if active || (!interactive && choice.is_some()) {
												menu_index += 1;
											}
										};
									if styled {
										court::row(
											list,
											&design,
											row,
											unit * weights(line),
											|cells| {
												draw(cells, 0, line.first);
												if line.split {
													draw(cells, 1, line.second);
												}
											},
										);
									} else if line.split {
										list.spawn((
											Node {
												width: Val::Percent(100.),
												column_gap: Val::Px(6.),
												flex_shrink: 0.,
												align_items: AlignItems::Center,
												..default()
											},
											Pickable::IGNORE,
										))
										.with_children(|cells| {
											spawn_inventory_rank_badge(
												cells,
												fonts,
												(row + 1) as u8,
												metrics.equipped_rank_size,
												false,
											);
											draw(cells, 0, line.first);
											draw(cells, 1, line.second);
										});
									} else {
										draw(list, 0, line.first);
									}
								}
							};
							if interactive {
								list.spawn((
									Node {
										flex_direction: FlexDirection::Column,
										row_gap: Val::Vh(if styled { 0. } else { 1. }),
										overflow: Overflow::scroll_y(),
										..court::rect(
											65.6,
											24.,
											29.9,
											if *section == InventorySection::Tools {
												57.
											} else {
												64.
											},
										)
									},
									HudScrollViewport,
									ScrollPosition::default(),
									Pickable::default(),
								))
								.with_children(&mut render_lines);
							} else {
								render_lines(list);
							}
						}
					});
					if interactive && session.expanded_section == Some(InventorySection::Tools) {
						court::readout(aiop, &design, slots.menus[1]);
					}
				});
				let mut center = main.spawn((
					Pickable::IGNORE,
					if interactive {
						court::rect(0., 0., 100., 100.)
					} else {
						Node {
							width: Val::Percent(74.0),
							min_width: Val::Px(0.0),
							min_height: Val::Px(0.0),
							flex_grow: 1.0,
							flex_direction: FlexDirection::Column,
							row_gap: Val::Px(8.0),
							..default()
						}
					},
				));
				center.with_children(|right| {
					if !interactive {
						spawn_inventory_header(
							right,
							fonts,
							assets,
							session.section,
							session.drawer,
							!interactive,
							session.picker_source.map(|s| s.ordinal),
						);
					}
					let preview_node = if interactive {
						Node {
							width: Val::Percent(100.0),
							height: Val::Auto,
							min_height: Val::Px(80.0),
							flex_basis: Val::Px(0.0),
							flex_grow: 1.0,
							position_type: PositionType::Relative,
							..default()
						}
					} else {
						// Starter Kit has no live character to preview. Hide the
						// pane so the drawer can grow into that space with larger
						// item tiles.
						Node { display: Display::None, ..default() }
					};
					right
						.spawn((
							if interactive {
								Node {
									flex_direction: FlexDirection::Column,
									..court::rect(26., -4.6, 38., 100.)
								}
							} else {
								Node { display: Display::None, ..default() }
							},
							Pickable::IGNORE,
						))
						.with_children(|frame| {
							slots.preview = frame
								.spawn((
									InventoryCharacterPreviewSlot,
									preview_node,
									Pickable::IGNORE,
								))
								.id();
						});
					let tapestry = interactive && session.section == InventorySection::Skills;
					let mut backdrop = right.spawn((
						InventoryAIOPDim,
						court::rect(0., 0., 100., 100.),
						if picker_open { Visibility::Inherited } else { Visibility::Hidden },
						Pickable::default(),
					));
					let mut detail = None;
					if interactive {
						backdrop.insert(BackgroundColor(if tapestry {
							court::DUSK
						} else {
							court::INK
						}));
						backdrop.with_children(|panel| {
							detail = Some(court::picker(
								panel, fonts, session, &choices, &equipment, &design, thumbnails,
								can_cycle, device,
							));
						});
					}
					let mut drawer = right.spawn((
						InventoryDrawerPresentation,
						if drawer_visible { Visibility::Inherited } else { Visibility::Hidden },
						if interactive {
							court::drawer(metrics, session.drawer, drawer_visible, tapestry)
						} else {
							metrics.drawer_node(session.drawer, drawer_visible)
						},
						Pickable::IGNORE,
					));
					slots.item_count[0] = choices.len();
					slots.focused_index[0] = bounded_focus(drawer_focus, choices.len());
					drawer.with_children(|drawer| {
						if !interactive {
							spawn_header_line(
								drawer,
								fonts,
								"Pick Items",
								Some(&format!("{} owned", choices.len())),
								PANEL_ITEM_FONT_SIZE,
								RIVER_PAPER,
							);
						}
						slots.menus[0] = match session.drawer {
							InventoryDrawerMode::Rotary => spawn_rotary_carousel(
								drawer,
								fonts,
								&choices,
								session.section,
								drawer_focus,
								interactive,
								metrics,
								thumbnails,
								session.region == InventoryRegion::Drawer,
							),
							InventoryDrawerMode::Gallery => spawn_gallery(
								drawer,
								fonts,
								&choices,
								session.section,
								drawer_focus,
								interactive,
								metrics,
								thumbnails,
								session.region == InventoryRegion::Drawer,
								drawer_memory.gallery_scroll,
								styled.then_some(&design),
								&equipment,
							),
						};
						if let Some((entity, mut inspector)) = detail {
							inspector.menu = slots.menus[0];
							drawer.commands().entity(entity).insert(inspector);
						}
					});
				});
			});
			if interactive {
				if styled {
					court::footer(screen, &design, session, device, can_cycle);
				} else {
					spawn_inventory_footer_row(screen, fonts, assets, device, metrics);
				}
			}
		});
	});
	slots
}

/// Keep the full picker and its input surface hidden while browsing the loadout.
pub(crate) fn sync_inventory_presentation(
	sessions: Query<(&InventoryMenuSession, Has<InventoryScreenReadOnly>)>,
	parents: Query<&ChildOf>,
	mut panels: Query<
		(Entity, &mut Visibility, &mut Node, Has<InventoryAIOPDim>),
		Or<(With<InventoryDrawerPresentation>, With<InventoryAIOPDim>)>,
	>,
) {
	for (entity, mut visibility, mut node, aiop_dim) in &mut panels {
		let Some((session, read_only)) =
			parents.iter_ancestors(entity).find_map(|ancestor| sessions.get(ancestor).ok())
		else {
			continue;
		};
		let picker_open = !read_only && session.picker_source.is_some();
		let visible = if aiop_dim { picker_open } else { read_only || picker_open };
		*visibility = if visible { Visibility::Inherited } else { Visibility::Hidden };
		if !aiop_dim {
			let display = if visible { Display::Flex } else { Display::None };
			if node.display != display {
				node.display = display;
			}
		}
	}
}

fn spawn_inventory_header(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	assets: &AssetServer,
	section: InventorySection,
	drawer: InventoryDrawerMode,
	section_controls: bool,
	tool_cell: Option<usize>,
) {
	let title = match (section, tool_cell) {
		(InventorySection::Tools, Some(cell)) => format!(
			"Slot {}  ·  {} hand",
			cell / 2 + 1,
			if cell % 2 == 0 { "Left" } else { "Right" }
		),
		_ => section.label().to_owned(),
	};
	parent
		.spawn((
			Node {
				width: Val::Percent(100.0),
				height: Val::Px(66.0),
				min_height: Val::Px(66.0),
				flex_direction: FlexDirection::Column,
				row_gap: Val::Px(2.0),
				align_items: AlignItems::Center,
				justify_content: JustifyContent::Center,
				flex_shrink: 0.0,
				..default()
			},
			Pickable::IGNORE,
		))
		.with_children(|header| {
			header
				.spawn((
					Node {
						width: Val::Percent(100.0),
						height: Val::Px(40.0),
						flex_direction: FlexDirection::Row,
						align_items: AlignItems::Center,
						justify_content: JustifyContent::Center,
						column_gap: Val::Px(18.0),
						..default()
					},
					Pickable::IGNORE,
				))
				.with_children(|title_row| {
					if section_controls {
						spawn_inventory_icon_button(
							title_row,
							assets,
							PROMPT_PAD_PREVIOUS_SECTION,
							InventoryControl(
								character_ui_menu::InventoryControlAction::PreviousSection,
							),
						);
					}
					spawn_header_line(
						title_row,
						fonts,
						&title,
						None,
						PANEL_HEADER_FONT_SIZE,
						RIVER_PAPER,
					);
					if section_controls {
						spawn_inventory_icon_button(
							title_row,
							assets,
							PROMPT_PAD_NEXT_SECTION,
							InventoryControl(
								character_ui_menu::InventoryControlAction::NextSection,
							),
						);
					}
				});
			header
				.spawn((
					Button::default(),
					bevy::picking::hover::Hovered::default(),
					InventoryControl(character_ui_menu::InventoryControlAction::ToggleDrawer),
					Node {
						flex_direction: FlexDirection::Row,
						align_items: AlignItems::Center,
						justify_content: JustifyContent::Center,
						column_gap: Val::Px(6.0),
						..default()
					},
					BackgroundColor(Color::NONE),
					Pickable::default(),
				))
				.with_children(|mode| {
					mode.spawn((
						ImageNode::new(assets.load(PROMPT_PAD_TOGGLE_DRAWER)),
						Node { width: Val::Px(21.0), height: Val::Px(21.0), ..default() },
						Pickable::IGNORE,
					));
					let label = match drawer {
						InventoryDrawerMode::Rotary => "Switch to Gallery",
						InventoryDrawerMode::Gallery => "Switch to Rotary",
					};
					mode.spawn((
						Text::new(label),
						fonts.item(15.0),
						TextColor(RIVER_MIST),
						Pickable::IGNORE,
					));
				});
		});
}

fn spawn_inventory_icon_button(
	parent: &mut ChildSpawnerCommands,
	assets: &AssetServer,
	icon: &'static str,
	action: InventoryControl,
) {
	parent
		.spawn((
			Button::default(),
			bevy::picking::hover::Hovered::default(),
			action,
			Node { width: Val::Px(40.0), height: Val::Px(36.0), ..default() },
			BackgroundColor(Color::NONE),
			Pickable::default(),
		))
		.with_children(|button| {
			button.spawn((
				ImageNode::new(assets.load(icon)),
				Node { width: Val::Px(32.0), height: Val::Px(32.0), ..default() },
				Pickable::IGNORE,
			));
		});
}

fn spawn_inventory_footer_row(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	assets: &AssetServer,
	device: InputPromptDevice,
	metrics: InventoryItemMetrics,
) {
	parent
		.spawn((
			Node {
				width: Val::Percent(100.0),
				height: Val::Px(32.0),
				min_height: Val::Px(32.0),
				flex_direction: FlexDirection::Row,
				column_gap: Val::Px(12.0),
				align_items: AlignItems::Center,
				flex_shrink: 0.0,
				..default()
			},
			Pickable::IGNORE,
		))
		.with_children(|footer| {
			let mut back = footer.spawn(metrics.footer_back_node());
			back.with_children(|back| spawn_text_button(back, fonts, "Back", CloseOverlaySelect));
			let mut actions = footer.spawn(Node {
				width: Val::Percent(74.0),
				min_width: Val::Px(0.0),
				height: Val::Percent(100.0),
				flex_grow: 1.0,
				justify_content: JustifyContent::Center,
				align_items: AlignItems::Center,
				..default()
			});
			actions.with_children(|actions| {
				spawn_inventory_action_prompts(actions, fonts, assets, device);
			});
		});
}

fn spawn_rotary_carousel<E: Copy + Send + Sync + 'static, C: MenuThumbnailContext>(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	choices: &[GridCatalogChoice<E>],
	section: InventorySection,
	focused: usize,
	interactive: bool,
	metrics: InventoryItemMetrics,
	thumbnails: &mut C,
	active: bool,
) -> Entity {
	if choices.is_empty() {
		return spawn_empty_drawer(parent, fonts, active, false);
	}
	let layout = metrics.rotary_layout();
	let mut carousel_entity = parent.spawn((
		InventoryScreenArea(InventoryRegion::Drawer),
		InventoryHudMenu,
		HudMenu { selected: focused.min(choices.len() - 1), item_count: choices.len() },
		layout,
		layout.host_node(),
		Pickable::IGNORE,
	));
	if active {
		carousel_entity.insert(HudOverlayMenu);
	}
	let carousel_id = carousel_entity.id();
	carousel_entity.with_children(|carousel| {
		for (ordinal, choice) in choices.iter().enumerate() {
			let key = choice.item_key.map(|index| InventoryItemKey {
				index,
				equipped: choice.selected,
				region: InventoryRegion::Drawer,
			});
			let image = catalog_image(choice, thumbnails);
			let motion = RotaryMotion::at(layout, ordinal, focused, choices.len());
			let mut card = carousel.spawn((
				RotaryCard { menu: carousel_id, ordinal, count: choices.len() },
				motion,
				layout.card_node(),
				layout.card_transform(motion.angle, motion.scale),
				layout.z_index(motion.angle),
				Pickable::IGNORE,
			));
			card.with_children(|card| {
				let base = (
					InventoryTile { section, region: InventoryRegion::Drawer, ordinal },
					HudMenuItem { index: ordinal, menu: carousel_id },
				);
				spawn_rotary_tile(
					card,
					fonts,
					choice,
					image,
					base,
					key,
					choice.event.filter(|_| interactive),
					carousel_id,
					ordinal,
					metrics,
					layout,
				);
			});
		}
	});
	carousel_id
}

fn spawn_gallery<E: Copy + Send + Sync + 'static, C: MenuThumbnailContext>(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	choices: &[GridCatalogChoice<E>],
	section: InventorySection,
	focused: usize,
	interactive: bool,
	metrics: InventoryItemMetrics,
	thumbnails: &mut C,
	active: bool,
	saved_scroll_rows: usize,
	design: Option<&court::Design>,
	equipment: &[EquipmentChoice<E>],
) -> Entity {
	if choices.is_empty() {
		return spawn_empty_drawer(
			parent,
			fonts,
			active,
			interactive && section != InventorySection::Skills,
		);
	}
	let mut scroll = parent.spawn((
		InventoryScreenArea(InventoryRegion::Drawer),
		InventoryHudMenu,
		HudMenu { selected: focused.min(choices.len() - 1), item_count: choices.len() },
		HudScrollManual,
		HudScrollViewport,
		ScrollPosition(Vec2::new(0.0, saved_scroll_rows as f32 * metrics.gallery_row_step())),
		metrics.gallery_viewport_node(),
		Pickable::default(),
	));
	if active {
		scroll.insert(HudOverlayMenu);
	}
	let menu = scroll.id();
	let rows = choices.len().div_ceil(metrics.gallery_columns);
	let content_height = metrics.gallery_content_height(rows);
	scroll.with_children(|viewport| {
		viewport
			.spawn(Node {
				width: Val::Percent(100.0),
				min_height: Val::Px(content_height),
				flex_shrink: 0.0,
				display: Display::Grid,
				grid_template_columns: vec![GridTrack::flex(1.0); metrics.gallery_columns],
				grid_auto_rows: vec![GridTrack::px(metrics.gallery_row_height)],
				column_gap: Val::Px(8.0),
				row_gap: Val::Px(metrics.gallery_row_gap),
				..default()
			})
			.with_children(|grid| {
				for (ordinal, choice) in choices.iter().enumerate() {
					let key = choice.item_key.map(|index| InventoryItemKey {
						index,
						equipped: choice.selected,
						region: InventoryRegion::Drawer,
					});
					let image = catalog_image(choice, thumbnails);
					let base = (
						InventoryTile { section, region: InventoryRegion::Drawer, ordinal },
						HudMenuItem { index: ordinal, menu },
					);
					if let Some(style) = design {
						court::gallery_card(
							grid, style, choice, base, key, image.0, image.2, metrics, equipment,
						);
						continue;
					}
					spawn_compact_gallery_tile(
						grid,
						fonts,
						choice,
						image,
						base,
						key,
						choice.event.filter(|_| interactive),
						metrics,
					);
				}
			});
	});
	menu
}

fn spawn_rotary_tile<E: Copy + Send + Sync + 'static>(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	choice: &GridCatalogChoice<E>,
	image: (Option<Handle<Image>>, Option<Entity>, Color),
	base: impl Bundle,
	key: Option<InventoryItemKey>,
	event: Option<E>,
	menu: Entity,
	ordinal: usize,
	metrics: InventoryItemMetrics,
	layout: RotaryLayout,
) {
	let (thumbnail, viewport, tint) = image;
	match (key, event) {
		(Some(key), Some(event)) => spawn_rotary_button(
			parent,
			fonts,
			choice,
			thumbnail,
			viewport,
			tint,
			menu,
			ordinal,
			metrics,
			layout,
			(base, key, MenuButton(event)),
		),
		(Some(key), None) => spawn_rotary_button(
			parent,
			fonts,
			choice,
			thumbnail,
			viewport,
			tint,
			menu,
			ordinal,
			metrics,
			layout,
			(base, key),
		),
		(None, Some(event)) => spawn_rotary_button(
			parent,
			fonts,
			choice,
			thumbnail,
			viewport,
			tint,
			menu,
			ordinal,
			metrics,
			layout,
			(base, MenuButton(event)),
		),
		(None, None) => spawn_rotary_button(
			parent, fonts, choice, thumbnail, viewport, tint, menu, ordinal, metrics, layout, base,
		),
	}
}

fn spawn_rotary_button<E: Copy + Send + Sync + 'static>(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	choice: &GridCatalogChoice<E>,
	thumbnail: Option<Handle<Image>>,
	viewport: Option<Entity>,
	tint: Color,
	menu: Entity,
	ordinal: usize,
	metrics: InventoryItemMetrics,
	layout: RotaryLayout,
	extra: impl Bundle,
) {
	let face = if choice.selected { RIVER_PAPER } else { RIVER_MIST };
	parent
		.spawn((
			Button::default(),
			bevy::picking::hover::Hovered::default(),
			extra,
			Node {
				width: Val::Percent(100.0),
				height: Val::Px(layout.card_height),
				padding: UiRect::all(Val::Px(6.0)),
				flex_direction: FlexDirection::Column,
				justify_content: JustifyContent::Center,
				align_items: AlignItems::Center,
				row_gap: Val::Px(3.0),
				..default()
			},
		))
		.with_children(|tile| {
			if let Some(rank) = current_equipped_rank(choice) {
				spawn_inventory_rank_badge(tile, fonts, rank, metrics.rotary_rank_size, true);
			}
			let mut art = tile.spawn((
				InventoryItemArt { px: metrics.rotary_art_size },
				Node {
					width: Val::Px(metrics.rotary_art_size),
					height: Val::Px(metrics.rotary_art_size),
					flex_shrink: 0.0,
					justify_content: JustifyContent::Center,
					align_items: AlignItems::Center,
					position_type: PositionType::Relative,
					..default()
				},
				Pickable::IGNORE,
			));
			if let Some(camera) = viewport {
				art.with_children(|art| {
					art.spawn((
						bevy::ui::widget::ViewportNode::new(camera),
						Node {
							width: Val::Percent(100.0),
							height: Val::Percent(100.0),
							..default()
						},
						Pickable::IGNORE,
					));
				});
			} else if let Some(image) = thumbnail {
				art.with_children(|art| {
					art.spawn((
						ImageNode { image, color: tint, ..default() },
						Node {
							width: Val::Percent(100.0),
							height: Val::Percent(100.0),
							..default()
						},
						Pickable::IGNORE,
					));
				});
			} else if choice.path.is_empty() {
				art.insert(BackgroundColor(inventory_color(choice.preview)));
			}
			tile.spawn((
				RotaryCaption { menu, ordinal },
				Node {
					width: Val::Percent(100.0),
					padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
					border_radius: BorderRadius::all(Val::Px(4.0)),
					flex_direction: FlexDirection::Row,
					justify_content: JustifyContent::Center,
					align_items: AlignItems::Center,
					column_gap: Val::Px(3.0),
					..default()
				},
				BackgroundColor(Color::NONE),
				Pickable::IGNORE,
			))
			.with_children(|label| {
				label
					.spawn((
						RotaryCaptionGroup,
						Node {
							width: Val::Percent(100.0),
							flex_direction: FlexDirection::Column,
							align_items: AlignItems::Center,
							row_gap: Val::Px(1.0),
							..default()
						},
						Pickable::IGNORE,
					))
					.with_children(|text| {
						text.spawn((
							RotaryCaptionText,
							TileWrap,
							Text::new(choice.label.clone()),
							fonts.item(metrics.rotary_label_px),
							TextColor(face),
							TextLayout::new(
								bevy::text::Justify::Center,
								bevy::text::LineBreak::WordOrCharacter,
							),
							bevy::text::TextBounds::UNBOUNDED,
							Node { width: Val::Percent(100.0), ..default() },
							Pickable::IGNORE,
						));
						if !choice.detail.is_empty() {
							text.spawn((
								RotaryCaptionText,
								TileWrap,
								Text::new(choice.detail.clone()),
								fonts.item(metrics.rotary_detail_px),
								TextColor(RIVER_MIST),
								TextLayout::new(
									bevy::text::Justify::Center,
									bevy::text::LineBreak::WordOrCharacter,
								),
								bevy::text::TextBounds::UNBOUNDED,
								Node { width: Val::Percent(100.0), ..default() },
								Pickable::IGNORE,
							));
						}
					});
			});
		});
}

fn spawn_compact_gallery_tile<E: Copy + Send + Sync + 'static>(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	choice: &GridCatalogChoice<E>,
	image: (Option<Handle<Image>>, Option<Entity>, Color),
	base: impl Bundle,
	key: Option<InventoryItemKey>,
	event: Option<E>,
	metrics: InventoryItemMetrics,
) {
	let (thumbnail, viewport, tint) = image;
	match (key, event) {
		(Some(key), Some(event)) => spawn_compact_gallery_button(
			parent,
			fonts,
			choice,
			thumbnail,
			viewport,
			tint,
			metrics,
			(base, key, MenuButton(event)),
		),
		(Some(key), None) => spawn_compact_gallery_button(
			parent,
			fonts,
			choice,
			thumbnail,
			viewport,
			tint,
			metrics,
			(base, key),
		),
		(None, Some(event)) => spawn_compact_gallery_button(
			parent,
			fonts,
			choice,
			thumbnail,
			viewport,
			tint,
			metrics,
			(base, MenuButton(event)),
		),
		(None, None) => spawn_compact_gallery_button(
			parent, fonts, choice, thumbnail, viewport, tint, metrics, base,
		),
	}
}

fn spawn_compact_gallery_button<E: Copy + Send + Sync + 'static>(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	choice: &GridCatalogChoice<E>,
	thumbnail: Option<Handle<Image>>,
	viewport: Option<Entity>,
	tint: Color,
	metrics: InventoryItemMetrics,
	extra: impl Bundle,
) {
	let light = !metrics.drawer_grows && metrics.gallery_columns == 4;
	let face = if light {
		court::INK
	} else if choice.selected {
		RIVER_PAPER
	} else {
		RIVER_MIST
	};
	let mut button = parent.spawn((
		Button::default(),
		bevy::picking::hover::Hovered::default(),
		extra,
		Node {
			width: Val::Percent(100.0),
			height: Val::Px(metrics.gallery_row_height),
			min_height: Val::Px(metrics.gallery_row_height),
			flex_shrink: 0.0,
			min_width: Val::Px(0.0),
			padding: UiRect::axes(Val::Px(2.0), Val::Px(1.0)),
			flex_direction: FlexDirection::Column,
			justify_content: JustifyContent::Center,
			align_items: AlignItems::Center,
			row_gap: Val::Px(1.0),
			border: UiRect::all(Val::Px(1.0)),
			overflow: Overflow::clip(),
			..default()
		},
		BorderColor::all(if choice.selected { RIVER_PAPER } else { Color::NONE }),
		BackgroundColor(if light { Color::srgb(0.89, 0.83, 0.715) } else { Color::NONE }),
		Outline::new(Val::Px(2.0), Val::Px(2.0), Color::NONE),
	));
	button.insert(HoverTile { equipped: choice.selected, preserve_fill: false, face });
	button.with_children(|tile| {
		if let Some(rank) = current_equipped_rank(choice) {
			spawn_inventory_rank_badge(tile, fonts, rank, metrics.gallery_rank_size, true);
		}
		let mut image_slot = tile.spawn((
			InventoryItemArt { px: metrics.gallery_art_size },
			Node {
				width: Val::Px(metrics.gallery_art_size),
				height: Val::Px(metrics.gallery_art_size),
				flex_shrink: 0.0,
				justify_content: JustifyContent::Center,
				align_items: AlignItems::Center,
				position_type: PositionType::Relative,
				..default()
			},
			Pickable::IGNORE,
		));
		if let Some(camera) = viewport {
			image_slot.with_children(|slot| {
				slot.spawn((
					bevy::ui::widget::ViewportNode::new(camera),
					Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
					Pickable::IGNORE,
				));
			});
		} else if let Some(image) = thumbnail {
			image_slot.with_children(|slot| {
				slot.spawn((
					ImageNode { image, color: tint, ..default() },
					Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
					Pickable::IGNORE,
				));
			});
		} else if choice.path.is_empty() {
			image_slot.insert(BackgroundColor(inventory_color(choice.preview)));
		}
		tile.spawn((
			TileWrap,
			Text::new(choice.label.split_once(" · ").map_or(choice.label.as_str(), |(_, n)| n)),
			fonts.item(metrics.gallery_label_px),
			TextColor(face),
			TextLayout::new(bevy::text::Justify::Center, bevy::text::LineBreak::WordOrCharacter),
			bevy::text::TextBounds::UNBOUNDED,
			Node {
				width: Val::Percent(100.0),
				flex_grow: 1.0,
				min_width: Val::Px(0.0),
				min_height: Val::Px(0.0),
				..default()
			},
			Pickable::IGNORE,
		));
	});
}

fn spawn_equipped_slot<E: Copy + Send + Sync + 'static, C: MenuThumbnailContext>(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	choice: &EquipmentChoice<E>,
	section: InventorySection,
	ordinal: usize,
	capacity: usize,
	menu_index: usize,
	interactive: bool,
	metrics: InventoryItemMetrics,
	thumbnails: &mut C,
	menu: Entity,
	style: Option<&court::Design>,
) {
	let tile = &choice.tile;
	let split = choice.tool_cell.is_some();

	let art_size = if split { metrics.equipped_art_size * 0.90 } else { metrics.equipped_art_size };
	let key = InventoryItemKey {
		index: choice.item_key,
		equipped: true,
		region: InventoryRegion::Equipped,
	};
	let image = catalog_image(tile, thumbnails);
	let base = (
		InventoryAIOPSlot { section, ordinal, capacity },
		InventoryTile { section, region: InventoryRegion::Equipped, ordinal },
		HudMenuItem { index: menu_index, menu },
		key,
		EquippedOrderControls {
			unequip: choice.unequip,
			move_left: choice.move_left,
			move_right: choice.move_right,
		},
	);
	let (thumbnail, viewport, tint) = image;
	let face = if tile.selected { RIVER_PAPER } else { RIVER_MIST };
	let mut row = parent.spawn((
		Button::default(),
		bevy::picking::hover::Hovered::default(),
		HoverTile { equipped: tile.selected && !interactive, preserve_fill: false, face },
		base,
		Node {
			width: if split { Val::Px(0.) } else { Val::Percent(100.) },
			flex_grow: if split { 1. } else { 0. },
			min_width: Val::Px(0.),
			height: Val::Px(metrics.equipped_row_height),
			min_height: Val::Px(metrics.equipped_row_height),
			flex_shrink: 0.0,
			padding: UiRect::axes(Val::Px(6.0), Val::Px(4.0)),
			flex_direction: FlexDirection::Row,

			align_items: AlignItems::Center,
			column_gap: Val::Px(if split { 4. } else { 8. }),
			border: UiRect::all(Val::Px(1.0)),
			overflow: Overflow::clip(),
			position_type: PositionType::Relative,
			..default()
		},
		BorderColor::all(if tile.selected { RIVER_PAPER } else { Color::NONE }),
		BackgroundColor(Color::NONE),
		Outline::new(Val::Px(2.0), Val::Px(2.0), Color::NONE),
	));
	if interactive {
		if let Some(event) = tile.event {
			row.insert(MenuButton(event));
		}
	}
	if let Some(style) = style {
		court::slot(&mut row, style, Some(choice), ordinal, split, false, thumbnail, tint);
		return;
	}
	row.with_children(|row| {
		if let Some(rank) = tile.rank.filter(|_| !split) {
			spawn_inventory_rank_badge(
				row,
				fonts,
				rank,
				metrics.equipped_rank_size,
				metrics.equipped_rank_floats,
			);
		}
		let mut image_slot = row.spawn((
			InventoryItemArt { px: art_size },
			Node {
				width: Val::Px(art_size),
				height: Val::Px(art_size),
				min_width: Val::Px(art_size),
				min_height: Val::Px(art_size),
				flex_shrink: 0.0,
				position_type: PositionType::Relative,
				justify_content: JustifyContent::Center,
				align_items: AlignItems::Center,
				..default()
			},
			Pickable::IGNORE,
		));
		if let Some(camera) = viewport {
			image_slot.with_children(|slot| {
				slot.spawn((
					bevy::ui::widget::ViewportNode::new(camera),
					Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
					Pickable::IGNORE,
				));
			});
		} else if let Some(image) = thumbnail {
			image_slot.with_children(|slot| {
				slot.spawn((
					ImageNode { image, color: tint, ..default() },
					Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
					Pickable::IGNORE,
				));
			});
		} else if tile.path.is_empty() {
			image_slot.insert(BackgroundColor(inventory_color(tile.preview)));
		}
		let label = if split && interactive {
			tile.label.replacen("L  ", "Left\n", 1).replacen("R  ", "Right\n", 1)
		} else if tile.detail.is_empty() || interactive {
			tile.label.clone()
		} else {
			format!("{}  ·  {}", tile.label, tile.detail)
		};
		row.spawn((
			TileWrap,
			Text::new(label),
			fonts.item(if interactive && tile.label.chars().count() > 23 {
				metrics.equipped_label_px * 0.87
			} else {
				metrics.equipped_label_px
			}),
			TextColor(face),
			TextLayout::new(bevy::text::Justify::Left, bevy::text::LineBreak::WordOrCharacter),
			bevy::text::TextBounds::UNBOUNDED,
			Node { flex_grow: 1., min_width: Val::Px(0.0), ..default() },
			Pickable::IGNORE,
		));
	});
}

fn spawn_inventory_rank_badge(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	rank: u8,
	size: f32,
	float: bool,
) {
	let unit_scale = size / 40.0;
	let fill_size = 100.0 * unit_scale;
	let angle = 0.12_f32;
	let fill_left = -62.8 * unit_scale;
	let numeral_size = (size * 0.44).max(11.0);
	let mut badge = parent.spawn((
		Node {
			width: Val::Px(size),
			height: Val::Px(size),
			min_width: Val::Px(size),
			min_height: Val::Px(size),
			position_type: if float { PositionType::Absolute } else { PositionType::Relative },
			left: if float { Val::Px(2.0) } else { Val::Auto },
			top: if float { Val::Px(2.0) } else { Val::Auto },
			overflow: Overflow::clip(),
			justify_content: JustifyContent::Center,
			align_items: AlignItems::Center,
			..default()
		},
		InventoryRankBadge(rank),
		Pickable::IGNORE,
	));
	if float {
		badge.insert(ZIndex(100));
	}
	badge.with_children(|badge| {
		badge.spawn((
			Node {
				position_type: PositionType::Absolute,
				left: Val::Px(fill_left),
				top: Val::Px(-30.0 * unit_scale),
				width: Val::Px(fill_size),
				height: Val::Px(fill_size),
				..default()
			},
			UiTransform { rotation: Rot2::radians(angle), ..default() },
			BackgroundColor(RIVER_PAPER),
			Pickable::IGNORE,
		));
		badge.spawn((
			Text::new(rank.to_string()),
			fonts.item(numeral_size),
			TextColor(MENU_CLEAR),
			TextLayout::new(bevy::text::Justify::Center, bevy::text::LineBreak::WordOrCharacter),
			Pickable::IGNORE,
		));
	});
}

fn spawn_empty_slot(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	section: InventorySection,
	ordinal: usize,
	capacity: usize,
	menu_index: usize,
	menu: Entity,
	interactive: bool,
	metrics: InventoryItemMetrics,
	split: bool,
	style: Option<&court::Design>,
	empty_pair: bool,
) {
	// Match the dim idle text used by locked TemporarilyRemoved menu rows.
	let face = if interactive { RIVER_PAPER } else { RIVER_MIST };
	let mut slot = parent.spawn((
		Node {
			width: if split { Val::Px(0.) } else { Val::Percent(100.) },
			flex_grow: if split { 1. } else { 0. },
			min_width: Val::Px(0.),
			min_height: Val::Px(if split {
				metrics.equipped_row_height
			} else {
				metrics.equipped_empty_min_height
			}),
			flex_shrink: 0.0,
			flex_direction: FlexDirection::Row,
			justify_content: JustifyContent::Center,
			align_items: AlignItems::Center,
			border: UiRect::all(Val::Px(1.0)),
			border_radius: BorderRadius::all(Val::Px(8.0)),
			..default()
		},
		BorderColor::all(face),
		BackgroundColor(Color::NONE),
		Pickable::default(),
	));
	if interactive {
		slot.insert((
			Button::default(),
			bevy::picking::hover::Hovered::default(),
			// This visual flag retains the idle row stroke, as on occupied slots.
			HoverTile { equipped: true, preserve_fill: false, face },
			InventoryAIOPSlot { section, ordinal, capacity },
			InventoryTile { section, region: InventoryRegion::Equipped, ordinal },
			HudMenuItem { index: menu_index, menu },
			InventoryControl(character_ui_menu::InventoryControlAction::FocusDrawer),
		));
	}
	if let Some(style) = style {
		court::slot::<()>(&mut slot, style, None, ordinal, split, empty_pair, None, Color::WHITE);
		return;
	}
	slot.with_children(|slot| {
		slot.spawn((
			TileWrap,
			Text::new(if !split {
				"+"
			} else if ordinal % 2 == 0 {
				"+  Left"
			} else {
				"+  Right"
			}),
			fonts.item(if split { 14. } else { PANEL_HEADER_FONT_SIZE }),
			TextColor(face),
			TextLayout::new(bevy::text::Justify::Center, bevy::text::LineBreak::WordBoundary),
			Pickable::IGNORE,
		));
	});
}

fn spawn_empty_storage(parent: &mut ChildSpawnerCommands, fonts: &HudFonts, light: bool) {
	parent
		.spawn((
			Node {
				width: Val::Percent(100.0),
				flex_grow: 1.0,
				justify_content: JustifyContent::Center,
				align_items: AlignItems::Center,
				..default()
			},
			Pickable::IGNORE,
		))
		.with_children(|empty| {
			spawn_hud_text(
				empty,
				fonts.item(PANEL_ITEM_FONT_SIZE),
				"No owned items",
				if light { court::INK } else { RIVER_MIST },
				bevy::text::Justify::Center,
			);
		});
}

fn spawn_empty_drawer(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	active: bool,
	light: bool,
) -> Entity {
	let mut area = parent.spawn((
		InventoryScreenArea(InventoryRegion::Drawer),
		InventoryHudMenu,
		HudMenu::new(0),
		Node {
			width: Val::Percent(100.0),
			flex_grow: 1.0,
			min_height: Val::Px(0.0),
			justify_content: JustifyContent::Center,
			align_items: AlignItems::Center,
			..default()
		},
		Pickable::IGNORE,
	));
	if active {
		area.insert(HudOverlayMenu);
	}
	let entity = area.id();
	area.with_children(|empty| spawn_empty_storage(empty, fonts, light));
	entity
}

fn section_data<E: Copy>(
	node: &MenuNode<E>,
	section: InventorySection,
) -> Option<(Vec<GridCatalogChoice<E>>, Vec<EquipmentChoice<E>>, usize)> {
	fn walk<E: Copy>(
		nodes: &[MenuNode<E>],
		section: InventorySection,
		choices: &mut Vec<GridCatalogChoice<E>>,
		equipment: &mut Vec<EquipmentChoice<E>>,
		capacity: &mut Option<usize>,
		found: &mut bool,
	) {
		for node in nodes {
			match node {
				MenuNode::Section { label, children } if *label == section.label() => {
					*found = true;
					for child in children {
						match child {
							MenuNode::GridCatalog { max_selected, choices: values, .. } => {
								choices.extend(values.iter().cloned());
								*capacity = Some(*max_selected);
							}
							MenuNode::OrderedEquipment { rows } => {
								*capacity = Some(rows.iter().map(|row| row.capacity).sum());
								equipment.extend(
									rows.iter().flat_map(|row| row.choices.iter().cloned()),
								);
							}
							MenuNode::Fragment(nested) => {
								walk(nested, section, choices, equipment, capacity, found);
							}
							_ => {}
						}
					}
				}
				MenuNode::Fragment(children) | MenuNode::Section { children, .. } => {
					walk(children, section, choices, equipment, capacity, found);
				}
				_ => {}
			}
		}
	}
	let mut choices = Vec::new();
	let mut equipment = Vec::new();
	let mut capacity = None;
	let mut found = false;
	walk(
		std::slice::from_ref(node),
		section,
		&mut choices,
		&mut equipment,
		&mut capacity,
		&mut found,
	);
	if !found {
		return None;
	}
	if section == InventorySection::Lubikan && choices.is_empty() {
		choices.extend(equipment.iter().map(|choice| {
			let mut tile = choice.tile.clone();
			tile.selected = true;
			tile
		}));
	}
	let capacity = capacity.unwrap_or(match section {
		InventorySection::Clothing => 6,
		InventorySection::Tools | InventorySection::Skills => 3,
		InventorySection::Tanzes => 4,
		InventorySection::Lubikan => 1,
	});
	let capacity = if section == InventorySection::Lubikan { equipment.len() } else { capacity };
	Some((choices, equipment, capacity))
}

fn catalog_image<E, C: MenuThumbnailContext>(
	choice: &GridCatalogChoice<E>,
	thumbnails: &mut C,
) -> (Option<Handle<Image>>, Option<Entity>, Color) {
	let viewport = choice.image_key.and_then(|key| thumbnails.viewport_for_key(key));
	let thumbnail = if viewport.is_some() {
		None
	} else {
		crate::sink::catalog_art(choice, thumbnails).or_else(|| {
			(!choice.path.is_empty())
				.then(|| {
					thumbnails.image_for_asset(
						choice.path,
						choice.path,
						inventory_color(choice.preview),
						choice.thumbnail_camera,
					)
				})
				.flatten()
		})
	};
	let tint = crate::sink::catalog_tint(choice, thumbnails);
	(thumbnail, viewport, tint)
}

fn inventory_color(color: character_ui_menu::PreviewColor) -> Color {
	Color::srgba(color.red, color.green, color.blue, color.alpha)
}

fn bounded_focus(focused: usize, count: usize) -> Option<usize> {
	(count > 0).then(|| focused.min(count - 1))
}

fn current_equipped_rank<E>(choice: &GridCatalogChoice<E>) -> Option<u8> {
	choice.selected.then_some(choice.rank).flatten()
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy::ecs::system::RunSystemOnce;
	use menu_components::{HudFonts, RIVER_INK};

	fn grid_section(section: InventorySection, capacity: usize) -> MenuNode<()> {
		MenuNode::Section {
			label: "Inventory",
			children: vec![MenuNode::Section {
				label: section.label(),
				children: vec![MenuNode::GridCatalog {
					label: section.label(),
					max_selected: capacity,
					choices: Vec::new(),
				}],
			}],
		}
	}

	#[test]
	fn inventory_capacity_and_empty_focus_are_bounded() -> anyhow::Result<()> {
		for (section, expected) in [
			(InventorySection::Clothing, 6),
			(InventorySection::Tools, 3),
			(InventorySection::Skills, 3),
			(InventorySection::Tanzes, 4),
		] {
			let node = grid_section(section, expected);
			let (_, _, capacity) = section_data(&node, section)
				.ok_or_else(|| anyhow::anyhow!("missing {} section", section.label()))?;
			assert_eq!(capacity, expected, "{} capacity", section.label());
		}
		assert_eq!(bounded_focus(0, 0), None);
		assert_eq!(bounded_focus(99, 3), Some(2));
		assert_eq!(
			InventoryItemMetrics::PLAY.gallery_row_height
				* InventoryItemMetrics::PLAY.gallery_visible_rows as f32
				+ InventoryItemMetrics::PLAY.gallery_row_gap,
			InventoryItemMetrics::PLAY.gallery_viewport_height()
		);
		Ok(())
	}

	fn clothing_choices(count: usize) -> Vec<GridCatalogChoice<u8>> {
		(0..count)
			.map(|index| GridCatalogChoice {
				silhouette: None,
				label: format!("item-{index}"),
				detail: "W10".into(),
				path: "",
				thumbnail_camera: character_ui_menu::ThumbnailCamera::DEFAULT,
				preview: character_ui_menu::PreviewColor::WHITE,
				image_key: None,
				selected: index == 0,
				rank: (index == 0).then_some(1),
				item_key: Some(index),
				event: Some(index as u8),
			})
			.collect()
	}

	#[test]
	fn inventory_uses_masks_and_menu_colors_for_tanz_and_lubikan() -> anyhow::Result<()> {
		use character_ui_menu::{SilhouetteInk, ThumbnailCamera};
		use menu_components::theme::{LUBIKAN_INK, TANZ_INK};

		struct Masks;
		impl MenuThumbnailContext for Masks {
			fn image_for_asset(
				&mut self,
				_: &'static str,
				_: &'static str,
				_: Color,
				_: ThumbnailCamera,
			) -> Option<Handle<Image>> {
				None
			}

			fn silhouette_for_key(&mut self, key: u64) -> Option<Handle<Image>> {
				(key == 42).then(Handle::default)
			}
		}

		let mut choice = clothing_choices(1).pop().ok_or_else(|| anyhow::anyhow!("no tile"))?;
		choice.image_key = Some(42);
		for (role, color) in
			[(SilhouetteInk::Tanz, TANZ_INK), (SilhouetteInk::Lubikan, LUBIKAN_INK)]
		{
			choice.silhouette = Some(role);
			let (image, _, tint) = catalog_image(&choice, &mut Masks);
			assert!(image.is_some());
			assert_eq!(tint, color);
		}
		choice.silhouette = None;
		let (image, _, tint) = catalog_image(&choice, &mut Masks);
		assert!(image.is_none());
		assert_eq!(tint, Color::WHITE);
		Ok(())
	}

	fn clothing_inventory_node(count: usize) -> anyhow::Result<MenuNode<u8>> {
		let choices = clothing_choices(count);
		let tile = choices
			.first()
			.cloned()
			.ok_or_else(|| anyhow::anyhow!("clothing fixture needs at least one tile"))?;
		let equipped = EquipmentChoice {
			tool_cell: None,
			item_key: 0,
			tile,
			unequip: Some(0),
			move_left: None,
			move_right: None,
		};
		Ok(MenuNode::Section {
			label: "Inventory",
			children: vec![MenuNode::Section {
				label: "Clothing",
				children: vec![
					MenuNode::OrderedEquipment {
						rows: vec![character_ui_menu::OrderedEquipmentRow {
							label: "Clothing",
							capacity: 6,
							choices: vec![equipped],
						}],
					},
					MenuNode::GridCatalog { label: "Clothing", max_selected: 6, choices },
				],
			}],
		})
	}

	fn render_inventory(
		interactive: bool,
		drawer: InventoryDrawerMode,
	) -> anyhow::Result<(App, InventoryScreenSlots)> {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, AssetPlugin::default()));
		app.init_asset::<Image>();
		let session = InventoryMenuSession { drawer, ..default() };
		let viewport = app.world_mut().spawn(session).id();
		let node = clothing_inventory_node(3)?;
		let slots = app
			.world_mut()
			.run_system_once(move |mut commands: Commands, assets: Res<AssetServer>| {
				let fonts = HudFonts {
					black: Handle::default(),
					semibold: Handle::default(),
					regular: Handle::default(),
					logo: Handle::default(),
				};
				fill_inventory_screen(
					&mut commands,
					viewport,
					&fonts,
					&assets,
					InputPromptDevice::Keyboard,
					&node,
					interactive,
					&session,
					&mut crate::NoThumbnails,
				)
			})
			.map_err(|error| anyhow::anyhow!("inventory render: {error}"))?;
		app.world_mut().flush();
		Ok((app, slots))
	}

	fn drawer_art_sizes(world: &mut World, slots: &InventoryScreenSlots) -> Vec<f32> {
		let mut pending = vec![slots.menus[0]];
		let mut sizes = Vec::new();
		while let Some(entity) = pending.pop() {
			if let Some(art) = world.get::<InventoryItemArt>(entity) {
				sizes.push(art.px);
			}
			if let Some(children) = world.get::<Children>(entity) {
				pending.extend(children.iter());
			}
		}
		sizes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
		sizes
	}

	fn equipped_art_sizes(world: &mut World, slots: &InventoryScreenSlots) -> Vec<f32> {
		let mut pending = vec![slots.menus[1]];
		let mut sizes = Vec::new();
		while let Some(entity) = pending.pop() {
			if let Some(art) = world.get::<InventoryItemArt>(entity) {
				sizes.push(art.px);
			}
			if let Some(children) = world.get::<Children>(entity) {
				pending.extend(children.iter());
			}
		}
		sizes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
		sizes
	}

	#[test]
	fn compact_starter_kit_gallery_counts_visible_rows_at_ui_scale() {
		let compact =
			ComputedNode { size: Vec2::new(800.0, 496.0), inverse_scale_factor: 0.5, ..default() };
		let grant = InventoryItemMetrics::CHARACTER_CREATION;
		assert_eq!(grant.visible_gallery_rows(Some(&compact)), 1);
		assert_eq!(grant.visible_gallery_rows(None), 3);
		assert_eq!(InventoryItemMetrics::PLAY.visible_gallery_rows(Some(&compact)), 2);
		for mode in [InventoryDrawerMode::Rotary, InventoryDrawerMode::Gallery] {
			assert_eq!(grant.drawer_node(mode, true).min_height, Val::Px(0.0));
			assert_eq!(
				InventoryItemMetrics::PLAY.drawer_node(mode, true).min_height,
				Val::Px(InventoryItemMetrics::PLAY.drawer_height(mode))
			);
		}
	}

	#[test]
	fn character_creation_inventory_scales_item_art_and_slots() -> anyhow::Result<()> {
		let play = InventoryItemMetrics::PLAY;
		let grant = InventoryItemMetrics::CHARACTER_CREATION;
		assert_eq!(InventoryItemMetrics::for_interactive(true), play);
		assert_eq!(InventoryItemMetrics::for_interactive(false), grant);
		assert_eq!(grant.gallery_art_size, 96.0);
		assert_eq!(play.gallery_art_size, 40.0);
		assert_eq!(grant.rotary_art_size, 96.0);
		assert_eq!(play.rotary_art_size, 56.0);
		assert_eq!(grant.equipped_art_size, 52.0);
		assert_eq!(play.equipped_art_size, 38.0);
		assert!(grant.gallery_row_height > play.gallery_row_height);
		assert!(grant.equipped_row_height > play.equipped_row_height);
		assert!(grant.equipped_panel_percent > play.equipped_panel_percent);
		assert!(grant.equipped_rank_floats);
		assert!(!play.equipped_rank_floats);
		assert!(grant.drawer_grows);
		assert!(!play.drawer_grows);

		for drawer in [InventoryDrawerMode::Rotary, InventoryDrawerMode::Gallery] {
			let (mut play_app, play_slots) = render_inventory(true, drawer)?;
			let (mut grant_app, grant_slots) = render_inventory(false, drawer)?;
			let play_viewport = play_app
				.world_mut()
				.query_filtered::<Entity, With<InventoryItemMetrics>>()
				.single(play_app.world())?;
			let grant_viewport = grant_app
				.world_mut()
				.query_filtered::<Entity, With<InventoryItemMetrics>>()
				.single(grant_app.world())?;
			assert_eq!(play_app.world().get::<InventoryItemMetrics>(play_viewport), Some(&play));
			assert_eq!(grant_app.world().get::<InventoryItemMetrics>(grant_viewport), Some(&grant));
			assert!(grant_app.world().get::<InventoryScreenReadOnly>(grant_viewport).is_some());
			assert!(play_app.world().get::<InventoryScreenReadOnly>(play_viewport).is_none());

			let play_drawer_art = drawer_art_sizes(play_app.world_mut(), &play_slots);
			let grant_drawer_art = drawer_art_sizes(grant_app.world_mut(), &grant_slots);
			let expected_play_art = match drawer {
				InventoryDrawerMode::Rotary => play.rotary_art_size,
				InventoryDrawerMode::Gallery => play.gallery_art_size,
			};
			let expected_grant_art = match drawer {
				InventoryDrawerMode::Rotary => grant.rotary_art_size,
				InventoryDrawerMode::Gallery => grant.gallery_art_size,
			};
			assert!(!play_drawer_art.is_empty(), "play {drawer:?} must stamp item art");
			assert_eq!(play_drawer_art, vec![expected_play_art; play_drawer_art.len()]);
			assert_eq!(grant_drawer_art, vec![expected_grant_art; grant_drawer_art.len()]);
			assert!(expected_grant_art > expected_play_art);

			assert_eq!(
				equipped_art_sizes(play_app.world_mut(), &play_slots),
				vec![play.equipped_art_size]
			);
			assert_eq!(
				equipped_art_sizes(grant_app.world_mut(), &grant_slots),
				vec![grant.equipped_art_size]
			);

			let play_equipped = play_app
				.world_mut()
				.query::<(&InventoryAIOPSlot, &Node, Option<&InventoryItemKey>)>()
				.iter(play_app.world())
				.filter(|(_, _, key)| key.is_some())
				.map(|(_, node, _)| node.height)
				.collect::<Vec<_>>();
			let grant_equipped = grant_app
				.world_mut()
				.query::<(&InventoryAIOPSlot, &Node, Option<&InventoryItemKey>)>()
				.iter(grant_app.world())
				.filter(|(_, _, key)| key.is_some())
				.map(|(_, node, _)| node.height)
				.collect::<Vec<_>>();
			assert_eq!(play_equipped, vec![Val::Px(play.equipped_row_height)]);
			assert_eq!(grant_equipped, vec![Val::Px(grant.equipped_row_height)]);

			let grant_preview = grant_app
				.world()
				.get::<Node>(grant_slots.preview)
				.ok_or_else(|| anyhow::anyhow!("grant preview"))?;
			assert_eq!(grant_preview.display, Display::None);
			let grant_drawer = grant_app
				.world()
				.get::<ChildOf>(grant_slots.menus[0])
				.map(ChildOf::parent)
				.ok_or_else(|| anyhow::anyhow!("grant drawer"))?;
			let grant_drawer_node = grant_app
				.world()
				.get::<Node>(grant_drawer)
				.ok_or_else(|| anyhow::anyhow!("grant drawer node"))?;
			// Prefer the authored height, with room to shrink above the Starter Kit footer.
			assert_eq!(grant_drawer_node.height, Val::Px(grant.drawer_height(drawer)));
			assert_eq!(grant_drawer_node.min_height, Val::Px(0.0));
			assert_eq!(grant_drawer_node.flex_grow, 1.0);
			assert_eq!(grant_drawer_node.flex_shrink, 1.0);

			let grant_aiop = grant_app
				.world_mut()
				.query_filtered::<&Node, With<InventoryAIOPPanel>>()
				.single(grant_app.world())?;
			assert_eq!(grant_aiop.width, Val::Percent(grant.equipped_panel_percent));
			assert_eq!(grant_aiop.min_width, Val::Px(grant.equipped_min_width));
			let play_aiop = play_app
				.world_mut()
				.query_filtered::<&Node, With<InventoryAIOPPanel>>()
				.single(play_app.world())?;
			assert_eq!(play_aiop.width, Val::Percent(100.));
			assert_eq!(play_aiop.position_type, PositionType::Absolute);

			if drawer == InventoryDrawerMode::Gallery {
				let mut grids = grant_app.world_mut().query::<&Node>();
				assert!(grids.iter(grant_app.world()).any(|node| {
					node.display == Display::Grid
						&& node.grid_template_columns.len() == grant.gallery_columns
						&& node.grid_auto_rows.first()
							== Some(&GridTrack::px(grant.gallery_row_height))
				}));
				let mut play_grids = play_app.world_mut().query::<&Node>();
				assert!(play_grids.iter(play_app.world()).any(|node| {
					node.display == Display::Grid
						&& node.grid_template_columns.len() == play.gallery_columns
						&& node.grid_auto_rows.first()
							== Some(&GridTrack::px(play.gallery_row_height))
				}));
			} else {
				let play_layout = play_app
					.world_mut()
					.query::<&RotaryLayout>()
					.iter(play_app.world())
					.next()
					.copied();
				let grant_layout = grant_app
					.world_mut()
					.query::<&RotaryLayout>()
					.iter(grant_app.world())
					.next()
					.copied();
				assert_eq!(play_layout, Some(RotaryLayout::INVENTORY));
				assert_eq!(grant_layout, Some(RotaryLayout::for_inventory(false)));
			}
		}
		Ok(())
	}

	#[test]
	fn drawer_rank_badges_match_equipped_catalog_order_in_both_modes() -> anyhow::Result<()> {
		for drawer in [InventoryDrawerMode::Rotary, InventoryDrawerMode::Gallery] {
			let choices = [Some(2), None, Some(1)]
				.into_iter()
				.enumerate()
				.map(|(index, rank)| GridCatalogChoice {
					silhouette: None,
					label: format!("item-{index}"),
					detail: String::new(),
					path: "",
					thumbnail_camera: character_ui_menu::ThumbnailCamera::DEFAULT,
					preview: character_ui_menu::PreviewColor::WHITE,
					image_key: None,
					selected: rank.is_some(),
					rank,
					item_key: Some(index),
					event: Some(index as u8),
				})
				.collect();
			let node = MenuNode::Section {
				label: "Inventory",
				children: vec![MenuNode::Section {
					label: "Clothing",
					children: vec![MenuNode::GridCatalog {
						label: "Clothing",
						max_selected: 6,
						choices,
					}],
				}],
			};
			let mut app = App::new();
			app.add_plugins(MinimalPlugins);
			app.add_plugins(AssetPlugin::default());
			app.init_asset::<Image>();
			let viewport = app.world_mut().spawn(crate::widgets::OverlaySelectViewport).id();
			let fonts = HudFonts {
				black: Handle::default(),
				semibold: Handle::default(),
				regular: Handle::default(),
				logo: Handle::default(),
			};
			let session = InventoryMenuSession { drawer, ..default() };
			app.world_mut()
				.run_system_once(move |mut commands: Commands, assets: Res<AssetServer>| {
					let mut thumbnails = crate::NoThumbnails;
					fill_inventory_screen(
						&mut commands,
						viewport,
						&fonts,
						&assets,
						InputPromptDevice::Keyboard,
						&node,
						true,
						&session,
						&mut thumbnails,
					)
				})
				.map_err(|error| anyhow::anyhow!("render system failed: {error}"))?;
			app.world_mut().flush();
			let tiles = {
				let mut query = app.world_mut().query::<(Entity, &InventoryTile)>();
				let mut tiles = query
					.iter(app.world())
					.filter(|(_, tile)| tile.region == InventoryRegion::Drawer)
					.map(|(entity, tile)| (tile.ordinal, entity))
					.collect::<Vec<_>>();
				tiles.sort_by_key(|(ordinal, _)| *ordinal);
				tiles
			};
			assert_eq!(tiles.len(), 3);
			let ranks = tiles
				.into_iter()
				.map(|(_, tile)| descendant_rank_badges(app.world(), tile))
				.collect::<Vec<_>>();
			assert_eq!(
				ranks,
				vec![vec![(2, "2".to_owned())], vec![], vec![(1, "1".to_owned())]],
				"mode: {drawer:?}"
			);
		}
		Ok(())
	}

	fn descendant_rank_badges(world: &World, root: Entity) -> Vec<(u8, String)> {
		let mut pending = vec![root];
		let mut ranks = Vec::new();
		while let Some(entity) = pending.pop() {
			if let Some(badge) = world.get::<InventoryRankBadge>(entity) {
				let numeral = world
					.get::<Children>(entity)
					.into_iter()
					.flat_map(|children| children.iter())
					.find_map(|child| world.get::<Text>(child).map(|text| text.0.clone()))
					.unwrap_or_default();
				ranks.push((badge.0, numeral));
			}
			if let Some(children) = world.get::<Children>(entity) {
				pending.extend(children.iter());
			}
		}
		ranks.sort_unstable_by_key(|(rank, _)| *rank);
		ranks
	}

	#[test]
	fn lubikan_ledger_keeps_every_account_tile() -> anyhow::Result<()> {
		let choices: Vec<EquipmentChoice<()>> = (0..3)
			.map(|item_key| EquipmentChoice {
				tool_cell: None,
				item_key,
				tile: GridCatalogChoice::<()> {
					silhouette: None,
					label: format!("account-{item_key}"),
					detail: "Always equipped".into(),
					path: "",
					thumbnail_camera: character_ui_menu::ThumbnailCamera::DEFAULT,
					preview: character_ui_menu::PreviewColor::WHITE,
					image_key: None,
					selected: true,
					rank: Some(item_key as u8 + 1),
					item_key: Some(item_key),
					event: None,
				},
				unequip: None,
				move_left: None,
				move_right: None,
			})
			.collect();
		let node = MenuNode::Section {
			label: "Inventory",
			children: vec![MenuNode::Section {
				label: "Lubikan",
				children: vec![MenuNode::OrderedEquipment {
					rows: vec![character_ui_menu::OrderedEquipmentRow {
						label: "Lubikan",
						capacity: 1,
						choices,
					}],
				}],
			}],
		};
		let (drawer, ledger, capacity) = section_data(&node, InventorySection::Lubikan)
			.ok_or_else(|| anyhow::anyhow!("missing Lubikan section"))?;
		assert_eq!(drawer.len(), 3);
		assert!(drawer
			.iter()
			.all(|choice| choice.selected && choice.item_key.is_some() && choice.event.is_none()));
		assert_eq!(ledger.len(), 3);
		assert_eq!(capacity, 3);
		Ok(())
	}

	#[test]
	fn inventory_drawer_collapses_and_preview_fills_available_space_until_picker_opens(
	) -> anyhow::Result<()> {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, AssetPlugin::default()));
		app.init_asset::<Image>();
		let viewport = app.world_mut().spawn(InventoryMenuSession::default()).id();
		let render = |world: &mut World, interactive| -> anyhow::Result<InventoryScreenSlots> {
			world
				.run_system_once(
					move |mut commands: Commands,
					      assets: Res<AssetServer>,
					      sessions: Query<&InventoryMenuSession>| {
						let session = sessions
							.get(viewport)
							.copied()
							.map_err(|error| anyhow::anyhow!("session: {error}"))?;
						let fonts = HudFonts {
							black: Handle::default(),
							semibold: Handle::default(),
							regular: Handle::default(),
							logo: Handle::default(),
						};
						Ok(fill_inventory_screen(
							&mut commands,
							viewport,
							&fonts,
							&assets,
							InputPromptDevice::Keyboard,
							&grid_section(InventorySection::Clothing, 6),
							interactive,
							&session,
							&mut crate::NoThumbnails,
						))
					},
				)
				.map_err(|error| anyhow::anyhow!("inventory render: {error}"))?
		};
		for (mode, expected_height) in [
			(InventoryDrawerMode::Rotary, 190.0),
			(InventoryDrawerMode::Gallery, InventoryItemMetrics::PLAY.gallery_drawer_height),
		] {
			app.world_mut()
				.get_mut::<InventoryMenuSession>(viewport)
				.ok_or_else(|| anyhow::anyhow!("session"))?
				.drawer = mode;
			let slots = render(app.world_mut(), true)?;
			app.world_mut().flush();
			let drawer = app
				.world()
				.get::<ChildOf>(slots.menus[0])
				.map(ChildOf::parent)
				.ok_or_else(|| anyhow::anyhow!("drawer panel"))?;
			let dim = app
				.world_mut()
				.query_filtered::<Entity, With<InventoryAIOPDim>>()
				.single(app.world())?;
			let drawer_height = app.world().get::<Node>(drawer).map(|node| node.height);
			assert_eq!(drawer_height, Some(Val::Px(expected_height)));
			let preview = app
				.world()
				.get::<Node>(slots.preview)
				.ok_or_else(|| anyhow::anyhow!("preview layout"))?;
			assert_eq!(preview.height, Val::Auto);
			assert_eq!(preview.flex_basis, Val::Px(0.0));
			assert_eq!(preview.flex_grow, 1.0);
			assert_eq!(
				app.world().get::<Node>(drawer).map(|node| node.display),
				Some(Display::None)
			);
			assert_eq!(app.world().get::<Visibility>(drawer), Some(&Visibility::Hidden));
			assert_eq!(app.world().get::<Visibility>(dim), Some(&Visibility::Hidden));
			for picker_open in [true, false, true, false] {
				let mut session = app
					.world_mut()
					.get_mut::<InventoryMenuSession>(viewport)
					.ok_or_else(|| anyhow::anyhow!("session"))?;
				session.picker_source = picker_open.then_some(crate::InventoryPickerSource {
					ordinal: 0,
					item: None,
					attempted_item: None,
				});
				session.region =
					if picker_open { InventoryRegion::Drawer } else { InventoryRegion::Equipped };
				drop(session);
				app.world_mut()
					.run_system_once(sync_inventory_presentation)
					.map_err(|error| anyhow::anyhow!("picker presentation: {error}"))?;
				let expected = if picker_open { Visibility::Inherited } else { Visibility::Hidden };
				assert_eq!(app.world().get::<Visibility>(drawer), Some(&expected));
				assert_eq!(app.world().get::<Visibility>(dim), Some(&expected));
				assert_eq!(app.world().get::<Node>(drawer).map(|node| node.height), drawer_height);
				assert_eq!(
					app.world().get::<Node>(drawer).map(|node| node.display),
					Some(if picker_open { Display::Flex } else { Display::None })
				);
				assert!(app.world().get::<InventoryCharacterPreviewSlot>(slots.preview).is_some());
			}
		}
		let readonly = render(app.world_mut(), false)?;
		app.world_mut().flush();
		let drawer = app
			.world()
			.get::<ChildOf>(readonly.menus[0])
			.map(ChildOf::parent)
			.ok_or_else(|| anyhow::anyhow!("read-only drawer panel"))?;
		app.world_mut()
			.run_system_once(sync_inventory_presentation)
			.map_err(|error| anyhow::anyhow!("read-only presentation: {error}"))?;
		assert_eq!(app.world().get::<Visibility>(drawer), Some(&Visibility::Inherited));
		assert_eq!(app.world().get::<Node>(drawer).map(|node| node.display), Some(Display::Flex));
		let dim = app
			.world_mut()
			.query_filtered::<Entity, With<InventoryAIOPDim>>()
			.single(app.world())?;
		assert_eq!(app.world().get::<Visibility>(dim), Some(&Visibility::Hidden));
		assert_eq!(app.world_mut().query::<&InventoryFolderHeader>().iter(app.world()).count(), 0,);
		assert_eq!(
			app.world_mut()
				.query::<&InventoryControl>()
				.iter(app.world())
				.filter(|control| {
					matches!(
						control.0,
						character_ui_menu::InventoryControlAction::PreviousSection
							| character_ui_menu::InventoryControlAction::NextSection
					)
				})
				.count(),
			2,
		);
		assert!(!app
			.world()
			.get::<InventoryMenuSession>(viewport)
			.is_some_and(|session| session.folder_navigation));
		Ok(())
	}

	#[test]
	fn folders_share_one_scrolling_menu_and_keep_slot_ordinals_separate() -> anyhow::Result<()> {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, AssetPlugin::default()));
		app.init_asset::<Image>();
		let viewport = app.world_mut().spawn_empty().id();
		for expanded in InventorySection::ALL.into_iter().map(Some).chain([None]) {
			let section = expanded.unwrap_or(InventorySection::Clothing);
			let session = InventoryMenuSession {
				section,
				expanded_section: expanded,
				left_focus: expanded.map_or(InventoryLeftFocus::Header(section), |section| {
					InventoryLeftFocus::Slot { section, ordinal: 0 }
				}),
				..default()
			};
			let node = MenuNode::Fragment(
				InventorySection::ALL
					.into_iter()
					.map(|section| grid_section(section, 2))
					.collect(),
			);
			let slots = app
				.world_mut()
				.run_system_once(move |mut commands: Commands, assets: Res<AssetServer>| {
					let fonts = HudFonts {
						black: Handle::default(),
						semibold: Handle::default(),
						regular: Handle::default(),
						logo: Handle::default(),
					};
					fill_inventory_screen(
						&mut commands,
						viewport,
						&fonts,
						&assets,
						InputPromptDevice::Keyboard,
						&node,
						true,
						&session,
						&mut crate::NoThumbnails,
					)
				})
				.map_err(|error| anyhow::anyhow!("folder render: {error}"))?;
			app.world_mut().flush();
			let mut headers = app.world_mut().query::<(&InventoryFolderHeader, &HudMenuItem)>();
			let mut headers = headers
				.iter(app.world())
				.map(|(header, row)| (header.0, row.index, row.menu))
				.collect::<Vec<_>>();
			headers.sort_by_key(|(_, index, _)| *index);
			assert_eq!(headers.len(), InventorySection::ALL.len());
			assert_eq!(
				headers.iter().map(|(section, _, _)| *section).collect::<Vec<_>>(),
				InventorySection::ALL
			);
			assert!(headers.iter().all(|(_, _, menu)| *menu == slots.menus[1]));
			assert!(app.world().get::<HudScrollViewport>(slots.menus[1]).is_some());
			let mut tiles =
				app.world_mut().query::<(&InventoryTile, &InventoryAIOPSlot, &HudMenuItem)>();
			let mut tiles = tiles.iter(app.world()).collect::<Vec<_>>();
			tiles.sort_by_key(|(_, slot, _)| slot.ordinal);
			let has_slot = expanded.is_some_and(|section| section != InventorySection::Lubikan);
			if expanded == Some(InventorySection::Tools) {
				assert_eq!(tiles.len(), 2);
				assert_eq!(tiles[1].1.ordinal, 1);
				assert_eq!(tiles[1].2.index, tiles[0].2.index + 1);
			} else {
				assert_eq!(tiles.len(), usize::from(has_slot));
			}
			assert_eq!(slots.item_count[1], 5 + tiles.len());
			if let Some(section) = expanded.filter(|_| has_slot) {
				let (tile, slot, row) = tiles[0];
				assert_eq!(tile.section, section);
				assert_eq!(tile.ordinal, 0);
				assert_eq!(slot.ordinal, 0);
				assert_eq!(slot.capacity, 2);
				assert_eq!(row.index, section.index() + 1);
				assert_eq!(slots.focused_index[1], Some(row.index));
			}
			let mut controls = app.world_mut().query::<&InventoryControl>();
			assert!(!controls.iter(app.world()).any(|control| matches!(
				control.0,
				character_ui_menu::InventoryControlAction::PreviousSection
					| character_ui_menu::InventoryControlAction::NextSection
			)));
			let (header, index) = app
				.world_mut()
				.query::<(Entity, &InventoryFolderHeader, &HudMenuItem)>()
				.iter(app.world())
				.find_map(|(entity, _, row)| (row.index == 0).then_some((entity, row.index)))
				.ok_or_else(|| anyhow::anyhow!("first folder header"))?;
			let children = app
				.world()
				.get::<Children>(header)
				.ok_or_else(|| anyhow::anyhow!("header children"))?;
			let descendants = children
				.iter()
				.chain(
					children
						.iter()
						.filter_map(|child| app.world().get::<Children>(child))
						.flat_map(|c| c.iter()),
				)
				.collect::<Vec<_>>();
			let caption = descendants
				.iter()
				.copied()
				.find(|e| app.world().get::<Text>(*e).is_some_and(|text| text.0 == "Clothing"))
				.ok_or_else(|| anyhow::anyhow!("Clothing caption"))?;
			let gold = Color::srgb(1., 0.73, 0.36);
			for (selected, expected) in [
				(index, gold),
				(
					index + 1,
					if expanded == Some(InventorySection::Clothing) {
						gold
					} else {
						Color::srgb(0.78, 0.85, 0.81)
					},
				),
			] {
				app.world_mut()
					.get_mut::<HudMenu>(slots.menus[1])
					.ok_or_else(|| anyhow::anyhow!("folder menu"))?
					.selected = selected;
				app.world_mut()
					.run_system_once(court::sync_ink)
					.map_err(|e| anyhow::anyhow!("ink: {e}"))?;
				assert_eq!(app.world().get::<TextColor>(caption).map(|c| c.0), Some(expected));
				assert!(app
					.world()
					.get::<BackgroundColor>(caption)
					.is_none_or(|c| c.0 == Color::NONE));
				assert!(descendants.iter().any(|e| app
					.world()
					.get::<ImageNode>(*e)
					.is_some_and(|icon| icon.color
						== if expected == gold { gold } else { Color::srgb(0.59, 0.8, 0.77) })));
			}
		}
		Ok(())
	}

	#[test]
	fn gallery_shell_spawns_two_rows_and_only_the_next_empty_slot_is_focusable(
	) -> anyhow::Result<()> {
		let choices = (0..15)
			.map(|index| GridCatalogChoice {
				silhouette: None,
				label: format!("item-{index}"),
				detail: String::new(),
				path: "",
				thumbnail_camera: character_ui_menu::ThumbnailCamera::DEFAULT,
				preview: character_ui_menu::PreviewColor::WHITE,
				image_key: None,
				selected: false,
				rank: None,
				item_key: Some(index),
				event: Some(index as u8),
			})
			.collect::<Vec<_>>();
		let mut equipped_tile = choices
			.first()
			.cloned()
			.ok_or_else(|| anyhow::anyhow!("fixture catalog choice"))?;
		equipped_tile.selected = true;
		let node = MenuNode::Section {
			label: "Inventory",
			children: vec![MenuNode::Section {
				label: "Clothing",
				children: vec![
					MenuNode::GridCatalog { label: "Clothing", max_selected: 6, choices },
					MenuNode::OrderedEquipment {
						rows: vec![character_ui_menu::OrderedEquipmentRow {
							label: "Clothing",
							capacity: 6,
							choices: vec![EquipmentChoice {
								tool_cell: None,
								item_key: 0,
								tile: equipped_tile,
								unequip: Some(0),
								move_left: None,
								move_right: None,
							}],
						}],
					},
				],
			}],
		};
		let mut app = App::new();
		app.add_plugins(MinimalPlugins);
		app.add_plugins(AssetPlugin::default());
		app.init_asset::<Image>();
		app.init_resource::<menu_components::MenuModalStack>();
		app.add_observer(crate::input::navigate_inventory_menu);
		let viewport = app.world_mut().spawn(crate::widgets::OverlaySelectViewport).id();
		let fonts = HudFonts {
			black: Handle::default(),
			semibold: Handle::default(),
			regular: Handle::default(),
			logo: Handle::default(),
		};
		let mut session = InventoryMenuSession {
			drawer: InventoryDrawerMode::Gallery,
			left_focus: InventoryLeftFocus::Slot {
				section: InventorySection::Clothing,
				ordinal: 0,
			},
			..default()
		};
		session.section_memory[InventorySection::Clothing.index()]
			[InventoryRegion::Drawer.index()]
		.gallery_scroll = 1;
		app.world_mut().entity_mut(viewport).insert(session);
		let _slots = app
			.world_mut()
			.run_system_once(move |mut commands: Commands, assets: Res<AssetServer>| {
				let mut thumbnails = crate::NoThumbnails;
				fill_inventory_screen(
					&mut commands,
					viewport,
					&fonts,
					&assets,
					InputPromptDevice::Keyboard,
					&node,
					true,
					&session,
					&mut thumbnails,
				)
			})
			.map_err(|error| anyhow::anyhow!("render system failed: {error}"))?;
		app.world_mut().flush();
		let mut slots = app.world_mut().query::<&InventoryAIOPSlot>();
		assert_eq!(slots.iter(app.world()).count(), 2);
		let mut menus = app.world_mut().query::<&HudMenu>();
		assert_eq!(
			menus
				.get(app.world(), _slots.menus[1])
				.map_err(|_| anyhow::anyhow!("missing Equipped menu"))?
				.item_count,
			7
		);
		let mut manual_scroll = app.world_mut().query::<(&HudScrollManual, &ScrollPosition)>();
		let manual_offsets = manual_scroll.iter(app.world()).collect::<Vec<_>>();
		assert_eq!(manual_offsets.len(), 1);
		assert_eq!(manual_offsets[0].1.y, INVENTORY_GALLERY_ROW_STEP);
		let mut drawer_nodes = app.world_mut().query::<(&InventoryScreenArea, &Node)>();
		let viewport_node = drawer_nodes
			.iter(app.world())
			.find_map(|(area, node)| (area.0 == InventoryRegion::Drawer).then_some(node))
			.ok_or_else(|| anyhow::anyhow!("missing gallery viewport"))?;
		assert_eq!(
			viewport_node.height,
			Val::Px(InventoryItemMetrics::PLAY.gallery_viewport_height())
		);
		let mut grids = app.world_mut().query::<&Node>();
		assert!(grids.iter(app.world()).any(|node| {
			node.display == Display::Grid
				&& node.grid_template_columns.len() == INVENTORY_GALLERY_COLUMNS
				&& node.grid_auto_rows.len() == 1
				&& node.grid_auto_rows[0] == GridTrack::px(INVENTORY_GALLERY_ROW_HEIGHT)
				&& node.min_height == Val::Px(InventoryItemMetrics::PLAY.gallery_content_height(3))
				&& node.flex_shrink == 0.0
		}));
		let mut tiles = app.world_mut().query::<&InventoryTile>();
		assert_eq!(tiles.iter(app.world()).count(), 17);

		let pluses = app
			.world_mut()
			.query::<(Entity, &Text, &ChildOf)>()
			.iter(app.world())
			.filter(|(_, text, _)| text.0 == "+")
			.map(|(entity, _, parent)| (entity, parent.parent()))
			.collect::<Vec<_>>();
		assert_eq!(pluses.len(), 1, "only the next empty slot should be visible");
		let (caption, reachable) = pluses
			.iter()
			.copied()
			.find(|(_, row)| {
				app.world()
					.get::<HudMenuItem>(*row)
					.is_some_and(|item| item.menu == _slots.menus[1] && item.index == 2)
			})
			.ok_or_else(|| anyhow::anyhow!("next empty slot"))?;
		assert!(app.world().get::<InventoryControl>(reachable).is_some());
		app.world_mut().trigger(menu_components::MenuNavImpulse::new(
			_slots.menus[1],
			menu_components::MenuNav::Down,
		));
		app.world_mut().flush();
		app.world_mut()
			.run_system_once(menu_components::sync_hover_tiles)
			.map_err(|error| anyhow::anyhow!("empty slot highlight: {error}"))?;
		assert_eq!(
			app.world().get::<BackgroundColor>(reachable).map(|color| color.0),
			Some(RIVER_PAPER)
		);
		assert_eq!(app.world().get::<TextColor>(caption).map(|color| color.0), Some(RIVER_INK));
		app.world_mut().trigger(menu_components::MenuNavImpulse::new(
			_slots.menus[1],
			menu_components::MenuNav::Up,
		));
		app.world_mut().flush();
		app.world_mut()
			.run_system_once(menu_components::sync_hover_tiles)
			.map_err(|error| anyhow::anyhow!("empty slot idle style: {error}"))?;
		assert_eq!(
			app.world().get::<BackgroundColor>(reachable).map(|color| color.0),
			Some(Color::NONE)
		);
		assert_eq!(app.world().get::<TextColor>(caption).map(|color| color.0), Some(RIVER_PAPER));
		assert_ne!(app.world().get::<BorderColor>(reachable), Some(&BorderColor::all(Color::NONE)));
		Ok(())
	}

	fn render_editable<E: Copy + Send + Sync + 'static>(
		node: MenuNode<E>,
		session: InventoryMenuSession,
	) -> anyhow::Result<(App, InventoryScreenSlots)> {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, AssetPlugin::default()));
		app.init_asset::<Image>();
		let viewport = app.world_mut().spawn(session).id();
		let slots = app
			.world_mut()
			.run_system_once(move |mut commands: Commands, assets: Res<AssetServer>| {
				let fonts = HudFonts {
					black: Handle::default(),
					semibold: Handle::default(),
					regular: Handle::default(),
					logo: Handle::default(),
				};
				fill_inventory_screen(
					&mut commands,
					viewport,
					&fonts,
					&assets,
					InputPromptDevice::Keyboard,
					&node,
					true,
					&session,
					&mut crate::NoThumbnails,
				)
			})
			.map_err(|error| anyhow::anyhow!("inventory render: {error}"))?;
		app.world_mut().flush();
		Ok((app, slots))
	}

	#[test]
	fn header_shortcuts_open_a_real_destination_and_return_to_the_same_slot() -> anyhow::Result<()>
	{
		let (mut app, _) = render_editable(
			MenuNode::Fragment(
				InventorySection::ALL
					.into_iter()
					.map(|section| grid_section(section, 2))
					.collect(),
			),
			InventoryMenuSession::default(),
		)?;
		app.init_resource::<menu_components::MenuModalStack>();
		app.add_observer(crate::input::inventory_shortcut);
		let click = |app: &mut App, entity: Entity| {
			use bevy::{
				camera::NormalizedRenderTarget,
				picking::{
					backend::HitData,
					pointer::{Location, PointerButton, PointerId},
				},
			};
			app.world_mut().trigger(PointerClick {
				entity,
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
			app.world_mut().flush();
		};
		let (open, item) = app
			.world_mut()
			.query::<(Entity, &court::Shortcut)>()
			.iter(app.world())
			.find_map(|(e, s)| match s {
				court::Shortcut::Browse(InventorySection::Tools, item) => Some((e, *item)),
				_ => None,
			})
			.ok_or_else(|| anyhow::anyhow!("tools shortcut"))?;
		click(&mut app, open);
		let mut sessions = app.world_mut().query::<(Entity, &InventoryMenuSession)>();
		let (root, session) = sessions.single(app.world())?;
		assert_eq!(session.section, InventorySection::Tools);
		assert_eq!(session.region, InventoryRegion::Drawer);
		assert_eq!(session.picker_source.map(|s| (s.ordinal, s.item)), Some((0, item)));
		let back = app.world_mut().spawn((court::Shortcut::Loadout, ChildOf(root))).id();
		click(&mut app, back);
		let (_, session) = sessions.single(app.world())?;
		assert_eq!(session.region, InventoryRegion::Equipped);
		assert_eq!(
			session.left_focus,
			InventoryLeftFocus::Slot { section: InventorySection::Tools, ordinal: 0 }
		);
		assert!(session.picker_source.is_none());
		Ok(())
	}

	#[test]
	fn top_folder_focus_mark_stays_inside_the_button() -> anyhow::Result<()> {
		let (mut app, slots) = render_editable(
			MenuNode::Fragment(
				InventorySection::ALL
					.into_iter()
					.map(|section| grid_section(section, 2))
					.collect(),
			),
			InventoryMenuSession { expanded_section: None, ..default() },
		)?;
		let list = app
			.world()
			.get::<Node>(slots.menus[1])
			.ok_or_else(|| anyhow::anyhow!("equipped list"))?;
		assert_eq!(list.overflow, Overflow::scroll_y());
		let header = app
			.world_mut()
			.query::<(Entity, &InventoryFolderHeader, &HudMenuItem)>()
			.iter(app.world())
			.find_map(|(entity, header, row)| {
				(header.0 == InventorySection::Clothing && row.index == 0).then_some(entity)
			})
			.ok_or_else(|| anyhow::anyhow!("top Clothing folder"))?;
		assert!(app.world().get::<Outline>(header).is_none());
		assert!(app.world().get::<Children>(header).is_some_and(|children| children.iter().any(
			|child| app.world().get::<Node>(child).is_some_and(|n| n.width == Val::VMin(0.45)
				&& n.height == Val::Percent(100.)
				&& n.left == Val::Percent(0.))
		)));
		let parent = app
			.world()
			.get::<ChildOf>(header)
			.ok_or_else(|| anyhow::anyhow!("folder parent"))?
			.parent();
		assert_eq!(parent, slots.menus[1]);
		Ok(())
	}

	#[test]
	fn aiop_and_selection_drawer_omit_backing_panels() -> anyhow::Result<()> {
		let (mut app, slots) = render_editable(
			grid_section(InventorySection::Clothing, 6),
			InventoryMenuSession {
				picker_source: Some(crate::InventoryPickerSource {
					ordinal: 0,
					item: None,
					attempted_item: None,
				}),
				region: InventoryRegion::Drawer,
				..default()
			},
		)?;
		let aiop = app
			.world_mut()
			.query_filtered::<Entity, With<InventoryAIOPPanel>>()
			.single(app.world())?;
		assert!(
			!InventoryScreenArea::has_backing_fill(app.world().get::<BackgroundColor>(aiop)),
			"AIOP must not paint a backing panel"
		);
		let drawer = app
			.world()
			.get::<ChildOf>(slots.menus[0])
			.ok_or_else(|| anyhow::anyhow!("selection drawer"))?
			.parent();
		assert!(app.world().get::<InventoryDrawerPresentation>(drawer).is_some());
		assert!(
			!InventoryScreenArea::has_backing_fill(app.world().get::<BackgroundColor>(drawer)),
			"selection drawer must not paint a backing panel"
		);
		assert!(!InventoryScreenArea::has_backing_fill(
			app.world().get::<BackgroundColor>(slots.menus[1])
		));
		Ok(())
	}

	#[test]
	fn rotary_selection_keeps_cards_and_omits_the_track_ring() -> anyhow::Result<()> {
		let choices = (0..3)
			.map(|index| GridCatalogChoice {
				silhouette: None,
				label: format!("item-{index}"),
				detail: String::new(),
				path: "",
				thumbnail_camera: character_ui_menu::ThumbnailCamera::DEFAULT,
				preview: character_ui_menu::PreviewColor::WHITE,
				image_key: None,
				selected: false,
				rank: None,
				item_key: Some(index),
				event: Some(index as u8),
			})
			.collect();
		let node = MenuNode::Section {
			label: "Inventory",
			children: vec![MenuNode::Section {
				label: "Clothing",
				children: vec![MenuNode::GridCatalog {
					label: "Clothing",
					max_selected: 6,
					choices,
				}],
			}],
		};
		let (mut app, _slots) = render_editable(
			node,
			InventoryMenuSession {
				drawer: InventoryDrawerMode::Rotary,
				picker_source: Some(crate::InventoryPickerSource {
					ordinal: 0,
					item: None,
					attempted_item: None,
				}),
				region: InventoryRegion::Drawer,
				..default()
			},
		)?;
		let cards = app.world_mut().query::<&InventoryCarouselCard>().iter(app.world()).count();
		assert_eq!(cards, 3);
		let mut fills = app.world_mut().query::<&BackgroundColor>();
		assert!(!fills
			.iter(app.world())
			.any(|color| { InventoryCarouselCard::is_removed_track_fill(color.0) }));
		let mut tracks = app.world_mut().query::<(&BackgroundColor, &UiTransform)>();
		assert!(!tracks.iter(app.world()).any(|(color, transform)| {
			InventoryCarouselCard::is_track_transform(transform) && color.0.alpha() > 0.0
		}));
		Ok(())
	}
}
