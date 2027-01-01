//! Loadout rail, collection inspector and skill-map tapestry. The domain host supplies
//! measurements and projected positions. Focus and item actions stay on the shared menus.
use super::*;
use menu_components::RIVER_GOLD;

pub(super) const INK: Color = Color::srgb(0.056, 0.15, 0.176);
pub(super) const DUSK: Color = Color::srgb(0.105, 0.105, 0.166);
const BONE: Color = Color::srgb(0.94, 0.895, 0.79);
const RUST: Color = Color::srgb(0.51, 0.24, 0.12);

#[derive(Default)]
pub struct InventoryDetails {
	pub name: String,
	pub species: String,
	pub serif: Option<Handle<Font>>,
	pub height: f32,
	pub live: bool,
	pub items: Vec<ItemDetails>,
}

#[derive(Default, Clone)]
pub struct ItemDetails {
	pub stats: Vec<(String, String)>,
	pub blade: Option<&'static str>,
	pub map: Option<MapDetails>,
}

#[derive(Clone)]
pub struct MapDetails {
	pub label: &'static str,
	pub description: &'static str,
	pub projection: Option<(f32, Vec<Vec2>)>,
}

pub(super) fn metrics(
	mut m: InventoryItemMetrics,
	section: InventorySection,
	details: &InventoryDetails,
) -> InventoryItemMetrics {
	if details.height <= 0. {
		return m;
	}
	let unit = details.height / 720.;
	let map = section == InventorySection::Skills;
	m.equipped_row_height = unit
		* match section {
			InventorySection::Tools => 108.,
			InventorySection::Clothing => 68.,
			_ => 84.,
		};
	m.equipped_empty_min_height = unit * 57.;
	m.equipped_art_size = m.equipped_row_height * 0.79;
	m.equipped_label_px = unit * 18.;
	m.equipped_rank_size = unit * 28.;
	m.gallery_columns = if map { 3 } else { 4 };
	m.gallery_row_height = unit * if map { 102. } else { 202. };
	m.gallery_row_gap = unit * 10.;
	m.gallery_drawer_height = m.gallery_viewport_height() + 15.;
	m.gallery_art_size = unit * if map { 65. } else { 131. };
	m.gallery_label_px = unit * if map { 15. } else { 17. };
	m.gallery_rank_size = unit * 24.;
	m
}

