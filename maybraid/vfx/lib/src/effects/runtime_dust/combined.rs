//! One-shot Combined choreography. The live-density part only consumes pieces.
use crate::parts::live_density::asset::CombinedAsset;
use std::sync::Arc;

use crate::{
	composition::LiveDensityPart,
	effects::runtime_dust::{
		landing::Puff,
		simulation::{mix32, Simulation},
		wave::{self, Wave},
		DustRecipe, MotionPreset,
	},
	parts::live_density::{
		render::{CombinedQuality, Primitive},
		DensityMotion, DensityProgram,
	},
	EffectLayer, EffectLayerGroup, EffectRecipe,
};
use bevy::prelude::*;

pub const DUST_DENSITIES: &str = "vfx/dust/combined.combined.json";

#[derive(Component, Clone, Debug, Default, EffectRecipe)]
#[effect(name = "combined-landing", layers = Self::layers)]
pub struct CombinedLanding {
	pub quality: CombinedQuality,
}
impl CombinedLanding {
	fn layers(&self) -> [EffectLayer; 1] {
		[combined_layer(true, self.quality, MotionPreset::A)]
	}
}
impl DustRecipe for CombinedLanding {
	const NAME: &'static str = "combined-landing";

	fn motion_layers(&self, preset: MotionPreset) -> EffectLayerGroup {
		EffectLayerGroup::new([combined_layer(true, self.quality, preset)])
	}
}

#[derive(Component, Clone, Debug, Default, EffectRecipe)]
#[effect(name = "combined-wave", layers = Self::layers)]
pub struct CombinedWave {
	pub quality: CombinedQuality,
}
impl CombinedWave {
	fn layers(&self) -> [EffectLayer; 1] {
		[combined_layer(false, self.quality, MotionPreset::A)]
	}
}
impl DustRecipe for CombinedWave {
	const NAME: &'static str = "combined-wave";

	fn motion_layers(&self, preset: MotionPreset) -> EffectLayerGroup {
		EffectLayerGroup::new([combined_layer(false, self.quality, preset)])
	}
}

fn combined_layer(landing: bool, quality: CombinedQuality, preset: MotionPreset) -> EffectLayer {
	EffectLayer::live_density(LiveDensityPart {
		path: DUST_DENSITIES.into(),
		duration: if landing { 2.4 } else { 4.7 },
		quality,
		program: DensityProgram::new(move |seed, asset, meshes| {
			let rest = asset.meshes.each_ref().map(|handle| {
				meshes
					.get(handle)
					.and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION))
					.and_then(|a| a.as_float3())
					.map_or_else(
						|| Arc::from([Vec3::ZERO]),
						|p| p.iter().copied().map(Vec3::from_array).collect::<Arc<[_]>>(),
					)
			});
			let mut config = asset.config;
			config.seed = seed;
			if landing {
				config.cloud_rate_per_region_s *= 1.5;
				config.concentration *= 0.8;
			}
			let mut simulation =
				Simulation::new(Wave::for_preset(rest, preset), config, asset.manifest.anchors);
			simulation.landing = landing.then(|| Puff::table_for(seed, preset));
			CombinedMotion(simulation)
		}),
	})
	.with_name("composed body and fine dust")
}

pub(crate) struct CombinedMotion(Simulation);
impl DensityMotion for CombinedMotion {
	fn sample(&mut self, age: f32, asset: &CombinedAsset, output: &mut Vec<Primitive>) {
		let simulation = &mut self.0;
		simulation.advance_to(f64::from(age));
		let time = simulation.time().min(f64::from(wave::BODY_END));
		let landing = simulation.landing.is_some();
		for id in 0..if landing { 16 } else { 15 } {
			let Some(pose) = simulation.pose(time, id) else { continue };
			let coverage = if !landing && simulation.body.preset != MotionPreset::A {
				// Match Cartoon's body retirement while released fine dust and
				// grains continue through the longer Combined layer.
				let phase = (time as f32 - pose.birth) / (wave::BODY_END - pose.birth);
				let dissolve = wave::dissolve_start(id);
				1. - wave::smooth((phase - dissolve) / (1. - dissolve))
			} else {
				1.
			};
			if coverage <= 0. {
				continue;
			}
			let support = asset.manifest.rest_support[pose.variant];
			let (min, max) =
				pose.bounds(Vec3::from_array(support.min), Vec3::from_array(support.max));
			let mut coefficients = pose.coefficients.0;
			let mut seed =
				mix32(simulation.config.seed ^ ((id as u32 + 1).wrapping_mul(0x27d4eb2d)));
			if let Some(puff) = simulation.landing.as_ref().and_then(|p| p.get(id)) {
				seed = puff.seed;
				coefficients = Vec4::new(
					puff.state(time).map_or(1., |s| s.threshold),
					(seed & 0xffff) as f32,
					(seed >> 16) as f32,
					0.,
				);
			}
			output.push(Primitive {
				inverse: pose.transform().to_matrix().inverse(),
				masked: false,
				coefficients,
				parameters: Vec4::new(
					pose.variant as f32,
					(seed & 0xffff) as f32 * 0.000219,
					coverage,
					if landing { -1. } else { 0. },
				),
				min,
				max,
			});
		}
		for p in &simulation.particles {
			if p.age >= p.life || p.concentration <= 0. {
				continue;
			}
			let model = Mat4::from_scale_rotation_translation(
				p.scale.as_vec3(),
				p.rotation.as_quat(),
				p.position.as_vec3(),
			);
			let (min, max) = Primitive::transformed_bounds(model, -Vec3::ONE, Vec3::ONE);
			output.push(Primitive {
				inverse: model.inverse(),
				masked: false,
				coefficients: Vec4::ZERO,
				parameters: if p.kind == 0 {
					Vec4::new((p.variant + 3) as f32, 0., p.concentration as f32, 1.)
				} else {
					p.color.as_vec3().extend(2.)
				},
				min,
				max,
			});
		}
	}
}
