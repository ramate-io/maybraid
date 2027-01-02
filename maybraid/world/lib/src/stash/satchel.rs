//! One shared, vertex-painted travel bag per drop, including the bedroll,
//! harness, flap and sun clasp. No item scenes or weapon rigs on the ground.
use super::{StashPolicy, WorldStash};
use crate::inventory_drop::StashToss;
use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::prelude::*;
use lod_avian::PhysicsInteractionLayer;

#[derive(Component)]
struct Landed;

pub(super) fn configure(app: &mut App) {
	app.add_systems(PostUpdate, (dress, land).before(TransformSystems::Propagate));
}

fn dress(
	mut commands: Commands,
	mut assets: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>)>>,
	meshes: Option<ResMut<Assets<Mesh>>>,
	materials: Option<ResMut<Assets<StandardMaterial>>>,
	loose: Query<(Entity, &StashPolicy), (With<WorldStash>, Without<Mesh3d>)>,
) {
	let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
	for (id, policy) in &loose {
		if policy.persist {
			continue;
		}
		let (mesh, paint) = assets.get_or_insert_with(|| {
			(meshes.add(bag_mesh()), materials.add(StandardMaterial { unlit: true, ..default() }))
		});
		commands
			.entity(id)
			.insert((Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone())));
	}
}

// The hit position can be on the upper body. Cast once after a toss finishes,
// ignoring bodies and sensors, so both the prompt and the bag sit on the floor.
fn land(
	mut commands: Commands,
	spatial: Option<SpatialQuery>,
	mut loose: Query<
		(Entity, &mut Transform, &StashPolicy),
		(With<WorldStash>, Without<Landed>, Without<StashToss>),
	>,
) {
	let Some(spatial) = spatial else { return };
	let filter = SpatialQueryFilter::from_mask(PhysicsInteractionLayer::Fixed);
	for (id, mut at, policy) in &mut loose {
		if policy.persist {
			continue;
		}
		let top = at.translation + Vec3::Y * 0.55;
		if let Some(hit) = spatial.cast_ray(top, Dir3::NEG_Y, 8., false, &filter) {
			at.translation.y = top.y - hit.distance + 0.025;
			let up = hit.normal.normalize_or(Vec3::Y);
			if up.y > 0.5 {
				at.rotation = Quat::from_rotation_arc(Vec3::Y, up) * at.rotation;
			}
		}
		commands.entity(id).insert(Landed);
	}
}

fn bag_mesh() -> Mesh {
	let leather = [0.20, 0.066, 0.038, 1.];
	let hide = [0.43, 0.16, 0.058, 1.];
	let teal = [0.033, 0.205, 0.196, 1.];
	let dark = [0.021, 0.070, 0.077, 1.];
	let brass = [0.98, 0.57, 0.14, 1.];
	let sun = [1., 0.89, 0.46, 1.];
	let mut bag: Option<Mesh> = None;
	let mut piece = |mut mesh: Mesh, scale: Vec3, at: Vec3, rot: Quat, paint: [f32; 4]| {
		mesh.transform_by(Transform { translation: at, rotation: rot, scale });
		let normals = mesh.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap();
		let colors: Vec<[f32; 4]> = normals
			.iter()
			.map(|n| {
				let light = 0.83 + 0.22 * n[1] - 0.12 * n[0];
				[paint[0] * light, paint[1] * light, paint[2] * light, 1.]
			})
			.collect();
		mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
		if let Some(first) = bag.as_mut() {
			first.merge(&mesh).expect("painted bag geometry");
		} else {
			bag = Some(mesh);
		}
	};
	let block = || Mesh::from(Cuboid::default());
	let soft = || Sphere::new(1.).mesh().ico(1).unwrap();
	let roll = || Cylinder::new(1., 1.).mesh().resolution(12).build();
	let side = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
	let straight = Quat::IDENTITY;
	let v = Vec3::new;
	piece(soft(), v(0.36, 0.335, 0.232), v(0., 0.307, 0.), straight, hide);
	piece(block(), v(0.51, 0.43, 0.35), v(0., 0.273, 0.), straight, leather);
	piece(soft(), v(0.328, 0.17, 0.176), v(0., 0.417, 0.115), straight, teal);
	piece(block(), v(0.48, 0.135, 0.078), v(0., 0.214, 0.209), straight, hide);
	piece(roll(), v(0.117, 0.81, 0.117), v(0., 0.608, 0.), side, teal);
	for sign in [-1., 1.] {
		piece(roll(), v(0.085, 0.018, 0.085), v(sign * 0.407, 0.608, 0.), side, dark);
		piece(roll(), v(0.056, 0.02, 0.056), v(sign * 0.41, 0.608, 0.), side, teal);
		piece(roll(), v(0.124, 0.054, 0.124), v(sign * 0.218, 0.608, 0.), side, leather);
		piece(roll(), v(0.119, 0.018, 0.119), v(sign * 0.345, 0.608, 0.), side, brass);
		piece(block(), v(0.045, 0.445, 0.04), v(sign * 0.19, 0.297, 0.244), straight, leather);
		piece(block(), v(0.058, 0.047, 0.023), v(sign * 0.19, 0.294, 0.27), straight, brass);
		piece(block(), v(0.048, 0.431, 0.046), v(sign * 0.16, 0.30, -0.2), straight, dark);
	}
	piece(
		block(),
		v(0.13, 0.13, 0.03),
		v(0., 0.395, 0.287),
		Quat::from_rotation_z(std::f32::consts::FRAC_PI_4),
		brass,
	);
	piece(soft(), v(0.052, 0.052, 0.027), v(0., 0.395, 0.306), straight, sun);
	// The primitives supply UVs, but the bag is entirely vertex painted.
	// Match the painted world layout so the first drop can reuse its opaque,
	// depth and shadow pipelines instead of compiling variants mid-encounter.
	let mut mesh = bag.unwrap();
	mesh.remove_attribute(Mesh::ATTRIBUTE_UV_0);
	mesh
}

#[test]
fn bag_is_one_painted_mesh() {
	let mesh = bag_mesh();
	assert_eq!(mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap().len(), mesh.count_vertices());
	assert!(mesh.count_vertices() < 2500);
	assert!(!mesh.contains_attribute(Mesh::ATTRIBUTE_UV_0));
	assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_NORMAL));
}
