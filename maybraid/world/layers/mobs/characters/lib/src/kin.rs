//! Optional Kin look development on a real character's visual root.
//! The controller, rig, sockets and inventory continue to use the normal recipe.

use bevy::{
	camera::visibility::VisibilitySystems, ecs::relationship::RelationshipTarget, prelude::*,
};
use scene_ref::SceneRefRoot;
mod footwork;
mod gpu;
mod parts;
mod pose;
mod recipe;
pub use parts::{pose_mesh, Assemble};
pub use recipe::*;
mod runtime;
mod travelers;
pub use runtime::{FirstPersonArms, KinAnimated};
pub use travelers::PlayerRig;

use crate::{ConceptSpecies, LocomotionCapsule};

/// Zero-based member of a three-model study. The two fish are concept-only.
#[derive(Component)]
pub struct KinPreview {
	mesh: Handle<Mesh>,
}

impl KinPreview {
	pub fn path(species: ConceptSpecies, member: u8) -> String {
		format!("characters/kin/{}-{}.glb", species.label(), member % 3)
	}

	/// The baked mesh is one unit high, feet at 0, forward +Z.
	pub fn spawn(
		commands: &mut Commands,
		assets: &AssetServer,
		root: Entity,
		species: ConceptSpecies,
		member: u8,
		hull: LocomotionCapsule,
	) -> Entity {
		let path = Self::path(species, member);
		let label = GltfAssetLabel::Primitive { mesh: 0, primitive: 0 };
		let mesh = assets.load(label.from_asset(path.clone()));
		let half = hull.half_height();
		let height = half + hull.preview_aabb().max.y;
		let mut entity = commands.spawn((
			Name::new(path),
			Self { mesh },
			Transform::from_xyz(0., -half, 0.).with_scale(Vec3::splat(height)),
			Visibility::Inherited,
			ChildOf(root),
		));
		if matches!(
			species,
			ConceptSpecies::Braidman | ConceptSpecies::Chupri | ConceptSpecies::Hars
		) {
			entity.insert(runtime::Request { species, member: member % 3, binding: None });
		}
		entity.id()
	}
}

pub struct KinPreviewPlugin;

impl Plugin for KinPreviewPlugin {
	fn build(&self, app: &mut App) {
		bevy::asset::embedded_asset!(app, "kin/skin.wesl");
		app.init_asset::<gpu::Binding>()
			.init_asset_loader::<gpu::Loader>()
			.init_asset::<travelers::Fit>()
			.init_asset_loader::<travelers::Loader>()
			.add_systems(Update, travelers::assemble.before(runtime::bind))
			.init_asset::<parts::Kit>()
			.init_asset_loader::<parts::KitLoader>()
			.add_systems(Update, parts::assemble.before(runtime::bind))
			.add_plugins(MaterialPlugin::<gpu::Wash>::default())
			.add_systems(Startup, runtime::setup)
			.add_systems(Update, (resolve_mesh, runtime::bind))
			.add_systems(
				PostUpdate,
				runtime::publish
					.after(bevy::transform::TransformSystems::Propagate)
					.before(bevy::asset::AssetEventSystems),
			)
			.add_systems(PostUpdate, mask_originals.before(VisibilitySystems::VisibilityPropagate));
	}
}

fn resolve_mesh(
	mut commands: Commands,
	assets: Res<AssetServer>,
	mut materials: ResMut<Assets<StandardMaterial>>,
	mut shared: Local<Option<Handle<StandardMaterial>>>,
	pending: Query<(Entity, &KinPreview), (Without<Mesh3d>, Without<runtime::Request>)>,
) {
	for (entity, preview) in &pending {
		match assets.load_state(preview.mesh.id()) {
			bevy::asset::LoadState::Loaded => {
				let material = shared.get_or_insert_with(|| {
					materials.add(StandardMaterial { unlit: true, cull_mode: None, ..default() })
				});
				commands
					.entity(entity)
					.insert((Mesh3d(preview.mesh.clone()), MeshMaterial3d(material.clone())));
			}
			bevy::asset::LoadState::Failed(err) => {
				warn!("Kin preview failed, keeping original character: {err}");
				commands.entity(entity).try_despawn();
			}
			_ => {}
		}
	}
}

/// Fixed assembly members may arrive after the study. Never hide the root,
/// unrelated children or an original whose replacement failed to load.
fn mask_originals(
	ready: Query<&ChildOf, (With<KinPreview>, With<Mesh3d>)>,
	roots: Query<(&Children, Option<&crate::CharacterMembers>)>,
	mut parts: Query<&mut Visibility, Or<(With<SceneRefRoot>, With<rigs::AssemblyHost>)>>,
) {
	for parent in &ready {
		let Ok((children, members)) = roots.get(parent.parent()) else { continue };
		// The editor wraps its members in LOD level roots. Socketed parts
		// also reparent to bones, but retain their assembly membership.
		for child in children.iter().chain(members.into_iter().flat_map(|m| m.iter())) {
			if let Ok(mut visible) = parts.get_mut(child) {
				visible.set_if_neq(Visibility::Hidden);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use scene_ref::SceneRef;

	#[test]
	fn only_ready_replacements_mask_their_own_assembly() {
		let mut app = App::new();
		app.add_systems(Update, mask_originals);
		let root = app.world_mut().spawn_empty().id();
		let other = app.world_mut().spawn_empty().id();
		let member = |app: &mut App, parent| {
			app.world_mut()
				.spawn((
					ChildOf(parent),
					Visibility::Inherited,
					SceneRefRoot(SceneRef::glb("test.glb")),
				))
				.id()
		};
		let original = member(&mut app, root);
		let neighbor = member(&mut app, other);
		let level = app.world_mut().spawn(ChildOf(root)).id();
		let nested = app
			.world_mut()
			.spawn((
				rigs::AssemblyHost,
				rigs::MemberOf(root),
				ChildOf(level),
				Visibility::Inherited,
			))
			.id();
		let preview = app
			.world_mut()
			.spawn((ChildOf(root), Visibility::Inherited, KinPreview { mesh: default() }))
			.id();
		app.update();
		assert_eq!(app.world().get::<Visibility>(original), Some(&Visibility::Inherited));
		app.world_mut().entity_mut(preview).insert(Mesh3d::default());
		app.update();
		assert_eq!(app.world().get::<Visibility>(original), Some(&Visibility::Hidden));
		assert_eq!(app.world().get::<Visibility>(preview), Some(&Visibility::Inherited));
		assert_eq!(app.world().get::<Visibility>(nested), Some(&Visibility::Hidden));
		assert_eq!(app.world().get::<Visibility>(neighbor), Some(&Visibility::Inherited));
		let late = member(&mut app, root);
		app.update();
		assert_eq!(app.world().get::<Visibility>(late), Some(&Visibility::Hidden));
	}

	#[test]
	fn each_concept_has_three_baked_models() {
		let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../../assets");
		for &species in ConceptSpecies::ALL {
			for member in 0..3 {
				let path = assets.join(KinPreview::path(species, member));
				assert!(path.is_file(), "missing {}", path.display());
			}
		}
	}
}
