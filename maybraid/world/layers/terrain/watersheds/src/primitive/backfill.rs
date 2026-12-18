//! Per-node post-carve terrain height noise (basin / rim / node).
//!
//! Applied **after** carve → rim → apron elevation blend so hummocks / shore
//! grit can rise into an already-corrected bed. One optional
//! [`HydroBackfill`] lives on each [`crate::primitive::node::HydroNode`].
//! Multi-node terrain blends soft-max each node's raise over bare \(h_0\)
//! (see [`crate::primitive::node::HydroNode::elevation_blend`]) so corridor
//! overlaps do not sum grit.
//!
//! Amplitude for basin recipes is **depth-incentive**: callers supply a
//! freeboard (depth below \(W\)) and a [`BasinBackfillParams::depth_frac`].

use crate::primitive::node::HydroNode;
use bevy_math::Vec2;
use procedural_common::Smoothstep01;
use terrain_stamps::RegionNoise;

/// Raise-only deposits at the rich end of the range share the bog crest
/// calibration. At 40% noise a mound reaches the resting surface. Very
/// shallow beds still have room for a low emergent crest.
pub(crate) const CREST_UNIT: f32 = 0.4;
pub(crate) const CREST_HEIGHT_M: f32 = 0.95;

pub(crate) fn crest_amplitude(depth: f32, height: f32, unit: f32) -> f32 {
	let depth = depth.max(0.0);
	(depth / unit.clamp(0.05, 1.0)).max(depth + height.max(0.0))
}

/// Which footprint a backfill weights within (along occupancy \(\phi\)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HydroBackfillKind {
	/// Inside the wet core (\(\phi \le 0\)), soft fade past shore.
	Basin,
	/// Band centered on wet shore \(\phi = 0\) (either side into carve and rim).
	Rim,
	/// Full node correction support (rim + apron).
	Node,
}

/// Runtime backfill recipe attached to a single [`HydroNode`].
#[derive(Debug, Clone)]
pub enum HydroBackfill {
	Basin(BasinBackfill),
	Rim(RimBackfill),
	/// Local shore detail measured against the connected hydraulic union.
	ExposedRim(RimBackfill),
	Node(NodeBackfill),
}

impl HydroBackfill {
	pub fn kind(&self) -> HydroBackfillKind {
		match self {
			Self::Basin(_) => HydroBackfillKind::Basin,
			Self::Rim(_) | Self::ExposedRim(_) => HydroBackfillKind::Rim,
			Self::Node(_) => HydroBackfillKind::Node,
		}
	}

	/// Softmask weight in \([0, 1]\) at `p` for this node's occupancy.
	pub fn weight(&self, node: &HydroNode, p: Vec2) -> f32 {
		match self {
			Self::Basin(b) => b.weight(node, p),
			Self::Rim(b) => b.weight(node, p),
			Self::ExposedRim(b) => {
				let band = b.band.clamp(1e-3, EXPOSED_SHORE_MAX_BAND);
				1.0 - Smoothstep01::eval(node.phi(p).abs() / band)
			}
			Self::Node(b) => b.weight(node, p),
		}
	}

	/// Height delta before weight (raise-only when configured).
	pub fn delta(&self, node: &HydroNode, p: Vec2) -> f32 {
		match self {
			Self::Basin(b) => b.delta(p),
			Self::Rim(b) => b.delta(p),
			Self::ExposedRim(b) => match (&node.river_section, &node.primitive.footprint) {
				(Some(section), crate::HydroFootprint::Reach(segment)) => {
					// Quiet the exposed gravel with the submerged detail, but
					// keep the existing upper bound on dry bank relief.
					b.delta(p)
						* section.gravel_factor(segment, p)
						* section.bank_detail(segment, p).min(1.0)
				}
				(_, crate::HydroFootprint::Ellipse(_)) => b.lake_fill(p),
				_ => b.delta(p),
			},
			Self::Node(b) => b.delta(p),
		}
	}

	/// Maximum outward support along the warped occupancy coordinate.
	pub fn outward_support(&self, node: &HydroNode) -> f32 {
		match self {
			Self::Basin(b) => b.fade.max(1e-3),
			Self::Rim(b) => b.band.max(1e-3),
			Self::ExposedRim(b) => b.band.clamp(1e-3, EXPOSED_SHORE_MAX_BAND),
			Self::Node(b) => {
				node.params.rim.width.max(0.0) + node.params.apron.width.max(0.0) + b.fade.max(1e-3)
			}
		}
	}

