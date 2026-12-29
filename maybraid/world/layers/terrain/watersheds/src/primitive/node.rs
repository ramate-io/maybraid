//! Hydrology nodes: hydraulic primitive + rim/apron [`HydroParams`].
//!
//! See [`crate::WATERSHED_CORRECTION`](../WATERSHED_CORRECTION.md): nodes are the
//! source of truth for hydraulic geometry and parameters;
//! [`Self::max_correction_extent`] only governs spatial discoverability.
//!
//! Terrain correction blends per-node candidates by
//! [`Self::terrain_blend_classification`] priority: carve → soft shore →
//! rim → soft rim↔apron → apron.

use crate::primitive::backfill::{HydroBackfill, ResidualBackfill, EXPOSED_SHORE_MAX_BAND};
use crate::primitive::hydro::{
	smoothmax_fold, smoothmin_fold, HydroElevation, HydroFootprint, HydroPrimitive,
	SURFACE_SMOOTHMIN_K,
};
use crate::primitive::parameters::{CorrectionStage, TerrainBlendStage};
use bevy_math::Vec2;
use procedural_common::{Bounds2, Smoothstep01};

pub use crate::primitive::parameters::HydroParams;

/// One hydrology entity indexed by hydraulic support ⊕ correction extent.
#[derive(Debug, Clone)]
pub struct HydroNode {
	pub primitive: HydroPrimitive,
	pub params: HydroParams,
	/// Max distance beyond hydraulic support at which any correction pass may
	/// need this node. Indexing only — not the final apron profile.
	pub max_correction_extent: f32,
	/// Optional post-blend height noise (at most one kind for now).
	pub backfill: Option<HydroBackfill>,
	/// A shared connected hydraulic identity. Independent keys never average levels.
	pub body_key: Option<u64>,
	/// Subcatchments replace only their receiving body's buried surface.
	pub receiving_body: Option<u64>,
	/// Directed plan evidence for flat reaches (sloped reaches use their levels).
	pub downstream: Option<Vec2>,
	pub contributing_area: f32,
	/// Minimum bed clearance in the channel core, smoothly tapering at shore.
	pub reserved_clearance: f32,
	/// Opt-in restoration of incoming terrain in an island/peninsula mask.
	pub residual: Option<ResidualBackfill>,
	/// Optional compact owner boundary for pocket leaves, with an inward fade.
	pub support_bounds: Option<Bounds2>,
	/// Opt-in regional river bed; hydraulic surface and correction support stay fixed.
	pub river_section: Option<crate::primitive::channel::RiverSection>,
	/// Explicit graph connectivity; absence retains the legacy surface policy.
	pub river_topology: Option<crate::primitive::channel::RiverTopology>,
}

impl HydroNode {
	pub fn new(primitive: HydroPrimitive, params: HydroParams, max_correction_extent: f32) -> Self {
		Self {
			primitive,
			params,
			max_correction_extent: max_correction_extent.max(0.0),
			backfill: None,
			body_key: None,
			receiving_body: None,
			downstream: None,
			contributing_area: 0.0,
			reserved_clearance: 0.0,
			residual: None,
			support_bounds: None,
			river_section: None,
			river_topology: None,
		}
	}

	/// Retain a pocket's interior recipe while smoothly restoring identity at
	/// its allocation edge. Regional features should publish their full bounds.
	pub fn with_support_bounds(mut self, bounds: Bounds2) -> Self {
		self.support_bounds = Some(bounds);
		self
	}

	pub fn support_weight(&self, p: Vec2) -> f32 {
		let Some(bounds) = self.support_bounds else { return 1.0 };
		let edge = (p - bounds.min).min(bounds.max - p).min_element();
		Smoothstep01::eval(edge / 4.0)
	}

	fn within_support(&self, incoming: f32, candidate: f32, p: Vec2) -> f32 {
		incoming + self.support_weight(p) * (candidate - incoming)
	}

	pub fn with_body_key(mut self, key: u64) -> Self {
		self.body_key = Some(key);
		self
	}

	pub fn with_downstream(mut self, direction: Vec2, area: f32) -> Self {
		self.downstream = direction.try_normalize();
		self.contributing_area = area.max(0.0);
		self
	}

	pub fn with_reserved_clearance(mut self, clearance: f32) -> Self {
		self.reserved_clearance = clearance.max(0.0);
		self
	}

	pub fn with_residual(mut self, residual: ResidualBackfill) -> Self {
		self.residual = Some(residual);
		self
	}

	/// High to low regardless of endpoint order; flat reaches need plan evidence.
	pub fn downstream_unit(&self) -> Option<Vec2> {
		let (HydroFootprint::Reach(seg), HydroElevation::Reach(profile)) =
			(&self.primitive.footprint, &self.primitive.elevation)
		else {
			return None;
		};
		let axis = (seg.b - seg.a).try_normalize()?;
		let drop = profile.surface_a - profile.surface_b;
		if !drop.is_finite() {
			return None;
		}
		if drop.abs() > 1e-5 {
			Some(axis * drop.signum())
		} else {
			self.downstream.and_then(Vec2::try_normalize)
		}
	}

	pub fn reach_grade(&self) -> f32 {
		let (HydroFootprint::Reach(seg), HydroElevation::Reach(profile)) =
			(&self.primitive.footprint, &self.primitive.elevation)
		else {
			return 0.0;
		};
		let grade = (profile.surface_b - profile.surface_a).abs() / seg.a.distance(seg.b).max(1e-3);
		if grade.is_finite() {
			grade
		} else {
			0.0
		}
	}

	/// Attach a single backfill recipe (replaces any previous).
	pub fn with_backfill(mut self, backfill: HydroBackfill) -> Self {
		self.backfill = Some(backfill);
		self
	}

	/// Conservative support in the primitive occupancy coordinate. Warps and
	/// backfill fades add; a maximum of their separate widths is insufficient.
	pub fn index_pad(&self) -> f32 {
		let backfill = self
			.backfill
			.as_ref()
			.map(|b| b.outward_support(self) + self.params.boundary_noise_amp())
			.unwrap_or(0.0);
		// Bounded exposure searches inspect up to one band from p. A covering
		// neighbor may itself be one further band away from its own boundary.
		let union_halo = if self.body_key.is_some() {
			2.0 * EXPOSED_SHORE_MAX_BAND + self.params.boundary_noise_amp()
		} else {
			0.0
		};
		self.max_correction_extent
			.max(self.primitive.influence_pad)
			.max(self.params.correction_pad())
			.max(backfill)
			.max(union_halo)
			.max(0.5)
	}

