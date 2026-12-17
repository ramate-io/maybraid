//! Visual rest-surface samples. Gameplay continues to use `WaterColumn`.
use crate::water::ComposedWater;
use bevy::prelude::*;
use terrain_watersheds::basin::falls::Waterfall;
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

	/// Authored falls only affect existing visual flow channels. Take the strongest
	/// local response so overlapping/cached copies cannot accumulate energy.
	fn with_waterfall_presentation(mut self, p: Vec2, falls: &[Waterfall]) -> Self {
		if !p.is_finite() || !self.clearance.is_finite() || self.clearance <= 0.0 {
			return self;
		}
		let mut strongest = 0.0;
		let mut selected_key = u64::MAX;
		let mut downstream = Vec2::ZERO;
		for fall in falls {
			let delta = fall.downstream_lip - fall.upstream_lip;
			let length = delta.length();
			let drop = fall.upstream_level - fall.downstream_level;
			if !fall.upstream_lip.is_finite()
				|| !length.is_finite()
				|| length <= 1e-3
				|| !drop.is_finite()
				|| drop <= 0.0
				|| !fall.half_width.is_finite()
				|| fall.half_width <= 0.0
				|| !fall.runout.is_finite()
				|| fall.runout <= 0.0
				|| !fall.depth.is_finite()
				|| fall.depth <= 0.0
				|| self.surface > fall.upstream_level + 0.1
				|| self.surface < fall.downstream_level - fall.depth
			{
				continue;
			}
			let axis = delta / length;
			let offset = p - fall.upstream_lip;
			let along = offset.dot(axis);
			if along <= 0.0 || along >= length + fall.runout {
				continue;
			}
			let apron = ((along - length) / fall.runout).clamp(0.0, 1.0);
			let width = fall.half_width
				* if along < length { 1.0 + 0.12 * along / length } else { 1.12 + 0.13 * apron };
			let cross = offset.perp_dot(axis).abs() / width;
			if cross >= 1.0 {
				continue;
			}
			let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
			let longitudinal =
				if along < length { smooth(along / length) } else { 1.0 - smooth(apron) };
			let strength = longitudinal
				* (1.0 - smooth(cross))
				* (self.clearance / 0.35).min(1.0)
				* (drop / (drop + 4.0));
			if strength > strongest || (strength == strongest && fall.key < selected_key) {
				strongest = strength;
				selected_key = fall.key;
				downstream = axis;
			}
		}
		if strongest > 0.0 {
			// Match the existing surface-flow contract: <=6 m/s and turbulence 0..1.
			self.velocity = (self.velocity + downstream * (4.0 * strongest)).clamp_length_max(6.0);
			self.turbulence = self.turbulence.max(0.9 * strongest).clamp(0.0, 1.0);
		}
		self
	}
}

impl ComposedWater {
	/// Samples only immutable, local hydraulic contributors; called during mesh
	/// construction or explicit actor contacts, never to animate the mesh.
	pub fn surface_at(&self, x: f32, z: f32) -> Option<WaterSurfaceSample> {
		let column = self.column_at(x, z)?;
		Some(self.surface_for_column(x, z, column))
	}

