use super::*;

pub(in crate::inventory) fn titles(
	p: &mut ChildSpawnerCommands,
	style: &Design,
	session: &InventoryMenuSession,
	count: usize,
	capacity: usize,
) {
	if style.details.live {
		for (x, w) in [(0., 27.), (63., 37.)] {
			fill(p, rect(x, 0., w, 100.), INK.with_alpha(0.88));
		}
		fill(p, rect(0., 89., 100., 11.), INK.with_alpha(0.88));
	} else {
		motif(p, style.assets, "mist", rect(28., 78.8, 34., 6.8), Color::BLACK.with_alpha(0.51));
	}
	style.logo(p, false);
	style.navigation(p, None);
	label(
		p,
		spaced(&style.details.species),
		style.face,
		1.95,
		GOLD,
		rect(4.2, 15.7, 24., 4.25),
		Left,
	);
	let name = &style.details.name;
	label(
		p,
		name,
		style.serif,
		if name.chars().count() > 11 { 3.85 } else { 6.35 },
		RIVER_PAPER,
		rect(4.15, 18.6, 23., 11.),
		Left,
	);
	let name = match session.expanded_section {
		Some(InventorySection::Tools) => "Ready order",
		Some(InventorySection::Skills) => "Skill maps",
		Some(InventorySection::Clothing) => "Worn",
		Some(InventorySection::Tanzes) => "Movement",
		Some(InventorySection::Lubikan) => "Accounts",
		None => "Choose a category",
	};
	label(p, name, style.serif, 4.35, RIVER_PAPER, rect(65.6, 14.5, 28., 8.6), Left);
	if session.expanded_section.is_some() {
		label(
			p,
			format!("{count}   /   {capacity}"),
			style.face,
			2.05,
			PALE,
			rect(89., 16., 6.4, 6.),
			Right,
		);
		rule(p, 65.6, 24., 29.9, HAIRLINE);
	}
}

pub(in crate::inventory) fn category(
	p: &mut ChildSpawnerCommands,
	style: &Design,
	section: InventorySection,
	expanded: bool,
	menu: Entity,
	index: usize,
) {
	let mut button = p.spawn((
		Button::default(),
		bevy::picking::hover::Hovered::default(),
		InventoryFolderHeader(section),
		HudMenuItem { menu, index },
		rect(4.2, 33.1 + section.index() as f32 * 9.1, 22.3, 9.1),
	));
	let b = button.id();
	button.with_children(|row| {
		let active = if expanded { GOLD } else { PALE };
		let wash = motif(row, style.assets, "fade", rect(0., 0., 100., 100.), Color::NONE);
		tint(
			row,
			wash,
			b,
			if expanded { Color::srgba(0.13, 0.32, 0.34, 0.92) } else { Color::NONE },
			Color::srgb(0.14, 0.37, 0.39),
		);
		let bar = fill(row, Node { width: Val::VMin(0.45), ..rect(0., 0., 0., 100.) }, Color::NONE);
		tint(row, bar, b, if expanded { GOLD } else { Color::NONE }, GOLD);
		let icon = motif(
			row,
			style.assets,
			&format!("cat{}", section.index()),
			Node { width: Val::VMin(4.4), height: Val::VMin(4.4), ..rect(6., 26., 0., 0.) },
			MINT,
		);
		tint(row, icon, b, if expanded { GOLD } else { MINT }, GOLD);
		let text =
			label(row, section.label(), style.serif, 3.33, active, rect(22., 0., 75., 100.), Left);
		tint(row, text, b, active, GOLD);
		let dot = diamond(row, 89.5, 46., 1.15, Color::NONE);
		tint(row, dot, b, if expanded { GOLD } else { Color::NONE }, GOLD);
		if !expanded {
			rule(row, 3.5, 99., 96., HAIRLINE);
		}
	});
}

/// Each row carries its own stable ordinal even when a paired row has two buttons.
pub(in crate::inventory) fn row(
	p: &mut ChildSpawnerCommands,
	style: &Design,
	index: usize,
	h: f32,
	render: impl FnOnce(&mut ChildSpawnerCommands),
) {
	p.spawn((
		Node {
			width: Val::Percent(100.),
			height: Val::Px(h),
			flex_shrink: 0.,
			column_gap: Val::Percent(3.5),
			padding: UiRect {
				left: Val::Percent(10.8),
				top: Val::VMin(1.35),
				bottom: Val::VMin(1.35),
				..default()
			},
			..default()
		},
		Pickable::IGNORE,
	))
	.with_children(|r| {
		let n = label(
			r,
			format!("{:02}", index + 1),
			style.serif,
			2.65,
			MINT,
			rect(0., 0., 10., 100.),
			Left,
		);
		r.commands().entity(n).insert(InventoryRankBadge((index + 1) as u8));
		rule(r, 0., 99.5, 100., HAIRLINE);
		render(r);
	});
}

