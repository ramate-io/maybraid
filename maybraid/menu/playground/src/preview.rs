//! Live character preview driven by [`CharacterMenuState`].

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, RenderTarget};
use bevy::ecs::system::SystemParam;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::scene::prelude::bsn;
use bevy::ui::widget::ViewportNode;
use bevy::window::PrimaryWindow;
use character_creation_menus::{CharacterMenu, ConceptSpecies, MenuEvent};
#[cfg(test)]
use character_items::InventoryItem;
use character_items::{ClothingHost, ClothingMesh, FirearmSpec, ItemColor};
use character_persist::{CharacterId, SaveRoot};
use character_ui_menu::{CameraFocus, FocusRig};
use characters::{
	add_character_components_host, character_bounds, ActiveRigPose, AnimRef, AnimRefRoot,
	ApplyTerrainPitch, BoneMap, CharacterComponents, CharacterHostSystems, CharacterMembers,
	CharacterRig, CharacterRigRole, ClothingLayer, ComponentsOnly, Layers, PartNode,
	ResolvedPoseApplied, RigBindScales, SocketRefApplied, SocketRefRoot,
};
use characters_playground::CameraController;
use firearm_user::GeneratedFirearm;
use firearms_components::{
	add_firearm_components_host, firearm_bounds, firearm_preview_camera, spawn_firearm_components,
	FirearmComponentsPlugin, FirearmRoot,
};
use grenades::{grenade_material, grenade_mesh, GrenadeMaterial, GrenadeMaterialPlugin};
use lod::lod_ref::LodRef;
use lod::scene::LodScene;
use lod::scene::LodSceneLevel;
use maybraid_character_ui_menu_renderer::CharacterMenuEvent;
use maybraid_character_ui_menu_renderer::InventoryCharacterPreviewSlot;
use menu_components::{
	MenuModalId, MenuModalStack, RotaryPortrait, TextMenuInputLock, CHARACTER_PANEL_WIDTH,
	DESCRIPTION_PANE_LEFT_PERCENT,
};
use menu_screens::{
	GalleryScreen, HomeScreen, SpinRevealCurrent, SpinRevealScreen, SpinRevealSystems,
};

use crate::character::{CharacterMenuState, CharacterScreen};
use crate::session::{sync_gallery_lineup_roster, ActiveCharacter, CharacterEditorReturn};
use crate::weapon_gallery::{RequestShowWeapons, WeaponGalleryScreen};

#[derive(Component)]
pub struct CharacterPreviewRoot;

/// Menu inspect orb for a starter grenade. Realized after spawn so [`Assets`]
/// can own the mesh / material.
#[derive(Component)]
struct GrenadePreview;

/// Menu-playground key / fill lights. Composed applications can put these on
/// the same render layer as [`CharacterPreviewRoot`].
#[derive(Component)]
pub struct CharacterPreviewLight;

/// One saved character painted into a rotary portrait slot. Session plugin
/// keeps the roster in sync so tests can count figures without the 3D plugin.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[require(Transform, Visibility)]
pub struct GalleryLineupFigure {
	pub id: CharacterId,
	pub ordinal: usize,
	pub count: usize,
}

#[derive(Component, Clone, Copy, Debug)]
struct GalleryPortraitCamera {
	ordinal: usize,
}

#[derive(Component, Clone, Copy, Debug)]
struct GalleryPortraitLight;

/// Off-screen booth cameras must not participate in the live preview framing.
const GALLERY_PORTRAIT_LAYER_BASE: usize = 24;
const GALLERY_PORTRAIT_SPACING: f32 = 12.0;
const GALLERY_PORTRAIT_ORIGIN_X: f32 = 80.0;
const GALLERY_MIN_DISTANCE: f32 = 4.65;
const GALLERY_PORTRAIT_FOV: f32 = 0.48;
/// Approximate visible area of the standing portrait after its caption.
const GALLERY_PORTRAIT_ASPECT: f32 = 276.0 / 335.0;

fn gallery_portrait_layer(ordinal: usize) -> RenderLayers {
	RenderLayers::layer(GALLERY_PORTRAIT_LAYER_BASE + ordinal)
}

fn gallery_portrait_origin(ordinal: usize) -> Vec3 {
	Vec3::new(GALLERY_PORTRAIT_ORIGIN_X + ordinal as f32 * GALLERY_PORTRAIT_SPACING, 0.0, 0.0)
}

fn gallery_portrait_image() -> Image {
	Image::new_target_texture(1, 1, TextureFormat::Bgra8UnormSrgb, None)
}

/// Fit a side-on portrait at the center of the preview bounds
/// so wide meshes (Brodler arms) stay inside the slot; taller species pull back.
fn gallery_portrait_transform(origin: Vec3, min: Vec3, max: Vec3) -> Transform {
	let height = (max.y - min.y).max(0.4);
	let width = (max.x - min.x).max(max.z - min.z).max(0.4);
	// The root is at the capsule midpoint, not at the feet.
	let look = (min + max) * 0.5;
	let half_v = (GALLERY_PORTRAIT_FOV * 0.5).tan();
	let dist_h = height * 1.06 / (2.0 * half_v);
	let dist_w = width * 1.08 / (2.0 * half_v * GALLERY_PORTRAIT_ASPECT);
	let dist = dist_h.max(dist_w).max(GALLERY_MIN_DISTANCE);
	let eye = look + Vec3::new(dist * 0.14, 0.0, dist);
	Transform::from_translation(origin + eye).looking_at(origin + look, Vec3::Y)
}

fn is_lineup_preview(
	entity: Entity,
	child_of: &Query<&ChildOf>,
	figures: &Query<(Entity, &GalleryLineupFigure, Option<&Children>)>,
) -> bool {
	std::iter::once(entity)
		.chain(child_of.iter_ancestors(entity))
		.any(|ancestor| figures.get(ancestor).is_ok())
}

#[derive(Resource, Default)]
struct PreviewSyncState {
	kin: Option<characters::kin::KinRecipe>,
	key: String,
	species: Option<ConceptSpecies>,
	anim: Option<AnimRef>,
}

/// Menu preview vertical FOV; gameplay leaves its own hip / ADS FOV on the
/// shared world camera.
const PREVIEW_FOV: f32 = CameraFocus::BODY_PREVIEW_FOV;
const ORBIT_YAW_SPEED: f32 = 2.4;
const ORBIT_PITCH_SPEED: f32 = 1.6;
/// Elevation cap so the orbit never reaches the `looking_at` up-vector pole.
const ORBIT_ELEVATION_LIMIT: f32 = 1.3;

#[derive(Resource, Default)]
struct PendingCameraFocus {
	focus: Option<CameraFocus>,
	frame: Option<FocusFrame>,
	/// Keep the last laid-out rectangle through inventory page rebuilds.
	inventory_frame: Option<InventoryPreviewFrame>,
	/// Garment reveals have no rig; offsets are world space around the origin.
	world_space: bool,
	orbit: PreviewOrbit,
	waiting: Option<FocusWait>,
}

#[derive(Resource, Default)]
struct PreviewMouseOrbitState {
	dragging: bool,
}

impl PendingCameraFocus {
	/// Re-frame and snap the orbit home only when the framed part changes.
	fn set_focus(&mut self, focus: CameraFocus) {
		if self.focus == Some(focus) {
			return;
		}
		self.focus = Some(focus);
		self.frame = None;
		self.orbit = PreviewOrbit::default();
		// Hull-fit body offsets are already in preview-root space.
		self.world_space = focus.rig == FocusRig::Body && focus.socket == "root";
	}

	fn clear(&mut self) {
		*self = Self::default();
	}
}

/// Right-stick swing around the framed look-at point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PreviewOrbit {
	yaw: f32,
	pitch: f32,
}

impl PreviewOrbit {
	fn steer(&mut self, stick: Vec2, dt: f32) {
		self.yaw = (self.yaw - stick.x * ORBIT_YAW_SPEED * dt).rem_euclid(TAU);
		self.pitch -= stick.y * ORBIT_PITCH_SPEED * dt;
	}

	/// Rotate the look-at → camera offset. Pitch is clamped against the framed
	/// elevation so the swing stops short of straight up or down.
	fn swing(&mut self, offset: Vec3) -> Vec3 {
		let radius = offset.length();
		if radius < 1e-4 {
			return offset;
		}
		let azimuth = offset.x.atan2(offset.z);
		let elevation = (offset.y / radius).clamp(-1.0, 1.0).asin();
		let low = (-ORBIT_ELEVATION_LIMIT - elevation).min(0.0);
		let high = (ORBIT_ELEVATION_LIMIT - elevation).max(0.0);
		self.pitch = self.pitch.clamp(low, high);
		let azimuth = azimuth + self.yaw;
		let elevation = elevation + self.pitch;
		Vec3::new(elevation.cos() * azimuth.sin(), elevation.sin(), elevation.cos() * azimuth.cos())
			* radius
	}
}

/// Framing captured once the focus rig is ready. The anchor's live position
/// is tracked; the offsets keep the rest-pose orientation so the camera does
/// not swing with the idle clip.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FocusFrame {
	anchor: Option<Entity>,
	look_delta: Vec3,
	camera_delta: Vec3,
}

impl FocusFrame {
	fn world(camera: Vec3, look_at: Vec3) -> Self {
		Self { anchor: None, look_delta: look_at, camera_delta: camera - look_at }
	}

	fn socketed(anchor: Entity, rotation: Quat, focus: CameraFocus) -> Self {
		let look_delta = rotation * focus.look_at_offset;
		Self {
			anchor: Some(anchor),
			look_delta,
			camera_delta: rotation * focus.camera_offset - look_delta,
		}
	}

