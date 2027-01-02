//! Measure the natural watercourse before any earthwork is planned.
use super::*;
use std::collections::HashMap;

const CELL: f32 = 8.;

/// Cached samples of the untouched ground and its open water.
pub(super) struct Land<'a, S: SiteGround> {
	ground: &'a mut S,
	cache: HashMap<(i32, i32), (f32, f32)>,
	/// Stretches of the natural channel filled in by the city, with the
	/// level of the fill.
	pub reclaimed: Vec<(Strip, f32)>,
	pub bounds: Rect,
}

impl<'a, S: SiteGround> Land<'a, S> {
	pub fn new(ground: &'a mut S, bounds: Rect) -> Self {
		Self { ground, cache: HashMap::new(), bounds, reclaimed: vec![] }
	}

	fn node(&mut self, i: i32, j: i32) -> (f32, f32) {
		if let Some(&s) = self.cache.get(&(i, j)) {
			return s;
		}
		let (x, z) = (i as f32 * CELL, j as f32 * CELL);
		let h = self.ground.height_at(x, z).filter(|h| h.is_finite()).unwrap_or(f32::NAN);
		let w = self.ground.water_surface_at(x, z).unwrap_or(f32::NAN);
		self.cache.insert((i, j), (h, w));
		(h, w)
	}

	/// Bilinear ground height on an 8 m lattice.
	pub fn height(&mut self, p: Vec2) -> Option<f32> {
		if let Some(y) = self.fill(p) {
			return Some(y);
		}
		let g = p / CELL;
		let (i, j) = (g.x.floor() as i32, g.y.floor() as i32);
		let (u, v) = (g.x - i as f32, g.y - j as f32);
		let a = self.node(i, j).0;
		let b = self.node(i + 1, j).0;
		let c = self.node(i, j + 1).0;
		let d = self.node(i + 1, j + 1).0;
		let h = (a + (b - a) * u) * (1. - v) + (c + (d - c) * u) * v;
		h.is_finite().then_some(h)
	}

	fn fill(&self, p: Vec2) -> Option<f32> {
		self.reclaimed
			.iter()
			.find(|(s, _)| {
				let d = p - s.p;
				d.dot(s.dir).abs() <= s.half.x && d.dot(s.dir.perp()).abs() <= s.half.y
			})
			.map(|(_, y)| *y)
	}

	pub fn water(&mut self, p: Vec2) -> Option<f32> {
		self.ground.water_surface_at(p.x, p.y).filter(|w| w.is_finite())
	}

	/// Coarse wetness from the nearest lattice node.
	pub fn wet(&mut self, p: Vec2) -> Option<f32> {
		if self.fill(p).is_some() {
			return None;
		}
		let g = (p / CELL).round();
		let w = self.node(g.x as i32, g.y as i32).1;
		w.is_finite().then_some(w)
	}

	/// Lowest and highest ground under a footprint, and any water found.
	pub fn survey(&mut self, s: Strip) -> Option<(f32, f32, Option<f32>)> {
		let nx = (s.half.x / 8.).ceil().max(1.) as i32;
		let nz = (s.half.y / 8.).ceil().max(1.) as i32;
		let (mut lo, mut hi, mut wet) = (f32::INFINITY, f32::NEG_INFINITY, None::<f32>);
		for i in -nx..=nx {
			for j in -nz..=nz {
				let p = s.p
					+ s.dir * (s.half.x * i as f32 / nx as f32)
					+ s.dir.perp() * (s.half.y * j as f32 / nz as f32);
				let h = self.height(p)?;
				lo = lo.min(h);
				hi = hi.max(h);
				if let Some(w) = self.wet(p) {
					wet = Some(wet.map_or(w, |o| o.max(w)));
				}
			}
		}
		Some((lo, hi, wet))
	}
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Station {
	pub at: Vec2,
	pub level: f32,
	pub half: f32,
}

/// Centerline of the measured river, ordered downstream.
#[derive(Clone, Debug)]
pub(super) struct River {
	pub stations: Vec<Station>,
	pub along: Vec<f32>,
}

const STEP: f32 = 20.;
const MAX_HALF: f32 = 90.;

impl River {
	/// Distance from `p` along `dir` to the first dry sample.
	fn shore<S: SiteGround>(land: &mut Land<S>, p: Vec2, dir: Vec2, limit: f32) -> Option<f32> {
		let mut d = 0.;
		while d < limit {
			d += 3.;
			if land.water(p + dir * d).is_none() {
				let (mut lo, mut hi) = (d - 3., d);
				for _ in 0..4 {
					let m = (lo + hi) * 0.5;
					if land.water(p + dir * m).is_some() {
						lo = m;
					} else {
						hi = m;
					}
				}
				return Some((lo + hi) * 0.5);
			}
		}
		None
	}