	/// `h + weight * delta`.
	pub fn compose(&self, h: f32, node: &HydroNode, p: Vec2) -> f32 {
		let w = self.weight(node, p);
		if w <= 1e-6 {
			return h;
		}
		h + w * self.delta(node, p)
	}
}

/// Basin: soft inside wet carve, fade across \(\phi \in [0, fade]\).
#[derive(Debug, Clone)]
pub struct BasinBackfill {
	pub noise: RegionNoise,
	pub fade: f32,
	pub add_only: bool,
}

impl BasinBackfill {
	pub fn weight(&self, node: &HydroNode, p: Vec2) -> f32 {
		let phi = node.phi(p);
		let fade = self.fade.max(1e-3);
		if phi <= 0.0 {
			1.0
		} else if phi >= fade {
			0.0
		} else {
			let t = phi / fade;
			1.0 - Smoothstep01::eval(t)
		}
	}

	pub fn delta(&self, p: Vec2) -> f32 {
		sample_delta(&self.noise, p, self.add_only)
	}
}

/// Rim: peak at \(\phi = 0\), half-width [`Self::band`] either side (symmetric).
#[derive(Debug, Clone)]
pub struct RimBackfill {
	pub noise: RegionNoise,
	/// Half-width (wu) of the effect about the wet shore (into carve and rim).
	pub band: f32,
	pub add_only: bool,
}

impl RimBackfill {
	/// Keep broad deposits relative to the reserved reach radius or shared
	/// lake band. Sample the fine layer in metres on an independent noise
	/// slice, so its grain stays fixed even on the widest rivers.
	fn margin_field(&self, p: Vec2, scale: f32, relief: f32, detail: f32) -> f32 {
		const MIN_SCALE_M: f32 = 12.0;
		const BROAD_RADII: f32 = 2.4;
		const DETAIL_RADII: f32 = 0.63;
		const DETAIL_GAIN: f32 = 0.45;
		const GRAIN_M: f32 = 10.0;
		const GRAIN_GAIN: f32 = 0.25;
		const MAX_GRAIN_RELIEF_M: f32 = 1.0;
		let q = p * (self.band / scale.max(MIN_SCALE_M));
		let grain = self.noise.noise.raw_3d(p.x / GRAIN_M, p.y / GRAIN_M, 0.5);
		let gain = (GRAIN_GAIN * detail).min(MAX_GRAIN_RELIEF_M / relief.max(0.001));
		self.noise.sample_height(q / BROAD_RADII)
			+ DETAIL_GAIN * detail * self.noise.sample_height(q.perp() / DETAIL_RADII)
			+ gain * self.noise.noise.params().amplitude * grain
	}

	pub(super) fn channel_fill(
		&self,
		p: Vec2,
		radius: f32,
		depth: f32,
		supply: f32,
		detail: f32,
	) -> f32 {
		const MAX_LIFT_SHARE: f32 = 0.09;
		const MAX_LIFT_M: f32 = 5.0;
		let relief = depth + (radius * MAX_LIFT_SHARE).min(MAX_LIFT_M);
		let field = self.margin_field(p, radius, relief, detail);
		let unit = field / self.noise.noise.params().amplitude.max(0.001);
		// Keep the broad positive shelves. Both signs also raise bog-like
		// mounds. Scale by supply before capping so strong patches can
		// emerge even on a reach with moderate average supply.
		let shelf = relief * Smoothstep01::eval(unit / CREST_UNIT);
		let mound = crest_amplitude(depth, CREST_HEIGHT_M, CREST_UNIT) * unit.abs();
		(supply * shelf.max(mound)).min(relief)
	}

	/// The exposed rim and restored island shores share one field, independent
	/// of the sizes, orientations and ordering of the overlapping bowls.
	fn lake_fill(&self, p: Vec2) -> f32 {
		let field = self.margin_field(p, self.band, self.noise.noise.params().amplitude, 1.0);
		if self.add_only {
			field.abs().min(Self::beach_depth(self.band) + CREST_HEIGHT_M)
		} else {
			field
		}
	}

	const BEACH_GRADE: f32 = 0.15;

	// The depth halfway down a shared beach band is independent of the
	// owning lobe. Scaling by bowl depth would create tall piles and seams.
	fn beach_depth(band: f32) -> f32 {
		0.5 * band * Self::BEACH_GRADE
	}

	/// Noise amplitude for sediment-rich, emergent lake margins.
	pub fn beach_amplitude(band: f32) -> f32 {
		crest_amplitude(Self::beach_depth(band), CREST_HEIGHT_M, CREST_UNIT)
	}

