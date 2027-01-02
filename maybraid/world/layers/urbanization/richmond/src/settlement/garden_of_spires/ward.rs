//! A ward is one level terrace. Its temple and cloister stand side by side
//! across a narrow lane, bridged at gallery height. Further developments
//! pack shoulder to shoulder along the ward's own streets.
use super::plan::Charge;
use super::*;

/// Half extents of a ward's terrace in its own frame.
pub(super) fn extent(charge: Charge, grand: bool) -> Vec2 {
	match (charge, grand) {
		(Charge::Principal, true) => Vec2::new(164., 162.),
		(Charge::Principal, false) => Vec2::new(124., 106.),
		(Charge::Temple, _) => Vec2::new(114., 92.),
		(Charge::Annex, _) => Vec2::new(66., 68.),
		_ => Vec2::new(92., 56.),
	}
}

#[derive(Clone, Debug)]
pub(super) struct Ward {
	pub charge: Charge,
	pub seat: usize,
	pub at: Vec2,
	pub yaw: f32,
	pub y: f32,
	pub half: Vec2,
	pub grand: bool,
	pub spire: Option<usize>,
	pub cloister: Option<usize>,
	/// Exits on the ward edge: position and outward direction.
	pub exits: Vec<(Vec2, Vec2)>,
	pub roads: Vec<usize>,
	pub square: Vec2,
	/// Where the aqueduct leaves the ward northward.
	pub feed: Option<(Vec3, Vec2)>,
	pub bridge: Vec<Vec3>,
	/// Frontage bands: z of the front line, facing sign, x range, depth.
	pub bands: Vec<Band>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Band {
	z: f32,
	face: f32,
	x: [f32; 2],
	depth: f32,
}

/// z of the processional street and of the service lane.
pub(super) const FORE: f32 = 37.;
pub(super) const BACK: f32 = -37.;
const FORE_HALF: f32 = 5.;
const BACK_HALF: f32 = 3.;

impl Ward {
	pub fn w(&self, x: f32, z: f32) -> Vec2 {
		self.at + turn(self.yaw, Vec2::new(x, z))
	}
	pub fn p(&self, x: f32, z: f32) -> Vec3 {
		point(self.w(x, z), self.y)
	}
	pub fn l(&self, p: Vec2) -> Vec2 {
		turn(-self.yaw, p - self.at)
	}
	pub fn strip(&self) -> Strip {
		rect(self.at, self.yaw, self.half)
	}
	fn civic(&self) -> bool {
		matches!(self.charge, Charge::Pilgrims | Charge::Gardens)
	}
}

fn garth(kind: PrecinctUse, density: u8) -> QuarterKind {
	QuarterKind::Garth(Precinct::new(kind, density))
}

impl<G: SiteGround> City<'_, G> {
	pub fn raise_wards(&mut self) -> Option<()> {
		let seats = self.plan.seats.clone();
		for (i, seat) in seats.into_iter().enumerate() {
			let grand = self.plan.layout == Layout::Crown && i == 0;
			let strip = rect(seat.at, seat.yaw, seat.half);
			let Some((lo, hi, mean)) = self.relief(strip) else { continue };
			if i > 0
				&& (hi - lo > 26.
					|| self.wet(strip)
					|| self.wards.iter().any(|w| grow(w.strip(), 16.).hits(strip)))
			{
				continue;
			}
			// Sit a little above the mean so streets leaving the ward descend gently.
			let y = mean + (hi - mean) * 0.35 + 0.5;
			let mut ward = Ward {
				charge: seat.charge,
				seat: i,
				at: seat.at,
				yaw: seat.yaw,
				y,
				half: seat.half,
				grand,
				spire: None,
				cloister: None,
				exits: vec![],
				roads: vec![],
				square: seat.at,
				feed: None,
				bridge: vec![],
				bands: vec![],
			};
			self.forms.extend(
				PadPlan::building_skirt(
					seat.at,
					seat.half,
					seat.yaw,
					y,
					PadParams { berm: 2., ease: 24., round: 8. },
				)
				.forms,
			);
			self.clearings.push(bounds(strip));
			if ward.charge == Charge::Annex {
				self.annex_core(&mut ward);
			} else if ward.civic() {
				self.civic_core(&mut ward);
			} else {
				self.temple_core(&mut ward, i);
			}
			self.wards.push(ward);
		}
		(!self.wards.is_empty()).then_some(())
	}

	fn ward_road(
		&mut self,
		ward: &mut Ward,
		pts: &[(f32, f32)],
		half: f32,
		style: StreetStyle,
	) -> usize {
		let path = pts.iter().map(|&(x, z)| ward.p(x, z)).collect();
		let id = self.road(Road { path, half, style, level: true });
		ward.roads.push(id);
		id
	}

