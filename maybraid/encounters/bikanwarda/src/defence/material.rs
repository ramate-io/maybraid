//! Translucent shell for the encounter's projectile barrier.

use bevy::asset::embedded_asset;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{
	AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

#[derive(Asset, AsBindGroup, Clone, TypePath)]
pub(super) struct ForcefieldMaterial {
	/// Elapsed seconds and duration, both from the barrier lifetime.
	#[uniform(0)]
	timing: Vec4,
}

impl ForcefieldMaterial {
	pub(super) fn new(duration: f32) -> Self {
		Self { timing: Vec4::new(0.0, duration, 0.0, 0.0) }
	}

	pub(super) fn set_age(&mut self, age: f32) {
		self.timing.x = age;
	}
}

impl Material for ForcefieldMaterial {
	fn fragment_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/defence/forcefield.wesl").into()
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
		_pipeline: &MaterialPipeline,
		descriptor: &mut RenderPipelineDescriptor,
		_layout: &MeshVertexBufferLayoutRef,
		_key: MaterialPipelineKey<Self>,
	) -> Result<(), SpecializedMeshPipelineError> {
		descriptor.primitive.cull_mode = None;
		Ok(())
	}
}

pub(super) fn configure(app: &mut App) {
	if app.get_sub_app(bevy::render::RenderApp).is_some() {
		embedded_asset!(app, "forcefield.wesl");
		app.add_plugins(MaterialPlugin::<ForcefieldMaterial>::default());
	}
}
