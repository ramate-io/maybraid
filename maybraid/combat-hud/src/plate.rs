//! Parchment corner plates for the combat HUD.

use bevy::prelude::*;
use menu_components::{hud_glass_fill, hud_glass_stroke, HUD_GLASS_BORDER, HUD_GLASS_RADIUS};

pub(crate) const HUD_CORNER_INSET: f32 = 16.0;

const PLATE_PAD_X: f32 = 12.0;
const PLATE_PAD_Y: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HudPlateCorner {
	BottomLeft,
	TopRight,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HudPlateLayout {
	pub width: f32,
	pub row_gap: f32,
	pub corner: HudPlateCorner,
	/// Extra lift for a stacked plate (charge above vitals).
	pub bottom_lift: f32,
}

impl HudPlateLayout {
	fn node(self) -> Node {
		let mut node = Node {
			position_type: PositionType::Absolute,
			width: Val::Px(self.width),
			flex_direction: FlexDirection::Column,
			align_items: AlignItems::Center,
			row_gap: Val::Px(self.row_gap),
			padding: UiRect::axes(Val::Px(PLATE_PAD_X), Val::Px(PLATE_PAD_Y)),
			border: UiRect::vertical(Val::Px(HUD_GLASS_BORDER)),
			border_radius: BorderRadius::all(px(HUD_GLASS_RADIUS * 3.)),
			..default()
		};
		match self.corner {
			HudPlateCorner::BottomLeft => {
				node.left = Val::Px(HUD_CORNER_INSET);
				node.bottom = Val::Px(HUD_CORNER_INSET + self.bottom_lift);
			}
			HudPlateCorner::TopRight => {
				node.right = Val::Px(HUD_CORNER_INSET);
				node.top = px(HUD_CORNER_INSET);
			}
		}
		node
	}
}

/// Spawns a hidden, pick-ignored HUD plate with shared fill, stroke, and padding.
pub(crate) fn spawn_hud_plate(
	parent: &mut ChildSpawnerCommands,
	assets: Option<&AssetServer>,
	name: &'static str,
	marker: impl Bundle,
	layout: HudPlateLayout,
	children: impl FnOnce(&mut ChildSpawnerCommands),
) -> Entity {
	let inlay = if name == "lubikan-charge" { "charge" } else { "life" };
	let mut node = layout.node();
	if assets.is_some() {
		node.height = px(52.);
		node.padding = UiRect { left: px(49.), right: px(23.), ..default() };
		node.justify_content = JustifyContent::Center;
		node.align_items = AlignItems::FlexStart;
		node.row_gap = px(3.);
		node.border = UiRect::ZERO;
		node.border_radius = BorderRadius::all(px(6));
	}
	let mut plate = parent.spawn((
		Name::new(name),
		marker,
		node,
		hud_glass_stroke(false),
		Visibility::Hidden,
		Pickable::IGNORE,
	));
	if let Some(server) = assets {
		// ImageNode on the plate itself draws inside its padding and would
		// place the emblem underneath the label. Fill the entire plate first.
		plate.with_children(|background| {
			background.spawn((
				Node {
					position_type: PositionType::Absolute,
					left: px(0),
					top: px(0),
					width: percent(100),
					height: percent(100),
					..default()
				},
				ImageNode::new(server.load(format!("hud/inlay/{inlay}.png"))),
				Pickable::IGNORE,
			));
		});
	} else {
		plate.insert(hud_glass_fill());
	}
	plate.with_children(children).id()
}
