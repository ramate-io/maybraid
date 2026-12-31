//! Corner viewports, map cameras, and the debraid overlay.

use bevy::asset::RenderAssetUsages;
use bevy::camera::{ClearColorConfig, RenderTarget, ScalingMode};
use bevy::prelude::*;
use bevy::render::render_resource::{TextureDimension, TextureFormat, TextureUsages};
use bevy::ui::widget::ViewportNode;
use character_inventory_user::InventoryUser;
use character_items::{Inventory, InventoryItem, SkillMapCategory};
use item_icons::{ItemIconCache, FIREARM_SILHOUETTE_RESOLUTION};
use menu_components::{
	gameplay_hud_visibility, hud_glass_stroke, spawn_hud_text_card, theme::HUD_INK, GameplayHud,
	HudFonts, HUD_TEXT_CARD_FACE_PX, PANEL_BLOCK_FONT_SIZE,
};

use crate::cursor::SkillMapCursor;
use crate::map::{authored_map_from_spec, render_layer, AuthoredMap, SkillMapId};
use crate::overlay::{
	spawn_overlay_pane, SkillMapBackdrop, SkillMapLiveMap, SkillMapOverlay, SkillMapOverlayMaterial,
};
use crate::tile_material::SkillMapTileAssets;
use crate::tiles::spawn_map_tiles;
use crate::user::{SkillMapEquip, SkillMapHeld, SkillMapMember, SkillMapSession, SkillMapUser};
use crate::SkillMapEnabled;

pub(crate) const VIEWPORT_PX: f32 = 184.0;
/// `WindowSize` area is viewport pixels times this. 1.0 showed almost the whole 256 map.
pub(crate) const MAP_CAMERA_SCALE: f32 = 91.2 / VIEWPORT_PX;

pub fn map_view_extent() -> Vec2 {
	Vec2::splat(VIEWPORT_PX * MAP_CAMERA_SCALE)
}
const FRAME_BORDER: f32 = menu_components::HUD_GLASS_BORDER;
const FRAME_RADIUS: f32 = crate::overlay::FRAME_RADIUS;
const FRAME_INNER_RADIUS: f32 = FRAME_RADIUS - FRAME_BORDER;
const PROMPT_ICON_PX: f32 = 18.0;
const GRENADE_SILHOUETTE_PX: f32 = 40.0;
const GRENADE_SILHOUETTE_STROKE: f32 = 2.0;
/// Peak black of the Debraid fade. Stays on the frame, not the map RT.
pub const DEBRAID_OVERLAY_ALPHA: f32 = 1.0;

fn weapon_icon_slot() -> Node {
	Node {
		width: Val::Percent(70.0),
		aspect_ratio: Some(
			FIREARM_SILHOUETTE_RESOLUTION.width as f32
				/ FIREARM_SILHOUETTE_RESOLUTION.height as f32,
		),
		flex_shrink: 0.0,
		justify_content: JustifyContent::Center,
		align_items: AlignItems::Center,
		overflow: Overflow::clip(),
		..default()
	}
}

fn weapon_slot_display(show: bool) -> Display {
	if show {
		Display::Flex
	} else {
		Display::None
	}
}
// Multiplying RGB by zero leaves only the alpha of the real capture,
// including baked vertex colors and cut-outs in the stock.
const FIREARM_SILHOUETTE: Color = Color::BLACK;

/// Kenney outline Xbox **RB** (hold to steer the map).
pub const SKILL_MAP_RB_ICON: &str = "iconography/kenney/input-prompts/xbox_rb_outline.png";
/// Kenney outline Xbox **RT** (fire the held gun).
pub const SKILL_MAP_RT_ICON: &str = "iconography/kenney/input-prompts/xbox_rt_outline.png";
/// Kenney outline Xbox **Y** (swap the held gun).
pub const SKILL_MAP_Y_ICON: &str = "iconography/kenney/input-prompts/xbox_button_y_outline.png";

#[derive(Component)]
pub struct SkillMapHud;

#[derive(Component)]
pub struct SkillMapViewport;

#[derive(Component)]
pub struct SkillMapViewportCamera;

#[derive(Component)]
pub struct SkillMapLabel;

#[derive(Component)]
pub struct SkillMapFirearmHud;

/// Caption, hold prompt, and feed status — hidden while the overlay is expanded.
#[derive(Component)]
pub struct SkillMapCollapsedChrome;

#[derive(Component)]
pub struct SkillMapFirearmName;

#[derive(Component)]
pub(crate) struct SkillMapFirearmSilhouette;

#[derive(Component)]
pub(crate) struct SkillMapFirearmSilhouettePlaceholder;

#[derive(Component)]
pub(crate) struct SkillMapFirearmSilhouetteImage;

#[derive(Component)]
pub(crate) struct SkillMapGrenadeSilhouette;

#[derive(Component)]
pub(crate) struct SkillMapGrenadePlaceholder;

#[derive(Component)]
pub(crate) struct SkillMapGrenadeSilhouetteImage;

#[derive(Component)]
pub(crate) struct SkillMapGrenadeChargeFill;

#[derive(Component)]
pub(crate) struct SkillMapGrenadeChargeImage;

#[derive(Component)]
pub(crate) struct SkillMapGrenadeChargeGlyph;

