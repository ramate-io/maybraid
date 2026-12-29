//! Opt-in river cross-sections within the existing hydraulic capsule.

use bevy_math::{FloatExt, Vec2};
use procedural_common::Smoothstep01;

use crate::primitive::hydro::{transverse_bowl, ReachSegment};
use crate::primitive::{hydro::HydroFootprint, node::HydroNode};

/// Internal vertices cannot collide with graph junction identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RiverJunction {
	Graph(u64),
	Interior { reach: u64, vertex: usize },
}

#[derive(Debug, Clone, Copy)]
pub struct RiverTopology {
	pub reach: u64,
	pub endpoints: [RiverJunction; 2],
}

/// Immutable reach-local morphology. Every longitudinal quantity uses the full
/// authored path, so segmentation does not reset curvature or pool/riffle phase.
#[derive(Debug, Clone)]
pub struct RiverSection {
	station: Vec2,
	length: f32,
	bend: Vec2,
	junction: Vec2,
	discharge: f32,
	phase: f32,
	sediment: f32,
	bank_fill: f32,
	bank_inset: f32,
}

/// Cross-section of a deposited bank. The dry crest sits inside the
/// original rim. Large rivers can build farther across their flood channel,
/// while the thalweg always retains at least a quarter of its local radius.
pub(crate) struct RiverBar {
	strength: f32,
	span: f32,
	inset: f32,
	grade: f32,
	exposed: f32,
	chute: f32,
}

impl RiverBar {
	const CLEARANCE_START: f32 = 0.6;
	const TOE_START: f32 = 0.75;

	pub fn deposit(&self, bed: f32, bank: f32, surface: f32) -> f32 {
		// Cap the actual surface by the existing bank, rather than clipping
		// the entire wedge to its height at the rim.
		let target = (surface + (self.span * self.exposed - self.inset) * self.grade).min(bank);
		let target = target - self.chute;
		let toe = Smoothstep01::eval((1.0 - self.inset / self.span) / (1.0 - Self::TOE_START));
		bed + self.strength * toe * (target - bed).max(0.0)
	}

	pub fn clearance_weight(&self) -> f32 {
		let core = Smoothstep01::eval(
			(self.inset / self.span - Self::CLEARANCE_START) / (1.0 - Self::CLEARANCE_START),
		);
		1.0 - self.strength * (1.0 - core)
	}
}

impl HydroNode {
	pub fn apply_river_topology(nodes: &mut [Self], reach: u64, from: u64, to: u64) {
		Self::apply_river_topology_between(
			nodes,
			reach,
			RiverJunction::Graph(from),
			RiverJunction::Graph(to),
		);
	}

	pub fn apply_river_topology_between(
		nodes: &mut [Self],
		reach: u64,
		from: RiverJunction,
		to: RiverJunction,
	) {
		let count = nodes.len();
		for (i, node) in nodes.iter_mut().enumerate() {
			if matches!(node.primitive.footprint, HydroFootprint::Reach(_)) {
				node.river_topology = Some(RiverTopology {
					reach,
					endpoints: [
						if i == 0 { from } else { RiverJunction::Interior { reach, vertex: i } },
						if i + 1 == count {
							to
						} else {
							RiverJunction::Interior { reach, vertex: i + 1 }
						},
					],
				});
			}
		}
	}

	fn centerline_distance_squared(&self, p: Vec2) -> f32 {
		let HydroFootprint::Reach(segment) = &self.primitive.footprint else {
			return f32::INFINITY;
		};
		let t = segment.frame(p).0;
		p.distance_squared(segment.a.lerp(segment.b, t))
	}

	fn joins_at(&self, other: &Self, p: Vec2) -> bool {
		let (Some(a), Some(b)) = (self.river_topology, other.river_topology) else {
			return false;
		};
		let (HydroFootprint::Reach(sa), HydroFootprint::Reach(sb)) =
			(&self.primitive.footprint, &other.primitive.footprint)
		else {
			return false;
		};
		let pa = [sa.a, sa.b];
		let pb = [sb.a, sb.b];
		for i in 0..2 {
			for j in 0..2 {
				if a.endpoints[i] != b.endpoints[j]
					|| pa[i].distance_squared(pb[j]) > 1e-6
					|| (self.surface_level(pa[i]) - other.surface_level(pb[j])).abs() > 0.001
				{
					continue;
				}
				// Cover the actual capsule overlap at acute as well as right-angle
				// junctions. Nominal widths remain conservative reservations.
				let da = (pa[1 - i] - pa[i]).normalize_or_zero();
				let db = (pb[1 - j] - pb[j]).normalize_or_zero();
				let sine = ((1.0 - da.dot(db)) * 0.5).max(0.0).sqrt().max(0.01);
				let radius = (sa.half_width + sb.half_width) / sine;
				if p.distance_squared(pa[i]) <= radius * radius {
					return true;
				}
			}
		}
		false
	}