	fn place(
		&self,
		orbit: &mut PreviewOrbit,
		transforms: &Query<&GlobalTransform>,
	) -> Option<(Transform, Vec3)> {
		let origin = match self.anchor {
			Some(anchor) => transforms.get(anchor).ok()?.translation(),
			None => Vec3::ZERO,
		};
		let look_at = origin + self.look_delta;
		let camera = look_at + orbit.swing(self.camera_delta);
		Some((Transform::from_translation(camera).looking_at(look_at, Vec3::Y), look_at))
	}
}

/// Why a rig focus has not framed yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FocusWait {
	/// No preview rig with the focus role.
	Rig,
	/// The socket bone has not been mapped on this rig yet.
	Socket(Entity),
	/// This rig's proportional pose has not been written yet.
	Pose(Entity),
	/// This rig is not parented onto its socket yet.
	Attach(Entity),
}

type FocusRigs<'w, 's> = Query<
	'w,
	's,
	(
		&'static CharacterRig,
		&'static BoneMap,
		&'static RigBindScales,
		&'static ActiveRigPose,
		Has<ResolvedPoseApplied>,
		Has<SocketRefRoot>,
		Has<SocketRefApplied>,
	),
>;

/// Preview rigs plus the hierarchy needed to resolve a socket's rest pose.
#[derive(SystemParam)]
struct FocusRigScene<'w, 's> {
	roots: Query<'w, 's, &'static CharacterMembers, With<CharacterPreviewRoot>>,
	rigs: FocusRigs<'w, 's>,
	kin: Query<
		'w,
		's,
		(&'static ChildOf, &'static characters::kin::KinAnimated, &'static GlobalTransform),
	>,
	parents: Query<'w, 's, &'static ChildOf>,
	locals: Query<'w, 's, &'static Transform, Without<Camera3d>>,
	transforms: Query<'w, 's, &'static GlobalTransform>,
}

/// Solve the perspective fit at each corner's own depth. Moving the
/// camera sideways to leave space for the panel makes the frustum
/// asymmetric, particularly at narrow aspect ratios.
fn editor_distance(corners: [Vec3; 8], view: Vec3, aspect: f32, width: f32) -> f32 {
	let right = Vec3::Y.cross(view).normalize_or(Vec3::X);
	let up = view.cross(right);
	let shift = creator_center(width) * 2. - 1.;
	let tan = (PREVIEW_FOV * 0.5).tan();
	let fill = 0.82;
	let horizontal = fill * (1. - shift.abs()).max(0.12);
	corners
		.into_iter()
		.map(|corner| {
			let depth = corner.dot(view);
			let x = corner.dot(right) / (tan * aspect) + shift * depth;
			let y = corner.dot(up) / tan;
			depth + (x.abs() / horizontal).max(y.abs() / fill)
		})
		.fold(0.25, f32::max)
}

impl FocusRigScene<'_, '_> {
	/// Fit the actual painted model to the space beside the panel. A legacy
	/// mouth socket can lie well behind the eyes of a long-faced traveler.
	fn fitted_frame(
		&self,
		head: bool,
		aspect: f32,
		width: f32,
		orbit: &mut PreviewOrbit,
	) -> Option<FocusFrame> {
		let (_, model, global) =
			self.kin.iter().find(|(parent, _, _)| self.roots.contains(parent.parent()))?;
		let (lo, hi) = model.preview_bounds(head);
		let look = global.transform_point((lo + hi) * 0.5);
		let direction = global
			.affine()
			.transform_vector3(Vec3::new(if head { 0.30 } else { 0.14 }, 0.045, 1.))
			.normalize_or(Vec3::Z);
		let view = orbit.swing(direction);
		let extent = (hi - lo) * 0.5;
		let corners = std::array::from_fn(|i| {
			let sign = |bit| if i & bit == 0 { 1. } else { -1. };
			global.affine().transform_vector3(extent * Vec3::new(sign(1), sign(2), sign(4)))
		});
		let distance = editor_distance(corners, view, aspect, width);
		Some(FocusFrame::world(look + direction * distance, look))
	}

	/// Waits until the focus rig and every rig above it are posed and
	/// socketed, so a head focus never frames a head still parked at the
	/// character origin.
	fn resolve(&self, focus: CameraFocus) -> Result<FocusFrame, FocusWait> {
		let role = match focus.rig {
			FocusRig::Body => CharacterRigRole::Body,
			FocusRig::Head => CharacterRigRole::Head,
		};
		for members in &self.roots {
			let Some((rig, bones, posed)) = members.iter().find_map(|member| {
				let (rig, bones, _, _, posed, ..) = self.rigs.get(member).ok()?;
				(rig.role == role).then_some((member, bones, posed))
			}) else {
				continue;
			};
			let anchor = match (focus.socket, bones.by_name.get(focus.socket)) {
				("root", _) => rig,
				(_, Some(bone)) => *bone,
				(_, None) if posed => rig,
				(_, None) => return Err(FocusWait::Socket(rig)),
			};
			let rest = self.rest_rotations(members);
			let rotation = self.rest_rotation(anchor, &rest)?;
			return Ok(FocusFrame::socketed(anchor, rotation, focus));
		}
		Err(FocusWait::Rig)
	}

	/// Head armatures carry none of the humanoid landmark bones, so the rigs
	/// pose pass never marks them; they have no proportional pose to wait on.
	fn awaits_pose(role: CharacterRigRole, posed: bool) -> bool {
		!posed && role != CharacterRigRole::Head
	}

	/// Bind rotation with the proportional pose offset, keyed by bone entity.
	fn rest_rotations(&self, members: &CharacterMembers) -> HashMap<Entity, Quat> {
		let mut rest = HashMap::new();
		for member in members.iter() {
			let Ok((_, bones, bind, pose, ..)) = self.rigs.get(member) else {
				continue;
			};
			for (name, bone) in &bones.by_name {
				if let Some(bind_rotation) = bind.rotations.get(name) {
					rest.insert(*bone, pose.pose.rotation_for_bone(name) * *bind_rotation);
				}
			}
		}
		rest
	}

	fn rest_rotation(
		&self,
		entity: Entity,
		rest: &HashMap<Entity, Quat>,
	) -> Result<Quat, FocusWait> {
		let mut rotation = Quat::IDENTITY;
		let mut current = Some(entity);
		while let Some(entity) = current {
			if let Ok((rig, _, _, _, posed, socketed, fulfilled)) = self.rigs.get(entity) {
				if Self::awaits_pose(rig.role, posed) {
					return Err(FocusWait::Pose(entity));
				}
				if socketed && !fulfilled {
					return Err(FocusWait::Attach(entity));
				}
			}
			let local = match rest.get(&entity) {
				Some(local) => *local,
				None => self.locals.get(entity).map_or(Quat::IDENTITY, |local| local.rotation),
			};
			rotation = local * rotation;
			current = self.parents.get(entity).ok().map(ChildOf::parent);
		}
		Ok(rotation.normalize())
	}
}

pub struct CharacterPreviewPlugin;

impl Plugin for CharacterPreviewPlugin {
	fn build(&self, app: &mut App) {
		add_character_components_host::<ClothingPreview>(app);
		add_character_components_host::<characters::kin::PlayerRig>(app);
		if !app.is_plugin_added::<FirearmComponentsPlugin>() {
			app.add_plugins(FirearmComponentsPlugin);
		}
		if !app.is_plugin_added::<GrenadeMaterialPlugin>() {
			app.add_plugins(GrenadeMaterialPlugin);
		}
		add_firearm_components_host::<GeneratedFirearm>(app);
		app.init_resource::<PreviewSyncState>()
			.init_resource::<PendingCameraFocus>()
			.init_resource::<PreviewMouseOrbitState>()
			.insert_resource(GlobalAmbientLight {
				color: Color::WHITE,
				brightness: 200.0,
				..default()
			})
			.add_systems(Startup, setup_lighting)
			.add_systems(PostUpdate, sync_sun_mural.before(TransformSystems::Propagate))
			.add_systems(
				Update,
				(
					sync_preview.after(SpinRevealSystems::Apply),
					// A category change can remove a just-streamed firearm. Flush
					// deferred membership and socket writes before retiring its rig.
					(fit_editor_firearm, fit_editor_blades)
						.chain()
						.after(sync_preview)
						.after(CharacterHostSystems::Fulfill)
						.after(CharacterHostSystems::Pose),
					realize_gallery_portraits.after(sync_preview).after(sync_gallery_lineup_roster),
					stamp_gallery_portrait_layers
						.after(realize_gallery_portraits)
						.after(CharacterHostSystems::Fulfill),
					realize_preview_grenades.after(sync_preview),
					stamp_preview_animation
						.after(sync_preview)
						.after(realize_gallery_portraits)
						.after(CharacterHostSystems::Membership)
						.before(characters::CharacterMotionSystems::Anim),
					queue_preview_camera_focus,
					steer_preview_orbit
						.after(queue_preview_camera_focus)
						.after(maybraid_controllers_core::PadDeliverySystems),
					steer_preview_mouse_orbit,
				),
			)
			.add_systems(
				PostUpdate,
				apply_preview_camera_focus
					.after(TransformSystems::Propagate)
					.after(bevy::ui::UiSystems::Layout),
			);
	}
}

// Normalized horizontal centers shared by the figure and its mosaic.
const HOME_CENTER: f32 = (DESCRIPTION_PANE_LEFT_PERCENT + 100.) * 0.005;

fn creator_center(width: f32) -> f32 {
	(width - CHARACTER_PANEL_WIDTH).max(1.) * 0.5 / width.max(1.)
}

/// A single unlit quad on the menu camera, behind the live model.
#[derive(Component)]
struct SunMural;

fn sync_sun_mural(
	inventory: Query<(), With<crate::character::CharacterInventoryViewport>>,
	mut commands: Commands,
	home: Query<(), With<HomeScreen>>,
	editor: Query<(), With<CharacterScreen>>,
	figures: Query<(), With<CharacterPreviewRoot>>,
	return_to: Option<Res<CharacterEditorReturn>>,
	cameras: Query<
		(Entity, &Projection, Option<&RenderLayers>),
		(With<Camera3d>, With<CameraController>),
	>,
	windows: Query<&Window, With<PrimaryWindow>>,
	mut murals: Query<(Entity, &mut Transform, &MeshMaterial3d<StandardMaterial>), With<SunMural>>,
	server: Res<AssetServer>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<StandardMaterial>>,
) {
	let title = !home.is_empty();
	let creator = !editor.is_empty() && !return_to.is_some_and(|r| r.uses_live_world_player());
	if !title && !creator {
		for (entity, ..) in &murals {
			commands.entity(entity).try_despawn();
		}
		return;
	}
	let (Ok((camera, projection, layers)), Ok(window)) = (cameras.single(), windows.single())
	else {
		return;
	};
	let Projection::Perspective(p) = projection else { return };
	let width = window.width().max(1.);
	let height = window.height().max(1.);
	let court = creator && !inventory.is_empty();
	let center = if court {
		width * 0.45
	} else if title {
		width * HOME_CENTER
	} else {
		width * creator_center(width)
	};
	let depth = 50.;
	let units = 2. * depth * (p.fov * 0.5).tan() / height;
	let size =
		(height * if court { 1.035 } else { 1.27 }).min(2. * center.min(width - center) * 1.2);
	let pose = Transform::from_xyz((center - width * 0.5) * units, 0., -depth)
		.with_scale(Vec3::splat(units * size));
	// A full-strength sun marks an empty roster. Glaze it down once
	// there's a character so its rays don't compete with clothing dyes.
	let tint = Color::WHITE.with_alpha(if title && figures.is_empty() {
		0.85
	} else if court {
		0.205
	} else if creator {
		0.10
	} else {
		0.14
	});
	if let Ok((_, mut transform, material)) = murals.single_mut() {
		if *transform != pose {
			*transform = pose;
		}
		if materials.get(&material.0).is_some_and(|m| m.base_color != tint) {
			if let Some(mut m) = materials.get_mut(&material.0) {
				m.base_color = tint;
			}
		}
		return;
	}
	commands.spawn((
		SunMural,
		ChildOf(camera),
		layers.cloned().unwrap_or_default(),
		Mesh3d(meshes.add(Rectangle::new(1., 1.))),
		MeshMaterial3d(materials.add(StandardMaterial {
			base_color: tint,
			base_color_texture: Some(server.load("menu/sun.png")),
			alpha_mode: AlphaMode::Blend,
			unlit: true,
			fog_enabled: false,
			..default()
		})),
		pose,
		bevy::light::NotShadowCaster,
		Pickable::IGNORE,
	));
}

fn setup_lighting(mut commands: Commands) {
	commands.spawn((
		CharacterPreviewLight,
		// The painted skins are unlit. Avoid allocating shadow cascades
		// while offscreen portrait cameras are being added and removed.
		DirectionalLight { illuminance: 10000.0, shadow_maps_enabled: false, ..default() },
		Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -PI / 4.0, PI / 4.0, 0.0)),
	));
	commands.spawn((
		CharacterPreviewLight,
		DirectionalLight { illuminance: 500.0, shadow_maps_enabled: false, ..default() },
		Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, PI / 4.0, -PI / 4.0, 0.0)),
	));
}