	/// Vertical projection onto an emergent shore. A gentle beach gets a
	/// broad deposit; on steep cliffs only the toe receives sediment.
	pub(crate) fn waterline_delta(&self, height_above_water: f32, p: Vec2) -> f32 {
		let vertical_band = self.band * Self::BEACH_GRADE;
		if height_above_water.abs() >= vertical_band {
			return 0.0;
		}
		self.lake_fill(p) * (1.0 - Smoothstep01::eval(height_above_water.abs() / vertical_band))
	}

	pub fn weight(&self, node: &HydroNode, p: Vec2) -> f32 {
		let band = self.band.max(1e-3);
		let phi = node.phi(p);
		let t = (phi.abs() / band).clamp(0.0, 1.0);
		1.0 - Smoothstep01::eval(t)
	}

	pub fn delta(&self, p: Vec2) -> f32 {
		sample_delta(&self.noise, p, self.add_only)
	}
}

/// Node: soft across rim + apron support.
#[derive(Debug, Clone)]
pub struct NodeBackfill {
	pub noise: RegionNoise,
	pub fade: f32,
	pub add_only: bool,
}

impl NodeBackfill {
	pub fn weight(&self, node: &HydroNode, p: Vec2) -> f32 {
		let phi = node.phi(p);
		let support = node.params.rim.width.max(0.0) + node.params.apron.width.max(0.0);
		let fade = self.fade.max(1e-3);
		let outer = support + fade;
		if phi <= support {
			1.0
		} else if phi >= outer {
			0.0
		} else {
			let t = (phi - support) / fade;
			1.0 - Smoothstep01::eval(t)
		}
	}

	pub fn delta(&self, p: Vec2) -> f32 {
		sample_delta(&self.noise, p, self.add_only)
	}
}

#[inline]
fn sample_delta(noise: &RegionNoise, p: Vec2, add_only: bool) -> f32 {
	let raw = noise.sample_height(p);
	if add_only {
		raw.abs()
	} else {
		raw
	}
}

/// Depth-incentive authoring for a basin backfill noise draw.
///
/// World amplitude is `freeboard * depth_frac` via [`Self::amp_for_freeboard`].
#[derive(Debug, Clone, Copy)]
pub struct BasinBackfillParams {
	/// Noise amplitude as a multiple of bowl freeboard (`1` ≈ full-scale raise
	/// equals depth below \(W\)).
	pub depth_frac: f32,
	pub freq: f32,
	pub fade: f32,
	/// FBM octave count (≥1). Extra octaves densify mound packing.
	pub octaves: u8,
	/// Raise-only mounds (no bipolar digs into the carved bed).
	pub add_only: bool,
}

impl Default for BasinBackfillParams {
	fn default() -> Self {
		Self { depth_frac: 1.0, freq: 0.04, fade: 2.0, octaves: 1, add_only: false }
	}
}

impl BasinBackfillParams {
	/// `freeboard * depth_frac` (both non-negative).
	pub fn amp_for_freeboard(&self, freeboard: f32) -> f32 {
		freeboard.max(0.0) * self.depth_frac.max(0.0)
	}

	/// Near-surface peaking: depth_frac large enough that unit noise crests at \(W\).
	pub fn near_surface(mut self, freeboard: f32, peak_above_w: f32, crest_unit: f32) -> Self {
		let fb = freeboard.max(1e-3);
		let amp = crest_amplitude(fb, peak_above_w, crest_unit);
		self.depth_frac = amp / fb;
		self.add_only = true;
		self
	}

	/// Milder fill: smaller fraction of freeboard (farther from surface on average).
	pub fn farther_from_surface(mut self, depth_frac: f32) -> Self {
		self.depth_frac = depth_frac.max(0.0);
		self
	}

	/// Build a [`HydroBackfill::Basin`] with amplitude from `freeboard`.
	pub fn sample_over_freeboard(
		&self,
		freeboard: f32,
		seed: u32,
		salt_offset: u32,
	) -> HydroBackfill {
		use procedural_common::{NoiseParams, NoiseType};

		let noise = RegionNoise::from_params(NoiseParams {
			seed: seed.wrapping_add(salt_offset) as i32,
			frequency: self.freq.max(1.0e-4).clamp(1.0e-4, 0.14),
			amplitude: self.amp_for_freeboard(freeboard),
			octaves: self.octaves.max(1) as u32,
			noise_type: NoiseType::Perlin,
		});
		HydroBackfill::Basin(BasinBackfill {
			noise,
			fade: self.fade.max(0.25),
			add_only: self.add_only,
		})
	}
}