	pub(crate) fn restrict_network_contributors<'a>(
		group: &mut Vec<crate::primitive::node::SurfaceContributor<'a>>,
		p: Vec2,
	) {
		if group.len() < 2 {
			return;
		}
		let nearest = group
			.iter()
			.enumerate()
			.filter(|(_, c)| c.node.river_topology.is_some())
			.min_by(|(_, a), (_, b)| {
				a.node
					.centerline_distance_squared(p)
					.total_cmp(&b.node.centerline_distance_squared(p))
					.then_with(|| {
						a.node
							.river_topology
							.map(|t| (t.reach, t.endpoints))
							.cmp(&b.node.river_topology.map(|t| (t.reach, t.endpoints)))
					})
			})
			.map(|(i, _)| i);
		let Some(nearest) = nearest else {
			return;
		};
		let distance = group[nearest].node.centerline_distance_squared(p);
		let level = group[nearest].node.surface_level(p);
		let mut connected = vec![false; group.len()];
		connected[nearest] = true;
		let mut queue = vec![nearest];
		let mut head = 0;
		while head < queue.len() {
			let current = queue[head];
			head += 1;
			for next in 0..group.len() {
				if !connected[next] && group[current].node.joins_at(group[next].node, p) {
					connected[next] = true;
					queue.push(next);
				}
			}
		}
		let mut index = 0;
		group.retain_mut(|c| {
			let included = connected[index];
			index += 1;
			if c.node.river_topology.is_none() {
				// Standing lake geometry may participate only at its exact common
				// level. Untagged flowing geometry is not a proximity-based junction.
				return distance > 1e-8
					&& c.node.reach_grade() <= 1e-6
					&& c.node.surface_level(p) == level;
			}
			if !included {
				return false;
			}
			let d = c.node.centerline_distance_squared(p);
			if distance <= 1e-8 {
				return d <= 1e-8;
			}
			// Inverse square distances: all foreign weights vanish on a given
			// centerline. Compatible segments have the same value at shared zeros.
			c.weight *= distance / d.max(1e-8);
			true
		});
	}

	fn retained_supply(&self, supply: f32) -> f32 {
		const SCOUR_GRADE: f32 = 0.035;
		let retention = 1.0 - Smoothstep01::eval(self.reach_grade() / SCOUR_GRADE);
		supply.clamp(0.0, 1.0) * retention
	}

	/// Raise the margins of the existing carve using the exposed rim's
	/// world-space noise. Keep this independent of optional alluvial bars.
	pub fn with_bank_fill(mut self, supply: f32) -> Self {
		let retained = self.retained_supply(supply);
		if let Some(section) = &mut self.river_section {
			section.bank_fill = retained;
		}
		self
	}

	/// Independent lateral erosion on each bank, as a fraction of wet radius.
	pub fn with_bank_inset(mut self, share: f32) -> Self {
		if let Some(section) = &mut self.river_section {
			section.bank_inset = share.clamp(0.0, RiverSection::MAX_BANK_INSET);
		}
		self
	}

	/// Enable alluvial bars after the network solves sediment transport.
	pub fn with_sediment(mut self, supply: f32) -> Self {
		let retained = self.retained_supply(supply);
		if let Some(section) = &mut self.river_section {
			section.sediment = retained;
		}
		self
	}

	/// Attach morphology to the ordered nodes emitted by `nodes_from_polyline`.
	/// Stations and curvature are computed once; work is linear in path length.
	pub fn apply_river_sections(
		nodes: &mut [Self],
		path: &[Vec2],
		area: f32,
		junction: Vec2,
		seed: u32,
	) {
		if path.len() < 2 {
			return;
		}
		let mut stations = Vec::with_capacity(path.len());
		stations.push(0.0);
		for edge in path.windows(2) {
			stations.push(stations.last().copied().unwrap_or(0.0) + edge[0].distance(edge[1]));
		}
		let length = stations.last().copied().unwrap_or(0.0);
		let curvature: Vec<_> = (0..path.len())
			.map(|i| {
				if i == 0 || i + 1 == path.len() {
					return 0.0;
				}
				let incoming = path[i] - path[i - 1];
				let outgoing = path[i + 1] - path[i];
				let a = incoming.normalize_or_zero();
				let b = outgoing.normalize_or_zero();
				a.perp_dot(b).atan2(a.dot(b))
					/ ((incoming.length() + outgoing.length()) * 0.5).max(1.0)
			})
			.collect();
		let edges =
			path.windows(2).enumerate().filter(|(_, edge)| edge[0].distance(edge[1]) > 1e-4);
		const BEND_SAMPLE_RADII: f32 = 4.0;
		const MAX_BEND: f32 = 0.85;
		const FULL_DISCHARGE_LENGTH: f32 = 12_000.0;
		const MIN_DISCHARGE: f32 = 0.25;
		const PHASE_STEPS: u32 = 65_521;
		for (node, (index, edge)) in nodes.iter_mut().zip(edges) {
			let HydroFootprint::Reach(segment) = &node.primitive.footprint else {
				continue;
			};
			if segment.a != edge[0] || segment.b != edge[1] {
				continue;
			}
			node.river_section = Some(RiverSection {
				station: Vec2::new(stations[index], stations[index + 1]),
				length,
				bend: (Vec2::new(curvature[index], curvature[index + 1])
					* segment.half_width
					* BEND_SAMPLE_RADII)
					.clamp(Vec2::splat(-MAX_BEND), Vec2::splat(MAX_BEND)),
				junction: junction.clamp(Vec2::ZERO, Vec2::ONE),
				discharge: (area.max(0.0).sqrt() / FULL_DISCHARGE_LENGTH).clamp(MIN_DISCHARGE, 1.0),
				sediment: 0.0,
				bank_fill: 0.0,
				bank_inset: 0.0,
				phase: (seed % PHASE_STEPS) as f32 * (std::f32::consts::TAU / PHASE_STEPS as f32),
			});
		}
	}
}

