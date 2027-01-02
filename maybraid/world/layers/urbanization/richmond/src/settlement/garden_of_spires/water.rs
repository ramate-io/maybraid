//! Aqueducts. Each leaves a spring house on higher ground, passes a
//! cistern with a stair and hands its water to a cloister inlet.
use super::ward::holds;
use super::*;

const FALL: f32 = 0.006;
const SPAN: f32 = 12.;

impl<G: SiteGround> City<'_, G> {
	fn surface(&mut self, p: Vec2) -> Option<f32> {
		if let Some(w) = self.wards.iter().find(|w| holds(w.strip(), p)) {
			return Some(w.y);
		}
		self.height(p)
	}

	pub fn feed_wards(&mut self) {
		for wi in 0..self.wards.len() {
			let ward = self.wards[wi].clone();
			let Some((inlet, out)) = ward.feed else { continue };
			let l = ward.l(inlet.xz());
			let edge = ward.w(l.x, -ward.half.y);
			let reach = if wi == 0 { 400. } else { 200. };
			let Some(course) = self.course(wi, edge, out, inlet.y, reach) else { continue };
			self.build_aqueduct(&ward, inlet, &course, wi);
		}
	}

	/// Search headings for a source that stands above the inlet.
	fn course(
		&mut self,
		wi: usize,
		edge: Vec2,
		out: Vec2,
		level: f32,
		reach: f32,
	) -> Option<Vec<Vec2>> {
		let lead = edge + out * 30.;
		let mut best: Option<(f32, Vec<Vec2>)> = None;
		let bias = self.hash.unit(700 + wi as u32) - 0.5;
		for i in -6..=6 {
			for j in 0..3 {
				let a = i as f32 * 0.22 + bias * 0.2;
				let len = reach * (0.55 + 0.22 * j as f32);
				let d = Vec2::from_angle(a).rotate(out);
				let bend = (self.hash.unit(800 + (i + 6) as u32 * 3 + j) - 0.5) * 0.8;
				let knee = lead + d * len * 0.5;
				let src = knee + Vec2::from_angle(bend).rotate(d) * len * 0.5;
				if (src - center()).abs().max_element() > 900. {
					continue;
				}
				let legs = [
					Strip::between(edge, lead, 6.),
					Strip::between(lead, knee, 6.),
					Strip::between(knee, src, 6.),
				];
				let blocked =
					self.wards.iter().enumerate().any(|(k, w)| {
						k != wi && legs.iter().any(|s| grow(w.strip(), 30.).hits(*s))
					}) || self.aqueducts.iter().any(|q| {
						q.windows(2).any(|w| {
							legs.iter().any(|s| s.hits(Strip::between(w[0].xz(), w[1].xz(), 40.)))
						})
					});
				if blocked || legs.iter().any(|s| self.wet(*s)) {
					continue;
				}
				let Some(top) = self.height(src) else { continue };
				// Penalise ground that rises through the channel.
				let mut worst = f32::NEG_INFINITY;
				let total = 30. + len;
				let mut ok = true;
				for s in 0..=20 {
					let t = s as f32 / 20.;
					let p =
						if t < 0.5 { lead.lerp(knee, t * 2.) } else { knee.lerp(src, t * 2. - 1.) };
					let Some(g) = self.height(p) else {
						ok = false;
						break;
					};
					worst = worst.max(g - (level + FALL * (30. + len * t)));
				}
				if !ok || worst > 12. {
					continue;
				}
				let score =
					(top - level).min(20.) - worst.max(0.) * 2. - a.abs() * 3. + total * 0.01;
				if best.as_ref().is_none_or(|b| score > b.0) {
					best = Some((score, vec![src, knee, lead, edge]));
				}
			}
		}
		if best.is_none() {
			// Fall back to a short reach from a raised cistern outside the ward.
			let src = edge + out * 80.;
			let s = Strip::between(edge + out * 8., src, 14.);
			if self.wards.iter().enumerate().all(|(k, w)| k == wi || !w.strip().hits(s))
				&& !self.wet(s)
			{
				return Some(vec![src, lead, edge]);
			}
		}
		best.map(|b| b.1)
	}

	fn build_aqueduct(&mut self, ward: &ward::Ward, inlet: Vec3, course: &[Vec2], wi: usize) {
		// Piers inside the ward straddle the service lane.
		let l = ward.l(inlet.xz());
		let mut inner = vec![];
		let mut z = -ward.half.y;
		while z < ward::BACK - 20. {
			inner.push(ward.w(l.x, z));
			z += SPAN;
		}
		inner.push(ward.w(l.x, ward::BACK - 6.));
		inner.push(inlet.xz());

		let mut outer = vec![course[0]];
		for w in course[..course.len() - 1].windows(2) {
			let n = (w[0].distance(w[1]) / SPAN).ceil().max(1.) as usize;
			for i in 1..=n {
				outer.push(w[0].lerp(w[1], i as f32 / n as f32));
			}
		}
		// Split at a cistern roughly a third of the way down.
		let cut = (outer.len() / 3).max(2).min(outer.len() - 1);
		let mut pts = outer.clone();
		pts.extend(inner.iter().copied());
		let mut along = vec![0.; pts.len()];
		for i in 1..pts.len() {
			along[i] = along[i - 1] + pts[i].distance(pts[i - 1]);
		}
		let ground: Vec<f32> = pts.iter().map(|&p| self.surface(p).unwrap_or(ward.y)).collect();
		// Work upstream so the channel clears the ground and never climbs downstream.
		let total = along[pts.len() - 1];
		let mut grade = FALL;
		for i in 0..outer.len() {
			let run = (total - along[i]).max(1.);
			grade = grade.max((ground[i] + 3. - inlet.y) / run);
		}
		let grade = grade.min(0.08);
		let level: Vec<f32> = along.iter().map(|a| inlet.y + (total - a) * grade).collect();
		let path: Vec<Vec3> = pts.iter().zip(&level).map(|(&p, &y)| point(p, y)).collect();

		let seed = self.next();
		let emit =
			|c: &mut Self, r: std::ops::RangeInclusive<usize>, from: WorksEnd, to: WorksEnd| {
				let seg = path[r.clone()].to_vec();
				let g = ground[r].to_vec();
				let o = seg[seg.len() / 2].with_y(g.iter().copied().fold(f32::INFINITY, f32::min));
				c.connect(o, |o| GarthWorks::Aqueduct {
					path: local(&seg, o),
					ground: g.iter().map(|y| y - o.y).collect(),
					from: match from {
						WorksEnd::Source(y) => WorksEnd::Source(y - o.y),
						WorksEnd::Cistern(y) => WorksEnd::Cistern(y - o.y),
						e => e,
					},
					to: match to {
						WorksEnd::Cistern(y) => WorksEnd::Cistern(y - o.y),
						e => e,
					},
					seed,
				});
			};
		emit(self, 0..=cut, WorksEnd::Source(ground[0]), WorksEnd::Cistern(ground[cut]));
		// Keep each streamed reach near 150 m.
		let mut i = cut;
		let mut from = WorksEnd::Cistern(ground[cut]);
		while i < pts.len() - 1 {
			let mut j = (i + 12).min(pts.len() - 1);
			if pts.len() - 1 - j < 5 {
				j = pts.len() - 1;
			}
			let to = if j == pts.len() - 1 { WorksEnd::Handoff } else { WorksEnd::Join };
			emit(self, i..=j, from, to);
			from = WorksEnd::Join;
			i = j;
		}
		for w in outer.windows(2).chain(std::iter::once(&[outer[outer.len() - 1], inner[0]][..])) {
			self.taken.push(Strip::between(w[0], w[1], 4.));
		}
		for (idx, r) in [(0, 14.), (cut, 14.)] {
			self.taken.push(rect(pts[idx], 0., Vec2::splat(r)));
			self.clearings.push(Rect::from_center_half_size(pts[idx], Vec2::splat(r)));
		}
		let dir = path[cut + 1] - path[cut];
		let d = dir.with_y(0.).normalize_or_zero();
		self.taken.push(Strip::between(pts[cut], pts[cut] + d.xz() * 30., 12.));
		if wi == 0 {
			self.mark("Spring house", path[0]);
			self.mark("Cistern", path[cut]);
			let mut climb = GarthWorks::cistern_climb(path[cut], dir, ground[cut]);
			let walk = GarthWorks::aqueduct_walk(&path[cut..(cut + 6).min(pts.len())]);
			climb.extend(walk.into_iter().skip(1));
			self.walks.push(("aqueduct", climb));
		}
		self.aqueducts.push(path);
	}
}
