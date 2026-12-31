//! Laufer / Tanzer mode plate: label plus Maybraid loading-track charge bar.

use bevy::prelude::*;
use item_icons::ItemIconCache;
use menu_components::{
	gameplay_hud_visibility, hud_glass_fill, hud_glass_stroke, GameplayHud, GameplayHudVisible,
	LoadingBarFill, HUD_GLASS_BORDER, HUD_GLASS_RADIUS, TANZ_CALLOUT_ICON_PX,
};
use screen_capture::CaptureSubject;

use crate::callout::TanzCallout;
use crate::{ControlMode, TanzUser};

const INK: Color = menu_components::theme::HUD_INK;
/// Compact charge track for the control mode plate.
const MODE_BAR_WIDTH: f32 = 134.0;
const MODE_BAR_HEIGHT: f32 = 6.0;

#[derive(Component)]
pub struct TanzModeHud;

#[derive(Component)]
pub struct TanzModeHudLabel;

#[derive(Component)]
pub struct TanzModeHudBarFill;

#[derive(Component)]
pub struct TanzCalloutHud;

#[derive(Component)]
pub struct TanzCalloutHudPanel;

#[derive(Component)]
pub struct TanzCalloutHudIcon;

#[derive(Component)]
pub struct TanzCalloutHudLabel;

pub fn spawn_tanz_mode_hud(
	mut commands: Commands,
	assets: Option<Res<AssetServer>>,
	images: Option<Res<Assets<Image>>>,
) {
	commands
		.spawn((
			Name::new("tanz-mode-hud"),
			TanzModeHud,
			GameplayHud,
			Node {
				position_type: PositionType::Absolute,
				bottom: px(menu_components::theme::MODE_PLATE_BOTTOM),
				width: px(232),
				height: px(menu_components::theme::MODE_PLATE_HEIGHT),
				justify_content: JustifyContent::Center,
				left: px(16),
				flex_direction: FlexDirection::Column,
				align_items: AlignItems::Center,
				row_gap: Val::Px(3.0),
				padding: UiRect::ZERO,
				border: UiRect::ZERO,
				border_radius: BorderRadius::all(Val::Px(HUD_GLASS_RADIUS * 3.)),
				..default()
			},
			ImageNode::new(
				assets
					.as_ref()
					.filter(|_| images.is_some())
					.map(|s| s.load("hud/inlay/mode.png"))
					.unwrap_or_default(),
			),
			hud_glass_stroke(false),
			GlobalZIndex(24),
			Pickable::IGNORE,
			Visibility::Hidden,
		))
		.with_children(|parent| {
			parent.spawn((
				TanzModeHudLabel,
				Text::new(ControlMode::Standard.mode_label()),
				TextFont { font_size: FontSize::Px(14.0), ..default() },
				TextColor(INK),
				Pickable::IGNORE,
			));
			parent
				.spawn((
					Node {
						width: Val::Px(MODE_BAR_WIDTH),
						height: Val::Px(MODE_BAR_HEIGHT),
						flex_shrink: 0.0,
						overflow: Overflow::clip(),
						border_radius: BorderRadius::all(px(3)),
						..default()
					},
					BackgroundColor(Color::srgb(0.17, 0.3, 0.32)),
					Pickable::IGNORE,
				))
				.with_children(|track| {
					track.spawn((
						TanzModeHudBarFill,
						LoadingBarFill::new(0.0),
						Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() },
						BackgroundColor(menu_components::theme::TANZ_INK),
						Pickable::IGNORE,
					));
				});
		});
}

pub fn spawn_tanz_callout_hud(mut commands: Commands) {
	commands
		.spawn((
			Name::new("tanz-callout-hud"),
			TanzCalloutHud,
			GameplayHud,
			Node {
				position_type: PositionType::Absolute,
				top: Val::Px(56.0),
				left: Val::Px(0.0),
				right: Val::Px(0.0),
				width: Val::Percent(100.0),
				justify_content: JustifyContent::Center,
				align_items: AlignItems::Center,
				..default()
			},
			GlobalZIndex(24),
			Pickable::IGNORE,
			Visibility::Hidden,
		))
		.with_children(|parent| {
			parent
				.spawn((
					TanzCalloutHudPanel,
					Node {
						flex_direction: FlexDirection::Row,
						align_items: AlignItems::Center,
						column_gap: Val::Px(10.0),
						padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
						border: UiRect::all(Val::Px(HUD_GLASS_BORDER)),
						border_radius: BorderRadius::all(Val::Px(HUD_GLASS_RADIUS)),
						..default()
					},
					hud_glass_fill(),
					hud_glass_stroke(false),
					Pickable::IGNORE,
				))
				.with_children(|row| {
					row.spawn((
						TanzCalloutHudIcon,
						ImageNode { color: Color::NONE, ..default() },
						Node {
							width: Val::Px(TANZ_CALLOUT_ICON_PX),
							height: Val::Px(TANZ_CALLOUT_ICON_PX),
							flex_shrink: 0.0,
							display: Display::None,
							..default()
						},
						Pickable::IGNORE,
					));
					row.spawn((
						TanzCalloutHudLabel,
						Text::new(""),
						TextFont { font_size: FontSize::Px(14.0), ..default() },
						TextColor(INK),
						Pickable::IGNORE,
					));
				});
		});
}