#[derive(Component)]
pub(crate) struct SkillMapWeaponAction;

#[derive(Component, Clone, Copy, Debug)]
pub struct Debraid {
	pub remaining: f32,
	pub duration: f32,
}

impl Debraid {
	pub fn new(secs: f32) -> Self {
		let duration = secs.max(1e-4);
		Self { remaining: duration, duration }
	}

	pub fn overlay_fill(alpha: f32) -> Color {
		Color::srgba(0.0, 0.0, 0.0, alpha.clamp(0.0, 1.0))
	}

	pub fn fade_alpha(&self) -> f32 {
		(self.remaining / self.duration).clamp(0.0, 1.0)
	}
}

#[derive(Component)]
pub(crate) struct DebraidOverlay;

/// Present the equipped map. Rebuild when [`SkillMapEquip`] changes.
pub fn present_skill_maps(
	mut commands: Commands,
	mut images: ResMut<Assets<Image>>,
	mut overlays: ResMut<Assets<SkillMapOverlayMaterial>>,
	asset_server: Res<AssetServer>,
	tiles: Res<SkillMapTileAssets>,
	users: Query<(Entity, &SkillMapUser, &SkillMapEquip)>,
	mut sessions: Query<&mut SkillMapSession>,
	members: Query<(Entity, &SkillMapMember)>,
) {
	for (user, mapping, equip) in &users {
		let Ok(mut session) = sessions.get_mut(mapping.maps) else {
			continue;
		};
		if session.presented == equip.spec && (equip.spec.is_none() || !session.cameras.is_empty())
		{
			continue;
		}
		clear_presented(&mut commands, mapping.maps, &mut session, &members);
		session.presented = equip.spec;
		let Some(spec) = equip.spec else {
			continue;
		};
		if spec.kind.category() == SkillMapCategory::Feed {
			commands.entity(mapping.maps).insert(crate::feed::FeedState::default());
		}
		spawn_one_map(
			&mut commands,
			&mut images,
			&mut overlays,
			&HudFonts::load(asset_server.as_ref()),
			asset_server.as_ref(),
			&tiles,
			user,
			mapping.maps,
			&mut session,
			authored_map_from_spec(spec),
			0,
		);
	}
}

fn clear_presented(
	commands: &mut Commands,
	session: Entity,
	viewports: &mut SkillMapSession,
	members: &Query<(Entity, &SkillMapMember)>,
) {
	for (entity, member) in members {
		if member.session == session {
			commands.entity(entity).try_despawn();
		}
	}
	commands.entity(session).remove::<crate::feed::FeedState>();
	viewports.cameras.clear();
	viewports.nodes.clear();
	viewports.presented = None;
}

/// Camera + tiles into an image. [`ViewportNode`] resizes the target and composites it.
pub struct SpawnedSkillMapView {
	pub camera: Entity,
	pub image: Handle<Image>,
}

/// Same off-screen `Camera2d` + authored tiles used by the live corner map.
pub fn spawn_skill_map_view(
	commands: &mut Commands,
	images: &mut Assets<Image>,
	tiles: &SkillMapTileAssets,
	spec: AuthoredMap,
	member: SkillMapMember,
	order: isize,
	projection: OrthographicProjection,
	extras: impl Bundle,
) -> SpawnedSkillMapView {
	let layer = render_layer(spec.id);
	let mut image = Image::new_uninit(
		default(),
		TextureDimension::D2,
		TextureFormat::Bgra8UnormSrgb,
		RenderAssetUsages::all(),
	);
	image.texture_descriptor.usage =
		TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
	let image_handle = images.add(image);
	let camera = commands
		.spawn((
			Name::new(format!("skill-map-camera-{}", spec.label)),
			Camera2d,
			Camera {
				order,
				clear_color: ClearColorConfig::Custom(spec.kind.viewport_clear()),
				..default()
			},
			RenderTarget::Image(image_handle.clone().into()),
			Projection::Orthographic(projection),
			Transform::from_xyz(0.0, 0.0, 1.0),
			spec.id,
			member,
			layer,
			extras,
		))
		.id();
	spawn_map_tiles(commands, spec, member, tiles);
	SpawnedSkillMapView { camera, image: image_handle }
}