pub(super) fn rect(x: f32, y: f32, w: f32, h: f32) -> Node {
	Node {
		position_type: PositionType::Absolute,
		left: Val::Percent(x),
		top: Val::Percent(y),
		width: Val::Percent(w),
		height: Val::Percent(h),
		..default()
	}
}
fn text(
	parent: &mut ChildSpawnerCommands,
	value: impl Into<String>,
	font: &Handle<Font>,
	size: f32,
	color: Color,
	node: Node,
) {
	parent.spawn((
		Text::new(value),
		TextFont { font: font.clone().into(), font_size: FontSize::VMin(size), ..default() },
		TextColor(color),
		node,
		Pickable::IGNORE,
	));
}
pub(super) fn titles(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	details: &InventoryDetails,
	session: &InventoryMenuSession,
	device: InputPromptDevice,
) {
	if details.live {
		for (x, width) in [(0., 27.), (62., 38.)] {
			parent.spawn((
				rect(x, 0., width, 100.),
				BackgroundColor(INK.with_alpha(0.86)),
				Pickable::IGNORE,
			));
		}
	}
	let serif = details.serif.as_ref().unwrap_or(&fonts.semibold);
	text(parent, "Inventory", serif, 3.6, RIVER_PAPER, rect(3., 3., 40., 8.));
	text(
		parent,
		details.species.to_uppercase(),
		&fonts.semibold,
		2.1,
		RIVER_GOLD,
		rect(3., 15., 25., 5.),
	);
	text(
		parent,
		&details.name,
		serif,
		if details.name.chars().count() > 11 { 3.4 } else { 5.5 },
		RIVER_PAPER,
		Node { overflow: Overflow::clip(), ..rect(3., 19., 25., 12.) },
	);
	let section = session.expanded_section;
	let name = match section {
		Some(InventorySection::Tools) => "Ready order",
		Some(InventorySection::Skills) => "Skill maps",
		Some(InventorySection::Clothing) => "Worn",
		Some(InventorySection::Tanzes) => "Movement",
		Some(InventorySection::Lubikan) => "Accounts",
		None => "Choose a category",
	};
	text(parent, name, serif, 4., RIVER_PAPER, rect(64., 12., 35., 9.));
	text(
		parent,
		if device == InputPromptDevice::Pad {
			"LB  /  RB     Category"
		} else {
			"PgUp  /  PgDn     Category"
		},
		&fonts.semibold,
		2.1,
		RIVER_MIST,
		rect(3., 90., 30., 5.),
	);
}
pub(super) fn category(
	parent: &mut ChildSpawnerCommands,
	assets: &AssetServer,
	fonts: &HudFonts,
	section: InventorySection,
	equipped: usize,
	capacity: usize,
	expanded: bool,
	menu: Entity,
	index: usize,
) {
	let face = if expanded { RIVER_GOLD } else { RIVER_MIST };
	parent
		.spawn((
			Button::default(),
			bevy::picking::hover::Hovered::default(),
			InventoryFolderHeader(section),
			HudMenuItem { menu, index },
			HoverTile { equipped: false, preserve_fill: false, face },
			Node {
				align_items: AlignItems::Center,
				padding: UiRect::horizontal(Val::Vh(1.6)),
				column_gap: Val::Vh(1.7),
				..rect(2., 33. + section.index() as f32 * 10., 24., 9.)
			},
			BorderColor::all(Color::NONE),
			BackgroundColor(Color::NONE),
			InventoryFolderHeader::focus_outline(),
		))
		.with_children(|row| {
			row.spawn((
				ImageNode {
					image: assets.load(format!("menu/inventory/cat{}.png", section.index())),
					color: Color::srgb(0.29, 0.64, 0.58),
					..default()
				},
				Node { width: Val::VMin(4.), height: Val::VMin(4.), ..default() },
				Pickable::IGNORE,
			));
			for (v, size, grow) in
				[(section.label().to_owned(), 3.2, 1.), (format!("{equipped}/{capacity}"), 2.1, 0.)]
			{
				row.spawn((
					TileWrap,
					Text::new(v),
					TextFont {
						font: fonts.semibold.clone().into(),
						font_size: FontSize::VMin(size),
						..default()
					},
					TextColor(face),
					Node { flex_grow: grow, ..default() },
					Pickable::IGNORE,
				));
			}
		});
}

pub(super) fn drawer(
	m: InventoryItemMetrics,
	mode: InventoryDrawerMode,
	visible: bool,
	map: bool,
) -> Node {
	let (x, y, w) = match (map, mode) {
		(true, _) => (54., 61., 43.),
		(false, InventoryDrawerMode::Gallery) => (3., 25., 55.),
		(false, _) => (3., 39., 55.),
	};
	Node {
		position_type: PositionType::Absolute,
		left: Val::Percent(x),
		top: Val::Percent(y),
		width: Val::Percent(w),
		..m.drawer_node(mode, visible)
	}
}

#[derive(Component)]
pub(crate) struct Swatch(pub bool);

/// A stationary pointer should never invert a second tile under controller focus.
pub(crate) fn sync_swatches(
	menus: Query<&HudMenu, With<HudOverlayMenu>>,
	mut tiles: Query<(
		&Swatch,
		&HudMenuItem,
		&bevy::picking::hover::Hovered,
		&Children,
		&mut BackgroundColor,
		&mut Outline,
	)>,
	mut labels: Query<&mut TextColor, With<TileWrap>>,
) {
	for (swatch, item, hover, children, mut fill, mut outline) in &mut tiles {
		let Ok(menu) = menus.get(item.menu) else { continue };
		let selected = menu.selected == item.index;
		let (bg, fg) = match (swatch.0, selected) {
			(true, true) => (INK, RIVER_PAPER),
			(true, false) => (Color::srgb(0.89, 0.83, 0.715), INK),
			(false, true) => (RIVER_PAPER, INK),
			(false, false) => (Color::srgb(0.16, 0.16, 0.225), RIVER_PAPER),
		};
		fill.set_if_neq(BackgroundColor(bg));
		let edge = if hover.get() && !selected { RIVER_GOLD } else { Color::NONE };
		if outline.color != edge {
			outline.color = edge;
		}
		for child in children.iter() {
			if let Ok(mut color) = labels.get_mut(child) {
				color.set_if_neq(TextColor(fg));
			}
		}
	}
}

