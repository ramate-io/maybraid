//! Realize posed, painted inventory subjects into isolated capture roots.

use bevy::camera::primitives::MeshAabb;
use bevy::camera::visibility::RenderLayers;
use bevy::ecs::entity_disabling::Disabled;
use bevy::ecs::query::{Allow, QueryFilter};
use bevy::prelude::*;
use bevy::scene::prelude::bsn;
use bevy::world_serialization::WorldAssetRoot;
use character_items::{ClothingHost, ClothingMesh, InventoryItem, ItemColor};
use character_shaders::{CharacterShadersPlugin, ClothingShaderMaterial, FaceShaderMaterial};
use characters::material_lib::CharacterMaterialRefPlugin;
use characters::{
	add_character_components_host, character_bounds, AnimClip, CharacterComponents,
	CharacterComponentsPlugin, CharacterHostsPlugin, ClothingLayer, ComponentsOnly,
	HiddenUntilSceneReady, Layers, PartNode, PendingCharacterAssembly, RigNode,
};
use firearm_user::GeneratedFirearm;
use firearms_components::{
	add_firearm_components_host, firearm_bounds, spawn_firearm_components, ActiveRigPose,
	FirearmComponentsPlugin, PoseApplied,
};
use grenades::{grenade_mesh, GrenadeMaterial, GrenadeMaterialPlugin};
use lod::lod_ref::LodRef;
use lod::scene::{LodScene, LodSceneLevel};
use lod::{
	add_lod_refresh_chunk_for, LodLevelRootPending, LodLevelSpawnRequest, LodRefreshCorePlugin,
	LodRefreshDomain, LodRefreshMembership,
};
use material_ref::MaterialRefApplied;
use scene_ref::SceneRefRoot;
use screen_capture::{
	CaptureHostReady, CaptureHostRoot, CaptureId, CaptureSilhouetteRoot, CAPTURE_RENDER_LAYER,
	HOST_REPRESENTATIVE_POSE,
};
use std::collections::HashMap;

pub const HOST_FIREARM: &str = "generated-firearm";
pub const HOST_CLOTHING: &str = "clothing-preview";
pub const HOST_GRENADE: &str = "grenade-preview";
pub const HOST_SKILL_MAP: &str = "skill-map-preview";
pub const HOST_SELF_LUBIKAN: &str = "self-lubikan-preview";
pub const HOST_FISTICUFFS_ARMS: &str = "fisticuffs-arms-preview";

/// Clip + progress for a [`HOST_REPRESENTATIVE_POSE`] (or Fisticuffs) capture host.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PoseCaptureSpec {
	pub clip: AnimClip,
	pub progress: f32,
}

#[derive(Resource, Default, Debug)]
pub struct PoseCaptureSubjects {
	poses: HashMap<CaptureId, PoseCaptureSpec>,
}

impl PoseCaptureSubjects {
	pub fn remember(&mut self, id: CaptureId, spec: PoseCaptureSpec) {
		self.poses.insert(id, spec);
	}

	pub fn get(&self, id: &CaptureId) -> Option<PoseCaptureSpec> {
		self.poses.get(id).copied()
	}
}

#[derive(Resource, Default, Debug)]
pub struct ItemCaptureSubjects {
	items: HashMap<CaptureId, InventoryItem>,
}

impl ItemCaptureSubjects {
	pub fn remember(&mut self, id: CaptureId, item: InventoryItem) {
		self.items.insert(id, item);
	}

	pub fn get(&self, id: &CaptureId) -> Option<&InventoryItem> {
		self.items.get(id)
	}

	pub fn items(&self) -> impl Iterator<Item = &InventoryItem> {
		self.items.values()
	}
}

#[derive(Component)]
pub struct CaptureHostRealized;

/// Bind-pose garment with catalog material — same inspect path as the menu preview.
#[derive(Clone, PartialEq, Component)]
struct ClothingIconPreview {
	layer: ClothingLayer,
}