fn spawn_one_map(
	commands: &mut Commands,
	images: &mut Assets<Image>,
	overlays: &mut Assets<SkillMapOverlayMaterial>,
	fonts: &HudFonts,
	asset_server: &AssetServer,
	tiles: &SkillMapTileAssets,
	user: Entity,
	session: Entity,
	viewports: &mut SkillMapSession,
	spec: AuthoredMap,
	stack_index: usize,
) {
	let member = SkillMapMember { user, session };
	let mut projection = OrthographicProjection::default_2d();
	let extent =
		if spec.category == SkillMapCategory::Feed { map_view_extent() } else { Vec2::splat(256.) };
	projection.scaling_mode = ScalingMode::Fixed { width: extent.x, height: extent.y };
	projection.scale = 1.0;
	let view = spawn_skill_map_view(
		commands,
		images,
		tiles,
		spec,
		member,
		-2 - stack_index as isize,
		projection,
		(SkillMapViewportCamera, SkillMapBackdrop { kind: spec.kind }),
	);
	let camera = view.camera;
	let layer = render_layer(spec.id);

	let caption = spec.label.to_owned();
	let mut node = Entity::PLACEHOLDER;
	commands
		.spawn((
			Name::new(format!("skill-map-hud-{}", spec.label)),
			SkillMapHud,
			GameplayHud,
			spec.id,
			member,
			SkillMapOverlay::Collapsed.hud_node(),
			Visibility::Hidden,
			Pickable::IGNORE,
		))
		.with_children(|hud| {
			spawn_firearm_hud(hud, fonts, asset_server, member);
			node = spawn_map_frame(
				hud,
				overlays,
				fonts,
				asset_server,
				camera,
				view.image.clone(),
				spec,
				member,
				caption,
			);
		});

	if spec.category == SkillMapCategory::Map {
		commands.spawn((
			Name::new(format!("skill-map-cursor-{}", spec.label)),
			SkillMapCursor,
			spec.id,
			member,
			Mesh2d(tiles.cursor_mesh.clone()),
			MeshMaterial2d(tiles.cursor.clone()),
			Transform::from_xyz(0.0, 0.0, 1.0),
			layer,
		));
	}
	viewports.cameras.insert(spec.id, camera);
	viewports.nodes.insert(spec.id, node);
}

fn spawn_map_frame(
	parent: &mut ChildSpawnerCommands,
	overlays: &mut Assets<SkillMapOverlayMaterial>,
	fonts: &HudFonts,
	asset_server: &AssetServer,
	camera: Entity,
	image: Handle<Image>,
	spec: AuthoredMap,
	member: SkillMapMember,
	caption: String,
) -> Entity {
	parent
		.spawn((
			Name::new(format!("skill-map-viewport-{}", spec.label)),
			SkillMapViewport,
			spec.id,
			member,
			SkillMapOverlay::Collapsed.map_frame_node(),
			BorderColor::all(SkillMapOverlay::Collapsed.frame_border()),
			BackgroundColor(SkillMapOverlay::Collapsed.frame_fill()),
			Pickable::IGNORE,
		))
		.with_children(|frame| {
			frame.spawn((
				ViewportNode::new(camera),
				SkillMapLiveMap,
				spec.id,
				member,
				Node {
					position_type: PositionType::Absolute,
					left: Val::Px(FRAME_BORDER),
					right: Val::Px(FRAME_BORDER),
					top: Val::Px(FRAME_BORDER),
					bottom: Val::Px(FRAME_BORDER),
					border_radius: BorderRadius::all(Val::Px(FRAME_INNER_RADIUS)),
					..default()
				},
				Pickable::IGNORE,
			));
			let pane = spawn_overlay_pane(frame, overlays, image, member);
            if spec.category == SkillMapCategory::Map {
                frame.commands().entity(pane).with_children(|pane| {
                    pane.spawn((Node {
                        position_type: PositionType::Absolute,
                        bottom: px(18.),
                        width: percent(100.),
                        justify_content: JustifyContent::Center,
                        ..default()
                    }, Pickable::IGNORE)).with_children(|line| {
                        spawn_hud_text_card(line, (), |card| {
                            card.spawn((
                                Text::new(format!("Flick to a seal to cast {caption}    ·    Water resets the map")),
                                fonts.item(16.),
                                TextColor(HUD_INK),
                                Pickable::IGNORE,
                            ));
                        });
                    });
                });
            }
			frame.spawn((
				SkillMapCollapsedChrome,
				ImageNode::new(asset_server.load("hud/inlay/chart.png")),
				Node {
					position_type: PositionType::Absolute,
					top: px(0.),
					left: px(0.),
					width: percent(100.),
					height: percent(100.),
					..default()
				},
				Pickable::IGNORE,
			));
			frame
				.spawn((
					SkillMapCollapsedChrome,
					Node {
						position_type: PositionType::Absolute,
						top: px(8.),
						left: Val::Px(8.0),
						right: Val::Px(8.0),
						justify_content: JustifyContent::Center,
						..default()
					},
					Pickable::IGNORE,
				))
				.with_children(|slot| {
					let mark = match spec.category {
						SkillMapCategory::Feed => "rockadder-feed".to_owned(),
						SkillMapCategory::Map => spec.kind.label().to_ascii_lowercase(),
					};
					spawn_hud_text_card(slot, SkillMapLabel, |card| {
						card.spawn((
							ImageNode::new(asset_server.load(format!("skill-map/{mark}.png"))),
							Node { width: px(22.), height: px(22.), ..default() },
							Pickable::IGNORE,
						));
						card.spawn((
							Text::new(caption),
							fonts.item(HUD_TEXT_CARD_FACE_PX),
							TextColor(HUD_INK),
							Pickable::IGNORE,
						));
					});
				});
			if spec.category == SkillMapCategory::Feed {
				crate::feed_view::spawn_feed_status(frame, fonts, member);
			}
			frame
				.spawn((
					SkillMapCollapsedChrome,
					Node {
						position_type: PositionType::Absolute,
						bottom: px(8.),
						left: Val::Px(8.0),
						right: Val::Px(8.0),
						justify_content: JustifyContent::Center,
						..default()
					},
					Pickable::IGNORE,
				))
				.with_children(|slot| {
					spawn_prompt_chip(slot, fonts, asset_server, SKILL_MAP_RB_ICON, "Steer", ());
				});
		})
		.id()
}