/// Authoring knobs for rim (shore-band) backfill.
#[derive(Debug, Clone, Copy)]
pub struct RimBackfillParams {
	/// Half-width (wu) either side of \(\phi = 0\).
	pub band: f32,
	/// World-space noise amplitude.
	pub amp: f32,
	pub freq: f32,
	pub octaves: u8,
	pub add_only: bool,
}

impl Default for RimBackfillParams {
	fn default() -> Self {
		Self { band: 14.0, amp: 3.5, freq: 0.045, octaves: 2, add_only: true }
	}
}

impl RimBackfillParams {
	/// Size band (and a matching amp) from a characteristic leaf extent.
	///
	/// `band = extent * band_frac`; amp scales with band so grit stays visible.
	/// Leaf stamps choose `band_frac` / freq in their authored modules.
	pub fn from_extent(extent: f32, band_frac: f32) -> Self {
		let e = extent.max(1.0);
		let frac = band_frac.clamp(0.05, 0.95);
		let band = (e * frac).max(4.0);
		// ~55% of band height, floored so small leaves still punch.
		let amp = (band * 0.55).clamp(5.0, 18.0);
		Self { band, amp, ..Self::default() }
	}

	/// Build a [`HydroBackfill::Rim`].
	pub fn sample(&self, seed: u32, salt_offset: u32) -> HydroBackfill {
		use procedural_common::{NoiseParams, NoiseType};

		let noise = RegionNoise::from_params(NoiseParams {
			seed: seed.wrapping_add(salt_offset) as i32,
			frequency: self.freq.max(1.0e-4).clamp(1.0e-4, 0.14),
			amplitude: self.amp.max(0.0),
			octaves: self.octaves.max(1) as u32,
			noise_type: NoiseType::Perlin,
		});
		HydroBackfill::Rim(RimBackfill { noise, band: self.band.max(0.5), add_only: self.add_only })
	}
}

/// Authoring knobs for whole-node backfill.
#[derive(Debug, Clone, Copy)]
pub struct NodeBackfillParams {
	pub amp: f32,
	pub freq: f32,
	pub fade: f32,
	pub octaves: u8,
	pub add_only: bool,
}

impl Default for NodeBackfillParams {
	fn default() -> Self {
		Self { amp: 1.5, freq: 0.03, fade: 3.0, octaves: 1, add_only: true }
	}
}

