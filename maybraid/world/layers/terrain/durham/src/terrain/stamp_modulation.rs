//! Adapter from jersey / marazion hydro height ops onto durham [`ElevationModulation`].

use crate::terrain::sampling::{RefinementHint, SamplingDomain};
use crate::terrain::sdf::{ElevationModulation, TerrainSdf};
use std::sync::Arc;
use terrain_stamps::StampModulation;
use terrain_watersheds::{HydroComplex, HydroFootprint};

/// One elevation op in the final terrain stack.
#[derive(Debug, Clone)]
pub enum ComposedElevationOp {
	Stamp(StampModulation),
	/// Shared indexed hydrology complex (internally carve → rim → apron).
	Hydro(Arc<HydroComplex>),
	Coast(super::coast::ShoreSpine),
}

impl ComposedElevationOp {
	pub fn modify_elevation_xz(&self, elevation: f32, x: f32, z: f32) -> f32 {
		match self {
			Self::Coast(spine) => spine.elevation(elevation, bevy::prelude::Vec2::new(x, z)),
			Self::Stamp(m) => StampModulation::modify_elevation(m, elevation, x, z),
			Self::Hydro(h) => HydroComplex::modify_elevation(h, elevation, x, z),
		}
	}
}

impl ElevationModulation for StampModulation {
	fn modify_elevation(
		&self,
		_terrain: &TerrainSdf,
		elevation: f32,
		x: f32,
		z: f32,
		_index: usize,
	) -> f32 {
		StampModulation::modify_elevation(self, elevation, x, z)
	}
}

impl ElevationModulation for ComposedElevationOp {
	fn refinement_hints(&self, domain: SamplingDomain, emit: &mut dyn FnMut(RefinementHint)) {
		match self {
			Self::Stamp(stamp) => stamp.refinement_hints(domain, emit),
			Self::Hydro(hydro) => hydro.refinement_hints(domain, emit),
			Self::Coast(spine) => {
				// Resolve the narrow outer reef and the landward shoulder on
				// either side of the reserved 14 m water passage.
				for (a, b, band) in [(-32., 20., 20.), (34., 60., 12.)] {
					emit(RefinementHint::segment(spine.point(a), spine.point(b), 0., band, 2.));
				}
			}
		}
	}

	fn modify_elevation(
		&self,
		_terrain: &TerrainSdf,
		elevation: f32,
		x: f32,
		z: f32,
		_index: usize,
	) -> f32 {
		self.modify_elevation_xz(elevation, x, z)
	}

	fn mesh_identity(&self) -> String {
		match self {
			Self::Coast(spine) => format!("Coast-v1({spine:?})"),
			Self::Stamp(m) => format!("Stamp({m:?})"),
			Self::Hydro(h) => format!("Hydro({})", ElevationModulation::mesh_identity(h.as_ref())),
		}
	}
}

impl ElevationModulation for HydroComplex {
	fn refinement_hints(&self, domain: SamplingDomain, emit: &mut dyn FnMut(RefinementHint)) {
		// Resolve narrow channels even in the overview. The wider band
		// accounts for local contraction within the nominal capsule.
		const OVERVIEW_PITCH_M: f32 = 20.;
		const CHANNEL_BAND: f32 = 0.35;
		let overview = domain.pitch >= OVERVIEW_PITCH_M;
		let target = |radius: f32| {
			if overview {
				(radius * 0.5).clamp(2.5, 12.)
			} else {
				(radius * 0.25).clamp(1.25, 4.)
			}
		};
		for node in &self.hydrology {
			match &node.primitive.footprint {
				HydroFootprint::Reach(seg) => {
					// Banks and islands can now emerge anywhere inside a
					// depositional reach. Cover its centre as well as its rim.
					let inner = if node.river_section.as_ref().is_some_and(|s| s.has_bank_fill()) {
						0.0
					} else {
						seg.half_width
					};
					emit(RefinementHint::segment(
						seg.a,
						seg.b,
						inner,
						(seg.half_width - inner)
							+ CHANNEL_BAND * seg.half_width
							+ node.params.boundary_noise_amp(),
						target(seg.half_width),
					));
				}
				HydroFootprint::Ellipse(e) => emit(RefinementHint::ellipse(
					e.center,
					e.radii,
					e.rotation,
					node.params.boundary_noise_amp() + node.params.shore_blend,
					target(e.radii.min_element()),
				)),
			}
		}
	}

	fn modify_elevation(
		&self,
		_terrain: &TerrainSdf,
		elevation: f32,
		x: f32,
		z: f32,
		_index: usize,
	) -> f32 {
		HydroComplex::modify_elevation(self, elevation, x, z)
	}

	fn mesh_identity(&self) -> String {
		// Skip `index` (HashMap buckets) so CpuShot ids stay process-stable.
		format!(
			"HydroComplex {{ backfill: 4, bounds: {:?}, seed: {}, hydrology: {:?} }}",
			self.bounds, self.seed, self.hydrology
		)
	}
}