fn spawn_firearm_hud(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	asset_server: &AssetServer,
	member: SkillMapMember,
) {
	parent
		.spawn((
			Name::new("skill-map-firearm-hud"),
			SkillMapFirearmHud,
			GameplayHud,
			member,
			SkillMapOverlay::Collapsed.firearm_node(),
			SkillMapOverlay::Collapsed.firearm_z(),
			ImageNode::new(asset_server.load("hud/inlay/weapon.png")),
			hud_glass_stroke(false),
			Visibility::Hidden,
			Pickable::IGNORE,
		))
		.with_children(|stack| {
			stack.spawn((
				SkillMapFirearmName,
				member,
				Text::new(""),
				fonts.item(HUD_TEXT_CARD_FACE_PX),
				TextColor(menu_components::theme::PAPER_INK),
				TextLayout::no_wrap(),
				Node { max_width: px(169), overflow: Overflow::clip(), ..default() },
				Pickable::IGNORE,
			));
			spawn_firearm_silhouette(stack, asset_server);
			spawn_grenade_silhouette(stack);
			stack
				.spawn((
					Node {
						flex_direction: FlexDirection::Row,
						align_items: AlignItems::Center,
						column_gap: Val::Px(10.0),
						..default()
					},
					Pickable::IGNORE,
				))
				.with_children(|row| {
					spawn_prompt_chip(
						row,
						fonts,
						asset_server,
						SKILL_MAP_RT_ICON,
						"Fire",
						SkillMapWeaponAction,
					);
					spawn_prompt_chip(row, fonts, asset_server, SKILL_MAP_Y_ICON, "Switch", ());
				});
		});
}

fn spawn_prompt_chip(
	parent: &mut ChildSpawnerCommands,
	fonts: &HudFonts,
	asset_server: &AssetServer,
	icon: &'static str,
	label: &str,
	extra: impl Bundle,
) {
	let on_map = icon == SKILL_MAP_RB_ICON;
	let ink = if on_map { HUD_INK } else { menu_components::theme::PAPER_INK };
	let draw = |card: &mut ChildSpawnerCommands| {
		card.spawn((
			ImageNode { image: asset_server.load(icon), color: ink, ..default() },
			Node {
				width: Val::Px(PROMPT_ICON_PX),
				height: Val::Px(PROMPT_ICON_PX),
				flex_shrink: 0.0,
				..default()
			},
			Pickable::IGNORE,
		));
		card.spawn((
			Text::new(label),
			fonts.item(HUD_TEXT_CARD_FACE_PX),
			TextColor(ink),
			Pickable::IGNORE,
			extra,
		));
	};
	if on_map {
		spawn_hud_text_card(parent, (), draw);
	} else {
		parent
			.spawn((
				Node { align_items: AlignItems::Center, column_gap: px(3), ..default() },
				Pickable::IGNORE,
			))
			.with_children(draw);
	}
}

fn spawn_firearm_silhouette(parent: &mut ChildSpawnerCommands, asset_server: &AssetServer) {
	parent
		.spawn((
			SkillMapFirearmSilhouette,
			weapon_icon_slot(),
			Visibility::Inherited,
			Pickable::IGNORE,
		))
		.with_children(|gun| {
			// Layer both images in the same slot. A hidden camera capture
			// still occupies space in a flex row and clips the fallback.
			gun.spawn((
				SkillMapFirearmSilhouettePlaceholder,
				ImageNode {
					image: asset_server.load("skill-map/firearm.png"),
					color: FIREARM_SILHOUETTE,
					..default()
				},
				Node { width: percent(80.), aspect_ratio: Some(480. / 168.), ..default() },
				Pickable::IGNORE,
			));
			gun.spawn((
				SkillMapFirearmSilhouetteImage,
				ImageNode { color: FIREARM_SILHOUETTE, ..default() },
				Node {
					position_type: PositionType::Absolute,
					width: percent(100.),
					height: percent(100.),
					..default()
				},
				Visibility::Hidden,
				Pickable::IGNORE,
			));
		});
}

