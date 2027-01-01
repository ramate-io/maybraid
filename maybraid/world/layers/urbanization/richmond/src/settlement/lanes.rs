//! Local paths from directed exits to destinations within one settlement.
//! The first destination reached contributes a new stretch of shared lane.
//! Ground sampling and paving clearance are independent of building types.
use super::{
	vec3, Aabb3d, PadComplex, PadParams, PadPlan, Reverse, SiteGround, Vec2, Vec3, Vec3Swizzles,
};
use crate::pad::PadStage;
use std::collections::BinaryHeap;

const STEP: f32 = 3.;
const LIMIT: u32 = 16000;

#[derive(Clone, Copy)]
struct Node {
	at: Vec3,
	resolved: bool,
	parent: usize,
	cost: u32,
	destination: Option<Vec2>,
	exit: Option<Vec2>,
}

impl Node {
	// Cache negative results too. Water checks on the final corridor still
	// run over its full width, independently of the search grid.
	fn sample(&mut self, pads: &PadComplex, ground: &mut impl SiteGround) -> Vec3 {
		if !self.resolved {
			let p = self.at.xz();
			self.at.y = match pads.classification_at(p.x, p.y) {
				Some(PadStage::Flatten | PadStage::Grade) => f32::NAN,
				_ => level(pads, ground, p).unwrap_or(f32::NAN),
			};
			self.resolved = true;
		}
		self.at
	}
}

#[derive(Default)]
pub(super) struct FootpathPlan {
	/// Position and outward unit vector in world XZ.
	pub exits: Vec<(Vec2, Vec2)>,
	pub destinations: Vec<Vec2>,
	obstacles: Vec<(Vec2, f32)>,
}

impl FootpathPlan {
	pub fn avoid(&mut self, center: Vec2, radius: f32) {
		self.obstacles.push((center, radius));
	}

