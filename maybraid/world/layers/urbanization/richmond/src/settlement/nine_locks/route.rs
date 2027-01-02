//! Walk the planned circulation graph to check that places connect and
//! to derive replay waypoints.
use super::plan::*;
use super::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub(super) struct Graph {
	pub nodes: Vec<Vec3>,
	edges: Vec<Vec<(usize, f32, usize)>>,
	pub kinds: Vec<&'static str>,
}

const JOIN: f32 = 1.3;

impl Graph {
	pub fn new(ways: &[Way]) -> Self {
		let mut nodes: Vec<Vec3> = vec![];
		let mut segs: Vec<(usize, usize, usize)> = vec![];
		for (k, w) in ways.iter().enumerate() {
			let base = nodes.len();
			nodes.extend(&w.path);
			for i in 1..w.path.len() {
				segs.push((base + i - 1, base + i, k));
			}
		}
		let mut edges = vec![vec![]; nodes.len()];
		let link = |edges: &mut Vec<Vec<(usize, f32, usize)>>,
		            nodes: &[Vec3],
		            a: usize,
		            b: usize,
		            k: usize| {
			let d = nodes[a].distance(nodes[b]);
			edges[a].push((b, d, k));
			edges[b].push((a, d, k));
		};
		// Endpoints of each way may join any nearby node or segment.
		let mut ends = vec![];
		let mut base = 0;
		for w in ways {
			ends.push(base);
			ends.push(base + w.path.len() - 1);
			base += w.path.len();
		}
		let mut splits: Vec<Vec<(f32, usize)>> = vec![vec![]; segs.len()];
		for &e in &ends {
			let p = nodes[e];
			for o in 0..nodes.len() {
				if o != e && (nodes[o].y - p.y).abs() < 0.3 && nodes[o].xz().distance(p.xz()) < JOIN
				{
					link(&mut edges, &nodes, e, o, usize::MAX);
				}
			}
			for (si, &(a, b, _)) in segs.iter().enumerate() {
				if a == e || b == e {
					continue;
				}
				let (pa, pb) = (nodes[a], nodes[b]);
				let d = pb.xz() - pa.xz();
				let l2 = d.length_squared();
				if l2 < 1. {
					continue;
				}
				let t = (p.xz() - pa.xz()).dot(d) / l2;
				if !(0. ..=1.).contains(&t) {
					continue;
				}
				let q = pa.lerp(pb, t);
				if (q.y - p.y).abs() < 0.3 && q.xz().distance(p.xz()) < JOIN {
					let id = nodes.len();
					nodes.push(q);
					edges.push(vec![]);
					link(&mut edges, &nodes, e, id, usize::MAX);
					splits[si].push((t, id));
				}
			}
		}
		// Crossing segments meet at a shared node.
		for (i, &(a, b, _)) in segs.iter().enumerate() {
			let (pa, pb) = (nodes[a], nodes[b]);
			let d = pb.xz() - pa.xz();
			for (j, &(c, e, _)) in segs.iter().enumerate().skip(i + 1) {
				if a == c || a == e || b == c || b == e {
					continue;
				}
				let (pc, pe) = (nodes[c], nodes[e]);
				let g = pe.xz() - pc.xz();
				let den = d.perp_dot(g);
				if den.abs() < 1e-3 {
					continue;
				}
				let r = pc.xz() - pa.xz();
				let (t, u) = (r.perp_dot(g) / den, r.perp_dot(d) / den);
				if (0. ..=1.).contains(&t) && (0. ..=1.).contains(&u) {
					let (q, o) = (pa.lerp(pb, t), pc.lerp(pe, u));
					if (q.y - o.y).abs() < 0.3 {
						let id = nodes.len();
						nodes.push(q);
						edges.push(vec![]);
						splits[i].push((t, id));
						splits[j].push((u, id));
					}
				}
			}
		}
		for (si, &(a, b, k)) in segs.iter().enumerate() {
			let s = &mut splits[si];
			s.sort_by(|x, y| x.0.total_cmp(&y.0));
			let mut prev = a;
			for &(_, id) in s.iter() {
				link(&mut edges, &nodes, prev, id, k);
				prev = id;
			}
			link(&mut edges, &nodes, prev, b, k);
		}
		Self { nodes, edges, kinds: ways.iter().map(|w| w.kind).collect() }
	}

	/// The planned ways plus a spur from the quay to each waterfront door.
	pub fn of(s: &Survey) -> Self {
		let mut ways = s.works.ways.clone();
		for &(i, ci, b) in &s.works.waterfront {
			if let Some(v) = visit(s, i, ci, b) {
				ways.push(Way { path: v[..2].to_vec(), kind: "door" });
			}
		}
		Self::new(&ways)
	}