#[derive(Component)]
pub(crate) struct Readout(pub Entity, pub Vec<String>);

pub(crate) fn sync_readout(
	menus: Query<&HudMenu, With<HudOverlayMenu>>,
	keys: Query<(&HudMenuItem, &InventoryItemKey)>,
	mut readouts: Query<(&Readout, &mut Text)>,
) {
	for (readout, mut text) in &mut readouts {
		let Ok(menu) = menus.get(readout.0) else { continue };
		let value = keys
			.iter()
			.find(|(item, _)| item.menu == readout.0 && item.index == menu.selected)
			.and_then(|(_, key)| readout.1.get(key.index))
			.map_or("", String::as_str);
		if text.0 != value {
			text.0 = value.to_owned();
		}
	}
}

struct Card {
	key: Option<usize>,
	name: String,
	action: String,
	detail: String,
	image: Option<Handle<Image>>,
	tint: Color,
	info: ItemDetails,
}
#[derive(Component)]
pub(crate) struct Inspector {
	pub(super) menu: Entity,
	cards: Vec<Card>,
	seen: Option<usize>,
	current: Option<(usize, String, ItemDetails)>,
	fonts: HudFonts,
	serif: Handle<Font>,
	tapestry: bool,
}

pub(super) fn picker<E: Copy, C: MenuThumbnailContext>(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	session: &InventoryMenuSession,
	choices: &[GridCatalogChoice<E>],
	equipment: &[EquipmentChoice<E>],
	details: &InventoryDetails,
	thumbs: &mut C,
	can_cycle: bool,
	device: InputPromptDevice,
) -> (Entity, Inspector) {
	let tapestry = session.section == InventorySection::Skills;
	let gallery = session.drawer == InventoryDrawerMode::Gallery;
	let serif = details.serif.clone().unwrap_or_else(|| fonts.semibold.clone());
	let source = session.picker_source.map_or(0, |s| s.ordinal);
	let tools = session.section == InventorySection::Tools;
	let current = equipment
		.iter()
		.enumerate()
		.find(|(i, c)| {
			c.tool_cell.unwrap_or(if tools {
				usize::from(c.tile.rank.unwrap_or(1) - 1) * 2
			} else {
				*i
			}) == source
		})
		.and_then(|(_, c)| {
			Some((c.item_key, c.tile.label.clone(), details.items.get(c.item_key)?.clone()))
		});
	let destination = if tools && can_cycle {
		format!(
			"SLOT {}    /    {} HAND",
			source / 2 + 1,
			if source % 2 == 0 { "LEFT" } else { "RIGHT" }
		)
	} else {
		format!("SLOT {}", if tools { source / 2 + 1 } else { source + 1 })
	};
	let bone = gallery && !tapestry;
	if bone {
		parent.spawn((rect(0., 0., 61., 100.), BackgroundColor(BONE), Pickable::IGNORE));
	}
	let ink = if bone { INK } else { RIVER_PAPER };
	let x = if tapestry { 54. } else { 3.5 };
	text(
		parent,
		if can_cycle {
			let keys = if device == InputPromptDevice::Pad { "LB / RB" } else { "PgUp / PgDn" };
			format!("{keys}      {destination}")
		} else {
			format!("INVENTORY    /    {destination}")
		},
		&fonts.semibold,
		2.3,
		if bone { RUST } else { RIVER_GOLD },
		rect(x, 5., if tapestry { 29. } else { 41. }, 6.),
	);
	if !tapestry {
		text(parent, session.section.label(), &serif, 6.2, ink, rect(x, 12., 39., 12.));
		text(
			parent,
			format!("{} owned", choices.len()),
			&fonts.semibold,
			2.5,
			ink,
			rect(48., 17., 12., 6.),
		);
	}
	let key = if device == InputPromptDevice::Pad { "L3" } else { "G" };
	let switch = if gallery { "Rotary" } else { "Gallery" };
	parent
		.spawn((
			Button::default(),
			InventoryControl(character_ui_menu::InventoryControlAction::ToggleDrawer),
			rect(if tapestry { 84. } else { 46. }, 4., 14., 7.),
			Pickable::default(),
		))
		.with_children(|b| {
			text(b, format!("{key}    {switch}"), &fonts.semibold, 2.3, ink, Node::default());
		});
	let cards = choices
		.iter()
		.map(|choice| {
			let info = choice
				.item_key
				.and_then(|id| details.items.get(id))
				.cloned()
				.unwrap_or_default();
			let (image, _, tint) = catalog_image(choice, thumbs);
			let (action, name) = if tools {
				choice.label.split_once(" · ").unwrap_or(("Equip", &choice.label))
			} else {
				("Equip", choice.label.as_str())
			};
			let action = if let Some(rank) = choice.rank {
				format!("{action}    /    Slot {rank}")
			} else {
				format!("{action}    /    In bag")
			};
			Card {
				key: choice.item_key,
				name: name.to_owned(),
				action,
				detail: choice.detail.clone(),
				image,
				tint,
				info,
			}
		})
		.collect();
	let entity = parent.spawn((rect(0., 0., 100., 100.), Pickable::IGNORE)).id();
	(
		entity,
		Inspector {
			menu: Entity::PLACEHOLDER,
			cards,
			seen: None,
			current,
			fonts: fonts.clone(),
			serif,
			tapestry,
		},
	)
}