fn sync_preview(
	mut commands: Commands,
	screens: Query<Entity, With<CharacterScreen>>,
	spin_screens: Query<Entity, With<SpinRevealScreen>>,
	home: Query<Entity, With<HomeScreen>>,
	gallery: Query<Entity, With<GalleryScreen>>,
	weapons: Query<Entity, With<WeaponGalleryScreen>>,
	weapon_requests: Query<Entity, With<RequestShowWeapons>>,
	menu_state: Res<CharacterMenuState>,
	return_to: Option<Res<CharacterEditorReturn>>,
	spin: Option<Res<SpinRevealCurrent>>,
	active: Option<Res<ActiveCharacter>>,
	save_root: Option<Res<SaveRoot>>,
	mut sync: ResMut<PreviewSyncState>,
	mut pending: ResMut<PendingCameraFocus>,
	roots: Query<Entity, With<CharacterPreviewRoot>>,
) {
	if !weapons.is_empty() || !weapon_requests.is_empty() {
		clear_preview(&mut commands, &mut sync, &mut pending, &roots);
		return;
	}

	if return_to.is_some_and(|return_to| return_to.uses_live_world_player()) {
		clear_preview(&mut commands, &mut sync, &mut pending, &roots);
		return;
	}

	if !screens.is_empty() {
		let menu = &menu_state.0;
		if menu.species.value == ConceptSpecies::Braidman && menu.braidman.kin_editor {
			if let Some(recipe) = menu.braidman.kin {
				let recipe = recipe.fitted(&menu.braidman_config().clothing);
				if sync.key == "kin-editor" {
					if let Ok(root) = roots.single() {
						if sync.kin != Some(recipe) {
							commands.entity(root).insert(characters::kin::Assemble {
								recipe,
								hull: menu.locomotion_capsule(),
							});
							sync.kin = Some(recipe);
						}
						return;
					}
				}
				sync.kin = Some(recipe);
				respawn_from_menu(
					&mut commands,
					&mut sync,
					&mut pending,
					&roots,
					menu,
					"kin-editor".into(),
					true,
				);
				return;
			}
		}
		respawn_from_menu(
			&mut commands,
			&mut sync,
			&mut pending,
			&roots,
			&menu_state.0,
			format!("{:?}", menu_state.0),
			false,
		);
		return;
	}

	if !spin_screens.is_empty() {
		// Starter Kit paints the granted bag on the HUD. A live inspect
		// mesh plus camera would stack on those tiles.
		clear_preview(&mut commands, &mut sync, &mut pending, &roots);
		if let Some(spin) = spin {
			sync.key = format!("spin-gallery:{}", spin.items.len());
		}
		return;
	}

	if !gallery.is_empty() {
		sync.key = "gallery-lineup".into();
		sync.species = None;
		sync.anim = None;
		pending.clear();
		return;
	}

	if home.is_empty() {
		clear_preview(&mut commands, &mut sync, &mut pending, &roots);
		return;
	}

	let Some(active) = active else {
		clear_preview(&mut commands, &mut sync, &mut pending, &roots);
		return;
	};
	let Some(save_root) = save_root else {
		return;
	};
	let Some(menu) = menu_for_saved(&save_root, active.id) else {
		clear_preview(&mut commands, &mut sync, &mut pending, &roots);
		return;
	};
	respawn_from_menu(
		&mut commands,
		&mut sync,
		&mut pending,
		&roots,
		&menu,
		format!("active:{}", active.id.to_hex()),
		true,
	);
}

fn respawn_from_menu(
	commands: &mut Commands,
	sync: &mut PreviewSyncState,
	pending: &mut PendingCameraFocus,
	roots: &Query<Entity, With<CharacterPreviewRoot>>,
	menu: &CharacterMenu,
	key: String,
	force_focus: bool,
) {
	if sync.key == key && !roots.is_empty() {
		return;
	}
	let species = menu.species.value;
	let reframe = force_focus || pending.focus.is_none() || sync.species != Some(species);
	sync.key = key;
	sync.species = Some(species);
	sync.anim = Some(AnimRef::from(menu.animation()));
	for entity in roots {
		commands.entity(entity).try_despawn();
	}
	spawn_from_menu(commands, menu);
	pending.frame = None;
	if reframe {
		pending.set_focus(menu.body_preview_focus());
	}
}

fn clear_preview(
	commands: &mut Commands,
	sync: &mut PreviewSyncState,
	pending: &mut PendingCameraFocus,
	roots: &Query<Entity, With<CharacterPreviewRoot>>,
) {
	for entity in roots {
		commands.entity(entity).try_despawn();
	}
	sync.key.clear();
	sync.species = None;
	sync.anim = None;
	pending.clear();
}

fn menu_for_saved(root: &SaveRoot, id: character_persist::CharacterId) -> Option<CharacterMenu> {
	let model = character_model_user::load(root, id).ok()?;
	let inventory = character_inventory_user::load(root, id).ok()?;
	Some(CharacterMenu::for_saved(model.name, &model.appearance, inventory))
}

#[derive(Component)]
struct EditorWeapon(FirearmSpec);

#[derive(Component)]
struct EditorBlade(usize, character_items::Relic);

/// Preview a row without changing the primary weapon in the player's bag.
fn preview_slot(
	bag: &character_items::Inventory,
	session: Option<&maybraid_character_ui_menu_renderer::InventoryMenuSession>,
) -> Option<character_items::ToolSlot> {
	use maybraid_character_ui_menu_renderer::InventoryLeftFocus;
	// Keep the outfit and movement preview clear of the primary firearm.
	if session.is_some_and(|s| s.section != character_ui_menu::InventorySection::Tools) {
		return None;
	}
	let position = match session.map(|s| s.left_focus) {
		Some(InventoryLeftFocus::Slot {
			section: character_ui_menu::InventorySection::Tools,
			ordinal,
		}) => ordinal / 2,
		_ => 0,
	};
	bag.weapons.get(position).copied()
}

#[derive(Default)]
struct BladePreviewCache {
	meshes: HashMap<character_items::Relic, Handle<Mesh>>,
	paint: Option<Handle<StandardMaterial>>,
}