	pub fn nearest(&self, p: Vec3) -> usize {
		(0..self.nodes.len())
			.min_by(|&a, &b| {
				self.nodes[a].distance_squared(p).total_cmp(&self.nodes[b].distance_squared(p))
			})
			.unwrap_or(0)
	}

	/// Shortest walk, avoiding the listed ways. Returns points and ways used.
	pub fn walk(&self, from: Vec3, to: Vec3, avoid: &[usize]) -> Option<(Vec<Vec3>, Vec<usize>)> {
		let (s, g) = (self.nearest(from), self.nearest(to));
		if self.nodes[s].distance(from) > 6. || self.nodes[g].distance(to) > 6. {
			return None;
		}
		let mut dist = vec![u32::MAX; self.nodes.len()];
		let mut prev = vec![(usize::MAX, usize::MAX); self.nodes.len()];
		let mut heap = BinaryHeap::new();
		dist[s] = 0;
		heap.push(Reverse((0u32, s)));
		while let Some(Reverse((d, a))) = heap.pop() {
			if a == g {
				break;
			}
			if d > dist[a] {
				continue;
			}
			for &(b, l, k) in &self.edges[a] {
				if avoid.contains(&k) || (k != usize::MAX && self.kinds[k] == "door") {
					continue;
				}
				// Prefer public ways over passages through private houses.
				let cost = match self.kinds.get(k) {
					Some(&"passage") => 1.6,
					Some(&"bridge") => 4.,
					Some(&"high-bridge") => 0.1,
					_ => 1.,
				};
				let nd = d + (l * cost * 100.) as u32 + 1;
				if nd < dist[b] {
					dist[b] = nd;
					prev[b] = (a, k);
					heap.push(Reverse((nd, b)));
				}
			}
		}
		if dist[g] == u32::MAX {
			return None;
		}
		let (mut path, mut used, mut at) = (vec![self.nodes[g]], vec![], g);
		while at != s {
			let (p, k) = prev[at];
			if k != usize::MAX && !used.contains(&k) {
				used.push(k);
			}
			at = p;
			path.push(self.nodes[at]);
		}
		path.reverse();
		path.dedup_by(|a, b| a.distance(*b) < 0.05);
		Some((path, used))
	}
}

pub(super) fn place(s: &Survey, name: &str) -> Option<Vec3> {
	s.works.places.iter().find(|(n, _)| *n == name).map(|(_, p)| *p)
}

pub(super) fn frame(q: &QuarterSite) -> Frame {
	Frame { o: q.center, axis: vec2(q.yaw.sin(), q.yaw.cos()) }
}

pub(super) fn block(s: &Survey, i: usize) -> Option<(CanalBlock, Frame, &QuarterSite)> {
	let q = &s.works.sites[i].0;
	match q.kind {
		QuarterKind::Housing(Housing::Canal(b)) => Some((b, frame(q), q)),
		_ => None,
	}
}

/// Way from the quay to the door of a waterfront house and up its stairs.
pub(super) fn visit(s: &Survey, i: usize, ci: usize, bank: usize) -> Option<Vec<Vec3>> {
	let (b, f, q) = block(s, i)?;
	let c = &s.plan.cuts[ci];
	if !matches!(
		b.form,
		CanalForm::Frontage | CanalForm::Homes | CanalForm::Bridgehead | CanalForm::Mews
	) {
		return None;
	}
	let v = b.visit(q.seed);
	let first = *v.first()?;
	let y = q.pad.height;
	let mut out = vec![f.world3(y, first.with_z(-b.half().y - c.quay[bank] * 0.5 + 0.3))];
	out.extend(v.into_iter().map(|p| f.world3(y, p)));
	Some(out)
}

pub(super) struct Leg {
	pub name: &'static str,
	pub path: Vec<Vec3>,
}

