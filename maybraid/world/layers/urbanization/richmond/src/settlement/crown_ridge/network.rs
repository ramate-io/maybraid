//! Route finding over the height field and grading of the found lines.
use super::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const GRID: f32 = 10.;
const M: usize = 197;

/// Occupancy raster used while routing.
pub(super) struct Raster {
	blocked: Vec<u8>,
}

impl Raster {
	fn cell(p: Vec2) -> (usize, usize) {
		let u = ((p - (center() - HALF)) / GRID)
			.round()
			.clamp(Vec2::ZERO, Vec2::splat((M - 1) as f32));
		(u.x as usize, u.y as usize)
	}
	fn pos(i: usize, j: usize) -> Vec2 {
		center() - HALF + vec2(i as f32, j as f32) * GRID
	}
	fn mark(&mut self, s: Strip, pad: f32, value: u8) {
		let r = s.half.length() + pad;
		let (i0, j0) = Self::cell(s.p - r);
		let (i1, j1) = Self::cell(s.p + r);
		for j in j0..=j1 {
			for i in i0..=i1 {
				let d = Self::pos(i, j) - s.p;
				if d.dot(s.dir).abs() < s.half.x + pad && d.dot(s.dir.perp()).abs() < s.half.y + pad
				{
					let c = &mut self.blocked[j * M + i];
					*c = (*c).max(value);
				}
			}
		}
	}
}

pub(super) struct Link {
	pub kind: WayKind,
	pub half: f32,
	/// Preferred and maximum grade.
	pub grade: f32,
	pub avoid: Vec<Vec2>,
	/// Extra room kept around developments.
	pub berth: f32,
}

impl Link {
	pub fn street() -> Self {
		Self { kind: WayKind::Street, half: 3., grade: 0.14, avoid: vec![], berth: 0. }
	}
	/// A direct climb that accepts long flights of steps.
	pub fn stairway() -> Self {
		Self { kind: WayKind::Street, half: 3., grade: 0.3, avoid: vec![], berth: 0. }
	}
	pub fn lane() -> Self {
		Self { kind: WayKind::Lane, half: 2.2, grade: 0.16, avoid: vec![], berth: 0. }
	}
}