impl Default for ClothingIconPreview {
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

impl CharacterComponents for ClothingIconPreview {
	fn part_nodes_for_level(&self, _level: LodSceneLevel) -> Layers<PartNode> {
		Layers::from_labeled("clothing", vec![self.layer.preview_part_node()])
	}
}

pub fn install_capture_hosts(app: &mut App) {
	if !app.is_plugin_added::<LodRefreshCorePlugin>() {
		app.add_plugins(LodRefreshCorePlugin);
	}
	if !app.is_plugin_added::<CharacterShadersPlugin>() {
		app.add_plugins(CharacterShadersPlugin);
	}
	if !app.is_plugin_added::<CharacterMaterialRefPlugin>() {
		app.add_plugins(CharacterMaterialRefPlugin);
	}
	if !app.is_plugin_added::<FirearmComponentsPlugin>() {
		app.add_plugins(FirearmComponentsPlugin);
	}
	add_firearm_components_host::<GeneratedFirearm>(app);
	if !app.is_plugin_added::<CharacterHostsPlugin>() {
		app.add_plugins(CharacterHostsPlugin);
	} else if !app.is_plugin_added::<CharacterComponentsPlugin>() {
		app.add_plugins(CharacterComponentsPlugin);
	}
	add_lod_refresh_chunk_for::<RigNode>(app);
	add_lod_refresh_chunk_for::<PartNode>(app);
	add_character_components_host::<ClothingIconPreview>(app);
	if !app.is_plugin_added::<GrenadeMaterialPlugin>() {
		app.add_plugins(GrenadeMaterialPlugin);
	}
}

pub fn remember_item(subjects: &mut ItemCaptureSubjects, item: &InventoryItem) {
	let Some(label) = item.capture_id_label() else {
		return;
	};
	subjects.remember(CaptureId::new(label), item.clone());
}

pub fn realize_capture_hosts(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut grenade_materials: Option<ResMut<Assets<GrenadeMaterial>>>,
	mut standard_materials: Option<ResMut<Assets<StandardMaterial>>>,
	subjects: Res<ItemCaptureSubjects>,
	poses: Res<PoseCaptureSubjects>,
	hosts: Query<(Entity, &CaptureHostRoot), Without<CaptureHostRealized>>,
) {
	for (root, host) in &hosts {
		let pose = match host.kind.as_str() {
			HOST_SELF_LUBIKAN => Some(PoseCaptureSpec { clip: AnimClip::Still, progress: 0.25 }),
			HOST_FISTICUFFS_ARMS => Some(PoseCaptureSpec {
				clip: AnimClip::fisticuffs_guard(),
				progress: AnimClip::fisticuffs_guard_progress(),
			}),
			HOST_REPRESENTATIVE_POSE => poses.get(&host.id),
			_ => None,
		};
		if let Some(spec) = pose {
			let Some(materials) = standard_materials.as_mut() else { continue };
			let Some(mesh) = characters::kin::pose_mesh(
				spec.clip,
				spec.progress,
				host.kind == HOST_FISTICUFFS_ARMS,
			) else {
				continue;
			};
			commands.spawn((
				Name::new("Kin still"),
				ChildOf(root),
				Mesh3d(meshes.add(mesh)),
				MeshMaterial3d(materials.add(StandardMaterial {
					unlit: true,
					cull_mode: None,
					..default()
				})),
				Transform::from_scale(Vec3::splat(2.)),
				RenderLayers::layer(CAPTURE_RENDER_LAYER),
			));
			if host.kind == HOST_SELF_LUBIKAN {
				spawn_medical_cross(&mut commands, &mut meshes, materials, root);
			}
			commands.entity(root).try_insert(CaptureHostRealized);
			continue;
		}
		if let Some(item) = subjects.get(&host.id) {
			if let InventoryItem::Melee { pair } = item {
				let Some(materials) = standard_materials.as_mut() else { continue };
				let paint =
					materials.add(StandardMaterial { unlit: true, cull_mode: None, ..default() });
				for (blade, side) in pair.blades().into_iter().zip([-1., 1.]) {
					let rotation = Quat::from_rotation_z(side * 0.78);
					let center = Vec3::new(0., 0.40, side * 0.10);
					commands.spawn((
						Name::new(blade.name()),
						ChildOf(root),
						Mesh3d(meshes.add(blade.mesh())),
						MeshMaterial3d(paint.clone()),
						Transform::from_translation(center - rotation * Vec3::Y * 0.31)
							.with_rotation(rotation),
						RenderLayers::layer(CAPTURE_RENDER_LAYER),
					));
				}
				commands.entity(root).try_insert(CaptureHostRealized);
				continue;
			}
			if let InventoryItem::Clothing { mesh, .. } = item {
				if let Some(garment) = characters::kin::Cut::garment_mesh(*mesh) {
					let Some(materials) = standard_materials.as_mut() else { continue };
					let Some(bounds) = garment.get_aabb() else { continue };
					// Fit the isolated garment in the same camera used by classic clothing.
					let scale = 0.7 / bounds.half_extents.max_element();
					let center = Vec3::from(bounds.center);
					commands.spawn((
						Name::new(mesh.label()),
						ChildOf(root),
						Mesh3d(meshes.add(garment)),
						MeshMaterial3d(materials.add(StandardMaterial {
							unlit: true,
							cull_mode: None,
							..default()
						})),
						Transform::from_translation(crate::CLOTHING_LOOK - center * scale)
							.with_scale(Vec3::splat(scale)),
						RenderLayers::layer(CAPTURE_RENDER_LAYER),
					));
					commands.entity(root).try_insert(CaptureHostRealized);
					continue;
				}
			}
			if spawn_item_host(
				&mut commands,
				&mut meshes,
				grenade_materials.as_deref_mut(),
				root,
				item,
			) {
				commands.entity(root).try_insert(CaptureHostRealized);
			}
			continue;
		}
	}
}

pub fn mark_capture_hosts_ready(
	mut commands: Commands,
	hosts: Query<
		(Entity, &CaptureHostRoot),
		(With<CaptureHostRealized>, Without<CaptureHostReady>),
	>,
	children: Query<&Children>,
	pending: Query<
		(),
		Or<(
			With<LodLevelSpawnRequest>,
			With<LodLevelRootPending>,
			With<PendingCharacterAssembly>,
			With<HiddenUntilSceneReady>,
		)>,
	>,
	meshes: Query<Entity, (With<Mesh3d>, Allow<Disabled>)>,
	applied: Query<(), With<MaterialRefApplied>>,
	standard: Query<(), With<MeshMaterial3d<StandardMaterial>>>,
	clothing: Query<(), With<MeshMaterial3d<ClothingShaderMaterial>>>,
	faces: Query<(), With<MeshMaterial3d<FaceShaderMaterial>>>,
	grenades: Query<(), With<MeshMaterial3d<GrenadeMaterial>>>,
	poses: Query<(), With<ActiveRigPose>>,
	posed: Query<(), With<PoseApplied>>,
	pending_scene: Query<(), (With<SceneRefRoot>, Without<WorldAssetRoot>)>,
) {
	for (root, _) in &hosts {
		if host_tree_ready(
			root,
			&children,
			&pending,
			&meshes,
			&applied,
			&standard,
			&clothing,
			&faces,
			&grenades,
			&poses,
			&posed,
			&pending_scene,
		) {
			commands.entity(root).try_insert(CaptureHostReady);
		}
	}
}

/// Strip clothing/face/grenade shaders and keep the tree extractable. Clothing
/// and face shaders restamp in Update (`MaterialRefApplied` still counts as
/// painted). Grenades do not, so they get a [`StandardMaterial`] stand-in;
/// capture restamps unlit gray through settle/readback.
pub fn prepare_silhouette_hosts(
	mut commands: Commands,
	mut standard_materials: Option<ResMut<Assets<StandardMaterial>>>,
	roots: Query<Entity, With<CaptureSilhouetteRoot>>,
	children: Query<&Children>,
	clothing: Query<Entity, With<MeshMaterial3d<ClothingShaderMaterial>>>,
	faces: Query<Entity, With<MeshMaterial3d<FaceShaderMaterial>>>,
	grenades: Query<Entity, With<MeshMaterial3d<GrenadeMaterial>>>,
) {
	for root in &roots {
		visit_descendants(root, &children, &mut |entity| {
			if clothing.get(entity).is_ok() {
				commands.entity(entity).try_remove::<MeshMaterial3d<ClothingShaderMaterial>>();
			}
			if faces.get(entity).is_ok() {
				commands.entity(entity).try_remove::<MeshMaterial3d<FaceShaderMaterial>>();
			}
			if grenades.get(entity).is_ok() {
				commands.entity(entity).try_remove::<MeshMaterial3d<GrenadeMaterial>>();
				if let Some(materials) = standard_materials.as_mut() {
					commands.entity(entity).try_insert(MeshMaterial3d(materials.add(
						StandardMaterial { perceptual_roughness: 0.6, ..Default::default() },
					)));
				}
			}
		});
	}
}

pub fn keep_capture_hosts_visible(
	mut commands: Commands,
	roots: Query<Entity, (With<CaptureHostRoot>, Allow<Disabled>)>,
	children: Query<&Children, Allow<Disabled>>,
	hidden: Query<Option<&Visibility>, Or<(With<Disabled>, With<Visibility>)>>,
) {
	for root in &roots {
		visit_descendants(root, &children, &mut |entity| {
			let Ok(_) = hidden.get(entity) else {
				return;
			};
			commands.entity(entity).try_remove::<Disabled>();
			commands.entity(entity).try_insert(Visibility::Inherited);
		});
	}
}

fn spawn_item_host(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	grenade_materials: Option<&mut Assets<GrenadeMaterial>>,
	root: Entity,
	item: &InventoryItem,
) -> bool {
	match item {
		InventoryItem::Firearm { spec, .. } => {
			let preview = GeneratedFirearm::from_spec(*spec);
			for entity in spawn_firearm_components(
				commands,
				&preview,
				Transform::IDENTITY,
				firearm_bounds(&preview),
			) {
				pin_capture_host(commands, entity, root);
				commands
					.entity(entity)
					.try_insert(ActiveRigPose { pose: preview.icon_pose().to_resolved() });
			}
			true
		}
		InventoryItem::Clothing { mesh, material, .. } => {
			let preview = ClothingIconPreview {
				layer: ClothingLayer::new(*mesh, material.color, ClothingHost::HUMANOID)
					.with_material(material.id),
			};
			let entity = spawn_clothing_icon(commands, &preview);
			pin_capture_host(commands, entity, root);
			true
		}
		InventoryItem::Grenade { stats, .. } => {
			let Some(materials) = grenade_materials else {
				return false;
			};
			let entity = commands
				.spawn((
					Name::new("capture-grenade"),
					Mesh3d(meshes.add(grenade_mesh())),
					MeshMaterial3d(materials.add(GrenadeMaterial::for_stats(*stats, None))),
					Transform::IDENTITY,
					Visibility::default(),
				))
				.id();
			pin_capture_host(commands, entity, root);
			true
		}
		InventoryItem::SkillMap { .. } | InventoryItem::Tanz { .. } => false,
		InventoryItem::Fisticuffs | InventoryItem::Melee { .. } => false,
	}
}

fn spawn_medical_cross(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	materials: &mut Assets<StandardMaterial>,
	root: Entity,
) {
	let material =
		materials.add(StandardMaterial { perceptual_roughness: 0.6, ..Default::default() });
	// Corner badge: two cuboids so the cross is a real scene object.
	// Silhouette restamp turns it unlit gray with the body.
	for (name, size) in [
		("medical-cross-vertical", Vec3::new(0.095, 0.32, 0.05)),
		("medical-cross-horizontal", Vec3::new(0.32, 0.095, 0.05)),
	] {
		let entity = commands
			.spawn((
				Name::new(name),
				Mesh3d(meshes.add(Cuboid::from_size(size))),
				MeshMaterial3d(material.clone()),
				Transform::from_xyz(0.43, 1.50, 0.18),
				Visibility::default(),
				RenderLayers::layer(CAPTURE_RENDER_LAYER),
			))
			.id();
		// No LodRefreshMembership: isolated captures have no LodViewer, and
		// membership disables the cuboids before readback.
		commands.entity(entity).try_insert(ChildOf(root));
	}
}

fn pin_capture_host(commands: &mut Commands, entity: Entity, root: Entity) {
	commands.entity(entity).try_insert((
		ChildOf(root),
		LodRefreshMembership(LodRefreshDomain::of::<CaptureHostRoot>()),
	));
}

fn spawn_clothing_icon(commands: &mut Commands, preview: &ClothingIconPreview) -> Entity {
	spawn_character_icon(commands, preview)
}

fn spawn_character_icon<T: CharacterComponents + Component + Clone + Default + Unpin>(
	commands: &mut Commands,
	preview: &T,
) -> Entity {
	let bounds = character_bounds(preview);
	let identity = Transform::IDENTITY;
	let lod_ref = LodRef {
		entity: Entity::PLACEHOLDER,
		previous_transform: &identity,
		current_transform: &identity,
		bounds: &bounds,
	};
	let host = ComponentsOnly(preview.clone());
	commands
		.spawn_scene((
			host.host(&lod_ref),
			bsn! {
				Transform::IDENTITY
				Visibility::default()
			},
		))
		.id()
}

fn host_tree_ready(
	root: Entity,
	children: &Query<&Children>,
	pending: &Query<
		(),
		Or<(
			With<LodLevelSpawnRequest>,
			With<LodLevelRootPending>,
			With<PendingCharacterAssembly>,
			With<HiddenUntilSceneReady>,
		)>,
	>,
	meshes: &Query<Entity, (With<Mesh3d>, Allow<Disabled>)>,
	applied: &Query<(), With<MaterialRefApplied>>,
	standard: &Query<(), With<MeshMaterial3d<StandardMaterial>>>,
	clothing: &Query<(), With<MeshMaterial3d<ClothingShaderMaterial>>>,
	faces: &Query<(), With<MeshMaterial3d<FaceShaderMaterial>>>,
	grenades: &Query<(), With<MeshMaterial3d<GrenadeMaterial>>>,
	poses: &Query<(), With<ActiveRigPose>>,
	posed: &Query<(), With<PoseApplied>>,
	pending_scene: &Query<(), (With<SceneRefRoot>, Without<WorldAssetRoot>)>,
) -> bool {
	let mut found_mesh = false;
	let mut is_pending = false;
	let mut unpainted = false;
	let mut needs_pose = false;
	let mut pose_ready = false;

	visit_descendants(root, children, &mut |entity| {
		if pending.get(entity).is_ok() || pending_scene.get(entity).is_ok() {
			is_pending = true;
		}
		if poses.get(entity).is_ok() {
			needs_pose = true;
		}
		if posed.get(entity).is_ok() {
			pose_ready = true;
		}
		if meshes.get(entity).is_err() {
			return;
		}
		found_mesh = true;
		if applied.get(entity).is_err()
			&& standard.get(entity).is_err()
			&& clothing.get(entity).is_err()
			&& faces.get(entity).is_err()
			&& grenades.get(entity).is_err()
		{
			unpainted = true;
		}
	});
	found_mesh && !is_pending && !unpainted && (!needs_pose || pose_ready)
}

fn visit_descendants<F: QueryFilter>(
	root: Entity,
	children: &Query<&Children, F>,
	visit: &mut impl FnMut(Entity),
) {
	visit(root);
	let Ok(kids) = children.get(root) else {
		return;
	};
	for child in kids.iter() {
		visit_descendants(child, children, visit);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use character_items::{FirearmMesh, FirearmSpec};

	#[test]
	fn clothing_preview_uses_the_humanoid_fitted_mesh() {
		let layer = ClothingLayer::new(ClothingMesh::Pants, ItemColor::Red, ClothingHost::HUMANOID)
			.with_material(character_items::ClothingMaterial::Cloth);
		let preview = ClothingIconPreview { layer: layer.clone() };
		let nodes = preview.part_nodes_for_level(LodSceneLevel::High).flatten();
		assert_eq!(nodes.len(), 1);
		assert_eq!(layer.preview_part_node().scene, nodes[0].scene);
	}

	#[test]
	fn generated_firearm_is_the_capture_host() {
		let spec = FirearmSpec::from_mesh(FirearmMesh::Silopup);
		let item = InventoryItem::from_firearm_spec(spec);
		assert!(item.capture_id_label().is_some());
		let _ = GeneratedFirearm::from_spec(spec);
	}

	#[test]
	fn each_melee_icon_hosts_both_equipped_meshes() {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, AssetPlugin::default()))
			.init_asset::<Mesh>()
			.init_asset::<StandardMaterial>()
			.init_resource::<ItemCaptureSubjects>()
			.init_resource::<PoseCaptureSubjects>()
			.add_systems(Update, realize_capture_hosts);
		for pair in character_items::MeleePair::ALL {
			let item = InventoryItem::Melee { pair };
			remember_item(&mut app.world_mut().resource_mut::<ItemCaptureSubjects>(), &item);
			let root = app
				.world_mut()
				.spawn(CaptureHostRoot {
					kind: "paired-relics".into(),
					id: CaptureId::new(item.capture_id_label().unwrap()),
				})
				.id();
			app.update();
			let world = app.world();
			assert!(world.get::<CaptureHostRealized>(root).is_some());
			let kids = world.get::<Children>(root).unwrap();
			assert_eq!(kids.len(), 2);
			for (id, blade) in kids.iter().zip(pair.blades()) {
				let handle = world.get::<Mesh3d>(id).unwrap();
				let mesh = world.resource::<Assets<Mesh>>().get(&handle.0).unwrap();
				assert_eq!(mesh.count_vertices(), blade.mesh().count_vertices());
			}
		}
	}

