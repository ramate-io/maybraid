//! Visual rest-surface samples. Gameplay continues to use `WaterColumn`.
use crate::water::ComposedWater;
use bevy::prelude::*;
use terrain_watersheds::WaterSurface;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterSurfaceSample {
	pub surface: f32,
	pub rest_normal: Vec3,
	pub clearance: f32,
	pub velocity: Vec2,
	pub turbulence: f32,
	/// Stable compact identity, exactly representable in a mesh float (zero unknown).
	pub body_key: u32,
}

impl WaterSurfaceSample {
	pub fn encode_body_key(key: u64) -> u32 {
		let folded = key ^ (key >> 24) ^ (key >> 48);
		((folded as u32) & 0x00ff_ffff).max(1)
	}
}

impl ComposedWater {
	/// Samples only immutable, local hydraulic contributors; called during mesh
	/// construction or explicit actor contacts, never to animate the mesh.
	pub fn surface_at(&self, x: f32, z: f32) -> Option<WaterSurfaceSample> {
		let column = self.column_at(x, z)?;
		let p = Vec2::new(x, z);
		let mut sample = WaterSurfaceSample {
			surface: column.surface,
			rest_normal: Vec3::Y,
			clearance: column.depth(),
			velocity: Vec2::ZERO,
			turbulence: 0.0,
			body_key: 0,
		};
		// The max-height fill is the same one chosen by `column_at`. Stable fill
		// ordering resolves exact ties; surface blend contributors resolve junctions.
		for fill in &self.fills {
			if !fill.inside_horizontal(x, z)
				|| (fill.surface_level_at(x, z) - column.surface).abs() > 1e-4
			{
				continue;
			}
			if let WaterSurface::Hydro { complex } = &fill.surface {
				let gradient = complex.surface_gradient(p);
				sample.rest_normal = Vec3::new(-gradient.x, 1.0, -gradient.y).normalize_or_zero();
				let flow = complex.surface_flow(p, sample.rest_normal, sample.clearance);
				sample.velocity = flow.velocity;
				sample.turbulence = flow.turbulence;
				sample.body_key = complex
					.surface_contributors(p)
					.iter()
					.max_by(|a, b| a.weight.total_cmp(&b.weight))
					.and_then(|c| c.node.body_key)
					.map(WaterSurfaceSample::encode_body_key)
					.unwrap_or(0);
			}
			break;
		}
		Some(sample)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::terrain::sdf::TerrainSdf;
	use terrain_stamps::{CircleRegion, Region2D};
	use terrain_watersheds::WaterFill;
	#[test]
	fn lake_visual_sample_preserves_resting_column() -> anyhow::Result<()> {
		let water = ComposedWater::compose(
			TerrainSdf::new(1, 20.0),
			vec![WaterFill {
				surface: WaterSurface::Flat {
					level: 40.0,
					region: Region2D::Circle(CircleRegion { center: Vec2::ZERO, radius: 100.0 }),
				},
			}],
		);
		let column = water.column_at(0.0, 0.0).ok_or_else(|| anyhow::anyhow!("wet column"))?;
		let sample = water.surface_at(0.0, 0.0).ok_or_else(|| anyhow::anyhow!("visual sample"))?;
		assert_eq!(sample.surface, column.surface);
		assert_eq!(sample.clearance, column.depth());
		assert_eq!(sample.velocity, Vec2::ZERO);
		assert_eq!(sample.rest_normal, Vec3::Y);
		assert_eq!(water.column_at(0.0, 0.0), Some(column));
		Ok(())
	}
	#[test]
	fn identities_round_trip_through_vertex_float() {
		for key in [0, 1, u64::MAX, 0x123456789abcdef] {
			let encoded = WaterSurfaceSample::encode_body_key(key);
			assert_eq!((encoded as f32) as u32, encoded);
			assert_ne!(encoded, 0);
		}
	}
	#[test]
	fn adjacent_local_complexes_and_rebuild_match_visual_samples() -> anyhow::Result<()> {
		use procedural_common::Bounds2;
		use terrain_watersheds::{
			HydroComplex, HydroElevation, HydroFootprint, HydroNode, HydroParams, HydroPrimitive,
			ReachProfile, ReachSegment,
		};
		let node = HydroNode::new(
			HydroPrimitive {
				footprint: HydroFootprint::Reach(ReachSegment {
					a: Vec2::new(-100.0, 0.0),
					b: Vec2::new(100.0, 0.0),
					half_width: 20.0,
				}),
				elevation: HydroElevation::Reach(ReachProfile {
					surface_a: 50.0,
					surface_b: 40.0,
					center_depth: 4.0,
				}),
				influence_pad: 40.0,
			},
			HydroParams::default(),
			40.0,
		)
		.with_body_key(42);
		let sample = |bounds| {
			let complex = HydroComplex::new(bounds, 1).with_hydro(vec![node.clone()]);
			ComposedWater::compose(TerrainSdf::new(1, 20.0), vec![complex.water_fill()])
				.surface_at(0.0, 0.0)
		};
		let west = Bounds2::from_xz(-160.0, -80.0, 0.0, 80.0);
		let east = Bounds2::from_xz(0.0, -80.0, 160.0, 80.0);
		let expected = sample(west).ok_or_else(|| anyhow::anyhow!("wet west boundary"))?;
		assert_eq!(Some(expected), sample(east));
		assert_eq!(Some(expected), sample(west));
		assert!(expected.velocity.x > 0.0);
		Ok(())
	}
}