	/// Representative interior sample (ellipse center / reach midpoint).
	pub fn sample_point(&self) -> Vec2 {
		match &self.primitive.footprint {
			HydroFootprint::Reach(seg) => (seg.a + seg.b) * 0.5,
			HydroFootprint::Ellipse(e) => e.center,
		}
	}

	/// AABB of hydraulic support expanded by [`Self::index_pad`].
	pub fn correction_index_bounds(&self) -> Bounds2 {
		let (mn, mx) = self.primitive.aabb();
		// Ellipse phi is an approximate SDF. Its normalized radial bound is
		// phi >= (r - 1) * min_radius, so aspect scales the safe world pad.
		let aspect = match &self.primitive.footprint {
			HydroFootprint::Ellipse(e) => {
				let r = e.radii.max(Vec2::splat(1e-3));
				r.max_element() / r.min_element()
			}
			HydroFootprint::Reach(_) => 1.0,
		};
		let pad = self.index_pad() * aspect;
		let bounds = Bounds2 { min: mn - Vec2::splat(pad), max: mx + Vec2::splat(pad) };
		if let Some(owner) = self.support_bounds {
			Bounds2 { min: bounds.min.max(owner.min), max: bounds.max.min(owner.max) }
		} else {
			bounds
		}
	}

	/// True when conservative correction support overlaps or touches `bounds`.
	pub fn correction_intersects(&self, bounds: Bounds2) -> bool {
		let support = self.correction_index_bounds();
		support.min.x <= bounds.max.x
			&& bounds.min.x <= support.max.x
			&& support.min.y <= bounds.max.y
			&& bounds.min.y <= support.max.y
	}

	/// True when [`Self::correction_index_bounds`] fits entirely inside `cell`.
	///
	/// Authored leaves use this in `hydro_nodes()` so oversized correction
	/// support never leaves the pocket cell.
	pub fn inbounds(&self, cell: Bounds2) -> bool {
		let b = self.correction_index_bounds();
		cell.contains(b.min) && cell.contains(b.max)
	}

	/// Occupancy SDF, optionally warped by shore [`HydroParams::boundary_noise`]
	/// (centroid → ring / wet \(\phi = 0\)).
	pub fn phi(&self, p: Vec2) -> f32 {
		let mut d = self.primitive.phi(p);
		if let HydroFootprint::Reach(segment) = &self.primitive.footprint {
			d += segment.half_width - self.reach_half_width(p);
		}
		if let Some(noise) = &self.params.boundary_noise {
			d += noise.sample_boundary(p);
		}
		if let Some(bounds) = self.support_bounds {
			// Intersect the wet solid with its compact owner using a finite
			// distance. Infinity here would collapse exterior water distances
			// to the aggregate bounds fallback during marching cubes.
			let center = (bounds.min + bounds.max) * 0.5;
			let half = (bounds.max - bounds.min) * 0.5;
			let q = (p - center).abs() - half;
			let owner_distance = q.max(Vec2::ZERO).length() + q.max_element().min(0.0);
			// The interior recipe is unchanged; only the same 4m compact
			// transition approaches the owner's finite exterior distance.
			d += (1.0 - self.support_weight(p)) * (d.max(owner_distance) - d);
		}
		d
	}

	/// Noisy rim-outer radius along occupancy \(\phi\) (ring → apron seam).
	///
	/// Independent of [`Self::phi`]'s shore warp: \(r_{\mathrm{rim}}(p) =
	/// r_{\mathrm{rim}} + \) [`HydroParams::rim_boundary_noise`].
	pub fn rim_outer(&self, p: Vec2) -> f32 {
		let mut r = self.params.rim.width.max(0.0);
		if let Some(noise) = &self.params.rim_boundary_noise {
			r += noise.sample_boundary(p);
		}
		r.max(0.0)
	}

	pub fn surface_level(&self, p: Vec2) -> f32 {
		self.primitive.surface_and_bed(p).0
	}

	/// Local wet width; the primitive retains the conservative reservation.
	pub fn reach_half_width(&self, p: Vec2) -> f32 {
		match (&self.primitive.footprint, &self.river_section) {
			(HydroFootprint::Reach(segment), Some(section)) => section.half_width(segment, p),
			(HydroFootprint::Reach(segment), None) => segment.half_width,
			_ => 0.0,
		}
	}

	pub fn bed_level(&self, p: Vec2) -> f32 {
		let (surface, bed) = self.primitive.surface_and_bed(p);
		match (&self.river_section, &self.primitive.footprint, &self.primitive.elevation) {
			(Some(section), HydroFootprint::Reach(segment), HydroElevation::Reach(profile)) => {
				surface - section.depth(segment, profile.center_depth, p)
			}
			_ => bed,
		}
	}

	/// Where `p` sits relative to this node's hydraulic support and bands.
	///
	/// Hard bands (water / debug): carve \(\phi \le 0\), rim, apron.
	/// Terrain blend uses [`Self::terrain_blend_classification`].
	pub fn point_classification(&self, p: Vec2) -> Option<CorrectionStage> {
		if self.support_weight(p) == 0.0 {
			return None;
		}
		let d = self.phi(p);
		let rim_edge = self.rim_outer(p);
		let apron_w = self.params.apron.width.max(0.0);
		if d <= 0.0 {
			Some(CorrectionStage::Carve)
		} else if d < rim_edge {
			Some(CorrectionStage::Rim)
		} else if d < rim_edge + apron_w {
			Some(CorrectionStage::Apron)
		} else {
			None
		}
	}

	/// Soft-aware band for terrain elevation blend (shore + rim↔apron zones).
	pub fn terrain_blend_classification(&self, p: Vec2) -> Option<TerrainBlendStage> {
		if self.support_weight(p) == 0.0 {
			return None;
		}
		let d = self.phi(p);
		let mu = self.shore_blend_half();
		let nu = self.rim_apron_blend_half();
		let rim_edge = self.rim_outer(p);
		let apron_w = self.params.apron.width.max(0.0);
		if d <= 0.0 {
			Some(TerrainBlendStage::Carve)
		} else if d <= mu {
			Some(TerrainBlendStage::SoftShore)
		} else if d < rim_edge - nu {
			Some(TerrainBlendStage::Rim)
		} else if d <= rim_edge + nu {
			Some(TerrainBlendStage::SoftRimApron)
		} else if d < rim_edge + apron_w {
			Some(TerrainBlendStage::Apron)
		} else {
			None
		}
	}

