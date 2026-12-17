//! Opt-in painterly review stage. All color, atmosphere and shadows are rendered
//! by the engine; source trees and their placements are never edited here.

use bevy::{
	asset::RenderAssetUsages,
	image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
	light::{CascadeShadowConfig, CascadeShadowConfigBuilder, NotShadowCaster},
	math::Affine2,
	mesh::VertexAttributeValues,
	prelude::*,
	render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::{
	capture::{CaptureShot, FillSky, KeySun},
	pilot::PatchFixture,
};

#[derive(Component)]
struct ArtSky;

/// Capture readiness checks the real stage assets and camera visibility.
#[derive(Component)]
pub(crate) struct ArtStageMesh;

#[derive(Component)]
struct ArtGround(Handle<StandardMaterial>);

#[derive(Resource)]
struct ArtAssets {
	meadow_material: Handle<StandardMaterial>,
	sky_mesh: Handle<Mesh>,
	sky_material: Handle<StandardMaterial>,
}

/// Restore the exact old stage before applying either another art shot or one
/// of the pre-existing comparison shots.
pub fn clear(world: &mut World) {
	if let Some(mut inventory) = world.get_resource_mut::<crate::pilot::PilotInventory>() {
		inventory.0 = inventory
			.0
			.lines()
			.filter(|line| !line.starts_with("art_stage:"))
			.collect::<Vec<_>>()
			.join("\n")
			+ "\n";
	}
	let ground: Vec<_> = world
		.query::<(Entity, &ArtGround)>()
		.iter(world)
		.map(|(entity, original)| (entity, original.0.clone()))
		.collect();
	for (entity, original) in ground {
		world
			.entity_mut(entity)
			.insert(MeshMaterial3d(original))
			.remove::<ArtGround>()
			.remove::<ArtStageMesh>();
	}
	let skies: Vec<_> = world.query_filtered::<Entity, With<ArtSky>>().iter(world).collect();
	for entity in skies {
		world.entity_mut(entity).despawn();
	}
	let cameras: Vec<_> = world.query_filtered::<Entity, With<Camera3d>>().iter(world).collect();
	for entity in cameras {
		world.entity_mut(entity).remove::<DistanceFog>();
	}
	let lights: Vec<_> = world.query_filtered::<Entity, With<KeySun>>().iter(world).collect();
	for entity in lights {
		world.entity_mut(entity).insert(CascadeShadowConfig::default());
	}
}

pub fn apply(world: &mut World, shot: &CaptureShot) {
	if !world.contains_resource::<ArtAssets>() {
		install_assets(world);
	}
	let (camera, target) = if let Some(fixture) = world.get_resource::<PatchFixture>() {
		fixture.art_pose(shot.name.contains("-edge-"))
	} else {
		crate::pilot::pose(shot)
	};
	let distance = camera.distance(target);
	let fog_start = (distance * 1.05).max(180.0);
	let fog_end = (distance * 4.0).max(2000.0);
	let fog_color = Color::srgb(0.76, 0.83, 0.84);
	world.insert_resource(ClearColor(fog_color));
	world.insert_resource(GlobalAmbientLight {
		color: Color::srgb(0.67, 0.79, 0.94),
		brightness: 500.0,
		affects_lightmapped_meshes: true,
	});
	for (mut light, mut transform) in world
		.query_filtered::<(&mut DirectionalLight, &mut Transform), With<KeySun>>()
		.iter_mut(world)
	{
		light.illuminance = 22_000.0;
		light.color = Color::srgb(1.0, 0.93, 0.80);
		transform.rotation = Quat::from_euler(EulerRot::XYZ, -0.88, -0.65, 0.0);
	}
	for mut light in world.query_filtered::<&mut DirectionalLight, With<FillSky>>().iter_mut(world)
	{
		light.illuminance = 4_500.0;
		light.color = Color::srgb(0.60, 0.77, 1.0);
	}
	let lights: Vec<_> = world.query_filtered::<Entity, With<KeySun>>().iter(world).collect();
	for entity in lights {
		world.entity_mut(entity).insert(
			CascadeShadowConfigBuilder {
				num_cascades: 2,
				first_cascade_far_bound: 90.0,
				maximum_distance: 400.0,
				..default()
			}
			.build(),
		);
	}
	let cameras: Vec<_> = world.query_filtered::<Entity, With<Camera3d>>().iter(world).collect();
	for entity in cameras {
		world.entity_mut(entity).insert(DistanceFog {
			color: fog_color,
			directional_light_color: Color::NONE,
			directional_light_exponent: 8.0,
			falloff: FogFalloff::Linear { start: fog_start, end: fog_end },
		});
	}
	let meadow_material = world.resource::<ArtAssets>().meadow_material.clone();
	let ground: Vec<_> = world
		.query::<(Entity, &Name, &Mesh3d, &MeshMaterial3d<StandardMaterial>, Option<&ArtGround>)>()
		.iter(world)
		.filter(|(_, name, _, _, _)| name.as_str() == "world-forest-ground")
		.map(|(entity, _, mesh, material, original)| {
			(
				entity,
				mesh.0.clone(),
				original.map_or_else(|| material.0.clone(), |original| original.0.clone()),
			)
		})
		.collect();
	for (entity, _mesh, original) in ground {
		world.entity_mut(entity).insert((
			ArtGround(original),
			ArtStageMesh,
			MeshMaterial3d(meadow_material.clone()),
		));
	}
	let far = world
		.query_filtered::<&Projection, With<Camera3d>>()
		.iter(world)
		.find_map(|projection| match projection {
			Projection::Perspective(p) => Some(p.far),
			_ => None,
		})
		.unwrap_or(2000.0);
	let assets = world.resource::<ArtAssets>();
	let (mesh, material) = (assets.sky_mesh.clone(), assets.sky_material.clone());
	let sky_transform = Transform::from_translation(camera).with_scale(Vec3::splat(far * 0.94));
	let existing = world.query_filtered::<Entity, With<ArtSky>>().iter(world).next();
	if let Some(entity) = existing {
		world.entity_mut(entity).insert(sky_transform);
	} else {
		world.spawn((
			ArtSky,
			ArtStageMesh,
			Name::new("art-review-gradient-sky"),
			Mesh3d(mesh),
			MeshMaterial3d(material),
			sky_transform,
			NotShadowCaster,
		));
	}

	if let Some(mut inventory) = world.get_resource_mut::<crate::pilot::PilotInventory>() {
		// Inventory is retained between views; replace the previous stage receipt.
		inventory.0 = inventory
			.0
			.lines()
			.filter(|line| !line.starts_with("art_stage:"))
			.collect::<Vec<_>>()
			.join("\n")
			+ "\n";
		inventory.0.push_str(&format!("art_stage: meadow_mapping=whole_ground_once sky=vertex_gradient fog_color_srgb=(0.76,0.83,0.84) fog_start_m={fog_start} fog_end_m={fog_end} key_lux=22000 fill_lux=4500 ambient=500 shadow_cascades=2 shadow_distance_m=400\n"));
	}
}

fn install_assets(world: &mut World) {
	const SIDE: u32 = 256;
	let mut pixels = Vec::with_capacity((SIDE * SIDE * 4) as usize);
	for y in 0..SIDE {
		for x in 0..SIDE {
			let u = x as f32 / SIDE as f32 * std::f32::consts::TAU;
			let v = y as f32 / SIDE as f32 * std::f32::consts::TAU;
			// One nonperiodic, quiet wash covers the entire ground. Broad
			// frequencies avoid the visible checker/stripes of repeated tiles.
			let wash = (0.5
				+ 0.18 * (0.7 * u + 0.43 * v + 1.2).sin()
				+ 0.10 * (1.31 * u - 0.83 * v + 0.7).cos()
				+ 0.06 * (2.17 * u + 1.71 * v + 2.4).sin())
			.clamp(0.0, 1.0);
			let green = Vec3::new(0.33, 0.45, 0.20);
			let gold = Vec3::new(0.38, 0.49, 0.23);
			let color = green.lerp(gold, wash);
			pixels.extend([
				(color.x * 255.0) as u8,
				(color.y * 255.0) as u8,
				(color.z * 255.0) as u8,
				255,
			]);
		}
	}
	let mut texture = Image::new(
		Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 },
		TextureDimension::D2,
		pixels,
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::default(),
	);
	texture.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
		address_mode_u: ImageAddressMode::ClampToEdge,
		address_mode_v: ImageAddressMode::ClampToEdge,
		..ImageSamplerDescriptor::linear()
	});
	let meadow = world.resource_mut::<Assets<Image>>().add(texture);
	let mut sky = Sphere::new(1.0).mesh().uv(48, 24);
	if let Some(VertexAttributeValues::Float32x3(positions)) =
		sky.attribute(Mesh::ATTRIBUTE_POSITION)
	{
		let colors: Vec<[f32; 4]> = positions
			.iter()
			.map(|p| {
				let t = p[1].max(0.0).powf(0.65);
				let horizon = Vec3::new(0.76, 0.83, 0.84);
				let zenith = Vec3::new(0.20, 0.48, 0.76);
				let color = horizon.lerp(zenith, t);
				Color::srgb(color.x, color.y, color.z).to_linear().to_f32_array()
			})
			.collect();
		sky.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
	}
	let sky_mesh = world.resource_mut::<Assets<Mesh>>().add(sky);
	let sky_material = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
		unlit: true,
		cull_mode: None,
		fog_enabled: false,
		..default()
	});
	let meadow_material = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
		base_color: Color::WHITE,
		base_color_texture: Some(meadow.clone()),
		uv_transform: Affine2::IDENTITY,
		perceptual_roughness: 1.0,
		..default()
	});
	world.insert_resource(ArtAssets { meadow_material, sky_mesh, sky_material });
}