/// A station on the continuous wet passage through a depositional reach.
/// Measurements are in metres along the signed transverse axis.
#[derive(Clone, Copy, Debug)]
pub(super) struct Passage {
	pub(super) offset: f32,
	pub(super) radius: f32,
	transition: f32,
}

impl RiverSection {
	const MIN_RADIUS: f32 = 0.001;
	const MIN_CONTRACTION: f32 = 0.02;
	const MAX_CONTRACTION: f32 = 0.22;
	const MAX_BANK_INSET: f32 = 0.25;

	pub(super) fn max_contraction(&self) -> f32 {
		1.0 - (1.0 - Self::MAX_CONTRACTION) * (1.0 - self.bank_inset)
	}

	const WIDTH_SCALE_RADII: f32 = 12.0;
	const MIN_WIDTH_SCALE: f32 = 400.0;
	const WIDTH_FADE_RADII: f32 = 4.0;
	const BEND_RELIEF: f32 = 0.2;
	const DISCHARGE_RELIEF: f32 = 0.1;

	fn distance(&self, t: f32) -> f32 {
		self.station.x + (self.station.y - self.station.x) * t
	}

	fn bend_at(&self, t: f32) -> f32 {
		self.bend.x + (self.bend.y - self.bend.x) * t
	}

	fn end_fade(&self, distance: f32, width: f32) -> f32 {
		const FADE_RADII: f32 = 2.0;
		Smoothstep01::eval(distance.min(self.length - distance) / (width * FADE_RADII))
	}

	/// Positive on the inside of a bend. Deposits and shelf cuts use the
	/// same signed curvature and fade continuously at mouths and junctions.
	fn bank_bias(&self, segment: &ReachSegment, t: f32, cross: f32) -> f32 {
		let side = (cross / self.width_at(segment, t)).clamp(-1.0, 1.0);
		side * self.bend_at(t) * self.discharge
	}

	fn variation(&self, q: f32) -> f32 {
		self.salted_variation(q, 0)
	}