	fn ward_lot(
		&mut self,
		ward: &Ward,
		kind: QuarterKind,
		seed: u32,
		x: f32,
		z: f32,
		yaw: f32,
	) -> usize {
		self.place(Lot::new(kind, seed, ward.w(x, z), ward.yaw + yaw, ward.y))
	}

	fn temple_core(&mut self, ward: &mut Ward, i: usize) {
		let (hx, hz) = (ward.half.x, ward.half.y);
		let k = 100 * i as u32;
		let principal = ward.charge == Charge::Principal;
		let seed = self.next();
		let form = if principal {
			if self.plan.layout == Layout::Crown {
				SpireForm::Sovereign
			} else {
				SpireForm::Sisters
			}
		} else if self.hash.unit(k + 1) < 0.5 {
			SpireForm::Sovereign
		} else {
			SpireForm::Sisters
		};
		let plot = [SpirePlot::Corner, SpirePlot::Wedge, SpirePlot::Stepped]
			[(self.hash.unit(k + 2) * 2.99) as usize];
		let rank = if principal { SpireRank::Principal } else { SpireRank::Major };
		let spire = self.ward_lot(
			ward,
			QuarterKind::SpireCourt(SpireSite { form: Some(form), plot: Some(plot), rank }),
			seed,
			-32.,
			0.,
			0.,
		);
		let cseed = self.next();
		let cform = if (self.plan.seed as usize + i).is_multiple_of(2) {
			CloisterForm::Cascade
		} else {
			CloisterForm::Fork
		};
		let cloister = self.ward_lot(
			ward,
			QuarterKind::HangingCloisters(CloisterSite { form: Some(cform), rise: 0 }),
			cseed,
			32.,
			2.,
			0.,
		);
		ward.spire = Some(spire);
		ward.cloister = Some(cloister);

		// Processional street before the gates and a service lane behind.
		self.ward_road(ward, &[(-hx, FORE), (hx, FORE)], FORE_HALF, StreetStyle::Processional);
		self.ward_road(ward, &[(-hx, BACK), (hx, BACK)], BACK_HALF, StreetStyle::Lane);
		// The narrow lane between temple and cloister.
		self.ward_road(ward, &[(0., BACK), (0., FORE)], 4., StreetStyle::Lane);
		self.ward_road(ward, &[(63., BACK), (63., FORE)], 3., StreetStyle::Lane);
		ward.exits.push((ward.w(-hx, FORE), turn(ward.yaw, Vec2::NEG_X)));
		ward.exits.push((ward.w(hx, FORE), turn(ward.yaw, Vec2::X)));
		ward.exits.push((ward.w(-hx, BACK), turn(ward.yaw, Vec2::NEG_X)));

		// The planted square opens across the street from the temple gate.
		let gate = self.lots[spire].gate(GateRole::Public).map_or(-32., |g| ward.l(g.0.xz()).x);
		let sz = FORE + FORE_HALF + 16.;
		ward.square = ward.w(gate, sz);
		let sq = ward.p(gate, sz);
		self.taken.push(rect(sq.xz(), ward.yaw, Vec2::splat(16.)));
		self.liminal(vec![(GarthPlotKind::Square, sq, ward.yaw, Vec2::splat(16.))]);
		self.mark(if principal { "Principal square" } else { "Temple square" }, sq);

		let front = FORE + FORE_HALF;
		let rear = BACK - BACK_HALF;
		let band = |z, face, x: [f32; 2], depth| Band { z, face, x, depth };
		// The grand core carries a second ring of blocks on outer lanes.
		let (south_depth, north_depth) =
			if ward.grand { (64., 66.) } else { (hz - front, hz + rear) };
		let (outer_s, outer_n) = (front + 67., rear - 69.);
		ward.bands.push(band(32., 1., [-60., -hx], 66.));
		ward.bands.push(band(32., 1., [66., hx], 66.));
		ward.bands.push(band(front, -1., [gate - 16., -hx], south_depth));
		ward.bands.push(band(front, -1., [gate + 16., hx], south_depth));
		let feed_x = self.lots[cloister]
			.contract
			.as_ref()
			.and_then(|c| c.inlet())
			.map_or(50., |i| ward.l(self.lots[cloister].world(i).xz()).x);
		ward.bands.push(band(rear, 1., [feed_x - 6., -hx], north_depth));
		ward.bands.push(band(rear, 1., [feed_x + 6., hx], north_depth));

		// The approach leaves the square. Some seeds keep a straight grand
		// sightline; others turn the way aside through an older lane.
		let direct = self.hash.unit(k + 3) < 0.5;
		let south = sz + 16.;
		let way = if direct {
			gate
		} else if self.hash.unit(k + 4) < 0.5 {
			gate + 19.
		} else {
			gate - 19.
		};
		if direct {
			self.ward_road(ward, &[(gate, south), (gate, hz)], 4., StreetStyle::Processional);
			ward.exits.push((ward.w(gate, hz), turn(ward.yaw, Vec2::Y)));
		} else {
			// Leave beside the square along an older lane off the axis.
			let out = way;
			self.ward_road(ward, &[(out, FORE), (out, hz)], 3., StreetStyle::Lane);
			ward.exits.push((ward.w(out, hz), turn(ward.yaw, Vec2::Y)));
			if out > gate {
				ward.bands[3].x[0] = out + 3.;
			} else {
				ward.bands[2].x[0] = out - 3.;
			}
		}
		if ward.grand {
			let cross = 130.;
			self.ward_road(ward, &[(-hx, outer_s), (hx, outer_s)], 3., StreetStyle::Lane);
			self.ward_road(ward, &[(cross, FORE), (cross, outer_s)], 3., StreetStyle::Lane);
			self.ward_road(ward, &[(-hx, outer_n), (hx, outer_n)], 3., StreetStyle::Lane);
			self.ward_road(ward, &[(-cross, BACK), (-cross, outer_n)], 3., StreetStyle::Lane);
			let (s0, n0) = (outer_s + 3., outer_n - 3.);
			ward.bands.push(band(s0, -1., [way - 4., -hx], hz - s0));
			ward.bands.push(band(s0, -1., [way + 4., hx], hz - s0));
			ward.bands.push(band(n0, 1., [feed_x - 6., -hx], hz + n0));
			ward.bands.push(band(n0, 1., [feed_x + 6., hx], hz + n0));
			ward.bands.push(band(front, -1., [cross + 3., hx], south_depth));
			ward.bands.push(band(rear, 1., [-cross - 3., -hx], north_depth));
			ward.exits.push((ward.w(hx, outer_s), turn(ward.yaw, Vec2::X)));
		}
		// The cloister's outflow runs beside the street to a lower basin.
		if let Some(out) = self.lots[cloister].contract.as_ref().and_then(|c| c.outlet()) {
			let o = ward.l(self.lots[cloister].world(out).xz());
			let basin = ward.p(hx + 12., FORE + 14.);
			let rill = vec![
				ward.p(o.x, 32.2),
				ward.p(o.x, FORE - 3.6),
				ward.p(hx + 12., FORE - 3.6),
				basin,
			];
			self.taken.push(rect(basin.xz(), ward.yaw, Vec2::splat(6.)));
			self.forms.extend(
				PadPlan::building_skirt(basin.xz(), Vec2::splat(6.), ward.yaw, ward.y, TIGHT).forms,
			);
			self.connect(rill[0], |o| GarthWorks::Rill { path: local(&rill, o), basin: true });
			if principal {
				self.mark("Lower basin", basin);
			}
		}

		// Shared bridge between the two galleries.
		if let (Some((a, _)), Some((b, _))) =
			(self.lots[spire].gate(GateRole::Upper), self.lots[cloister].gate(GateRole::Upper))
		{
			let (la, lb) = (ward.l(a.xz()), ward.l(b.xz()));
			let y = a.y;
			let mut path = vec![a];
			if (la.y - lb.y).abs() > 0.5 {
				path.push(ward.p(0., la.y).with_y(y));
				path.push(ward.p(0., lb.y).with_y(y));
			}
			path.push(b);
			let (yaw, y0) = (ward.yaw, ward.y);
			self.connect(a, |o| GarthWorks::Crossing {
				path: local(&[a, b], o),
				yaw,
				ground: y0 - o.y,
			});
			ward.bridge = path;
		}

		// Reserve the aqueduct corridor north from the inlet.
		if let Some(inlet) = self.lots[cloister].contract.as_ref().and_then(|c| c.inlet()) {
			let w = self.lots[cloister].world(inlet);
			let l = ward.l(w.xz());
			let corridor =
				rect(ward.w(l.x, (l.y - hz) / 2.), ward.yaw, Vec2::new(5.5, (l.y + hz) / 2.));
			self.taken.push(corridor);
			ward.feed = Some((w, turn(ward.yaw, Vec2::NEG_Y)));
		}
		// Pave the strip between the cloister's back and the service lane.
		let o = ward.p(32., -31.);
		let yaw = ward.yaw;
		self.connect(o, |_| GarthWorks::Plaza { at: Vec3::ZERO, half: Vec2::new(28., 3.), yaw });
		let o = ward.p(-32., -33.);
		self.connect(o, |_| GarthWorks::Plaza { at: Vec3::ZERO, half: Vec2::new(28., 1.), yaw });
		self.taken.push(rect(ward.w(0., -31.), ward.yaw, Vec2::new(60., 3.)));

		// Fill the rebate left by a cut corner.
		let rebates = self.lots[spire]
			.contract
			.as_ref()
			.map(|c| c.rebates.clone())
			.unwrap_or_default();
		if let Some(r) = rebates.first() {
			let lot = self.lots[spire].clone();
			let (c, half) = if rebates.len() == 1 {
				(r.center(), r.half() - Vec2::splat(0.3))
			} else {
				(vec3(24., 0., 28.), Vec2::splat(3.6))
			};
			let at = lot.world(c);
			self.liminal(vec![(GarthPlotKind::Pocket, at, lot.yaw + PI, half)]);
		}
		let name = if principal { "Principal temple" } else { "Temple hill" };
		let at = point(self.lots[spire].at, ward.y);
		self.mark(name, at);
	}

