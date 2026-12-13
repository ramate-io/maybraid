//! Opt-in river cross-sections within the existing hydraulic capsule.

use bevy_math::Vec2;
use procedural_common::Smoothstep01;

use crate::primitive::hydro::ReachSegment;
use crate::primitive::{hydro::HydroFootprint, node::HydroNode};

/// Immutable reach-local morphology. Every longitudinal quantity uses the full
/// authored path, so segmentation does not reset curvature or pool/riffle phase.
#[derive(Debug, Clone)]
pub struct RiverSection {
	width_variation: Vec2,
	station: Vec2,
	length: f32,
	bend: Vec2,
	junction: Vec2,
	discharge: f32,
	phase: f32,
}

impl HydroNode {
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
		for (node, (index, edge)) in nodes.iter_mut().zip(edges) {
			let HydroFootprint::Reach(segment) = &node.primitive.footprint else {
				continue;
			};
			if segment.a != edge[0] || segment.b != edge[1] {
				continue;
			}
			node.river_section = Some(RiverSection {
				width_variation: Vec2::new(0.02, 0.20),
				station: Vec2::new(stations[index], stations[index + 1]),
				length,
				bend: (Vec2::new(curvature[index], curvature[index + 1])
					* segment.half_width
					* 4.0)
					.clamp(Vec2::splat(-0.85), Vec2::splat(0.85)),
				junction: junction.clamp(Vec2::ZERO, Vec2::ONE),
				discharge: (area.max(0.0).sqrt() / 12000.0).clamp(0.25, 1.0),
				phase: (seed % 65521) as f32 * (std::f32::consts::TAU / 65521.0),
			});
		}
	}
}

impl RiverSection {
	/// Smooth nonperiodic variation stays inside the reserved capsule. Shared
	/// stations/vertex curvature give identical widths at neighboring sections.
	pub fn half_width(&self, segment: &ReachSegment, p: Vec2) -> f32 {
		let t = segment.frame(p).0;
		let station = self.station.x + (self.station.y - self.station.x) * t;
		let nominal = segment.half_width.max(0.001);
		let q = station / (nominal * 12.0).max(400.0) + self.phase;
		let cell = q.floor() as u32;
		let hash = |i: u32| {
			let mut h = i.wrapping_add(self.phase.to_bits()).wrapping_mul(0x9e3779b9);
			h = (h ^ (h >> 16)).wrapping_mul(0x85ebca6b);
			((h ^ (h >> 13)) >> 8) as f32 / 16777215.0
		};
		let f = q - q.floor();
		let blend = f * f * f * (10.0 + f * (-15.0 + 6.0 * f));
		let variation = hash(cell) + (hash(cell.wrapping_add(1)) - hash(cell)) * blend;
		let bend = (self.bend.x + (self.bend.y - self.bend.x) * t).abs();
		let fade = Smoothstep01::eval(station.min(self.length - station) / (nominal * 4.0));
		let contraction = (self.width_variation.x + self.width_variation.y * variation)
			* (1.0 - 0.2 * bend)
			* (1.0 - 0.1 * self.discharge);
		nominal * (1.0 - fade * contraction)
	}

	/// Adjust the dry bank using the same signed bend and endpoint envelope.
	/// Inner shelves remain above water; outer banks retain a steeper high face.
	pub fn bank_height(&self, segment: &ReachSegment, surface: f32, bank: f32, p: Vec2) -> f32 {
		let (t, cross) = segment.frame(p);
		let width = segment.half_width.max(0.001);
		let distance = self.station.x + (self.station.y - self.station.x) * t;
		let fade = Smoothstep01::eval(distance.min(self.length - distance) / (width * 2.0));
		let bend = (self.bend.x + (self.bend.y - self.bend.x) * t) * self.discharge;
		let side = (cross / self.half_width(segment, p)).clamp(-1.0, 1.0) * bend;
		let inner = (side * 1.5).clamp(0.0, 0.9) * fade;
		let outer = (-side).clamp(0.0, 1.0) * fade;
		let shelf = surface + 0.75;
		// A depositional shelf may trim the bank toe. Cap the cut so a
		// high cliff beside a small stream cannot lose most of its height.
		bank + inner * (shelf - bank).clamp(-width.min(20.0), 0.0) + outer * (width * 0.06).min(8.0)
	}

	pub fn depth(&self, segment: &ReachSegment, center_depth: f32, p: Vec2) -> f32 {
		let (t, cross) = segment.frame(p);
		let width = segment.half_width.max(0.001);
		let x = (cross / self.half_width(segment, p)).clamp(-1.0, 1.0);
		let bowl = |q: f32| 0.5 * (1.0 + (std::f32::consts::PI * q).cos());
		let legacy = bowl(x.abs());
		let distance = self.station.x + (self.station.y - self.station.x) * t;
		// Exact endpoint identity protects lake mouths and graph junction levels;
		// scour peaks just inside the endpoint rather than changing the shared cap.
		let fade = Smoothstep01::eval(distance.min(self.length - distance) / (width * 2.0));
		let bend = (self.bend.x + (self.bend.y - self.bend.x) * t) * self.discharge;
		let scour = self.junction.x * (-distance / (width * 5.0)).exp()
			+ self.junction.y * (-(self.length - distance) / (width * 5.0)).exp();
		// Positive curvature turns left: positive cross-track is the depositional
		// inner bank, while the opposite bank carries the deeper thalweg.
		let transverse = bowl(x.abs().powf(1.0 + 0.9 * scour.min(1.0)));
		let pool_phase = distance / (width * 12.0).max(160.0) * std::f32::consts::TAU + self.phase;
		let intermittent = (0.5 + 0.5 * (pool_phase * 0.27).sin()).powi(4);
		let riffle = 0.18 * pool_phase.sin() * intermittent;
		let shaped = transverse * (1.0 - 1.1 * bend * x + 0.9 * scour.min(1.0) + riffle);
		center_depth.max(0.0) * (legacy + fade * (shaped - legacy)).max(0.0)
	}
}

#[cfg(test)]
mod tests;
