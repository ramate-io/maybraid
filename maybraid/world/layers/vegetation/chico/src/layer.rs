//! Per-layer Bucket Throw ([RFC-183 §3.5.2.3]).

use bevy_math::Vec3;
use procedural_common::{BucketThrow, NoiseConfig, NoiseParams};

use crate::{ForestGroveKind, ForestLayering, SelectedLayers, WeightedGrove};

const TUFTS_LANE: Vec3 = Vec3::new(41.0, 0.0, 0.0);
const UNDERSTORY_LANE: Vec3 = Vec3::new(43.0, 0.0, 0.0);
const LOWER_LANE: Vec3 = Vec3::new(47.0, 0.0, 0.0);
const UPPER_LANE: Vec3 = Vec3::new(53.0, 0.0, 0.0);

/// Throw one layer distribution at the forest-cell center.
pub fn throw_layer(
	buckets: &[WeightedGrove],
	noise: NoiseParams,
	position: Vec3,
	lane: Vec3,
) -> Option<ForestGroveKind> {
	if buckets.is_empty() {
		return None;
	}
	let throw = BucketThrow::from_weights(buckets.iter().map(|b| b.weight), 0.0);
	let n = NoiseConfig::new(noise);
	let sample =
		n.sample_3d(position + lane + crate::hopscotch::SAMPLE_ORIGIN) * throw.total_weight();
	let index = throw.select(sample)?;
	buckets.get(index).and_then(|b| b.kind)
}

/// Select one grove (or `None`) for each layer of `layering`.
pub fn select_layers(
	layering: &ForestLayering,
	noise: NoiseParams,
	position: Vec3,
) -> SelectedLayers {
	// The lane offsets alone are tiny compared with a forest noise wavelength.
	// Keep spatial continuity within a layer without tying all four clearings
	// to the same trough (or to the original climate draw).
	let channel = |index| NoiseParams { seed: noise.seed.wrapping_add(1009 * index), ..noise };
	SelectedLayers {
		layering: layering.kind,
		tufts: throw_layer(&layering.tufts, channel(1), position, TUFTS_LANE),
		understory: throw_layer(&layering.understory, channel(2), position, UNDERSTORY_LANE),
		lower_canopy: throw_layer(&layering.lower_canopy, channel(3), position, LOWER_LANE),
		upper_canopy: throw_layer(&layering.upper_canopy, channel(4), position, UPPER_LANE),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::layerings;
	use anyhow::Result;

	#[test]
	fn ag_town_layer_throw_is_deterministic() -> Result<()> {
		let layering = layerings::ag_town();
		let noise = NoiseParams::from_scalar(2.0, 0.01, 1.0, 1);
		let at = Vec3::new(100.0, 0.0, 40.0);
		assert_eq!(select_layers(&layering, noise, at), select_layers(&layering, noise, at));
		Ok(())
	}

	#[test]
	fn wet_forests_mix_strata_across_the_default_world() {
		let forest = crate::ForestSelection::default();
		let mut stands = std::collections::HashSet::new();
		let mut riparian = 0;
		let mut shrubs = 0;
		let mut jungle = 0;
		let mut bare = 0;
		for z in -40..40 {
			for x in -40..40 {
				let layers = forest.layers_for(crate::ForestExtent::from_cell_index(x, z));
				let stand =
					[layers.tufts, layers.understory, layers.lower_canopy, layers.upper_canopy];
				stands.insert(stand);
				match layers.layering {
					crate::LayeringKind::Riparian => {
						riparian += 1;
						shrubs += i32::from(layers.understory.is_some());
					}
					crate::LayeringKind::LushJungle => {
						jungle += 1;
						bare += i32::from(stand == [None; 4]);
					}
					_ => {}
				}
			}
		}
		assert!(stands.len() > 300);
		assert!(shrubs * 4 > riparian);
		assert!(bare * 10 < jungle);
	}
}
