use super::*;

pub(in crate::quarters) fn distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
	let d = b - a;
	p.distance(a + d * ((p - a).dot(d) / d.length_squared()).clamp(0., 1.))
}

// Project lots and lanes onto both pairs of axes. A setback from the
// corners alone would miss long stairs crossing a narrow service court.
#[derive(Clone, Copy)]
struct Strip {
	p: Vec2,
	dir: Vec2,
	half: Vec2,
}
impl Strip {
	fn between(a: Vec2, b: Vec2, width: f32) -> Self {
		Self { p: a.midpoint(b), dir: (b - a).normalize(), half: vec2(a.distance(b) * 0.5, width) }
	}
	fn hits(self, b: Self) -> bool {
		let reach =
			|a: Self, d: Vec2| a.dir.dot(d).abs() * a.half.x + a.dir.perp_dot(d).abs() * a.half.y;
		[self.dir, self.dir.perp(), b.dir, b.dir.perp()]
			.into_iter()
			.all(|d| (self.p - b.p).dot(d).abs() < reach(self, d) + reach(b, d))
	}
}

pub(super) fn connect(
	plan: &mut HollowPlan,
	market: &OldCityMarket,
	ground: &mut impl SiteGround,
	shrine: Option<Vec2>,
	tradition: MarketTradition,
) -> Option<()> {
	let mut closed: Vec<_> = plan
		.homes
		.iter()
		.map(|h| Strip {
			p: h.at.xz(),
			dir: h.axis().xz(),
			half: vec2(h.b, h.a) + Vec2::splat(0.22),
		})
		.collect();
	let east = tradition == MarketTradition::Ridge;
	for road in market.corridors() {
		let (a, b) = (road.path[0], road.path[5]);
		let mid = a.midpoint(b);
		closed.push(Strip::between(a, b, road.half_width + 0.36));
		// The original Confluence leaves the lamp strings open to the sky.
		if tradition == MarketTradition::Confluence {
			continue;
		}
		let mut pair = [None; 2];
		for id in plan.rooms() {
			let h = plan.home(id);
			if east && !h.raised {
				continue;
			}
			let d = h.at.xz() - mid;
			// Match the original landing, including the small shop skew.
			if (d.length() - h.b - road.half_width - 0.51).abs() < 0.15
				&& d.normalize().dot(h.axis().xz()) > 0.997
				&& d.dot((a - b).normalize()).abs() < 0.01
			{
				pair[usize::from(d.perp_dot(a - b) > 0.)] = Some(id);
			}
		}
		if let [Some(l), Some(r)] = pair {
			plan.homes[l.0 as usize].bridge = Some(r);
			plan.homes[r.0 as usize].bridge = Some(l);
		}
	}
	for n in &market.nodes {
		closed.push(Strip { p: n.position, dir: Vec2::X, half: n.terrace.footprint * 0.5 });
	}
	if let Some(p) = shrine {
		closed.push(Strip { p, dir: Vec2::X, half: Vec2::splat(9.) });
	}
	let homes = plan.homes.len();
	for i in 0..homes {
		let h = plan.homes[i];
		let a = h.back().xz();
		let dir = h.axis().xz();
		for depth in [4.2, 3.1, 2.1, 1.65] {
			let b = a + dir * depth;
			let court = Strip::between(a + dir * 0.24, b, 1.28);
			if closed.iter().any(|&s| court.hits(s)) {
				continue;
			}
			let mut dry = true;
			for t in [0.25, 0.5, 0.75, 1.] {
				for u in [-1.22, 0., 1.22] {
					let p = a.lerp(b, t) + dir.perp() * u;
					let delta = h.back().y - ground.height_at(p.x, p.y)?;
					let max_height = if h.raised { 5.6 } else { 3.7 };
					dry &= (0.035..max_height).contains(&delta);
				}
			}
			if dry {
				plan.homes[i].court = depth;
				closed.push(court);
				break;
			}
		}
	}
	// Link facing yards only if the full width clears streets, terraces,
	// third-party lots and other alleys. One service entrance per yard.
	let mut joins = Vec::new();
	for (i, h) in plan.homes.iter().enumerate() {
		if h.court == 0. {
			continue;
		}
		for (j, g) in plan.homes[..i].iter().enumerate() {
			if g.court == 0. {
				continue;
			}
			let delta = g.outlet() - h.outlet();
			let length = delta.xz().length();
			let dir = delta.xz().normalize_or_zero();
			if (2.4..10.).contains(&length)
				&& delta.y.abs() <= 0.26 * (length - 1.)
				&& dir.dot(h.axis().xz()) > 0.85
				&& dir.dot(g.axis().xz()) < -0.85
			{
				joins.push((length, i, j))
			}
		}
	}
	joins.sort_by(|a, b| a.0.total_cmp(&b.0));
	for (length, i, j) in joins {
		let (h, g) = (plan.homes[i], plan.homes[j]);
		if h.alley.is_some() || g.alley.is_some() {
			continue;
		}
		let (a, b) = (h.outlet(), g.outlet());
		let path = Strip::between(a.xz(), b.xz(), 0.74);
		if closed.iter().any(|&s| {
			s.p.distance(h.yard().xz()) > 0.13 && s.p.distance(g.yard().xz()) > 0.13 && path.hits(s)
		}) {
			continue;
		}
		let mut clear = true;
		for k in 0..=(length * 2.).ceil() as usize {
			let p = a.lerp(b, k as f32 / (length * 2.).ceil());
			clear &= ground.height_at(p.x, p.z)? < p.y - 0.02;
		}
		if clear {
			plan.homes[i].alley = Some(Exit::Court(HollowRoom(j as u8)));
			plan.homes[j].alley = Some(Exit::Court(HollowRoom(i as u8)));
			closed.push(path);
		}
	}
	// A back door can return to a different junction. Stop the rail
	// before the public landing and approach from a vacant sector.
	let road_start = homes;
	let node_start = homes + market.edges.len();
	for h in &mut plan.homes {
		if h.court == 0. || h.alley.is_some() {
			continue;
		}
		let a = h.outlet();
		for (index, n) in market.nodes.iter().enumerate() {
			let b = v(n.position.x, n.elevation + crate::MARKET_PLATFORM_HEIGHT, n.position.y);
			let delta = b - a;
			let len = delta.xz().length();
			let grade = if h.raised { 0.42 } else { 0.28 };
			if !(3.7..10.).contains(&len) || delta.y.abs() > (len - 2.1) * grade {
				continue;
			}
			let dir = delta.xz() / len;
			if dir.dot(h.axis().xz()) < 0.85 {
				continue;
			}
			let path = Strip::between(a.xz(), n.position, 0.77);
			if closed.iter().enumerate().any(|(i, &s)| {
				if i == node_start + index || s.p.distance(h.yard().xz()) < 0.13 {
					return false;
				}
				if (road_start..node_start).contains(&i) {
					let edge = &market.edges[i - road_start];
					if edge.from == index || edge.to == index {
						let other = market.nodes
							[if edge.from == index { edge.to } else { edge.from }]
						.position;
						return (n.position - other).normalize().dot(dir) > 0.24;
					}
				}
				path.hits(s)
			}) {
				continue;
			}
			let steps = (len * 2.).ceil();
			let mut clear = true;
			for i in 0..=steps as usize {
				let point = a.lerp(b, i as f32 / steps);
				clear &= ground.height_at(point.x, point.z)? < point.y - 0.02;
			}
			if clear {
				h.alley = Some(Exit::Street(b));
				closed.push(path);
				break;
			}
		}
	}
	Some(())
}

