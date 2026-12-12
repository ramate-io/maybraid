//! Runtime choreography for the non-contact dust recipes.
pub mod landing;
mod preset;
pub use crate::effects::runtime_dust::preset::{DustRecipe, MotionPreset, PresetDust};
pub mod wave;

use std::sync::Arc;

use crate::{
	effects::cartoon_dust::CartoonDust, motion::PoseCurve, EffectLayer, EffectLayerGroup,
	EffectRecipe, LayerMotion, MeshPart, ScalarCurve,
};
use bevy::prelude::*;

pub(crate) const MESHES: [&str; 3] = [
	"vfx/dust/bodies/Shoulder.glb#Mesh0/Primitive0",
	"vfx/dust/bodies/Column.glb#Mesh0/Primitive0",
	"vfx/dust/bodies/Swept.glb#Mesh0/Primitive0",
];

#[derive(Component, Clone, Debug, EffectRecipe)]
#[effect(name = "cartoon-landing", layers = Self::layers)]
pub struct CartoonLanding {
	pub arrangement_seed: u32,
}
impl Default for CartoonLanding {
	fn default() -> Self {
		Self { arrangement_seed: 13 }
	}
}
impl CartoonLanding {
	fn layers(&self) -> EffectLayerGroup {
		self.motion_layers(MotionPreset::A)
	}
}
impl DustRecipe for CartoonLanding {
	const NAME: &'static str = "cartoon-landing";

	fn motion_layers(&self, preset: MotionPreset) -> EffectLayerGroup {
		EffectLayerGroup::new(
			landing::Puff::table_for(self.arrangement_seed, preset).into_iter().map(|puff| {
				let birth = puff.birth;
				let duration = puff.lifetime;
				let dissolve = ScalarCurve::smooth(-0.02, 1.02).during(puff.dissolve as f32, 0.96);
				EffectLayer::mesh(
					MeshPart::new(MESHES[puff.variant], duration as f32)
						.with_surface(CartoonDust::surface())
						.with_dissolve_curve(dissolve),
				)
				.with_delay(birth as f32)
				.with_motion(LayerMotion {
					pose: Some(PoseCurve::new(move |phase| {
						// The host retires this layer at phase one.
						puff.state(birth + duration * f64::from(phase.min(0.99999)))
							.map_or(Transform::IDENTITY, |state| state.transform)
					})),
					..default()
				})
			}),
		)
	}
}

#[derive(Component, Clone, Debug, Default, EffectRecipe)]
#[effect(name = "cartoon-wave", layers = Self::layers)]
pub struct CartoonWave;

impl CartoonWave {
	fn layers(&self) -> EffectLayerGroup {
		self.motion_layers(MotionPreset::A)
	}
}
impl DustRecipe for CartoonWave {
	const NAME: &'static str = "cartoon-wave";

	fn motion_layers(&self, preset: MotionPreset) -> EffectLayerGroup {
		// Rest support samples are used only for the late, shallow tilt correction.
		let wave = Arc::new(wave::Wave::for_preset(
			std::array::from_fn(|_| {
				Arc::from([Vec3::new(-0.7, 0., 0.), Vec3::new(0.7, 0., 0.), Vec3::ZERO])
			}),
			preset,
		));
		EffectLayerGroup::new(wave.states(3.9).into_iter().enumerate().filter_map(
			|(index, body)| {
				let body = body?;
				let wave = wave.clone();
				let duration = wave::BODY_END - body.birth;
				let sample = move |phase| {
					let t = body.birth + phase * duration;
					if index < 12 {
						wave.parent(t, index)
					} else {
						wave.child(t, index - 12)
					}
				};
				let deform = sample.clone();
				Some(
					EffectLayer::mesh(
						MeshPart::new(MESHES[body.variant], duration)
							.with_surface(CartoonDust::surface())
							.with_dissolve_curve(
								ScalarCurve::smooth(0., 1.)
									.during(wave::dissolve_start(index), 1.0),
							),
					)
					.with_delay(body.birth)
					.with_motion(LayerMotion {
						pose: Some(
							PoseCurve::new(move |phase| {
								sample(phase).map_or(Transform::IDENTITY, |pose| pose.transform())
							})
							.with_deformation(move |phase| {
								deform(phase).map_or(Vec4::ZERO, |pose| pose.coefficients.0)
							}),
						),
						..default()
					}),
				)
			},
		))
	}
}

pub mod combined;
pub mod explosion;
pub mod simulation;
