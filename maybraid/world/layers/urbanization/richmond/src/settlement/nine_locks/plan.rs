//! The coarse plan: where the weir stands, how the water is divided into
//! pounds and basins, where bridges cross and which districts grow.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pattern {
	/// Tight island-and-basin city around the weir.
	Basins,
	/// Long riverfront led by one bank.
	Riverfront,
}

impl Pattern {
	pub fn of(seed: u32) -> Self {
		if seed % 2 == 0 {
			Self::Basins
		} else {
			Self::Riverfront
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Use {
	/// Continuous commercial waterfront.
	Trade,
	/// Warehouses, dye works and wharves.
	Work,
	/// Canal housing.
	Homes,
	/// Scattered mills and waterside homes.
	Loose,
	/// Nothing built from this bank.
	Bare,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Crossing {
	pub at: f32,
	pub kind: SpanKind,
}

#[derive(Clone, Debug)]
pub(super) struct Cut {
	pub name: &'static str,
	pub a: Vec2,
	pub b: Vec2,
	pub half: f32,
	pub level: f32,
	pub fall: f32,
	pub quay: [f32; 2],
	pub banks: [Use; 2],
	pub caps: [f32; 2],
	pub mouths: [Vec<(f32, f32)>; 2],
	pub inlets: [Vec<(f32, f32)>; 2],
	pub crossings: Vec<Crossing>,
	pub overlap: f32,
	/// Depth of the level terrace behind each quay.
	pub terrace: [f32; 2],
}

impl Cut {
	pub fn new(
		name: &'static str,
		a: Vec2,
		b: Vec2,
		half: f32,
		level: f32,
		quay: f32,
		banks: [Use; 2],
	) -> Self {
		let q = |u: Use| if u == Use::Bare { 0. } else { quay };
		Self {
			name,
			a,
			b,
			half,
			level,
			fall: 0.,
			quay: [q(banks[0]), q(banks[1])],
			banks,
			caps: [0.; 2],
			mouths: Default::default(),
			inlets: Default::default(),
			crossings: vec![],
			overlap: 0.,
			terrace: [0.; 2],
		}
	}
	pub fn len(&self) -> f32 {
		self.a.distance(self.b)
	}
	pub fn frame(&self) -> Frame {
		Frame { o: self.a, axis: (self.b - self.a).normalize() }
	}
	pub fn deck(&self) -> f32 {
		self.level + FREEBOARD
	}
	pub fn strip(&self) -> Strip {
		Strip::between(self.a, self.b, self.half)
	}
	/// Frame on bank `i` at distance `t`, `off` metres behind the water
	/// edge, with local +Z pointing inland.
	pub fn bank(&self, i: usize, t: f32, off: f32) -> Frame {
		let s = side(i);
		self.frame().child(s * (self.half + off), t, vec2(s, 0.))
	}
}

pub(super) fn side(i: usize) -> f32 {
	if i == 0 {
		-1.
	} else {
		1.
	}
}

pub(super) fn bank_of(s: f32) -> usize {
	usize::from(s > 0.)
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Center {
	pub at: Vec2,
	pub pull: f32,
	pub reach: f32,
	#[cfg_attr(not(test), allow(dead_code))]
	pub name: &'static str,
}

pub(super) struct Plan {
	pub seed: u32,
	pub h: SeededHash,
	pub pattern: Pattern,
	/// City frame: origin at the weir, +Z downstream.
	pub f: Frame,
	pub weir: f32,
	pub weir_seed: u32,
	/// Side of the feeder and working basin; the civic side is opposite.
	pub works: f32,
	pub head: f32,
	pub tail: f32,
	pub cuts: Vec<Cut>,
	pub centers: Vec<Center>,
	pub outline: Vec<Vec2>,
	pub river: River,
	/// Lateral offset of the feeder axis and its extent along the frame.
	pub feeder_x: f32,
	pub feeder_z: [f32; 2],
	/// Island half width and extent in the basin pattern.
	pub island: Option<(f32, f32, f32)>,
	pub width: f32,
	/// Index of the cut just below the weir.
	pub below: usize,
	pub market: QuarterKind,
	/// Cut and position reserved for the exchange.
	pub market_at: Option<(usize, f32)>,
	/// Stretch of the natural river replaced by engineered water.
	pub reach: [f32; 2],
	/// Rise from the incoming river to the highest pound.
	pub lift: f32,
}

/// Reject crossings the weir cannot span or that would drown it.
pub(super) fn crossing_ok<S: SiteGround>(
	river: &River,
	d: f32,
	reach: f32,
	land: &mut Land<S>,
) -> Option<(Frame, f32)> {
	if d < 400. || d > river.length() - 400. {
		return None;
	}
	let s = river.at(d);
	// Align the straight core with the chord of the whole engineered reach.
	let axis = (river.at(d + reach).at - river.at(d - 230.).at).normalize_or(Vec2::Y);
	let mut f = Frame { o: s.at, axis };
	let (mut lo, mut hi) = (f32::MAX, f32::MIN);
	let mut k = -230.;
	while k <= reach {
		let x = f.local(river.at(d + k).at).x;
		lo = lo.min(x);
		hi = hi.max(x);
		k += 20.;
	}
	// Centre the core on the meander belt, keeping the weir astride the river.
	let shift = ((lo + hi) * 0.5).clamp(-30., 30.);
	f.o = f.at(shift, 0.);
	let drift = (hi - shift).max(shift - lo);
	if drift > 120. || !(4. ..=45.).contains(&s.half) {
		return None;
	}
	let drop = river.at(d - 100.).level - river.at(d + 100.).level;
	if !(-0.2..=6.).contains(&drop) {
		return None;
	}
	// Both banks must offer buildable landings.
	let mut cost = drift;
	for e in [-1., 1.] {
		let (lo, hi, _) = land.survey(f.strip(e * 70., 0., vec2(14., 60.)))?;
		if hi - s.level > 22. || s.level - lo > 14. {
			return None;
		}
		let (lo, hi, _) = land.survey(f.strip(e * 170., 0., vec2(60., 120.)))?;
		if hi - s.level > 40. || s.level - lo > 25. {
			return None;
		}
		cost += 2. * (hi - s.level).max(0.);
	}
	let drift = cost;
	Some((f, drift))
}

impl Plan {
	pub fn new<S: SiteGround>(seed: u32, river: &River, land: &mut Land<S>) -> Option<Self> {
		let h = SeededHash::new(mix(seed, 0x10c5));
		let pattern = Pattern::of(seed);
		let mid = river.nearest(reservation_center());
		// The basin city sits upstream of center to leave room below the
		// weir; the riverfront shifts along the valley with the seed.
		let bias = match pattern {
			Pattern::Basins => -160. + (h.unit(1) - 0.5) * 120.,
			Pattern::Riverfront => -60. + (h.unit(1) - 0.5) * 300.,
		};
		let reach = if pattern == Pattern::Basins { 480. } else { 380. };
		let mut found: Option<(Frame, f32, f32)> = None;
		for k in -8..=8 {
			let at = mid + bias + k as f32 * 30.;
			if let Some((f, cost)) = crossing_ok(river, at, reach, land) {
				let cost = cost + (k as f32).abs() * 4. + h.unit(400 + (k + 8) as u32) * 15.;
				if found.is_none_or(|b| cost < b.2) {
					found = Some((f, at, cost));
				}
			}
		}
		let (f, d, _) = found?;

		// Which bank has more usable land?
		let mut room = [0.; 2];
		for (i, r) in room.iter_mut().enumerate() {
			for z in [-200., 0., 200., 400.] {
				for x in [150., 250., 350.] {
					let p = f.at(side(i) * x, z);
					if let Some(y) = land.height(p) {
						*r += (1. - ((y - river.at(d).level).abs() / 30.)).max(0.);
					}
				}
			}
		}
		let lead = if (room[0] - room[1]).abs() > 3. {
			if room[1] > room[0] {
				1.
			} else {
				-1.
			}
		} else if h.unit(2) < 0.5 {
			1.
		} else {
			-1.
		};
		let works = -lead;

		let (up_len, down_len) = match pattern {
			Pattern::Basins => (340. + h.unit(3) * 100., 760. + h.unit(4) * 80.),
			Pattern::Riverfront => (560. + h.unit(3) * 200., 640. + h.unit(4) * 200.),
		};
		let up_len = up_len.min(d - 60.);
		let down_len = down_len.min(river.length() - d - 60.);

		// Levels. The lowest pound meets the natural river. The core is
		// impounded so that its quays lie near the surrounding banks.
		let low = river.at(d + down_len).level + 0.1;
		let mut banks = |zs: &[f32]| {
			let mut bank = vec![];
			for &z in zs {
				for x in [-220., -130., -60., 60., 130., 220.] {
					let p = f.at(x, z);
					if land.wet(p).is_none() {
						bank.extend(land.height(p));
					}
				}
			}
			bank.sort_by(f32::total_cmp);
			bank.get(bank.len() * 2 / 5).copied().unwrap_or(low)
		};
		let below = banks(&[50., 150., 250., 350.]);
		let above = banks(&[-250., -180., -120.]);
		let natural = (river.at(d - up_len).level - low).max(0.);
		let n_down = 1 + usize::from(below - low > 4. || h.unit(6) < 0.5);
		let fall = (below - FREEBOARD + 0.3 - low)
			.clamp(1.2 + 0.4 * n_down as f32, 6.)
			.max((natural * 0.6).min(8.));
		let step = fall / n_down as f32;
		let tail = low + fall;
		// A higher terrace upstream raises the head held by the weir.
		let rise = (above - FREEBOARD - 0.3 - tail).clamp(0., 3.6);
		let head = tail + (0.8 + h.unit(8) * 0.6).max((natural - fall) * 0.4).max(rise);
		let n_up = if natural - fall > 3. { 2 } else { 1 };
		let up_step = ((natural - fall - (head - tail)) / n_up as f32).max(0.7 + h.unit(5) * 0.5);
		let weir = tail + FREEBOARD - WeirPlan::QUAY;

		let mut plan = Self {
			seed,
			h,
			pattern,
			f,
			weir,
			weir_seed: mix(seed, 0x100_0077),
			works,
			head,
			tail,
			cuts: vec![],
			centers: vec![],
			outline: vec![],
			river: river.clone(),
			feeder_x: works * FEEDER_X,
			feeder_z: [-FEEDER_UP, FEEDER_DOWN],
			island: None,
			width: 0.,
			below: 0,
			market: if h.unit(7) < 0.5 { QuarterKind::Bourse } else { QuarterKind::Exchange },
			market_at: None,
			reach: [d - up_len, d + down_len],
			lift: 0.,
		};
		let width = river.at(d).half.clamp(12., 15.);
		plan.width = width;
		plan.upper(d, up_len, n_up, up_step);
		match pattern {
			Pattern::Basins => plan.basins(d, down_len, n_down, step, width),
			Pattern::Riverfront => plan.riverfront(d, down_len, n_down, step),
		}
		// Close both ends against the natural river.
		let first = plan.cuts[0].clone();
		let d0 = river.nearest(first.a);
		plan.lift = (first.level - river.at(d0).level).max(0.);
		if plan.lift > 0.3 {
			plan.cuts[0].caps[0] = 5.;
		}
		if let Some(last) = plan.cuts.iter().rposition(|c| c.caps[1] == 0.) {
			let d1 = river.nearest(plan.cuts[last].b);
			let rest = plan.cuts[last].level - (river.at(d1).level + 0.1);
			if rest > 0.05 {
				// Spend what remains at the last lock.
				if let Some(k) = (plan.below..last)
					.rfind(|&k| plan.cuts[k].fall > 0.)
					.or((last > plan.below + 2).then(|| last - 1))
				{
					plan.cuts[k].fall += rest;
					let level = plan.cuts[k].level - plan.cuts[k].fall;
					for c in &mut plan.cuts[k + 1..=last] {
						c.level = level;
					}
				}
			}
			plan.reach = [d0, d1];
		}
		plan.shape(land);
		Some(plan)
	}

	pub fn civic(&self) -> f32 {
		-self.works
	}

	pub fn dense(&self) -> bool {
		self.pattern == Pattern::Basins
	}

	fn banks(&self, civic: Use, works: Use) -> [Use; 2] {
		if self.works > 0. {
			[civic, works]
		} else {
			[works, civic]
		}
	}

	/// Chain of straight chords following the river away from `start`.
	fn chords(&self, start: Vec2, d0: f32, dir: f32, len: f32, chord: f32, key: u32) -> Vec<Vec2> {
		let mut pts = vec![start];
		let mut t = 0.;
		let mut heading = self.f.axis * dir;
		let d0 = self.river.nearest(start).clamp(d0 - 200., d0 + 200.);
		let mut k = 0;
		let inner = Rect::from_center_half_size(reservation_center(), Vec2::splat(HALF - 120.));
		while t < len - 40. {
			let l = (chord * (0.8 + 0.4 * self.h.unit(key + k))).min(len - t).max(70.);
			t += l;
			let target = self.river.at(d0 + dir * t).at;
			let prev = pts[pts.len() - 1];
			let want = (target - prev).normalize_or(heading);
			let turn = heading.angle_to(want).clamp(-0.35, 0.35);
			heading = Vec2::from_angle(turn).rotate(heading);
			let next = prev + heading * l;
			if !inner.contains(next) {
				break;
			}
			pts.push(next);
			k += 1;
		}
		pts
	}

	fn crossings(
		&self,
		len: f32,
		spacing: f32,
		key: u32,
		kind: SpanKind,
		margin: f32,
	) -> Vec<Crossing> {
		let mut out = vec![];
		let mut t = margin + self.h.unit(key) * spacing * 0.5;
		let mut k = 1;
		while t < len - margin {
			out.push(Crossing { at: t, kind });
			t += spacing * (0.7 + 0.6 * self.h.unit(key + k));
			k += 1;
		}
		out
	}

	/// Straight chords become cuts; `locks` of the joints carry a fall.
	#[allow(clippy::too_many_arguments)]
	fn chain(
		&self,
		pts: &[Vec2],
		mut level: f32,
		locks: usize,
		step: f32,
		key: u32,
		style: impl Fn(usize, usize) -> ([Use; 2], &'static str),
	) -> Vec<Cut> {
		let n = pts.len().saturating_sub(1);
		let mut out = vec![];
		for i in 0..n {
			let (banks, name) = style(i, n);
			let quay = if banks.contains(&Use::Trade) { 5. } else { 4.5 };
			let mut c = Cut::new(name, pts[i], pts[i + 1], self.width, level, quay, banks);
			c.overlap = 3.5;
			for (k, b) in banks.iter().enumerate() {
				c.terrace[k] = match b {
					Use::Trade => 60.,
					Use::Work | Use::Homes => 34.,
					Use::Loose => 0.,
					Use::Bare => 0.,
				};
			}
			// Spread the locks over the joints.
			let due = (0..locks)
				.any(|j| i == ((j * 2 + 1) * (n - 1) / (2 * locks)).min(n.saturating_sub(2)));
			if due && i + 1 < n {
				c.fall = step;
				level -= step;
			}
			let far = banks.iter().all(|b| matches!(b, Use::Loose | Use::Bare));
			let spacing = match (self.dense(), far) {
				(true, false) => 130.,
				(true, true) => 200.,
				(false, false) => 220. + self.h.unit(key) * 100.,
				(false, true) => 420.,
			};
			let kind = if far || (!self.dense() && self.h.unit(key + 50 + i as u32) < 0.4) {
				SpanKind::Timber
			} else {
				SpanKind::Stone
			};
			c.crossings = self.crossings(
				c.len() - Pound::descent(c.fall),
				spacing,
				key + 100 + i as u32 * 10,
				kind,
				24.,
			);
			out.push(c);
		}
		out
	}

	fn upper(&mut self, d: f32, len: f32, locks: usize, step: f32) {
		let f = self.f;
		let start = f.at(0., -84. - FOREBAY);
		let mut pts =
			self.chords(start, d - 84. - FOREBAY, -1., (len - FOREBAY).max(200.), 150., 20);
		pts.reverse();
		let n = pts.len() - 1;
		let locks = locks.min(n.saturating_sub(1));
		let dense = self.dense();
		let (lead, other) = (self.banks(Use::Homes, Use::Work), self.banks(Use::Homes, Use::Loose));
		let outer = self.banks(Use::Loose, Use::Bare);
		let outer_work = self.banks(Use::Loose, Use::Work);
		let mut chain =
			self.chain(&pts, self.head + step * locks as f32, locks, step, 200, |i, n| {
				let near = n - 1 - i;
				match (dense, near) {
					(true, 0) => (lead, "Upper reach"),
					(true, _) => (outer_work, "Mill reach"),
					(false, 0) => (self.banks(Use::Work, Use::Loose), "Upper reach"),
					(false, 1) => (other, "Upper reach"),
					(false, _) => (outer, "Mill reach"),
				}
			});
		let mut fore =
			Cut::new("Forebay", start, f.at(0., -84.), self.width, self.head, 5., [Use::Bare; 2]);
		fore.quay = [5., 5.];
		fore.banks = self.banks(Use::Homes, Use::Work);
		fore.terrace = [40., 40.];
		fore.crossings = vec![Crossing { at: 70. + self.h.unit(11) * 30., kind: SpanKind::Stone }];
		fore.caps[1] = 1.;
		fore.mouths[1] = vec![(-2.5, 2.5)];
		if let Some(i) = chain.len().checked_sub(1) {
			let s = if dense { self.works } else { self.civic() };
			let dock = if dense || self.h.unit(9) < 0.6 {
				self.dock(&mut chain[i], bank_of(s), "Mill basin", 60., 14.)
			} else {
				None
			};
			let c = &chain[i];
			let reach = if dense { 190. } else { 150. };
			self.centers.push(Center {
				at: c.bank(bank_of(s), c.len() * 0.5, 70.).o,
				pull: if dense { 0.8 } else { 0.62 },
				reach,
				name: "Upper mills",
			});
			self.cuts.extend(chain);
			self.cuts.extend(dock);
		}
		self.cuts.push(fore);
		self.below = self.cuts.len();
	}

	/// A blind basin opening off one bank of `c`.
	fn dock(&self, c: &mut Cut, i: usize, name: &'static str, len: f32, half: f32) -> Option<Cut> {
		if c.len() < 2. * half + 50. {
			return None;
		}
		let t = c.len() * 0.5 - 6.;
		let fr = c.bank(i, t, 0.);
		let mut dock = Cut::new(name, fr.o, fr.at(0., len), half, c.level, 4.5, [Use::Work; 2]);
		dock.caps[1] = 5.;
		dock.terrace = [30., 30.];
		c.inlets[i].push((t - half, t + half));
		c.crossings.retain(|x| (x.at - t).abs() > half + 14.);
		Some(dock)
	}

	/// Basin off the works bank that receives the feeder's outfall.
	fn sump(&self, c: &mut Cut) -> Cut {
		let i = bank_of(self.works);
		let z = FEEDER_DOWN + SUMP + 8.;
		let t = z - self.f.local(c.a).y;
		let fr = c.bank(i, t, 0.);
		let len = FEEDER_X + 24. - c.half;
		let mut dock = Cut::new(
			"Wheel basin",
			fr.o,
			fr.at(0., len),
			SUMP,
			c.level,
			5.,
			[Use::Bare, Use::Work],
		);
		// The upstream bank carries the outfall; find which local side it is.
		let up = bank_of(dock.frame().right().dot(-self.f.axis));
		dock.banks = [Use::Work; 2];
		dock.banks[up] = Use::Bare;
		dock.quay = [5., 5.];
		dock.terrace[1 - up] = 30.;
		dock.caps[1] = 5.;
		c.inlets[i].push((t - SUMP, t + SUMP));
		c.crossings.retain(|x| (x.at - t).abs() > SUMP + 22.);
		dock
	}

	fn tail_cut(&self, to: f32, banks: [Use; 2]) -> Cut {
		let mut c = Cut::new(
			"Weir pool",
			self.f.at(0., 84.),
			self.f.at(0., to),
			self.width,
			self.tail,
			5.,
			banks,
		);
		c.caps[0] = 1.;
		c.mouths[0] = vec![(-3.5, 3.5)];
		c
	}

	/// Lay out the principal crossing and the exchange beside it. Returns
	/// the crossings and the exchange position along the cut.
	fn high_street(&self, len: f32, from: f32, key: u32) -> (Vec<Crossing>, f32) {
		let h = self.h;
		let half = self.market.reservation().x;
		let gate = CanalBlock::new(CanalForm::Bridgehead, 3).half().x;
		// Bridge landing, one merchant court, then the exchange.
		let court = 2. * CanalBlock::new(CanalForm::Court, 3).half().x;
		let run = gate + court + 2. * half;
		let slack = (len - from - gate - run - 4.).max(0.);
		let mut main = from + gate + slack * (0.1 + 0.3 * h.unit(key));
		let mut market = main + gate + court + half;
		let mut other = None;
		if len - (market + half) > 24. {
			other = Some((market + half + len) * 0.5);
		}
		if h.unit(key + 1) < 0.5 {
			let flip = |t: f32| from + len - t;
			main = flip(main);
			market = flip(market);
			other = other.map(flip);
		}
		let mut xs = vec![Crossing { at: main, kind: SpanKind::Inhabited }];
		if let Some(at) = other {
			xs.push(Crossing { at, kind: SpanKind::Stone });
		}
		(xs, market)
	}

	fn basins(&mut self, d: f32, len: f32, locks: usize, step: f32, width: f32) {
		let f = self.f;
		let h = self.h;
		// Two rows of courts back onto a central spine.
		let isle = ISLE;
		let arm = 12.;
		let z0 = 120.;
		let z1 = z0 + 58. + h.unit(61) * 12.;
		let z2 = z1 + 290. + (h.unit(62) * 4.).floor() * 12.;
		let z3 = z2 + 36.;
		let outer = isle + 2. * arm;
		self.island = Some((isle, z1, z2));
		let mut tail = self.tail_cut(z0 - 6., [Use::Bare; 2]);
		tail.quay = [5., 5.];
		self.cuts.push(tail);

		let mut grand = Cut::new(
			"Grand basin",
			f.at(0., z0),
			f.at(0., z1),
			outer,
			self.tail,
			6.,
			[Use::Trade; 2],
		);
		grand.caps = [6., 6.];
		grand.mouths = [vec![(-width, width)], vec![(-outer, -isle), (isle, outer)]];
		grand.terrace = [70., 70.];
		let wi = bank_of(self.works);
		grand.banks[wi] = Use::Work;
		let sump = self.sump(&mut grand);
		self.cuts.push(grand);
		self.cuts.push(sump);

		let l = z2 - z1 - 12.;
		let (civic, market) = self.high_street(l, 0., 63);
		let main = civic[0].at;
		// The freight side crosses opposite, offset by a seeded stagger.
		let stagger = 30. + h.unit(65) * 50.;
		let cross = if main + stagger < l - 30. { main + stagger } else { main - stagger };
		let mut freight = vec![Crossing { at: cross, kind: SpanKind::Inhabited }];
		let far = if cross > l * 0.5 { 28. + h.unit(66) * 30. } else { l - 28. - h.unit(66) * 30. };
		if (far - cross).abs() > 90. {
			freight.push(Crossing { at: far, kind: SpanKind::Stone });
		}
		for e in [-1f32, 1.] {
			let x = e * (isle + arm);
			let work = e == self.works;
			let mut c = Cut::new(
				if work { "Freight cut" } else { "Mercers' cut" },
				f.at(x, z1 + 6.),
				f.at(x, z2 - 6.),
				arm,
				self.tail,
				ISLE_QUAY,
				[Use::Trade; 2],
			);
			c.overlap = 6.;
			let out = bank_of(e);
			if work {
				c.banks[out] = Use::Work;
				c.crossings = freight.clone();
			} else {
				c.crossings = civic.clone();
				self.market_at = Some((self.cuts.len(), market));
			}
			c.terrace = [44., 44.];
			c.terrace[out] = if work { 40. } else { 70. };
			self.cuts.push(c);
		}
		let mut lower = Cut::new(
			"Lower basin",
			f.at(0., z2),
			f.at(0., z3),
			outer,
			self.tail,
			6.,
			self.banks(Use::Homes, Use::Work),
		);
		lower.caps = [6., 6.];
		lower.mouths = [vec![(-outer, -isle), (isle, outer)], vec![(-width, width)]];
		lower.terrace = [40., 40.];
		self.cuts.push(lower);

		self.centers.push(Center {
			at: f.at(0., (z1 + z2) * 0.5),
			pull: 1.2,
			reach: 300.,
			name: "Island market",
		});
		self.centers
			.push(Center { at: f.o, pull: 1.0, reach: 200., name: "Weir crossing" });
		self.centers.push(Center {
			at: f.at(self.civic() * 170., 20.),
			pull: 0.95,
			reach: 250.,
			name: "Orra quarter",
		});
		self.centers.push(Center {
			at: f.at(self.works * 180., 60. + h.unit(67) * 140.),
			pull: 0.95,
			reach: 240.,
			name: "Freight yards",
		});

		let start = f.at(0., z3 + 6.);
		let rest = (len - z3).max(200.);
		let pts = self.chords(start, d + z3 + 6., 1., rest, 120., 80);
		let n = pts.len() - 1;
		let (a, b) = (self.banks(Use::Homes, Use::Homes), self.banks(Use::Loose, Use::Loose));
		let chain =
			self.chain(&pts, self.tail, locks.min(n.saturating_sub(1)), step, 400, |i, n| {
				if i + 1 < n {
					(a, "Lower reach")
				} else {
					(b, "Reed reach")
				}
			});
		if let Some(c) = chain.first() {
			self.centers.push(Center {
				at: c.bank(bank_of(self.civic()), 50., 60.).o,
				pull: 0.6,
				reach: 170.,
				name: "Lower town",
			});
		}
		self.cuts.extend(chain);
	}

	fn riverfront(&mut self, d: f32, len: f32, locks: usize, step: f32) {
		let f = self.f;
		let h = self.h;
		let trade = 300. + h.unit(70) * 60.;
		let mut tail = self.tail_cut(84. + trade, self.banks(Use::Trade, Use::Loose));
		tail.name = "Long quay";
		tail.terrace[bank_of(self.civic())] = 60.;
		let l = tail.len();
		let (xs, market) = self.high_street(l, FEEDER_DOWN + 2. * SUMP + 12. - 84., 71);
		let main = xs[0].at;
		tail.crossings = xs;
		if h.unit(73) < 0.5 {
			tail.crossings.truncate(1);
		}
		let sump = self.sump(&mut tail);
		self.centers.push(Center {
			at: tail.bank(bank_of(self.civic()), main, 50.).o,
			pull: 1.0,
			reach: 230.,
			name: "Long quay",
		});
		self.centers.push(Center {
			at: f.at(self.civic() * 150., -10.),
			pull: 0.85,
			reach: 190.,
			name: "Orra quarter",
		});
		self.market_at = Some((self.cuts.len(), market));
		self.cuts.push(tail);
		self.cuts.push(sump);

		let z = 84. + trade;
		let pts = self.chords(f.at(0., z), d + z, 1., (len - z).max(260.), 150., 80);
		let n = pts.len() - 1;
		let (a, b, c) = (
			self.banks(Use::Work, Use::Loose),
			self.banks(Use::Homes, Use::Bare),
			self.banks(Use::Loose, Use::Bare),
		);
		let mut chain =
			self.chain(&pts, self.tail, locks.min(n.saturating_sub(1)), step, 400, |i, n| {
				if i == 0 {
					(a, "Wharf reach")
				} else if i + 1 < n {
					(b, "Lower reach")
				} else {
					(c, "Reed reach")
				}
			});
		if chain.is_empty() {
			return;
		}
		let dock = self.dock(&mut chain[0], bank_of(self.civic()), "Timber basin", 60., 14.);
		let k = (n / 2).max(1).min(n - 1);
		if chain[k].banks[bank_of(self.works)] == Use::Bare {
			chain[k].banks[bank_of(self.works)] = Use::Loose;
			chain[k].quay[bank_of(self.works)] = 4.5;
		}
		let c = &chain[k];
		self.centers.push(Center {
			at: c.bank(bank_of(self.civic()), c.len() * 0.5, 60.).o,
			pull: 0.7,
			reach: 170.,
			name: "Lower landing",
		});
		if chain[k].crossings.is_empty() {
			let at = chain[k].len() * if k == 0 { 0.8 } else { 0.5 };
			chain[k].crossings.push(Crossing { at, kind: SpanKind::Stone });
		}
		self.cuts.extend(chain);
		self.cuts.extend(dock);
	}

	/// Whether `p` lies on the trailing bank of a riverfront.
	pub fn trailing(&self, p: Vec2) -> bool {
		if self.dense() {
			return false;
		}
		let d = self.river.nearest(p);
		let l = self.f.local(p);
		if (-240. ..400.).contains(&l.y) {
			return l.x * self.works > 0.;
		}
		let fr = Frame { o: self.river.at(d).at, axis: self.river.dir(d, 60.) };
		fr.local(p).x * self.works > 0.
	}

	pub fn on_island(&self, p: Vec2) -> bool {
		let l = self.f.local(p);
		self.island.is_some_and(|(w, a, b)| l.x.abs() < w + 1. && l.y > a && l.y < b)
	}

	/// Urban intensity at `p`, from about 1 in the core to 0 at the edge.
	pub fn intensity(&self, p: Vec2) -> f32 {
		let mut best: f32 = 0.;
		for c in &self.centers {
			let d = c.at.distance(p);
			best = best.max(c.pull * (1. - d / (c.reach * 1.6)));
		}
		if self.trailing(p) {
			best *= 0.45;
		}
		best
	}

	/// The built outline follows usable ground around the centers and
	/// keeps a belt of countryside inside the reservation.
	fn shape<S: SiteGround>(&mut self, land: &mut Land<S>) {
		let c = self.centers.iter().fold(Vec2::ZERO, |a, c| a + c.at) / self.centers.len() as f32;
		let inner = Rect::from_center_half_size(reservation_center(), Vec2::splat(HALF - 80.));
		let phase = self.h.unit(90) * 6.;
		for k in 0..48 {
			let ang = k as f32 / 48. * std::f32::consts::TAU;
			let dir = Vec2::from_angle(ang);
			let mut r = 120.;
			let mut last = r;
			while r < 1200. {
				let p = c + dir * r;
				if !inner.contains(p) {
					break;
				}
				let wobble = 40. * (ang * 3. + phase).sin();
				let scale = if self.trailing(p) { 0.8 } else { 1.3 };
				let near = self.centers.iter().any(|c| c.at.distance(p) < c.reach * scale + wobble);
				let steep = land.height(p).is_none_or(|y| (y - self.tail).abs() > 30.);
				if steep && r > 260. {
					break;
				}
				if near {
					last = r;
				}
				r += 20.;
			}
			self.outline.push(c + dir * last);
		}
	}

	pub fn inside(&self, p: Vec2) -> bool {
		let o = &self.outline;
		let mut inside = false;
		for i in 0..o.len() {
			let (a, b) = (o[i], o[(i + 1) % o.len()]);
			if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
				inside = !inside;
			}
		}
		inside
	}
}

/// Island half width: two quays, two rows of courts and a spine.
pub(super) const ISLE_QUAY: f32 = 4.5;
pub(super) const ISLE: f32 = ISLE_QUAY + 40. + 3.5;
/// Length of the straight forebay above the weir.
pub(super) const FOREBAY: f32 = 150.;
/// The feeder parallels the weir on the works flank.
pub(super) const FEEDER_X: f32 = 116.;
pub(super) const FEEDER_UP: f32 = 200.;
pub(super) const FEEDER_DOWN: f32 = 124.;
/// Half width of the basin that receives the feeder.
pub(super) const SUMP: f32 = 16.;
/// Cross roads north and south of the weir, and the flank roads.
pub(super) const RING_Z: f32 = 92.;
pub(super) const RING_X: f32 = 94.;