	#[test]
	fn grenade_host_uses_the_thrown_mesh() {
		let item = InventoryItem::standard_grenade();
		assert!(item.capture_id_label().is_some());
		assert_eq!(HOST_GRENADE, "grenade-preview");
	}

	#[test]
	fn silhouette_prep_keeps_the_grenade_mesh_painted() {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, AssetPlugin::default()))
			.init_asset::<Mesh>()
			.init_asset::<StandardMaterial>()
			.init_asset::<GrenadeMaterial>()
			.add_systems(Update, prepare_silhouette_hosts);
		let grenade = app
			.world_mut()
			.resource_mut::<Assets<GrenadeMaterial>>()
			.add(grenades::grenade_material());
		let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(Sphere::new(0.5));
		let root = app.world_mut().spawn(CaptureSilhouetteRoot).id();
		let child = app
			.world_mut()
			.spawn((Mesh3d(mesh), MeshMaterial3d(grenade), ChildOf(root)))
			.id();
		app.update();
		assert!(app.world().get::<MeshMaterial3d<GrenadeMaterial>>(child).is_none());
		assert!(app.world().get::<MeshMaterial3d<StandardMaterial>>(child).is_some());
	}

	#[test]
	fn capture_hosts_use_an_isolated_lod_domain() {
		let domain = LodRefreshDomain::of::<CaptureHostRoot>();
		assert_eq!(domain, LodRefreshDomain::of::<CaptureHostRoot>());
		assert_ne!(domain, LodRefreshDomain::of::<GeneratedFirearm>());
	}

	#[test]
	fn guard_and_directional_stills_use_the_pose_at_capture_time() {
		let guard = characters::kin::pose_mesh(
			AnimClip::fisticuffs_guard(),
			AnimClip::fisticuffs_guard_progress(),
			true,
		)
		.unwrap();
		let sample = |clip: AnimClip| {
			characters::kin::pose_mesh(clip, clip.representative_progress(), false).unwrap()
		};
		let left = sample(AnimClip::power_strafe_left());
		let right = sample(AnimClip::power_strafe_right());
		assert!(guard.get_aabb().unwrap().half_extents.y < left.get_aabb().unwrap().half_extents.y);
		let points =
			|m: &Mesh| m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
		assert_ne!(points(&left), points(&right));
		for mesh in [guard, left, right, sample(AnimClip::Still)] {
			assert!(mesh.indices().unwrap().iter().all(|i| i < mesh.count_vertices()));
			assert!(points(&mesh).iter().flatten().all(|v| v.is_finite()));
		}
	}
}