	pub(super) fn surface_for_column(
		&self,
		x: f32,
		z: f32,
		column: crate::water::WaterColumn,
	) -> WaterSurfaceSample {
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
				sample = sample.with_waterfall_presentation(p, &complex.falls);
			}
			break;
		}
		sample
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::terrain::sdf::TerrainSdf;
	use terrain_stamps::{CircleRegion, Region2D};
	use terrain_watersheds::WaterFill;

	fn fall() -> Waterfall {
		Waterfall {
			key: 1,
			reach_key: 42,
			from: terrain_watersheds::basin::BasinPointKey(2),
			to: terrain_watersheds::basin::BasinPointKey(3),
			upstream_lip: Vec2::new(-20.0, 0.0),
			downstream_lip: Vec2::ZERO,
			upstream_level: 40.0,
			downstream_level: 30.0,
			half_width: 8.0,
			depth: 4.0,
			runout: 40.0,
			falloff: 12.0,
		}
	}

	fn quiet_sample() -> WaterSurfaceSample {
		WaterSurfaceSample {
			surface: 30.0,
			rest_normal: Vec3::Y,
			clearance: 4.0,
			velocity: Vec2::X,
			turbulence: 0.1,
			body_key: 42,
		}
	}

	#[test]
	fn waterfall_response_is_local_bounded_and_fades_at_support_edges() {
		let base = quiet_sample();
		let falls = [fall()];
		let impact = base.with_waterfall_presentation(Vec2::ZERO, &falls);
		assert!(impact.velocity.x > base.velocity.x && impact.velocity.length() <= 6.0);
		assert!(impact.turbulence > base.turbulence && impact.turbulence <= 1.0);
		assert_eq!(impact.velocity.y, 0.0);
		for p in [Vec2::new(-20.0, 0.0), Vec2::new(40.0, 0.0), Vec2::new(0.0, 12.0)] {
			assert_eq!(base.with_waterfall_presentation(p, &falls), base);
		}
		let edge = base.with_waterfall_presentation(Vec2::new(39.99, 0.0), &falls);
		assert!(edge.velocity.distance(base.velocity) < 1e-5);
		let shallow = WaterSurfaceSample { clearance: 0.05, ..base }
			.with_waterfall_presentation(Vec2::ZERO, &falls);
		assert!(shallow.velocity.x < impact.velocity.x);
		let dry = WaterSurfaceSample { clearance: 0.0, ..base };
		assert_eq!(dry.with_waterfall_presentation(Vec2::ZERO, &falls), dry);
		let above = WaterSurfaceSample { surface: 41.0, ..base };
		assert_eq!(above.with_waterfall_presentation(Vec2::ZERO, &falls), above);
		let fast = WaterSurfaceSample { velocity: Vec2::X * 5.9, turbulence: 0.95, ..base }
			.with_waterfall_presentation(Vec2::ZERO, &falls);
		assert!(fast.velocity.length() <= 6.0 && fast.turbulence >= 0.95);
	}

	#[test]
	fn waterfall_overlap_order_and_duplicate_metadata_do_not_change_response() {
		let first = fall();
		let mut second = first.clone();
		second.key = 2;
		second.upstream_lip = Vec2::new(0.0, -20.0);
		let sample = quiet_sample();
		let expected = sample.with_waterfall_presentation(Vec2::ZERO, &[first.clone()]);
		assert_eq!(
			sample.with_waterfall_presentation(Vec2::ZERO, &[first.clone(), first.clone()]),
			expected
		);
		assert_eq!(
			sample.with_waterfall_presentation(Vec2::ZERO, &[second.clone(), first.clone()]),
			expected
		);
		assert_eq!(sample.with_waterfall_presentation(Vec2::ZERO, &[first, second]), expected);
		let mut invalid = fall();
		invalid.half_width = f32::NAN;
		assert_eq!(sample.with_waterfall_presentation(Vec2::ZERO, &[invalid]), sample);
		let mut degenerate = fall();
		degenerate.upstream_lip = degenerate.downstream_lip;
		assert_eq!(sample.with_waterfall_presentation(Vec2::ZERO, &[degenerate]), sample);
	}

	#[test]
	fn authored_falls_change_visual_flow_without_changing_the_wet_column() -> anyhow::Result<()> {
		use procedural_common::Bounds2;
		use render_item::mesh::IdentifiedMesh;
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
					surface_a: 30.0,
					surface_b: 30.0,
					center_depth: 4.0,
				}),
				influence_pad: 20.0,
			},
			HydroParams::default(),
			20.0,
		)
		.with_body_key(42);
		let mut complex = HydroComplex::new(Bounds2::from_xz(-160.0, -80.0, 160.0, 80.0), 1)
			.with_hydro(vec![node]);
		let baseline = ComposedWater::compose(TerrainSdf::new(1, 1.0), vec![complex.water_fill()]);
		complex.falls = vec![fall()];
		let presented = ComposedWater::compose(TerrainSdf::new(1, 1.0), vec![complex.water_fill()]);
		let before =
			baseline.surface_at(0.0, 0.0).ok_or_else(|| anyhow::anyhow!("wet baseline"))?;
		let after = presented
			.surface_at(0.0, 0.0)
			.ok_or_else(|| anyhow::anyhow!("wet fall apron"))?;
		assert!(after.velocity.x > before.velocity.x && after.turbulence > before.turbulence);
		assert_eq!(before.surface, after.surface);
		assert_eq!(before.rest_normal, after.rest_normal);
		assert_eq!(before.clearance, after.clearance);
		assert_eq!(before.body_key, after.body_key);
		assert_eq!(baseline.column_at(0.0, 0.0), presented.column_at(0.0, 0.0));
		assert_eq!(baseline.surface_at(80.0, 0.0), presented.surface_at(80.0, 0.0));
		assert_ne!(baseline.id(), presented.id(), "falls must invalidate cached visual channels");
		Ok(())
	}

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
