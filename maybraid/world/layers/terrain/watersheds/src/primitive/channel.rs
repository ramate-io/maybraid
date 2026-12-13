//! Opt-in river cross-sections within the existing hydraulic capsule.

use bevy_math::Vec2;
use procedural_common::Smoothstep01;

use crate::primitive::hydro::ReachSegment;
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
	width_variation: Vec2,
	station: Vec2,
	length: f32,
	bend: Vec2,
	junction: Vec2,
	discharge: f32,
	phase: f32,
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