	fn salted_variation(&self, q: f32, salt: u32) -> f32 {
		// Mix adjacent station indices and retain 24 bits for an exact f32 numerator.
		let interval = q.floor() as u32;
		let hash = |i: u32| {
			let mut h = i.wrapping_add(self.phase.to_bits() ^ salt).wrapping_mul(0x9e37_79b9);
			h = (h ^ (h >> 16)).wrapping_mul(0x85eb_ca6b);
			((h ^ (h >> 13)) >> 8) as f32 / (u32::MAX >> 8) as f32
		};
		let f = q - q.floor();
		let blend = f * f * f * (10.0 + f * (-15.0 + 6.0 * f));
		let start = hash(interval);
		start + (hash(interval.wrapping_add(1)) - start) * blend
	}

	const FULL_FILL_RADIUS_M: f32 = 22.0;
	const CREEK_TAPER_SHARE: f32 = 0.70;

	/// Narrow creeks need a longer transition from the bank to the bed.
	pub(super) fn clearance_taper(width: f32, taper: f32) -> f32 {
		let mature = Smoothstep01::eval(width / Self::FULL_FILL_RADIUS_M);
		taper + (width * Self::CREEK_TAPER_SHARE - taper).max(0.0) * (1.0 - mature)
	}

	pub fn has_bank_fill(&self) -> bool {
		self.bank_fill > 0.0
	}

	/// Vary the two banks independently of the outer hydraulic footprint.
	/// The signed offset favours the outer bend. Limit its magnitude so the
	/// surveyed centreline always lies inside the full-clearance passage.
	/// Thus even at sharp corners both incident passages share a wet disc.
	pub(super) fn passage(&self, segment: &ReachSegment, t: f32) -> Passage {
		const MIN_SPACING_M: f32 = 36.0;
		const SPACING_RADII: f32 = 1.65;
		const MIN_RADIUS_SHARE: f32 = 0.12;
		const MAX_RADIUS_SHARE: f32 = 0.28;
		const MIN_OVERLAP_SHARE: f32 = 0.06;
		const MIN_OVERLAP_M: f32 = 3.0;
		const BEND_BIAS: f32 = 0.65;
		const WIDTH_PHASE: f32 = 71.0;
		const OFFSET_PHASE: f32 = 137.0;
		const TRANSITION_PHASE: f32 = 211.0;
		const MIN_TRANSITION: f32 = 0.14;
		const MAX_TRANSITION: f32 = 0.30;

		let w = self.width_at(segment, t);
		let station = self.distance(t);
		let q = station / (segment.half_width * SPACING_RADII).max(MIN_SPACING_M);
		let fade = self.end_fade(station, segment.half_width.max(Self::MIN_RADIUS));
		let overlap = (w * MIN_OVERLAP_SHARE).max(MIN_OVERLAP_M).min(w * MAX_RADIUS_SHARE);
		let radius = (w * MIN_RADIUS_SHARE.lerp(MAX_RADIUS_SHARE, self.variation(q + WIDTH_PHASE)))
			.max(overlap);
		let wander = 2.0 * self.variation(q + OFFSET_PHASE) - 1.0;
		let bias = (wander - self.bend_at(t) * BEND_BIAS).clamp(-1.0, 1.0);
		Passage {
			offset: (radius - overlap) * bias * fade,
			radius,
			transition: w * MIN_TRANSITION
				.lerp(MAX_TRANSITION, self.variation(q + TRANSITION_PHASE)),
		}
	}

	/// Project onto the finite segment so its ends get round caps rather
	/// than stripes extending through neighbouring deposits.
	pub(super) fn passage_weight(&self, segment: &ReachSegment, p: Vec2) -> f32 {
		let (t, _) = segment.frame(p);
		let passage = self.passage(segment, t);
		let normal = (segment.b - segment.a).normalize_or_zero().perp();
		let center = segment.a.lerp(segment.b, t) + normal * passage.offset;
		1.0 - Smoothstep01::eval((p.distance(center) - passage.radius) / passage.transition)
	}

