//! A hillside souk grows from a connected walk. Choose junctions first,
//! join across easy grades, then fit shops to the remaining street frontage.
use super::*;
use bevy_math::{vec2, vec3};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Slab {
	pub center: Vec3,
	pub size: Vec3,
	pub yaw: f32,
}

fn slab(at: Vec2, top: f32, bottom: f32, size: Vec2, yaw: f32) -> Slab {
	Slab {
		center: vec3(at.x, (top + bottom) * 0.5, at.y),
		size: vec3(size.x, top - bottom, size.y),
		yaw,
	}
}

#[derive(Clone, Copy)]
struct Lot {
	p: Vec2,
	front: Vec2,
	half: Vec2,
}
impl Lot {
	fn overlaps(self, b: Self) -> bool {
		let reach = |lot: Self, n: Vec2| {
			lot.front.dot(n).abs() * lot.half.x + lot.front.perp_dot(n).abs() * lot.half.y
		};
		[self.front, self.front.perp(), b.front, b.front.perp()]
			.into_iter()
			.all(|n| (self.p - b.p).dot(n).abs() < reach(self, n) + reach(b, n))
	}
}

#[derive(Clone, Copy)]
struct Link {
	a: usize,
	b: usize,
	cost: f32,
}

fn links(points: &[Vec2], levels: &[f32], h: SeededHash) -> Vec<Link> {
	let mut candidates = Vec::new();
	for (a, &p) in points.iter().enumerate() {
		for b in 0..a {
			let distance = p.distance(points[b]);
			let rise = (levels[a] - levels[b]).abs();
			if distance < 17. && rise < 0.29 * distance {
				let cost = distance * (1. + 0.26 * h.unit((a * 64 + b) as u32)) + rise * 2.6;
				candidates.push(Link { a, b, cost });
			}
		}
	}
	candidates.sort_by(|a, b| a.cost.total_cmp(&b.cost));
	let mut seen = vec![false; points.len()];
	seen[0] = true;
	let mut chosen = Vec::new();
	let mut degree = vec![0; points.len()];
	let compatible = |e: Link, other: &Link| {
		let a = points[e.a];
		let b = points[e.b];
		let c = points[other.a];
		let d = points[other.b];
		for (p, q) in [(a, b), (b, a)] {
			for (u, v) in [(c, d), (d, c)] {
				if p == u {
					return (q - p).normalize().dot((v - u).normalize()) < 0.64;
				}
			}
		}
		let apart = |a: Vec2, b: Vec2, p: Vec2, q: Vec2| {
			(a - b).perp_dot(p - b) * (a - b).perp_dot(q - b) > 0.
		};
		apart(a, b, c, d) || apart(c, d, a, b)
	};
	// Grow from the central landing. No isolated fragments on a steep bank.
	loop {
		let Some(&e) = candidates
			.iter()
			.find(|e| seen[e.a] != seen[e.b] && chosen.iter().all(|other| compatible(**e, other)))
		else {
			break;
		};
		seen[e.a] = true;
		seen[e.b] = true;
		degree[e.a] += 1;
		degree[e.b] += 1;
		chosen.push(e);
	}
	// Shortcuts close courts. Leave some blind passages for workshops.
	let mut budget = chosen.len() / 5;
	for e in candidates {
		if budget == 0 {
			break;
		}
		if seen[e.a]
			&& seen[e.b]
			&& degree[e.a] < 3
			&& degree[e.b] < 3
			&& chosen.iter().all(|other| compatible(e, other))
		{
			chosen.push(e);
			degree[e.a] += 1;
			degree[e.b] += 1;
			budget -= 1;
		}
	}
	chosen
}

const APRON: PadParams = PadParams { berm: 0.15, ease: 2.4, round: 0.2 };

fn height(ground: &mut impl SiteGround, p: Vec2) -> Option<f32> {
	ground.height_at(p.x, p.y)
}

pub(crate) fn plan(
	ground: &mut impl SiteGround,
	center: Vec2,
	seed: u32,
) -> Option<(OldCityMarket, Vec<PadPlan>)> {
	layout(ground, center, seed, false)
}

pub(crate) const FLIGHT_HALF_WIDTH: f32 = 1.04;