fn fit_editor_blades(
	mut commands: Commands,
	roots: Query<(), With<CharacterPreviewRoot>>,
	mut wearers: Query<(Entity, &ChildOf, &mut characters::kin::KinAnimated, Option<&Children>)>,
	blades: Query<&EditorBlade>,
	sessions: Query<
		&maybraid_character_ui_menu_renderer::InventoryMenuSession,
		With<crate::character::CharacterInventoryViewport>,
	>,
	menu: Res<CharacterMenuState>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<StandardMaterial>>,
	mut cache: Local<BladePreviewCache>,
) {
	let requested = menu
		.0
		.inventory
		.as_ref()
		.and_then(|bag| bag.blade_hands(preview_slot(bag, sessions.single().ok())?));
	for (actor, parent, mut anim, children) in &mut wearers {
		if !roots.contains(parent.parent()) {
			continue;
		}
		let pair = requested.unwrap_or_default();
		let mut present = [false; 2];
		for id in children.into_iter().flat_map(|c| c.iter()) {
			let Ok(old) = blades.get(id) else { continue };
			if pair[old.0] == Some(old.1) {
				present[old.0] = true;
			} else {
				commands.entity(id).try_despawn();
			}
		}
		if requested.is_none() {
			continue;
		}
		let hands = anim.carry(pair.map(|blade| blade.is_some()));
		anim.wield(hands[0], hands[1], Quat::IDENTITY);
		for side in 0..2 {
			let Some(blade) = pair[side].filter(|_| !present[side]) else { continue };
			let mesh =
				cache.meshes.entry(blade).or_insert_with(|| meshes.add(blade.mesh())).clone();
			let paint = cache
				.paint
				.get_or_insert_with(|| {
					materials.add(StandardMaterial { unlit: true, cull_mode: None, ..default() })
				})
				.clone();
			commands.spawn((
				EditorBlade(side, blade),
				ChildOf(actor),
				Mesh3d(mesh),
				MeshMaterial3d(paint),
				hands[side].with_scale(Vec3::splat(0.405)),
			));
		}
	}
}

fn fit_editor_firearm(
	sessions: Query<
		&maybraid_character_ui_menu_renderer::InventoryMenuSession,
		With<crate::character::CharacterInventoryViewport>,
	>,
	mut commands: Commands,
	screens: Query<(), With<CharacterScreen>>,
	roots: Query<(), With<CharacterPreviewRoot>>,
	mut wearers: Query<(Entity, &ChildOf, &mut characters::kin::KinAnimated, Option<&Children>)>,
	parts: Query<&firearms_components::FirearmMembers>,
	maps: Query<&BoneMap>,
	globals: Query<&GlobalTransform>,
	mut held: Query<(&EditorWeapon, &mut Transform)>,
	menu: Res<CharacterMenuState>,
) {
	if screens.is_empty() {
		return;
	}
	let spec = menu
		.0
		.inventory
		.as_ref()
		.and_then(|bag| bag.items.get(preview_slot(bag, sessions.single().ok())?.primary()))
		.and_then(|i| i.firearm_spec());
	for (actor, parent, mut anim, children) in &mut wearers {
		if !roots.contains(parent.parent()) {
			continue;
		}
		let mut grip = Transform::from_translation(anim.grip())
			.with_rotation(Quat::from_rotation_y(-1.06) * Quat::from_rotation_x(0.64))
			.with_scale(Vec3::splat(0.132));
		if let Some(old) = children.and_then(|c| c.iter().find(|e| held.contains(*e))) {
			let (current, mut transform) = held.get_mut(old).unwrap();
			if Some(current.0) == spec {
				// Resolve the streamed bones relative to the gun root. Both hands
				// use the same reach solve as the world, with a low inspection pose.
				if let (Ok(members), Ok(root)) = (parts.get(old), globals.get(old)) {
					let local = root.affine().inverse();
					let socket = |name: &str| {
						members.iter().find_map(|part| {
							let bone = maps.get(part).ok()?.by_name.get(name)?;
							Some(local.transform_point3(globals.get(*bone).ok()?.translation()))
						})
					};
					if let (Some(trigger), Some(support)) =
						(socket("trigger_point"), socket("grip"))
					{
						if trigger.distance_squared(support) > 1e-6 {
							grip.rotation =
								Quat::from_rotation_y(1.13) * Quat::from_rotation_x(0.21);
							grip.scale = Vec3::splat(0.164 * anim.firearm_scale());
							grip.translation = anim.weapon_anchor()
								+ Vec3::new(0.002, -0.044, 0.012)
								- grip.rotation * (trigger.lerp(support, 0.5) * grip.scale);
							anim.aim_at(
								grip.transform_point(trigger),
								grip.transform_point(support),
								grip.rotation,
							);
						}
					}
				}
				transform.set_if_neq(grip);
				continue;
			}
			commands.entity(old).try_despawn();
		}
		if let Some(spec) = spec {
			for gun in spawn_firearm(&mut commands, spec, grip) {
				commands.entity(gun).insert((ChildOf(actor), EditorWeapon(spec)));
			}
		}
	}
}

pub(crate) fn spawn_firearm(
	commands: &mut Commands,
	spec: FirearmSpec,
	transform: Transform,
) -> Vec<Entity> {
	let preview = GeneratedFirearm::from_spec(spec);
	spawn_firearm_components(commands, &preview, transform, firearm_bounds(&preview))
}

/// Preview orb diameter. Held gameplay scale is 0.2; inspect needs to read
/// in the right-hand pane without using the firearm camera distance.
#[cfg(test)]
const GRENADE_PREVIEW_SCALE: f32 = 0.7;

#[cfg(test)]
fn spawn_from_item(commands: &mut Commands, item: &InventoryItem) {
	if let Some(spec) = item.firearm_spec() {
		for entity in spawn_firearm(commands, spec, Transform::IDENTITY) {
			commands.entity(entity).insert(CharacterPreviewRoot);
		}
		return;
	}
	if item.grenade_spec().is_some() {
		spawn_grenade_preview(commands);
		return;
	}
	let Some(mesh) = item.mesh() else {
		return;
	};
	let Some(material) = item.material() else {
		return;
	};
	spawn_clothed(
		commands,
		&ClothingPreview {
			layer: ClothingLayer::new(mesh, material.color, ClothingHost::HUMANOID)
				.with_material(material.id),
		},
	);
}

#[cfg(test)]
fn spawn_grenade_preview(commands: &mut Commands) {
	commands.spawn((
		Name::new("preview-grenade"),
		CharacterPreviewRoot,
		GrenadePreview,
		Transform::from_scale(Vec3::splat(GRENADE_PREVIEW_SCALE)),
		Visibility::default(),
	));
}

fn realize_preview_grenades(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<GrenadeMaterial>>,
	pending: Query<Entity, (With<GrenadePreview>, Without<Mesh3d>)>,
) {
	for entity in &pending {
		commands.entity(entity).insert((
			Mesh3d(meshes.add(grenade_mesh())),
			MeshMaterial3d(materials.add(grenade_material())),
		));
	}
}

/// Unskinned garment in bind pose. Camera framing is per clothing kind.
#[derive(Clone, PartialEq)]
struct ClothingPreview {
	layer: ClothingLayer,
}

impl Default for ClothingPreview {
	fn default() -> Self {
		Self {
			layer: ClothingLayer::new(
				ClothingMesh::TankTop,
				ItemColor::Natural,
				ClothingHost::HUMANOID,
			),
		}
	}
}

impl CharacterComponents for ClothingPreview {
	fn part_nodes_for_level(&self, _level: LodSceneLevel) -> Layers<PartNode> {
		Layers::from_labeled("clothing", vec![self.layer.preview_part_node()])
	}
}

fn spawn_from_menu(commands: &mut Commands, menu: &CharacterMenu) -> Entity {
	let config = menu.species_config();
	let player = config
		.appearance()
		.filter(|a| !matches!(a, characters::CharacterAppearance::Braidman(c) if c.kin.is_none()));
	let root = characters::with_clothed_concept_recipe!(&config, recipe => {
		if player.is_some() {
			spawn_clothed(commands, &characters::kin::PlayerRig::new(&recipe))
		} else {
			spawn_clothed(commands, &recipe)
		}
	});
	if let Some(appearance) = player {
		appearance.attach_kin(commands, root, config.locomotion_capsule());
	}
	root
}

fn spawn_clothed<T>(commands: &mut Commands, character: &T) -> Entity
where
	T: CharacterComponents + Clone + Default + Unpin + Send + Sync + 'static,
{
	let bounds = character_bounds(character);
	let identity = Transform::IDENTITY;
	let lod_ref = LodRef {
		entity: Entity::PLACEHOLDER,
		previous_transform: &identity,
		current_transform: &identity,
		bounds: &bounds,
	};
	let host = ComponentsOnly(character.clone());
	let entity = commands
		.spawn_scene((
			host.host(&lod_ref),
			bsn! {
				Transform::IDENTITY
			},
		))
		.id();
	commands
		.entity(entity)
		.insert(CharacterPreviewRoot)
		.remove::<ApplyTerrainPitch>();
	entity
}

