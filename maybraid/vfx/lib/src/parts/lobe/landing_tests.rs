use crate::membership::VfxMemberOf;
use crate::parts::lobe::{
	LobeAnimation, VfxLobe, resolve_meshes, stamp_lobe_materials, tick_lobes,
};
use crate::{
	EffectDefinition, LandingLobes, LobeMaterial, MeshRef, ToonDissolveMaterial, VfxInstance,
	VfxLoadFailure, VfxSpawn,
};
use bevy::{prelude::*, time::TimeUpdateStrategy};

fn app() -> App {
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
				tick_lobes,
				crate::lifecycle::tick_vfx_instances,
			)
				.chain(),
		)
		.add_systems(PostUpdate, crate::lifecycle::gate_vfx_instances);
	app
}

#[test]
fn deferred_landing_uses_local_pose_independent_materials_and_shared_clock()
-> Result<(), Box<dyn std::error::Error>> {
	let mut app = app();
	let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().reserve_handle();
	let composition =
		LandingLobes { meshes: std::array::from_fn(|_| MeshRef::from(mesh.clone())), ..default() };
	let layer_offset = Vec3::new(0.4, 0.1, -0.3);
	let definition =
		EffectDefinition::new("landing", composition.layers().translated(layer_offset));
	let root_pose = Transform::from_xyz(3.0, 1.0, -2.0)
		.with_rotation(Quat::from_rotation_y(0.5))
		.with_scale(Vec3::splat(2.0));
	let root = crate::spawn_vfx(
		&mut app.world_mut().commands(),
		&definition,
		VfxSpawn { seed: Some(13), ..default() },
	);
	app.world_mut().commands().entity(root).insert(root_pose);
	app.world_mut().flush();
	app.update();
	assert!(!app.world().get::<VfxInstance>(root).ok_or("root")?.armed);
	app.update();
	assert_eq!(app.world().get::<VfxInstance>(root).ok_or("root")?.age, 0.0);
	app.world_mut()
		.resource_mut::<Assets<Mesh>>()
		.insert(mesh.id(), Sphere::new(0.5).mesh().uv(8, 8))?;
	app.update();
	assert!(app.world().get::<VfxInstance>(root).ok_or("root")?.armed);
	assert_eq!(app.world_mut().query::<&VfxLobe>().iter(app.world()).count(), 16);
	assert!(app.world_mut().query::<&VfxLobe>().iter(app.world()).all(|l| l.age == 0.0));
	app.update();
	let mut bodies = app.world_mut().query::<(
		&VfxLobe,
		&GlobalTransform,
		&Visibility,
		&Mesh3d,
		&MeshMaterial3d<ToonDissolveMaterial>,
	)>();
	let mut handles = std::collections::HashSet::new();
	let mut waiting = 0;
	for (lobe, global, visible, geometry, material) in bodies.iter(app.world()) {
		assert_eq!(geometry.0, mesh);
		handles.insert(material.0.id());
		let LobeAnimation::Landing { puff, config } = &lobe.motion else {
			return Err("motion".into());
		};
		if let Some(state) = config.state(puff, lobe.age) {
			assert_eq!(*visible, Visibility::Inherited);
			let expected = root_pose.transform_point(layer_offset + state.transform.translation);
			assert!((global.translation() - expected).length() < 1e-5);
		} else {
			waiting += 1;
			assert_eq!(*visible, Visibility::Hidden);
		}
	}
	assert_eq!(handles.len(), 16);
	assert!(waiting > 0);
	let paused_age = app.world().get::<VfxInstance>(root).ok_or("root")?.age;
	app.world_mut().resource_mut::<Time<Virtual>>().pause();
	app.update();
	assert_eq!(app.world().get::<VfxInstance>(root).ok_or("root")?.age, paused_age);
	app.world_mut().resource_mut::<Time<Virtual>>().unpause();
	for _ in 0..15 {
		app.update();
	}
	assert!(app.world().get_entity(root).is_err());
	assert_eq!(app.world_mut().query::<&VfxMemberOf>().iter(app.world()).count(), 0);
	Ok(())
}

#[test]
fn delayed_mesh_kit_starts_together_after_last_dependency_and_stamps_before_motion()
-> Result<(), Box<dyn std::error::Error>> {
	let mut app = app();
	let handles: [Handle<Mesh>; 3] =
		std::array::from_fn(|_| app.world_mut().resource_mut::<Assets<Mesh>>().reserve_handle());
	let composition = LandingLobes { meshes: handles.clone().map(MeshRef::from), ..default() };
	let definition = EffectDefinition::new("delayed kit", composition.layers().delayed(0.2));
	let root = crate::spawn_vfx(
		&mut app.world_mut().commands(),
		&definition,
		VfxSpawn { seed: Some(13), ..default() },
	);
	app.world_mut().flush();
	for _ in 0..4 {
		app.update();
	}
	assert!(app.world().get::<VfxInstance>(root).ok_or("root")?.armed);
	for handle in &handles[..2] {
		app.world_mut()
			.resource_mut::<Assets<Mesh>>()
			.insert(handle.id(), Sphere::new(0.5).mesh().uv(8, 8))?;
		app.update();
		assert_eq!(app.world_mut().query::<&VfxLobe>().iter(app.world()).count(), 0);
	}
	for _ in 0..8 {
		app.update();
	}
	assert!(app.world().get_entity(root).is_ok(), "pending geometry must keep a late layer alive");
	app.world_mut()
		.resource_mut::<Assets<Mesh>>()
		.insert(handles[2].id(), Sphere::new(0.5).mesh().uv(8, 8))?;
	app.update();
	let mut bodies = app.world_mut().query::<(&VfxLobe, &MeshMaterial3d<ToonDissolveMaterial>)>();
	assert_eq!(bodies.iter(app.world()).count(), 16);
	let materials = app.world().resource::<Assets<ToonDissolveMaterial>>();
	for (lobe, material) in bodies.iter(app.world()) {
		assert!((lobe.age - 0.1).abs() < 1e-6);
		let LobeAnimation::Landing { puff, config } = &lobe.motion else {
			return Err("motion".into());
		};
		if let Some(state) = config.state(puff, lobe.age) {
			assert_eq!(materials.get(&material.0).ok_or("material")?.cutoff(), state.threshold);
		}
	}
	app.world_mut().entity_mut(root).despawn();
	app.update();
	assert_eq!(app.world_mut().query::<&VfxLobe>().iter(app.world()).count(), 0);
	Ok(())
}