pub(crate) fn sync_inspector(
	mut commands: Commands,
	assets: Res<AssetServer>,
	menus: Query<&HudMenu, With<HudOverlayMenu>>,
	mut inspectors: Query<(Entity, &mut Inspector)>,
) {
	for (entity, mut view) in &mut inspectors {
		let Ok(menu) = menus.get(view.menu) else { continue };
		if view.seen == Some(menu.selected) {
			continue;
		}
		view.seen = Some(menu.selected);
		let Some(card) = view.cards.get(menu.selected) else { continue };
		commands.entity(entity).despawn_related::<Children>().with_children(|panel| {
			if view.tapestry {
				paint_map(panel, &assets, &view, card);
			} else {
				paint_item(panel, &assets, &view, card);
			}
		});
	}
}

fn paint_item(
	parent: &mut ChildSpawnerCommands,
	assets: &AssetServer,
	view: &Inspector,
	card: &Card,
) {
	let face = &view.fonts.semibold;
	let name_size = if card.name.chars().count() > 20 { 3.45 } else { 4.9 };
	let art = card
		.info
		.blade
		.map(|label| assets.load(format!("menu/inventory/{label}.png")))
		.or_else(|| card.image.clone());
	parent
		.spawn((
			Node {
				justify_content: JustifyContent::Center,
				align_items: AlignItems::Center,
				..rect(61., 0., 39., 45.)
			},
			Pickable::IGNORE,
		))
		.with_children(|stage| {
			stage.spawn((
				ImageNode {
					image: assets.load("menu/sun.png"),
					color: Color::WHITE.with_alpha(0.32),
					..default()
				},
				Node {
					position_type: PositionType::Absolute,
					width: Val::VMin(62.),
					height: Val::VMin(62.),
					..default()
				},
				Pickable::IGNORE,
			));
			if let Some(image) = art {
				let blade = card.info.blade.is_some();
				stage.spawn((
					ImageNode { image, color: card.tint, ..default() },
					UiTransform {
						rotation: Rot2::degrees(if blade { 43. } else { 0. }),
						..default()
					},
					Node {
						width: Val::VMin(if blade { 15. } else { 42. }),
						height: Val::VMin(42.),
						..default()
					},
					Pickable::IGNORE,
				));
			}
		});
	text(parent, card.action.to_uppercase(), face, 2.1, RIVER_GOLD, rect(65., 44., 33., 5.));
	text(parent, &card.name, &view.serif, name_size, RIVER_PAPER, rect(65., 49., 33., 12.));
	let comparison = view.current.as_ref().filter(|(key, _, _)| Some(*key) != card.key);
	let caption = comparison.map_or_else(
		|| card.detail.clone(),
		|(_, name, _)| {
			let name =
				name.strip_prefix("L  ").or_else(|| name.strip_prefix("R  ")).unwrap_or(name);
			format!("Replaces {name}")
		},
	);
	text(parent, caption, face, 2.1, RIVER_MIST, rect(65., 60., 33., 6.));
	if comparison.is_some_and(|(_, _, item)| {
		card.info
			.stats
			.iter()
			.take(7)
			.any(|(label, value)| item.stats.iter().any(|(key, old)| key == label && value != old))
	}) {
		text(parent, "Current", face, 1.95, RIVER_GOLD, rect(79., 65., 9., 4.));
		text(parent, "New", face, 1.95, RIVER_GOLD, rect(88., 65., 10., 4.));
	}
	for (j, (label, value)) in card.info.stats.iter().take(7).enumerate() {
		let y = 69. + j as f32 * 4.25;
		let old = comparison
			.and_then(|(_, _, i)| i.stats.iter().find(|(key, _)| key == label))
			.map(|(_, v)| v);
		text(parent, label, face, 2.1, RIVER_MIST, rect(65., y, 15., 4.2));
		if let Some(old) = old.filter(|v| *v != value) {
			text(parent, old, face, 2.1, RIVER_MIST, rect(79., y, 9., 4.2));
		}
		text(parent, value, face, 2.15, RIVER_PAPER, rect(88., y, 11., 4.2));
	}
}