	pub fn route(
		self,
		cell: Aabb3d,
		origin: Vec2,
		pads: &PadComplex,
		ground: &mut impl SiteGround,
	) -> Vec<Vec<Vec3>> {
		let Self { destinations, exits, obstacles } = self;
		if destinations.is_empty() || exits.is_empty() {
			return Vec::new();
		}
		let mut lo = origin;
		let mut hi = origin;
		for &at in destinations.iter().chain(exits.iter().map(|(p, _)| p)) {
			lo = lo.min(at);
			hi = hi.max(at);
		}
		lo = (lo - 24.).max(Vec3::from(cell.min).xz() + 2.);
		hi = (hi + 24.).min(Vec3::from(cell.max).xz() - 2.);
		if !hi.cmpge(lo).all() {
			return Vec::new();
		}
		let size = ((hi - lo) / STEP).floor().as_ivec2() + 1;
		let w = size.x as usize;
		let len = w * size.y as usize;
		let mut nodes = Vec::with_capacity(len);
		for i in 0..len {
			let p = lo + STEP * Vec2::new((i % w) as f32, (i / w) as f32);
			nodes.push(Node {
				at: vec3(p.x, f32::NAN, p.y),
				resolved: false,
				cost: u32::MAX,
				parent: i,
				destination: None,
				exit: None,
			});
		}
		// Stamp only the grid points each obstacle can reach. Keep the exact
		// circle test at its edge and leave blocked points unsurveyed.
		for (center, radius) in obstacles {
			let min = ((center - radius - lo) / STEP).floor().as_ivec2();
			let max = ((center + radius - lo) / STEP).ceil().as_ivec2();
			for y in min.y.max(0)..=max.y.min(size.y - 1) {
				for x in min.x.max(0)..=max.x.min(size.x - 1) {
					let node = &mut nodes[y as usize * w + x as usize];
					if node.at.xz().distance_squared(center) < radius * radius {
						node.resolved = true;
					}
				}
			}
		}
		let mut nearest = |nodes: &mut [Node], p: Vec2| {
			let cell = ((p - lo) / STEP).round().as_ivec2();
			let mut best = None;
			let mut dist = 3.8_f32.powi(2);
			for y in (cell.y - 1).max(0)..=(cell.y + 1).min(size.y - 1) {
				for x in (cell.x - 1).max(0)..=(cell.x + 1).min(size.x - 1) {
					let index = y as usize * w + x as usize;
					let at = nodes[index].sample(pads, ground);
					let d = at.xz().distance_squared(p);
					if at.is_finite() && d < dist {
						dist = d;
						best = Some(index);
					}
				}
			}
			best
		};
		let mut pending = 0;
		for p in destinations {
			if let Some(i) = nearest(&mut nodes, p) {
				if nodes[i].destination.replace(p).is_none() {
					pending += 1;
				}
			}
		}
		if pending == 0 {
			return Vec::new();
		}
		let mut queue = BinaryHeap::new();
		for (p, dir) in exits {
			if let Some(i) = nearest(&mut nodes, p + dir * 5.) {
				let d = nodes[i].at.xz() - p;
				if d.dot(dir) > 2. && d.perp_dot(dir).abs() < 2.7 {
					nodes[i].exit = Some(p);
					nodes[i].cost = 0;
					queue.push(Reverse((0, i)));
				}
			}
		}
		let mut trails = Vec::new();
		while pending > 0 {
			let Some(Reverse((cost, i))) = queue.pop() else { break };
			if cost != nodes[i].cost {
				continue;
			}
			if let Some(destination) = nodes[i].destination.take() {
				pending -= 1;
				let mut indices = vec![i];
				let mut j = i;
				while nodes[j].parent != j {
					j = nodes[j].parent;
					indices.push(j);
				}
				let mut raw = vec![destination];
				raw.extend(indices.iter().map(|&k| nodes[k].at.xz()));
				raw.extend(nodes[j].exit);
				if let Some(path) = trace(&raw, pads, ground) {
					trails.push(path);
					for k in indices {
						nodes[k].parent = k;
						nodes[k].cost = 0;
						nodes[k].exit = None;
						queue.push(Reverse((0, k)));
					}
					continue;
				}
			}
			let at = nodes[i].at;
			let x = i % w;
			let y = i / w;
			for ny in y.saturating_sub(1)..=(y + 1).min(size.y as usize - 1) {
				for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
					let j = ny * w + nx;
					if nodes[j].cost <= cost {
						continue;
					}
					let d = nodes[j].sample(pads, ground) - at;
					if !d.is_finite() {
						continue;
					}
					let run = d.xz().length();
					let slope = d.y.abs() / run;
					if slope > 0.42 {
						continue;
					}
					let next = cost + (100. * run * (1. + 12. * slope * slope)) as u32;
					if next < nodes[j].cost && next <= LIMIT {
						nodes[j].cost = next;
						nodes[j].parent = i;
						queue.push(Reverse((next, j)));
					}
				}
			}
		}
		trails
	}
}

fn level(pads: &PadComplex, ground: &mut impl SiteGround, p: Vec2) -> Option<f32> {
	let y = ground.height_at(p.x, p.y)?;
	Some(pads.modify_elevation(y, p.x, p.y))
}