	#[inline]
	fn shore_blend_half(&self) -> f32 {
		self.params.shore_blend_half()
	}

	/// Bed graded toward free surface \(W\) as \(\phi \to 0^-\) (no bank lift).
	fn carve_bed_toward_w(&self, p: Vec2) -> f32 {
		let w = self.surface_level(p);
		let geo_bed = self.bed_level(p);
		let geo_depth = (w - geo_bed).max(0.0);
		let phi = self.phi(p);
		if phi >= 0.0 {
			return w;
		}
		let edge = self.params.boundary_noise_amp().max(2.0);
		let t = (-phi / edge).clamp(0.0, 1.0);
		let keep = Smoothstep01::eval(t);
		w - geo_depth * keep
	}

	/// Absolute bank across the rim band (classification uses noisy [`Self::phi`]).
	pub fn rim_candidate(&self, elevation: f32, p: Vec2) -> f32 {
		let bank = self.params.bank_target(self.surface_level(p), p);
		if self.params.rim.minimum_containment {
			bank.max(elevation)
		} else {
			bank
		}
	}

	/// Soft carve↔rim height across \(\phi \in [-\mu, +\mu]\).
	///
	/// Geometric bed falloff can disagree with [`Self::phi`]'s boundary noise;
	/// depth → 0 as \(\phi \to 0^-\) ([`Self::carve_bed_toward_w`]). Without
	/// shore blend the terrain meets at \(W\) then jumps to `bank_target` on the
	/// rim side — a vertical cliff along \(\phi = 0\). Soft blend removes that
	/// cliff (water ownership stays hard at \(\phi = 0\)).
	pub fn carve_candidate(&self, elevation: f32, p: Vec2) -> f32 {
		self.shore_terrain_candidate(elevation, p)
	}

	fn river_bar(&self, p: Vec2, inset: f32) -> Option<crate::primitive::channel::RiverBar> {
		let HydroFootprint::Reach(segment) = &self.primitive.footprint else {
			return None;
		};
		self.river_section.as_ref()?.bar(segment, p, inset)
	}

	fn bank_fill_weight(&self, p: Vec2, inset: f32) -> f32 {
		match (&self.river_section, &self.primitive.footprint, &self.backfill) {
			(Some(section), HydroFootprint::Reach(segment), Some(HydroBackfill::ExposedRim(_))) => {
				section.fill_weight(segment, p, inset)
			}
			_ => 0.0,
		}
	}

	/// Soft carve↔rim height for \(\phi \in [-\mu, +\mu]\); outside that, bed or bank.
	fn shore_terrain_candidate(&self, elevation: f32, p: Vec2) -> f32 {
		let phi = self.phi(p);
		let mu = self.shore_blend_half();
		let bed = self.carve_bed_toward_w(p);
		let bank = self.rim_candidate(elevation, p);
		if mu <= 1e-6 {
			return if phi <= 0.0 { bed } else { bank };
		}
		// t = 0 at φ = -μ, t = 1 at φ = +μ.
		let t = if self.params.rim.minimum_containment {
			// Meet preserved incoming cliffs continuously at phi=0. The shelf
			// policy still uses the symmetric transition across the shoreline.
			Smoothstep01::eval((phi + mu) / mu)
		} else {
			Smoothstep01::eval((phi + mu) / (2.0 * mu))
		};
		let mut candidate = bed * (1.0 - t) + bank * t;
		// Deposit before taking the wet union's minimum so a neighboring
		// segment's bar cannot bridge a deeper through-channel.
		let fill = self.bank_fill_weight(p, -phi);
		if fill > 0.0 {
			if let (
				Some(HydroBackfill::ExposedRim(rim)),
				HydroFootprint::Reach(segment),
				Some(section),
			) = (&self.backfill, &self.primitive.footprint, &self.river_section)
			{
				let depth = (self.surface_level(p) - bed).max(0.0);
				let lift = rim.channel_fill(
					p,
					segment.half_width,
					depth,
					fill,
					section.bank_detail(segment, p),
				);
				candidate += lift.min((bank - candidate).max(0.0));
			}
		}
		if let Some(bar) = self.river_bar(p, -phi) {
			candidate = bar.deposit(candidate, bank, self.surface_level(p));
		}
		if self.params.rim.minimum_containment && phi >= 0.0 {
			candidate.max(elevation)
		} else {
			candidate
		}
	}

	/// Grade from bank at the (noisy) rim edge toward identity at the apron outer.
	///
	/// Uses occupancy \(\phi\) and [`Self::rim_outer`] so the grade tracks both
	/// noisy radii (shore + ring→apron).
	pub fn apron_candidate(&self, elevation: f32, p: Vec2) -> f32 {
		let d = self.phi(p);
		let rim_edge = self.rim_outer(p);
		let apron_w = self.params.apron.width.max(1e-3);
		// Smoothstep grade: 0 at rim/apron seam (full bank), 1 at outer (terrain).
		let u = ((d - rim_edge) / apron_w).clamp(0.0, 1.0);
		let fade = u * u * (3.0 - 2.0 * u);
		let bank = self.params.bank_target(self.surface_level(p), p);
		// This is also raise-only on islands. An existing rock face
		// already supplies the bank and needs no graded shelf.
		(elevation * fade + bank * (1.0 - fade)).max(elevation)
	}

	#[inline]
	fn rim_apron_blend_half(&self) -> f32 {
		self.params.rim_apron_blend_half()
	}

	/// Soft rim↔apron height across \(\phi \in [r_{\mathrm{rim}}(p)-\nu, r_{\mathrm{rim}}(p)+\nu]\).
	fn rim_apron_terrain_candidate(&self, elevation: f32, p: Vec2) -> f32 {
		let d = self.phi(p);
		let rim_edge = self.rim_outer(p);
		let nu = self.rim_apron_blend_half();
		let rim_h = self.rim_candidate(elevation, p);
		let apron_h = self.apron_candidate(elevation, p);
		if nu <= 1e-6 {
			return if d < rim_edge { rim_h } else { apron_h };
		}
		// t = 0 at φ = rim_edge - ν, t = 1 at φ = rim_edge + ν.
		let t = Smoothstep01::eval((d - (rim_edge - nu)) / (2.0 * nu));
		rim_h * (1.0 - t) + apron_h * t
	}

