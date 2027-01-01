//! Run a cost wave outward from the market exits. Each time it reaches a
//! porch, its route becomes another source. Nearby yards can share the same
//! winding lane instead of each building a separate road to the market.
use super::*;
use crate::pad::PadStage;
use std::collections::BinaryHeap;
use urbanization_developments::quarters::{MarketPlot, Outbuilding};

const STEP: f32 = 3.;
const LIMIT: u32 = 16000;

#[derive(Clone, Copy)]
struct Node {
	at: Vec3,
	parent: usize,
	cost: u32,
	porch: Option<Vec2>,
	exit: Option<Vec2>,
}

impl<G: RichmondGround> Settlement<G> {
	pub(super) fn connect_yards(&mut self, ground: &mut impl SiteGround) {
		if self.market_enclosure() != Some(MarketEnclosure::Open) {
			return;
		}
		let RichmondDevelopment::Quarter { plan, cell, .. } = self.anchor.as_ref() else { return };
		let axis = StreetAxis::from_yaw(plan.yaw);
		let mut doors = Vec::new();
		let mut obstacles = Vec::new();
		for site in &self.outskirts {
			let lot = site.plot;
			let at = site.clearing.center();
			let radius = match lot.kind {
				Outbuilding::Tree => continue,
				Outbuilding::Shelter => 5.,
				Outbuilding::Barn => 7.6,
				Outbuilding::Cottage | Outbuilding::HillHouse => {
					let dir = axis.turn(Vec2::new(lot.yaw.sin(), lot.yaw.cos()));
					doors.push(at - dir * 7.35);
					6.95
				}
			};
			obstacles.push((at, radius * radius));
		}
		if doors.is_empty() {
			return;
		}
		let mut gates = Vec::new();
		for (i, member) in self.members().enumerate() {
			let RichmondDevelopment::Quarter { plan: m, .. } = member else { continue };
			for c in self.courts.iter().filter(|c| c.member == i) {
				let MarketPlot::Court(plot) = c.plot else { continue };
				let bounds = plot.bounds();
				let sign = bounds.center().signum();
				let edge = bounds.min.abs().max(bounds.max.abs()).x;
				let gate = m.center + axis.turn(sign * Vec2::new(edge, 22.75));
				gates.push((gate, axis.turn(Vec2::X * sign.x)));
			}
			// The outer through-street mouths also serve the approaches.
			for end in [-1., 1.] {
				let dir = axis.turn(Vec2::Y * end);
				if self.members().any(|dev| matches!(dev, RichmondDevelopment::Quarter {plan: other,..} if (other.center-m.center).dot(dir)>1.)) {continue;}
				if let Some(at) = m.kind.street_entrance(end > 0.) {
					gates.push((m.center + axis.turn(at), dir));
				}
			}
		}
		let pads = Self::merge_pads(*cell, [&*self]);
		let mut lo = plan.center;
		let mut hi = plan.center;
		for &at in doors.iter().chain(gates.iter().map(|(p, _)| p)) {
			lo = lo.min(at);
			hi = hi.max(at);
		}
		lo = (lo - 24.).max(Vec3::from(cell.min).xz() + 2.);
		hi = (hi + 24.).min(Vec3::from(cell.max).xz() - 2.);
		let size = ((hi - lo) / STEP).floor().as_ivec2() + 1;
		let w = size.x as usize;
		let len = w * size.y as usize;
		let mut nodes = Vec::with_capacity(len);
		for i in 0..len {
			let p = lo + STEP * Vec2::new((i % w) as f32, (i / w) as f32);
			let blocked = matches!(
				pads.classification_at(p.x, p.y),
				Some(PadStage::Flatten | PadStage::Grade)
			) || obstacles.iter().any(|&(c, r2)| c.distance_squared(p) < r2);
			let level =
				if blocked { f32::NAN } else { level(&pads, ground, p).unwrap_or(f32::NAN) };
			nodes.push(Node {
				at: vec3(p.x, level, p.y),
				cost: u32::MAX,
				parent: i,
				porch: None,
				exit: None,
			});
		}
		let nearest = |nodes: &[Node], p: Vec2| {
			let cell = ((p - lo) / STEP).round().as_ivec2();
			let mut best = None;
			let mut dist = 3.8_f32.powi(2);
			for y in (cell.y - 1).max(0)..=(cell.y + 1).min(size.y - 1) {
				for x in (cell.x - 1).max(0)..=(cell.x + 1).min(size.x - 1) {
					let index = y as usize * w + x as usize;
					let at = nodes[index].at;
					let d = at.xz().distance_squared(p);
					if at.is_finite() && d < dist {
						dist = d;
						best = Some(index);
					}
				}
			}
			best
		};
		for p in doors {
			if let Some(i) = nearest(&nodes, p) {
				nodes[i].porch = Some(p);
			}
		}
		let mut queue = BinaryHeap::new();
		for (p, dir) in gates {
			if let Some(i) = nearest(&nodes, p + dir * 5.) {
				let d = nodes[i].at.xz() - p;
				if d.dot(dir) > 2. && d.perp_dot(dir).abs() < 2.7 {
					nodes[i].exit = Some(p);
					nodes[i].cost = 0;
					queue.push(Reverse((0, i)));
				}
			}
		}
		let mut trails = Vec::new();
		while let Some(Reverse((cost, i))) = queue.pop() {
			if cost != nodes[i].cost {
				continue;
			}
			if let Some(porch) = nodes[i].porch.take() {
				let mut indices = vec![i];
				let mut j = i;
				while nodes[j].parent != j {
					j = nodes[j].parent;
					indices.push(j);
				}
				let mut raw = vec![porch];
				raw.extend(indices.iter().map(|&k| nodes[k].at.xz()));
				raw.extend(nodes[j].exit);
				if let Some(path) = trace(&raw, &pads, ground) {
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
					let d = nodes[j].at - at;
					if !d.is_finite() || nodes[j].cost <= cost {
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
		self.outskirts.retain(|s| {
			if s.plot.kind != Outbuilding::Tree {
				return true;
			}
			let p = s.clearing.center();
			!trails.iter().flatten().any(|v| v.xz().distance_squared(p) < 3.3 * 3.3)
		});
		self.footpaths = trails.into();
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
	// root already supplies 12 cm of clearance above the sampled terrain.
	let mut lift = vec![0_f32; path.len()];
	for (i, [a, b]) in path.array_windows().enumerate() {
		let side = (b.xz() - a.xz()).normalize().perp();
		for t in [0., 0.5, 1.] {
			let q = a.lerp(*b, t);
			for offset in [-1.25, 0., 1.25] {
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