/// Soften lattice turns and resample the composed ground, without grading it.
fn trace(raw: &[Vec2], pads: &PadComplex, ground: &mut impl SiteGround) -> Option<Vec<Vec3>> {
	let mut line = vec![raw[0]];
	for [a, b, c] in raw.array_windows().copied() {
		line.push(b * 0.5 + (a + c) * 0.25);
	}
	line.push(*raw.last()?);
	let mut path: Vec<Vec3> = Vec::new();
	for [p, q] in line.array_windows().copied() {
		let n = (p.distance(q) / 2.2).ceil().max(1.) as usize;
		for i in 0..=n {
			if i == 0 && !path.is_empty() {
				continue;
			}
			let a = p.lerp(q, i as f32 / n as f32);
			let at = vec3(a.x, level(pads, ground, a)?, a.y);
			if let Some(prev) = path.last() {
				let run = prev.xz().distance(a);
				if run < 0.25 {
					continue;
				}
				if (prev.y - at.y).abs() > 0.5 * run {
					return None;
				}
			}
			path.push(at);
		}
	}
	if path.len() < 2 {
		return None;
	}
	// A centerline can be clear while the high shoulder of a bank cuts
	// through the walk. Lift both ends of that reach together. The district
	// root already supplies 12 cm of clearance above the resolved terrain.
	let mut lift = vec![0_f32; path.len()];
	for (i, [a, b]) in path.array_windows().enumerate() {
		let side = (b.xz() - a.xz()).normalize().perp();
		for t in [0., 0.5, 1.] {
			let q = a.lerp(*b, t);
			for offset in [-1.25, 0., 1.25] {
				// Both endpoints already carry the center height. Only the
				// midpoint can introduce a new crest along the centerline.
				if offset == 0. && t != 0.5 {
					continue;
				}
				let y = level(pads, ground, q.xz() + side * offset)?;
				let rise = (y - q.y - 0.03).min(0.44);
				lift[i] = lift[i].max(rise);
				lift[i + 1] = lift[i + 1].max(rise);
			}
		}
	}
	// The rendered terrain triangulates across the transition from a flat
	// court to the bank. Give the first two steps out of the gate a low sill
	// so that the chord of that transition stays under the paving.
	if let Some(end) = path.last() {
		if pads.classification_at(end.x, end.z) == Some(PadStage::Flatten) {
			for (p, rise) in path.iter().zip(&mut lift).rev() {
				if p.xz().distance_squared(end.xz()) > 4.5 * 4.5 {
					break;
				}
				*rise = rise.max(0.16);
			}
		}
	}
	// Blend a raised shoulder into adjoining reaches, including short turns.
	for i in 1..path.len() {
		lift[i] = lift[i].max(lift[i - 1] - 0.1 * path[i].xz().distance(path[i - 1].xz()));
	}
	for i in (1..path.len()).rev() {
		lift[i - 1] = lift[i - 1].max(lift[i] - 0.1 * path[i].xz().distance(path[i - 1].xz()));
	}
	for (p, dy) in path.iter_mut().zip(lift) {
		p.y += dy;
	}
	let probe = PadPlan::graded_polyline(
		&path.iter().map(|p| p.xz()).collect::<Vec<_>>(),
		&path.iter().map(|p| p.y).collect::<Vec<_>>(),
		1.45,
		PadParams { berm: 0., ease: 0., round: 0. },
	);
	(!ground.hydro_overlaps(&probe)).then_some(path)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_short_lane_avoids_a_reserved_plot_and_stops_sampling_at_its_destination() {
		struct Flat;
		impl SiteGround for Flat {
			fn height_at(&mut self, x: f32, _: f32) -> Option<f32> {
				// There is no reason to survey the distant end of this parcel.
				assert!(x < 60.);
				Some(0.)
			}
			fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
				false
			}
		}
		let mut plan = FootpathPlan::default();
		plan.exits.push((Vec2::ZERO, Vec2::X));
		plan.destinations.push(Vec2::X * 30.);
		let center = Vec2::X * 18.;
		plan.avoid(center, 6.);
		let cell = Aabb3d::new(Vec3::ZERO, Vec3::splat(150.));
		let pads = PadComplex::from_nodes(Vec::new());
		let trails = plan.route(cell, Vec2::X * 120., &pads, &mut Flat);
		assert_eq!(trails.len(), 1);
		let path = &trails[0];
		assert_eq!(path[0].xz(), Vec2::X * 30.);
		assert_eq!(path.last().unwrap().xz(), Vec2::ZERO);
		assert!(path.iter().all(|p| p.xz().distance(center) > 4.));
	}

	#[test]
	fn a_cross_slope_cannot_bury_the_high_shoulder() {
		struct Bank(bool);
		impl SiteGround for Bank {
			fn height_at(&mut self, _: f32, z: f32) -> Option<f32> {
				Some(0.2 * z)
			}
			fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
				self.0
			}
		}
		let route = [Vec2::ZERO, Vec2::X * 10.];
		let pads = PadComplex::from_nodes(Vec::new());
		let path = trace(&route, &pads, &mut Bank(false)).unwrap();
		assert!(path.iter().all(|p| p.y + 0.12 > 0.2 * 1.25));
		assert!(trace(&route, &pads, &mut Bank(true)).is_none());
	}
}
