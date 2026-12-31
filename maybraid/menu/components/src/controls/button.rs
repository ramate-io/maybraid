//! Transparent text button used by steppers and compact controls.

use bevy::prelude::*;
use bevy::text::Justify;
use bevy::ui_widgets::Button;

use crate::theme::{PANEL_HEADER_FONT_SIZE, PANEL_VALUE_FONT_SIZE, RIVER_PAPER};

use super::focus::spawn_focus_tag;
use super::section::CursorRow;
use super::text::{spawn_header_line, spawn_hud_text};
use super::tile::HoverTile;
use super::HudFonts;

/// Pickable label with no chip background. `extra` is typically `MenuButton<E>`.
pub fn spawn_text_button(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	label: &str,
	extra: impl Bundle,
) {
	parent
		.spawn((
			Button,
			bevy::picking::hover::Hovered::default(),
			HoverTile { equipped: false, preserve_fill: false, face: RIVER_PAPER },
			extra,
			Node {
				min_width: Val::Px(36.0),
				min_height: Val::Px(34.0),
				border_radius: BorderRadius::all(Val::Px(4.0)),
				padding: UiRect::axes(Val::Px(4.0), Val::Px(2.0)),
				justify_content: JustifyContent::Center,
				align_items: AlignItems::Center,
				border: UiRect::all(Val::Px(2.0)),
				..default()
			},
			BorderColor::all(Color::NONE),
			BackgroundColor(Color::NONE),
			Outline::new(Val::Px(2.0), Val::Px(2.0), Color::NONE),
		))
		.with_children(|button| {
			button.spawn((
				super::tile::TileWrap,
				Text::new(label),
				fonts.item(PANEL_VALUE_FONT_SIZE),
				TextColor(RIVER_PAPER),
				TextLayout::new(Justify::Center, bevy::text::LineBreak::NoWrap),
				Pickable::IGNORE,
			));
		});
}

/// Full-width HUD action row (same header type as section headers).
pub fn spawn_hud_action(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	label: &'static str,
	justify: JustifyContent,
	extra: impl Bundle,
) {
	parent
		.spawn((
			Button,
			bevy::picking::hover::Hovered::default(),
			CursorRow,
			extra,
			Node {
				width: Val::Percent(100.0),
				padding: UiRect::axes(Val::Px(0.0), Val::Px(4.0)),
				flex_direction: FlexDirection::Row,
				justify_content: justify,
				align_items: AlignItems::Center,
				..default()
			},
			BackgroundColor(Color::NONE),
		))
		.with_children(|row| {
			spawn_focus_tag(row, RIVER_PAPER, false, |tag| {
				spawn_header_line(tag, fonts, label, None, PANEL_HEADER_FONT_SIZE, RIVER_PAPER);
			});
		});
}

/// Screen-chrome action (bottom-right Save Character). Same face as spin-reveal
/// Next, without the caption.
pub fn spawn_corner_action(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	label: &str,
	extra: impl Bundle,
) {
	parent
		.spawn((
			Button,
			bevy::picking::hover::Hovered::default(),
			CursorRow,
			extra,
			Node {
				flex_direction: FlexDirection::Row,
				justify_content: JustifyContent::FlexStart,
				align_items: AlignItems::Center,
				padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
				border_radius: BorderRadius::all(px(5.0)),
				border: UiRect::all(px(1.0)),
				..default()
			},
			BackgroundColor(crate::theme::RIVER_INK),
			BorderColor::all(crate::theme::RIVER_RULE),
		))
		.with_children(|row| {
			spawn_focus_tag(row, RIVER_PAPER, false, |tag| {
				spawn_hud_text(tag, fonts.item(30.0), label, RIVER_PAPER, Justify::Left);
			});
		});
}
