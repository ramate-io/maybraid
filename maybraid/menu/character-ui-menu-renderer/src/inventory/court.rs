//! Character loadout, collection inspector and skill-map tapestry. Positions use
//! percentages of the viewport, while square art and type use its short edge.
use super::*;
use bevy::text::Justify::{Center, Left, Right};
mod paint;
pub(crate) use paint::sync_ink;
use paint::*;
mod rack;
pub(crate) use rack::sync_readout;
pub(super) use rack::{category, readout, row, slot, titles};

pub(super) const INK: Color = Color::srgb(0.06, 0.15, 0.17);
pub(super) const DUSK: Color = Color::srgb(0.09, 0.105, 0.17);
const BONE: Color = Color::srgb(0.95, 0.9, 0.79);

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
	pub kind: &'static str,
	pub short: String,
	pub measures: Option<[f32; 3]>,
	pub blade: Option<&'static str>,
	pub map: Option<MapDetails>,
}

#[derive(Clone)]
pub struct MapDetails {
	pub label: &'static str,
	pub title: &'static str,
	pub description: &'static str,
	pub projection: Option<(f32, Vec<Vec2>)>,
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

pub(super) fn metrics(
	mut m: InventoryItemMetrics,
	section: InventorySection,
	details: &InventoryDetails,
) -> InventoryItemMetrics {
	if details.height <= 0. {
		return m;
	}
	let map = section == InventorySection::Skills;
	let h = details.height;
	m.gallery_columns = 4;
	m.gallery_visible_rows = if map { 1 } else { 2 };
	m.gallery_row_height = if map { 0.177 } else { 0.26 } * h;
	m.gallery_row_gap = 0.016 * h;
	m.gallery_drawer_height = m.gallery_viewport_height();
	m.gallery_art_size = if map { 0.076 } else { 0.162 } * h;
	m.gallery_label_px = 0.026 * h;
	m
}
pub(super) fn drawer(
	m: InventoryItemMetrics,
	mode: InventoryDrawerMode,
	visible: bool,
	map: bool,
) -> Node {
	let (x, y, w) = match (map, mode) {
		(true, InventoryDrawerMode::Gallery) => (55.55, 63.9, 38.6),
		(true, _) => (53., 60., 45.),
		(false, InventoryDrawerMode::Gallery) => (4., 26., 53.),
		(false, _) => (4., 37., 53.),
	};
	Node {
		position_type: PositionType::Absolute,
		left: Val::Percent(x),
		top: Val::Percent(y),
		width: Val::Percent(w),
		padding: UiRect::ZERO,
		..m.drawer_node(mode, visible)
	}
}

#[derive(Component, Clone, Copy)]
pub(crate) enum Shortcut {
	Loadout,
	Browse(InventorySection, Option<InventoryItemKey>),
	OtherHand,
}

pub(super) struct Design<'a> {
	pub assets: &'a AssetServer,
	pub section: InventorySection,
	pub first: [Option<InventoryItemKey>; InventorySection::ALL.len()],
	pub details: &'a InventoryDetails,
	pub face: &'a Handle<Font>,
	pub serif: &'a Handle<Font>,
}
impl Design<'_> {
	fn item(&self, key: usize) -> Option<&ItemDetails> {
		if self.section == InventorySection::Lubikan {
			return None;
		}
		self.details.items.get(key)
	}

	fn logo(&self, p: &mut ChildSpawnerCommands, bone: bool) {
		square(
			p,
			self.assets.load(menu_components::theme::COURT_MARK),
			(5.4, 6.1),
			5.65,
			if bone { CLAY } else { GOLD },
		);
		label(
			p,
			"Inventory",
			self.serif,
			3.6,
			if bone { CLAY } else { RIVER_PAPER },
			rect(8.15, 1.8, 19., 8.6),
			Left,
		);
	}
	fn navigation(&self, p: &mut ChildSpawnerCommands, active: Option<InventorySection>) {
		let middle = active
			.filter(|s| *s != InventorySection::Skills)
			.unwrap_or(InventorySection::Tools);
		for (i, (x, w, caption)) in
			[(75.7, 7., "Loadout"), (83., 6.6, middle.label()), (90., 7.5, "Skill maps")]
				.into_iter()
				.enumerate()
		{
			let on = i
				== match active {
					None => 0,
					Some(InventorySection::Skills) => 2,
					_ => 1,
				};
			let color = if on { GOLD } else { PALE };
			if on {
				diamond(p, x + 0.26, 5.35, 0.8, GOLD);
			}
			label(p, caption, self.face, 2.45, color, rect(x + 1.1, 2.7, w, 6.), Left);
			if !on {
				let section = if i == 1 { middle } else { InventorySection::Skills };
				let action = if i == 0 {
					Shortcut::Loadout
				} else {
					Shortcut::Browse(section, self.first[section.index()])
				};
				p.spawn((Button, rect(x, 2.7, w, 6.), ZIndex(1), action));
			}
		}
	}
}
pub(super) fn footer(
	p: &mut ChildSpawnerCommands,
	style: &Design,
	session: &InventoryMenuSession,
	device: InputPromptDevice,
	cycle: bool,
) {
	let pad = device == InputPromptDevice::Pad;
	let picker = session.picker_source.is_some();
	let bone = picker
		&& session.section != InventorySection::Skills
		&& session.drawer == InventoryDrawerMode::Gallery;
	let color = if bone { INK } else { RIVER_PAPER };
	rule(p, 3.9, 89.55, 92.2, HAIRLINE);
	if bone {
		rule(p, 3.9, 89.55, 57., CLAY.with_alpha(0.22));
	}
	let mut chip = |x: f32, key: &str, value: &str, light: bool, round: bool| {
		let mut row = p.spawn((
			Node {
				align_items: AlignItems::Center,
				column_gap: Val::VMin(1.05),
				..rect(
					x,
					90.,
					if x > 89. {
						9.
					} else if x > 80. {
						7.
					} else if x > 60. {
						9.
					} else {
						16.
					},
					9.5,
				)
			},
			Pickable::IGNORE,
		));
		if value == "Drop" {
			row.insert(menu_components::InventoryDropPromptChip);
		}
		if value == "Back" {
			row.insert((Button::default(), CloseOverlaySelect, Pickable::default()));
		}
		if value == "Rotary" || value == "Gallery" {
			row.insert((
				Button::default(),
				InventoryControl(character_ui_menu::InventoryControlAction::ToggleDrawer),
				Pickable::default(),
			));
		}
		row.with_children(|r| {
			let fg = if light { color } else { RIVER_PAPER };
			let solid = round || (light && bone);
			let key_fg = if solid {
				if light && bone {
					CREAM
				} else {
					INK
				}
			} else {
				fg
			};
			r.spawn((
				Node {
					min_width: Val::VMin(3.45),
					height: Val::VMin(3.45),
					justify_content: JustifyContent::Center,
					align_items: AlignItems::Center,
					border_radius: BorderRadius::all(Val::VMin(if round { 2. } else { 0.55 })),
					border: UiRect::all(Val::Px(1.)),
					padding: UiRect::horizontal(Val::VMin(0.6)),
					..default()
				},
				BorderColor::all(fg.with_alpha(0.8)),
				BackgroundColor(if solid { fg } else { Color::NONE }),
				Pickable::IGNORE,
			))
			.with_children(|k| {
				k.spawn((
					Text::new(key),
					TextFont {
						font: style.face.clone().into(),
						font_size: FontSize::VMin(1.94),
						..default()
					},
					TextColor(key_fg),
					Pickable::IGNORE,
				));
			});
			r.spawn((
				Text::new(value),
				TextFont {
					font: style.face.clone().into(),
					font_size: FontSize::VMin(2.46),
					..default()
				},
				TextColor(fg),
				Pickable::IGNORE,
			));
		});
	};

	if !picker || cycle {
		chip(
			3.9,
			if pad { "LB / RB" } else { "PgUp / PgDn" },
			if !picker {
				"Category"
			} else if session.section == InventorySection::Tools {
				"Hand"
			} else {
				"Destination"
			},
			true,
			false,
		);
	}
	if picker {
		chip(
			if cycle { 21. } else { 3.9 },
			if pad { "L3" } else { "G" },
			if session.drawer == InventoryDrawerMode::Gallery { "Rotary" } else { "Gallery" },
			true,
			false,
		);
	} else {
		chip(20., if pad { "D-pad" } else { "Arrows" }, "Browse", true, false);
	}
	chip(65., if pad { "X" } else { "E" }, "Drop", false, pad);
	chip(73.4, "Y", "Unequip", false, pad);
	chip(83., if pad { "B" } else { "Esc" }, "Back", false, pad);
	chip(90., if pad { "A" } else { "Enter" }, if picker { "Equip" } else { "Select" }, false, pad);
}