	/// Carve → rim → apron blend **without** per-node backfill.
	///
	/// Soft shore: wet nodes (\(\phi \le 0\)) use [`Self::shore_terrain_candidate`]
	/// so height lifts toward the bank as \(\phi \to 0^-\). Samples with
	/// \(0 < \phi \le \mu\) (rim-side blend) apply only when no wet carve owns
	/// the column — keeps soft-min membership stable (extra rim-side terms were
	/// dipping beds via polynomial soft-min).
	///
	/// Soft rim↔apron: pure rim stays soft-max banks; a band around
	/// \(r_{\mathrm{rim}}(p)\) uses [`Self::rim_apron_terrain_candidate`] when no
	/// pure-rim node owns the column.
	///
	/// WaterFill / bare-bed callers use this; terrain uses [`Self::elevation_blend`].
	pub fn elevation_blend_without_backfill(nodes: &[&Self], elevation: f32, p: Vec2) -> f32 {
		let base = Self::elevation_blend_without_river_banks(nodes, elevation, p);
		if nodes.iter().all(|node| node.river_section.is_none()) {
			return base;
		}
		// Apply dry-bank morphology after stage selection: a neighboring identity
		// apron must not erase a cut shelf when ownership changes at a rim seam.
		// Min/max deltas are continuous and do not stack overlapping segments.
		let mut lower = 0.0_f32;
		let mut raise = 0.0_f32;
		let mut water = f32::NEG_INFINITY;
		let wet_gate = nodes
			.iter()
			.map(|n| {
				Smoothstep01::eval(
					(n.phi(p) + n.shore_blend_half().max(1.0)) / n.shore_blend_half().max(1.0),
				)
			})
			.fold(1.0_f32, f32::min);
		for node in nodes {
			let (Some(section), HydroFootprint::Reach(segment)) =
				(&node.river_section, &node.primitive.footprint)
			else {
				continue;
			};
			let d = node.phi(p);
			let fade = 1.0
				- Smoothstep01::eval((d - node.rim_outer(p)) / node.params.apron.width.max(0.001));
			let weight = fade * wet_gate * node.support_weight(p);
			if weight <= 0.0 {
				continue;
			}
			let surface = node.surface_level(p);
			let bank = base.max(surface + 0.75);
			let mut shaped = section.bank_height(segment, surface, bank, p);
			if shaped < bank && node.params.rim.minimum_containment {
				// A depositional shelf can trim a high toe, never the
				// required rim. Do not add height outside the rim here.
				shaped = shaped.max(node.params.bank_target(surface, p).min(bank));
			}
			let delta = (shaped - bank) * weight;
			if delta != 0.0 {
				water = water.max(surface);
				lower = lower.min(delta);
				raise = raise.max(delta);
			}
		}
		// Never lower a dry bank through its containment floor. This clamp only
		// limits an active cut, preserving identity where its support fades out.
		base + lower.max((water + 0.5 - base).min(0.0)) + raise
	}

	fn elevation_blend_without_river_banks(nodes: &[&Self], elevation: f32, p: Vec2) -> f32 {
		let softness = Self::legacy_blend_weight(nodes, p);
		let lower = |values: &[f32]| {
			let hard = values.iter().copied().fold(f32::INFINITY, f32::min);
			hard + softness * (smoothmin_fold(values, SURFACE_SMOOTHMIN_K) - hard)
		};
		let higher = |values: &[f32]| {
			let hard = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
			hard + softness * (smoothmax_fold(values, SURFACE_SMOOTHMIN_K) - hard)
		};
		let mut carves: Vec<&Self> = Vec::new();
		let mut soft_shores: Vec<&Self> = Vec::new();
		let mut rims: Vec<&Self> = Vec::new();
		let mut soft_rim_aprons: Vec<&Self> = Vec::new();
		let mut aprons: Vec<&Self> = Vec::new();

		for node in nodes {
			match node.terrain_blend_classification(p) {
				Some(TerrainBlendStage::Carve) => carves.push(node),
				Some(TerrainBlendStage::SoftShore) => soft_shores.push(node),
				Some(TerrainBlendStage::Rim) => rims.push(node),
				Some(TerrainBlendStage::SoftRimApron) => soft_rim_aprons.push(node),
				Some(TerrainBlendStage::Apron) => aprons.push(node),
				None => {}
			}
		}

		if !carves.is_empty() {
			let vals: Vec<f32> = carves
				.iter()
				.map(|n| n.within_support(elevation, n.shore_terrain_candidate(elevation, p), p))
				.collect();
			return lower(&vals);
		}
		if !soft_shores.is_empty() {
			let vals: Vec<f32> = soft_shores
				.iter()
				.map(|n| n.within_support(elevation, n.shore_terrain_candidate(elevation, p), p))
				.collect();
			return lower(&vals);
		}
		if !rims.is_empty() {
			let mut surfaces = Vec::with_capacity(rims.len());
			let mut raised = Vec::with_capacity(rims.len());
			for n in &rims {
				surfaces.push(n.surface_level(p));
				raised.push(n.within_support(elevation, n.rim_candidate(elevation, p), p));
			}
			let water = lower(&surfaces);
			return higher(&raised).max(water);
		}
		if !soft_rim_aprons.is_empty() {
			let vals: Vec<f32> = soft_rim_aprons
				.iter()
				.map(|n| {
					n.within_support(elevation, n.rim_apron_terrain_candidate(elevation, p), p)
				})
				.collect();
			return higher(&vals);
		}
		if !aprons.is_empty() {
			let vals: Vec<f32> = aprons
				.iter()
				.map(|n| n.within_support(elevation, n.apron_candidate(elevation, p), p))
				.collect();
			return higher(&vals);
		}
		elevation
	}

