//! Gameplay waypoints use only presented transforms and published encounter positions.

use std::fmt::Write;

use bevy::camera::visibility::VisibilitySystems;
use bevy::camera::CameraUpdateSystems;
use bevy::ecs::system::SystemParam;
use bevy::math::Rot2;
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::transform::TransformSystems;
use bevy::ui::{DefaultUiCamera, UiSystems};
use combat_hud::{CombatHudVisible, ScreenPin};
use damage::Downed;
use menu_components::{GameplayHud, GameplayHudLayer};
use mob_scenes::{MobKind, MobScene};
use player_camera::FollowCamera;
use world_player::Player;

use crate::quest_waypoints::{QuestWaypointId, QuestWaypointSystems, QuestWaypointTargets};

const PIN_COUNT: usize = 8;
const PIN_SIZE: Vec2 = Vec2::new(182.0, 24.0);
const PIN_INSET: Vec2 = Vec2::new(99.0, 20.0);
const MOB_ANCHOR_HEIGHT: f32 = 4.0;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldWaypoints {
	pub mobs: bool,
}

impl WorldWaypoints {
	pub(crate) fn from_debug_chrome(enabled: bool) -> Self {
		Self { mobs: enabled }
	}
}

pub(crate) fn configure(app: &mut App, debug_chrome: bool) {
	app.insert_resource(WorldWaypoints::from_debug_chrome(debug_chrome))
		.add_systems(
			PostUpdate,
			sync_waypoints
				.after(TransformSystems::Propagate)
				.after(CameraUpdateSystems)
				.after(QuestWaypointSystems::Progress)
				.before(VisibilitySystems::VisibilityPropagate)
				.before(UiSystems::Prepare),
		);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WaypointKey {
	Mob(Entity),
	Quest(QuestWaypointId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WaypointKind {
	Mob(MobKind),
	Quest(QuestWaypointId),
}

impl WaypointKind {
	fn label(self) -> &'static str {
		match self {
			Self::Mob(MobKind::Herd) => "Herd",
			Self::Mob(MobKind::Pack) => "Pack",
			Self::Mob(MobKind::Raider) => "Raider",
			Self::Mob(MobKind::Guard) => "Guard",
			Self::Mob(MobKind::Pleb) => "Pleb",
			Self::Mob(MobKind::Rambles) => "Rambles",
			Self::Mob(MobKind::Brawler) => "Brawler",
			Self::Quest(id) => id.label(),
		}
	}

	fn color(self) -> Color {
		match self {
			Self::Mob(kind) => crate::ui::kind_color(kind),
			Self::Quest(_) => Color::srgb(1.0, 0.78, 0.42),
		}
	}
}

#[derive(Clone, Copy)]
struct Waypoint {
	key: WaypointKey,
	kind: WaypointKind,
	anchor: Vec3,
	distance_squared: f32,
}

impl Waypoint {
	fn new(key: WaypointKey, kind: WaypointKind, anchor: Vec3, player_xz: Vec2) -> Option<Self> {
		let distance_squared = anchor.xz().distance_squared(player_xz);
		(anchor.is_finite() && distance_squared.is_finite()).then_some(Self {
			key,
			kind,
			anchor,
			distance_squared,
		})
	}

	fn insert_nearest(self, nearest: &mut [Option<Self>]) {
		let index = nearest.partition_point(|target| {
			target.is_some_and(|target| target.distance_squared <= self.distance_squared)
		});
		if index < nearest.len() {
			nearest[index..].rotate_right(1);
			nearest[index] = Some(self);
		}
	}
}

#[derive(SystemParam)]
struct View<'w, 's> {
	camera: Query<
		'w,
		's,
		(&'static Camera, &'static GlobalTransform),
		(With<Camera3d>, With<FollowCamera>),
	>,
	player: Query<'w, 's, &'static GlobalTransform, (With<Player>, Without<Downed>)>,
	ui_camera: DefaultUiCamera<'w, 's>,
	cameras: Query<'w, 's, &'static Camera>,
	ui_scale: Option<Res<'w, UiScale>>,
}

impl View<'_, '_> {
	fn current(&self) -> Option<(&Camera, &GlobalTransform, Vec2, Vec2)> {
		let (camera, transform) = self.camera.single().ok()?;
		if !camera.is_active {
			return None;
		}
		let player_xz = self.player.single().ok()?.translation().xz();
		let viewport = self.cameras.get(self.ui_camera.get()?).ok()?.logical_viewport_size()?;
		let ui_scale = self.ui_scale.as_ref().map_or(1.0, |scale| scale.0);
		Some((camera, transform, player_xz, viewport / ui_scale))
	}
}

struct PinSlot {
	label: Entity,
	arrow: Entity,
	key: Option<WaypointKey>,
	caption: Option<(WaypointKind, u32)>,
}

#[derive(Component)]
struct WaypointHud([PinSlot; PIN_COUNT]);

#[derive(Component)]
struct WaypointLabel;

#[derive(Component)]
struct WaypointArrow;

impl WaypointHud {
	fn spawn(commands: &mut Commands, layer: Option<Entity>) {
		let mut root = commands.spawn((
			Name::new("waypoint-hud"),
			GameplayHud,
			Node {
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				..default()
			},
			Pickable::IGNORE,
			Visibility::Hidden,
		));
		if let Some(layer) = layer {
			root.insert(ChildOf(layer));
		}
		let root = root.id();
		let slots = std::array::from_fn(|_| {
			let label = commands
				.spawn((
					WaypointLabel,
					ChildOf(root),
					Node {
						position_type: PositionType::Absolute,
						width: Val::Px(PIN_SIZE.x),
						height: Val::Px(PIN_SIZE.y),
						padding: UiRect { left: Val::Px(22.0), top: Val::Px(3.0), ..default() },
						border: UiRect::all(Val::Px(1.0)),
						border_radius: BorderRadius::all(Val::Px(4.0)),
						..default()
					},
					BackgroundColor(Color::srgba(0.04, 0.08, 0.12, 0.92)),
					BorderColor::default(),
					Text(String::with_capacity(32)),
					TextFont { font_size: FontSize::Px(12.0), ..default() },
					TextColor(Color::WHITE),
					ZIndex::default(),
					Pickable::IGNORE,
					Visibility::Hidden,
				))
				.id();
			let arrow = commands
				.spawn((
					WaypointArrow,
					ChildOf(label),
					Node {
						position_type: PositionType::Absolute,
						left: Val::Px(7.0),
						top: Val::Px(7.0),
						width: Val::Px(8.0),
						height: Val::Px(8.0),
						border: UiRect { top: Val::Px(2.0), right: Val::Px(2.0), ..default() },
						..default()
					},
					BorderColor::all(Color::WHITE),
					UiTransform::default(),
					Pickable::IGNORE,
					Visibility::Hidden,
				))
				.id();
			PinSlot { label, arrow, key: None, caption: None }
		});
		commands.entity(root).insert(Self(slots));
	}

	fn assign(&self, mut targets: [Option<Waypoint>; PIN_COUNT]) -> [Option<Waypoint>; PIN_COUNT] {
		// Keep surviving targets in their current slots even if distance order changes.
		let mut assigned = std::array::from_fn(|index| {
			let key = self.0[index].key?;
			targets
				.iter_mut()
				.find(|target| target.is_some_and(|target| target.key == key))?
				.take()
		});
		let mut rest = targets.into_iter().flatten();
		for target in assigned.iter_mut().filter(|target| target.is_none()) {
			*target = rest.next();
		}
		assigned
	}
}

type LabelParts<'a> =
	(&'a mut Node, &'a mut BorderColor, &'a mut Text, &'a mut ZIndex, &'a mut Visibility);
type LabelFilter = (With<WaypointLabel>, Without<WaypointHud>, Without<WaypointArrow>);
type ArrowParts<'a> = (&'a mut UiTransform, &'a mut Visibility);
type ArrowFilter = (With<WaypointArrow>, Without<WaypointHud>);

fn sync_waypoints(
	mut commands: Commands,
	settings: Res<WorldWaypoints>,
	visible: Res<CombatHudVisible>,
	view: View,
	mobs: Query<(Entity, &MobScene, &GlobalTransform)>,
	quests: QuestWaypointTargets,
	layer: Query<Entity, With<GameplayHudLayer>>,
	mut hud: Query<(&mut WaypointHud, &mut Visibility)>,
	mut labels: Query<LabelParts<'_>, LabelFilter>,
	mut arrows: Query<ArrowParts<'_>, ArrowFilter>,
) {
	let mut hud = hud.single_mut().ok();
	let quest = visible.0.then(|| quests.bikanwarda()).flatten();
	let active = (settings.mobs || quest.is_some()) && visible.0;
	let Some((camera, transform, player_xz, viewport)) = active.then(|| view.current()).flatten()
	else {
		if let Some((_, visibility)) = &mut hud {
			visibility.set_if_neq(Visibility::Hidden);
		}
		return;
	};

	let mut targets = [None; PIN_COUNT];
	if let Some(quest) = quest {
		let id = QuestWaypointId::Bikanwarda;
		targets[0] = Waypoint::new(
			WaypointKey::Quest(id),
			WaypointKind::Quest(id),
			quest.position,
			player_xz,
		);
	}
	if settings.mobs {
		let offset = usize::from(targets[0].is_some());
		let nearest = &mut targets[offset..];
		for (id, scene, transform) in &mobs {
			let anchor = transform.translation() + Vec3::Y * MOB_ANCHOR_HEIGHT;
			if let Some(target) = Waypoint::new(
				WaypointKey::Mob(id),
				WaypointKind::Mob(scene.mob.kind),
				anchor,
				player_xz,
			) {
				target.insert_nearest(nearest);
			}
		}
	}
	if targets[0].is_none() {
		if let Some((_, visibility)) = &mut hud {
			visibility.set_if_neq(Visibility::Hidden);
		}
		return;
	}
	let Some((mut hud, mut visibility)) = hud else {
		WaypointHud::spawn(&mut commands, layer.single().ok());
		return;
	};
	visibility.set_if_neq(Visibility::Inherited);
	for (target, slot) in hud.assign(targets).into_iter().zip(&mut hud.0) {
		slot.key = target.map(|target| target.key);
		let Ok((mut node, mut border, mut text, mut z_index, mut label_visible)) =
			labels.get_mut(slot.label)
		else {
			continue;
		};
		let Some((target, (point, direction))) = target.and_then(|target| {
			ScreenPin::project_waypoint(camera, transform, target.anchor, viewport, PIN_INSET)
				.map(|screen| (target, screen))
		}) else {
			label_visible.set_if_neq(Visibility::Hidden);
			continue;
		};
		let top_left = point - PIN_SIZE * 0.5;
		let left = Val::Px(top_left.x);
		let top = Val::Px(top_left.y);
		if node.left != left || node.top != top {
			node.left = left;
			node.top = top;
		}

		let meters = target.distance_squared.sqrt().round() as u32;
		let caption = (target.kind, meters);
		if slot.caption != Some(caption) {
			text.0.clear();
			let _ = write!(text.0, "{} {meters} m", target.kind.label());
			border.set_if_neq(BorderColor::all(target.kind.color()));
			z_index.set_if_neq(ZIndex(i32::from(matches!(target.key, WaypointKey::Quest(_)))));
			slot.caption = Some(caption);
		}
		label_visible.set_if_neq(Visibility::Inherited);
		if let Ok((mut arrow, mut arrow_visible)) = arrows.get_mut(slot.arrow) {
			if let Some(direction) = direction {
				let angle = direction.to_angle() + std::f32::consts::FRAC_PI_4;
				let rotation = Rot2::radians(angle);
				if arrow.rotation != rotation {
					arrow.rotation = rotation;
				}
				arrow_visible.set_if_neq(Visibility::Inherited);
			} else {
				arrow_visible.set_if_neq(Visibility::Hidden);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn mob_selection_keeps_only_the_nearest_in_remaining_slots() {
		let mut nearest = [None; 2];
		for distance in [10.0, 3.0, 20.0, 1.0, 2.0] {
			let target = Waypoint::new(
				WaypointKey::Mob(Entity::PLACEHOLDER),
				WaypointKind::Mob(MobKind::Pack),
				Vec3::X * distance,
				Vec2::ZERO,
			);
			if let Some(target) = target {
				target.insert_nearest(&mut nearest);
			}
		}
		assert_eq!(
			nearest.map(|target| target.map(|target| target.distance_squared)),
			[Some(1.0), Some(4.0)]
		);
	}
}