pub(in crate::inventory) fn slot<E: Copy>(
	button: &mut EntityCommands,
	style: &Design,
	choice: Option<&EquipmentChoice<E>>,
	ordinal: usize,
	split: bool,
	empty_pair: bool,
	image: Option<Handle<Image>>,
	color: Color,
) {
	let b = button.id();
	button.remove::<(HoverTile, Outline)>();
	button.insert((
		Node {
			min_width: Val::ZERO,
			flex_basis: Val::ZERO,
			flex_grow: 1.,
			height: Val::Percent(100.),
			..default()
		},
		BackgroundColor(Color::NONE),
		BorderColor::all(Color::NONE),
	));
	button.with_children(|r| {
		let bg = motif(r, style.assets, "cut", rect(0., 0., 100., 100.), Color::NONE);
		tint(
			r,
			bg,
			b,
			if split && !empty_pair { Color::srgb(0.13, 0.224, 0.265) } else { Color::NONE },
			CREAM,
		);
		let hand = if ordinal % 2 == 0 { "Left" } else { "Right" };
		let Some(choice) = choice else {
			let line = motif(r, style.assets, "rim", rect(0., 0., 100., 100.), HAIRLINE);
			tint(r, line, b, HAIRLINE, CREAM);
			let caption = if split { format!("+   {hand}") } else { "+   Add".into() };
			let id = label(r, caption, style.face, 2.43, PALE, rect(0., 0., 100., 100.), Center);
			tint(r, id, b, PALE, INK);
			return;
		};
		let info = style.item(choice.item_key);
		let name = info
			.filter(|i| !i.short.is_empty())
			.map_or(choice.tile.label.as_str(), |i| i.short.as_str());
		if split {
			let tag = label(r, spaced(hand), style.face, 1.8, MINT, rect(1., 0., 98., 21.), Center);
			tint(r, tag, b, MINT, CLAY);
			if let Some(art) = info
				.and_then(|v| v.blade)
				.map(|k| style.assets.load(format!("menu/inventory/{k}.png")))
				.or(image)
			{
				blade_art(r, art, rect(0., 18., 100., 59.), 33.);
			}
			let title = label(
				r,
				name,
				style.serif,
				if name.len() > 10 { 2.35 } else { 2.75 },
				RIVER_PAPER,
				rect(2., 76., 96., 23.),
				Center,
			);
			tint(r, title, b, RIVER_PAPER, INK);
		} else {
			if let Some(image) = image {
				r.spawn((
					Node {
						align_items: AlignItems::Center,
						justify_content: JustifyContent::Center,
						..rect(1., 0., 35., 100.)
					},
					Pickable::IGNORE,
				))
				.with_children(|box_| {
					picture(
						box_,
						image,
						Node { height: Val::Percent(92.), aspect_ratio: Some(1.), ..default() },
						color,
						0.,
					);
				});
			}
			let kind = match info {
				Some(i) if style.section == InventorySection::Tanzes => {
					i.stats.iter().find(|(k, _)| k == "Input").map_or(i.kind, |(_, v)| v.as_str())
				}
				_ => info.map_or("", |i| i.kind),
			};
			let tag =
				label(r, spaced(kind), style.face, 1.82, MINT, rect(38., 10., 60., 37.), Left);
			tint(r, tag, b, MINT, CLAY);
			let title = label(
				r,
				name,
				style.serif,
				if name.chars().count() > 15 { 2.37 } else { 3.12 },
				RIVER_PAPER,
				if kind.is_empty() { rect(38., 0., 61., 100.) } else { rect(38., 36., 61., 53.) },
				Left,
			);
			tint(r, title, b, RIVER_PAPER, INK);
		}
	});
}

#[derive(Component)]
pub(crate) struct Readout {
	menu: Entity,
	stats: Vec<Vec<(String, String)>>,
	labels: Vec<(Entity, Entity)>,
	last: Option<usize>,
}
pub(in crate::inventory) fn readout(p: &mut ChildSpawnerCommands, style: &Design, menu: Entity) {
	let mut labels = Vec::new();
	for (x, w, align) in [(65.6, 10., Left), (75., 11.8, Center), (85.5, 10., Right)] {
		labels.push((
			label(p, "", style.face, 1.74, MINT, rect(x, 81.25, w, 3.8), align),
			label(p, "", style.face, 3.05, RIVER_PAPER, rect(x, 84., w, 5.), align),
		));
	}
	let stats = style
		.details
		.items
		.iter()
		.map(|i| {
			i.stats
				.iter()
				.take(3)
				.map(|(k, v)| {
					let key = match k.as_str() {
						"Contact radius" => "Radius",
						"Penetration" => "Pierce",
						_ => k,
					};
					(spaced(key), v.clone())
				})
				.collect()
		})
		.collect();
	p.spawn(Readout { menu, labels, stats, last: None });
}
pub(crate) fn sync_readout(
	menus: Query<&HudMenu, With<HudOverlayMenu>>,
	keys: Query<(&HudMenuItem, &InventoryItemKey)>,
	mut bars: Query<&mut Readout>,
	mut texts: Query<&mut Text>,
) {
	for mut bar in &mut bars {
		let Ok(menu) = menus.get(bar.menu) else { continue };
		if bar.last == Some(menu.selected) {
			continue;
		}
		bar.last = Some(menu.selected);
		let stats = keys
			.iter()
			.find(|(i, _)| i.menu == bar.menu && i.index == menu.selected)
			.and_then(|(_, k)| bar.stats.get(k.index));
		for (index, &(caption, value)) in bar.labels.iter().enumerate() {
			let pair = stats.and_then(|s| s.get(index));
			if let Ok(mut t) = texts.get_mut(caption) {
				t.0 = pair.map_or(String::new(), |s| s.0.clone());
			}
			if let Ok(mut t) = texts.get_mut(value) {
				t.0 = pair.map_or(String::new(), |s| s.1.clone());
			}
		}
	}
}