impl<G: SiteGround> City<'_, G> {
	fn raster(&self) -> Raster {
		let mut r = Raster { blocked: vec![0; M * M] };
		for w in &self.ways {
			let main = matches!(w.name, "Summit road" | "Descent road");
			for [a, b] in w.way.path.array_windows() {
				r.mark(
					Strip::between(a.xz(), b.xz(), w.way.half_width),
					6.,
					if main { 5 } else { 3 },
				);
			}
		}
		for s in &self.open {
			r.mark(*s, 0., 1);
		}
		for lot in &self.lots {
			r.mark(lot.strip(), 5., 9);
		}
		// Keep later roads off the bridgehead.
		for w in self.ways.iter().filter(|w| w.name == "Bridge approach") {
			for [a, b] in w.way.path.array_windows() {
				r.mark(Strip::between(a.xz(), b.xz(), 10.), 4., 9);
			}
		}
		if let Some(c) = &self.crossing {
			let s =
				Strip { p: c.at, dir: right_of(c.yaw), half: vec2(c.span.half_length - 8., 14.) };
			r.mark(s, 0., 9);
		}
		r
	}

	/// Least-cost line over the land between two points.
	pub fn find(&self, a: Vec2, b: Vec2, link: &Link) -> Option<Vec<Vec2>> {
		let mut r = self.raster();
		if link.berth > 0. {
			for l in &self.ladders {
				for k in 0..l.rows.len() {
					r.mark(l.envelope(k), link.berth, 9);
				}
			}
		}
		let (si, sj) = Raster::cell(a);
		let (ti, tj) = Raster::cell(b);
		let (s, t) = (sj * M + si, tj * M + ti);
		let margin = 30;
		let (i0, i1) = (si.min(ti).saturating_sub(margin).max(3), (si.max(ti) + margin).min(M - 4));
		let (j0, j1) = (sj.min(tj).saturating_sub(margin).max(3), (sj.max(tj) + margin).min(M - 4));
		let mut hs = vec![f32::NAN; M * M];
		for j in j0..=j1 {
			for i in i0..=i1 {
				hs[j * M + i] = self.land.h(Raster::pos(i, j));
			}
		}
		let mut cost = vec![f32::INFINITY; M * M];
		let mut prev = vec![usize::MAX; M * M];
		let mut heap = BinaryHeap::new();
		cost[s] = 0.;
		heap.push(Reverse((0u32, s)));
		const DIRS: [(i32, i32); 16] = [
			(1, 0),
			(-1, 0),
			(0, 1),
			(0, -1),
			(1, 1),
			(1, -1),
			(-1, 1),
			(-1, -1),
			(2, 1),
			(2, -1),
			(-2, 1),
			(-2, -1),
			(1, 2),
			(1, -2),
			(-1, 2),
			(-1, -2),
		];
		while let Some(Reverse((_, c))) = heap.pop() {
			if c == t {
				break;
			}
			let (ci, cj) = ((c % M) as i32, (c / M) as i32);
			for (di, dj) in DIRS {
				let (ni, nj) = (ci + di, cj + dj);
				if ni < i0 as i32 || ni > i1 as i32 || nj < j0 as i32 || nj > j1 as i32 {
					continue;
				}
				let n = nj as usize * M + ni as usize;
				let p = Raster::pos(ni as usize, nj as usize);
				let near_end = p.distance(a) < 22. || p.distance(b) < 22.;
				if r.blocked[n] == 9 && !near_end {
					continue;
				}
				let len = GRID * ((di * di + dj * dj) as f32).sqrt();
				let g = (hs[n] - hs[c]).abs() / len;
				let mut w = len * (1. + if link.grade > 0.2 { 2. } else { 6. } * g);
				if g > link.grade {
					w += len * 60. * (g - link.grade);
				}
				if g > 0.5 {
					w += len * 40.;
				}
				if r.blocked[n] == 3 && !near_end {
					w += len * 10.;
				}
				if r.blocked[n] == 5 && !near_end {
					w += len * 40.;
				}
				if r.blocked[n] == 1 {
					w += len * 6.;
				}
				if self.land.is_wet(p) {
					w += len * 50.;
				}
				for q in &link.avoid {
					let d = p.distance(*q);
					if d < 70. && !near_end {
						w += len * 12. * (1. - d / 70.);
					}
				}
				let total = cost[c] + w;
				if total < cost[n] {
					cost[n] = total;
					prev[n] = c;
					let est = total + p.distance(b);
					heap.push(Reverse(((est * 10.) as u32, n)));
				}
			}
		}
		if !cost[t].is_finite() {
			return None;
		}
		let mut line = vec![b];
		let mut c = prev[t];
		while c != s && c != usize::MAX {
			let p = Raster::pos(c % M, c / M);
			if p.distance(a) > 8. && p.distance(b) > 8. {
				line.push(p);
			}
			c = prev[c];
		}
		line.push(a);
		line.reverse();
		// Drop hairpins left by the escape from either end.
		let mut i = 1;
		while i + 1 < line.len() {
			let (u, v) = (
				(line[i] - line[i - 1]).normalize_or_zero(),
				(line[i + 1] - line[i]).normalize_or_zero(),
			);
			if u.dot(v) < 0.2 && (line[i].distance(a) < 60. || line[i].distance(b) < 60.) {
				line.remove(i);
				i = i.saturating_sub(1).max(1);
			} else {
				i += 1;
			}
		}
		Some(smooth(&line, 3))
	}

	/// Give a line a walkable profile between two fixed ends.
	pub fn grade(&mut self, line: &[Vec2], ya: f32, yb: f32, lift: f32) -> Vec<Vec3> {
		let flat: Vec<Vec3> = line.iter().map(|&p| p3(p, 0.)).collect();
		let mut path = resample(&flat, 6.);
		let n = path.len();
		if n < 2 {
			return vec![];
		}
		let mut s = vec![0.; n];
		for i in 1..n {
			s[i] = s[i - 1] + path[i].xz().distance(path[i - 1].xz());
		}
		let total = s[n - 1].max(0.01);
		let raw: Vec<f32> = path.iter().map(|p| self.g(p.xz()) + lift).collect();
		// Smooth the terrain profile, then pin both ends.
		let mut y = raw.clone();
		for _ in 0..6 {
			let prev = y.clone();
			for i in 1..n - 1 {
				y[i] = 0.25 * prev[i - 1] + 0.5 * prev[i] + 0.25 * prev[i + 1];
			}
		}
		let (da, db) = (ya - y[0], yb - y[n - 1]);
		let blend = (total * 0.5).min(80.);
		for i in 0..n {
			let wa = (1. - s[i] / blend).max(0.);
			let wb = (1. - (total - s[i]) / blend).max(0.);
			y[i] += da * wa + db * wb;
		}
		let limit = ((yb - ya).abs() / (total - 10.).max(total * 0.5) * 1.15).max(0.4);
		// Hold both ends level so they meet their landings cleanly.
		let hold = if (yb - ya).abs() < (total - 12.) * 0.55 { 5. } else { 0. };
		for i in 0..n {
			let (sa, sb) = ((s[i] - hold).max(0.), (total - s[i] - hold).max(0.));
			let lo = (ya - limit * sa).max(yb - limit * sb);
			let hi = (ya + limit * sa).min(yb + limit * sb);
			y[i] = y[i].clamp(lo.min(hi), hi.max(lo));
		}
		y[0] = ya;
		y[n - 1] = yb;
		for _ in 0..4 {
			for i in 1..n - 1 {
				let m = limit * (s[i] - s[i - 1]);
				y[i] = y[i].clamp(y[i - 1] - m, y[i - 1] + m);
			}
			for i in (1..n - 1).rev() {
				let m = limit * (s[i + 1] - s[i]);
				y[i] = y[i].clamp(y[i + 1] - m, y[i + 1] + m);
			}
		}
		for i in 0..n {
			path[i].y = y[i];
		}
		path
	}

	/// Route, grade and record a link. Steep reaches become public stairs.
	pub fn link(&mut self, name: &'static str, a: Vec3, b: Vec3, link: &Link) -> Option<Vec<Vec3>> {
		let line = self.find(a.xz(), b.xz(), link)?;
		let run: f32 = line.array_windows().map(|[a, b]| a.distance(*b)).sum();
		if (b.y - a.y).abs() > run * 0.5 {
			if let Some(path) = self.switchback(name, a, b, link) {
				return Some(path);
			}
		}
		let lift = 0.6;
		let path = self.grade(&line, a.y, b.y, lift);
		if path.len() < 2 {
			return None;
		}
		self.record(name, &path, link);
		Some(path)
	}

	/// Where a new line crosses an older way, share its height.
	fn meet(&self, path: &mut [Vec3]) {
		let n = path.len();
		let mut pins: Vec<(usize, f32)> = vec![(0, path[0].y)];
		for i in 1..n - 1 {
			let (a, b) = (path[i].xz(), path[i + 1].xz());
			for w in &self.ways {
				if w.way.kind == WayKind::Gallery {
					continue;
				}
				for [c, d] in w.way.path.array_windows() {
					let (r, s) = (b - a, d.xz() - c.xz());
					let den = r.perp_dot(s);
					if den.abs() < 1e-4 {
						continue;
					}
					let t = (c.xz() - a).perp_dot(s) / den;
					let u = (c.xz() - a).perp_dot(r) / den;
					if (0. ..1.).contains(&t)
						&& (0. ..1.).contains(&u)
						&& i > pins[pins.len() - 1].0 + 1
						&& i + 2 < n
					{
						let y = c.lerp(*d, u).y;
						let (j, y0) = pins[pins.len() - 1];
						let ok = |k: usize, yk: f32| {
							(y - yk).abs() < path[i].xz().distance(path[k].xz()) * 0.4
						};
						if ok(j, y0) && ok(n - 1, path[n - 1].y) {
							pins.push((i, y));
						}
					}
				}
			}
		}
		if pins.len() == 1 {
			return;
		}
		pins.push((n - 1, path[n - 1].y));
		let delta: Vec<(usize, f32)> = pins.iter().map(|&(i, y)| (i, y - path[i].y)).collect();
		for [(i0, d0), (i1, d1)] in delta.array_windows().copied() {
			for i in i0..=i1 {
				let t = (i - i0) as f32 / (i1 - i0).max(1) as f32;
				path[i].y += d0 + (d1 - d0) * t;
			}
		}
	}

	/// End a joining line where it first meets the network.
	pub fn join_link(
		&mut self,
		name: &'static str,
		line: &[Vec2],
		a: Vec3,
		b: Vec3,
		link: &Link,
	) -> Option<Vec<Vec3>> {
		let flat: Vec<Vec3> = line.iter().map(|&p| p3(p, 0.)).collect();
		let flat = resample(&flat, 5.);
		let mut end = b;
		let mut keep: Vec<Vec2> = vec![a.xz()];
		for &p in &flat[1..flat.len().saturating_sub(1)] {
			if p.xz().distance(a.xz()) > 15. {
				if let Some(hit) = self.touch(p.xz(), 7.) {
					end = hit;
					break;
				}
			}
			keep.push(p.xz());
		}
		while keep.len() > 1 && keep[keep.len() - 1].distance(end.xz()) < 14. {
			keep.pop();
		}
		// Arrive square to the street on a short level apron.
		let apron = match self.heading(end) {
			Some(h) => {
				let from = keep[keep.len() - 1] - end.xz();
				let n = h.perp() * if from.dot(h.perp()) >= 0. { 1. } else { -1. };
				end.xz() + n * 7.
			}
			None => end.xz(),
		};
		if apron.distance(a.xz()) < 4. {
			return None;
		}
		keep.push(apron);
		let run: f32 = keep.array_windows().map(|[a, b]| a.distance(*b)).sum();
		if run < 1. || (a.y - end.y).abs() > run * 0.36 {
			return None;
		}
		let mut path = self.grade(&keep, a.y, end.y, 0.6);
		if path.len() < 2 {
			return None;
		}
		self.meet(&mut path);
		if path
			.array_windows()
			.any(|[a, b]| (b.y - a.y).abs() > a.xz().distance(b.xz()) * 0.5)
		{
			return None;
		}
		// Never cut across the main ascent or descent at another height.
		for w in self.ways.iter().filter(|w| matches!(w.name, "Summit road" | "Descent road")) {
			for q in &w.way.path {
				if q.xz().distance(end.xz()) < 14. {
					continue;
				}
				if path.iter().any(|p| p.xz().distance(q.xz()) < 9. && (p.y - q.y).abs() > 0.6) {
					return None;
				}
			}
		}
		if apron.distance(end.xz()) > 0.5 {
			path.push(end);
		}
		self.record(name, &path, link);
		Some(path)
	}

	fn heading(&self, at: Vec3) -> Option<Vec2> {
		for w in &self.ways {
			for [a, b] in w.way.path.array_windows() {
				let d = b.xz() - a.xz();
				let t = ((at.xz() - a.xz()).dot(d) / d.length_squared().max(1e-4)).clamp(0., 1.);
				if a.lerp(*b, t).distance(at) < 0.05 && d.length() > 0.1 {
					return Some(d.normalize());
				}
			}
		}
		None
	}

	fn touch(&self, p: Vec2, r: f32) -> Option<Vec3> {
		let mut best: Option<(f32, Vec3)> = None;
		for w in &self.ways {
			if matches!(w.way.kind, WayKind::Gallery | WayKind::Square)
				|| matches!(
					w.name,
					"Doorstep"
						| "Ravine path" | "Ravine stair"
						| "End stair" | "Viaduct stair"
						| "Bridge approach"
						| "Summit approach"
						| "Summit gate"
				) {
				continue;
			}
			for [a, b] in w.way.path.array_windows() {
				let d = b.xz() - a.xz();
				if (b.y - a.y).abs() > d.length() * 0.15 {
					continue;
				}
				let t = ((p - a.xz()).dot(d) / d.length_squared().max(1e-4)).clamp(0., 1.);
				let q = a.lerp(*b, t);
				let dist = q.xz().distance(p);
				if dist < r + w.way.half_width && best.is_none_or(|b| dist < b.0) {
					best = Some((dist, q));
				}
			}
		}
		best.map(|b| b.1)
	}

	/// A zigzag of flights between level landings, for climbs too steep to
	/// take directly.
	fn switchback(
		&mut self,
		name: &'static str,
		a: Vec3,
		b: Vec3,
		link: &Link,
	) -> Option<Vec<Vec3>> {
		let rise = (b.y - a.y).abs();
		let span = a.xz().distance(b.xz());
		let dir = (b.xz() - a.xz()) / span;
		let side = dir.perp();
		let legs = (((span - 16.) / 16.).floor() as usize).clamp(2, 8);
		let adv = (span - 16.) / legs as f32;
		if adv < 10. {
			return None;
		}
		let need = rise / legs as f32 / 0.42 + 8.;
		let half = ((need * need - adv * adv).max(0.).sqrt() * 0.5).clamp(10., 40.);
		let mut nodes = vec![a];
		for i in 0..=legs {
			let off = match i {
				0 => 0.,
				i if i == legs => 0.,
				i if i % 2 == 1 => half,
				_ => -half,
			};
			let p = a.xz() + dir * (8. + adv * i as f32) + side * off;
			nodes.push(p3(p, a.y + (b.y - a.y) * i as f32 / legs as f32));
		}
		// Share the climb by the length of each flight.
		let pad = link.half + 1.;
		let lens: Vec<f32> = nodes[1..]
			.array_windows()
			.map(|[p, q]| p.xz().distance(q.xz()) - 2. * pad)
			.collect();
		let total: f32 = lens.iter().sum();
		for (i, len) in lens.iter().enumerate() {
			nodes[i + 2].y = nodes[i + 1].y + (b.y - a.y) * len / total;
		}
		nodes[legs + 1].y = b.y;
		nodes.push(b);
		let clear = nodes.array_windows().all(|[p, q]| {
			let s = Strip::between(p.xz(), q.xz(), 4.);
			!self.lots.iter().any(|l| l.strip().hits(s))
		});
		if !clear {
			return None;
		}
		for &n in &nodes[1..nodes.len() - 1] {
			self.way("Landing", WayKind::Square, vec![n - Vec3::Y * 0.02], pad);
		}
		let mut path = vec![a];
		for [p, q] in nodes.array_windows().copied() {
			let d = (q - p).with_y(0.).normalize_or_zero();
			let seg = if (q.y - p.y).abs() < 0.01 {
				vec![p, q]
			} else {
				vec![p, p + d * pad, q - d * pad, q]
			};
			let seg = resample(&seg, 6.);
			self.way(name, WayKind::Stair, seg.clone(), link.half);
			path.extend(seg.into_iter().skip(1));
		}
		Some(path)
	}

	pub fn record(&mut self, name: &'static str, path: &[Vec3], link: &Link) {
		let n = path.len();
		let class: Vec<u8> = (0..n - 1)
			.map(|i| {
				let (a, b) = (path[i], path[i + 1]);
				u8::from((b.y - a.y).abs() / a.xz().distance(b.xz()).max(0.1) > 0.17)
			})
			.collect();
		let mut start = 0;
		while start + 1 < n {
			let st = class[start];
			let mut end = start + 1;
			while end + 1 < n && (class[end] == st || end - start < 3) {
				end += 1;
			}
			if n - 1 - end < 3 {
				end = n - 1;
			}
			let seg = path[start..=end].to_vec();
			let run = &class[start..end];
			let kind = if run.contains(&1) { WayKind::Stair } else { link.kind };
			self.way(name, kind, seg, link.half);
			start = end;
		}
	}
}

pub(super) fn smooth(line: &[Vec2], rounds: usize) -> Vec<Vec2> {
	let mut pts = line.to_vec();
	for _ in 0..rounds {
		if pts.len() < 3 {
			break;
		}
		let mut out = vec![pts[0]];
		for [a, b] in pts.array_windows().copied() {
			out.push(a.lerp(b, 0.25));
			out.push(a.lerp(b, 0.75));
		}
		out.push(pts[pts.len() - 1]);
		pts = out;
	}
	// Thin to roughly 12 m spacing.
	let mut thin = vec![pts[0]];
	for &p in &pts[1..pts.len() - 1] {
		if p.distance(thin[thin.len() - 1]) > 12. && p.distance(pts[pts.len() - 1]) > 6. {
			thin.push(p);
		}
	}
	thin.push(pts[pts.len() - 1]);
	thin
}
