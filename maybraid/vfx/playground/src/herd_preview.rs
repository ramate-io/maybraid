//! Deterministic actor and terrain inputs for the non-contact herd preview.
use std::sync::Arc;

use crate::preview::{PreviewEffect, PreviewRecipes};
use bevy::{
	asset::RenderAssetUsages,
	math::{DVec2, DVec3},
	mesh::{Indices, PrimitiveTopology},
	prelude::*,
};
use maybraid_vfx::{
	effects::herd_dust::{
		BodyExtent, EmitterInput, Ground, Heightfield, HerdDust, HerdDustPlugin, HerdInput,
		HerdSettings, Mode, Style,
	},
	VfxInstance,
};

#[derive(Component)]
struct HerdPreview {
	count: usize,
	uneven: bool,
}

#[derive(Component)]
struct Actors {
	entities: Vec<Entity>,
	terrain: Arc<Heightfield>,
}

pub(crate) fn register(app: &mut App) {
	app.add_plugins(HerdDustPlugin).init_resource::<PreviewRecipes>();
	let mut registry = app.world_mut().resource_mut::<PreviewRecipes>();
	for (style, mode) in [
		(Style::Cartoon, Mode::Trail),
		(Style::Combined, Mode::Trail),
		(Style::Cartoon, Mode::Cloud),
		(Style::Combined, Mode::Cloud),
	] {
		let settings = HerdSettings { mode, style, spacing: 0.58, coverage: 1. };
		for (suffix, count, uneven) in [("", 12, false), ("-uneven", 20, true)] {
			registry.register(format!("{}{suffix}", settings.name()), move |preset| {
				PreviewEffect::controller(settings.name(), preset, move |commands, spawn| {
					let herd = HerdDust::spawn(commands, settings.with_preset(preset), spawn);
					commands.entity(herd).insert(HerdPreview { count, uneven });
					herd
				})
			});
		}
	}
	app.add_systems(
		Update,
		(prepare, drive).chain().before(maybraid_vfx::lifecycle::tick_vfx_instances),
	);
}

fn prepare(
	mut commands: Commands,
	previews: Query<(Entity, &HerdPreview), Without<Actors>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<StandardMaterial>>,
) {
	for (root, preview) in &previews {
		let size = 49usize;
		let heights = (0..size * size)
			.map(|i| {
				let x = (i % size) as f64 * 0.5 - 12.;
				let z = (i / size) as f64 * 0.5 - 12.;
				if preview.uneven {
					// Keep the sampled surface above the host’s flat reference ground.
					0.38 + 0.20 * (x * 0.71).sin() + 0.13 * (z * 0.85).cos()
				} else {
					0.
				}
			})
			.collect::<Vec<_>>();
		let Ok(terrain) = Heightfield::new(
			DVec2::splat(-12.),
			0.5,
			[size; 2],
			1,
			heights,
			vec![true; size * size],
		) else {
			continue;
		};
		if preview.uneven {
			let points = (0..size * size)
				.map(|i| {
					[
						(i % size) as f32 * 0.5 - 12.,
						terrain.heights[i] as f32,
						(i / size) as f32 * 0.5 - 12.,
					]
				})
				.collect::<Vec<_>>();
			let normals = points
				.iter()
				.map(|&p| {
					terrain
						.sample(Vec3::from_array(p).as_dvec3())
						.map_or(Vec3::Y, |sample| sample.normal.as_vec3())
						.to_array()
				})
				.collect::<Vec<_>>();
			let mut indices = Vec::new();
			for z in 0..size - 1 {
				for x in 0..size - 1 {
					let i = (x + z * size) as u32;
					let d = size as u32;
					indices.extend([i, i + d, i + 1, i + 1, i + d, i + d + 1]);
				}
			}
			let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
				.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
				.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
				.with_inserted_indices(Indices::U32(indices));
			commands.spawn((
				ChildOf(root),
				Mesh3d(meshes.add(mesh)),
				MeshMaterial3d(materials.add(StandardMaterial {
					base_color: Color::srgb(0.43, 0.34, 0.22),
					..default()
				})),
				Transform::IDENTITY,
			));
		}
		let material = materials
			.add(StandardMaterial { base_color: Color::srgb(0.32, 0.49, 0.59), ..default() });
		let actors = (0..preview.count)
			.map(|i| {
				let height = height(i);
				commands
					.spawn((
						ChildOf(root),
						Mesh3d(meshes.add(Capsule3d::new(0.18, height - 0.36))),
						MeshMaterial3d(material.clone()),
						Transform::IDENTITY,
					))
					.id()
			})
			.collect();
		commands
			.entity(root)
			.insert(Actors { entities: actors, terrain: Arc::new(terrain) });
	}
}
fn height(i: usize) -> f32 {
	0.72 + (i % 5) as f32 * 0.18
}
fn actor_position(age: f32, i: usize) -> Vec2 {
	let offset = Vec2::new((i % 5) as f32 * 0.71 - 1.42, (i / 5) as f32 * 0.66 - 0.9);
	let speed = 1.35 + (i % 3) as f32 * 0.09;
	let start = Vec2::new(-4., 3.);
	let turn = Vec2::new(3.9 * speed, 0.);
	let before = Vec2::X * age.min(3.9) * speed;
	let after = Vec2::NEG_Y * (age - 3.9).clamp(0., 2.5) * speed;
	let teleport = if age >= 7.5 { Vec2::new(-4.2, 1.75) } else { Vec2::ZERO };
	let resumed = Vec2::X * (age - 8.4).clamp(0., 2.65) * speed;
	let heading = if age < 3.9 {
		0.
	} else if age < 7.5 {
		-std::f32::consts::FRAC_PI_2
	} else {
		0.
	};
	// Offset rotates gradually through the turn so actors do not teleport in-place.
	let heading = if (3.9..4.7).contains(&age) { heading * (age - 3.9) / 0.8 } else { heading };
	start + offset.rotate(Vec2::from_angle(heading)) + before.min(turn) + after + teleport + resumed
}
fn drive(
	mut previews: Query<(&Actors, &VfxInstance, &mut HerdInput)>,
	mut poses: Query<&mut Transform, Without<VfxInstance>>,
) {
	for (actors, instance, mut input) in &mut previews {
		let age = instance.age;
		input.terrain = Some(actors.terrain.clone());
		input.emitting = age < 11.05;
		input.finished = age >= 13.5;
		input.actors.clear();
		for (i, &e) in actors.entities.iter().enumerate() {
			let p = actor_position(age, i);
			let point = DVec3::new(p.x as f64, 0., p.y as f64);
			let Some(sample) = actors.terrain.sample(point) else {
				continue;
			};
			let delta =
				(actor_position(age + 0.001, i) - actor_position((age - 0.001).max(0.), i)) * 500.;
			let velocity = DVec3::new(delta.x as f64, 0., delta.y as f64);
			let height = height(i);
			if let Ok(mut pose) = poses.get_mut(e) {
				pose.translation = sample.point.as_vec3() + Vec3::Y * height * 0.5;
			}
			input.actors.push((
				EmitterInput {
					id: i as u32,
					position: sample.point,
					velocity,
					ground: Ground { normal: sample.normal, grounded: true },
					discontinuous: (7.49..7.54).contains(&age),
				},
				BodyExtent { height: f64::from(height), footprint: 0.18 },
			));
		}
	}
}
