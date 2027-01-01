//! Shared ink, type, ornaments and focus paint for the three views.
use super::*;

pub(super) const CREAM: Color = Color::srgb(1., 0.925, 0.75);
pub(super) const GOLD: Color = Color::srgb(1., 0.73, 0.36);
pub(super) const MINT: Color = Color::srgb(0.59, 0.8, 0.77);
pub(super) const PALE: Color = Color::srgb(0.78, 0.85, 0.81);
pub(super) const HAIRLINE: Color = Color::srgba(0.77, 0.9, 0.85, 0.23);
pub(super) const CLAY: Color = Color::srgb(0.53, 0.23, 0.115);

pub(super) fn fill(p: &mut ChildSpawnerCommands, node: Node, color: Color) -> Entity {
	p.spawn((node, BackgroundColor(color), Pickable::IGNORE)).id()
}
pub(super) fn rule(p: &mut ChildSpawnerCommands, x: f32, y: f32, w: f32, color: Color) {
	fill(p, Node { height: Val::Px(1.), ..rect(x, y, w, 0.) }, color);
}
pub(super) fn picture(
	p: &mut ChildSpawnerCommands,
	image: Handle<Image>,
	node: Node,
	color: Color,
	angle: f32,
) -> Entity {
	p.spawn((
		ImageNode {
			image,
			color,
			image_mode: bevy::ui::widget::NodeImageMode::Stretch,
			..default()
		},
		node,
		UiTransform { rotation: Rot2::degrees(angle), ..default() },
		Pickable::IGNORE,
	))
	.id()
}
pub(super) fn motif(
	p: &mut ChildSpawnerCommands,
	assets: &AssetServer,
	name: &str,
	node: Node,
	color: Color,
) -> Entity {
	picture(p, assets.load(format!("menu/inventory/{name}.png")), node, color, 0.)
}
pub(super) fn square(
	p: &mut ChildSpawnerCommands,
	image: Handle<Image>,
	center: (f32, f32),
	size: f32,
	color: Color,
) {
	p.spawn((
		Node {
			align_items: AlignItems::Center,
			justify_content: JustifyContent::Center,
			..rect(center.0, center.1, 0., 0.)
		},
		Pickable::IGNORE,
	))
	.with_children(|anchor| {
		picture(
			anchor,
			image,
			Node { flex_shrink: 0., width: Val::VMin(size), height: Val::VMin(size), ..default() },
			color,
			0.,
		);
	});
}
pub(super) fn diamond(
	p: &mut ChildSpawnerCommands,
	x: f32,
	y: f32,
	side: f32,
	color: Color,
) -> Entity {
	p.spawn((
		Node { width: Val::VMin(side), height: Val::VMin(side), ..rect(x, y, 0., 0.) },
		UiTransform { rotation: Rot2::degrees(45.), ..default() },
		BackgroundColor(color),
		Pickable::IGNORE,
	))
	.id()
}

/// Coordinates describe the text box. Center the baseline group vertically,
/// including when a long generated name wraps to a second line.
pub(super) fn label(
	p: &mut ChildSpawnerCommands,
	value: impl Into<String>,
	font: &Handle<Font>,
	size: f32,
	color: Color,
	mut node: Node,
	align: bevy::text::Justify,
) -> Entity {
	node.align_items = AlignItems::Center;
	node.overflow = Overflow::clip();
	let mut id = Entity::PLACEHOLDER;
	p.spawn((node, Pickable::IGNORE)).with_children(|line| {
		id = line
			.spawn((
				Text::new(value),
				TextFont {
					font: font.clone().into(),
					font_size: FontSize::VMin(size),
					..default()
				},
				TextColor(color),
				TextLayout::new(align, bevy::text::LineBreak::WordOrCharacter),
				Node { width: Val::Percent(100.), min_width: Val::ZERO, ..default() },
				Pickable::IGNORE,
			))
			.id();
	});
	id
}
pub(super) fn spaced(s: &str) -> String {
	s.to_uppercase().chars().map(|c| c.to_string()).collect::<Vec<_>>().join(" ")
}

#[derive(Component)]
pub(crate) struct Ink {
	button: Entity,
	normal: Color,
	focused: Color,
}
pub(super) fn tint(
	p: &mut ChildSpawnerCommands,
	id: Entity,
	button: Entity,
	normal: Color,
	focused: Color,
) {
	p.commands().entity(id).insert(Ink { button, normal, focused });
}

pub(crate) fn sync_ink(
	menus: Query<&HudMenu, With<HudOverlayMenu>>,
	buttons: Query<(&HudMenuItem, &bevy::picking::hover::Hovered)>,
	mut paint: Query<(
		&Ink,
		Option<&mut TextColor>,
		Option<&mut ImageNode>,
		Option<&mut BackgroundColor>,
	)>,
) {
	for (ink, text, image, bg) in &mut paint {
		let Ok((item, hover)) = buttons.get(ink.button) else { continue };
		let Ok(menu) = menus.get(item.menu) else { continue };
		let color = if menu.selected == item.index {
			ink.focused
		} else if hover.get() {
			ink.normal.mix(&ink.focused, 0.16)
		} else {
			ink.normal
		};
		if let Some(mut value) = text {
			value.set_if_neq(TextColor(color));
			continue;
		}
		if let Some(mut value) = image {
			if value.color != color {
				value.color = color;
			}
		} else if let Some(mut value) = bg {
			value.set_if_neq(BackgroundColor(color));
		}
	}
}
