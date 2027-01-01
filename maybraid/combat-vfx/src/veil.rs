//! One instanced brush mesh for both directions of the spirit transition.
use bevy::{
	asset::RenderAssetUsages,
	camera::visibility::NoFrustumCulling,
	mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef, PrimitiveTopology},
	pbr::{MaterialPipeline, MaterialPipelineKey},
	prelude::*,
	render::render_resource::{
		AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
	},
	shader::ShaderRef,
};
use characters::LocomotionCapsule;

use crate::{CombatEffect, SpiritTint, SPIRIT_DISSOLVE_SECS, SPIRIT_SPAWN_SECS};

#[derive(Clone, Copy, PartialEq)]
pub enum Passage {
	Arrival,
	Departure,
}

/// A world-space impression left at the point of entry or departure.
#[derive(Component)]
pub struct SpiritVeil {
	passage: Passage,
	age: f32,
}

impl SpiritVeil {
	pub fn age(&self) -> f32 {
		self.age
	}

	pub fn spawn(
		commands: &mut Commands,
		passage: Passage,
		center: Vec3,
		hull: LocomotionCapsule,
		tint: SpiritTint,
		intensity: f32,
	) -> Entity {
		let height = hull.half_height() + hull.preview_aabb().max.y;
		let feet = center - Vec3::Y * hull.half_height();
		// The upper two bytes hold a signed direction bit and a 15-bit clock.
		// Use RGB444 and four opacity bits for each instance's pigment.
		let [r, g, b, _] = tint
			.0
			.to_linear()
			.to_f32_array()
			.map(|x| (x.clamp(0., 1.) * 15.).round() as u32);
		let strength = (intensity * 8.).round().clamp(1., 15.) as u32;
		let tag =
			r | g << 4 | b << 8 | strength << 12 | u32::from(passage == Passage::Arrival) << 31;
		commands
			.spawn((
				CombatEffect::Spirit,
				Self { passage, age: 0. },
				MeshTag::new(tag),
				Transform::from_translation(feet).with_scale(Vec3::splat(height)),
			))
			.id()
	}
}

pub struct SpiritVeilPlugin;

impl Plugin for SpiritVeilPlugin {
	fn build(&self, app: &mut App) {
		bevy::asset::embedded_asset!(app, "veil.wesl");
		app.add_plugins(MaterialPlugin::<Wash>::default())
			.add_systems(Startup, prepare)
			.add_systems(PreUpdate, advance);
	}
}

#[derive(Resource)]
pub(crate) struct Brushes(Handle<Mesh>, Handle<Wash>);

fn prepare(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut washes: ResMut<Assets<Wash>>,
) {
	const STEPS: u16 = 48;
	let mut positions = Vec::new();
	let mut indices = Vec::new();
	for strand in 0..3 {
		for step in 0..=STEPS {
			let i = positions.len() as u16;
			for edge in [-1., 1.] {
				positions.push([f32::from(step) / f32::from(STEPS), edge, strand as f32]);
			}
			if step < STEPS {
				indices.extend([i, i + 1, i + 2, i + 2, i + 1, i + 3]);
			}
		}
	}
	let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
		.with_inserted_indices(Indices::U16(indices));
	commands.insert_resource(Brushes(meshes.add(mesh), washes.add(Wash {})));
}

pub(crate) fn advance(
	time: Res<Time>,
	brushes: Option<Res<Brushes>>,
	mut veils: Query<(Entity, &mut SpiritVeil, &mut MeshTag)>,
	mut commands: Commands,
) {
	for (id, mut veil, mut tag) in &mut veils {
		if veil.is_added() {
			if let Some(shared) = brushes.as_deref() {
				// Positions in the shared mesh are brush coordinates, not bounds.
				commands.entity(id).try_insert((
					Mesh3d(shared.0.clone()),
					MeshMaterial3d(shared.1.clone()),
					NoFrustumCulling,
				));
			}
		}
		veil.age += time.delta_secs();
		let duration = match veil.passage {
			Passage::Arrival => SPIRIT_SPAWN_SECS,
			Passage::Departure => SPIRIT_DISSOLVE_SECS,
		};
		if veil.age >= duration {
			commands.entity(id).try_despawn();
			continue;
		}
		let clock = ((veil.age / duration) * 32767.).round() as u32;
		tag.value = (tag.value & 0x8000_ffff) | (clock << 16);
	}
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct Wash {}

impl Material for Wash {
	fn vertex_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/veil.wesl").into()
	}
	fn fragment_shader() -> ShaderRef {
		Self::vertex_shader()
	}
	fn alpha_mode(&self) -> AlphaMode {
		AlphaMode::Blend
	}
	fn enable_prepass() -> bool {
		false
	}
	fn enable_shadows() -> bool {
		false
	}
	fn specialize(
		_: &MaterialPipeline,
		d: &mut RenderPipelineDescriptor,
		layout: &MeshVertexBufferLayoutRef,
		_: MaterialPipelineKey<Self>,
	) -> Result<(), SpecializedMeshPipelineError> {
		d.primitive.cull_mode = None;
		d.vertex.buffers =
			vec![layout.0.get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?];
		Ok(())
	}
}
