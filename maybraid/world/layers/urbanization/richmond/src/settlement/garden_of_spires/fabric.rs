//! Roads between wards, the neighbourhoods along them, infill and fringe.
use super::plan::Charge;
use super::ward::holds;
use super::*;

const GRADE: f32 = 0.12;

impl<G: SiteGround> City<'_, G> {
	fn crosses_ward(&self, a: Vec2, b: Vec2, skip: &[usize]) -> bool {
		let s = Strip::between(a, b, 3.);
		self.wards
			.iter()
			.enumerate()
			.any(|(i, w)| !skip.contains(&i) && grow(w.strip(), 2.).hits(s))
	}

	/// A graded road through `pts`. Ends keep their given levels.
	fn graded(
		&mut self,
		pts: &[Vec2],
		y0: Option<f32>,
		y1: Option<f32>,
		half: f32,
		style: StreetStyle,
	) -> Option<usize> {
		let mut flat = vec![pts[0]];
		for w in pts.windows(2) {
			let n = (w[0].distance(w[1]) / 14.).ceil().max(1.) as usize;
			for i in 1..=n {
				flat.push(w[0].lerp(w[1], i as f32 / n as f32));
			}
		}
		for w in pts.windows(2) {
			if self.wet(Strip::between(w[0], w[1], half + 2.)) {
				return None;
			}
		}
		let mut raw = Vec::with_capacity(flat.len());
		for &p in &flat {
			raw.push(self.height(p)? + 1.0);
		}
		let n = raw.len();
		let mut y = raw.clone();
		for _ in 0..3 {
			let prev = y.clone();
			for i in 1..n - 1 {
				y[i] = ((prev[i - 1] + 2. * prev[i] + prev[i + 1]) / 4.).max(raw[i] - 0.3);
			}
		}
		let seg: Vec<f32> = flat.windows(2).map(|w| w[0].distance(w[1])).collect();
		let total: f32 = seg.iter().sum();
		if let (Some(a), Some(b)) = (y0, y1) {
			if (a - b).abs() > total * GRADE {
				return None;
			}
		}
		if let Some(a) = y0 {
			y[0] = a;
		}
		if let Some(b) = y1 {
			y[n - 1] = b;
		}
		// Clamp to the cone reachable from each fixed end.
		let mut acc = 0.;
		for i in 0..n {
			if i > 0 {
				acc += seg[i - 1];
			}
			if let Some(a) = y0 {
				y[i] = y[i].clamp(a - acc * GRADE, a + acc * GRADE);
			}
			if let Some(b) = y1 {
				let r = total - acc;
				y[i] = y[i].clamp(b - r * GRADE, b + r * GRADE);
			}
		}
		for i in 1..n {
			let m = seg[i - 1] * GRADE;
			if y1.is_some() && i == n - 1 {
				break;
			}
			y[i] = if y0.is_some() {
				y[i].clamp(y[i - 1] - m, y[i - 1] + m)
			} else {
				y[i].max(y[i - 1] - m)
			};
		}
		for i in (0..n - 1).rev() {
			let m = seg[i] * GRADE;
			if y0.is_some() && i == 0 {
				break;
			}
			y[i] = y[i].clamp(y[i + 1] - m, y[i + 1] + m);
		}
		if y.iter().zip(&raw).any(|(a, b)| (a - b).abs() > 9.) {
			return None;
		}
		let path: Vec<Vec3> = flat.iter().zip(&y).map(|(&p, &h)| point(p, h)).collect();
		self.forms
			.extend(PadPlan::graded_polyline(&flat, &y, half + 2., PadParams::path()).forms);
		for w in flat.windows(2) {
			self.clearings.push(Rect::from_corners(w[0], w[1]).inflate(half + 1.));
		}
		Some(self.road(Road { path, half, style, level: false }))
	}

	pub fn link_wards(&mut self) {
		let mut used = vec![];
		for (li, (a, b)) in self.plan.links.clone().into_iter().enumerate() {
			let find = |s: usize| self.wards.iter().position(|w| w.seat == s);
			let (Some(a), Some(b)) = (find(a), find(b)) else { continue };
			let (wa, wb) = (self.wards[a].clone(), self.wards[b].clone());
			// Try exit pairs from the most direct outward.
			let mut pairs = vec![];
			for (ea, &(pa, da)) in wa.exits.iter().enumerate() {
				for (eb, &(pb, db)) in wb.exits.iter().enumerate() {
					if used.contains(&(a, ea)) || used.contains(&(b, eb)) {
						continue;
					}
					let d = (pb - pa).normalize_or_zero();
					let cost = pa.distance(pb) * (2. - 0.5 * da.dot(d) + 0.5 * db.dot(d));
					pairs.push((cost, ea, eb));
				}
			}
			pairs.sort_by(|x, y| x.0.total_cmp(&y.0));
			let sway = (self.hash.unit(900 + li as u32) - 0.5) * 0.3;
			'pair: for &(_, ea, eb) in pairs.iter().take(6) {
				let ((pa, da), (pb, db)) = (wa.exits[ea], wb.exits[eb]);
				let stub = (pa.distance(pb) * 0.25).clamp(8., 30.);
				let (qa, qb) = (pa + da * stub, pb + db * stub);
				let span = qb - qa;
				for s in [sway, 0., -sway, 0.25, -0.25] {
					let pts = if span.length() < 120. {
						vec![pa, qa, qb, pb]
					} else {
						vec![
							pa,
							qa,
							qa + span * 0.35 + span.perp() * s,
							qa + span * 0.7 - span.perp() * s * 0.5,
							qb,
							pb,
						]
					};
					let mid = &pts[1..pts.len() - 1];
					if mid.windows(2).any(|w| self.crosses_ward(w[0], w[1], &[])) {
						continue;
					}
					if self.graded(&pts, Some(wa.y), Some(wb.y), 4., StreetStyle::Street).is_some()
					{
						used.push((a, ea));
						used.push((b, eb));
						break 'pair;
					}
				}
			}
		}

		for wi in 0..self.wards.len() {
			let w = self.wards[wi].clone();
			for (e, &(p, d)) in w.exits.iter().enumerate() {
				if used.contains(&(wi, e)) {
					continue;
				}
				let k = 1000 + (wi * 10 + e) as u32;
				let reach = self.plan.seats.get(w.seat).map_or(240., |s| s.reach);
				let len = (reach - w.half.x).max(160.) + 200. + 80. * self.hash.unit(k);
				let mut pts = vec![p, p + d * 24.];
				let mut dir = d;
				let mut walked = 24.;
				let mut i = 0;
				while walked < len {
					let swing = (self.hash.unit(k * 7 + i) - 0.5) * 0.7;
					dir = Vec2::from_angle(swing).rotate(dir).lerp(d, 0.35).normalize();
					let last = pts[pts.len() - 1];
					let next = last + dir * 80.;
					if self.crosses_ward(last, next, &[wi])
						|| (next - center()).length() > self.plan.limit(next - center()) + 120.
					{
						break;
					}
					let s = Strip::between(last + dir * 10., next, 14.);
					if self.roads.iter().any(|r| !r.level && r.strips(10.).any(|t| t.hits(s))) {
						break;
					}
					pts.push(next);
					walked += 80.;
					i += 1;
				}
				while pts.len() > 2 {
					let style =
						if e == 2 && wi == 0 { StreetStyle::Lane } else { StreetStyle::Street };
					if self
						.graded(
							&pts,
							Some(w.y),
							None,
							if style == StreetStyle::Lane { 2.5 } else { 3.5 },
							style,
						)
						.is_some()
					{
						break;
					}
					pts.pop();
				}
			}
		}
		// Side lanes branch off at irregular angles, in two generations.
		let mut from = 0;
		for generation in 0..2 {
			let mains: Vec<usize> =
				(from..self.roads.len()).filter(|&i| !self.roads[i].level).collect();
			from = self.roads.len();
			for r in mains {
				let road = self.roads[r].clone();
				let len = road.length();
				let mut t = 45. + 30. * self.hash.unit(r as u32 * 13);
				let mut side = if r % 2 == 0 { 1. } else { -1. };
				while t < len - 30. {
					let (at, d) = road.sample(t);
					let (dens, _) = self.plan.density(at.xz());
					let k = self.next();
					let h = SeededHash::new(k);
					if dens > if generation == 0 { -0.05 } else { 0.15 } {
						let ang = side * (1.15 + 0.8 * h.unit(1));
						let dir = Vec2::from_angle(ang).rotate(d);
						let l1 = 90. + 40. * h.unit(2);
						let a = at.xz() + dir * l1;
						let b = a + Vec2::from_angle((h.unit(3) - 0.5) * 1.2).rotate(dir)
							* (60. + 50. * h.unit(4));
						let flip = at.xz() + Vec2::from_angle(-ang).rotate(d) * l1;
						for pts in [vec![at.xz(), a, b], vec![at.xz(), a], vec![at.xz(), flip]] {
							let clear = pts.windows(2).enumerate().all(|(i, w)| {
								let from = if i == 0 {
									w[0] + (w[1] - w[0]).normalize() * 30.
								} else {
									w[0]
								};
								let s = Strip::between(from, w[1], 40.);
								!self.crosses_ward(w[0], w[1], &[])
									&& !self
										.roads
										.iter()
										.enumerate()
										.any(|(j, o)| j != r && o.strips(6.).any(|q| q.hits(s)))
							});
							if clear
								&& self
									.graded(&pts, Some(at.y), None, 2.5, StreetStyle::Lane)
									.is_some()
							{
								break;
							}
						}
						side = -side;
					}
					t += 112. + 30. * h.unit(5);
				}
			}
		}
	}

	fn choose(&self, dens: f32, charge: Charge, h: SeededHash, lane: bool) -> QuarterKind {
		use PrecinctUse::*;
		let g = |k, d| QuarterKind::Garth(Precinct::new(k, d));
		let u = h.unit(1);
		if dens > 0.58 {
			match u {
				u if u < 0.3 => QuarterKind::Housing(Housing::Medina(0)),
				u if u < 0.55 => g(Residences, 3),
				u if u < 0.75 => g(Workshops, 3),
				u if u < 0.8 => g(Market, 2),
				u if u < 0.94 => QuarterKind::Housing(Housing::Alley(0)),
				_ => g(ServiceYard, 2),
			}
		} else if dens > 0.36 {
			match (charge, u) {
				(Charge::Pilgrims, u) if u < 0.15 => g(Market, 2),
				(Charge::Gardens, u) if u < 0.35 => g(Nursery, 1),
				(_, u) if u < 0.4 => g(Residences, 2),
				(_, u) if u < 0.55 => g(Workshops, 1),
				(_, u) if u < 0.63 => QuarterKind::Housing(Housing::RentalCourt),
				(_, u) if u < 0.7 => QuarterKind::Housing(Housing::Alley(0)),
				(_, u) if u < 0.78 => QuarterKind::Housing(Housing::ShopLane),
				(_, u) if u < 0.82 => g(Baths, 1),
				(_, u) if u < 0.93 => g(Nursery, 1),
				_ => g(ServiceYard, 1),
			}
		} else if dens > 0.24 && !lane && u < 0.6 {
			g(if u < 0.4 { Residences } else { Nursery }, 1)
		} else if u > 0.85 {
			g(Nursery, 0)
		} else {
			g(GardenHomes, u8::from(dens > 0.))
		}
	}

	pub fn line_roads(&mut self) {
		// A few outlying landmarks claim frontage before ordinary blocks.
		let outer: Vec<usize> = (0..self.roads.len()).filter(|&i| !self.roads[i].level).collect();
		let mut extras = vec![
			QuarterKind::HangingCloisters(CloisterSite { form: None, rise: 0 }),
			QuarterKind::SpireCourt(SpireSite {
				form: None,
				plot: Some(SpirePlot::Wedge),
				rank: SpireRank::Minor,
			}),
		];
		if self.plan.layout == Layout::Crown {
			extras.push(QuarterKind::Choir);
			extras.push(QuarterKind::SpireCourt(SpireSite {
				form: Some(SpireForm::Sovereign),
				plot: Some(SpirePlot::Stepped),
				rank: SpireRank::Minor,
			}));
		} else {
			extras.push(QuarterKind::Raincourt);
			extras.push(QuarterKind::HangingCloisters(CloisterSite {
				form: Some(CloisterForm::Fork),
				rise: 0,
			}));
		}
		for (i, kind) in extras.into_iter().enumerate() {
			let seed = self.next();
			'find: for pass in 0..outer.len() {
				let r = outer[(pass + i * 3 + self.plan.seed as usize) % outer.len()];
				let road = self.roads[r].clone();
				let mut t = 60.;
				while t < road.length() - 40. {
					let (at, d) = road.sample(t);
					if self.plan.density(at.xz()).0 > 0.1 {
						for side in [1., -1.] {
							if self.fit_lot(kind, seed, &road, at, d.perp() * side, 2.) {
								break 'find;
							}
						}
					}
					t += 12.;
				}
			}
		}
		for r in outer {
			let road = self.roads[r].clone();
			let len = road.length();
			for side in [-1., 1.] {
				let mut t = 14.;
				while t < len - 20. {
					let (at, d) = road.sample(t);
					let seed = self.next();
					let h = SeededHash::new(seed);
					let probe = at.xz() + d.perp() * side * 28.;
					let (dens, charge) = self.plan.density(probe);
					if dens < -0.6 || h.unit(9) > 1.2 + dens {
						t += 30.;
						continue;
					}
					let kind = self.choose(dens, charge, h, road.style == StreetStyle::Lane);
					if self.fit_lot(
						kind,
						seed,
						&road,
						at,
						d.perp() * side,
						if dens > 0.3 { 0.2 } else { 2. },
					) {
						t += kind.reservation().x * 2.
							+ if dens > 0.3 {
								0.5
							} else {
								3. + 24. * (0.3 - dens).max(0.) * h.unit(8)
							};
					} else {
						t += 6.;
					}
				}
			}
		}
	}

	/// Press further blocks against the backs of the frontage near the
	/// core. Each is reached through the lane of the block before it.
	pub fn backfill(&mut self) {
		let mut i = 0;
		while i < self.lots.len() {
			let lot = self.lots[i].clone();
			i += 1;
			let QuarterKind::Garth(p) = lot.kind else { continue };
			if p.density < 2 || self.wards.iter().any(|w| holds(w.strip(), lot.at)) {
				continue;
			}
			let (dens, charge) = self.plan.density(lot.at);
			if dens < 0.4 {
				continue;
			}
			let Some((door, n)) = lot.gate(GateRole::Side) else { continue };
			let seed = self.next();
			let h = SeededHash::new(seed);
			let kind = match self.choose(dens.max(0.6), charge, h, true) {
				k @ QuarterKind::Garth(_) => k,
				_ => QuarterKind::Garth(Precinct::new(
					if h.unit(3) < 0.6 { PrecinctUse::Residences } else { PrecinctUse::Workshops },
					3,
				)),
			};
			// Align the new lane with the old one.
			let Some(g) = kind.precinct_entrance(seed) else { continue };
			let yaw = yaw_to(-n);
			let half = kind.reservation();
			let at = door.xz() + n * (half.y + 0.3) - turn(yaw, Vec2::new(g.x, 0.));
			let s = rect(at, yaw, half);
			if !self.free(grow(s, -0.1)) || self.wards.iter().any(|w| grow(w.strip(), 3.).hits(s)) {
				continue;
			}
			let Some((lo, hi, _)) = self.relief(s) else { continue };
			if hi - door.y > 7. || door.y - lo > 9. || self.wet(s) {
				continue;
			}
			self.place(Lot::new(kind, seed, at, yaw, door.y));
		}
	}

	fn fit_lot(
		&mut self,
		kind: QuarterKind,
		seed: u32,
		road: &Road,
		door: Vec3,
		n: Vec2,
		gap: f32,
	) -> bool {
		let half = kind.reservation();
		let (front, gate, setback) = match kind {
			QuarterKind::Housing(_) => (-1., Vec2::new(0., -half.y), 2.75),
			k if k.garth() => match k.precinct_entrance(seed) {
				Some(g) => (1., g, 0.3),
				None => return false,
			},
			k => match k.precinct_entrance(seed) {
				Some(g) => (g.y.signum(), g, 4.),
				None => return false,
			},
		};
		let yaw = yaw_to(-n * front);
		let at = door.xz() + n * (road.half + setback + half.y) - turn(yaw, Vec2::new(gate.x, 0.));
		let s = rect(at, yaw, half);
		if !self.free(grow(s, gap)) || self.wards.iter().any(|w| grow(w.strip(), 3.).hits(s)) {
			return false;
		}
		let Some((lo, hi, _)) = self.relief(s) else { return false };
		let limit = match kind {
			QuarterKind::Garth(Precinct {
				kind: PrecinctUse::GardenHomes | PrecinctUse::Nursery,
				..
			}) => 11.,
			k if k.garth() || matches!(k, QuarterKind::Housing(_)) => 8.,
			_ => 12.,
		};
		if hi - door.y > limit || door.y - lo > limit + 3. || self.wet(s) {
			return false;
		}
		let mut kind = kind;
		if let QuarterKind::HangingCloisters(site) = kind {
			let rear = at + turn(yaw, Vec2::new(0., -half.y + 7.));
			let rise = self.height(rear).unwrap_or(door.y) - door.y;
			kind = QuarterKind::HangingCloisters(site.fitted(rise.max(0.)));
		}
		let lot = Lot::new(kind, seed, at, yaw, door.y);
		let mouth = lot.world(vec3(gate.x, 0., gate.y));
		let start = door + point(n * (road.half - 0.3), 0.);
		if setback > 1. && !matches!(kind, QuarterKind::Housing(_)) {
			let path = vec![start, mouth];
			self.connect(start, |o| GarthWorks::Street {
				path: local(&path, o),
				half_width: 2.5,
				style: StreetStyle::Lane,
			});
		} else if kind.garth() {
			let path = vec![start, mouth + point(n * 0.5, 0.)];
			self.aprons(&path);
		}
		if gap > 0. {
			self.taken.push(grow(s, gap));
		}
		self.place(lot);
		true
	}

	fn aprons(&mut self, path: &[Vec3]) {
		let path = path.to_vec();
		self.forms.extend(
			PadPlan::graded_polyline(
				&[path[0].xz(), path[1].xz()],
				&[path[0].y, path[1].y],
				3.,
				PadParams { berm: 0., ease: 4., round: 0. },
			)
			.forms,
		);
	}

	/// Fill what is left inside the wards and along busy streets.
	pub fn infill(&mut self) {
		for wi in 0..self.wards.len() {
			let w = self.wards[wi].clone();
			let mut plots = vec![];
			for &r in &w.roads {
				let road = self.roads[r].clone();
				for seg in road.path.windows(2) {
					let (a, b) = (seg[0].xz(), seg[1].xz());
					let len = a.distance(b);
					if len < 8. {
						continue;
					}
					let d = (b - a) / len;
					for side in [-1., 1.] {
						let n = d.perp() * side;
						let mut t = 3.;
						while t < len - 3. {
							let mut placed = false;
							for (kind, half) in [
								(GarthPlotKind::Infill, Vec2::new(6., 7.)),
								(GarthPlotKind::Infill, Vec2::new(4.5, 5.5)),
								(GarthPlotKind::Pocket, Vec2::new(4., 4.)),
								(GarthPlotKind::Stalls, Vec2::new(4.6, 2.6)),
								(GarthPlotKind::Pocket, Vec2::new(3., 3.)),
							] {
								let at = a + d * (t + half.x) + n * (road.half + half.y);
								let yaw = yaw_to(n);
								let s = rect(at, yaw, half);
								if corners(s).iter().all(|c| holds(w.strip(), *c))
									&& self.free(grow(s, -0.05))
								{
									let k = self.next();
									let kind =
										if kind == GarthPlotKind::Infill && k.is_multiple_of(5) {
											GarthPlotKind::Pocket
										} else {
											kind
										};
									self.taken.push(s);
									plots.push((kind, point(at, w.y), yaw, half));
									t += half.x * 2.;
									placed = true;
									break;
								}
							}
							if !placed {
								t += 2.;
							}
						}
					}
				}
			}
			// Residual ground behind the frontage becomes walled gardens.
			let mut x = -w.half.x + 8.;
			while x < w.half.x - 6. {
				let mut z = -w.half.y + 8.;
				while z < w.half.y - 6. {
					for (kind, r) in [
						(GarthPlotKind::Infill, 9.),
						(GarthPlotKind::Shrine, 6.),
						(GarthPlotKind::Pocket, 4.5),
					] {
						let at = w.w(x, z);
						let s = rect(at, w.yaw, Vec2::splat(r));
						if corners(s).iter().all(|c| holds(w.strip(), *c)) && self.free(s) {
							let k = self.next();
							let kind = match kind {
								GarthPlotKind::Shrine if !k.is_multiple_of(8) => {
									GarthPlotKind::Pocket
								}
								GarthPlotKind::Infill if k.is_multiple_of(3) => {
									GarthPlotKind::Pocket
								}
								other => other,
							};
							self.taken.push(s);
							plots.push((kind, point(at, w.y), w.yaw, Vec2::splat(r)));
							break;
						}
					}
					z += 6.;
				}
				x += 6.;
			}
			// Pave the whole terrace so no grass shows between plots.
			let o = w.p(0., 0.) - Vec3::Y * 0.06;
			let (yaw, half) = (w.yaw, w.half);
			self.connect(o, |_| GarthWorks::Plaza { at: Vec3::ZERO, half, yaw });
			for chunk in plots.chunks(24) {
				self.liminal(chunk.to_vec());
			}
		}
	}

	pub fn fringe(&mut self) {
		use GarthPlotKind::*;
		let outer: Vec<usize> = (0..self.roads.len()).filter(|&i| !self.roads[i].level).collect();
		for r in outer {
			let road = self.roads[r].clone();
			let len = road.length();
			let mut plots = vec![];
			// A pilgrim gate where the road leaves the built city.
			let mut gated = false;
			for side in [-1., 1.] {
				let mut t = 12.;
				while t < len - 6. {
					let (at, d) = road.sample(t);
					let h = SeededHash::new(self.next());
					let n = d.perp() * side;
					let (dens, _) = self.plan.density(at.xz() + n * 15.);
					let u = h.unit(1);
					let kind = if dens > 0.3 {
						[Pocket, Infill, Stalls, Tree, Infill][(u * 4.99) as usize]
					} else if dens > 0. {
						[
							Cottage, Shrine, Pocket, Terrace, Tree, Cottage, Orchard, Cottage,
							Tree, Terrace,
						][(u * 9.99) as usize]
					} else {
						[
							Orchard, Cottage, Shrine, Grove, Orchard, Terrace, Grove, Orchard,
							Grove, Cottage,
						][(u * 9.99) as usize]
					};
					if !gated && dens < 0.05 && road.style == StreetStyle::Street && t > 60. {
						gated = true;
						plots.push((Gate, at, yaw_to(d), Vec2::new(road.half + 3.5, 2.)));
					}
					let half = kind.half();
					let off =
						road.half + half.y + if dens > 0.3 { 0.5 } else { 2. + 8. * h.unit(2) };
					let c = at.xz() + n * off;
					let yaw = yaw_to(n);
					let s = rect(c, yaw, half);
					t += if dens > 0.3 { 8. } else { 16. + 20. * h.unit(3) };
					if !self.free(grow(s, 1.))
						|| self.wards.iter().any(|w| grow(w.strip(), 4.).hits(s))
						|| self.wet(s)
					{
						continue;
					}
					let Some((lo, hi, _)) = self.relief(s) else { continue };
					let natural = matches!(kind, Grove | Orchard);
					let y = if natural {
						self.height(c).unwrap_or(lo)
					} else {
						at.y.max(hi - 1.).min(at.y + 2.)
					};
					if hi - lo > if natural { 8. } else { 4.5 }
						|| (!natural && (hi - y > 1.5 || y - lo > 4.))
					{
						continue;
					}
					if !natural {
						self.forms.extend(
							PadPlan::building_skirt(
								c,
								half,
								yaw,
								y,
								PadParams { berm: 0.5, ease: 6., round: 1. },
							)
							.forms,
						);
					} else {
						self.forms.extend(
							PadPlan::building_skirt(
								c,
								half,
								yaw,
								y,
								PadParams { berm: 0., ease: 10., round: 2. },
							)
							.forms,
						);
					}
					self.taken.push(s);
					plots.push((kind, point(c, y), yaw, half));
					t += half.x;
				}
			}
			for chunk in plots.chunks(16) {
				self.liminal(chunk.to_vec());
			}
		}
		// Trees soften the open ground left between the inner wards.
		let mut plots = vec![];
		for i in -16..=16 {
			for j in -16..=16 {
				let h = SeededHash::new(self.next());
				let c = self.wards[0].at
					+ Vec2::new(i as f32 + h.unit(1) - 0.5, j as f32 + h.unit(2) - 0.5) * 26.;
				if self.plan.density(c).0 < 0.4 || h.unit(3) < 0.3 {
					continue;
				}
				let s = rect(c, 0., Copse.half());
				if !self.free(grow(s, 2.))
					|| self.wards.iter().any(|w| grow(w.strip(), 6.).hits(s))
					|| self.wet(s)
				{
					continue;
				}
				let Some((lo, hi, mean)) = self.relief(s) else { continue };
				if hi - lo > 3. {
					continue;
				}
				self.taken.push(s);
				plots.push((Copse, point(c, mean), 0., Copse.half()));
			}
		}
		let tile = |p: Vec3| ((p.x / 200.).floor() as i32, (p.z / 200.).floor() as i32);
		plots.sort_by_key(|p| tile(p.1));
		for chunk in plots.chunk_by(|a, b| tile(a.1) == tile(b.1)) {
			self.liminal(chunk.to_vec());
		}
		// Scattered groves and orchards soften the outline.
		let mut plots = vec![];
		for i in 0..160 {
			let h = SeededHash::new(self.next());
			let d = Vec2::from_angle(h.unit(1) * TAU);
			let lim = self.plan.limit(d);
			let c = center() + d * (lim * (0.55 + 0.4 * h.unit(2)) + 120. * h.unit(3));
			let kind = if i % 3 == 0 {
				Orchard
			} else if i % 11 == 0 {
				Shrine
			} else {
				Grove
			};
			let half = kind.half();
			let yaw = h.unit(4) * TAU;
			let s = rect(c, yaw, half);
			if !self.free(grow(s, 6.))
				|| self.wards.iter().any(|w| grow(w.strip(), 10.).hits(s))
				|| self.wet(s)
			{
				continue;
			}
			let Some((lo, hi, mean)) = self.relief(s) else { continue };
			if hi - lo > if kind == Grove { 8. } else { 4. } {
				continue;
			}
			self.forms.extend(
				PadPlan::building_skirt(
					c,
					half,
					yaw,
					mean,
					PadParams { berm: 0., ease: 10., round: 2. },
				)
				.forms,
			);
			self.taken.push(s);
			plots.push((kind, point(c, mean), yaw, half));
		}
		plots.sort_by(|a, b| {
			let key = |p: Vec3| ((p.x / 250.).floor() as i32, (p.z / 250.).floor() as i32);
			key(a.1).cmp(&key(b.1))
		});
		for chunk in plots.chunk_by(|a, b| a.1.distance(b.1) < 200.) {
			for part in chunk.chunks(8) {
				self.liminal(part.to_vec());
			}
		}
	}

	/// Graded earth only ever rises, and the skirts of neighbouring plots
	/// lift it over the paving. Sink the bed of every outer road, then cut
	/// level steps wherever the composed ground still breaks through.
	pub fn bed_roads(&mut self) {
		const BED: f32 = 0.35;
		for form in &mut self.forms {
			if let PadForm::Grade { height_a, height_b, .. } = form {
				*height_a -= BED;
				*height_b -= BED;
			}
		}
		let mut forms = self.forms.clone();
		for lot in &self.lots {
			forms.extend(lot_pad(lot).forms);
		}
		let pads = PadComplex::from(&PadPlan { height: 0., forms });
		let mut cuts = vec![];
		for road in self.roads.iter().filter(|r| !r.level) {
			for w in road.path.windows(2) {
				let d = w[1].xz() - w[0].xz();
				let len = d.length();
				if len < 0.1 {
					continue;
				}
				let n = (len / 3.).ceil();
				let side = d.perp() / len;
				for i in 0..n as usize {
					let a = w[0].lerp(w[1], i as f32 / n);
					let b = w[0].lerp(w[1], (i + 1) as f32 / n);
					let mid = a.midpoint(b);
					if self.wards.iter().any(|w| holds(grow(w.strip(), 2.5), mid.xz())) {
						continue;
					}
					let mut worst = f32::NEG_INFINITY;
					for p in [a, mid, b] {
						for o in [-1.1, 0., 1.1] {
							let q = p.xz() + side * road.half * o;
							if let Some(raw) = self.ground.height_at(q.x, q.y) {
								worst = worst.max(pads.modify_elevation(raw, q.x, q.y) - p.y);
							}
						}
					}
					if worst < -0.05 {
						continue;
					}
					// Deep cuttings take a wider bank.
					let ease = (3. + 2. * worst).clamp(3., 10.);
					cuts.push(PadForm::Flatten {
						center: mid.xz(),
						building_half_extents: Vec2::new(road.half + 0.6, len / n / 2. + 0.05),
						yaw: yaw_to(d),
						height: a.y.min(b.y) - BED,
						params: PadParams { berm: 0., ease, round: 0. },
					});
				}
			}
		}
		self.forms.extend(cuts);
	}

	/// The signature walk: in from the east along the service lane, under
	/// the aqueduct, down the east lane, up through the cloisters, over the
	/// bridge into the spire gallery and home by the service side.
	pub fn signature(&mut self) {
		let Some(w) = self.wards.first().cloned() else { return };
		let (Some(s), Some(c)) = (w.spire, w.cloister) else { return };
		let (spire, cloister) = (self.lots[s].clone(), self.lots[c].clone());
		let (Some((cgate, _)), Some((sgate, _)), Some((sservice, _))) = (
			cloister.gate(GateRole::Public),
			spire.gate(GateRole::Public),
			spire.gate(GateRole::Service),
		) else {
			return;
		};
		let back = ward::BACK;
		let fore = ward::FORE;
		let mut approach = vec![];
		// Begin among the orchards on the eastern road, passing through an
		// annex when the road leads into one.
		let east = w.p(w.half.x, fore);
		let leaving = |at: Vec3, level: bool| {
			self.roads.iter().find_map(|r| {
				let end = r.path[r.path.len() - 1];
				if r.level != level {
					None
				} else if r.path[0].distance(at) < 1. {
					Some(r.path.clone())
				} else if end.distance(at) < 1. {
					Some(r.path.iter().rev().copied().collect())
				} else {
					None
				}
			})
		};
		let mut out = leaving(east, false).unwrap_or_default();
		if let Some(&end) = out.last() {
			let annex = self.wards.iter().any(|a| {
				a.charge == Charge::Annex && a.exits.iter().any(|e| e.0.distance(end.xz()) < 1.)
			});
			if let Some(through) = leaving(end, true).filter(|_| annex) {
				let far = through[through.len() - 1];
				if let Some(beyond) = leaving(far, false) {
					out.push(far);
					out.extend(beyond.into_iter().skip(1));
				}
			}
		}
		let mut acc = 0.;
		for seg in out.windows(2) {
			acc += seg[0].distance(seg[1]);
			approach.push(seg[1]);
			if acc > 400. || (acc > 240. && self.plan.density(seg[1].xz()).0 < 0.1) {
				break;
			}
		}
		approach.reverse();
		let cg = w.l(cgate.xz()).x;
		approach.extend([
			east,
			w.p(63., fore),
			w.p(63., back),
			w.p(0., back),
			w.p(0., fore),
			w.p(cg, fore),
		]);
		self.walks.push(("approach", approach));

		let mut climb = vec![w.p(cg, fore)];
		climb.extend(cloister.route("climb"));
		climb.extend(cloister.route("high approach").into_iter().skip(1));
		climb.extend(w.bridge.iter().rev().skip(1));
		let high = spire.route("high approach");
		climb.extend(high.iter().rev().skip(1));
		// Continue from the ambulatory to the crown gallery.
		let up = spire.route("climb");
		let room = high[0];
		if let Some(i) = up.iter().rposition(|p| p.distance(room) < 0.01) {
			climb.extend(up[i + 1..].iter().copied());
		}
		self.walks.push(("ascent", climb));

		let mut home = vec![];
		if let Some(i) = up.iter().position(|p| p.distance(room) < 0.01) {
			home.extend(up[..=i].iter().rev().copied());
		}
		let service = spire.route("service");
		let last = service[service.len() - 1];
		// Leave the nave for the service route.
		let g = spire
			.contract
			.as_ref()
			.and_then(|c| c.find(GateRole::Public))
			.map_or(0., |g| g.at.x);
		let lz = turn(-spire.yaw, last.xz() - spire.at).y;
		let depth = |p: Vec3| turn(-spire.yaw, p.xz() - spire.at).y;
		if let Some(i) = home.iter().position(|p| p.y < w.y + 0.1 && depth(*p) > lz) {
			home.truncate(i);
		}
		home.push(spire.world(vec3(g, 0., lz)));
		home.extend(service.iter().rev());
		let sv = w.l(sservice.xz()).x;
		home.extend([w.p(sv, back), w.p(-w.half.x, back)]);
		self.walks.push(("return", home));

		let sg = w.l(sgate.xz()).x;
		let mut gate =
			vec![point(w.square, w.y) + point(turn(w.yaw, Vec2::new(0., -8.)), 0.), w.p(sg, fore)];
		if let Some(i) = up.iter().position(|p| p.distance(room) < 0.01) {
			gate.extend(up[..=i + 2].iter().copied());
		}
		self.walks.push(("gate", gate));
	}
}