	pub(super) fn fill_weight(&self, segment: &ReachSegment, p: Vec2, inset: f32) -> f32 {
		// Catchment averaging dilutes the sediment fraction on trunk
		// rivers. Let them build a full shelf at a lower retained load.
		const CREEK_SUPPLY: f32 = 0.35;
		const TRUNK_SUPPLY: f32 = 0.20;
		const TRUNK_RADIUS_M: f32 = 100.0;
		const CREEK_FILL: f32 = 0.25;
		if self.bank_fill <= 0.0 || inset <= 0.0 {
			return 0.0;
		}
		let (t, _) = segment.frame(p);
		// Most sediment settles near the margin. Only very rich reaches
		// can sustain high deposits far across the active channel.
		const SHELF_SHARE: f32 = 0.16;
		const DEEP_SHARE: f32 = 0.65;
		const INNER_LOSS: f32 = 0.85;
		let inner = Smoothstep01::eval(
			(inset / self.width_at(segment, t) - SHELF_SHARE) / (DEEP_SHARE - SHELF_SHARE),
		);
		let retention = 1.0 - INNER_LOSS * inner * (1.0 - self.bank_fill);
		let full_supply = CREEK_SUPPLY
			.lerp(TRUNK_SUPPLY, Smoothstep01::eval(segment.half_width / TRUNK_RADIUS_M));
		self.end_fade(self.distance(t), segment.half_width)
			* retention
			* Smoothstep01::eval(self.bank_fill / full_supply)
			* CREEK_FILL
				.lerp(1.0, Smoothstep01::eval(segment.half_width / Self::FULL_FILL_RADIUS_M))
	}

	/// Favor the inside of a bend. On straighter stretches, gravel bars
	/// alternate banks over several channel widths. Keep graph ends clear.
	fn bar_strength(&self, segment: &ReachSegment, p: Vec2) -> f32 {
		const BAR_LENGTH_RADII: f32 = 12.0;
		const MIN_LENGTH_M: f32 = 180.0;
		const BEND_GAIN: f32 = 2.5;
		const FULL_LOAD: f32 = 0.32;
		const BAR_ONSET: f32 = -0.28;
		const FULL_BAR: f32 = 0.45;
		if self.sediment <= 0.0 {
			return 0.0;
		}
		let (t, cross) = segment.frame(p);
		let station = self.distance(t);
		let width = segment.half_width.max(Self::MIN_RADIUS);
		let wavelength = (width * BAR_LENGTH_RADII).max(MIN_LENGTH_M);
		const PHASE_WARP: f32 = 1.25;
		let q = station / wavelength;
		let phase = q * std::f32::consts::TAU + self.phase + PHASE_WARP * (self.variation(q) - 0.5);
		let side = (cross / (0.5 * width)).clamp(-1.0, 1.0);
		let bias = side * (phase.sin() + BEND_GAIN * self.bend_at(t));
		Smoothstep01::eval((bias - BAR_ONSET) / (FULL_BAR - BAR_ONSET))
			* Smoothstep01::eval(self.sediment / FULL_LOAD)
			* self.end_fade(station, width)
	}

	pub(crate) fn bar(&self, segment: &ReachSegment, p: Vec2, inset: f32) -> Option<RiverBar> {
		const BROAD_RADIUS_M: f32 = 105.0;
		const BAR_SHARE: Vec2 = Vec2::new(0.48, 0.75);
		const GRADE_RANGE: Vec2 = Vec2::new(0.06, 0.105);
		const EXPOSED_SHARE: Vec2 = Vec2::new(0.27, 0.54);
		const CHUTE_DEPTH_M: f32 = 2.0;
		const CHUTE_ONSET: f32 = 0.45;
		const CHUTE_TRANSITION: f32 = 0.3;
		const CHUTE_CENTER: f32 = 0.21;
		const CHUTE_HALF_WIDTH: f32 = 0.12;
		if self.sediment <= 0.0 || inset < 0.0 || inset >= segment.half_width * BAR_SHARE.y {
			return None;
		}
		let t = segment.frame(p).0;
		let width = self.width_at(segment, t);
		let broad = Smoothstep01::eval(width / BROAD_RADIUS_M);
		let span = width * (BAR_SHARE.x + (BAR_SHARE.y - BAR_SHARE.x) * broad);
		if inset >= span {
			return None;
		}
		let strength = self.bar_strength(segment, p);
		let q = self.distance(t)
			/ (segment.half_width * Self::WIDTH_SCALE_RADII).max(Self::MIN_WIDTH_SCALE);
		let grade = GRADE_RANGE.x + (GRADE_RANGE.y - GRADE_RANGE.x) * self.variation(q);
		let patch = self.variation(q * 2.0 + self.phase);
		let exposed = EXPOSED_SHARE.x + (EXPOSED_SHARE.y - EXPOSED_SHARE.x) * patch;
		// Leave a secondary thread between the bank and some wide gravel
		// bars. Only withhold sediment here, never excavate below the bed.
		let lateral = (inset / span - CHUTE_CENTER).abs() / CHUTE_HALF_WIDTH;
		let chute = broad
			* Smoothstep01::eval((patch - CHUTE_ONSET) / CHUTE_TRANSITION)
			* (1.0 - Smoothstep01::eval(lateral))
			* (CHUTE_DEPTH_M + span * exposed * grade);
		Some(RiverBar { strength, span, inset, grade, exposed, chute })
	}