impl NodeBackfillParams {
	/// Build a [`HydroBackfill::Node`].
	pub fn sample(&self, seed: u32, salt_offset: u32) -> HydroBackfill {
		use procedural_common::{NoiseParams, NoiseType};

		let noise = RegionNoise::from_params(NoiseParams {
			seed: seed.wrapping_add(salt_offset) as i32,
			frequency: self.freq.max(1.0e-4).clamp(1.0e-4, 0.14),
			amplitude: self.amp.max(0.0),
			octaves: self.octaves.max(1) as u32,
			noise_type: NoiseType::Perlin,
		});
		HydroBackfill::Node(NodeBackfill {
			noise,
			fade: self.fade.max(0.25),
			add_only: self.add_only,
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::primitive::hydro::HydroPrimitive;
	use crate::primitive::hydro::{HydroElevation, HydroFootprint, ReachProfile, ReachSegment};
	use crate::primitive::parameters::HydroParams;

	fn reach_node(half_width: f32) -> HydroNode {
		let mut params = HydroParams::default();
		params.rim.width = 4.0;
		params.apron.width = 8.0;
		HydroNode::new(
			HydroPrimitive {
				footprint: HydroFootprint::Reach(ReachSegment {
					a: Vec2::new(0.0, 0.0),
					b: Vec2::new(40.0, 0.0),
					half_width,
				}),
				elevation: HydroElevation::Reach(ReachProfile {
					surface_a: 30.0,
					surface_b: 30.0,
					center_depth: 3.0,
				}),
				influence_pad: 12.0,
			},
			params,
			12.0,
		)
	}

	#[test]
	fn basin_weight_inside_wet_outside_fade() -> anyhow::Result<()> {
		let node = reach_node(8.0);
		let bf = BasinBackfill {
			noise: RegionNoise::from_seed(1, 0.05, 2.0),
			fade: 2.0,
			add_only: true,
		};
		let w_in = bf.weight(&node, Vec2::new(20.0, 0.0));
		let w_far = bf.weight(&node, Vec2::new(20.0, 20.0));
		anyhow::ensure!(w_in > 0.95, "wet interior weight {w_in}");
		anyhow::ensure!(w_far < 0.05, "far weight {w_far}");
		Ok(())
	}

	#[test]
	fn rim_weight_peaks_at_shore() -> anyhow::Result<()> {
		let node = reach_node(8.0);
		let bf =
			RimBackfill { noise: RegionNoise::from_seed(2, 0.05, 2.0), band: 4.0, add_only: true };
		let w_shore = bf.weight(&node, Vec2::new(20.0, 8.0));
		let w_far = bf.weight(&node, Vec2::new(20.0, 20.0));
		anyhow::ensure!(w_shore > 0.9, "shore weight {w_shore}");
		anyhow::ensure!(w_far < 0.05, "far weight {w_far}");
		Ok(())
	}

	#[test]
	fn node_weight_covers_apron_support() -> anyhow::Result<()> {
		let node = reach_node(8.0);
		let bf =
			NodeBackfill { noise: RegionNoise::from_seed(3, 0.05, 2.0), fade: 2.0, add_only: true };
		// rim 4 + apron 8 → support 12; φ≈10 at y=18.
		let w_mid = bf.weight(&node, Vec2::new(20.0, 14.0));
		let w_far = bf.weight(&node, Vec2::new(20.0, 40.0));
		anyhow::ensure!(w_mid > 0.9, "support weight {w_mid}");
		anyhow::ensure!(w_far < 0.05, "far weight {w_far}");
		Ok(())
	}

	#[test]
	fn amp_scales_with_freeboard_and_depth_frac() -> anyhow::Result<()> {
		let p = BasinBackfillParams { depth_frac: 1.25, ..BasinBackfillParams::default() };
		anyhow::ensure!((p.amp_for_freeboard(8.0) - 10.0).abs() < 1e-4);
		anyhow::ensure!((p.amp_for_freeboard(4.0) - 5.0).abs() < 1e-4);
		Ok(())
	}

	#[test]
	fn rich_shores_use_bog_crest_strength_but_limit_exposed_height() {
		let band = 60.0;
		let depth = RimBackfill::beach_depth(band);
		let bog = crate::BogBasinFill::default();
		let amplitude = RimBackfill::beach_amplitude(band);
		assert!((amplitude - depth * bog.depth_frac(depth)).abs() < 1e-5);
		assert!((amplitude * 0.4 - depth).abs() < 1e-5);
		let rim = RimBackfill {
			noise: RegionNoise::from_seed(42, band.recip(), amplitude),
			band,
			add_only: true,
		};
		let mut peak = 0.0_f32;
		for i in 0..400 {
			let p = Vec2::new(i as f32, 23.);
			peak = peak.max(rim.waterline_delta(0., p));
			assert_eq!(rim.waterline_delta(-rim.band * RimBackfill::BEACH_GRADE, p), 0.);
		}
		assert!(peak > depth && peak <= depth + bog.peak_above_w, "peak={peak}");
	}

	#[test]
	fn negative_noise_can_raise_a_deep_margin_without_raising_the_whole_shelf() {
		let rim = RimBackfill {
			noise: RegionNoise::from_seed(42, 1.0 / 60.0, 4.0),
			band: 60.0,
			add_only: true,
		};
		let (depth, radius) = (8.0, 100.0);
		let mut emerged = false;
		let mut open = false;
		for i in 0..800 {
			let p = Vec2::new(i as f32 * 5.0, 23.);
			let lift = rim.channel_fill(p, radius, depth, 1.0, 1.0);
			let unit = rim.margin_field(p, radius, 13., 1.0) / 4.;
			emerged |= unit < -0.4 && lift > depth;
			open |= unit.abs() < 0.05 && lift < depth * 0.15;
			assert!((0.0..=13.0).contains(&lift));
		}
		assert!(emerged && open);
	}

	#[test]
	fn broad_rivers_keep_local_detail_and_continuous_fill() {
		let rim = RimBackfill {
			noise: RegionNoise::from_seed(42, 1.0 / 60.0, 4.0),
			band: 60.0,
			add_only: true,
		};
		// At this radius the reach-relative bands barely curve over 10 m.
		// A five-metre second difference isolates the fine deposit.
		let fill = |x| rim.channel_fill(Vec2::new(x, 23.0), 500.0, 4.0, 1.0, 1.0);
		let mut peak = 0.0_f32;
		for i in 0..80 {
			let x = i as f32 * 5.0;
			let h = fill(x);
			assert!((0.0..=9.0).contains(&h));
			assert!((fill(x + 0.01) - h).abs() < 0.02);
			peak = peak.max((fill(x - 5.0) + fill(x + 5.0) - 2.0 * h).abs());
		}
		assert!(peak > 0.2, "fine deposit missing: {peak}");
	}

	#[test]
	fn bank_detail_changes_short_scale_relief_within_the_same_deposit_cap() {
		let rim = RimBackfill {
			noise: RegionNoise::from_seed(42, 1.0 / 60.0, 4.0),
			band: 60.0,
			add_only: true,
		};
		// Sum second differences at 5 m intervals to exclude the mean
		// height and local grade. Compare the exact same transect.
		let roughness = |gain| {
			let lift = |x| rim.channel_fill(Vec2::new(x, 23.0), 80.0, 4.0, 1.0, gain);
			let mut total = 0.0;
			for i in 1..1000 {
				let x = i as f32 * 5.0;
				let h = lift(x);
				assert!((0.0..=9.0).contains(&h));
				total += (lift(x - 5.0) + lift(x + 5.0) - 2.0 * h).abs();
			}
			total
		};
		let reference = roughness(1.0);
		assert!(roughness(0.15) < reference);
		assert!(roughness(1.85) > reference);
	}

	#[test]
	fn lake_rim_and_restored_shore_share_detail_across_different_lobes() {
		use crate::primitive::hydro::{Ellipse, RadialBowl};
		let rim = RimBackfill {
			noise: RegionNoise::from_seed(42, 1.0 / 60.0, 4.0),
			band: 60.0,
			add_only: true,
		};
		let shore = HydroBackfill::ExposedRim(rim.clone());
		let lobe = |radius| {
			HydroNode::new(
				HydroPrimitive {
					footprint: HydroFootprint::Ellipse(Ellipse {
						center: Vec2::X * radius,
						radii: Vec2::splat(radius),
						rotation: 0.0,
					}),
					elevation: HydroElevation::Radial(RadialBowl {
						surface: 30.0,
						center_depth: 25.0,
					}),
					influence_pad: 0.0,
				},
				HydroParams::default(),
				0.0,
			)
		};
		let a = lobe(200.0);
		let b = lobe(800.0);
		let mut peak = 0.0_f32;
		for i in 0..80 {
			let p = Vec2::new(2.0, i as f32);
			let h = shore.delta(&a, p);
			assert_eq!(h, shore.delta(&b, p));
			assert_eq!(h, rim.waterline_delta(0.0, p));
			assert!(h >= 0.0);
			assert_eq!(rim.waterline_delta(10.0, p), 0.0);
			assert_eq!(rim.waterline_delta(-10.0, p), 0.0);
			peak = peak.max((h - rim.delta(p)).abs());
		}
		assert!(peak > 0.2, "expected more than the original rim noise");
	}

	#[test]
	fn rim_params_scale_from_extent() -> anyhow::Result<()> {
		let p = RimBackfillParams::from_extent(80.0, 0.45);
		anyhow::ensure!((p.band - 36.0).abs() < 1e-3, "band={}", p.band);
		anyhow::ensure!(p.amp >= 12.0, "amp should scale with band, got {}", p.amp);
		Ok(())
	}
}

/// Shore detail stays local even on kilometer-scale lakes. All connected nodes
/// reserve twice this distance for bounded union queries, including reaches.
pub const EXPOSED_SHORE_MAX_BAND: f32 = 64.0;

/// Restore a smooth spatial fraction of the incoming terrain after carving.
/// The mask restores existing ridges; it does not invent an island height.
#[derive(Debug, Clone)]
pub struct ResidualBackfill {
	pub center: Vec2,
	pub radii: Vec2,
	pub rotation: f32,
	pub fraction: f32,
}

impl ResidualBackfill {
	pub fn ellipse(center: Vec2, radii: Vec2, fraction: f32) -> Self {
		Self { center, radii, rotation: 0.0, fraction: fraction.clamp(0.0, 1.0) }
	}

	pub fn weight(&self, p: Vec2) -> f32 {
		let ellipse = crate::primitive::hydro::Ellipse {
			center: self.center,
			radii: self.radii,
			rotation: self.rotation,
		};
		// Full restoration in the inner half, fading to zero at the mask edge.
		self.fraction.clamp(0.0, 1.0)
			* (1.0 - Smoothstep01::eval((ellipse.radial_norm(p) - 0.5) * 2.0))
	}
}
