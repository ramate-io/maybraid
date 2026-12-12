//! Height operators produced by landform stamps.

pub mod affine;
pub mod bowl;
pub mod cell_domain;
pub mod grading;
pub mod multi_polyline_band;
pub mod polyline_grading;

pub use affine::RegionAffineModulation;
pub use bowl::RegionBowlModulation;
pub use cell_domain::{CellDomainMask, CELL_DOMAIN_EASE_FRAC, DEFAULT_CELL_DOMAIN_EASE};
pub use grading::RegionGradingModulation;
pub use multi_polyline_band::{
	soft_voronoi_weights, MultiPolylineBandModulation, MultiPolylineBandPart,
	MultiPolylineOffsetModulation, MultiPolylineOffsetPart,
};
pub use polyline_grading::{PolylineGradeMode, RegionPolylineGradingModulation};

use crate::TerrainCharacterField;
use bevy_math::Vec2;
use procedural_common::Bounds2;

/// All Stamp height operators — preferred consumer surface for durham compose.
#[derive(Debug, Clone)]
pub enum StampModulation {
	/// Ordered feature operations, allowing one influence mask for the whole leaf.
	Sequence(Vec<StampModulation>),
	Affine(RegionAffineModulation),
	Grading(RegionGradingModulation),
	Bowl(RegionBowlModulation),
	PolylineGrading(RegionPolylineGradingModulation),
	MultiPolylineBand(MultiPolylineBandModulation),
	MultiPolylineOffset(MultiPolylineOffsetModulation),
	/// World-space character mask and a fixed leaf orientation. The outer cell mask
	/// still owns support; character never expands it.
	CharacterBound {
		field: TerrainCharacterField,
		center: Vec2,
		axis: Vec2,
		inner: Box<StampModulation>,
	},
	/// Construction op bound to a cell / leaf domain (hard-clip + edge ease).
	CellBound {
		domain: CellDomainMask,
		inner: Box<StampModulation>,
	},
}

impl StampModulation {
	pub fn modify_elevation(&self, elevation: f32, x: f32, z: f32) -> f32 {
		match self {
			Self::Sequence(ops) => ops.iter().fold(elevation, |h, op| op.modify_elevation(h, x, z)),
			Self::Affine(m) => m.modify_elevation(elevation, x, z),
			Self::Grading(m) => m.modify_elevation(elevation, x, z),
			Self::Bowl(m) => m.modify_elevation(elevation, x, z),
			Self::PolylineGrading(m) => m.modify_elevation(elevation, x, z),
			Self::MultiPolylineBand(m) => m.modify_elevation(elevation, x, z),
			Self::MultiPolylineOffset(m) => m.modify_elevation(elevation, x, z),
			Self::CharacterBound { field, center, axis, inner } => {
				if !field.enabled {
					return inner.modify_elevation(elevation, x, z);
				}
				let p = Vec2::new(x, z);
				let weight = field.sample(p).stamp_strength.clamp(0.0, 1.0);
				if weight == 0.0 {
					return elevation;
				}
				let delta = p - *center;
				let q =
					*center + Vec2::new(delta.dot(*axis), delta.dot(Vec2::new(-axis.y, axis.x)));
				elevation + weight * (inner.modify_elevation(elevation, q.x, q.y) - elevation)
			}
			Self::CellBound { domain, inner } => {
				let w = domain.weight(x, z);
				if w <= 0.0 {
					return elevation;
				}
				let y = inner.modify_elevation(elevation, x, z);
				if w >= 1.0 {
					return y;
				}
				elevation + w * (y - elevation)
			}
		}
	}

	/// Wrap this op in a cell-domain mask (hard exterior clip + interior ease).
	pub fn bind_to_cell(self, bounds: Bounds2) -> Self {
		Self::CellBound { domain: CellDomainMask::for_bounds(bounds), inner: Box::new(self) }
	}

	/// Bind every modulation to `bounds` so support is exactly identity outside.
	pub fn bind_all(modulations: Vec<Self>, bounds: Bounds2) -> Vec<Self> {
		modulations.into_iter().map(|m| m.bind_to_cell(bounds)).collect()
	}
}