	/// Independent short-scale detail on the two banks. Use reach station
	/// rather than segment index so adding vertices cannot restart the mix.
	/// Return to the original field at the centreline and graph endpoints.
	pub(super) fn bank_detail(&self, segment: &ReachSegment, p: Vec2) -> f32 {
		const LEFT_SALT: u32 = 0x5b8d_921f;
		const RIGHT_SALT: u32 = 0xd9a4_3567;
		const PATCH_RADII: f32 = 6.0;
		const MIN_PATCH_M: f32 = 100.0;
		const CROSS_FADE_SHARE: f32 = 0.35;
		const QUIET: f32 = 0.15;
		const ROUGH: f32 = 1.85;

		let (t, cross) = segment.frame(p);
		let station = self.distance(t);
		let radius = segment.half_width.max(Self::MIN_RADIUS);
		let q = station / (PATCH_RADII * radius).max(MIN_PATCH_M);
		let salt = if cross >= 0.0 { LEFT_SALT } else { RIGHT_SALT };
		let mix = Smoothstep01::eval(self.salted_variation(q, salt));
		let lateral = Smoothstep01::eval(cross.abs() / (CROSS_FADE_SHARE * radius));
		1.0_f32.lerp(QUIET.lerp(ROUGH, mix), lateral * self.end_fade(station, radius))
	}

	pub(crate) fn gravel_factor(&self, segment: &ReachSegment, p: Vec2) -> f32 {
		let (t, cross) = segment.frame(p);
		let distance = self.distance(t);
		let fade = self.end_fade(distance, segment.half_width.max(Self::MIN_RADIUS));
		1.0 + self.bank_bias(segment, t, cross) * fade
	}

	/// Smooth nonperiodic variation stays inside the reserved capsule. Shared
	/// stations/vertex curvature give identical widths at neighboring sections.
	pub fn half_width(&self, segment: &ReachSegment, p: Vec2) -> f32 {
		let (t, cross) = segment.frame(p);
		self.bank_width(segment, t, cross)
	}

	// Move the outline itself, independently of sediment height. Both
	// scales use continuous reach station, so child nodes share their banks.
	fn bank_width(&self, segment: &ReachSegment, t: f32, cross: f32) -> f32 {
		const LEFT: u32 = 0x21ef_1257;
		const RIGHT: u32 = 0x798d_b529;
		const NOTCH_RADII: f32 = 1.2;
		const DETAIL_RADII: f32 = 0.42;
		const MIN_GRAIN_M: f32 = 12.0;
		const DETAIL_SHARE: f32 = 0.38;
		const INNER_SHARE: f32 = 0.65;
		let width = self.width_at(segment, t);
		let lateral = Smoothstep01::eval(cross.abs() / (width * INNER_SHARE));
		if self.bank_inset == 0.0 || lateral == 0.0 {
			return width;
		}
		let station = self.distance(t);
		let salt = if cross > 0.0 { LEFT } else { RIGHT };
		let q = |scale: f32| station / (segment.half_width * scale).max(MIN_GRAIN_M);
		let notch = self.salted_variation(q(NOTCH_RADII), salt);
		let grain = self.salted_variation(q(DETAIL_RADII), !salt);
		let inset = notch.lerp(grain, DETAIL_SHARE) * self.end_fade(station, segment.half_width);
		width * (1.0 - lateral * self.bank_inset * inset)
	}

