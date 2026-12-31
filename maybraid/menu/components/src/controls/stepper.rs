//! `< value >` / `− n +` control strip.

use bevy::prelude::*;
use bevy::text::Justify;

use crate::theme::{PANEL_STEPPER_PAD_Y, PANEL_VALUE_FONT_SIZE, RIVER_PAPER};

use super::button::spawn_text_button;
use super::text::spawn_hud_text;
use super::HudFonts;

/// Compact horizontal stepper. `minus` / `plus` are stamped onto the arrows.
pub fn spawn_stepper(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	minus_label: &str,
	plus_label: &str,
	value: &str,
	minus: impl Bundle,
	plus: impl Bundle,
) {
	parent
		.spawn((
			Node {
				flex_direction: FlexDirection::Row,
				width: Val::Px(214.0),
				justify_content: JustifyContent::SpaceBetween,
				align_items: AlignItems::Center,
				padding: UiRect::axes(px(3), Val::Px(PANEL_STEPPER_PAD_Y)),
				border_radius: BorderRadius::all(px(8)),
				..default()
			},
			BackgroundColor(Color::srgba(0.17, 0.38, 0.39, 0.26)),
			Pickable::IGNORE,
		))
		.with_children(|row| {
			spawn_text_button(
				row,
				fonts,
				if minus_label == "<" { "‹" } else { minus_label },
				minus,
			);
			spawn_hud_text(
				row,
				fonts.item(PANEL_VALUE_FONT_SIZE),
				value,
				RIVER_PAPER,
				Justify::Center,
			);
			spawn_text_button(row, fonts, if plus_label == ">" { "›" } else { plus_label }, plus);
		});
}

#[cfg(test)]
mod tests {
	use crate::theme::{PANEL_ROW_GAP, PANEL_STEPPER_PAD_Y};

	#[test]
	fn stepper_adds_vertical_air_around_the_row() {
		assert!(PANEL_STEPPER_PAD_Y >= PANEL_ROW_GAP);
	}
}