	fn civic_core(&mut self, ward: &mut Ward) {
		let (hx, hz) = (ward.half.x, ward.half.y);
		self.ward_road(ward, &[(-hx, 0.), (-16., 0.)], 4., StreetStyle::Street);
		self.ward_road(ward, &[(16., 0.), (hx, 0.)], 4., StreetStyle::Street);
		self.ward_road(ward, &[(0., -hz), (0., -16.)], 3., StreetStyle::Street);
		self.ward_road(ward, &[(0., 16.), (0., hz)], 3., StreetStyle::Street);
		for (x, z) in [(-1., 0.), (1., 0.), (0., -1.), (0., 1.)] {
			ward.exits.push((ward.w(x * hx, z * hz), turn(ward.yaw, Vec2::new(x, z))));
		}
		let sq = ward.p(0., 0.);
		self.taken.push(rect(sq.xz(), ward.yaw, Vec2::splat(16.)));
		self.liminal(vec![(GarthPlotKind::Square, sq, ward.yaw, Vec2::splat(16.))]);
		let (name, uses) = match ward.charge {
			Charge::Pilgrims => (
				"Pilgrimage market",
				[
					PrecinctUse::Market,
					PrecinctUse::Market,
					PrecinctUse::Baths,
					PrecinctUse::Residences,
				],
			),
			_ => (
				"Garden quarter",
				[
					PrecinctUse::Nursery,
					PrecinctUse::Baths,
					PrecinctUse::Workshops,
					PrecinctUse::Residences,
				],
			),
		};
		self.mark(name, sq);
		for (i, (sx, sz)) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)].into_iter().enumerate() {
			let seed = self.next();
			let yaw = if sz < 0. { 0. } else { PI };
			self.ward_lot(ward, garth(uses[i], 2), seed, sx * 40., sz * 28., yaw);
		}
	}

	/// A satellite quarter turned off the axis of the core.
	fn annex_core(&mut self, ward: &mut Ward) {
		let (hx, hz) = (ward.half.x, ward.half.y);
		self.ward_road(ward, &[(-hx, 0.), (hx, 0.)], 3., StreetStyle::Lane);
		self.ward_road(ward, &[(0., -hz), (0., hz)], 3., StreetStyle::Lane);
		for (x, z) in [(-1., 0.), (1., 0.), (0., -1.), (0., 1.)] {
			ward.exits.push((ward.w(x * hx, z * hz), turn(ward.yaw, Vec2::new(x, z))));
		}
		for (face, z) in [(1., -3.), (-1., 3.)] {
			for s in [-1., 1.] {
				ward.bands.push(Band { z, face, x: [s * 3., s * hx], depth: hz - 3. });
			}
		}
	}

	/// Pack the remaining frontage of every ward outward from its heart.
	pub fn fill_wards(&mut self) {
		use PrecinctUse::*;
		for wi in 0..self.wards.len() {
			let ward = self.wards[wi].clone();
			let medina = QuarterKind::Housing(Housing::Medina(0));
			let spire = |form, rank| {
				QuarterKind::SpireCourt(SpireSite {
					form: Some(form),
					plot: Some(SpirePlot::Corner),
					rank,
				})
			};
			let cloister =
				|form| QuarterKind::HangingCloisters(CloisterSite { form: Some(form), rise: 0 });
			let density =
				if matches!(ward.charge, Charge::Principal | Charge::Annex) { 3 } else { 2 };
			let g = |k| garth(k, density);
			// Each list is consumed in order across the bands, round robin.
			let mut wanted: std::collections::VecDeque<QuarterKind> =
				match (ward.charge, ward.grand) {
					(Charge::Principal, true) => vec![
						medina,
						g(Workshops),
						g(Market),
						spire(SpireForm::Sisters, SpireRank::Major),
						g(ServiceYard),
						g(Baths),
						g(Residences),
						g(Workshops),
						g(Market),
						g(Residences),
						spire(SpireForm::Sovereign, SpireRank::Major),
						medina,
						g(Residences),
						cloister(CloisterForm::Fork),
						g(Workshops),
						spire(SpireForm::Sisters, SpireRank::Minor),
						g(Baths),
						medina,
						g(Residences),
						g(Workshops),
						spire(SpireForm::Sovereign, SpireRank::Minor),
						g(ServiceYard),
					],
					(Charge::Principal, false) => vec![
						medina,
						g(Workshops),
						g(Market),
						g(Baths),
						g(ServiceYard),
						spire(SpireForm::Sovereign, SpireRank::Minor),
						g(Residences),
					],
					(Charge::Temple, _) => {
						let lead = [Market, Baths, Workshops][wi % 3];
						vec![
							medina,
							g(Workshops),
							g(lead),
							spire(SpireForm::Sisters, SpireRank::Minor),
							g(Residences),
							g(ServiceYard),
							g(if wi % 2 == 0 { Baths } else { Market }),
						]
					}
					(Charge::Annex, _) => {
						if wi % 2 == 0 {
							vec![
								spire(SpireForm::Sisters, SpireRank::Major),
								medina,
								g(Workshops),
								g(Residences),
								spire(SpireForm::Sovereign, SpireRank::Minor),
							]
						} else {
							vec![
								cloister(CloisterForm::Cascade),
								g(Market),
								spire(SpireForm::Sovereign, SpireRank::Minor),
								g(Baths),
								medina,
							]
						}
					}
					_ => vec![],
				}
				.into();
			let filler = [
				g(Residences),
				g(Workshops),
				g(Residences),
				medina,
				g(Residences),
				g(Workshops),
				g(Market),
			];
			let mut cursor: Vec<f32> = ward.bands.iter().map(|b| b.x[0]).collect();
			let mut open = vec![true; ward.bands.len()];
			let mut n = wi;
			while open.iter().any(|o| *o) {
				for (bi, b) in ward.bands.iter().enumerate() {
					if !open[bi] {
						continue;
					}
					let dir = (b.x[1] - b.x[0]).signum();
					let room = (b.x[1] - cursor[bi]) * dir;
					let fits = |k: &QuarterKind| {
						let h = k.reservation();
						let set = if matches!(k, QuarterKind::Housing(_)) { 1. } else { 0. };
						h.y * 2. + set <= b.depth + 0.01 && h.x * 2. <= room + 0.01
					};
					// Keep temples apart so each reads on its own.
					let here = ward.w(cursor[bi] + dir * 28., b.z - b.face * 32.);
					let crowded = self.lots.iter().any(|l| {
						matches!(l.kind, QuarterKind::SpireCourt(_)) && l.at.distance(here) < 80.
					});
					let kind = if let Some(i) = wanted.iter().position(|k| {
						fits(k) && !(crowded && matches!(k, QuarterKind::SpireCourt(_)))
					}) {
						wanted.remove(i)
					} else {
						n += 1;
						(0..filler.len()).map(|j| filler[(n + j) % filler.len()]).find(fits)
					};
					let Some(kind) = kind else {
						open[bi] = false;
						continue;
					};
					let h = kind.reservation();
					let set = if matches!(kind, QuarterKind::Housing(_)) { 1. } else { 0. };
					let x = cursor[bi] + dir * h.x;
					let z = b.z - b.face * (set + h.y);
					let yaw = if b.face * front_of(kind) > 0. { 0. } else { PI };
					let seed = self.next();
					let lot = Lot::new(kind, seed, ward.w(x, z), ward.yaw + yaw, ward.y);
					if self.free(grow(lot.strip(), -0.05)) {
						self.place(lot);
						cursor[bi] += dir * h.x * 2.;
					} else {
						cursor[bi] += dir * 2.;
						wanted.push_front(kind);
					}
				}
			}
		}
	}
}

pub(super) fn holds(s: Strip, p: Vec2) -> bool {
	let d = p - s.p;
	d.dot(s.dir).abs() <= s.half.x && d.dot(s.dir.perp()).abs() <= s.half.y
}