	fn width_at(&self, segment: &ReachSegment, t: f32) -> f32 {
		let station = self.distance(t);
		let nominal = segment.half_width.max(Self::MIN_RADIUS);
		let q =
			station / (nominal * Self::WIDTH_SCALE_RADII).max(Self::MIN_WIDTH_SCALE) + self.phase;
		let variation = self.variation(q);
		let bend = self.bend_at(t).abs();
		let fade = Smoothstep01::eval(
			station.min(self.length - station) / (nominal * Self::WIDTH_FADE_RADII),
		);
		let contraction = (Self::MIN_CONTRACTION
			+ (Self::MAX_CONTRACTION - Self::MIN_CONTRACTION) * variation)
			* (1.0 - Self::BEND_RELIEF * bend)
			* (1.0 - Self::DISCHARGE_RELIEF * self.discharge);
		nominal * (1.0 - fade * contraction)
	}

	/// Adjust the dry bank using the same signed bend and endpoint envelope.
	/// Inner shelves remain above water; outer banks retain a steeper high face.
	pub fn bank_height(&self, segment: &ReachSegment, surface: f32, bank: f32, p: Vec2) -> f32 {
		const SHELF_FREEBOARD: f32 = 0.75;
		const MAX_TOE_CUT: f32 = 20.0;
		const MAX_BANK_LIFT: f32 = 8.0;
		const BANK_LIFT_RATIO: f32 = 0.06;
		const SHELF_GAIN: f32 = 1.5;
		const MAX_SHELF_BLEND: f32 = 0.9;
		let width = segment.half_width.max(Self::MIN_RADIUS);
		let (t, cross) = segment.frame(p);
		let fade = self.end_fade(self.distance(t), width);
		let side = self.bank_bias(segment, t, cross);
		let inner = (side * SHELF_GAIN).clamp(0.0, MAX_SHELF_BLEND) * fade;
		let outer = (-side).clamp(0.0, 1.0) * fade;
		let shelf = surface + SHELF_FREEBOARD;
		// A depositional shelf may trim the bank toe, preserving high cliffs.
		bank + inner * (shelf - bank).clamp(-width.min(MAX_TOE_CUT), 0.0)
			+ outer * (width * BANK_LIFT_RATIO).min(MAX_BANK_LIFT)
	}

	pub fn depth(&self, segment: &ReachSegment, center_depth: f32, p: Vec2) -> f32 {
		let (t, cross) = segment.frame(p);
		let width = segment.half_width.max(Self::MIN_RADIUS);
		let x = (cross / self.bank_width(segment, t, cross)).clamp(-1.0, 1.0);
		let legacy = transverse_bowl(x.abs());
		let distance = self.distance(t);
		// Exact endpoint identity protects lake mouths and graph junction levels;
		// scour peaks just inside the endpoint rather than changing the shared cap.
		let fade = self.end_fade(distance, width);
		let bend = self.bend_at(t) * self.discharge;
		const SCOUR_RADII: f32 = 5.0;
		const SCOUR_GAIN: f32 = 0.9;
		const BEND_GAIN: f32 = 1.1;
		const POOL_SPACING_RADII: f32 = 12.0;
		const MIN_POOL_SPACING: f32 = 160.0;
		const RIFFLE_GAIN: f32 = 0.18;
		const RIFFLE_GROUP_FREQUENCY: f32 = 0.27;
		let scour_length = width * SCOUR_RADII;
		let scour = self.junction.x * (-distance / scour_length).exp()
			+ self.junction.y * (-(self.length - distance) / scour_length).exp();
		let scour = SCOUR_GAIN * scour.min(1.0);
		// Positive curvature turns left: positive cross-track is the depositional
		// inner bank, while the opposite bank carries the deeper thalweg.
		let transverse = transverse_bowl(x.abs().powf(1.0 + scour));
		let pool_phase = distance / (width * POOL_SPACING_RADII).max(MIN_POOL_SPACING)
			* std::f32::consts::TAU
			+ self.phase;
		let intermittent = (0.5 + 0.5 * (pool_phase * RIFFLE_GROUP_FREQUENCY).sin()).powi(4);
		let riffle = RIFFLE_GAIN * pool_phase.sin() * intermittent;
		let shaped = transverse * (1.0 - BEND_GAIN * bend * x + scour + riffle);
		center_depth.max(0.0) * (legacy + fade * (shaped - legacy)).max(0.0)
	}
}

#[cfg(test)]
mod tests;