fn spawn_grenade_silhouette(parent: &mut ChildSpawnerCommands) {
	parent
		.spawn((
			SkillMapGrenadeSilhouette,
			{
				let mut slot = weapon_icon_slot();
				slot.display = Display::None;
				slot
			},
			Visibility::Hidden,
			Pickable::IGNORE,
		))
		.with_children(|slot| {
			slot.spawn((
				Node {
					width: Val::Px(GRENADE_SILHOUETTE_PX),
					height: Val::Px(GRENADE_SILHOUETTE_PX),
					justify_content: JustifyContent::FlexEnd,
					align_items: AlignItems::Center,
					overflow: Overflow::clip(),
					..default()
				},
				Pickable::IGNORE,
			))
			.with_children(|orb| {
				orb.spawn((
					SkillMapGrenadePlaceholder,
					Node {
						width: Val::Percent(100.0),
						height: Val::Percent(100.0),
						justify_content: JustifyContent::FlexEnd,
						align_items: AlignItems::Center,
						overflow: Overflow::clip(),
						border: UiRect::all(Val::Px(GRENADE_SILHOUETTE_STROKE)),
						border_radius: BorderRadius::all(Val::Px(GRENADE_SILHOUETTE_PX)),
						..default()
					},
					BorderColor::all(HUD_INK),
					Pickable::IGNORE,
				))
				.with_children(|circle| {
					circle.spawn((
						SkillMapGrenadeChargeFill,
						Node {
							width: Val::Percent(100.0),
							height: Val::Percent(100.0),
							border_radius: BorderRadius::all(Val::Px(GRENADE_SILHOUETTE_PX)),
							..default()
						},
						BackgroundColor(HUD_INK),
						Pickable::IGNORE,
					));
				});
				orb.spawn((
					SkillMapGrenadeSilhouetteImage,
					ImageNode { color: FIREARM_SILHOUETTE, ..default() },
					Node {
						position_type: PositionType::Absolute,
						width: Val::Percent(100.0),
						height: Val::Percent(100.0),
						..default()
					},
					Visibility::Hidden,
					Pickable::IGNORE,
				));
				orb.spawn((
					SkillMapGrenadeChargeImage,
					Node {
						position_type: PositionType::Absolute,
						left: Val::Px(0.0),
						right: Val::Px(0.0),
						bottom: Val::Px(0.0),
						width: Val::Percent(100.0),
						height: Val::Percent(100.0),
						overflow: Overflow::clip(),
						..default()
					},
					Visibility::Hidden,
					Pickable::IGNORE,
				))
				.with_children(|clip| {
					clip.spawn((
						SkillMapGrenadeChargeGlyph,
						ImageNode { color: HUD_INK, ..default() },
						Node {
							position_type: PositionType::Absolute,
							left: Val::Px(0.0),
							bottom: Val::Px(0.0),
							width: Val::Percent(100.0),
							height: Val::Px(GRENADE_SILHOUETTE_PX),
							..default()
						},
						Pickable::IGNORE,
					));
				});
			});
		});
}

pub fn sync_viewport_chrome(
	enabled: Res<SkillMapEnabled>,
	users: Query<(&SkillMapUser, &SkillMapHeld)>,
	mut huds: Query<
		(&SkillMapMember, &mut Visibility),
		(
			With<SkillMapHud>,
			Without<SkillMapFirearmHud>,
			Without<SkillMapFirearmSilhouette>,
			Without<SkillMapFirearmSilhouetteImage>,
			Without<SkillMapGrenadeSilhouette>,
			Without<SkillMapGrenadeSilhouetteImage>,
			Without<SkillMapGrenadeChargeImage>,
		),
	>,
	mut nodes: Query<
		(&SkillMapMember, &mut BorderColor, &mut BackgroundColor),
		(With<SkillMapViewport>, Without<SkillMapHud>, Without<SkillMapGrenadeChargeFill>),
	>,
) {
	for (_, mut visibility) in &mut huds {
		*visibility = gameplay_hud_visibility(enabled.0);
	}
	if !enabled.0 {
		return;
	}
	for (member, mut border, mut background) in &mut nodes {
		let held = users.iter().any(|(user, held)| user.maps == member.session && held.0);
		if held {
			*border = hud_glass_stroke(true);
			background.0 = Color::srgba(0.0, 0.0, 0.0, 0.0);
		} else {
			*border = hud_glass_stroke(false);
			background.0 = Color::srgba(0.06, 0.05, 0.04, 0.45);
		}
	}
}