fn paint_map(
	parent: &mut ChildSpawnerCommands,
	assets: &AssetServer,
	view: &Inspector,
	card: &Card,
) {
	let Some(map) = card.info.map.as_ref() else {
		paint_item(parent, assets, view, card);
		return;
	};
	let face = &view.fonts.semibold;
	let mut summary = String::from("Timed feed    /    Follow the directional cues");
	parent
		.spawn((
			Node {
				align_items: AlignItems::Center,
				justify_content: JustifyContent::Center,
				..rect(0., 0., 53., 100.)
			},
			Pickable::IGNORE,
		))
		.with_children(|left| {
			let label = if map.projection.is_some() { map.label } else { "rockadder" };
			left.spawn((
				ImageNode::new(assets.load(format!("menu/inventory/{label}.png"))),
				Node { width: Val::VMin(80.), height: Val::VMin(80.), ..default() },
				Pickable::IGNORE,
			))
			.with_children(|disc| {
				disc.spawn((
					ImageNode::new(assets.load(format!("skill-map/{}.png", map.label))),
					rect(44., 44., 12., 12.),
					Pickable::IGNORE,
				));
				if let Some((radius, seals)) = &map.projection {
					summary = format!(
						"{radius:.1} m radius       /       {} seals       /       Hold to project",
						seals.len()
					);
					for point in seals {
						let pos = Vec2::splat(50.) + *point * 37.;
						disc.spawn((
							Node {
								border: UiRect::all(Val::Vh(0.34)),
								border_radius: BorderRadius::MAX,
								..rect(pos.x - 1.85, pos.y - 1.85, 3.7, 3.7)
							},
							BackgroundColor(RIVER_PAPER),
							BorderColor::all(Color::srgb(1., 0.46, 0.13)),
							Outline::new(Val::Vh(0.24), Val::ZERO, INK),
							Pickable::IGNORE,
						));
					}
				}
			});
		});
	text(
		parent,
		&card.name,
		&view.serif,
		if card.name.chars().count() > 19 { 4.7 } else { 5.7 },
		RIVER_PAPER,
		rect(54., 18., 44., 14.),
	);
	text(parent, map.description, face, 2.85, RIVER_PAPER, rect(54., 33., 41., 13.));
	text(parent, summary, face, 2.35, RIVER_GOLD, rect(54., 47., 42., 7.));
	text(parent, card.action.to_uppercase(), face, 2.0, RIVER_MIST, rect(54., 55., 42., 5.));
}