	/// Terrain elevation: [`Self::elevation_blend_without_backfill`], then soft-max
	/// with each intersecting node's backfill-raised height.
	///
	/// Soft-max (not a sum) so overlapping stream-graph segments do not stack
	/// rim grit into runaway pillars — same spirit as rim bank soft-max.
	pub fn elevation_blend(nodes: &[&Self], elevation: f32, p: Vec2) -> f32 {
		// Resolve the parent bed and its residual islands first. Otherwise
		// the lake's restoration pass fills child channels back in, and the
		// parent's deep carve wins over every child bank.
		if nodes.iter().any(|n| n.receiving_body.is_some()) {
			let (children, parents): (Vec<_>, Vec<_>) =
				nodes.iter().copied().partition(|n| n.receiving_body.is_some());
			let ground = Self::blend_bed(&parents, elevation, p);
			let child = Self::blend_bed(&children, ground, p);
			// Preserve the receiving bed at a submerged mouth. Elsewhere
			// the child can also raise a bank through fine terrain detail.
			let Some(sea) = Self::blend_surface_elevation(&parents, p) else { return child };
			// Fine detail can open a cove under a surveyed upland. Keep
			// the bank supported there, tapering the fill to zero as the
			// channel reaches sea level or leaves its local apron.
			const COAST_FADE_M: f32 = 12.0;
			const MOUTH_HEAD_M: f32 = 3.0;
			let mut exposed = Smoothstep01::eval((ground - sea) / COAST_FADE_M);
			for node in children {
				let head = Smoothstep01::eval((node.surface_level(p) - sea) / MOUTH_HEAD_M);
				let distance = (node.phi(p) - node.rim_outer(p)).max(0.0);
				let apron = 1.0 - Smoothstep01::eval(distance / node.params.apron.width.max(1e-3));
				exposed = exposed.max(head * apron);
			}
			return child.min(ground) + (child - ground).max(0.0) * exposed;
		}
		Self::blend_bed(nodes, elevation, p)
	}

	fn blend_bed(nodes: &[&Self], elevation: f32, p: Vec2) -> f32 {
		let h0 = Self::elevation_blend_without_backfill(nodes, elevation, p);
		let mut raised = Vec::with_capacity(nodes.len() + 1);
		raised.push(h0);
		for node in nodes {
			if let Some(bf) = &node.backfill {
				let weight = node.support_weight(p)
					* match bf {
						HydroBackfill::ExposedRim(rim) => {
							let band = rim.band.clamp(1e-3, EXPOSED_SHORE_MAX_BAND);
							// No contribution beyond this node's own recipe support.
							if node.phi(p).abs() >= band {
								0.0
							} else {
								let d = Self::exposed_shore_distance(nodes, node, p, band);
								1.0 - Smoothstep01::eval(d / band)
							}
						}
						_ => bf.weight(node, p),
					};
				if weight > 0.0 {
					raised.push(h0 + weight * bf.delta(node, p));
				}
			}
			if let Some(residual) = &node.residual {
				// Restoration belongs only to the carved node and fades to zero
				// at its shore, so omission outside support is exactly identity.
				let wet = Smoothstep01::eval(-node.phi(p) / node.shore_blend_half().max(1.0));
				let weight = residual.weight(p) * wet * node.support_weight(p);
				if weight > 0.0 {
					// The visible shoreline can be far inside the hydraulic
					// union. Apply the same deposit once at restored water level,
					// independent of which bowl owns the deepest bed.
					let restored = match &node.backfill {
						Some(HydroBackfill::ExposedRim(rim)) => {
							elevation + rim.waterline_delta(elevation - node.surface_level(p), p)
						}
						_ => elevation,
					};
					raised.push(h0 + weight * (restored - h0).max(0.0));
				}
			}
		}
		// Opt-in union recipes use a true maximum: polynomial smoothmax can
		// introduce a finite extra raise when a vanishing recipe enters support.
		let hard = raised.iter().copied().fold(h0, f32::max);
		let mut h = hard
			+ Self::legacy_blend_weight(nodes, p)
				* (smoothmax_fold(&raised, SURFACE_SMOOTHMIN_K) - hard);
		if let Some(surface) = Self::blend_surface_elevation(nodes, p) {
			let unprotected = h;
			for node in nodes {
				if node.reserved_clearance > 0.0 && node.phi(p) < 0.0 {
					let core_width = match &node.primitive.footprint {
						HydroFootprint::Reach(_) => node.reach_half_width(p),
						HydroFootprint::Ellipse(ellipse) => ellipse.radii.min_element(),
					}
					.max(1e-3);
					let taper = node.shore_blend_half().max(2.0).min(core_width * 0.5).max(1e-3);
					let taper = if node.river_section.is_some() {
						crate::primitive::channel::RiverSection::clearance_taper(core_width, taper)
					} else {
						taper
					};
					let inset = -node.phi(p);
					let mut weight =
						Smoothstep01::eval(inset / taper) * (1.0 - node.bank_fill_weight(p, inset));
					if let Some(bar) = node.river_bar(p, inset) {
						weight *= bar.clearance_weight();
					}
					// The passage survives overlapping deposits and optional
					// bars. Never lower the bed outside the existing wet union.
					if let (Some(section), HydroFootprint::Reach(segment)) =
						(&node.river_section, &node.primitive.footprint)
					{
						if section.has_bank_fill() {
							weight = weight.max(section.passage_weight(segment, p));
						}
					}
					let cap = surface - node.reserved_clearance * weight;
					// Weight the correction itself, avoiding a cut at phi=0.
					h = h.min(unprotected - (unprotected - cap).max(0.0) * weight);
				}
			}
		}
		h
	}

	/// Preserve legacy polynomial terrain smoothing inside ordinary pockets.
	/// Fade its overshoot at compact owner boundaries, otherwise a tiny recipe
	/// entering support can cause a k/4 step. Connected policies use exact bounds.
	fn legacy_blend_weight(nodes: &[&Self], p: Vec2) -> f32 {
		let mut weight: f32 = 1.0;
		for node in nodes {
			let active = node.terrain_blend_classification(p).is_some()
				|| node.backfill.as_ref().is_some_and(|b| b.weight(node, p) > 0.0);
			if !active || node.support_weight(p) <= 0.0 {
				continue;
			}
			if node.body_key.is_some() {
				return 0.0;
			}
			weight = weight.min(node.support_weight(p));
		}
		weight
	}

