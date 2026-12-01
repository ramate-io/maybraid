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
use bikanwarda_character::BikanwardaEncounter;
use bikanwarda_encounter::{
	chained_encounter_id, AuthoredBossSpawns, BossActor, BossEncounterRoot,
};
use combat_hud::{CombatHudVisible, ScreenPin};
use damage::Downed;
use encounters::{EncounterProgressStore, EncounterSystems};
use lod::{gen::Id, hcsg::HcsgStorage};
use menu_components::{GameplayHud, GameplayHudLayer};
use mob_scenes::{MobKind, MobScene};
use player_camera::FollowCamera;
use world_player::Player;

const PIN_COUNT: usize = 8;
const PIN_SIZE: Vec2 = Vec2::new(182.0, 24.0);
const PIN_INSET: Vec2 = Vec2::new(99.0, 20.0);
const MOB_ANCHOR_HEIGHT: f32 = 4.0;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldWaypoints {
	pub mobs: bool,
	pub encounters: bool,
}

impl WorldWaypoints {
	pub(crate) fn from_debug_chrome(enabled: bool) -> Self {
		Self { mobs: enabled, encounters: enabled }
	}
}

pub(crate) fn configure(app: &mut App, debug_chrome: bool) {
	app.insert_resource(WorldWaypoints::from_debug_chrome(debug_chrome))
		.add_systems(
			PostUpdate,
			sync_waypoints
				.after(TransformSystems::Propagate)
				.after(CameraUpdateSystems)
				.after(EncounterSystems::Resolve)
				.before(VisibilitySystems::VisibilityPropagate)
				.before(UiSystems::Prepare),
		);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WaypointKey {
	Mob(Entity),
	Bikanwarda,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WaypointKind {
	Mob(MobKind),
	Bikanwarda,
	BikanwardaSite,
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
			Self::Bikanwarda => "Bikanwarda",
			Self::BikanwardaSite => "Bikanwarda site",
		}
	}

	fn color(self) -> Color {
		match self {
			Self::Mob(kind) => crate::ui::kind_color(kind),
			Self::Bikanwarda | Self::BikanwardaSite => Color::srgb(1.0, 0.78, 0.42),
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
struct EncounterWaypoint<'w, 's> {
	progress: Res<'w, EncounterProgressStore>,
	storage: Option<Res<'w, HcsgStorage>>,
	hosts: Query<
		'w,
		's,
		(&'static GlobalTransform, Option<&'static BossActor>),
		With<BossEncounterRoot>,
	>,
	actors: Query<'w, 's, &'static GlobalTransform, With<BikanwardaEncounter>>,
}

impl EncounterWaypoint<'_, '_> {
	fn target(&self, player_xz: Vec2) -> Option<Waypoint> {
		let record = self.progress.get(chained_encounter_id());
		if record.is_some_and(|record| record.is_finished()) {
			return None;
		}
		let host = record.and_then(|record| record.instance).and_then(|id| self.hosts.get(id).ok());
		let actor = host
			.and_then(|(_, actor)| actor)
			.and_then(|actor| self.actors.get(actor.0).ok());
		let (kind, anchor) = if let Some(actor) = actor {
			(WaypointKind::Bikanwarda, actor.translation())
		} else {
			let position = host.map(|(transform, _)| transform.translation()).or_else(|| {
				self.storage
					.as_ref()?
					.try_entry::<AuthoredBossSpawns>(Id::Universal)
					.ok()??
					.value
					.position
			})?;
			(WaypointKind::BikanwardaSite, position)
		};
		Waypoint::new(WaypointKey::Bikanwarda, kind, anchor, player_xz)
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
	encounter: EncounterWaypoint,
	layer: Query<Entity, With<GameplayHudLayer>>,
	mut hud: Query<(&mut WaypointHud, &mut Visibility)>,
	mut labels: Query<LabelParts<'_>, LabelFilter>,
	mut arrows: Query<ArrowParts<'_>, ArrowFilter>,
) {
	let mut hud = hud.single_mut().ok();
	let active = (settings.mobs || settings.encounters) && visible.0;
	let Some((camera, transform, player_xz, viewport)) = active.then(|| view.current()).flatten()
	else {
		if let Some((_, visibility)) = &mut hud {
			visibility.set_if_neq(Visibility::Hidden);
		}
		return;
	};

	let mut targets = [None; PIN_COUNT];
	if settings.encounters {
		targets[0] = encounter.target(player_xz);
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
			z_index.set_if_neq(ZIndex(i32::from(target.key == WaypointKey::Bikanwarda)));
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
	use bevy::camera::{CameraProjection, RenderTargetInfo, Viewport};
	use bevy::ecs::entity_disabling::Disabled;
	use encounters::{EncounterInstance, EncounterSignal, EncountersPlugin};

	fn waypoint_app() -> App {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, EncountersPlugin))
			.init_resource::<HcsgStorage>()
			.init_resource::<CombatHudVisible>()
			.insert_resource(UiScale(1.25));
		configure(&mut app, false);
		let mut camera = Camera::default();
		camera.computed.clip_from_view = PerspectiveProjection {
			fov: std::f32::consts::FRAC_PI_2,
			aspect_ratio: 2.0,
			near: 0.1,
			..default()
		}
		.get_clip_from_view();
		camera.computed.target_info =
			Some(RenderTargetInfo { physical_size: UVec2::new(640, 320), scale_factor: 1.0 });
		let mut ui = Camera::default();
		ui.computed.target_info =
			Some(RenderTargetInfo { physical_size: UVec2::new(2048, 1080), scale_factor: 2.0 });
		ui.viewport = Some(Viewport {
			physical_position: UVec2::new(48, 40),
			physical_size: UVec2::new(2000, 1000),
			..default()
		});
		app.world_mut().spawn((Camera3d::default(), camera, FollowCamera::default()));
		app.world_mut().spawn((Camera2d, ui, IsDefaultUiCamera));
		app.world_mut().spawn((Player, GlobalTransform::default()));
		app
	}

	fn hud_visibility(app: &mut App) -> Option<Visibility> {
		let world = app.world_mut();
		world
			.query_filtered::<&Visibility, With<WaypointHud>>()
			.single(world)
			.ok()
			.copied()
	}

	fn caption(app: &mut App) -> Option<(String, Val, Val)> {
		let world = app.world_mut();
		world
			.query_filtered::<(&Text, &Node, &Visibility), With<WaypointLabel>>()
			.iter(world)
			.find(|(_, _, visibility)| **visibility == Visibility::Inherited)
			.map(|(text, node, _)| (text.0.clone(), node.left, node.top))
	}

	#[test]
	fn encounter_waypoint_uses_published_site_then_live_body_and_hides_on_resolution() {
		let mut app = waypoint_app();
		app.world().resource::<HcsgStorage>().seed(
			AuthoredBossSpawns { position: Some(Vec3::new(0.0, 0.0, -100.0)), terrain_y: None },
			lod::hcsg::universal_bounds(),
		);
		app.update();
		assert_eq!(hud_visibility(&mut app), None);

		app.world_mut().resource_mut::<WorldWaypoints>().encounters = true;
		app.update();
		app.update();
		assert_eq!(
			caption(&mut app),
			Some(("Bikanwarda site 100 m".into(), Val::Px(309.0), Val::Px(188.0)))
		);

		let actor = app
			.world_mut()
			.spawn((
				BikanwardaEncounter,
				GlobalTransform::from_translation(Vec3::new(0.0, 0.0, -50.0)),
			))
			.id();
		let host = app
			.world_mut()
			.spawn((
				BossEncounterRoot,
				BossActor(actor),
				EncounterInstance::new(chained_encounter_id()),
				GlobalTransform::from_translation(Vec3::new(0.0, 0.0, -80.0)),
			))
			.id();
		app.update();
		assert_eq!(caption(&mut app).map(|caption| caption.0), Some("Bikanwarda 50 m".into()));

		app.world_mut().resource_mut::<CombatHudVisible>().0 = false;
		app.update();
		assert_eq!(hud_visibility(&mut app), Some(Visibility::Hidden));
		app.world_mut().resource_mut::<CombatHudVisible>().0 = true;
		app.world_mut().despawn(actor);
		app.update();
		assert_eq!(caption(&mut app).map(|caption| caption.0), Some("Bikanwarda site 80 m".into()));

		app.world_mut().entity_mut(host).insert(Disabled);
		app.update();
		assert_eq!(
			caption(&mut app).map(|caption| caption.0),
			Some("Bikanwarda site 100 m".into())
		);

		app.world_mut().entity_mut(host).remove::<Disabled>();
		app.world_mut()
			.write_message(EncounterSignal::chain_broken(chained_encounter_id(), None));
		app.update();
		assert_eq!(hud_visibility(&mut app), Some(Visibility::Hidden));
	}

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