/// Fringe mill, working quay, waterside home, trading district, under
/// the feeder and back over another crossing.
pub(super) fn signature(s: &Survey, g: &Graph) -> anyhow::Result<Vec<Leg>> {
	let plan = &s.plan;
	let need = |n: &str| place(s, n).ok_or_else(|| anyhow::anyhow!("missing {n}"));
	let market = need("market")?;
	let gate = need("market-gate")?;
	let under = need("under-feeder")?;
	let deck = plan.tail + FREEBOARD;
	let outside = point(plan.f.at(plan.works * (FEEDER_X + 40.), 90.), deck);
	let inside = point(plan.f.at(plan.works * (FEEDER_X - 9.), 90.), deck);

	let of = |form: CanalForm| -> Vec<(usize, usize, usize)> {
		s.works
			.waterfront
			.iter()
			.copied()
			.filter(|&(i, _, _)| block(s, i).is_some_and(|(b, _, _)| b.form == form))
			.collect()
	};
	let length = |p: &[Vec3]| p.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();

	// The working quay: a warehouse between the wheel basin and the market.
	let sump = point(plan.f.at(plan.works * 80., FEEDER_DOWN + 2. * SUMP + 10.), deck);
	let mut quays: Vec<(f32, Vec3)> = of(CanalForm::Warehouse)
		.into_iter()
		.filter_map(|(i, ci, b)| {
			let (cb, f, q) = block(s, i)?;
			let e = cb.entrance(q.seed);
			let p = f.world3(q.pad.height, vec3(e.x, 0., e.y - plan.cuts[ci].quay[b] * 0.5));
			Some((p.distance(sump) * 0.5 + p.distance(market), p))
		})
		.collect();
	quays.sort_by(|a, b| a.0.total_cmp(&b.0));
	let quay = quays.first().map(|q| q.1).ok_or_else(|| anyhow::anyhow!("no working quay"))?;

	// A fringe mill within a reasonable walk of that quay.
	let mut best: Option<(f32, Vec<Vec3>)> = None;
	for (i, ci, _) in of(CanalForm::DyeWorks) {
		let Some((_, f, q)) = block(s, i) else { continue };
		let start = f.world3(q.pad.height, vec3(0., 0., CanalBlock::MILL_WALK));
		if let Some((p, _)) = g.walk(start, quay, &[]) {
			let l = length(&p);
			let loose = plan.cuts[ci].banks.contains(&Use::Loose);
			let cost = (l - 120.).abs() - if loose { 60. } else { 0. };
			if best.as_ref().is_none_or(|b| cost < b.0) {
				best = Some((cost, p));
			}
		}
	}
	let (_, to_quay) = best.ok_or_else(|| anyhow::anyhow!("no mill reaches the quay"))?;

	type Home = (f32, Vec<Vec3>, Vec<Vec3>, Vec<Vec3>, Vec<usize>);
	let mut home: Option<Home> = None;
	for form in [CanalForm::Homes, CanalForm::Frontage] {
		for (i, ci, b) in of(form) {
			if s.works.sites[i].0.center.distance(quay.xz()) > 350. {
				continue;
			}
			let Some(v) = visit(s, i, ci, b) else { continue };
			let (Some((a, _)), Some((c, used))) =
				(g.walk(quay, v[0], &[]), g.walk(v[0], market, &[]))
			else {
				continue;
			};
			let early = used.iter().any(|&k| g.kinds[k] == "high-bridge");
			let cost = length(&a) * 1.5
				+ length(&c) + if form == CanalForm::Homes { 0. } else { 80. }
				- if early { 150. } else { 0. };
			if home.as_ref().is_none_or(|h| cost < h.0) {
				home = Some((cost, a, v, c, used));
			}
		}
	}
	let (_, to_home, v, to_market, used) =
		home.ok_or_else(|| anyhow::anyhow!("no home between quay and market"))?;
	let into = vec![v[0], v[1], v[2], v[1], v[0]];
	let crossings: Vec<usize> = used
		.into_iter()
		.filter(|&k| matches!(g.kinds[k], "bridge" | "high-bridge" | "weir"))
		.collect();
	let (mut to_feeder, more) = g
		.walk(market, inside, &crossings)
		.filter(|(p, _)| length(p) < 700.)
		.or_else(|| g.walk(market, inside, &[]))
		.ok_or_else(|| anyhow::anyhow!("market does not reach the feeder"))?;
	to_feeder.extend([under, outside]);
	let mut used = crossings;
	used.extend(more.into_iter().filter(|&k| g.kinds[k].ends_with("bridge")));
	let start = quay;
	let (back, _) = g
		.walk(outside, start, &used)
		.filter(|(p, _)| length(p) < 500.)
		.or_else(|| g.walk(outside, start, &[]))
		.ok_or_else(|| anyhow::anyhow!("no way back"))?;
	Ok(vec![
		Leg { name: "mill-to-quay", path: to_quay },
		Leg { name: "quay-to-home", path: to_home },
		Leg { name: "home", path: into },
		Leg { name: "home-to-market", path: to_market },
		Leg { name: "market", path: vec![market, gate, market] },
		Leg { name: "under-feeder", path: to_feeder },
		Leg { name: "return", path: back },
	])
}

/// Assembled collision geometry of the cells near a route.
pub(super) struct Scene {
	parts: Vec<urbanization_developments::quarters::Instance>,
	origin: Vec3,
	/// Probe gently sloping legs too, as on the feeder towpath.
	pub follow_slopes: bool,
}

fn extent(p: &urbanization_developments::quarters::Instance) -> Vec3 {
	use bevy::math::Mat3;
	let m = Mat3::from_quat(p.rotation);
	(m.x_axis.abs() * p.scale.x + m.y_axis.abs() * p.scale.y + m.z_axis.abs() * p.scale.z) * 0.5
}