	/// Bounded directional distance to an exposed hydraulic union boundary.
	/// Unlike min(phi), this tests actual exits from all connected footprints;
	/// buried bowl rims cannot contribute. The angular discretization may
	/// conservatively suppress very narrow shore detail, never invent a sill.
	fn exposed_shore_distance(nodes: &[&Self], owner: &Self, p: Vec2, band: f32) -> f32 {
		// If one unwarped footprint contains the search disc, the union has
		// no exposed boundary there. This skips submerged overlapping rims.
		for node in nodes {
			if node.body_key != owner.body_key
				|| node.params.boundary_noise.is_some()
				|| node.support_bounds.is_some()
			{
				continue;
			}
			let clearance = match &node.primitive.footprint {
				HydroFootprint::Reach(segment) => {
					// A variable-width field is not an exact SDF. The capsule at
					// its minimum permitted width supplies a safe interior bound.
					-segment.sdf(p)
						- if node.river_section.is_some() {
							segment.half_width
								* crate::primitive::channel::RiverSection::MAX_CONTRACTION
						} else {
							0.0
						}
				}
				HydroFootprint::Ellipse(ellipse) => {
					(1.0 - ellipse.radial_norm(p)) * ellipse.radii.min_element().max(1e-3)
				}
			};
			if clearance >= band {
				return band;
			}
		}

		let inside =
			|q: Vec2| nodes.iter().any(|n| n.body_key == owner.body_key && n.phi(q) <= 0.0);
		let initial = inside(p);
		let mut nearest = band;
		for ray in 0..24 {
			let angle = ray as f32 * std::f32::consts::TAU / 24.0;
			let direction = Vec2::new(angle.cos(), angle.sin());
			let mut lo = 0.0;
			for step in 1..=8 {
				let hi = band * step as f32 / 8.0;
				if hi > nearest {
					break;
				}
				if inside(p + direction * hi) != initial {
					let mut hi = hi;
					for _ in 0..8 {
						let mid = (lo + hi) * 0.5;
						if inside(p + direction * mid) == initial {
							lo = mid;
						} else {
							hi = mid;
						}
					}
					nearest = nearest.min(hi);
					break;
				}
				lo = hi;
			}
		}
		nearest
	}

	/// Alias for [`Self::elevation_blend`] (historical name).
	#[inline]
	pub fn blend_terrain_elevation(nodes: &[&Self], elevation: f32, p: Vec2) -> f32 {
		Self::elevation_blend(nodes, elevation, p)
	}

	/// Contributors to the resting surface. Weights vanish continuously as a
	/// footprint enters the union. Unrelated explicit bodies remain separate.
	pub fn surface_contributors<'a>(nodes: &[&'a Self], p: Vec2) -> Vec<SurfaceContributor<'a>> {
		let mut groups: std::collections::BTreeMap<Option<u64>, Vec<SurfaceContributor<'a>>> =
			std::collections::BTreeMap::new();
		for &node in nodes {
			let phi = node.phi(p);
			if phi > 0.0 || node.support_weight(p) == 0.0 || !node.surface_level(p).is_finite() {
				continue;
			}
			let scale = match &node.primitive.footprint {
				HydroFootprint::Reach(_) => node.reach_half_width(p),
				HydroFootprint::Ellipse(e) => e.radii.min_element(),
			}
			.max(1e-3);
			let weight = Smoothstep01::eval(-phi / scale);
			groups
				.entry(node.body_key)
				.or_default()
				.push(SurfaceContributor { node, weight });
		}
		// A higher child stream is visible even inside a submerged parent
		// footprint. Unrelated crossings retain the lowest-level policy.
		if groups.len() > 1 {
			let parents: Vec<_> =
				groups.values().flatten().filter_map(|c| c.node.receiving_body).collect();
			for key in parents {
				groups.remove(&Some(key));
			}
		}
		let mut selected = Vec::new();
		let mut selected_level = f32::INFINITY;
		for (key, mut group) in groups {
			if key.is_some() {
				Self::restrict_network_contributors(&mut group, p);
			}
			// Unconnected pocket authors historically choose the lowest local
			// hydraulic level, matching their deepest carve. Do not mix an
			// unrelated crossing valley into that column. Replace only the old
			// polynomial's artificial depression with an exact minimum.
			if key.is_none() {
				let lowest =
					group.iter().map(|c| c.node.surface_level(p)).fold(f32::INFINITY, f32::min);
				group.retain(|c| c.node.surface_level(p) == lowest);
			}
			// Stable arithmetic independent of discovery order. Equal samples
			// have equal products, so ties need no pointer-dependent ordering.
			group.sort_by(|a, b| {
				a.node
					.surface_level(p)
					.total_cmp(&b.node.surface_level(p))
					.then_with(|| a.weight.total_cmp(&b.weight))
					.then_with(|| a.node.sample_point().x.total_cmp(&b.node.sample_point().x))
					.then_with(|| a.node.sample_point().y.total_cmp(&b.node.sample_point().y))
					.then_with(|| a.node.reach_grade().total_cmp(&b.node.reach_grade()))
					.then_with(|| a.node.contributing_area.total_cmp(&b.node.contributing_area))
					.then_with(|| {
						a.node
							.downstream_unit()
							.unwrap_or(Vec2::ZERO)
							.x
							.total_cmp(&b.node.downstream_unit().unwrap_or(Vec2::ZERO).x)
					})
					.then_with(|| {
						a.node
							.downstream_unit()
							.unwrap_or(Vec2::ZERO)
							.y
							.total_cmp(&b.node.downstream_unit().unwrap_or(Vec2::ZERO).y)
					})
			});
			let sum: f64 = group.iter().map(|c| c.weight as f64).sum();
			if sum > 0.0 {
				for c in &mut group {
					c.weight = (c.weight as f64 / sum) as f32;
				}
			} else {
				// Exactly on all shores: retain the lowest actual level.
				group.truncate(1);
				if let Some(c) = group.first_mut() {
					c.weight = 1.0;
				}
			}
			let level = Self::contributor_level(&group, p);
			if level < selected_level {
				selected_level = level;
				selected = group;
			}
		}
		selected
	}

	fn contributor_level(contributors: &[SurfaceContributor<'_>], p: Vec2) -> f32 {
		let Some(first) = contributors.first() else { return f32::INFINITY };
		let anchor = first.node.surface_level(p);
		// Difference form preserves a common lake level bit-for-bit, regardless
		// of the number of contributors or normalization rounding.
		let delta: f64 = contributors
			.iter()
			.map(|c| (c.node.surface_level(p) - anchor) as f64 * c.weight as f64)
			.sum();
		let max = contributors.iter().map(|c| c.node.surface_level(p)).fold(anchor, f32::max);
		(anchor + delta as f32).clamp(anchor, max)
	}

	/// Range-preserving free surface, separate from terrain soft minima.
	pub fn blend_surface_elevation(nodes: &[&Self], p: Vec2) -> Option<f32> {
		let contributors = Self::surface_contributors(nodes, p);
		if contributors.is_empty() {
			None
		} else {
			Some(Self::contributor_level(&contributors, p))
		}
	}
}

