use crate::parts::lobe::{
	VfxStaticMesh, resolve_meshes, stamp_lobe_materials, sync_mesh_dissolve, tick_static_meshes,
};
use crate::{
	EffectDefinition, EffectLayer, LobeMaterial, MeshDissolve, MeshPart, ToonDissolveMaterial,
	VfxInstance, VfxLoadFailure, VfxSpawn,
};
use bevy::{prelude::*, time::TimeUpdateStrategy};

#[test]
fn static_meshes_wait_for_geometry_preserve_pose_and_have_independent_coverage()
-> Result<(), Box<dyn std::error::Error>> {
	let mut app = App::new();
	app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
		.init_asset::<Mesh>()
		.init_asset::<LobeMaterial>()
		.init_asset::<ToonDissolveMaterial>()
		.add_message::<VfxLoadFailure>()
		.insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(
			0.1,
		)))
		.add_systems(
			Update,
			(
				resolve_meshes,
				stamp_lobe_materials,
				tick_static_meshes,
				sync_mesh_dissolve,
				crate::lifecycle::tick_vfx_instances,
			)
				.chain(),
		)
		.add_systems(PostUpdate, crate::lifecycle::gate_vfx_instances);
	let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().reserve_handle();
	let local = Transform::from_xyz(0.3, 0.1, -0.5).with_scale(Vec3::new(1.0, 2.0, 0.5));
	let definition = EffectDefinition::new(
		"static",
		[EffectLayer::mesh(MeshPart::new(mesh.clone(), 1.0)).with_transform(local)],
	);
	let placement = Transform::from_xyz(2.0, 1.0, -3.0)
		.with_rotation(Quat::from_rotation_y(0.5))
		.with_scale(Vec3::splat(2.0));
	let a = crate::spawn_vfx(&mut app.world_mut().commands(), &definition, VfxSpawn::default());
	let b = crate::spawn_vfx(&mut app.world_mut().commands(), &definition, VfxSpawn::default());
	app.world_mut().commands().entity(a).insert(placement);
	app.world_mut().flush();
	app.update();
	assert!(!app.world().get::<VfxInstance>(a).ok_or("instance")?.armed);
	app.world_mut()
		.resource_mut::<Assets<Mesh>>()
		.insert(mesh.id(), Mesh::from(Cuboid::new(1.0, 1.0, 1.0)))?;
	app.update();
	assert!(app.world().get::<VfxInstance>(a).ok_or("instance")?.armed);
	let mut query = app.world_mut().query_filtered::<(
		Entity,
		&crate::membership::VfxMemberOf,
		&GlobalTransform,
		&MeshMaterial3d<ToonDissolveMaterial>,
	), With<VfxStaticMesh>>();
	let bodies: Vec<_> = query
		.iter(app.world())
		.map(|(entity, member, transform, material)| {
			(entity, member.root(), *transform, material.0.clone())
		})
		.collect();
	assert_eq!(bodies.len(), 2);
	let first = bodies.iter().find(|body| body.1 == a).ok_or("first mesh")?;
	let second = bodies.iter().find(|body| body.1 == b).ok_or("second mesh")?;
	assert_ne!(first.3, second.3);
	assert!(first.2.to_matrix().abs_diff_eq(placement.to_matrix() * local.to_matrix(), 1e-5));
	app.world_mut().get_mut::<MeshDissolve>(first.0).ok_or("coverage")?.0 = 0.75;
	app.update();
	let materials = app.world().resource::<Assets<ToonDissolveMaterial>>();
	assert_eq!(materials.get(&first.3).ok_or("first material")?.dissolve(), 0.75);
	assert_eq!(materials.get(&second.3).ok_or("second material")?.dissolve(), 0.0);
	app.world_mut().entity_mut(a).despawn();
	app.update();
	assert_eq!(app.world_mut().query::<&VfxStaticMesh>().iter(app.world()).count(), 1);
	for _ in 0..15 {
		app.update();
	}
	assert!(app.world().get_entity(b).is_err());
	assert_eq!(app.world_mut().query::<&VfxStaticMesh>().iter(app.world()).count(), 0);
	Ok(())
}