pub fn sync_firearm_chrome(
	users: Query<(Entity, Option<&InventoryUser>), With<SkillMapUser>>,
	held: Query<&SkillMapHeld>,
	bags: Query<&Inventory>,
	icons: Option<Res<ItemIconCache>>,
	members: Query<&SkillMapMember, With<SkillMapFirearmHud>>,
	mut blocks: Query<
		(&SkillMapMember, &mut Visibility, &mut BorderColor),
		(
			With<SkillMapFirearmHud>,
			Without<SkillMapHud>,
			Without<SkillMapFirearmSilhouette>,
			Without<SkillMapFirearmSilhouetteImage>,
			Without<SkillMapGrenadeSilhouette>,
			Without<SkillMapGrenadeSilhouetteImage>,
			Without<SkillMapGrenadeChargeImage>,
		),
	>,
	mut names: Query<(&SkillMapMember, &mut Text), With<SkillMapFirearmName>>,
	mut guns: Query<
		(&mut Node, &mut Visibility),
		(
			With<SkillMapFirearmSilhouette>,
			Without<SkillMapHud>,
			Without<SkillMapFirearmHud>,
			Without<SkillMapFirearmSilhouetteImage>,
			Without<SkillMapGrenadeSilhouette>,
			Without<SkillMapGrenadeSilhouetteImage>,
			Without<SkillMapGrenadeChargeImage>,
			Without<SkillMapFirearmSilhouettePlaceholder>,
		),
	>,
	mut placeholders: Query<
		&mut Node,
		(
			With<SkillMapFirearmSilhouettePlaceholder>,
			Without<SkillMapFirearmSilhouette>,
			Without<SkillMapGrenadePlaceholder>,
			Without<SkillMapGrenadeChargeFill>,
			Without<SkillMapGrenadeChargeImage>,
		),
	>,
	mut silhouettes: Query<
		(&mut ImageNode, &mut Visibility),
		(
			With<SkillMapFirearmSilhouetteImage>,
			Without<SkillMapHud>,
			Without<SkillMapFirearmHud>,
			Without<SkillMapFirearmSilhouette>,
			Without<SkillMapGrenadeSilhouette>,
			Without<SkillMapGrenadeSilhouetteImage>,
			Without<SkillMapGrenadeChargeImage>,
			Without<SkillMapGrenadeChargeGlyph>,
		),
	>,
	mut actions: Query<&mut Text, (With<SkillMapWeaponAction>, Without<SkillMapFirearmName>)>,
) {
	for (member, mut visibility, mut border) in &mut blocks {
		let name = primary_weapon_name(member.user, &users, &bags);
		*visibility = gameplay_hud_visibility(name.is_some());
		let live = held.get(member.user).is_ok_and(|held| held.0);
		let stroke = hud_glass_stroke(live);
		if *border != stroke {
			*border = stroke;
		}
	}
	for (member, mut text) in &mut names {
		text.0 = primary_weapon_name(member.user, &users, &bags).unwrap_or_default();
	}
	let Some(member) = members.iter().next() else {
		return;
	};
	let weapon = primary_weapon(member.user, &users, &bags);
	let grenade = weapon.and_then(grenade_charge);
	let show_orb = grenade.is_some();
	let silhouette =
		weapon.and_then(|item| icons.as_ref().and_then(|cache| cache.silhouette_for_item(item)));
	let gun_icon = if show_orb { None } else { silhouette };
	for (mut node, mut visibility) in &mut guns {
		node.display = weapon_slot_display(!show_orb);
		*visibility = if show_orb { Visibility::Hidden } else { Visibility::Inherited };
	}
	for mut node in &mut placeholders {
		node.display = if show_orb || gun_icon.is_some() { Display::None } else { Display::Flex };
	}
	for (mut image, mut visibility) in &mut silhouettes {
		if let Some(handle) = gun_icon.as_ref() {
			image.image = handle.clone();
			image.color = FIREARM_SILHOUETTE;
			*visibility = Visibility::Inherited;
		} else {
			*visibility = Visibility::Hidden;
		}
	}
	let verb = if show_orb { "Throw" } else { "Fire" };
	for mut text in &mut actions {
		if text.0 != verb {
			text.0 = verb.to_string();
		}
	}
}

pub fn sync_grenade_chrome(
	users: Query<(Entity, Option<&InventoryUser>), With<SkillMapUser>>,
	bags: Query<&Inventory>,
	icons: Option<Res<ItemIconCache>>,
	members: Query<&SkillMapMember, With<SkillMapFirearmHud>>,
	mut orbs: Query<
		(&mut Node, &mut Visibility),
		(
			With<SkillMapGrenadeSilhouette>,
			Without<SkillMapHud>,
			Without<SkillMapFirearmHud>,
			Without<SkillMapFirearmSilhouette>,
			Without<SkillMapFirearmSilhouetteImage>,
			Without<SkillMapGrenadeSilhouetteImage>,
			Without<SkillMapGrenadeChargeImage>,
			Without<SkillMapGrenadePlaceholder>,
			Without<SkillMapGrenadeChargeFill>,
		),
	>,
	mut placeholders: Query<
		&mut Node,
		(
			With<SkillMapGrenadePlaceholder>,
			Without<SkillMapGrenadeSilhouette>,
			Without<SkillMapFirearmSilhouettePlaceholder>,
			Without<SkillMapGrenadeChargeFill>,
			Without<SkillMapGrenadeChargeImage>,
		),
	>,
	mut images: Query<
		(&mut ImageNode, &mut Visibility),
		(
			With<SkillMapGrenadeSilhouetteImage>,
			Without<SkillMapHud>,
			Without<SkillMapFirearmHud>,
			Without<SkillMapFirearmSilhouette>,
			Without<SkillMapFirearmSilhouetteImage>,
			Without<SkillMapGrenadeChargeImage>,
			Without<SkillMapGrenadeChargeGlyph>,
			Without<SkillMapGrenadeSilhouette>,
		),
	>,
	mut charge_clips: Query<
		(&mut Node, &mut Visibility, &Children),
		(
			With<SkillMapGrenadeChargeImage>,
			Without<SkillMapHud>,
			Without<SkillMapFirearmHud>,
			Without<SkillMapFirearmSilhouette>,
			Without<SkillMapFirearmSilhouetteImage>,
			Without<SkillMapGrenadeSilhouetteImage>,
			Without<SkillMapGrenadePlaceholder>,
			Without<SkillMapGrenadeChargeFill>,
			Without<SkillMapGrenadeSilhouette>,
			Without<SkillMapFirearmSilhouettePlaceholder>,
		),
	>,
	mut charge_glyphs: Query<
		&mut ImageNode,
		(
			With<SkillMapGrenadeChargeGlyph>,
			Without<SkillMapFirearmSilhouetteImage>,
			Without<SkillMapGrenadeSilhouetteImage>,
		),
	>,
	mut fills: Query<
		(&mut Node, &mut BackgroundColor),
		(
			With<SkillMapGrenadeChargeFill>,
			Without<SkillMapViewport>,
			Without<SkillMapGrenadeSilhouette>,
			Without<SkillMapGrenadePlaceholder>,
			Without<SkillMapGrenadeChargeImage>,
			Without<SkillMapFirearmSilhouettePlaceholder>,
		),
	>,
) {
	let Some(member) = members.iter().next() else {
		return;
	};
	let weapon = primary_weapon(member.user, &users, &bags);
	let grenade = weapon.and_then(grenade_charge);
	let show_orb = grenade.is_some();
	let charge_icon = show_orb
		.then_some(weapon)
		.flatten()
		.and_then(|item| icons.as_ref().and_then(|cache| cache.silhouette_for_item(item)));
	for (mut node, mut visibility) in &mut orbs {
		node.display = weapon_slot_display(show_orb);
		*visibility = if show_orb { Visibility::Inherited } else { Visibility::Hidden };
	}
	for mut node in &mut placeholders {
		node.display =
			if show_orb && charge_icon.is_none() { Display::Flex } else { Display::None };
	}
	for (mut image, mut visibility) in &mut images {
		if let Some(handle) = charge_icon.as_ref() {
			image.image = handle.clone();
			image.color = FIREARM_SILHOUETTE;
			*visibility = Visibility::Inherited;
		} else {
			*visibility = Visibility::Hidden;
		}
	}
	for (mut node, mut visibility, children) in &mut charge_clips {
		if let (Some(handle), Some(progress)) = (charge_icon.as_ref(), grenade) {
			for child in children.iter() {
				if let Ok(mut image) = charge_glyphs.get_mut(child) {
					image.image = handle.clone();
					image.color = if progress >= 1.0 - 1e-3 {
						HUD_INK
					} else {
						HUD_INK.with_alpha(0.55 + 0.45 * progress)
					};
				}
			}
			node.height = Val::Percent((progress * 100.0).clamp(0.0, 100.0));
			*visibility = Visibility::Inherited;
		} else {
			*visibility = Visibility::Hidden;
		}
	}
	if let Some(progress) = grenade {
		for (mut node, mut fill) in &mut fills {
			node.height = Val::Percent((progress * 100.0).clamp(0.0, 100.0));
			fill.0 = if progress >= 1.0 - 1e-3 {
				HUD_INK
			} else {
				HUD_INK.with_alpha(0.55 + 0.45 * progress)
			};
		}
	}
}