	fn section<S: SiteGround>(land: &mut Land<S>, p: Vec2, dir: Vec2) -> Option<Station> {
		let n = dir.perp();
		let l = Self::shore(land, p, n, MAX_HALF * 2.)?;
		let r = Self::shore(land, p, -n, MAX_HALF * 2.)?;
		let at = p + n * (l - r) * 0.5;
		let level = land.water(at).or_else(|| land.water(p))?;
		Some(Station { at, level, half: (l + r) * 0.5 })
	}

	fn nearest_water<S: SiteGround>(land: &mut Land<S>, c: Vec2) -> Option<Vec2> {
		for ring in 0..30 {
			let r = ring as f32 * 10.;
			let n = (ring * 6).max(1);
			for k in 0..n {
				let p = c + Vec2::from_angle(k as f32 / n as f32 * std::f32::consts::TAU) * r;
				if land.water(p).is_some() {
					return Some(p);
				}
			}
		}
		None
	}

	fn follow<S: SiteGround>(
		land: &mut Land<S>,
		start: Vec2,
		mut dir: Vec2,
		reach: f32,
	) -> Vec<Station> {
		let mut out: Vec<Station> = vec![];
		let mut p = start;
		let inner = land.bounds.inflate(-60.);
		for _ in 0..(reach / STEP) as usize {
			let mut next = None;
			for turn in [0., 0.25, -0.25, 0.5, -0.5, 0.8, -0.8] {
				let d = Vec2::from_angle(turn).rotate(dir);
				let q = p + d * STEP;
				if inner.contains(q) && land.water(q).is_some() {
					if let Some(s) = Self::section(land, q, d) {
						next = Some(s);
						break;
					}
				}
			}
			let Some(s) = next else { break };
			let heading = (s.at - p).normalize_or(dir);
			dir = (dir * 0.6 + heading * 0.4).normalize_or(dir);
			p = s.at;
			out.push(s);
		}
		out
	}

	pub fn trace<S: SiteGround>(land: &mut Land<S>, center: Vec2, reach: f32) -> Option<Self> {
		let seed = Self::nearest_water(land, center)?;
		// The narrowest chord through the seed crosses the channel.
		let mut best: Option<(f32, Vec2)> = None;
		for k in 0..12 {
			let d = Vec2::from_angle(k as f32 / 12. * std::f32::consts::PI);
			if let Some(s) = Self::section(land, seed, d) {
				if best.is_none_or(|(h, _)| s.half < h) {
					best = Some((s.half, d));
				}
			}
		}
		let (_, dir) = best?;
		let mid = Self::section(land, seed, dir)?;
		let mut stations = Self::follow(land, mid.at, -dir, reach);
		stations.reverse();
		stations.push(mid);
		stations.extend(Self::follow(land, mid.at, dir, reach));
		if stations.len() < 20 {
			return None;
		}
		let n = stations.len();
		let avg = |r: &[Station]| r.iter().map(|s| s.level).sum::<f32>() / r.len() as f32;
		if avg(&stations[..5]) < avg(&stations[n - 5..]) {
			stations.reverse();
		}
		// Smooth the centerline without leaving the channel.
		for _ in 0..3 {
			let prev = stations.clone();
			for i in 1..n - 1 {
				stations[i].at = (prev[i - 1].at + prev[i].at * 2. + prev[i + 1].at) * 0.25;
			}
		}
		let mut along = vec![0.];
		for i in 1..n {
			along.push(along[i - 1] + stations[i].at.distance(stations[i - 1].at));
		}
		Some(Self { stations, along })
	}

	pub fn length(&self) -> f32 {
		self.along.last().copied().unwrap_or(0.)
	}

	pub fn at(&self, d: f32) -> Station {
		let d = d.clamp(0., self.length());
		let i = self.along.partition_point(|&a| a < d).clamp(1, self.along.len() - 1);
		let (a, b) = (self.stations[i - 1], self.stations[i]);
		let t =
			((d - self.along[i - 1]) / (self.along[i] - self.along[i - 1]).max(1e-3)).clamp(0., 1.);
		Station {
			at: a.at.lerp(b.at, t),
			level: a.level + (b.level - a.level) * t,
			half: a.half + (b.half - a.half) * t,
		}
	}

	pub fn dir(&self, d: f32, window: f32) -> Vec2 {
		(self.at(d + window).at - self.at(d - window).at).normalize_or(Vec2::Y)
	}

	pub fn nearest(&self, p: Vec2) -> f32 {
		let i = (0..self.stations.len())
			.min_by(|&a, &b| {
				self.stations[a]
					.at
					.distance_squared(p)
					.total_cmp(&self.stations[b].at.distance_squared(p))
			})
			.unwrap_or(0);
		self.along[i]
	}
}