/// The exact normalized contributors used by the resting surface blend.
#[derive(Debug, Clone, Copy)]
pub struct SurfaceContributor<'a> {
	pub node: &'a HydroNode,
	pub weight: f32,
}

/// Build reach-segment nodes from a graded polyline (one node per segment).
///
/// When `backfill` is `Some`, each segment node clones that recipe.
pub fn nodes_from_polyline(
	path: &[Vec2],
	levels: &[f32],
	half_width: f32,
	center_depth: f32,
	params: &HydroParams,
	max_correction_extent: f32,
	backfill: Option<&HydroBackfill>,
) -> Vec<HydroNode> {
	use crate::primitive::hydro::{HydroElevation, HydroFootprint, ReachProfile, ReachSegment};
	let n = path.len().min(levels.len());
	if n < 2 {
		return Vec::new();
	}
	let hw = half_width.max(1e-3);
	let depth = center_depth.max(0.25);
	let extent = max_correction_extent.max(params.correction_pad()).max(0.0);
	let mut out = Vec::with_capacity(n - 1);
	for i in 0..n - 1 {
		let a = path[i];
		let b = path[i + 1];
		if a.distance(b) <= 1e-4 {
			continue;
		}
		let mut node = HydroNode::new(
			HydroPrimitive {
				footprint: HydroFootprint::Reach(ReachSegment { a, b, half_width: hw }),
				elevation: HydroElevation::Reach(ReachProfile {
					surface_a: levels[i],
					surface_b: levels[i + 1],
					center_depth: depth,
				}),
				influence_pad: extent,
			},
			params.clone(),
			extent,
		);
		if let Some(bf) = backfill {
			node.backfill = Some(bf.clone());
		}
		out.push(node);
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::primitive::hydro::{HydroElevation, HydroFootprint, ReachProfile, ReachSegment};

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
	fn a_cliff_satisfies_the_rim_on_both_mainland_and_island() {
		let mut node = reach_node(8.0);
		node.params.rim.minimum_containment = true;
		for parent in [None, Some(1)] {
			node.receiving_body = parent;
			for y in [8.0, 9.0, 12.0, 15.0, 19.0] {
				let p = Vec2::new(20.0, y);
				assert_eq!(HydroNode::elevation_blend(&[&node], 90.0, p), 90.0);
			}
			let rim = Vec2::new(20.0, 9.0);
			assert!(
				HydroNode::elevation_blend(&[&node], 18.0, rim)
					>= node.params.bank_target(30.0, rim)
			);
		}
	}

	#[test]
	fn island_water_replaces_only_the_receiving_body() {
		let mut stream = reach_node(8.0).with_body_key(2);
		stream.receiving_body = Some(1);
		let mut lake = reach_node(40.0).with_body_key(1);
		lake.primitive.elevation = HydroElevation::Reach(ReachProfile {
			surface_a: 10.0,
			surface_b: 10.0,
			center_depth: 4.0,
		});
		let independent = lake.clone().with_body_key(3);
		let p = Vec2::X * 20.0;
		for nodes in [[&stream, &lake], [&lake, &stream]] {
			assert_eq!(HydroNode::blend_surface_elevation(&nodes, p), Some(30.0));
			assert_eq!(HydroNode::blend_surface_elevation(&nodes, p + Vec2::Y * 20.0), Some(10.0));
			let bank = p + Vec2::Y * 10.0;
			assert!(HydroNode::elevation_blend(&nodes, 0.0, bank) >= 30.0);
			let mut mouth = stream.clone();
			mouth.primitive.elevation = lake.primitive.elevation.clone();
			let submerged = HydroNode::elevation_blend(&[&lake], 0.0, p);
			assert!(HydroNode::elevation_blend(&[&mouth, &lake], 0.0, p) <= submerged);
		}
		assert_eq!(
			HydroNode::blend_surface_elevation(&[&lake, &stream, &independent], p),
			Some(10.0)
		);
	}

	#[test]
	fn inbounds_requires_correction_aabb_inside_cell() -> anyhow::Result<()> {
		let node = reach_node(8.0);
		let tight = Bounds2::from_xz(0.0, -10.0, 40.0, 10.0);
		anyhow::ensure!(!node.inbounds(tight), "pad should spill past tight cell");
		let roomy = Bounds2::from_xz(-80.0, -80.0, 120.0, 80.0);
		anyhow::ensure!(node.inbounds(roomy), "roomy cell should contain index AABB");
		Ok(())
	}

	#[test]
	fn classifies_carve_rim_apron_bands() -> anyhow::Result<()> {
		let node = reach_node(8.0);
		assert_eq!(node.point_classification(Vec2::new(20.0, 0.0)), Some(CorrectionStage::Carve));
		assert_eq!(node.point_classification(Vec2::new(20.0, 10.0)), Some(CorrectionStage::Rim));
		assert_eq!(node.point_classification(Vec2::new(20.0, 14.0)), Some(CorrectionStage::Apron));
		assert_eq!(node.point_classification(Vec2::new(20.0, 30.0)), None);
		Ok(())
	}

	#[test]
	fn rim_boundary_noise_shifts_ring_to_apron_seam() -> anyhow::Result<()> {
		let mut node = reach_node(8.0);
		// Constant +2 wu on rim outer (sample_boundary returns raw when not expand_only).
		node.params.rim_boundary_noise = Some(terrain_stamps::RegionNoise::from_seed(0, 0.0, 2.0));
		// Force a constant sample by using amp with zero frequency — still spatial.
		// Instead assert via rim_outer offset when noise amp is large and we pick a
		// point where classification must move with rim_edge.
		let p = Vec2::new(20.0, 12.5); // φ ≈ 4.5; nominal rim_w=4 → apron; +noise may pull back to rim
		let edge = node.rim_outer(p);
		anyhow::ensure!(
			(edge - 4.0).abs() > 1e-3 || node.params.rim_boundary_noise_amp() > 0.0,
			"rim boundary noise should be attached"
		);
		anyhow::ensure!(edge >= 0.0, "rim_outer non-negative");
		// Classification must agree with noisy edge, not nominal rim.width alone.
		let d = node.phi(p);
		let expected = if d <= 0.0 {
			Some(CorrectionStage::Carve)
		} else if d < edge {
			Some(CorrectionStage::Rim)
		} else if d < edge + node.params.apron.width {
			Some(CorrectionStage::Apron)
		} else {
			None
		};
		assert_eq!(node.point_classification(p), expected);
		Ok(())
	}

	#[test]
	fn elevation_blend_composes_backfill_over_bare() -> anyhow::Result<()> {
		use crate::primitive::backfill::{HydroBackfill, RimBackfill};
		let mut node = reach_node(8.0);
		node.backfill = Some(HydroBackfill::Rim(RimBackfill {
			noise: terrain_stamps::RegionNoise::from_seed(9, 0.06, 3.0),
			band: 6.0,
			add_only: true,
		}));
		let p = Vec2::new(20.0, 8.0);
		let bare = HydroNode::elevation_blend_without_backfill(&[&node], 40.0, p);
		let full = HydroNode::elevation_blend(&[&node], 40.0, p);
		anyhow::ensure!(
			(full - bare).abs() > 1e-3 || node.backfill.as_ref().unwrap().weight(&node, p) < 0.05,
			"with-backfill should differ when rim weight is active: bare={bare} full={full}"
		);
		let far = Vec2::new(20.0, 40.0);
		let bare_f = HydroNode::elevation_blend_without_backfill(&[&node], 40.0, far);
		let full_f = HydroNode::elevation_blend(&[&node], 40.0, far);
		anyhow::ensure!((bare_f - full_f).abs() < 1e-3, "far field should match bare and full");
		Ok(())
	}

	#[test]
	fn elevation_blend_soft_maxes_overlapping_backfills() -> anyhow::Result<()> {
		use crate::primitive::backfill::{HydroBackfill, RimBackfill};
		let bf = HydroBackfill::Rim(RimBackfill {
			noise: terrain_stamps::RegionNoise::from_seed(11, 0.05, 4.0),
			band: 8.0,
			add_only: true,
		});
		let mut a = reach_node(8.0);
		a.backfill = Some(bf.clone());
		let mut b = a.clone();
		b.backfill = Some(bf);
		let p = Vec2::new(20.0, 8.0);
		let h0 = HydroNode::elevation_blend_without_backfill(&[&a, &b], 40.0, p);
		let one = HydroNode::elevation_blend(&[&a], 40.0, p);
		let two = HydroNode::elevation_blend(&[&a, &b], 40.0, p);
		let w = a.backfill.as_ref().unwrap().weight(&a, p);
		anyhow::ensure!(w > 0.2, "rim weight should be active at shore, got {w}");
		// Soft-max of identical candidates ≈ one raise, not 2× the delta.
		let delta_one = one - h0;
		let delta_two = two - h0;
		anyhow::ensure!(
			delta_two < delta_one * 1.35,
			"overlapping identical backfills must not stack: Δ1={delta_one} Δ2={delta_two}"
		);
		Ok(())
	}

	#[test]
	fn soft_shore_meets_bank_across_phi_zero() -> anyhow::Result<()> {
		let mut node = reach_node(8.0);
		node.params.shore_blend = 4.0;
		node.params.rim.lift = 2.0;
		node.params.rim_height = terrain_stamps::RegionNoise::from_seed(0, 0.02, 0.0);
		// Lateral transect across the wet edge (half_width = 8).
		let y_in = 8.0 - 2.0;
		let y_out = 8.0 + 2.0;
		let p_in = Vec2::new(20.0, y_in);
		let p_shore = Vec2::new(20.0, 8.0);
		let p_out = Vec2::new(20.0, y_out);
		let h_in = HydroNode::blend_terrain_elevation(&[&node], 40.0, p_in);
		let h_shore = HydroNode::blend_terrain_elevation(&[&node], 40.0, p_shore);
		let h_out = HydroNode::blend_terrain_elevation(&[&node], 40.0, p_out);
		let bank = node.params.bank_target(node.surface_level(p_shore), p_shore);
		// No cliff: shore samples stay near the bank, and the step across φ=0 is small.
		assert!(
			(h_shore - bank).abs() < 1.25,
			"shore height {h_shore} should approach bank {bank}"
		);
		assert!(
			(h_out - h_in).abs() < 2.5,
			"soft shore should limit jump across edge: in={h_in} out={h_out}"
		);
		Ok(())
	}

	#[test]
	fn soft_rim_apron_limits_jump_at_berm_outer() -> anyhow::Result<()> {
		let mut node = reach_node(8.0);
		node.params.rim.width = 4.0;
		node.params.apron.width = 8.0;
		node.params.rim_apron_blend = 2.0;
		node.params.rim.lift = 2.0;
		node.params.rim_height = terrain_stamps::RegionNoise::from_seed(0, 0.02, 0.0);
		// half_width=8 → φ≈0 at y=8; rim outer at y≈12.
		let rim_outer = 8.0 + 4.0;
		let p_in = Vec2::new(20.0, rim_outer - 1.5);
		let p_out = Vec2::new(20.0, rim_outer + 1.5);
		let h_in = HydroNode::blend_terrain_elevation(&[&node], 28.0, p_in);
		let h_out = HydroNode::blend_terrain_elevation(&[&node], 28.0, p_out);
		assert!(
			(h_out - h_in).abs() < 1.5,
			"soft rim↔apron should limit jump at berm outer: in={h_in} out={h_out}"
		);
		Ok(())
	}

	#[test]
	fn blend_prefers_carve_over_rim() -> anyhow::Result<()> {
		let deep = reach_node(8.0);
		let mut shallow_params = HydroParams::default();
		shallow_params.rim.width = 4.0;
		shallow_params.apron.width = 8.0;
		let offset = HydroNode::new(
			HydroPrimitive {
				footprint: HydroFootprint::Reach(ReachSegment {
					a: Vec2::new(0.0, 6.0),
					b: Vec2::new(40.0, 6.0),
					half_width: 4.0,
				}),
				elevation: HydroElevation::Reach(ReachProfile {
					surface_a: 30.0,
					surface_b: 30.0,
					center_depth: 1.0,
				}),
				influence_pad: 12.0,
			},
			shallow_params,
			12.0,
		);
		// Inside deep channel; offset node may classify rim/apron nearby.
		let p = Vec2::new(20.0, 0.0);
		assert_eq!(deep.point_classification(p), Some(CorrectionStage::Carve));
		let h = HydroNode::blend_terrain_elevation(&[&deep, &offset], 40.0, p);
		assert!(h < 30.0 - 1.0, "carve should win: {h}");
		Ok(())
	}
}