pub(crate) fn layout(
	ground: &mut impl SiteGround,
	center: Vec2,
	seed: u32,
	hollow: bool,
) -> Option<(OldCityMarket, Vec<PadPlan>)> {
	let across = height(ground, center + Vec2::X * 32.)? - height(ground, center - Vec2::X * 32.)?;
	let along = height(ground, center + Vec2::Y * 32.)? - height(ground, center - Vec2::Y * 32.)?;
	// Keep the existing stair streets on a simple, north-rising grade.
	if (across.abs() < 3. && along > 0.) || across.hypot(along) < 3.5 {
		return None;
	}
	let h = SeededHash::new(seed);
	let mut points = vec![center];
	let radius = vec2(39., 35.);
	for i in 0..650 {
		let r = vec2(h.unit(i * 2 + 500), h.unit(i * 2 + 501)) * 2. - Vec2::ONE;
		let p = center + r * radius;
		if r.length_squared() < 1. && points.iter().all(|q| q.distance_squared(p) > 9.25 * 9.25) {
			points.push(p);
		}
		if points.len() >= 38 {
			break;
		}
	}
	let levels: Vec<_> = points
		.iter()
		.map(|&p| {
			let mut high = height(ground, p)?;
			for delta in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
				high = high.max(height(ground, p + delta * 2.)?);
			}
			Some(high + 0.32)
		})
		.collect::<Option<_>>()?;
	let edges = links(&points, &levels, h);
	let mut nodes = Vec::new();
	let mut index = vec![None; points.len()];
	let mut pads = Vec::new();

	let mut low = f32::INFINITY;
	let mut high = f32::NEG_INFINITY;
	for (i, &position) in points.iter().enumerate() {
		let degree = edges.iter().filter(|e| e.a == i || e.b == i).count();
		if degree == 0 {
			continue;
		}
		index[i] = Some(nodes.len());
		let elevation = levels[i] - MARKET_PLATFORM_HEIGHT;
		low = low.min(elevation);
		high = high.max(elevation);
		let footprint = Vec2::splat(if degree >= 3 { 4.65 } else { 3.55 });
		let mut building = OldCityMarketTerrace::new(position, footprint, elevation);
		building.base = elevation - 1.7;
		let terrace = PlacedBuilding {
			center_xz: position,
			yaw: 0.,
			footprint,
			ground_height: elevation,
			building,
		};
		nodes.push(OldCityMarketSite {
			position,
			elevation,
			tier: OldCityMarketTier::Sparse,
			terrace,
			buildings: Vec::new(),
			hall: None,
			lot: None,
		});
		pads.push(PadPlan::building_skirt(position, footprint * 0.5, 0., elevation - 0.25, APRON));
	}
	if nodes.len() < 23 || high - low < 3. {
		return None;
	}
	let mut routes = Vec::new();
	let mut occupied = Vec::new();
	for &Link { a, b, .. } in &edges {
		let (p, q) = (points[a], points[b]);
		let width = 1.43 + 0.44 * h.unit(2048 + (a * 64 + b) as u32);
		let delta = q - p;
		let len = delta.length();
		let dir = delta / len;

		let mid = p.midpoint(q);
		let (y, z) = (levels[a], levels[b]);
		let landing = ((y + z) * 0.5).max(height(ground, mid)? + 0.32);
		let floor = &mut nodes[index[a]?].terrace.building.paving;
		let route = pave(floor, p, q, [y, landing, z], width, hollow)?;
		pads.push(PadPlan::graded_polyline(
			&[p, mid, q],
			&[y - 0.7, landing - 0.7, z - 0.7],
			width,
			APRON,
		));
		occupied.push(Lot { p: mid, front: dir, half: vec2(len * 0.5 + 0.6, width * 0.82) });
		routes.push(DevelopmentEdge::new(index[a]?, index[b]?, route));
	}
	fit_shops(ground, seed, &routes, &mut nodes, &mut occupied, &mut pads, hollow)?;
	let extent = vec2(49., 45.);
	let bounds = Aabb3d::from_min_max(
		vec3(center.x - extent.x, low - 3., center.y - extent.y),
		vec3(center.x + extent.x, high + 10., center.y + extent.y),
	);
	let market = OldCityMarket::new(bounds, nodes, routes);
	if market.stall_count() < 18 || pads.iter().any(|p| ground.hydro_overlaps(p)) {
		return None;
	}
	Some((market, pads))
}