pub(super) fn build(q: &mut Quarter, plan: &HollowPlan) {
	for id in plan.rooms() {
		let h = plan.home(id);
		if let Some(to) = h.bridge.filter(|k| k.0 > id.0) {
			let other = plan.home(to);
			if h.raised {
				ridge::crossing(q, h.front(), other.front(), plan.hash(id));
			} else {
				span(q, h.front(), other.front(), 0., 0., true, plan.hash(id).unit(311));
			}
		}
		if let Some(Exit::Street(b)) = h.alley {
			span(q, h.outlet(), b, 0.47, 1.6, false, 0.);
		}
		if let Some(Exit::Court(to)) = h.alley {
			if to.0 <= id.0 {
				continue;
			}
			let g = plan.home(to);
			span(q, h.outlet(), g.outlet(), 0.47, 0.47, false, 0.);
		}
	}
}

pub(super) fn span(q: &mut Quarter, a: Vec3, b: Vec3, apron: f32, exit: f32, upper: bool, u: f32) {
	let delta = b - a;
	let len = delta.xz().length();
	q.section(a, delta.x.atan2(delta.z), |q| {
		let w = if upper { 0.92 } else { 0.68 };
		let n = (delta.y.abs() / 0.18).ceil().max(1.) + 1.;
		let space = (len - apron - exit) / n;
		for i in 0..n as usize {
			let l = if i == 0 { -0.12 } else { apron + space * i as f32 };
			let r = if i + 1 == n as usize { len + 0.12 } else { apron + space * (i + 1) as f32 };
			let y = delta.y * i as f32 / (n - 1.);
			q.block(
				v(0., y - 0.106, (l + r) * 0.5),
				v(w * 2., 0.21, r - l + 0.01),
				if upper { WOOD } else { flagstone(0xad8369) },
			);
		}
		for s in [-1., 1.] {
			let x = s * (w - 0.07);
			let inset = if upper { 0.33 } else { 0.07 };
			let start = v(x, 0., apron + inset);
			let end = v(x, delta.y, len - exit - inset);
			for (height, t, mat) in [(-0.18, 0.27, INK), (0.42, 0.29, JADE), (1.01, 0.073, GOLD)] {
				q.beam(start + Vec3::Y * height, end + Vec3::Y * height, t, mat);
			}
			for i in 0..=4 {
				let foot = start.lerp(end, i as f32 * 0.25);
				q.beam(foot, foot + Vec3::Y, 0.071, DARK);
			}
			if upper {
				let mid = start.midpoint(end);
				q.beam(start - Vec3::Y * 0.18, end - Vec3::Y * 0.18, 0.12, GOLD);
				if u > 0.45 {
					for foot in [start, end] {
						q.beam(foot, foot + Vec3::Y * 3., 0.09, INK)
					}
					let left = start + Vec3::Y * 3.;
					let right = end + Vec3::Y * 3.;
					q.beam(left, right, 0.092, GOLD);
					q.instance(
						Form::Sail(0),
						mid + Vec3::Y * 3.,
						v(0.89, 0.58, len - 0.13),
						Quat::from_rotation_x(-delta.y.atan2(len)),
						if s < 0. { SILK } else { Finish::Brocade.tint(0xb54831) },
					);
				}
			}
		}
		if upper {
			let mid = v(0., delta.y * 0.5, len * 0.5);
			q.block(mid - Vec3::Y * 0.25, v(0.28, 0.09, len - 0.35), INK);
			q.block(mid - Vec3::Y * 0.31, v(0.09, 0.04, len - 0.41), AMBER);
			q.light(mid - Vec3::Y * 0.44, 0xffbc71, 260., 4.);
		}
	})
}