fn realize_gallery_portraits(
	mut commands: Commands,
	mut images: ResMut<Assets<Image>>,
	gallery: Query<(), With<GalleryScreen>>,
	save_root: Option<Res<SaveRoot>>,
	figures: Query<(Entity, &GalleryLineupFigure, Option<&Children>)>,
	previews: Query<Entity, With<CharacterPreviewRoot>>,
	cameras: Query<(Entity, &GalleryPortraitCamera)>,
	lights: Query<Entity, With<GalleryPortraitLight>>,
	slots: Query<(Entity, &RotaryPortrait, Option<&ViewportNode>)>,
	child_of: Query<&ChildOf>,
) {
	if gallery.is_empty() {
		for (entity, _) in &cameras {
			commands.entity(entity).try_despawn();
		}
		for entity in &lights {
			commands.entity(entity).try_despawn();
		}
		return;
	}
	for entity in &previews {
		if !is_lineup_preview(entity, &child_of, &figures) {
			commands.entity(entity).try_despawn();
		}
	}
	let Some(save_root) = save_root else {
		return;
	};
	for (entity, figure, children) in &figures {
		let Some(menu) = menu_for_saved(&save_root, figure.id) else {
			continue;
		};
		let origin = gallery_portrait_origin(figure.ordinal);
		let layer = gallery_portrait_layer(figure.ordinal);
		let has_preview =
			children.is_some_and(|children| children.iter().any(|child| previews.contains(child)));
		if !has_preview {
			commands
				.entity(entity)
				.insert((Transform::from_translation(origin), layer.clone()));
			let preview = spawn_from_menu(&mut commands, &menu);
			commands.entity(preview).insert((ChildOf(entity), layer.clone()));
		}
		let camera = cameras
			.iter()
			.find_map(|(entity, camera)| (camera.ordinal == figure.ordinal).then_some(entity))
			.unwrap_or_else(|| {
				let image = images.add(gallery_portrait_image());
				let bounds = menu.preview_aabb();
				let pose = gallery_portrait_transform(
					origin,
					Vec3::from(bounds.min),
					Vec3::from(bounds.max),
				);
				let camera = commands
					.spawn((
						GalleryPortraitCamera { ordinal: figure.ordinal },
						Camera3d::default(),
						Camera {
							order: -40 - figure.ordinal as isize,
							clear_color: ClearColorConfig::Custom(Color::NONE),
							..default()
						},
						RenderTarget::Image(image.into()),
						Projection::Perspective(PerspectiveProjection {
							fov: GALLERY_PORTRAIT_FOV,
							near: 0.08,
							far: 28.0,
							..default()
						}),
						pose,
						layer.clone(),
					))
					.id();
				commands.spawn((
					GalleryPortraitLight,
					DirectionalLight {
						illuminance: 10_000.0,
						shadow_maps_enabled: false,
						..default()
					},
					Transform::from_rotation(Quat::from_euler(
						EulerRot::XYZ,
						-PI / 4.0,
						PI / 4.0,
						0.0,
					)),
					layer.clone(),
				));
				commands.spawn((
					GalleryPortraitLight,
					PointLight {
						intensity: 12_000.0,
						range: 12.0,
						shadow_maps_enabled: false,
						..default()
					},
					Transform::from_translation(origin + Vec3::new(0.8, 2.6, 3.4)),
					layer,
				));
				camera
			});
		for (slot, portrait, viewport) in &slots {
			if portrait.ordinal != figure.ordinal || viewport.is_some() {
				continue;
			}
			commands.entity(slot).insert(ViewportNode::new(camera));
		}
	}
}

fn stamp_gallery_portrait_layers(
	figures: Query<(Entity, &GalleryLineupFigure)>,
	children: Query<&Children>,
	assigned: Query<&RenderLayers>,
	mut commands: Commands,
) {
	// LOD swaps and roster changes may retire a portrait node between
	// traversal and deferred command application. Stamp only live nodes.
	let mut pending = Vec::new();
	for (entity, figure) in &figures {
		let layer = gallery_portrait_layer(figure.ordinal);
		pending.push(entity);
		while let Some(child) = pending.pop() {
			if assigned.get(child).ok() != Some(&layer) {
				commands.entity(child).try_insert(layer.clone());
			}
			if let Ok(kids) = children.get(child) {
				pending.extend(kids.iter());
			}
		}
	}
}

fn stamp_preview_animation(
	mut commands: Commands,
	sync: Res<PreviewSyncState>,
	menu_state: Res<CharacterMenuState>,
	save_root: Option<Res<SaveRoot>>,
	character_screens: Query<Entity, With<CharacterScreen>>,
	spin_screens: Query<Entity, With<SpinRevealScreen>>,
	gallery: Query<(), With<GalleryScreen>>,
	figures: Query<(&GalleryLineupFigure, &Children)>,
	roots: Query<&CharacterMembers, With<CharacterPreviewRoot>>,
	rigs: Query<&CharacterRig>,
	anims: Query<&AnimRefRoot>,
) {
	if !spin_screens.is_empty() {
		return;
	}
	if !gallery.is_empty() {
		let Some(save_root) = save_root else {
			return;
		};
		for (figure, children) in &figures {
			let Some(menu) = menu_for_saved(&save_root, figure.id) else {
				continue;
			};
			let desired = AnimRef::from(menu.animation());
			for child in children.iter() {
				let Ok(members) = roots.get(child) else {
					continue;
				};
				stamp_anim_on_members(&mut commands, members, &rigs, &anims, desired);
			}
		}
		return;
	}
	let desired = if character_screens.is_empty() {
		let Some(anim) = sync.anim else {
			return;
		};
		anim
	} else {
		AnimRef::from(menu_state.0.animation())
	};
	for members in &roots {
		stamp_anim_on_members(&mut commands, members, &rigs, &anims, desired);
	}
}

fn stamp_anim_on_members(
	commands: &mut Commands,
	members: &CharacterMembers,
	rigs: &Query<&CharacterRig>,
	anims: &Query<&AnimRefRoot>,
	desired: AnimRef,
) {
	for member in members.iter() {
		if !rigs.get(member).is_ok_and(|rig| rig.role == CharacterRigRole::Body) {
			continue;
		}
		let needs_clip = match anims.get(member) {
			Ok(root) => root.0 != desired,
			Err(_) => true,
		};
		if needs_clip {
			commands.entity(member).try_insert(AnimRefRoot(desired));
		}
	}
}

fn queue_preview_camera_focus(
	return_to: Option<Res<CharacterEditorReturn>>,
	mut events: MessageReader<CharacterMenuEvent<MenuEvent>>,
	mut pending: ResMut<PendingCameraFocus>,
) {
	if return_to.is_some_and(|return_to| return_to.uses_live_world_player()) {
		return;
	}
	for event in events.read() {
		if let CharacterMenuEvent::CameraFocus(focus) = event {
			pending.set_focus(*focus);
		}
	}
}

fn steer_preview_orbit(
	return_to: Option<Res<CharacterEditorReturn>>,
	gallery: Query<(), With<GalleryScreen>>,
	input: Query<&menu_components::PrimaryMenuInput>,
	mut pending: ResMut<PendingCameraFocus>,
) {
	if pending.focus.is_none()
		|| !gallery.is_empty()
		|| return_to.is_some_and(|return_to| return_to.uses_live_world_player())
	{
		return;
	}
	let Some(frame) =
		input.single().ok().and_then(menu_components::PrimaryMenuInput::current_frame)
	else {
		return;
	};
	let stick = frame.pad.look_throw;
	if stick != Vec2::ZERO {
		pending.orbit.steer(stick, frame.delta.as_secs_f32());
	}
}

fn steer_preview_mouse_orbit(
	sessions: Query<&maybraid_character_ui_menu_renderer::InventoryMenuSession>,
	buttons: Res<ButtonInput<MouseButton>>,
	motion: Res<AccumulatedMouseMotion>,
	windows: Query<&Window, With<PrimaryWindow>>,
	slots: Query<(&ComputedNode, &UiGlobalTransform), With<InventoryCharacterPreviewSlot>>,
	preview_panes: Query<
		(&ComputedNode, &UiGlobalTransform),
		With<crate::character::CharacterOverlaySlot>,
	>,
	input_lock: Res<TextMenuInputLock>,
	modal_stack: Res<MenuModalStack>,
	mut drag: ResMut<PreviewMouseOrbitState>,
	mut pending: ResMut<PendingCameraFocus>,
) {
	let blocked = sessions.iter().any(|s| s.picker_source.is_some())
		|| input_lock.0
		|| modal_stack.contains(MenuModalId::SHORT_TEXT)
		|| modal_stack.contains(MenuModalId::ITEM_DROP)
		|| modal_stack.contains(MenuModalId::CHARACTER_LEAVE)
		|| modal_stack.contains(MenuModalId::CHARACTER_DELETE);
	if blocked || !buttons.pressed(MouseButton::Left) {
		drag.dragging = false;
		return;
	}
	// Drag only in the unoccupied preview pane. Open catalogs own their pointer input.
	let slot = slots.single().ok().or_else(|| {
		if modal_stack.contains(MenuModalId::OVERLAY_SELECT) {
			None
		} else {
			preview_panes.single().ok()
		}
	});
	let (Ok(window), Some((computed, transform))) = (windows.single(), slot) else {
		drag.dragging = false;
		return;
	};
	let Some(cursor) = window.cursor_position() else { return };
	let cursor = cursor * window.scale_factor();
	let center = transform.affine().translation;
	let half = computed.size() * 0.5;
	let inside = !(cursor.x < center.x - half.x
		|| cursor.x > center.x + half.x
		|| cursor.y < center.y - half.y
		|| cursor.y > center.y + half.y);
	if buttons.just_pressed(MouseButton::Left) {
		drag.dragging = inside;
	}
	if !drag.dragging || motion.delta == Vec2::ZERO {
		return;
	}
	let pixels_to_radians = 0.004;
	pending.orbit.yaw = (pending.orbit.yaw - motion.delta.x * pixels_to_radians).rem_euclid(TAU);
	pending.orbit.pitch -= motion.delta.y * pixels_to_radians;
}