// Two flights share one horizontal shop landing. Do not fit tiny treads
// to rescue a route whose intermediate sample exceeds the grade budget.
fn pave(
	floor: &mut Vec<Slab>,
	p: Vec2,
	q: Vec2,
	[y, landing, z]: [f32; 3],
	width: f32,
	hollow: bool,
) -> Option<OldCityMarketCorridor> {
	let len = p.distance(q);
	let dir = (q - p) / len;
	let yaw = dir.x.atan2(dir.y);
	let mut path = vec![p];
	let mut heights = vec![y];
	let apron = 1.55;
	// On a steep occupied street the walker can hit two risers at once.
	// Borrow space from the landing, keeping its centre at the shop door.
	// Leave the original 18 cm risers and full landing on ordinary grades.
	let rise = (landing - y).abs().max((landing - z).abs());
	let run = len * 0.5 - apron;
	let steep = hollow && run - 1.28 < (rise / 0.18).ceil() * 0.35;
	let riser = if steep { 0.197 } else { 0.18 };
	let half = if steep { (run - (rise / riser).ceil() * 0.35).clamp(0.52, 1.28) } else { 1.28 };
	let bottom = y.min(z) - 2.;

	let mut span = |l: f32, r: f32, top: f32| {
		floor.push(slab(
			p + dir * ((l + r) * 0.5),
			top,
			bottom,
			// At a fork the inside corner of a full-width tread can
			// cover the opposite flight. Keep the central shop landing wide.
			vec2(
				if hollow && (l >= len * 0.5 + half - 0.01 || r <= len * 0.5 - half + 0.01) {
					FLIGHT_HALF_WIDTH * 2.
				} else {
					width * 2.
				},
				r - l + 0.012,
			),
			yaw,
		))
	};
	span(0., apron, y - 0.012);
	span(len - apron, len, z - 0.012);
	span(len * 0.5 - half, len * 0.5 + half, landing);
	for (l, r, from, to) in
		[(apron, len * 0.5 - half, y, landing), (len * 0.5 + half, len - apron, landing, z)]
	{
		let n = ((to - from).abs() / riser).ceil().max(1.);
		if (r - l) / n < 0.225 {
			return None;
		}
		for k in 0..n as usize {
			let t = k as f32 / n;
			let u = (k + 1) as f32 / n;
			span(
				l + (r - l) * t,
				l + (r - l) * u,
				from + (to - from) * if to > from { u } else { t },
			);
		}
		path.extend([p + dir * l, p + dir * r]);
		heights.extend([from, to]);
	}
	path.push(q);
	heights.push(z);

	Some(OldCityMarketCorridor { path, levels: heights, half_width: width })
}

fn fit_shops(
	ground: &mut impl SiteGround,
	seed: u32,
	routes: &[DevelopmentEdge<OldCityMarketCorridor>],
	nodes: &mut [OldCityMarketSite],
	occupied: &mut Vec<Lot>,
	pads: &mut Vec<PadPlan>,
	hollow: bool,
) -> Option<()> {
	// A door opens onto a level landing. Test both sides against every
	// route and the actual rotated envelopes of previously accepted shops.
	for (i, e) in routes.iter().enumerate() {
		let route = &e.payload;
		let mid = route.path[2].midpoint(route.path[3]);
		let dir = (route.path[3] - route.path[2]).normalize();
		let y = route.levels[2];
		for (side, sign) in [-1., 1.].into_iter().enumerate() {
			let key = SeededHash::new(seed.wrapping_add((i * 2 + side + 1) as u32 * 7919));
			let away = dir.perp() * sign;
			let yaw = away.x.atan2(away.y) + (key.unit(4) - 0.5) * 0.135;
			let front = vec2(yaw.cos(), -yaw.sin());
			let footprint = vec2(4.4 + key.unit(2) * 1.86, 4.1 + key.unit(3) * 1.2);
			let at =
				mid + away * (route.half_width + 0.37 + key.unit(5) * 0.28 + footprint.y * 0.5);
			let lot = Lot { p: at, front, half: footprint * 0.5 + Vec2::splat(0.31) };
			if occupied.iter().any(|other| other.overlaps(lot)) {
				continue;
			}
			let mut highest = y;
			let mut lowest = y;
			for x in [-0.5, 0., 0.5] {
				for z in [-0.5, 0., 0.5] {
					let sample = height(
						ground,
						at + front * x * footprint.x + front.perp() * z * footprint.y,
					)?;
					highest = highest.max(sample + 0.12);
					lowest = lowest.min(sample);
				}
			}
			if highest - y > 0.72 || y - lowest > 2.8 {
				continue;
			}
			let building = fit_shepherds_building_for_role(
				ShepherdsBuildingKind::Hut,
				at,
				yaw,
				footprint,
				highest,
				key,
				NoiseParams { seed: key.seed as i32, ..NoiseParams::default() },
				DevelopmentFinishRole::OldCityMarket,
			)?;
			pads.push(PadPlan::building_skirt(at, footprint * 0.5, yaw, highest - 0.6, APRON));
			let node = &mut nodes[e.from];
			let floor = &mut node.terrace.building.paving;
			floor.push(slab(at, highest, lowest - 0.9, footprint + Vec2::splat(0.25), yaw));
			// Continue the footing under the projecting display bays, right
			// down to the same bearing level as the main foundation.
			let wing = (footprint.x - 2.34) * 0.5;
			for side in [-1., 1.] {
				let center = at - front.perp() * (footprint.y * 0.5 + 0.22)
					+ front * side * (1.17 + wing * 0.5);
				floor.push(slab(center, highest - 0.12, lowest - 0.9, vec2(wing, 0.82), yaw));
			}
			let n = ((highest - y) / 0.18).ceil().max(1.);
			for j in 0..n as usize {
				let u = (j + 1) as f32 / n;
				// Preserve the top landing. Give a rising street at least a full
				// stride per step so two risers cannot block the same footfall.
				let depth = (0.84_f32 / n).max(if hollow { 0.365 } else { 0. });
				let step =
					at - front.perp() * (footprint.y * 0.5 + n * depth - (j as f32 + 0.5) * depth);
				floor.push(slab(
					step,
					y + (highest - y) * u + 0.012,
					lowest - 0.9,
					vec2(2.34, depth + 0.01),
					yaw,
				));
			}
			node.buildings.push(building);
			occupied.push(lot);
		}
	}

	Some(())
}

