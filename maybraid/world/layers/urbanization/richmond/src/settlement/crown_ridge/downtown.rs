//! The civic summit, the layered crossing and the terraced downtown that
//! hangs from one end of it.
use super::*;
use network::Link;

pub(super) const RISE: f32 = 2. * CROWN_STOREY;
pub(super) const STREET: f32 = 2.5;

/// One row of abutting blocks between two contour streets.
#[derive(Clone, Debug)]
pub(super) struct Row {
	pub forms: Vec<CrownForm>,
	/// Offset of the first block along the contour.
	pub shift: f32,
	pub rise: f32,
	pub depth: f32,
}

impl Row {
	pub fn core(forms: &[CrownForm], shift: f32) -> Self {
		Self { forms: forms.to_vec(), shift, rise: RISE, depth: 44. }
	}
	pub fn homes(form: CrownForm, n: usize, shift: f32, rise: f32) -> Self {
		let rise = CrownBlock::new(form, CrownStyle::Ceremonial, rise, 0, false).rise();
		Self { forms: vec![form; n], shift, rise, depth: 2. * form.half().y }
	}
	pub fn len(&self) -> f32 {
		self.forms.iter().map(|f| 2. * f.half().x).sum()
	}
	fn pitch(&self) -> f32 {
		self.depth + 2. * STREET
	}
}

/// A ladder of level contour streets with rows of abutting blocks between.
#[derive(Clone, Debug)]
pub(super) struct Ladder {
	/// Start of the top street's centreline.
	pub origin: Vec2,
	/// Along the contour, away from the origin.
	pub u: Vec2,
	/// Downhill.
	pub v: Vec2,
	pub top: f32,
	pub rows: Vec<Row>,
	/// Keep the top street reaching back to the origin.
	pub anchored: bool,
	pub district: &'static str,
	pub rank: u8,
	pub style: CrownStyle,
}

impl Ladder {
	pub fn at(&self, u: f32, v: f32) -> Vec2 {
		self.origin + self.u * u + self.v * v
	}
	pub fn level(&self, k: usize) -> f32 {
		self.top - self.rows[..k].iter().map(|r| r.rise).sum::<f32>()
	}
	/// Downhill offset of street `k`.
	pub fn line(&self, k: usize) -> f32 {
		self.rows[..k].iter().map(Row::pitch).sum()
	}
	pub fn street(&self, k: usize, u: f32) -> Vec3 {
		p3(self.at(u, self.line(k)), self.level(k))
	}
	/// Extent of street `k` along `u`.
	pub fn extent(&self, k: usize) -> (f32, f32) {
		let mut lo = f32::MAX;
		let mut hi = f32::MIN;
		for r in [k.wrapping_sub(1), k] {
			if let Some(row) = self.rows.get(r) {
				lo = lo.min(row.shift);
				hi = hi.max(row.shift + row.len());
			}
		}
		if k == 0 && self.anchored {
			lo = lo.min(6.);
		}
		(lo - 6., hi + 6.)
	}
	pub fn footprint(&self, r: usize) -> Strip {
		let row = &self.rows[r];
		let c = self.at(row.shift + row.len() * 0.5, self.line(r) + row.pitch() * 0.5);
		Strip { p: c, dir: self.u, half: vec2(row.len() * 0.5 + 14., row.pitch() * 0.5 + STREET) }
	}
	/// Footprint widened to the streets either side and their end stairs.
	pub fn envelope(&self, r: usize) -> Strip {
		let row = &self.rows[r];
		let (a, b) = (self.extent(r), self.extent(r + 1));
		let (lo, hi) = (a.0.min(b.0), a.1.max(b.1));
		let c = self.at((lo + hi) * 0.5, self.line(r) + row.pitch() * 0.5);
		Strip { p: c, dir: self.u, half: vec2((hi - lo) * 0.5 + 10., row.pitch() * 0.5 + STREET) }
	}
	pub fn middle(&self) -> Vec2 {
		let row = &self.rows[0];
		self.at(row.shift + row.len() * 0.5, self.line(self.rows.len()) * 0.5)
	}
	/// Earthwork samples: wanted minus actual height.
	fn samples(&self, r: usize, land: &Land) -> Vec<f32> {
		let row = &self.rows[r];
		let len = row.len();
		let mut out = Vec::with_capacity(21);
		for i in 0..=6 {
			for j in 0..=2 {
				let t = j as f32 / 2.;
				let p =
					self.at(row.shift + len * i as f32 / 6., self.line(r) + STREET + row.depth * t);
				out.push(self.level(r) - row.rise * t - land.h(p));
			}
		}
		out
	}
	/// Mean absolute earthwork and worst deviation.
	pub fn cost(&self, land: &Land) -> (f32, f32) {
		let (mut sum, mut worst, mut n) = (0., 0f32, 0.);
		for r in 0..self.rows.len() {
			for d in self.samples(r, land) {
				sum += d.abs();
				worst = worst.max(d.abs());
				n += 1.;
			}
		}
		(sum / n, worst)
	}
	pub fn row_cost(&self, r: usize, land: &Land) -> (f32, f32) {
		let s = self.samples(r, land);
		(
			s.iter().map(|d| d.abs()).sum::<f32>() / s.len() as f32,
			s.iter().fold(0., |a, d| a.max(d.abs())),
		)
	}
	/// Settle the ladder onto the ground.
	pub fn settle(&mut self, land: &Land) {
		let all: Vec<f32> = (0..self.rows.len()).flat_map(|r| self.samples(r, land)).collect();
		self.top -= all.iter().sum::<f32>() / all.len() as f32 - 1.;
	}
}