impl Scene {
	pub fn new(s: &Survey, path: &[Vec3]) -> Self {
		let origin = path[0];
		let near = |c: Vec2, r: f32| path.windows(2).any(|w| seg(c, w[0].xz(), w[1].xz()) < r);
		let mut cells = s.works.cells.clone();
		cells.extend(
			s.works
				.sites
				.iter()
				.map(|(q, _)| DistrictSite(q.clone(), SettlementCell::Development)),
		);
		let mut parts = vec![];
		for c in cells {
			let r = match (&c.1, c.0.kind) {
				(SettlementCell::Development, QuarterKind::Housing(Housing::Canal(b))) => {
					b.half().length() + 2.
				}
				(SettlementCell::Development, k) => k.reservation().length() + 4.,
				(SettlementCell::Connectivity(Connectivity::Waterworks(w)), _) => w.extent() + 10.,
				(SettlementCell::Connectivity(Connectivity::Avenue { path, .. }), _) => {
					path.iter().map(|p| p.xz().distance(c.0.center)).fold(0., f32::max) + 8.
				}
				_ => 130.,
			};
			if !near(c.0.center, r) {
				continue;
			}
			let t = c.transform();
			let mut q = c.generate();
			if let Some(plan) = q.hollow.take() {
				for id in plan.rooms() {
					q.parts.extend(plan.detail(id).parts);
				}
			}
			for mut p in q.parts {
				p.center = t.transform_point(p.center) - origin - Vec3::Y * 0.12;
				p.rotation = t.rotation * p.rotation;
				let e = extent(&p);
				let c = (p.center + origin).xz();
				let r = e.x.hypot(e.z) + 2.;
				if path.windows(2).any(|w| {
					let (lo, hi) = (w[0].xz().min(w[1].xz()) - r, w[0].xz().max(w[1].xz()) + r);
					c.cmpge(lo).all() && c.cmple(hi).all()
				}) {
					parts.push(p);
				}
			}
		}
		Self { parts, origin, follow_slopes: false }
	}

	/// Follow `path` over the geometry and report where it fails.
	pub fn probe(&self, path: &[Vec3]) -> Vec<String> {
		use urbanization_developments::quarters::survey::Survey as Map;
		let mut errors = vec![];
		let mut at = path[0] - self.origin;
		for w in path.windows(2) {
			let (a, b) = (w[0] - self.origin, w[1] - self.origin);
			let len = a.xz().distance(b.xz());
			// Graded roads are tilted slabs, which the probe cannot follow.
			let grade = (b.y - a.y).abs() / len.max(0.01);
			if len < 0.05
				|| (grade > 0.004 && grade < 0.2 && (b.y - a.y).abs() > 0.02 && !self.follow_slopes)
			{
				at = b;
				continue;
			}
			let chunks = (len / 60.).ceil().max(1.) as usize;
			at = at.with_x(a.x).with_z(a.z);
			if (at.y - a.y).abs() > 0.6 {
				at.y = a.y;
			}
			'chunk: for k in 0..chunks {
				let (c0, c1) = (
					a.lerp(b, k as f32 / chunks as f32),
					a.lerp(b, (k + 1) as f32 / chunks as f32),
				);
				let o = c0.midpoint(c1);
				let local: Vec<_> = self
					.parts
					.iter()
					.filter(|p| {
						let e = extent(p);
						seg(p.center.xz(), c0.xz(), c1.xz()) < e.x.hypot(e.z) + 1.5
					})
					.map(|p| {
						let mut p = *p;
						p.center -= o;
						p
					})
					.collect();
				let map = Map::new(local);
				let n = (c0.distance(c1) / 0.15).ceil().max(1.) as usize;
				for i in 0..=n {
					let on = c0.lerp(c1, i as f32 / n as f32);
					let hit = [0., 0.15, -0.15, 0.3]
						.iter()
						.find_map(|d| map.step(on.with_y(at.y + d) - o));
					match hit {
						Some(h) => at = h + o,
						None => {
							errors.push(format!(
								"{:?} -> {:?} blocked at {:?}",
								w[0],
								w[1],
								on.with_y(at.y) + self.origin
							));
							at = b;
							break 'chunk;
						}
					}
				}
			}
			if (at.y - b.y).abs() > 0.5 {
				errors.push(format!(
					"{:?} -> {:?} ended at height {}",
					w[0],
					w[1],
					at.y + self.origin.y
				));
			}
		}
		errors
	}
}

fn seg(p: Vec2, a: Vec2, b: Vec2) -> f32 {
	let d = b - a;
	let t = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0., 1.);
	p.distance(a + d * t)
}