fn apply_preview_camera_focus(
	overlay: Option<Res<crate::character::OverlaySelectState>>,
	return_to: Option<Res<CharacterEditorReturn>>,
	mut pending: ResMut<PendingCameraFocus>,
	mut cameras: Query<
		(&mut Transform, &mut CameraController, &mut Camera, &mut Projection),
		(With<Camera3d>, Without<GalleryPortraitCamera>),
	>,
	windows: Query<&Window, With<PrimaryWindow>>,
	home: Query<(), With<HomeScreen>>,
	gallery: Query<(), With<GalleryScreen>>,
	character: Query<(), With<CharacterScreen>>,
	inventory_viewports: Query<(), With<crate::character::CharacterInventoryViewport>>,
	inventory_slots: Query<
		(&ComputedNode, &UiGlobalTransform),
		With<InventoryCharacterPreviewSlot>,
	>,
	weapons: Query<(), With<WeaponGalleryScreen>>,
	firearm_previews: Query<(), (With<CharacterPreviewRoot>, With<FirearmRoot>)>,
	scene: FocusRigScene,
) {
	if !weapons.is_empty() || return_to.is_some_and(|return_to| return_to.uses_live_world_player())
	{
		return;
	}
	let Ok((mut transform, mut controller, mut camera, mut projection)) = cameras.single_mut()
	else {
		return;
	};
	if !gallery.is_empty() {
		return;
	}
	let pending = &mut *pending;
	let Some(focus) = pending.focus else {
		return;
	};
	let inventory_open = !character.is_empty() && !inventory_viewports.is_empty();
	let inventory_frame = if inventory_open {
		if let Some(frame) = inventory_slots.single().ok().and_then(|(computed, transform)| {
			windows
				.single()
				.ok()
				.and_then(|window| inventory_preview_frame(computed, transform, window))
		}) {
			pending.inventory_frame = Some(frame);
		}
		pending.inventory_frame
	} else {
		pending.inventory_frame = None;
		None
	};
	// New page nodes may still have zero-size geometry. Keep the prior framing,
	// or wait for the first layout, rather than flashing the full character pane.
	if inventory_open && inventory_frame.is_none() {
		return;
	}
	// Keep the camera on the full window: Bevy uses its target size to lay out UI.
	// We frame the character into the reserved rectangle with projection and offset.
	camera.viewport = None;
	if matches!(&*projection, Projection::Perspective(p) if p.fov != PREVIEW_FOV) {
		if let Projection::Perspective(perspective) = projection.as_mut() {
			perspective.fov = inventory_frame
				.map(|frame| frame.vertical_fov(PREVIEW_FOV))
				.unwrap_or(PREVIEW_FOV);
		}
	} else if let (Some(frame), Projection::Perspective(perspective)) =
		(inventory_frame, projection.as_mut())
	{
		perspective.fov = frame.vertical_fov(PREVIEW_FOV);
	}
	let (aspect, width) = windows.single().ok().map_or((16.0 / 9.0, 1920.0), |window| {
		(window.width() / window.height().max(1.0), window.width().max(1.0))
	});
	let features = overlay.as_ref().is_some_and(|o| o.open == Some("Features"));
	let fitted = if !inventory_open && !character.is_empty() {
		let body = overlay
			.as_ref()
			.is_some_and(|o| matches!(o.open, Some("Colors" | "Build" | "Dress" | "Armory")));
		scene.fitted_frame(
			features || (!body && focus.rig == FocusRig::Head),
			aspect,
			width,
			&mut pending.orbit,
		)
	} else {
		None
	};
	let frame = if !firearm_previews.is_empty() {
		let (camera, look_at) = firearm_preview_camera(PREVIEW_FOV);
		FocusFrame::world(camera, look_at)
	} else if let Some(frame) = fitted {
		frame
	} else if let Some(frame) = pending.frame {
		frame
	} else if pending.world_space {
		FocusFrame::world(focus.camera_offset, focus.look_at_offset)
	} else {
		match scene.resolve(focus) {
			Ok(frame) => frame,
			Err(wait) => {
				if pending.waiting != Some(wait) {
					debug!("preview focus {:?}/{} waiting: {wait:?}", focus.rig, focus.socket);
					pending.waiting = Some(wait);
				}
				return;
			}
		}
	};
	pending.waiting = None;
	// Look across the inventory stage at eye level. Keep the stored frame
	// unchanged so closing the inventory restores the regular editor orbit.
	let mut posed = frame;
	if inventory_frame.is_some() {
		let radius = posed.camera_delta.length();
		posed.camera_delta.y *= 0.25;
		posed.camera_delta = posed.camera_delta.normalize_or_zero() * radius;
	}
	let Some((target, look_at)) = posed.place(&mut pending.orbit, &scene.transforms) else {
		pending.frame = None;
		return;
	};
	pending.frame = Some(frame);
	*transform = target;
	if !home.is_empty() {
		let aspect = windows
			.single()
			.ok()
			.map(|window| window.width() / window.height().max(1.0))
			.unwrap_or(16.0 / 9.0);
		offset_camera_into_display_pane(&mut transform, &projection, look_at, aspect);
	} else if let Some(frame) = inventory_frame {
		let aspect = windows
			.single()
			.ok()
			.map(|window| window.width() / window.height().max(1.0))
			.unwrap_or(16.0 / 9.0);
		offset_camera_for_inventory_rect(&mut transform, &projection, look_at, aspect, frame);
	} else if !character.is_empty() {
		offset_camera_for_character_panel(&mut transform, &projection, look_at, aspect, width);
	}
	sync_controller_from_transform(&mut controller, &transform);
}

#[derive(Clone, Copy, Debug)]
struct InventoryPreviewFrame {
	center_ndc: Vec2,
	vertical_fraction: f32,
}

impl InventoryPreviewFrame {
	fn vertical_fov(self, base_fov: f32) -> f32 {
		let half = (base_fov * 0.5).tan() / (self.vertical_fraction.max(0.01) * 1.09);
		(2.0 * half.atan()).clamp(0.05, PI - 0.05)
	}
}

fn inventory_preview_frame(
	computed: &ComputedNode,
	transform: &UiGlobalTransform,
	window: &Window,
) -> Option<InventoryPreviewFrame> {
	let center = transform.affine().translation;
	let size = computed.size();
	let window_size = Vec2::new(window.physical_width() as f32, window.physical_height() as f32);
	if size.x <= 1.0 || size.y <= 1.0 || window_size.x <= 1.0 || window_size.y <= 1.0 {
		return None;
	}
	let center_ndc =
		Vec2::new(center.x / window_size.x * 2.0 - 1.0, 1.0 - center.y / window_size.y * 2.0);
	Some(InventoryPreviewFrame {
		center_ndc,
		vertical_fraction: (size.y / window_size.y).clamp(0.01, 1.0),
	})
}

fn offset_camera_for_inventory_rect(
	transform: &mut Transform,
	projection: &Projection,
	look_at: Vec3,
	aspect: f32,
	frame: InventoryPreviewFrame,
) {
	let Projection::Perspective(perspective) = projection else {
		return;
	};
	let depth = transform.translation.distance(look_at).max(0.1);
	let half_height = (perspective.fov * 0.5).tan() * depth;
	let half_width = half_height * aspect.max(0.1);
	transform.translation -= *transform.right() * frame.center_ndc.x * half_width;
	transform.translation -= *transform.up() * frame.center_ndc.y * half_height;
}

fn sync_controller_from_transform(controller: &mut CameraController, transform: &Transform) {
	let rotation = transform.rotation;
	let (x, y, z, w) = (rotation.x, rotation.y, rotation.z, rotation.w);
	let sin_yaw = 2.0 * (w * y + x * z);
	let cos_yaw = 1.0 - 2.0 * (y * y + z * z);
	controller.yaw = sin_yaw.atan2(cos_yaw);
	let sin_pitch = 2.0 * (w * x - y * z);
	controller.pitch = sin_pitch.clamp(-1.0, 1.0).asin();
}

/// Shift the framed body into the right-hand display pane so the left menu
/// does not sit on top of it. NDC x = 0 is screen center.
fn offset_camera_into_display_pane(
	transform: &mut Transform,
	projection: &Projection,
	look_at: Vec3,
	aspect: f32,
) {
	let Projection::Perspective(perspective) = projection else {
		return;
	};
	let depth = transform.translation.distance(look_at).max(0.1);
	let half_height = (perspective.fov * 0.5).tan() * depth;
	let half_width = half_height * aspect.max(0.1);
	let ndc_x = HOME_CENTER * 2.0 - 1.0;
	transform.translation -= *transform.right() * ndc_x * half_width;
	let ndc_y = 0.02;
	transform.translation -= *transform.up() * ndc_y * half_height;
}