pub fn sync_tanz_mode_hud(
	users: Query<&TanzUser>,
	hud_visible: Option<Res<GameplayHudVisible>>,
	mut roots: Query<(&mut Visibility, &mut BorderColor), With<TanzModeHud>>,
	mut labels: Query<&mut Text, With<TanzModeHudLabel>>,
	mut fills: Query<&mut LoadingBarFill, With<TanzModeHudBarFill>>,
) {
	let menus_up = hud_visible.is_some_and(|visible| !visible.0);
	let user = users.iter().next();
	let live = user.is_some_and(|user| user.mode.is_tanzer() || user.toggle.is_partial());
	let stroke = hud_glass_stroke(live);
	for (mut visibility, mut border) in &mut roots {
		let next = gameplay_hud_visibility(user.is_some() && !menus_up);
		if *visibility != next {
			*visibility = next;
		}
		if *border != stroke {
			*border = stroke;
		}
	}
	let Some(user) = user else {
		return;
	};
	let label = user.mode.mode_label();
	for mut text in &mut labels {
		if text.0 != label {
			text.0 = String::from(label);
		}
	}
	for mut fill in &mut fills {
		fill.progress = user.toggle.bar(user.mode);
	}
}

pub fn sync_tanz_callout_hud(
	callout: Res<TanzCallout>,
	hud_visible: Option<Res<GameplayHudVisible>>,
	icons: Option<Res<ItemIconCache>>,
	mut roots: Query<&mut Visibility, With<TanzCalloutHud>>,
	mut panels: Query<(&mut BackgroundColor, &mut BorderColor), With<TanzCalloutHudPanel>>,
	mut image_nodes: Query<(&mut ImageNode, &mut Node), With<TanzCalloutHudIcon>>,
	mut labels: Query<(&mut Text, &mut TextColor), With<TanzCalloutHudLabel>>,
) {
	let menus_up = hud_visible.is_some_and(|visible| !visible.0);
	let visible = callout.current.is_some() && !menus_up;
	for mut visibility in &mut roots {
		let next = gameplay_hud_visibility(visible);
		if *visibility != next {
			*visibility = next;
		}
	}
	let Some(view) = &callout.current else {
		return;
	};
	let alpha = callout.alpha();
	let glass = hud_glass_fill().0;
	let fill = glass.with_alpha(glass.to_srgba().alpha * alpha);
	let stroke = hud_glass_stroke(true);
	for (mut color, mut border) in &mut panels {
		color.0 = fill;
		if *border != stroke {
			*border = stroke;
		}
	}
	let handle = icons
		.as_ref()
		.and_then(|cache| cache.silhouette(&crate::TanzPose(view.id).capture_id()));
	for (mut image, mut node) in &mut image_nodes {
		if let Some(handle) = handle.clone() {
			image.image = handle;
			image.color = menu_components::theme::TANZ_INK.with_alpha(alpha);
			node.display = Display::Flex;
		} else {
			image.color = Color::NONE;
			node.display = Display::None;
		}
	}
	for (mut text, mut color) in &mut labels {
		if text.0 != view.name {
			text.0 = String::from(view.name);
		}
		color.0 = INK.with_alpha(alpha);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::stack::TanzId;
	use crate::TanzPose;
	use item_icons::ItemIconCache;
	use screen_capture::{CaptureId, CaptureMode, CaptureSubject};

	fn mode_hud_app() -> App {
		let mut app = App::new();
		app.add_plugins(MinimalPlugins)
			.init_resource::<GameplayHudVisible>()
			.add_systems(Update, sync_tanz_mode_hud);
		app.world_mut()
			.spawn((TanzModeHud, Visibility::Hidden, hud_glass_stroke(false)));
		app
	}

	#[test]
	fn callout_icon_stays_hidden_until_the_cache_has_a_handle() {
		let cache = ItemIconCache::default();
		assert!(cache.silhouette(&TanzPose(TanzId::ForwardDash).capture_id()).is_none());
		assert!(!cache.failed(&CaptureId::new("unused"), CaptureMode::Silhouette));
	}

	#[test]
	fn tanzer_lights_the_live_glass_stroke() {
		let mut app = mode_hud_app();
		app.world_mut()
			.spawn(TanzUser { mode: ControlMode::Tanzer, ..TanzUser::default() });
		app.update();
		let world = app.world_mut();
		let (visibility, border) = world
			.query_filtered::<(&Visibility, &BorderColor), With<TanzModeHud>>()
			.iter(world)
			.next()
			.expect("mode hud");
		assert_eq!(*visibility, gameplay_hud_visibility(true));
		assert_eq!(*border, hud_glass_stroke(true));
	}

	#[test]
	fn menus_hide_laufer_even_when_a_user_is_present() {
		let mut app = mode_hud_app();
		app.world_mut().insert_resource(GameplayHudVisible(false));
		app.world_mut().spawn(TanzUser::default());
		app.update();
		let world = app.world_mut();
		let visibility = world
			.query_filtered::<&Visibility, With<TanzModeHud>>()
			.iter(world)
			.next()
			.expect("mode hud");
		assert_eq!(*visibility, Visibility::Hidden);
	}
}