#[cfg(test)]
mod tests {
	use super::*;
	struct Ridge {
		slope: Vec2,
		wet: bool,
	}
	impl SiteGround for Ridge {
		fn height_at(&mut self, x: f32, z: f32) -> Option<f32> {
			Some(80. + self.slope.dot(vec2(x, z)))
		}
		fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
			self.wet
		}
	}
	#[test]
	fn hillside_connects_shops_and_follows_the_local_grade() -> anyhow::Result<()> {
		let mut ridge = Ridge { slope: vec2(-0.115, 0.07), wet: false };
		let cell = Aabb3d::from_min_max(Vec3::splat(-150.), Vec3::splat(150.));
		for seed in [0, 1, 17, 73, 97, u32::MAX] {
			let (m, pads) = OldCityMarket::plan(&mut ridge, cell, seed)
				.ok_or_else(|| anyhow::anyhow!("missing hillside for seed {seed}"))?;
			assert_eq!(pads.len(), m.nodes.len() + m.edges.len() + m.stall_count());
			let mut seen = vec![false; m.nodes.len()];
			seen[0] = true;
			for e in &m.edges {
				// The spanning walk precedes extra closures.
				assert!(seen[e.from] || seen[e.to]);
				seen[e.from] = true;
				seen[e.to] = true;
				let road = &e.payload;
				assert_eq!(road.path.len(), road.levels.len());
				for (k, id) in [(0, e.from), (5, e.to)] {
					let pos = m.nodes[id].position;
					assert_eq!(road.path[k], pos);
					let y = ridge.height_at(pos.x, pos.y).unwrap_or_default();
					assert!((0.3..0.65).contains(&(road.levels[k] - y)));
				}
			}
			assert!(seen.iter().all(|&v| v));
			assert!(m.edges.len() > m.nodes.len());
			assert!(
				(0..m.nodes.len()).any(|i| m.edges.iter().filter(|e| e.connects(i)).count() >= 3)
			);
			let lots: Vec<_> = m
				.buildings()
				.map(|b| Lot {
					p: b.center_xz,
					front: vec2(b.yaw.cos(), -b.yaw.sin()),
					half: b.footprint * 0.5,
				})
				.collect();
			let mut headings = [false; 12];
			for (i, &lot) in lots.iter().enumerate() {
				assert!(!lots[..i].iter().any(|&other| lot.overlaps(other)));
				let angle = lot.front.to_angle().rem_euclid(std::f32::consts::PI);
				headings[(angle * 12. / std::f32::consts::PI) as usize % 12] = true;
				for road in m.corridors() {
					let d = road.path[5] - road.path[0];
					assert!(!lot.overlaps(Lot {
						p: road.path[0] + 0.5 * d,
						front: d.normalize(),
						half: vec2(d.length() * 0.5, 1.1)
					}));
				}
			}
			assert!(headings.iter().filter(|&&b| b).count() >= 6);
		}
		Ok(())
	}
	#[test]
	fn grades_change_the_network_and_water_vetoes_it() -> anyhow::Result<()> {
		let mut ridge = Ridge { slope: vec2(0.12, 0.), wet: false };
		let (east, _) =
			plan(&mut ridge, Vec2::ZERO, 73).ok_or_else(|| anyhow::anyhow!("missing east"))?;
		ridge.slope = vec2(0., -0.12);
		let (south, _) =
			plan(&mut ridge, Vec2::ZERO, 73).ok_or_else(|| anyhow::anyhow!("missing south"))?;
		let segments = |m: &OldCityMarket| {
			m.edges
				.iter()
				.map(|e| (e.from, e.to))
				.collect::<std::collections::BTreeSet<_>>()
		};
		assert_ne!(segments(&east), segments(&south));
		ridge.wet = true;
		assert!(plan(&mut ridge, Vec2::ZERO, 73).is_none());
		Ok(())
	}
}