/// Shift the framed body away from the active controls.
fn offset_camera_for_character_panel(
	transform: &mut Transform,
	projection: &Projection,
	look_at: Vec3,
	aspect: f32,
	window_width: f32,
) {
	let Projection::Perspective(perspective) = projection else {
		return;
	};
	let depth = transform.translation.distance(look_at).max(0.1);
	let half_height = (perspective.fov * 0.5).tan() * depth;
	let half_width = half_height * aspect.max(0.1);
	let ndc_x = creator_center(window_width) * 2.0 - 1.0;
	transform.translation -= *transform.right() * ndc_x * half_width;
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::f32::consts::FRAC_PI_4;

	use character_creation_menus::focus::{
		spin_reveal_firearm_focus, spin_reveal_grenade_focus, EYE_FOCUS, HEAD_ROOT_FOCUS,
	};
	use character_creation_menus::BODY_FOCUS;

	const EPS: f32 = 1e-4;

	#[test]
	fn long_snout_and_crest_stay_inside_the_available_pane_during_orbit() {
		let corners = std::array::from_fn(|i| {
			Vec3::new(
				if i & 1 == 0 { -0.6 } else { 0.6 },
				if i & 2 == 0 { -0.5 } else { 0.5 },
				if i & 4 == 0 { -0.85 } else { 0.85 },
			)
		});
		for (width, height) in [(960., 720.), (1280., 720.), (1920., 1080.)] {
			let aspect = width / height;
			for yaw in [-1.4, 0., 0.33, 1.2, 3.14] {
				let view = Quat::from_euler(EulerRot::YXZ, yaw, 0.26, 0.) * Vec3::Z;
				let distance = editor_distance(corners, view, aspect, width);
				let mut camera =
					Transform::from_translation(view * distance).looking_at(Vec3::ZERO, Vec3::Y);
				let p = Projection::Perspective(PerspectiveProjection {
					fov: PREVIEW_FOV,
					..default()
				});
				offset_camera_for_character_panel(&mut camera, &p, Vec3::ZERO, aspect, width);
				for corner in corners {
					let point = camera.compute_affine().inverse().transform_point3(corner);
					assert!(point.z < -0.1);
					let ndc = point.truncate() / (-point.z * (PREVIEW_FOV * 0.5).tan());
					let x = (ndc.x / aspect + 1.) * width * 0.5;
					assert!(x > 0. && x < width - CHARACTER_PANEL_WIDTH);
					assert!(ndc.y.abs() < 0.85);
				}
			}
		}
	}

	#[test]
	fn stamping_gallery_layers_tolerates_retirement_before_apply() -> anyhow::Result<()> {
		use bevy::ecs::system::{IntoSystem, System};

		let mut app = App::new();
		app.set_error_handler(bevy::ecs::error::panic);
		let world = app.world_mut();
		let retired = world
			.spawn(GalleryLineupFigure { id: CharacterId(1), ordinal: 0, count: 2 })
			.id();
		let retired_body = world.spawn(ChildOf(retired)).id();
		let live = world
			.spawn(GalleryLineupFigure { id: CharacterId(2), ordinal: 1, count: 2 })
			.id();
		let retired_part = world.spawn(ChildOf(live)).id();
		let live_part = world.spawn(ChildOf(live)).id();

		let mut stamp = IntoSystem::into_system(stamp_gallery_portrait_layers);
		stamp.initialize(world);
		stamp
			.run_without_applying_deferred((), world)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(world.get::<RenderLayers>(live_part).is_none());

		assert!(world.despawn(retired));
		assert!(world.despawn(retired_part));
		stamp.apply_deferred(world);

		assert!(world.get_entity(retired_body).is_err());
		let layer = gallery_portrait_layer(1);
		assert_eq!(world.get::<RenderLayers>(live), Some(&layer));
		assert_eq!(world.get::<RenderLayers>(live_part), Some(&layer));
		Ok(())
	}

	#[test]
	fn dye_and_appearance_views_share_the_space_left_of_the_controls() {
		for width in [1280., 1440., 1920.] {
			let center = creator_center(width) * width;
			assert!((center * 2. + CHARACTER_PANEL_WIDTH - width).abs() < 0.001);
		}
	}

	#[test]
	fn inventory_preview_follows_expanded_layout_retains_page_framing_and_clears_on_close(
	) -> anyhow::Result<()> {
		use crate::character::CharacterInventoryViewport;
		use bevy::ecs::system::RunSystemOnce;
		let mut world = World::new();
		let mut pending = PendingCameraFocus::default();
		pending.set_focus(BODY_FOCUS);
		world.insert_resource(pending);
		world.spawn(CharacterScreen);
		let mut window = Window::default();
		window.resolution.set_physical_resolution(1600, 1000);
		world.spawn((window, PrimaryWindow));
		let camera = world
			.spawn((
				Camera3d::default(),
				Transform::default(),
				Projection::Perspective(PerspectiveProjection::default()),
				CameraController { speed: 6.0, sensitivity: 0.005, yaw: 0.0, pitch: 0.0 },
			))
			.id();
		let viewport = world.spawn(CharacterInventoryViewport).id();
		let slot = world
			.spawn((
				InventoryCharacterPreviewSlot,
				ComputedNode { size: Vec2::new(800.0, 400.0), ..default() },
				UiGlobalTransform::from_xy(1000.0, 400.0),
				ChildOf(viewport),
			))
			.id();
		let apply = |world: &mut World| -> anyhow::Result<()> {
			world
				.run_system_once(apply_preview_camera_focus)
				.map_err(|error| anyhow::anyhow!("preview framing: {error}"))?;
			Ok(())
		};
		let camera_pose = |world: &World| -> anyhow::Result<(Transform, f32)> {
			let transform = *world
				.get::<Transform>(camera)
				.ok_or_else(|| anyhow::anyhow!("camera transform"))?;
			let Some(Projection::Perspective(projection)) = world.get::<Projection>(camera) else {
				anyhow::bail!("camera projection")
			};
			Ok((transform, projection.fov))
		};
		apply(&mut world)?;
		let (framed_pose, framed_fov) = camera_pose(&world)?;
		world.despawn(slot);
		// Page rebuilds replace the old slot before the new node has layout geometry.
		let rebuilt = world
			.spawn((
				InventoryCharacterPreviewSlot,
				ComputedNode::default(),
				UiGlobalTransform::default(),
				ChildOf(viewport),
			))
			.id();
		for _ in 0..2 {
			apply(&mut world)?;
			let (pose, fov) = camera_pose(&world)?;
			assert!(pose.translation.abs_diff_eq(framed_pose.translation, EPS));
			assert!((fov - framed_fov).abs() < EPS);
		}
		world.entity_mut(rebuilt).insert((
			ComputedNode { size: Vec2::new(800.0, 400.0), ..default() },
			UiGlobalTransform::from_xy(1000.0, 400.0),
		));
		apply(&mut world)?;
		let (pose, fov) = camera_pose(&world)?;
		assert!(pose.translation.abs_diff_eq(framed_pose.translation, EPS));
		assert!((fov - framed_fov).abs() < EPS);
		// Closing the picker gives the preview the drawer's former space.
		world.entity_mut(rebuilt).insert((
			ComputedNode { size: Vec2::new(800.0, 650.0), ..default() },
			UiGlobalTransform::from_xy(1000.0, 525.0),
		));
		apply(&mut world)?;
		let (expanded_pose, expanded_fov) = camera_pose(&world)?;
		assert!(expanded_fov < framed_fov);
		assert!(!expanded_pose.translation.abs_diff_eq(framed_pose.translation, EPS));
		// Reopening the picker restores the compact preview framing.
		world.entity_mut(rebuilt).insert((
			ComputedNode { size: Vec2::new(800.0, 400.0), ..default() },
			UiGlobalTransform::from_xy(1000.0, 400.0),
		));
		apply(&mut world)?;
		let (compact_pose, compact_fov) = camera_pose(&world)?;
		assert!(compact_pose.translation.abs_diff_eq(framed_pose.translation, EPS));
		assert!((compact_fov - framed_fov).abs() < EPS);
		world.despawn(viewport);
		apply(&mut world)?;
		let (closed_pose, closed_fov) = camera_pose(&world)?;
		assert!((closed_fov - PREVIEW_FOV).abs() < EPS);
		assert!(!closed_pose.translation.abs_diff_eq(framed_pose.translation, EPS));
		// A fresh inventory opening must wait for its own layout, not reuse old geometry.
		world.spawn(CharacterInventoryViewport);
		apply(&mut world)?;
		let (waiting_pose, waiting_fov) = camera_pose(&world)?;
		assert!(waiting_pose.translation.abs_diff_eq(closed_pose.translation, EPS));
		assert!((waiting_fov - closed_fov).abs() < EPS);
		Ok(())
	}

	#[test]
	fn inventory_preview_frame_uses_physical_ui_geometry_at_high_dpi() -> anyhow::Result<()> {
		let mut window = Window::default();
		window.resolution.set_physical_resolution(2000, 1000);
		window.resolution.set_scale_factor(2.0);
		let computed =
			ComputedNode { size: Vec2::new(500.0, 250.0), inverse_scale_factor: 0.5, ..default() };
		let transform = UiGlobalTransform::from_xy(1000.0, 500.0);
		let Some(frame) = inventory_preview_frame(&computed, &transform, &window) else {
			return Err(anyhow::anyhow!("expected a non-empty preview frame"));
		};
		assert!(frame.center_ndc.abs_diff_eq(Vec2::ZERO, EPS));
		assert!((frame.vertical_fraction - 0.25).abs() < EPS);
		Ok(())
	}

	#[test]
	fn primary_preview_orbit_ignores_other_gamepads_and_uses_its_rich_frame() -> anyhow::Result<()>
	{
		use bevy::ecs::system::RunSystemOnce;
		use maybraid_virtual_pad_controller::{VirtualPad, VirtualPadEvent};
		let mut world = World::new();
		let source = world.spawn_empty().id();
		let mut secondary = Gamepad::default();
		secondary.analog_mut().set(GamepadAxis::RightStickX, 1.0);
		world.spawn(secondary);
		let mut pending = PendingCameraFocus::default();
		pending.set_focus(BODY_FOCUS);
		world.insert_resource(pending);
		let root = world
			.spawn(menu_components::PrimaryMenuInput {
				source,
				frame: Some(VirtualPadEvent {
					source,
					sequence: 1,
					delta: std::time::Duration::from_secs_f32(0.5),
					pad: VirtualPad::default(),
				}),
			})
			.id();
		world
			.run_system_once(steer_preview_orbit)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(world.resource::<PendingCameraFocus>().orbit, PreviewOrbit::default());
		if let Some(frame) = world
			.get_mut::<menu_components::PrimaryMenuInput>(root)
			.ok_or_else(|| anyhow::anyhow!("primary root"))?
			.frame
			.as_mut()
		{
			frame.pad.look_throw = Vec2::X;
		}
		world
			.run_system_once(steer_preview_orbit)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_ne!(world.resource::<PendingCameraFocus>().orbit, PreviewOrbit::default());
		Ok(())
	}

	#[test]
	fn a_resting_orbit_keeps_the_framed_offset() {
		let offset = Vec3::new(-1.0, 1.0, 4.0);
		assert!(PreviewOrbit::default().swing(offset).abs_diff_eq(offset, EPS));
	}

	#[test]
	fn orbit_swings_around_the_look_at_without_changing_distance() {
		let offset = Vec3::new(0.0, 0.0, 2.0);
		let mut orbit = PreviewOrbit::default();
		orbit.steer(Vec2::X, 0.5);
		let swung = orbit.swing(offset);
		assert!((swung.length() - offset.length()).abs() < EPS);
		assert!(swung.x < 0.0, "right stick swings the camera toward -X: {swung}");
		assert!(swung.y.abs() < EPS);
	}

	#[test]
	fn orbit_pitch_stops_short_of_the_pole() {
		let offset = Vec3::new(0.0, 0.0, 2.0);
		let mut orbit = PreviewOrbit::default();
		orbit.steer(Vec2::NEG_Y, 10.0);
		let swung = orbit.swing(offset);
		let elevation = (swung.y / swung.length()).asin();
		assert!((elevation - ORBIT_ELEVATION_LIMIT).abs() < EPS);
		assert!((orbit.pitch - ORBIT_ELEVATION_LIMIT).abs() < EPS);
	}

	#[test]
	fn orbit_resets_only_when_the_framed_part_changes() {
		let mut pending = PendingCameraFocus::default();
		pending.set_focus(HEAD_ROOT_FOCUS);
		pending.orbit.steer(Vec2::ONE, 0.25);
		pending.frame = Some(FocusFrame::world(Vec3::Z, Vec3::ZERO));
		let steered = pending.orbit;

		pending.set_focus(HEAD_ROOT_FOCUS);
		assert_eq!(pending.orbit, steered);
		assert!(pending.frame.is_some());

		pending.set_focus(EYE_FOCUS);
		assert_eq!(pending.orbit, PreviewOrbit::default());
		assert!(pending.frame.is_none());
	}

	fn resolve_eye(scene: FocusRigScene) -> Result<FocusFrame, FocusWait> {
		scene.resolve(EYE_FOCUS)
	}

	/// `posed` mirrors the rigs pose pass: bind rotations and the marker land
	/// together, and head armatures never get either.
	fn rig(role: CharacterRigRole, bone: &str, entity: Entity, posed: bool) -> impl Bundle {
		let mut bind = RigBindScales::default();
		if posed {
			bind.rotations.insert(bone.to_string(), Quat::IDENTITY);
		}
		(
			CharacterRig { role, ..default() },
			BoneMap { by_name: [(bone.to_string(), entity)].into_iter().collect() },
			bind,
			ActiveRigPose::default(),
		)
	}

	struct Fixture {
		world: World,
		body: Entity,
		neck: Entity,
		head: Entity,
		eye: Entity,
	}

	impl Fixture {
		fn new() -> Self {
			use characters::MemberOf;

			let mut world = World::new();
			let root = world.spawn((CharacterPreviewRoot, Transform::IDENTITY)).id();
			let neck = world.spawn(Transform::from_xyz(0.0, 1.5, 0.0)).id();
			let body = world
				.spawn((rig(CharacterRigRole::Body, "neck", neck, true), MemberOf(root)))
				.id();
			world.entity_mut(body).insert(ChildOf(root));
			world.entity_mut(neck).insert(ChildOf(body));
			let eye = world.spawn(Transform::from_xyz(0.03, 0.1, 0.1)).id();
			let head = world
				.spawn((
					rig(CharacterRigRole::Head, "eye_socket.L", eye, false),
					MemberOf(root),
					SocketRefRoot::default(),
					ChildOf(root),
				))
				.id();
			world.entity_mut(eye).insert(ChildOf(head));
			Self { world, body, neck, head, eye }
		}

		fn resolve(&mut self) -> Result<Result<FocusFrame, FocusWait>, String> {
			use bevy::ecs::system::RunSystemOnce;
			self.world.run_system_once(resolve_eye).map_err(|error| format!("{error:?}"))
		}
	}

	#[test]
	fn head_focus_waits_for_the_socket_and_ignores_the_clip(
	) -> Result<(), Box<dyn std::error::Error>> {
		let mut fixture = Fixture::new();
		fixture.world.entity_mut(fixture.body).insert(ResolvedPoseApplied);
		assert_eq!(fixture.resolve()?, Err(FocusWait::Attach(fixture.head)));

		fixture
			.world
			.entity_mut(fixture.head)
			.insert((ChildOf(fixture.neck), SocketRefApplied));
		let clip = Transform::from_xyz(0.0, 1.5, 0.0).with_rotation(Quat::from_rotation_y(1.0));
		fixture.world.entity_mut(fixture.neck).insert(clip);
		let frame = fixture.resolve()?.map_err(|wait| format!("{wait:?}"))?;
		assert_eq!(frame.anchor, Some(fixture.eye));
		assert!(frame.camera_delta.abs_diff_eq(EYE_FOCUS.camera_offset, EPS));
		Ok(())
	}

	#[test]
	fn head_focus_waits_for_the_body_pose() -> Result<(), Box<dyn std::error::Error>> {
		let mut fixture = Fixture::new();
		fixture
			.world
			.entity_mut(fixture.head)
			.insert((ChildOf(fixture.neck), SocketRefApplied));
		assert_eq!(fixture.resolve()?, Err(FocusWait::Pose(fixture.body)));
		Ok(())
	}

	#[test]
	fn socketed_frame_orients_offsets_by_the_rest_rotation() {
		let rotation = Quat::from_rotation_y(FRAC_PI_4 * 2.0);
		let frame = FocusFrame::socketed(Entity::PLACEHOLDER, rotation, EYE_FOCUS);
		let camera = frame.look_delta + frame.camera_delta;
		assert!(camera.abs_diff_eq(rotation * EYE_FOCUS.camera_offset, EPS));
		assert!(frame.look_delta.abs_diff_eq(rotation * EYE_FOCUS.look_at_offset, EPS));
	}

	#[test]
	fn grenade_preview_spawns_an_inspect_orb() {
		let mut world = World::new();
		spawn_from_item(&mut world.commands(), &InventoryItem::standard_grenade());
		world.flush();
		let count = world.query::<(&GrenadePreview, &CharacterPreviewRoot)>().iter(&world).count();
		assert_eq!(count, 1);
	}

	#[test]
	fn spin_reveal_does_not_keep_a_live_item_mesh() {
		use bevy::ecs::system::RunSystemOnce;
		use character_items::{ClothingMaterial, ClothingMesh};
		use menu_screens::SpinRevealCurrent;

		let mut world = World::new();
		world.insert_resource(CharacterMenuState::default());
		world.insert_resource(PreviewSyncState::default());
		world.insert_resource(PendingCameraFocus {
			focus: Some(BODY_FOCUS),
			world_space: true,
			..default()
		});
		world.spawn(SpinRevealScreen);
		world.insert_resource(SpinRevealCurrent {
			items: vec![InventoryItem::clothing(
				ClothingMesh::Pants,
				ClothingMaterial::Cloth,
				ItemColor::Red,
			)],
			revealed: true,
		});
		let leftover = world.spawn(CharacterPreviewRoot).id();
		world.run_system_once(sync_preview).expect("sync");
		world.flush();
		assert!(world.get_entity(leftover).is_err(), "leftover inspect mesh must despawn");
		assert_eq!(world.query::<&CharacterPreviewRoot>().iter(&world).count(), 0);
		assert!(world.resource::<PendingCameraFocus>().focus.is_none());
	}

	#[test]
	fn grenade_inspect_is_closer_than_the_firearm_kit() {
		let gun = spin_reveal_firearm_focus();
		let charge = spin_reveal_grenade_focus();
		assert!(charge.camera_offset.length() < gun.camera_offset.length());
		assert!(GRENADE_PREVIEW_SCALE > 0.2);
	}

	#[test]
	fn body_root_focus_is_applied_in_preview_root_space() {
		let mut pending = PendingCameraFocus::default();
		pending.set_focus(BODY_FOCUS);
		assert!(pending.world_space);
		pending.set_focus(HEAD_ROOT_FOCUS);
		assert!(!pending.world_space);
	}

	#[test]
	fn species_change_replaces_stale_body_focus() {
		let braidman = CharacterMenu::default();
		let mut spibmom = CharacterMenu::default();
		assert!(spibmom.apply(MenuEvent::SetSpecies(ConceptSpecies::Spibmom)));
		let mut pending = PendingCameraFocus::default();
		pending.set_focus(braidman.body_preview_focus());
		pending.set_focus(spibmom.body_preview_focus());
		assert_eq!(pending.focus, Some(spibmom.body_preview_focus()));
		assert_ne!(pending.focus, Some(braidman.body_preview_focus()));
		assert!(pending.world_space);
	}

	#[test]
	fn gallery_portrait_camera_is_side_on_and_shows_full_body() {
		let braidman = CharacterMenu::default();
		let bounds = braidman.preview_aabb();
		let pose =
			gallery_portrait_transform(Vec3::ZERO, Vec3::from(bounds.min), Vec3::from(bounds.max));
		let look = pose.forward();
		assert!(pose.translation.y < 2.2, "fitted eye stays near chest height");
		assert!(look.y.abs() < 0.12, "fitted look stays closer to horizontal than top-down");
		let half_height = pose.translation.z * (GALLERY_PORTRAIT_FOV * 0.5).tan();
		assert!(pose.translation.y - half_height < bounds.min.y, "boots must clear the caption");
		assert!(pose.translation.y + half_height > bounds.max.y, "hair must fit in the frame");
	}
}
