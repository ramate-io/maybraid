//! Private art direction for the reference landing, not additional recipe knobs.
//!
//! Distances are in unscaled mesh-local units (one unit is one world meter at
//! identity placement); angles are radians unless a field explicitly says turns
//! or pi. Birth/lifetime values are fractions of the reference effect duration.
//! The evaluator retains f64 arithmetic and the reference's operation ordering.

/// `base + span * random`, with random in [0, 1). A span is a width, not an endpoint.
#[derive(Clone, Copy)]
pub(super) struct Variation {
	pub base: f64,
	pub span: f64,
}
impl Variation {
	pub const fn new(base: f64, span: f64) -> Self {
		Self { base, span }
	}
	pub fn sample(self, random: f64) -> f64 {
		self.base + self.span * random
	}
}

/// Short, compact puffs that establish the impact center before the ring expands.
pub(super) struct CentralPuff {
	pub birth_stagger: f64,
	pub lifetime: Variation,
	pub angular_drift: f64,
	pub start_radius: f64,
	pub end_radius: Variation,
	/// Dimensionless XYZ multipliers of the source mesh.
	pub scale: [f64; 3],
	/// Fraction of each puff's own lifetime at which dissolution begins.
	pub dissolve_start: Variation,
}
impl CentralPuff {
	pub const REFERENCE: Self = Self {
		birth_stagger: 0.018,
		lifetime: Variation::new(0.255, 0.055),
		angular_drift: 0.03,
		start_radius: 0.025,
		end_radius: Variation::new(0.075, 0.025),
		scale: [0.095, 0.071, 0.092],
		dissolve_start: Variation::new(0.31, 0.05),
	};
}

/// Larger bodies distributed around the impact with uneven angular spacing.
pub(super) struct RingPuff {
	/// Relative sector weights, normalized by their sum when placing the ring.
	pub sector_weight: Variation,
	pub birth: Variation,
	pub lifetime: Variation,
	/// Symmetric relative variation of X/Z scale around one.
	pub size_variation: f64,
	/// Facing offset from the radial direction, in multiples of pi radians.
	pub yaw_offset_pi: Variation,
	pub yaw_drift: f64,
	pub angular_drift: f64,
	pub start_radius: Variation,
	pub end_radius: Variation,
	pub travel_multiplier: f64,
	pub scale: [f64; 3],
	pub height_multiplier: Variation,
	pub dissolve_start: Variation,
	/// Height added by curl, expressed relative to the envelope's reference height.
	pub curl_height: Variation,
}
impl RingPuff {
	pub const REFERENCE: Self = Self {
		sector_weight: Variation::new(0.70, 0.60),
		birth: Variation::new(0.027, 0.108),
		lifetime: Variation::new(0.735, 0.175),
		size_variation: 0.22,
		yaw_offset_pi: Variation::new(0.38, 0.22),
		yaw_drift: 0.075,
		angular_drift: 0.055,
		start_radius: Variation::new(0.105, 0.065),
		end_radius: Variation::new(0.62, 0.11),
		travel_multiplier: 1.25,
		scale: [0.292, 0.146, 0.275],
		height_multiplier: Variation::new(0.86, 0.24),
		dissolve_start: Variation::new(0.57, 0.09),
		curl_height: Variation::new(0.008, 0.008),
	};
}

/// Smaller followers inherit a pair of ring bodies' geometry and end radii.
pub(super) struct TrailingPuff {
	/// Integer fraction of ring slots separating the two followed bodies.
	pub partner_offset: (usize, usize),
	pub birth: Variation,
	pub lifetime: Variation,
	pub angle_jitter: f64,
	pub yaw_offset: f64,
	pub yaw_drift: f64,
	pub angular_drift: f64,
	pub start_radius: Variation,
	pub end_radius_offset: f64,
	pub scale_multiplier: f64,
	pub dissolve_start: Variation,
	pub curl_height: Variation,
}
impl TrailingPuff {
	pub const REFERENCE: Self = Self {
		partner_offset: (7, 12),
		birth: Variation::new(0.143, 0.036),
		lifetime: Variation::new(0.64, 0.08),
		angle_jitter: 0.075,
		yaw_offset: 0.20,
		yaw_drift: 0.095,
		angular_drift: 0.06,
		start_radius: Variation::new(0.36, 0.03),
		end_radius_offset: 0.025,
		scale_multiplier: 0.72,
		dissolve_start: Variation::new(0.56, 0.055),
		curl_height: Variation::new(0.025, 0.010),
	};
}

/// Per-puff animation phases. All times are fractions of that puff's lifetime,
/// independently of its birth time or the effect's configured duration.
pub(super) struct AgeEnvelope {
	pub travel_end: f64,
	pub angular_drift_end: f64,
	pub yaw_drift_end: f64,
	pub central_growth_end: f64,
	pub ring_growth_end: f64,
	pub growth: Variation,
	/// Initial Y flattening and the amount restored over the stretch phase.
	pub height: Variation,
	pub stretch_start: f64,
	pub stretch_duration: f64,
	pub curl_start: f64,
	pub curl_duration: f64,
	pub curl_reference_height: f64,
	pub ground_clearance: f32,
	/// Leave an interval before dissolve_end even when a recipe shifts the start.
	pub latest_dissolve_start: f64,
	pub dissolve_end: f64,
	/// Goes slightly below zero and above one to retain/remove every noise value.
	pub dissolve_threshold: Variation,
}
impl AgeEnvelope {
	pub const REFERENCE: Self = Self {
		travel_end: 0.84,
		angular_drift_end: 0.85,
		yaw_drift_end: 0.75,
		central_growth_end: 0.29,
		ring_growth_end: 0.245,
		growth: Variation::new(0.035, 0.965),
		height: Variation::new(0.88, 0.12),
		stretch_start: 0.08,
		stretch_duration: 0.52,
		curl_start: 0.12,
		curl_duration: 0.55,
		curl_reference_height: 0.15,
		ground_clearance: 0.004,
		latest_dissolve_start: 0.95,
		dissolve_end: 0.96,
		dissolve_threshold: Variation::new(-0.02, 1.04),
	};
}
