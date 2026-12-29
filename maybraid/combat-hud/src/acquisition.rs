//! One nonblocking acquisition message in the existing combat HUD.

use bevy::prelude::*;
use menu_components::{hud_glass_fill, hud_glass_stroke, HUD_GLASS_BORDER, HUD_GLASS_RADIUS};

use crate::{vitals_fonts, CombatHudRoot, CombatHudVisible};

#[derive(Message, Clone)]
pub struct LubikanAcquired {
	pub label: &'static str,
	pub icon: Option<Handle<Image>>,
}

#[derive(Component)]
struct AcquisitionPopup(Timer);

pub(crate) fn configure(app: &mut App) {
	app.add_message::<LubikanAcquired>()
		.add_systems(Update, update_acquisition_popup);
}

fn update_acquisition_popup(
	mut acquired: MessageReader<LubikanAcquired>,
	time: Res<Time>,
	hud: Res<CombatHudVisible>,
	parents: Query<Entity, With<CombatHudRoot>>,
	assets: Option<Res<AssetServer>>,
	mut popups: Query<(Entity, &mut AcquisitionPopup)>,
	mut commands: Commands,
) {
	let notice = acquired.read().last().cloned();
	for (entity, mut popup) in &mut popups {
		if !hud.0 || notice.is_some() || popup.0.tick(time.delta()).is_finished() {
			commands.entity(entity).try_despawn();
		}
	}
	let Some(notice) = notice.filter(|_| hud.0) else { return };
	let Ok(parent) = parents.single() else { return };
	let fonts = vitals_fonts(assets.as_deref());
	commands
		.spawn((
			Name::new("lubikan-acquisition"),
			ChildOf(parent),
			AcquisitionPopup(Timer::from_seconds(4.5, TimerMode::Once)),
			Pickable::IGNORE,
			Node {
				position_type: PositionType::Absolute,
				top: Val::Vh(16.0),
				left: Val::Px(0.0),
				right: Val::Px(0.0),
				justify_content: JustifyContent::Center,
				..default()
			},
		))
		.with_children(|root| {
			root.spawn((
				Pickable::IGNORE,
				hud_glass_fill(),
				hud_glass_stroke(true),
				Node {
					align_items: AlignItems::Center,
					column_gap: Val::Px(10.0),
					padding: UiRect::axes(Val::Px(22.0), Val::Px(10.0)),
					border: UiRect::all(Val::Px(HUD_GLASS_BORDER)),
					border_radius: BorderRadius::all(Val::Px(HUD_GLASS_RADIUS)),
					..default()
				},
			))
			.with_children(|card| {
				if let Some(icon) = notice.icon {
					card.spawn((
						ImageNode::new(icon),
						Node { width: Val::Px(48.0), height: Val::Px(48.0), ..default() },
						Pickable::IGNORE,
					));
				}
				card.spawn((
					Text::new(format!("Acquired {}", notice.label)),
					TextFont {
						font: fonts.semibold.into(),
						font_size: FontSize::Px(25.0),
						..default()
					},
					TextColor(Color::srgb(1.0, 0.94, 0.71)),
					Pickable::IGNORE,
				));
			});
		});
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn pickup_popup_shows_the_earned_icon_and_label() {
		let mut app = App::new();
		app.add_plugins(MinimalPlugins).insert_resource(CombatHudVisible(true));
		configure(&mut app);
		app.world_mut().spawn((CombatHudRoot, Node::default()));
		let mut images = Assets::<Image>::default();
		let icon = images.add(Image::default());
		app.world_mut().write_message(LubikanAcquired {
			label: "Bikanwarda (Ward)",
			icon: Some(icon.clone()),
		});
		app.update();

		let world = app.world_mut();
		let mut cards = world.query::<(&ImageNode, &ChildOf)>();
		let (image, parent) = cards.single(world).expect("acquisition icon");
		assert_eq!(image.image, icon);
		let parent = parent.parent();
		let mut labels = world.query::<(&Text, &ChildOf)>();
		assert!(labels.iter(world).any(|(text, card)| {
			card.parent() == parent && text.as_str() == "Acquired Bikanwarda (Ward)"
		}));
	}
}
