//! Overlay-opening section header.

use bevy::prelude::*;
use bevy::ui_widgets::Button;

use crate::theme::{PANEL_VALUE_FONT_SIZE, RIVER_PAPER};

use super::focus::{first_focus_tag, paint_focus_tag, FocusTag};
use super::hud_menu::{HudMenu, HudMenuItem};
use super::text::spawn_header_line;
use super::HudFonts;

/// Marker on a header that opens an overlay select.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct OverlayHeader;

/// Label key for [`ActiveOverlayKey`] matching.
#[derive(Component, Debug, Clone, Copy)]
pub struct OverlayHeaderKey(pub &'static str);

/// Currently open overlay key; empty means the panel is idle.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ActiveOverlayKey(pub Option<&'static str>);

/// Pickable header. `extra` is typically `OpenSelectKey`.
///
/// [`sync_hud_focus_tags`] highlights the full row when the row is
/// hovered, focused, or its overlay is open.
pub fn spawn_section_header(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	label: &'static str,
	value: Option<&str>,
	justify: JustifyContent,
	color: Color,
	extra: impl Bundle,
) {
	parent
		.spawn((
			Button,
			bevy::picking::hover::Hovered::default(),
			OverlayHeader,
			OverlayHeaderKey(label),
			CursorRow,
			extra,
			Node {
				width: Val::Percent(100.0),
				border: UiRect::bottom(px(1)),
				flex_direction: FlexDirection::Row,
				justify_content: justify,
				align_items: AlignItems::Center,
				..default()
			},
			BorderColor::all(crate::theme::RIVER_MIST.with_alpha(0.18)),
			BackgroundColor(Color::NONE),
		))
		.with_children(|row| {
			row.spawn((
				FocusTag::new(color),
				FocusTag::row(),
				FocusTag::rule(false, false),
				BackgroundColor(Color::NONE),
				Pickable::IGNORE,
			))
			.with_children(|tag| {
				spawn_header_line(tag, fonts, label, value, PANEL_VALUE_FONT_SIZE, color);
				tag.spawn((Text::new("›"), fonts.item(22.), TextColor(color), Pickable::IGNORE));
			});
		});
}

/// Marker on HUD rows that highlight a [`FocusTag`] while live.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct CursorRow;

/// Highlight the tag while a cursor row is hovered, focused, or its overlay is open.
pub fn sync_hud_focus_tags(
	active: Res<ActiveOverlayKey>,
	rows: Query<
		(
			&Children,
			Option<&HudMenuItem>,
			Option<&OverlayHeaderKey>,
			Option<&bevy::picking::hover::Hovered>,
			Has<bevy::ui::Pressed>,
		),
		Or<(With<CursorRow>, With<OverlayHeader>)>,
	>,
	menus: Query<&HudMenu>,
	tags: Query<(), With<FocusTag>>,
	tag_idle: Query<&FocusTag>,
	children: Query<&Children>,
	mut backgrounds: Query<(&mut BackgroundColor, &mut BorderColor), With<FocusTag>>,
	mut colors: Query<&mut TextColor>,
) {
	for (row_children, item, key, hovered, pressed) in &rows {
		let focused = item
			.is_some_and(|item| menus.get(item.menu).is_ok_and(|menu| menu.selected == item.index));
		let overlay = key.is_some_and(|key| active.0 == Some(key.0));
		// Navigable rows already follow a moving pointer via HudMenu.
		// A parked pointer over another row must not paint a second selection.
		let hovered = pressed || (item.is_none() && hovered.is_some_and(|hovered| hovered.get()));
		let show = focused || overlay || hovered;
		let Some(tag) = first_focus_tag(row_children, &tags) else {
			continue;
		};
		let idle = tag_idle.get(tag).map(|tag| tag.idle).unwrap_or(RIVER_PAPER);
		paint_focus_tag(tag, show, false, idle, &children, &mut backgrounds, &mut colors);
	}
}
