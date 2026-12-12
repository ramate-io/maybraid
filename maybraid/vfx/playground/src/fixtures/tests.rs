use bevy::prelude::*;
use bevy::scene::ScenePlugin;
use maybraid_vfx::{EffectPart, PackagedFlipbook, PackagedVolumeFlipbook};

use crate::commands::VfxShowRequest;
use crate::fixtures::PlaygroundFixtures;
use crate::inspector::PreviewInspector;
use crate::preview::{PreviewRecipes, PreviewSelection};
use crate::volume_demo::VolumeDemo;
use crate::VfxPreviewAppExt;

fn app() -> App {
	let mut app = App::new();
	app.add_plugins((MinimalPlugins, AssetPlugin::default(), ScenePlugin, TransformPlugin))
		.init_asset::<Mesh>()
		.init_asset::<StandardMaterial>()
		.init_asset::<PackagedFlipbook>()
		.init_asset::<PackagedVolumeFlipbook>()
		.register_vfx_preview("volume-demo", || VolumeDemo)
		.add_observer(VolumeDemo::add_occluder);
	PlaygroundFixtures::register(&mut app);
	app
}

fn spawn(app: &mut App, name: &str) -> Result<Entity, Box<dyn std::error::Error>> {
	let preview = app
		.world()
		.resource::<PreviewRecipes>()
		.build(name, Default::default())
		.ok_or("missing fixture")?;
	let request = VfxShowRequest {
		preset: Default::default(),
		effect: name.into(),
		scale: 2.0,
		intensity: 1.0,
		distance: 4.0,
		seed: Some(7),
		playback: 1.0,
	};
	let (root, _) = preview.spawn(
		&mut app.world_mut().commands(),
		&request,
		&PreviewSelection::default(),
		&mut PreviewInspector::default(),
	);
	app.world_mut().flush();
	Ok(root)
}

#[test]
fn registered_comparisons_keep_shared_motion_and_fixed_coverage(
) -> Result<(), Box<dyn std::error::Error>> {
	let app = app();
	let registry = app.world().resource::<PreviewRecipes>();
	let mesh = registry
		.build("motion-mesh", Default::default())
		.ok_or("mesh comparison")?
		.definition;
	let volume = registry
		.build("motion-volume", Default::default())
		.ok_or("volume comparison")?
		.definition;
	assert_eq!(mesh.layers.len(), 5);
	assert_eq!(volume.layers.len(), 5);
	for (mesh, volume) in mesh.layers.iter().zip(&volume.layers) {
		assert_eq!(mesh.transform, volume.transform);
		assert_eq!(mesh.delay, volume.delay);
		let mesh_motion = mesh.motion.as_ref().ok_or("mesh motion")?;
		let volume_motion = volume.motion.as_ref().ok_or("volume motion")?;
		assert_eq!(
			mesh_motion.transform(mesh.transform, 0.5),
			volume_motion.transform(volume.transform, 0.5)
		);
		assert!(matches!(mesh.part, EffectPart::Mesh(_)));
		assert!(matches!(volume.part, EffectPart::VolumeFlipbook(_)));
	}
	let surface = registry
		.build("toon-surface", Default::default())
		.ok_or("surface comparison")?
		.definition;
	let mut coverage = Vec::new();
	for layer in &surface.layers {
		let EffectPart::Mesh(mesh) = &layer.part else {
			return Err("expected mesh comparison".into());
		};
		coverage.push(mesh.dissolve);
	}
	assert_eq!(coverage, vec![0.0, 0.5, 1.0]);
	Ok(())
}

#[test]
fn comparison_props_follow_placement_and_disappear_with_the_preview(
) -> Result<(), Box<dyn std::error::Error>> {
	let mut app = app();
	let surface = spawn(&mut app, "toon-surface")?;
	let volume = spawn(&mut app, "volume-demo")?;
	app.update();
	let props: Vec<_> = app
		.world_mut()
		.query::<(Entity, &Name, &GlobalTransform)>()
		.iter(app.world())
		.filter(|(_, name, _)| {
			matches!(name.as_str(), "toon-surface-backdrop" | "volume-demo-occluder")
		})
		.map(|(entity, name, pose)| (entity, name.to_string(), pose.translation()))
		.collect();
	assert_eq!(props.len(), 4);
	let mut backdrop_x = Vec::new();
	for (_, name, position) in &props {
		if name == "toon-surface-backdrop" {
			assert!((position.z - 3.0).abs() < 1e-6);
			backdrop_x.push(position.x);
		}
	}
	backdrop_x.sort_by(f32::total_cmp);
	assert_eq!(backdrop_x, vec![-4.0, 0.0, 4.0]);
	app.world_mut().entity_mut(surface).despawn();
	for (entity, name, _) in &props {
		assert_eq!(app.world().get_entity(*entity).is_ok(), name == "volume-demo-occluder");
	}
	app.world_mut().entity_mut(volume).despawn();
	for (entity, _, _) in props {
		assert!(app.world().get_entity(entity).is_err());
	}
	Ok(())
}