#[derive(Clone, Debug)]
struct Site {
	mid: Vec2,
	/// From the downtown end toward the far end.
	dir: Vec2,
	half: f32,
	deck: f32,
	ladder: Ladder,
	score: f32,
}

/// Station of the lower route and the ground there.
fn underpass(profile: &[f32], half: f32, deck: f32) -> Option<(f32, f32)> {
	let n = profile.len() - 1;
	let mut best: Option<(f32, f32)> = None;
	for (i, &g) in profile.iter().enumerate() {
		let x = -half + 2. * half * i as f32 / n as f32;
		let drop = deck - g - 1.;
		let need = 20. + (drop - (drop * 0.3).min(4.)) / 0.46;
		if x < -half + need || x > half - 22. || drop < 11. {
			continue;
		}
		if best.is_none_or(|b| g < b.1) {
			best = Some((x, g));
		}
	}
	best
}

impl<G: SiteGround> City<'_, G> {
	fn rows(&self, primary: bool, u: Vec2, v: Vec2) -> Vec<Row> {
		use CrownForm::*;
		let alt = self.h.unit(301) < 0.5;
		let lists: Vec<Vec<CrownForm>> = match (self.variant, primary) {
			(Variant::Dominant, true) => vec![
				vec![Baths, Through, Saffron, TowerHill],
				if alt {
					vec![Saffron, StairMarket, TowerHill, Saffron]
				} else {
					vec![TowerHill, StairMarket, Saffron, Through]
				},
				vec![Saffron, Through, StairMarket],
			],
			(Variant::Twin, true) => {
				vec![vec![Baths, Through, TowerHill], vec![Saffron, StairMarket]]
			}
			(Variant::Crest, true) => vec![
				vec![Baths, Through, Saffron, TowerHill, Saffron],
				vec![TowerHill, StairMarket, Saffron],
			],
			(Variant::Dominant, false) => {
				vec![vec![TowerHill, Saffron, StairMarket], vec![Through, Saffron]]
			}
			(_, false) => vec![vec![TowerHill, Saffron, Through], vec![StairMarket, Saffron]],
		};
		// Line the stair of the block below up with the through hall, so its
		// upper landing looks down an open sightline.
		let hand = if right_of(yaw_of(-v)).dot(u) > 0. { 1. } else { -1. };
		let hall = 12.
			+ 2. * Baths.half().x
			+ Through.half().x
			+ hand * CrownBlock::new(Through, self.style, RISE, 0, false).front(0).x;
		lists
			.iter()
			.enumerate()
			.map(|(r, f)| {
				let shift = match r {
					0 => 12.,
					1 if primary => hall - f[0].half().x,
					_ => 12. + (self.h.unit(310 + r as u32) - 0.2) * 36.,
				};
				Row::core(f, shift)
			})
			.collect()
	}

	fn ladder(&self, origin: Vec2, u: Vec2, v: Vec2, top: f32, primary: bool) -> Ladder {
		Ladder {
			origin,
			u,
			v,
			top,
			rows: self.rows(primary, u, v),
			anchored: primary,
			district: if primary { "Downtown" } else { "Saddle market" },
			rank: if primary && self.variant == Variant::Dominant { 3 } else { 2 },
			style: self.style,
		}
	}

	/// Search for a cut to span and a flank for the downtown beside it.
	fn search(&self, goal: Vec2) -> Option<Site> {
		let mut best: Option<Site> = None;
		// Each variant prefers a different elevation for its crossing.
		let (sink, reach, pull) = match self.variant {
			Variant::Dominant => (55., 120., 0.25),
			Variant::Twin => (95., 260., 0.12),
			Variant::Crest => (75., 220., 0.12),
		};
		let crown = self.land.h(goal);
		// Each variant looks for its crossing on a different side of the crown.
		let bearing = match self.variant {
			Variant::Dominant => self.form.down,
			Variant::Twin => -self.form.down,
			Variant::Crest => -self.form.axis,
		};
		let bearing = Vec2::from_angle((self.h.unit(299) - 0.5) * 0.8).rotate(bearing);
		let mut k = 0u32;
		for i in -24..=24 {
			for j in -24..=24 {
				let mid = goal + vec2(i as f32, j as f32) * 20.;
				let dist = mid.distance(goal);
				if !(150. ..480.).contains(&dist)
					|| !self.inside(mid, 220.)
					|| self.land.is_wet(mid)
				{
					continue;
				}
				let floor = self.land.h(mid);
				for a in 0..12 {
					let d = Vec2::from_angle(a as f32 * PI / 12.);
					for half in [65., 75., 90.] {
						k += 1;
						let (ha, hb) = (self.land.h(mid - d * half), self.land.h(mid + d * half));
						let bank = ha.max(hb);
						if ha.min(hb) - floor < 9. || (ha - hb).abs() > 8. {
							continue;
						}
						// Shallow cuts take a raised deck.
						let deck = (bank + 1.).max(floor + 16.);
						let drop = deck - floor;
						if drop > 26. || deck - bank > 7. {
							continue;
						}
						let q1 = self.land.h(mid - d * half * 0.6);
						let q2 = self.land.h(mid + d * half * 0.6);
						if q1 < floor || q2 < floor || q1 > deck - 2. || q2 > deck - 2. {
							continue;
						}
						// The cut should continue on both sides of the deck.
						let n = d.perp();
						let along = [1., -1.].map(|s| self.land.h(mid + n * s * 50.) - floor);
						if along[0].min(along[1]) > 5. || along[0].max(along[1]) > 12. {
							continue;
						}
						for dir in [d, -d] {
							let near = mid - dir * half;
							let far = mid + dir * half;
							if far.distance(goal) > near.distance(goal) - 20. {
								continue;
							}
							let profile: Vec<f32> = (0..=26)
								.map(|i| self.land.h(mid + dir * (-half + half * i as f32 / 13.)))
								.collect();
							if underpass(&profile, half, deck).is_none() {
								continue;
							}
							let span = Strip { p: mid, dir: d, half: vec2(half + 4., 16.) };
							let origin = near - dir * 14.;
							for turn in [0., 0.4, -0.4, 0.8, -0.8, 1.2, -1.2] {
								let u = Vec2::from_angle(turn).rotate(-dir);
								let probe = origin + u * 90.;
								let g = self.land.gradient(probe, 50.);
								let side = if g.dot(u.perp()) < 0. { 1. } else { -1. };
								let v = u.perp() * side;
								if -g.dot(v) < 0.05 {
									continue;
								}
								let ladder = self.ladder(origin, u, v, deck, true);
								let (mean, worst) = ladder.cost(&self.land);
								let lean =
									(ladder.middle() - goal).normalize_or_zero().dot(bearing);
								let score = mean * 2.5
									+ worst * 0.7 + (ha - hb).abs()
									+ (deck - bank) * 1.5 + (drop - 18.).abs() * 0.4
									+ (crown - deck - sink).abs() * 0.6
									+ (far.distance(goal) - reach).abs() * pull
									+ f32::abs(turn) * 4. - lean * 22.
									+ self.h.unit(k) * 6.;
								if best.as_ref().is_some_and(|b| score >= b.score) {
									continue;
								}
								let ok = (0..ladder.rows.len()).all(|r| {
									let f = ladder.footprint(r);
									self.free(f) && self.dry(f) && !f.hits(span)
								});
								if ok {
									best = Some(Site { mid, dir, half, deck, ladder, score });
								}
							}
						}
					}
				}
			}
		}
		best
	}

	fn summit(
		&mut self,
		at: Vec2,
		toward: Vec2,
		rank: u8,
		style: CrownStyle,
		name: &'static str,
	) -> usize {
		let seed = self.next();
		let block = CrownBlock::new(CrownForm::Summit, style, 0., rank, self.h.unit(seed) < 0.5);
		// Face the approach toward the crossing.
		let yaw = yaw_of((at - toward).normalize_or(Vec2::Y));
		let mut hs = vec![];
		for a in [-1., 0., 1.] {
			for b in [-1., 0., 1.] {
				hs.push(self.g(at + (right_of(yaw) * a + ahead_of(yaw) * b) * 34.));
			}
		}
		hs.sort_by(f32::total_cmp);
		let y = hs[3] + 0.5;
		self.place(Lot { block, seed, at, y, yaw, district: name })
	}

	/// Build the ladder and return the lots of each row.
	pub(super) fn build_ladder(&mut self, l: &Ladder) -> Vec<Vec<usize>> {
		let yaw = yaw_of(-l.v);
		let mut out = vec![];
		for (r, row) in l.rows.iter().enumerate() {
			let mut u = row.shift;
			let mut ids = vec![];
			for &form in &row.forms {
				let w = form.half().x;
				let at = l.at(u + w, l.line(r) + row.pitch() * 0.5);
				let seed = self.next();
				// The cistern intake faces the aqueduct.
				let flip = if form == CrownForm::Baths {
					right_of(yaw).dot(l.u) > 0.
				} else {
					SeededHash::new(seed).unit(5) < 0.5
				};
				let rank = if row.depth < 40. { l.rank.min(2) } else { l.rank };
				let block = CrownBlock::new(form, l.style, row.rise, rank, flip);
				ids.push(self.place(Lot {
					block,
					seed,
					at,
					y: l.level(r + 1),
					yaw,
					district: l.district,
				}));
				u += 2. * w;
			}
			out.push(ids);
		}
		for k in 0..=l.rows.len() {
			let (lo, hi) = l.extent(k);
			let kind = if k == 0 { WayKind::Boulevard } else { WayKind::Street };
			let name = if k == 0 {
				"High street"
			} else if k == l.rows.len() {
				"Lower street"
			} else {
				"Middle street"
			};
			self.way(name, kind, vec![l.street(k, lo), l.street(k, hi)], STREET);
		}
		out
	}

	/// A public stair joining consecutive streets at one end of the ladder.
	pub(super) fn end_stair(&mut self, l: &Ladder, k: usize, far_end: bool) {
		let (lo0, hi0) = l.extent(k);
		let (lo1, hi1) = l.extent(k + 1);
		let (u0, u1, out) =
			if far_end { (hi0, hi1, hi0.max(hi1) + 6.) } else { (lo0, lo1, lo0.min(lo1) - 6.) };
		let (v0, v1) = (l.line(k), l.line(k + 1));
		let (y0, y1) = (l.level(k), l.level(k + 1));
		let run = ((y0 - y1) / 0.36).min(v1 - v0 - 10.);
		let m = (v0 + v1) * 0.5;
		let path = vec![
			p3(l.at(u0, v0), y0),
			p3(l.at(out, v0), y0),
			p3(l.at(out, m - run * 0.5), y0),
			p3(l.at(out, m + run * 0.5), y1),
			p3(l.at(out, v1), y1),
			p3(l.at(u1, v1), y1),
		];
		self.way("End stair", WayKind::Stair, path, 2.2);
	}

	/// Continue a ladder downhill with rows of homes while the ground allows.
	pub(super) fn extend(&mut self, l: &mut Ladder, forms: &[CrownForm]) {
		for &form in forms {
			let r = l.rows.len();
			let prev = l.rows[r - 1].clone();
			let depth = 2. * form.half().y;
			let c = l.at(prev.shift + prev.len() * 0.5, l.line(r) + depth * 0.5 + STREET);
			let fall = -self.land.gradient(c, 30.).dot(l.v);
			let n = ((prev.len() / (2. * form.half().x)).round() as usize).clamp(1, 4);
			let seed = self.next();
			let jitter = (SeededHash::new(seed).unit(1) - 0.5) * 30.;
			let mut row = Row::homes(form, n, 0., fall * (depth + 2. * STREET));
			row.shift = prev.shift + (prev.len() - row.len()) * 0.5 + jitter * 0.5;
			l.rows.push(row);
			let f = l.envelope(r);
			let (mean, worst) = l.row_cost(r, &self.land);
			if !self.free(f) || !self.dry(f) || mean > 7. || worst > 14. {
				l.rows.pop();
				break;
			}
		}
	}

	pub(super) fn core(&mut self) -> Option<()> {
		let form = self.form.clone();
		let other = (self.variant == Variant::Twin).then_some(form.twin);
		// Hold the summit ground while searching.
		for p in std::iter::once(form.summit).chain(other) {
			self.taken.push(Strip { p, dir: Vec2::X, half: Vec2::splat(55.) });
		}
		let site = self.search(form.summit)?;
		self.taken.clear();

		let far = site.mid + site.dir * site.half;
		let near = site.mid - site.dir * site.half;
		// Seat the civic court on the brow of the crown facing the crossing.
		let crown = self.land.h(form.summit);
		let mut civic = form.summit;
		let toward = (far - form.summit).normalize_or(Vec2::X);
		for i in 1..=10 {
			let p = form.summit + toward * (i as f32 * 15.);
			if p.distance(far) < 150. || self.land.mean(p, 35.) < crown - 22. {
				break;
			}
			civic = p;
		}
		// The town grows down the flank that holds the downtown.
		let lean = (site.ladder.middle() - civic).normalize_or(form.down);
		self.form.down = (lean + site.ladder.v).normalize_or(lean);
		self.form.low = self.land.shelter(civic, self.form.down);
		let rank = if self.variant == Variant::Dominant { 3 } else { 2 };
		let top = self.summit(civic, far, rank, self.style, "Civic summit");
		self.centers.push(("Civic summit", civic, 1.));

		// Local -X of the crossing is the downtown end.
		let yaw = (-site.dir.y).atan2(site.dir.x);
		let ahead = ahead_of(yaw);
		let side = if ahead.dot(site.ladder.v) > 0. { 1. } else { -1. };
		let n = (site.half * 2. / 5.).ceil() as usize;
		let profile: Vec<f32> = (0..=n)
			.map(|i| {
				self.g(site.mid + site.dir * (-site.half + 2. * site.half * i as f32 / n as f32))
			})
			.collect();
		let (ux, low) = underpass(&profile, site.half, site.deck)?;
		let base = low;
		let mut span = CrownSpan {
			half_length: site.half,
			deck: site.deck - base,
			profile: profile.iter().map(|g| g - base).collect(),
			under: vec2(ux, 1.),
			side,
		};
		// Lift the lower route until the stair rides clear of the bank.
		while span.clearance() > 10. {
			let stair = span.stair();
			let mut buried = 0f32;
			for [a, b] in stair[..8].array_windows() {
				for i in 0..=6 {
					let p = a.lerp(*b, i as f32 / 6.);
					if p.y > span.deck - 3. {
						continue;
					}
					let g = self.g(site.mid + site.dir * p.x + ahead * p.z) - base;
					buried = buried.max(g - p.y);
				}
			}
			let drop = span.deck - span.under.y - 0.5;
			let need = 20. + (drop - (drop * 0.3).min(4.)) / 0.46;
			if buried < 1. || ux - need < -site.half {
				break;
			}
			span.under.y += 0.5;
		}
		let mut crossing = Crossing { at: site.mid, yaw, base, span, channel: vec![] };
		self.taken
			.push(Strip { p: site.mid, dir: site.dir, half: vec2(site.half + 2., 14.) });

		// Lower route along the floor of the cut.
		let floor = crossing.world(vec3(ux, crossing.span.under.y, 0.));
		let along = if self.land.h(floor.xz() + ahead * 60.) < self.land.h(floor.xz() - ahead * 60.)
		{
			ahead
		} else {
			-ahead
		};
		let mut cut = vec![floor];
		for s in [1., -1.] {
			let mut p = floor.xz();
			let mut dir = along * s;
			let mut y = floor.y;
			let mut branch = vec![];
			for i in 1..=7 {
				let mut next = dir;
				if i > 2 {
					let mut best = f32::MAX;
					for k in -2..=2 {
						let d = Vec2::from_angle(k as f32 * 0.2).rotate(dir);
						let c = self.land.h(p + d * 12.) + (k as f32).abs() * 0.4;
						if c < best && d.dot(along * s) > 0.6 {
							best = c;
							next = d;
						}
					}
				}
				dir = next;
				p += dir * 12.;
				if i > 1 {
					let g = self.g(p) + 0.6;
					y += (g - y).clamp(-1.6, 1.6);
				}
				branch.push(p3(p, y));
			}
			if s > 0. {
				cut.extend(branch);
			} else {
				branch.reverse();
				branch.extend(cut);
				cut = branch;
			}
		}
		for [a, b] in cut.array_windows() {
			self.open.push(Strip::between(a.xz(), b.xz(), 14.));
		}

		let mut ladder = site.ladder.clone();
		let more: &[CrownForm] = match self.variant {
			Variant::Dominant => &[CrownForm::Tenements, CrownForm::Tenements],
			_ => &[CrownForm::Tenements],
		};
		self.extend(&mut ladder, more);
		let rows = self.build_ladder(&ladder);
		self.centers.push(("Downtown", ladder.middle(), 1.));
		self.taken
			.push(Strip { p: ladder.origin, dir: ladder.u, half: Vec2::splat(11.) });
		// Join the top street to the abutment.
		self.way(
			"Bridge approach",
			WayKind::Boulevard,
			vec![p3(near, site.deck), p3(ladder.origin, site.deck)],
			CrownSpan::WALK,
		);

		self.way("Landing", WayKind::Square, vec![p3(ladder.origin, site.deck - 0.02)], 5.);
		// Channel from the aqueduct over the high street to the cistern.
		let baths = self.lots[rows[0][0]].clone();
		let intake = baths.world(baths.block.intake());
		let start = crossing.world(vec3(
			-site.half,
			crossing.span.deck + CrownSpan::LIFT,
			side * CrownSpan::OFFSET,
		));
		let lead = start - p3(site.dir * 10., 0.);
		let iu = (intake.xz() - ladder.origin).dot(ladder.u);
		let lift = Vec3::Y * CrownSpan::LIFT;
		let corner = ladder.street(0, iu) + p3(-ladder.v * (STREET + 2.5), 0.) + lift;
		let mut pts = vec![start];
		for (a, b) in [(start, lead), (lead, corner)] {
			let legs = (a.distance(b) / 11.).ceil().max(1.) as usize;
			for i in 1..=legs {
				pts.push(a.lerp(b, i as f32 / legs as f32));
			}
		}
		pts.push(intake);
		for (i, &p) in pts.iter().enumerate() {
			let g = self.g(p.xz());
			let g = if i + 2 >= pts.len() { g.max(site.deck) } else { g };
			crossing.channel.push((crossing.local(p), g - base));
		}
		for [a, b] in pts.array_windows() {
			self.taken.push(Strip::between(a.xz(), b.xz(), 3.));
		}
		self.crossing = Some(crossing.clone());
		self.way("Ravine path", WayKind::Lane, cut.clone(), 3.);

		// End stairs give every street an outdoor way down.
		let last = ladder.rows.len();
		for k in 0..last {
			self.end_stair(&ladder, k, k % 2 == 0 || k == 0);
		}

		// From the far abutment up to the summit.
		// Carry the deck on as an elevated street until the hillside meets it.
		let mut reach = 16.;
		while reach < 80.
			&& self.g(far + site.dir * (reach + 8.)) < site.deck - 2.
			&& (far + site.dir * reach).distance(civic) > 90.
		{
			reach += 8.;
		}
		let gate = p3(far + site.dir * reach, site.deck);
		let kind = if reach > 20. { WayKind::Gallery } else { WayKind::Boulevard };
		self.way("Bridge approach", kind, vec![p3(far, site.deck), gate], CrownSpan::WALK);
		self.way("Landing", WayKind::Square, vec![gate - Vec3::Y * 0.02], 4.5);
		let summit = self.lots[top].clone();
		let entry = summit.front();
		let porch = entry + p3((entry.xz() - summit.at).normalize() * 12., 0.);
		self.way("Summit approach", WayKind::Boulevard, vec![porch, entry], 3.5);
		let climb = self.link("Summit road", gate, porch, &Link::stairway())?;

		// Independent descent from a flank of the summit to the lower street.
		let (lo, hi) = ladder.extent(last);
		let goals = [ladder.street(last, lo - 24.), ladder.street(last, hi + 24.)];
		let cross = summit.world(vec3(0., 0., -14.));
		let mut choice: Option<(f32, Vec3, Vec3, Vec3)> = None;
		for s in [-1., 1.] {
			let e = summit.world(vec3(s * 38., 0., -14.));
			let o = e + p3((e.xz() - cross.xz()).normalize() * 12., 0.);
			for g in goals {
				// Prefer the pairing that stays clear of the bridgehead.
				let d =
					o.distance(g) + (200. - segment_distance(near, o.xz(), g.xz())).max(0.) * 3.;
				if choice.is_none_or(|c| d < c.0) {
					choice = Some((d, e, o, g));
				}
			}
		}
		let (_, exit, step, goal) = choice?;
		self.ladders.push(ladder.clone());
		self.way("Summit gate", WayKind::Street, vec![exit, step], 3.);
		let mut avoid = Link { grade: 0.26, ..Link::street() };
		avoid.avoid = climb.iter().step_by(4).map(|p| p.xz()).collect();
		avoid.berth = 4.;
		let end = if goal == goals[0] { ladder.street(last, lo) } else { ladder.street(last, hi) };
		let mut descent = match self.link("Descent road", step, goal, &avoid) {
			Some(path) => path,
			None => {
				avoid.berth = 0.;
				self.link("Descent road", step, goal, &avoid)?
			}
		};
		self.way("Descent road", WayKind::Street, vec![goal, end], 3.);
		descent.push(end);
		let goal = end;

		// Signature walk.
		let mut walk: Vec<(&'static str, Vec<Vec3>)> = vec![];
		let mut legs = vec![];
		let target = self.lots[rows[0][1]].at;
		for r in (1..last).rev() {
			let find =
				|f: CrownForm| rows[r].iter().copied().find(|&i| self.lots[i].block.form == f);
			let pick = if r == 1 { find(CrownForm::StairMarket) } else { find(CrownForm::Saffron) };
			let pick = pick.or_else(|| {
				rows[r].iter().copied().min_by(|&a, &b| {
					self.lots[a].at.distance(target).total_cmp(&self.lots[b].at.distance(target))
				})
			});
			legs.extend(pick);
		}
		legs.push(rows[0][1]);
		let off = p3(ladder.v * STREET, 0.);
		// Begin inside a hillside home on the lowest row.
		let first = self.lots[legs[0]].clone();
		let housed = matches!(
			first.block.form,
			CrownForm::Tenements | CrownForm::Townhouses | CrownForm::StairMarket
		);
		let home = first
			.plan()
			.doors
			.iter()
			.filter(|d| housed && d[0].y < 0.1)
			.map(|d| [first.world(d[0]), first.world(d[1])])
			.min_by(|a, b| a[0].distance(first.front()).total_cmp(&b[0].distance(first.front())));
		let mut at = first.front() + off;
		let start = match home {
			Some([outside, inside]) => {
				let deeper = inside + (inside - outside).normalize() * 1.5;
				let lane = outside + (outside - inside).normalize() * 0.6;
				let street = lane + p3(ladder.v * ((at - lane).xz().dot(ladder.v)), 0.);
				walk.push(("Hillside home", vec![deeper, inside, outside, street, at]));
				street
			}
			None => {
				let s = at - p3(ladder.u * 16., 0.);
				walk.push(("Lower street", vec![s, at]));
				s
			}
		};
		for &i in &legs {
			let lot = self.lots[i].clone();
			let f = lot.front() + off;
			walk.push(("street", vec![at, f, lot.front()]));
			walk.push((lot.block.form.name(), lot.route(0)));
			at = lot.rear() - off;
			walk.push(("street", vec![lot.rear(), at]));
		}
		walk.push(("High street", vec![at, ladder.street(0, 0.), p3(near, site.deck)]));
		walk.push(("High crossing", vec![p3(near, site.deck), p3(far, site.deck), gate]));
		walk.push(("Summit road", climb));
		walk.push(("Civic summit", vec![porch, entry, cross, exit, step]));
		walk.push(("Descent road", descent));
		walk.push(("Lower street", vec![goal, start]));
		self.walk = walk;

		// Keep the ravine below the crossing open.
		let ravine = self.land.drain(floor.xz(), along);
		for [a, b] in ravine.array_windows().skip(3) {
			self.open.push(Strip::between(*a, *b, 20.));
		}
		self.form.ravine = ravine;

		if let Some(o) = other {
			let second = self.summit(o, civic, 2, CrownStyle::Palm, "Second crown");
			self.centers.push(("Second crown", o, 0.9));
			let lot = self.lots[second].clone();
			let e = lot.front();
			let porch = e + p3((e.xz() - lot.at).normalize() * 12., 0.);
			let mine = self.ways.len();
			self.way("Summit approach", WayKind::Street, vec![e, porch], 3.);
			self.join("Ridge road", &[porch], mine, &Link::street());
		}
		self.saddle_market();
		let before = self.ways.len();
		self.join(
			"Ravine stair",
			&[cut[0], cut[cut.len() - 1]],
			before,
			&Link { half: 2., ..Link::stairway() },
		);
		Some(())
	}

	/// Leave out channel piers that would stand in a street.
	pub(super) fn clear_channel(&mut self) {
		let Some(mut c) = self.crossing.take() else { return };
		for i in 0..c.channel.len() {
			let p = c.world(c.channel[i].0);
			let s = Strip { p: p.xz(), dir: Vec2::X, half: Vec2::splat(2.) };
			let hit = self.ways.iter().any(|w| {
				(w.way.kind == WayKind::Square
					&& w.way.path[0].xz().distance(p.xz()) < w.way.half_width + 2.)
					|| w.way
						.path
						.array_windows()
						.any(|[a, b]| Strip::between(a.xz(), b.xz(), w.way.half_width).hits(s))
			});
			if hit {
				c.channel[i].1 = c.channel[i].0.y;
			}
		}
		self.crossing = Some(c);
	}

	/// Link the best of `ends` to the network laid before way `before`.
	pub(super) fn join(
		&mut self,
		name: &'static str,
		ends: &[Vec3],
		before: usize,
		link: &Link,
	) -> Option<Vec<Vec3>> {
		let mut picks: Vec<(f32, Vec3, Vec3)> = vec![];
		for &e in ends {
			let mut mine: Vec<(f32, Vec3, Vec3)> = vec![];
			for w in &self.ways[..before] {
				if matches!(
					w.name,
					"Landing"
						| "Doorstep" | "Ravine path"
						| "Ravine stair" | "End stair"
						| "Bridge approach"
						| "Summit approach"
						| "Summit gate" | "Viaduct stair"
				) || w.way.kind == WayKind::Gallery
				{
					continue;
				}
				for &p in w.way.path.iter().step_by(2).chain(w.way.path.last()) {
					let run = p.xz().distance(e.xz());
					if w.way.kind == WayKind::Stair {
						break;
					}
					let rise = (p.y - e.y).abs();
					if rise > run * 0.3 {
						continue;
					}
					mine.push((run + rise * 5., e, p));
				}
			}
			mine.sort_by(|a, b| a.0.total_cmp(&b.0));
			picks.extend(mine.into_iter().take(1));
		}
		picks.sort_by(|a, b| a.0.total_cmp(&b.0));
		for (_, e, p) in picks.into_iter().take(3) {
			if let Some(line) = self.find(e.xz(), p.xz(), link) {
				if let Some(path) = self.join_link(name, &line, e, p, link) {
					return Some(path);
				}
			}
		}
		None
	}

	/// Find ground for a free-standing ladder near `anchor`.
	pub(super) fn site_ladder(&self, anchor: Vec2, spread: f32, proto: &Ladder) -> Option<Ladder> {
		let mut best: Option<(f32, Ladder)> = None;
		let step = spread / 5.;
		for i in -5..=5 {
			for j in -5..=5 {
				let c = anchor + vec2(i as f32, j as f32) * step;
				let g = self.land.gradient(c, 50.);
				if g.length() < 0.03 || !self.inside(c, 150.) {
					continue;
				}
				let mut l = proto.clone();
				l.v = -g.normalize();
				l.u = l.v.perp();
				l.origin = Vec2::ZERO;
				l.origin = c - l.middle();
				l.top = 0.;
				l.settle(&self.land);
				let (mean, worst) = l.cost(&self.land);
				let score = mean * 3. + worst + c.distance(anchor) * 0.12;
				if best.as_ref().is_some_and(|b| score >= b.0) {
					continue;
				}
				if (0..l.rows.len()).all(|r| {
					let f = l.envelope(r);
					let f = Strip { half: f.half + vec2(6., 6.), ..f };
					self.free(f) && self.dry(f)
				}) {
					best = Some((score, l));
				}
			}
		}
		best.map(|b| b.1)
	}

	/// Build a free-standing ladder and tie it into the network.
	pub(super) fn settle_ladder(&mut self, l: Ladder, road: &'static str, link: &Link) -> bool {
		let before = self.ways.len();
		let (lots, taken) = (self.lots.len(), self.taken.len());
		self.build_ladder(&l);
		for k in 0..l.rows.len() {
			self.end_stair(&l, k, true);
		}
		let mut ends = vec![];
		for k in [0, l.rows.len()] {
			let (lo, hi) = l.extent(k);
			ends.push(l.street(k, lo));
			ends.push(l.street(k, hi));
		}
		if self.join(road, &ends, before, link).is_none() {
			// No walkable approach: leave the ground alone.
			self.lots.truncate(lots);
			self.taken.truncate(taken);
			self.ways.truncate(before);
			return false;
		}
		self.ladders.push(l);
		true
	}

	/// The trading centre at the saddle, or below it on some seeds.
	fn saddle_market(&mut self) {
		let form = self.form.clone();
		// Each variant trades at a different elevation below the saddle.
		let fall = -self.land.gradient(form.saddle, 80.).normalize_or(form.down);
		let across = form.axis.perp() * if fall.dot(form.axis.perp()) >= 0. { 1. } else { -1. };
		let offset = match self.variant {
			Variant::Dominant => across * 80.,
			Variant::Twin => -across * 160.,
			Variant::Crest => across * 300.,
		} + across * (self.h.unit(400) * 40.);
		let anchor = form.saddle + offset;
		let proto = self.ladder(anchor, Vec2::X, Vec2::Y, 0., false);
		let Some(mut l) = self
			.site_ladder(anchor, 200., &proto)
			.or_else(|| self.site_ladder(anchor, 450., &proto))
		else {
			return;
		};
		self.extend(&mut l, &[CrownForm::Tenements, CrownForm::Townhouses]);
		let at = l.middle();
		if self.settle_ladder(l, "Saddle road", &Link::street()) {
			self.centers.push(("Saddle market", at, 0.8));
		}
	}
}