fn blade_art(p: &mut ChildSpawnerCommands, art: Handle<Image>, mut node: Node, angle: f32) {
	node.align_items = AlignItems::Center;
	node.justify_content = JustifyContent::Center;
	p.spawn((node, Pickable::IGNORE)).with_children(|slot| {
		for shadow in [true, false] {
			let art_id = picture(
				slot,
				art.clone(),
				Node {
					height: Val::Percent(100.),
					aspect_ratio: Some(0.357),
					flex_shrink: 0.,
					position_type: PositionType::Absolute,
					..default()
				},
				if shadow { Color::BLACK.with_alpha(0.14) } else { Color::WHITE },
				angle,
			);
			if shadow {
				slot.commands().entity(art_id).insert(UiTransform {
					rotation: Rot2::degrees(angle),
					translation: Val2::px(3., 5.),
					..default()
				});
			}
		}
	});
}

fn map_color(key: &str) -> Color {
	match key {
		"fireball" => Color::srgb(0.34, 0.19, 0.18),
		"cosimo" => Color::srgb(0.245, 0.164, 0.315),
		"dumbwave" => Color::srgb(0.1, 0.21, 0.31),
		_ => Color::srgb(0.085, 0.27, 0.34),
	}
}

pub(super) fn gallery_card<E: Copy + Send + Sync + 'static>(
	p: &mut ChildSpawnerCommands,
	style: &Design,
	choice: &GridCatalogChoice<E>,
	base: impl Bundle,
	key: Option<InventoryItemKey>,
	image: Option<Handle<Image>>,
	color: Color,
	m: InventoryItemMetrics,
	equipment: &[EquipmentChoice<E>],
) {
	let mut tile = p.spawn((
		Button::default(),
		bevy::picking::hover::Hovered::default(),
		base,
		Node {
			width: Val::Percent(100.),
			height: Val::Px(m.gallery_row_height),
			min_width: Val::ZERO,
			overflow: Overflow::clip(),
			..default()
		},
	));
	if let Some(k) = key {
		tile.insert(k);
	}
	if let Some(e) = choice.event {
		tile.insert(MenuButton(e));
	}
	let b = tile.id();
	let info = choice.item_key.and_then(|i| style.item(i));
	let map = info.and_then(|i| i.map.as_ref());
	let rank = current_equipped_rank(choice);
	tile.with_children(|tile| {
		let h = if map.is_some() { 60. } else { 100. };
		let node = rect(0., 0., 100., h);
		let normal = map.map_or(Color::srgb(0.915, 0.855, 0.75), |s| map_color(s.label));
		let bg = motif(tile, style.assets, "cut", node.clone(), normal);
		tint(
			tile,
			bg,
			b,
			normal,
			if map.is_some() { normal.lighter(0.04) } else { Color::srgb(0.08, 0.225, 0.23) },
		);
		let rim = motif(tile, style.assets, "rim", node, Color::NONE);
		tint(tile, rim, b, Color::NONE, if map.is_some() { GOLD } else { MINT.with_alpha(0.44) });
		if let Some(rank) = rank {
			let target = equipment
				.iter()
				.find(|e| Some(e.item_key) == choice.item_key)
				.and_then(|e| e.tool_cell);
			let side = target.map_or("", |s| if s % 2 == 0 { " L" } else { " R" });
			let id = label(
				tile,
				format!("{rank}{side}"),
				style.face,
				1.98,
				CLAY,
				if map.is_some() { rect(68., 2., 25., 17.) } else { rect(7., 5., 27., 13.) },
				if map.is_some() { Right } else { Left },
			);
			tile.commands().entity(id).insert(InventoryRankBadge(rank));
			tint(tile, id, b, if map.is_some() { CREAM } else { CLAY }, GOLD);
		}
		if let Some(map) = map {
			square(
				tile,
				style.assets.load(format!("skill-map/{}.png", map.label)),
				(50., 30.),
				7.65,
				Color::WHITE,
			);
			let t = label(
				tile,
				map.title,
				style.face,
				if map.title.len() > 10 { 1.82 } else { 2.38 },
				PALE,
				rect(0., 62., 100., 27.),
				Center,
			);
			tint(tile, t, b, PALE, GOLD);
		} else {
			if let Some(k) = info.and_then(|i| i.blade) {
				blade_art(
					tile,
					style.assets.load(format!("menu/inventory/{k}.png")),
					rect(0., 5., 100., 71.),
					29.,
				);
			} else if let Some(image) = image {
				square(tile, image, (50., 40.), 16., color);
			}
			let name = info
				.filter(|i| !i.short.is_empty())
				.map_or(choice.label.as_str(), |i| i.short.as_str());
			let id = label(
				tile,
				name,
				style.face,
				if name.len() > 16 { 2.21 } else { 2.75 },
				INK,
				rect(3., 73., 94., 26.),
				Center,
			);
			tint(tile, id, b, INK, CREAM);
			let marker = diamond(tile, 47., 97.2, 1.55, Color::NONE);
			tint(tile, marker, b, Color::NONE, GOLD);
		}
	});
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
	style: &Design,
	thumbs: &mut C,
	can_cycle: bool,
	_device: InputPromptDevice,
) -> (Entity, Inspector) {
	let details = style.details;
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
			Some((c.item_key, c.tile.label.clone(), style.item(c.item_key)?.clone()))
		});
	let bone = gallery && !tapestry;
	if tapestry {
		motif(
			parent,
			style.assets,
			"mist",
			rect(-46., -43., 145., 186.),
			Color::srgb(0.265, 0.208, 0.263),
		);
		square(
			parent,
			style.assets.load("menu/sun.png"),
			(27.5, 50.),
			169.,
			Color::WHITE.with_alpha(0.042),
		);
		label(
			parent,
			format!("CHOOSE  FOR  SLOT  {:02}", source + 1),
			style.face,
			1.95,
			MINT,
			rect(55.55, 57.5, 31., 5.),
			Left,
		);
	} else {
		fill(parent, rect(0., 0., 100., 100.), Color::srgb(0.065, 0.168, 0.20));
		square(
			parent,
			style.assets.load("menu/sun.png"),
			(80.5, 27.),
			91.,
			Color::WHITE.with_alpha(0.08),
		);
		if bone {
			fill(parent, rect(0., 0., 61., 100.), BONE);
			motif(
				parent,
				style.assets,
				"fade",
				rect(0., 0., 61., 100.),
				Color::srgb(1., 0.968, 0.865).with_alpha(0.27),
			);
			fill(parent, rect(60.65, 0., 0.35, 100.), Color::srgb(0.76, 0.53, 0.29));
		}
		let ink = if bone { INK } else { CREAM };
		let sub = if bone { CLAY } else { MINT };
		label(
			parent,
			format!(
				"Slot {}{}",
				if tools { source / 2 + 1 } else { source + 1 },
				if tools && can_cycle { "    /" } else { "" }
			),
			style.face,
			2.5,
			sub,
			rect(28., 2.8, 6., 6.5),
			Left,
		);
		if tools && can_cycle {
			for (side, hand) in ["Left hand", "Right hand"].iter().enumerate() {
				let x = 34. + side as f32 * 6.65;
				let current = source % 2 == side;
				label(
					parent,
					*hand,
					style.face,
					2.45,
					if current { ink } else { sub },
					rect(x, 2.8, 6.6, 6.5),
					Left,
				);
				if !current {
					parent.spawn((Button, rect(x, 2.8, 6.6, 6.5), Shortcut::OtherHand));
				}
				if current {
					rule(parent, x, 7.6, if side == 0 { 5.1 } else { 5.9 }, ink);
				}
			}
		}
		label(parent, session.section.label(), &serif, 6.55, ink, rect(4., 11.9, 39., 12.4), Left);
		label(
			parent,
			format!("{}   O W N E D", choices.len()),
			style.face,
			2.1,
			ink,
			rect(41., 15., 15.5, 7.),
			Right,
		);
	}
	style.logo(parent, bone);
	style.navigation(parent, Some(session.section));
	let cards = choices
		.iter()
		.map(|choice| {
			let info = choice.item_key.and_then(|id| style.item(id)).cloned().unwrap_or_default();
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

fn paint_item(p: &mut ChildSpawnerCommands, assets: &AssetServer, view: &Inspector, card: &Card) {
	let face = &view.fonts.semibold;
	if let Some(k) = card.info.blade {
		blade_art(p, assets.load(format!("menu/inventory/{k}.png")), rect(61., 12., 39., 40.), 47.);
	} else if let Some(image) = card.image.clone() {
		square(p, image, (80., 31.), 40., card.tint);
	}
	let name = if card.info.short.is_empty() { &card.name } else { &card.info.short };
	let action = card.action.strip_prefix("Equip    /    ").unwrap_or(&card.action);
	let action = if !card.info.short.is_empty() && card.info.short != card.name {
		format!("{action}    /    {}", card.name)
	} else {
		action.to_owned()
	};
	label(
		p,
		action.to_uppercase(),
		face,
		if action.len() > 40 { 1.72 } else { 2.12 },
		GOLD,
		rect(64.8, 50.25, 32., 4.6),
		Left,
	);
	label(
		p,
		name,
		&view.serif,
		if name.len() > 16 { 4.28 } else { 6.1 },
		RIVER_PAPER,
		rect(64.65, 53., 33., 10.3),
		Left,
	);
	let against = view.current.as_ref().filter(|(id, _, _)| Some(*id) != card.key);
	let both = against.and_then(|(_, _, item)| Some((item.measures?, card.info.measures?)));
	let caption = if let Some((_, old, item)) = against {
		let name = if item.short.is_empty() { old } else { &item.short };
		format!("{}  {}", if both.is_some() { "AGAINST" } else { "REPLACES" }, name.to_uppercase())
	} else if !card.info.short.is_empty() && card.info.short != card.name {
		card.info.kind.to_uppercase()
	} else {
		card.detail.clone()
	};
	let stats = &card.info.stats;
	let previous = |key: &str| {
		against.and_then(|(_, _, old)| old.stats.iter().find(|(k, _)| k == key).map(|(_, v)| v))
	};
	let compare =
		both.is_none() && stats.iter().any(|(key, v)| previous(key).is_some_and(|old| old != v));
	label(p, caption, face, 2., MINT, rect(64.8, 62.5, if compare { 14. } else { 25. }, 5.5), Left);
	if both.is_some() {
		label(p, "C H A N G E", face, 1.78, MINT, rect(89., 63., 7., 5.), Right);
	} else if compare {
		label(p, "CURRENT", face, 1.78, MINT, rect(79., 63., 7., 5.), Right);
		label(p, "NEW", face, 1.78, GOLD, rect(89., 63., 7., 5.), Right);
	}
	let step = (21.7 / stats.len().max(1) as f32).min(5.64);
	for (j, (k, v)) in stats.iter().enumerate() {
		let y = 67.5 + step * j as f32;
		let size = if step < 4. { 2.05 } else { 2.55 };
		label(p, k, face, size, RIVER_PAPER, rect(64.8, y, 12., step), Left);
		if let Some((old, new)) = both.filter(|_| j < 3) {
			let d = new[j] - old[j];
			let good = if j == 1 { d < 0. } else { d > 0. };
			let delta = if d.abs() < 0.001 {
				"—".to_owned()
			} else if j == 2 {
				format!("{d:+.1}")
			} else {
				format!("{d:+.2}")
			};
			label(p, v, face, size, RIVER_PAPER, rect(78., y, 11.5, step), Right);
			label(
				p,
				delta,
				face,
				size,
				if d.abs() < 0.001 {
					MINT
				} else if good {
					Color::srgb(0.43, 0.9, 0.81)
				} else {
					GOLD
				},
				rect(89.7, y, 6.3, step),
				Right,
			);
		} else {
			if let Some(old) = previous(k).filter(|old| *old != v) {
				label(
					p,
					old,
					face,
					if old.len() > 13 { 1.75 } else { size },
					MINT,
					rect(76., y, 10., step),
					Right,
				);
				label(
					p,
					v,
					face,
					if v.len() > 13 { 1.75 } else { size },
					RIVER_PAPER,
					rect(86.5, y, 9.5, step),
					Right,
				);
			} else {
				label(p, v, face, size, RIVER_PAPER, rect(78., y, 18., step), Right);
			}
		}
		rule(p, 64.8, y + step, 31.2, HAIRLINE);
	}
}

fn paint_map(p: &mut ChildSpawnerCommands, assets: &AssetServer, view: &Inspector, card: &Card) {
	let Some(map) = &card.info.map else { return };
	let face = &view.fonts.semibold;
	let family = if map.projection.is_some() { map.label } else { "rockadder" };
	p.spawn((
		Node {
			align_items: AlignItems::Center,
			justify_content: JustifyContent::Center,
			..rect(0., 0., 55.6, 100.)
		},
		Pickable::IGNORE,
	))
	.with_children(|left| {
		left.spawn((
			ImageNode::new(assets.load(format!("menu/inventory/{family}.png"))),
			Node { width: Val::VMin(76.), height: Val::VMin(76.), flex_shrink: 0., ..default() },
			Pickable::IGNORE,
		))
		.with_children(|disc| {
			picture(
				disc,
				assets.load(format!("skill-map/{}.png", map.label)),
				rect(43., 43., 14., 14.),
				Color::WHITE,
				0.,
			);
			if let Some((_, marks)) = &map.projection {
				for mark in marks {
					let pos = Vec2::splat(50.) + *mark * 37.;
					disc.spawn((
						Node {
							border: UiRect::all(Val::VMin(0.24)),
							border_radius: BorderRadius::MAX,
							align_items: AlignItems::Center,
							justify_content: JustifyContent::Center,
							..rect(pos.x - 2., pos.y - 2., 4., 4.)
						},
						BackgroundColor(INK),
						BorderColor::all(CREAM),
						Outline::new(Val::VMin(0.21), Val::ZERO, INK),
						Pickable::IGNORE,
					))
					.with_children(|seal| {
						seal.spawn((
							Node {
								width: Val::Percent(65.),
								height: Val::Percent(65.),
								border: UiRect::all(Val::VMin(0.36)),
								..default()
							},
							BackgroundColor(Color::WHITE),
							BorderColor::all(Color::srgb(1., 0.47, 0.12)),
							UiTransform { rotation: Rot2::degrees(45.), ..default() },
							Pickable::IGNORE,
						));
					});
				}
			}
		});
	});
	let state = card.action.strip_prefix("Equip    /    ").unwrap_or(&card.action);
	label(
		p,
		format!("{}    /    {}", card.name.to_uppercase(), state.to_uppercase()),
		face,
		2.04,
		GOLD,
		rect(55.55, 16.2, 41., 5.2),
		Left,
	);
	label(
		p,
		map.title,
		&view.serif,
		if map.title.len() > 10 { 6.4 } else { 7.98 },
		RIVER_PAPER,
		rect(55.35, 19., 43.5, 13.6),
		Left,
	);
	label(p, map.description, face, 3., CREAM, rect(55.55, 31.1, 35.4, 11.), Left);
	rule(p, 55.55, 43.4, 38.6, HAIRLINE);
	rule(p, 55.55, 55., 38.6, HAIRLINE);
	if let Some((radius, marks)) = &map.projection {
		for (x, title, value) in [
			(55.55, "Radius", format!("{radius:.1} m")),
			(71.4, "Seals", marks.len().to_string()),
			(85.5, "Projection", "Hold RB".into()),
		] {
			label(p, spaced(title), face, 1.71, MINT, rect(x, 45., 13., 4.), Left);
			label(p, value, face, 3.18, RIVER_PAPER, rect(x, 48., 13., 5.), Left);
		}
	} else {
		label(
			p,
			"Timed feed    /    Follow the directional cues",
			face,
			2.85,
			CREAM,
			rect(55.55, 43.4, 38., 11.6),
			Left,
		);
	}
	label(
		p,
		format!("{:02}   /   {:02}", view.seen.unwrap_or_default() + 1, view.cards.len()),
		face,
		2.,
		MINT,
		rect(85., 57.5, 9.2, 5.),
		Right,
	);
}