fn primary_weapon<'a>(
	user: Entity,
	users: &'a Query<(Entity, Option<&InventoryUser>), With<SkillMapUser>>,
	bags: &'a Query<&Inventory>,
) -> Option<&'a InventoryItem> {
	let (_, inventory) = users.iter().find(|(entity, _)| *entity == user)?;
	bags.get(inventory?.bag).ok()?.primary_weapon()
}

fn primary_weapon_name(
	user: Entity,
	users: &Query<(Entity, Option<&InventoryUser>), With<SkillMapUser>>,
	bags: &Query<&Inventory>,
) -> Option<String> {
	Some(primary_weapon(user, users, bags)?.name())
}

fn grenade_charge(item: &InventoryItem) -> Option<f32> {
	let InventoryItem::Grenade { stats, recharge, .. } = item else {
		return None;
	};
	if stats.recharge <= 1e-4 {
		return Some(1.0);
	}
	Some((1.0 - recharge.remaining / stats.recharge).clamp(0.0, 1.0))
}

type TrackedCameras<'w, 's> = Query<
	'w,
	's,
	(&'static SkillMapId, &'static SkillMapMember, &'static Transform),
	(With<SkillMapViewportCamera>, Without<SkillMapCursor>, Changed<Transform>),
>;

type TrackedCursors<'w, 's> = Query<
	'w,
	's,
	(&'static SkillMapId, &'static SkillMapMember, &'static mut Transform),
	(With<SkillMapCursor>, Without<SkillMapViewportCamera>),
>;

pub fn track_cursors(cameras: TrackedCameras, mut cursors: TrackedCursors) {
	for (map, camera_member, camera) in &cameras {
		for (cursor_map, cursor_member, mut cursor) in &mut cursors {
			if cursor_map.0 == map.0 && cursor_member.session == camera_member.session {
				cursor.translation.x = camera.translation.x;
				cursor.translation.y = camera.translation.y;
			}
		}
	}
}

pub fn spawn_debraid(
	commands: &mut Commands,
	fonts: Option<&HudFonts>,
	session: &SkillMapSession,
	id: SkillMapId,
	secs: f32,
) {
	let Some(node) = session.nodes.get(&id).copied() else {
		return;
	};
	commands.entity(node).with_children(|parent| {
		parent
			.spawn((
				DebraidOverlay,
				Debraid::new(secs),
				id,
				Node {
					position_type: PositionType::Absolute,
					left: Val::Px(FRAME_BORDER),
					right: Val::Px(FRAME_BORDER),
					top: Val::Px(FRAME_BORDER),
					bottom: Val::Px(FRAME_BORDER),
					border_radius: BorderRadius::all(Val::Px(FRAME_INNER_RADIUS)),
					justify_content: JustifyContent::Center,
					align_items: AlignItems::Center,
					overflow: Overflow::clip(),
					..default()
				},
				BackgroundColor(Debraid::overlay_fill(DEBRAID_OVERLAY_ALPHA)),
				Pickable::IGNORE,
			))
			.with_children(|overlay| {
				let font =
					fonts.map(|fonts| fonts.header(PANEL_BLOCK_FONT_SIZE)).unwrap_or(TextFont {
						font_size: FontSize::Px(PANEL_BLOCK_FONT_SIZE),
						..default()
					});
				overlay.spawn((
					Text::new("DEBRAID"),
					font,
					TextColor(Color::WHITE),
					Pickable::IGNORE,
				));
			});
	});
}

pub fn tick_debraid(
	time: Res<Time>,
	mut commands: Commands,
	mut overlays: Query<
		(Entity, &mut Debraid, &mut BackgroundColor, &Children),
		With<DebraidOverlay>,
	>,
	mut labels: Query<&mut TextColor>,
) {
	let dt = time.delta_secs();
	for (entity, mut debraid, mut fill, children) in &mut overlays {
		debraid.remaining -= dt;
		if debraid.remaining <= 0.0 {
			commands.entity(entity).despawn();
			continue;
		}
		let alpha = debraid.fade_alpha();
		*fill = BackgroundColor(Debraid::overlay_fill(alpha));
		for child in children {
			if let Ok(mut color) = labels.get_mut(*child) {
				color.0 = Color::srgba(1.0, 1.0, 1.0, alpha);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::SkillMapEnabled;

	#[test]
	fn debraid_fades_in_from_black() {
		assert!((DEBRAID_OVERLAY_ALPHA - 1.0).abs() < 1e-5);
		let fill = Debraid::overlay_fill(DEBRAID_OVERLAY_ALPHA).to_srgba();
		assert!(fill.red < 0.02 && fill.green < 0.02 && fill.blue < 0.02);
		assert!((fill.alpha - 1.0).abs() < 1e-5);
		let mut fade = Debraid::new(2.0);
		assert!((fade.fade_alpha() - 1.0).abs() < 1e-5);
		fade.remaining = 1.0;
		assert!((fade.fade_alpha() - 0.5).abs() < 1e-5);
		fade.remaining = 0.0;
		assert_eq!(fade.fade_alpha(), 0.0);
	}

	#[test]
	fn unused_weapon_slot_leaves_the_layout() {
		assert_eq!(weapon_slot_display(false), Display::None);
		assert_eq!(weapon_slot_display(true), Display::Flex);
		assert_eq!(
			weapon_icon_slot().aspect_ratio,
			Some(
				FIREARM_SILHOUETTE_RESOLUTION.width as f32
					/ FIREARM_SILHOUETTE_RESOLUTION.height as f32
			)
		);
	}

	#[test]
	fn chrome_and_track_queries_are_disjoint() {
		let mut app = App::new();
		app.add_plugins(MinimalPlugins)
			.init_resource::<SkillMapEnabled>()
			.init_resource::<crate::SkillMapOverlayEnabled>()
			.add_message::<crate::SkillMapOverlayCue>()
			.add_systems(
				Update,
				(
					sync_viewport_chrome,
					crate::overlay::sync_skill_map_overlay,
					sync_firearm_chrome,
					sync_grenade_chrome,
					track_cursors,
					tick_debraid,
				),
			);
		app.update();
	}

	#[test]
	fn kenney_steer_and_fire_icons_are_in_the_asset_tree() {
		let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
		assert!(root.join(SKILL_MAP_RB_ICON).is_file());
		assert!(root.join(SKILL_MAP_RT_ICON).is_file());
		assert!(root.join(SKILL_MAP_Y_ICON).is_file());
	}

	#[test]
	fn primary_weapon_label_is_the_hashed_name() {
		use character_items::{FirearmMesh, Inventory, InventoryItem};

		let mut bag = Inventory::default();
		bag.items.push(InventoryItem::firearm(FirearmMesh::Bullpup));
		bag.weapons.push(0);
		assert_eq!(bag.primary_weapon().map(InventoryItem::name), Some(bag.items[0].name()));
		assert!(bag.primary_weapon().is_some());
	}

	#[test]
	fn firearm_hud_keeps_placeholder_until_silhouette_is_ready() {
		use character_items::{FirearmMesh, InventoryItem};

		let item = InventoryItem::firearm(FirearmMesh::Bullpup);
		let cache = ItemIconCache::default();
		assert!(cache.silhouette_for_item(&item).is_none());
		assert!(item.capture_id_label().is_some());
	}

	#[test]
	fn grenade_charge_fills_as_recharge_elapses() {
		use character_items::{GrenadeRecharge, GrenadeSpec, GrenadeStats, InventoryItem};

		let stats = GrenadeStats::standard();
		let ready = InventoryItem::Grenade {
			spec: GrenadeSpec::standard(),
			stats,
			recharge: GrenadeRecharge { remaining: 0.0 },
		};
		let half = InventoryItem::Grenade {
			spec: GrenadeSpec::standard(),
			stats,
			recharge: GrenadeRecharge { remaining: stats.recharge * 0.5 },
		};
		assert!((grenade_charge(&ready).unwrap() - 1.0).abs() < 1e-4);
		assert!((grenade_charge(&half).unwrap() - 0.5).abs() < 1e-4);
		assert!(grenade_charge(&InventoryItem::firearm(character_items::FirearmMesh::Bullpup))
			.is_none());
	}
}
