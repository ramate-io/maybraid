//! Houdini's original smoke-only Cartoon Explosion through the shared mesh player.
mod track;

use std::sync::OnceLock;

use bevy::prelude::*;

use crate::{
	effects::cartoon_explosion_baked::track::{Track, TRACK_DURATION},
	motion::PoseCurve,
	EffectLayer, EffectLayerGroup, EffectRecipe, LayerMotion, MeshPart, ToonDissolve,
};

static LAYERS: OnceLock<EffectLayerGroup> = OnceLock::new();
static TRACK: OnceLock<Option<Track>> = OnceLock::new();

#[derive(Component, Clone, Debug, EffectRecipe)]
#[effect(name = "cartoon-explosion-baked", layers = Self::layers)]
pub struct CartoonExplosionBaked;

impl CartoonExplosionBaked {
	fn layers(&self) -> EffectLayerGroup {
		LAYERS.get_or_init(Self::build_layers).clone()
	}

	fn build_layers() -> EffectLayerGroup {
		let Some(track) = TRACK
			.get_or_init(|| match Track::bundled() {
				Ok(track) => Some(track),
				Err(error) => {
					error!("Cartoon Explosion Baked: {error}");
					None
				}
			})
			.as_ref()
		else {
			return EffectLayerGroup::default();
		};

		let last = track.elements.iter().map(|element| element.end_index()).max();
		EffectLayerGroup::new(track.elements.iter().map(|element| {
			let samples = track.samples(element);
			let duration =
				if Some(element.end_index()) == last { TRACK_DURATION } else { element.end() };
			let mut mesh = MeshPart::new(track.meshes[element.mesh].as_str(), duration)
				.with_surface(Self::surface(samples, element.kind.is_spike()));
			if let Some(curve) = element.spike_dissolve(samples, duration) {
				mesh = mesh.with_dissolve_curve(curve);
			}
			// Keeping the layer at time zero gates the whole shot on mesh readiness.
			// The pose returns zero scale outside the piece's authored range.
			let first = element.first_sample;
			EffectLayer::mesh(mesh)
				.with_name(format!("{} {}", element.kind.label(), element.id))
				.with_motion(LayerMotion {
					pose: Some(PoseCurve::new(move |phase| {
						Track::pose(samples, first, phase * duration)
					})),
					..default()
				})
		}))
	}

	fn surface(samples: &[[f32; 16]], spike: bool) -> ToonDissolve {
		let initial = [[63, 56, 51], [87, 77, 70], [119, 106, 97]];
		let settled = [[42, 36, 32], [61, 51, 45], [90, 76, 68]];
		// The shared material has a fixed palette. Use a scale-weighted reading
		// of the exported tone and opening for each piece over its visible span.
		let (mut weight, mut tone, mut opening) = (0., 0., 0.);
		for row in samples {
			let area = row[7] * row[8] + row[8] * row[9] + row[9] * row[7];
			weight += area;
			tone += area * row[11];
			opening += area * row[15];
		}
		let tone = (tone / weight.max(f32::EPSILON)).clamp(0., 1.);
		let cavity = 1. - (opening / weight.max(f32::EPSILON)).clamp(0., 1.);
		let mut colors = std::array::from_fn(|i| {
			let [r, g, b] = initial[i];
			let a = Color::srgb_u8(r, g, b).to_linear().to_vec3();
			let [r, g, b] = settled[i];
			let b = Color::srgb_u8(r, g, b).to_linear().to_vec3();
			let [r, g, b] = a.lerp(b, tone).to_array();
			Color::linear_rgb(r, g, b)
		});
		if spike {
			colors[2] = colors[1];
		}
		ToonDissolve {
			colors,
			light_direction: Vec3::new(-3.8, 5.5, 3.0),
			thresholds: Vec2::new(0.20, 0.78) + cavity * 0.20,
			..default()
		}
	}
}
