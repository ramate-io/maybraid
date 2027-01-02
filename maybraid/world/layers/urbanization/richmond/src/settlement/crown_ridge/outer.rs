//! Neighbourhoods beyond the core: tower groups along the contours,
//! terraced quarters, contour streets and the thinning edge of the city.
use super::*;
use downtown::{Ladder, Row, STREET};
use network::Link;

impl<G: SiteGround> City<'_, G> {
	/// Urban pressure at `p`, from 1 in the core to 0 in open country.
	pub(super) fn density(&self, p: Vec2) -> f32 {
		let (reach, stretch) = match self.variant {
			Variant::Dominant => (620., 1.),
			Variant::Twin => (400., 1.),
			Variant::Crest => (380., 2.),
		};
		let mut best: f32 = 0.;
		for &(name, c, w) in &self.centers {
			let d = p - c;
			let a = d.dot(self.form.axis) / stretch;
			let b = d.dot(self.form.axis.perp());
			let r = if name == "Tower group" { reach * 0.6 } else { reach };
			best = best.max(w * (1. - a.hypot(b) / r));
		}
		// Leave a margin of countryside inside the reservation.
		let edge = ((HALF - 120. - (p - center()).abs().max_element()) / 200.).clamp(0., 1.);
		let scale = if self.variant == Variant::Dominant { 1. } else { 0.8 };
		best.clamp(0., 1.) * edge * scale
	}

	fn quarter(&self, rows: Vec<Row>, district: &'static str, rank: u8) -> Ladder {
		Ladder {
			origin: Vec2::ZERO,
			u: Vec2::X,
			v: Vec2::Y,
			top: 0.,
			rows,
			anchored: false,
			district,
			rank,
			style: self.style,
		}
	}

	pub(super) fn outer(&mut self) {
		use CrownForm::*;
		let form = self.form.clone();
		// Sightline from the summit down the open flank.
		let civic = self.lots[0].at;
		let look = Vec2::from_angle((self.h.unit(500) - 0.5) * 1.2).rotate(-form.down);
		self.open.push(Strip::between(civic + look * 70., civic + look * 420., 16.));

		// Tower groups along the contours.
		let groups: Vec<Vec2> = match self.variant {
			Variant::Dominant => vec![
				civic + form.down.perp() * 240. + form.down * 80.,
				civic - form.down.perp() * 240. + form.down * 80.,
				civic + form.down * 200. - form.down.perp() * 330.,
			],
			Variant::Twin => vec![
				form.twin + form.down * 200.,
				form.summit - form.axis * 260.,
				form.twin + form.axis * 220. + form.down * 80.,
				form.saddle - form.axis.perp() * 250.,
			],
			Variant::Crest => vec![
				form.summit - form.axis * 220.,
				form.summit + form.axis * 220.,
				form.twin,
				form.twin + form.axis * 220.,
				form.summit - form.axis * 420.,
			],
		};
		for (i, at) in groups.into_iter().enumerate() {
			let at = at + Vec2::from_angle(self.h.unit(510 + i as u32) * TAU) * 40.;
			let rows = match self.variant {
				Variant::Crest => vec![Row::core(&[TowerHill, Saffron, TowerHill], 0.)],
				Variant::Twin => {
					vec![Row::core(&[TowerHill, Through], 0.), Row::core(&[Saffron], 30.)]
				}
				Variant::Dominant => vec![Row::core(&[TowerHill, Saffron], 0.)],
			};
			let mut proto = self.quarter(
				rows,
				"Tower group",
				if self.variant == Variant::Crest { 2 } else { 1 },
			);
			if self.variant == Variant::Twin && i % 2 == 0 {
				proto.style = CrownStyle::Palm;
			}
			let Some(mut l) = self.site_ladder(at, 160., &proto) else { continue };
			self.extend(&mut l, &[Tenements, Townhouses]);
			let at = l.middle();
			if self.settle_ladder(l, "Contour road", &Link::street()) {
				self.centers.push(("Tower group", at, 0.6));
			}
		}

		self.viaducts();
		self.promenade();

		// Terraced residential quarters.
		let count = match self.variant {
			Variant::Dominant => 10,
			Variant::Twin => 8,
			Variant::Crest => 7,
		};
		let centers = self.centers.clone();
		let mut built = 0;
		for i in 0..80u32 {
			if built >= count {
				break;
			}
			let (_, c, _) = centers[i as usize % centers.len()];
			let a = self.h.unit(600 + i) * TAU;
			let r = 140. + 300. * self.h.unit(700 + i);
			let at = c + Vec2::from_angle(a).rotate(form.down) * r;
			let d = self.density(at);
			if d < 0.12 {
				continue;
			}
			let fall = self.land.gradient(at, 40.).length() * 38.;
			let (first, rest, rank): (_, &[CrownForm], u8) = if d > 0.55 {
				(Tenements, &[Tenements, Townhouses], 2)
			} else if d > 0.38 {
				(Townhouses, &[Townhouses, EastRidge], 1)
			} else if d > 0.25 {
				(EastRidge, &[Orchard], 1)
			} else {
				(Orchard, &[Orchard], 0)
			};
			let n = 2 + usize::from(d > 0.45);
			let proto = self.quarter(vec![Row::homes(first, n, 0., fall)], "Terraces", rank);
			let Some(mut l) = self.site_ladder(at, 80., &proto) else { continue };
			if l.cost(&self.land).0 > 6. {
				continue;
			}
			self.extend(&mut l, rest);
			if self.settle_ladder(l, "Quarter lane", &Link::lane()) {
				built += 1;
			}
		}

		// Roads down to the sheltered low ground and out along the contours.
		let town = self.centers[1].1;
		let side = form.down.perp();
		let spokes = [
			form.low,
			town + form.down * 380. + side * 300.,
			town + form.down * 380. - side * 300.,
			town + form.down * 480.,
			town + side * 480. + form.down * 150.,
			town - side * 480. + form.down * 150.,
			civic - form.down * 380. + side * 200.,
			form.twin + form.axis * 200. + form.down * 250.,
		];
		for (i, s) in spokes.into_iter().enumerate() {
			let s = (s + Vec2::from_angle(self.h.unit(800 + i as u32) * TAU) * 60.)
				.clamp(center() - (HALF - 160.), center() + (HALF - 160.));
			if self.land.is_wet(s)
				|| !self.free(Strip { p: s, dir: Vec2::X, half: Vec2::splat(8.) })
			{
				continue;
			}
			let y = self.g(s) + 0.5;
			let before = self.ways.len();
			self.join("Country road", &[p3(s, y)], before, &Link::lane());
		}

		// Contour lanes branching from the ends of every ladder.
		let ladders = self.ladders.clone();
		for (i, l) in ladders.iter().enumerate() {
			for k in 0..=l.rows.len() {
				let (lo, hi) = l.extent(k);
				for (e, (u, dir)) in [(lo, -l.u), (hi, l.u)].into_iter().enumerate() {
					let salt = 1000 + (i * 31 + k * 7 + e) as u32;
					if self.h.unit(salt) < 0.35 {
						continue;
					}
					self.grow(l.street(k, u), dir, salt);
				}
			}
		}
		self.frontage();
	}

	/// Elevated streets on piers between quarters that face each other
	/// across a hollow.
	fn viaducts(&mut self) {
		let ends: Vec<Vec<(Vec3, Vec2)>> = self
			.ladders
			.iter()
			.map(|l| {
				(0..=l.rows.len())
					.flat_map(|k| {
						let (lo, hi) = l.extent(k);
						[(l.street(k, lo), -l.u), (l.street(k, hi), l.u)]
					})
					.collect()
			})
			.collect();
		let mut found: Vec<(f32, usize, usize, Vec3, Vec3)> = vec![];
		for i in 0..ends.len() {
			for j in i + 1..ends.len() {
				for &(a, da) in &ends[i] {
					for &(b, db) in &ends[j] {
						let run = a.xz().distance(b.xz());
						if !(50. ..220.).contains(&run) || (a.y - b.y).abs() > run * 0.12 {
							continue;
						}
						let dir = (b.xz() - a.xz()) / run;
						if dir.dot(da) < 0.3 || -dir.dot(db) < 0.3 {
							continue;
						}
						let s = Strip::between(a.xz() + dir * 3., b.xz() - dir * 3., 4.);
						if self.lots.iter().any(|l| l.strip().hits(s)) {
							continue;
						}
						if let Some(c) = &self.crossing {
							let x = Strip {
								p: c.at,
								dir: right_of(c.yaw),
								half: vec2(c.span.half_length, 16.),
							};
							if x.hits(s) {
								continue;
							}
						}
						let (mut dip, mut top) = (0f32, f32::MIN);
						for k in 1..10 {
							let p = a.lerp(b, k as f32 / 10.);
							let g = self.land.h(p.xz()) - p.y;
							dip = dip.max(-g);
							top = top.max(g);
						}
						if dip > 6. && dip < 30. && top < 3. {
							found.push((dip - run * 0.05, i, j, a, b));
						}
					}
				}
			}
		}
		found.sort_by(|a, b| b.0.total_cmp(&a.0));
		let mut used = vec![];
		for (_, i, j, a, b) in found {
			if used.len() >= 3 || used.contains(&(i, j)) {
				continue;
			}
			let s = Strip::between(a.xz(), b.xz(), 6.);
			let clash = self.ways.iter().any(|w| {
				w.way.kind == WayKind::Gallery
					&& Strip::between(w.way.path[0].xz(), w.way.path[w.way.path.len() - 1].xz(), 6.)
						.hits(s)
			});
			if clash {
				continue;
			}
			used.push((i, j));
			self.way("Viaduct", WayKind::Gallery, vec![a, b], 2.6);
			for e in [a, b] {
				self.way("Landing", WayKind::Square, vec![e - Vec3::Y * 0.02], 4.);
			}
		}
	}

	/// Carry a high street out over falling ground on piers and bring it
	/// down to the hillside by a stair.
	fn promenade(&mut self) {
		let ladders = self.ladders.clone();
		let mut built = 0;
		for l in &ladders {
			if built == 2 {
				break;
			}
			let mut best: Option<(f32, [Vec3; 4])> = None;
			for k in 0..l.rows.len().min(2) {
				let (lo, hi) = l.extent(k);
				for (a, base) in [(l.street(k, hi), l.u), (l.street(k, lo), -l.u)] {
					for t in -6..=6 {
						let dir = Vec2::from_angle(t as f32 * 0.2).rotate(base);
						for run in [50., 70., 90.] {
							let b = a + p3(dir * run, 0.);
							let s = Strip::between(a.xz() + dir * 18., b.xz(), 6.);
							if !self.free(s) || !self.dry(s) {
								continue;
							}
							let drops: Vec<f32> = (1..=8)
								.map(|i| a.y - self.land.h(a.xz() + dir * run * i as f32 / 8.))
								.collect();
							let end = drops[7];
							if drops.iter().any(|&d| d < -1.5) || !(4.5..16.).contains(&end) {
								continue;
							}
							let head = b + p3(dir * 6., 0.);
							let len = end / 0.34;
							let c = head.xz() + dir * len;
							let y = (self.land.h(c) + 0.6).clamp(b.y - len * 0.42, b.y - len * 0.2);
							if !self.free(Strip::between(b.xz(), c, 5.)) {
								continue;
							}
							let score = drops.iter().sum::<f32>() / 8. - (t as f32).abs() * 0.3;
							if best.is_none_or(|b| score > b.0) {
								best = Some((score, [a, b, head, p3(c, y)]));
							}
						}
					}
				}
			}
			let Some((_, [a, b, head, c])) = best else { continue };
			let before = self.ways.len();
			let taken = self.taken.len();
			self.way("Landing", WayKind::Square, vec![a - Vec3::Y * 0.02], 4.);
			self.way("Viaduct", WayKind::Gallery, vec![a, b], 2.6);
			self.way("Landing", WayKind::Square, vec![b - Vec3::Y * 0.02], 4.5);
			self.way("Viaduct stair", WayKind::Stair, vec![b, head, c], 2.4);
			if self
				.join("Contour lane", &[c], before, &Link { grade: 0.25, ..Link::lane() })
				.is_none()
			{
				self.ways.truncate(before);
				self.taken.truncate(taken);
				continue;
			}
			built += 1;
		}
	}

	/// Follow the contour outward from the end of a street.
	fn grow(&mut self, from: Vec3, mut dir: Vec2, salt: u32) {
		let h = SeededHash::new(self.seed ^ salt.wrapping_mul(2654435761));
		let mut p = from;
		let mut path = vec![from];
		let drift = (h.unit(1) - 0.7) * 0.08;
		let steps = 8 + (h.unit(2) * 14.) as usize;
		let mut joined = false;
		for i in 0..steps {
			let mut best: Option<(f32, Vec2, Vec3)> = None;
			for k in -3..=3 {
				let d = Vec2::from_angle(k as f32 * 0.13).rotate(dir);
				let q = p.xz() + d * 14.;
				let g = self.g(q) + 0.6;
				let want = p.y + drift * 14.;
				let y = (g * 0.6 + want * 0.4).clamp(p.y - 1.4, p.y + 1.4);
				let cost = (g - y).abs()
					+ (k as f32).abs() * 0.25
					+ h.unit(10 + i as u32 * 7 + (k + 3) as u32) * 0.3;
				if best.is_none_or(|b| cost < b.0) {
					best = Some((cost, d, p3(q, y)));
				}
			}
			let Some((cost, d, q)) = best else { break };
			if cost > 6. || !self.inside(q.xz(), 150.) || self.land.is_wet(q.xz()) {
				break;
			}
			let probe = Strip::between(p.xz() + d * 2., q.xz() + d * 4., 4.);
			if self.lots.iter().any(|l| l.strip().hits(probe)) {
				break;
			}
			if i > 0 && self.taken.iter().any(|t| t.hits(probe)) {
				let steep = self.ways.iter().any(|w| {
					w.way.kind == WayKind::Stair
						&& w.way.path.iter().any(|w| w.xz().distance(q.xz()) < 16.)
				});
				if steep {
					break;
				}
				// Meet the street ahead when the levels agree.
				let hit = self
					.ways
					.iter()
					.filter(|w| {
						!matches!(
							w.name,
							"Ravine path" | "End stair" | "Landing" | "Bridge approach"
						) && w.way.kind != WayKind::Gallery
					})
					.flat_map(|w| w.way.path.iter().copied())
					.filter(|w| w.xz().distance(q.xz()) < 14. && w.xz().distance(from.xz()) > 30.)
					.min_by(|a, b| a.distance(q).total_cmp(&b.distance(q)));
				if let Some(w) = hit {
					let run = w.xz().distance(p.xz());
					if run > 8. && (w.y - p.y).abs() / run < 0.15 {
						path.push(w);
						joined = true;
					}
				}
				break;
			}
			if self.open.iter().any(|t| t.hits(probe)) {
				break;
			}
			path.push(q);
			p = q;
			dir = d;
			if self.density(p.xz()) <= 0. && i > 4 {
				break;
			}
		}
		if path.len() < 5 {
			return;
		}
		if !joined {
			// Ease the end onto the ground.
			let n = path.len();
			let g = self.g(path[n - 1].xz()) + 0.3;
			let dy = (g - path[n - 1].y).clamp(-2., 2.);
			for j in 0..3 {
				path[n - 1 - j].y += dy * (3 - j) as f32 / 3.;
			}
		}
		self.record("Contour lane", &path, &Link::lane());
	}

	/// Fit complete frontage blocks along the free streets.
	fn frontage(&mut self) {
		let ways: Vec<Way> = self.ways.clone();
		let mut order: Vec<&Way> = ways
			.iter()
			.filter(|w| w.way.kind != WayKind::Gallery)
			.filter(|w| {
				matches!(
					w.name,
					"Summit road"
						| "Descent road" | "Ridge road"
						| "Saddle road" | "Contour road"
						| "Quarter lane" | "Country road"
						| "Contour lane"
				)
			})
			.collect();
		order.sort_by(|a, b| {
			let m = |w: &Way| self.density(w.way.path[w.way.path.len() / 2].xz());
			m(b).total_cmp(&m(a))
		});
		let cap = match self.variant {
			Variant::Dominant => 130,
			_ => 100,
		};
		// Share the budget so the outer bands are not starved.
		let mut budget = [cap / 5, cap / 5, cap / 7, cap / 8];
		for w in order {
			let path = &w.way.path;
			let mut s = vec![0.];
			for [a, b] in path.array_windows() {
				s.push(s[s.len() - 1] + a.xz().distance(b.xz()));
			}
			let total = s[s.len() - 1];
			let sample = |t: f32| {
				let i = s.partition_point(|&x| x < t).clamp(1, s.len() - 1);
				let f = ((t - s[i - 1]) / (s[i] - s[i - 1]).max(0.01)).clamp(0., 1.);
				path[i - 1].lerp(path[i], f)
			};
			for side in [-1., 1.] {
				let mut t = 24.;
				while t < total - 20. {
					let p = sample(t);
					let seed = self.next();
					let h = SeededHash::new(seed);
					let d = (self.density(p.xz()) + (h.unit(1) - 0.5) * 0.15).clamp(0., 1.);
					let form = if d > 0.6 {
						CrownForm::Tenements
					} else if d > 0.45 {
						CrownForm::Townhouses
					} else if d > 0.3 {
						CrownForm::EastRidge
					} else {
						CrownForm::Orchard
					};
					let band = match form {
						CrownForm::Tenements => 0,
						CrownForm::Townhouses => 1,
						CrownForm::EastRidge => 2,
						_ => 3,
					};
					if budget[band] == 0 {
						t += 40.;
						continue;
					}
					let rank = if d > 0.6 { 2 } else { u8::from(d > 0.25) };
					let gap = if d > 0.6 { 0.5 } else { 3. + (0.6 - d) * 70. * (0.6 + h.unit(2)) };
					let a = sample((t - 15.).max(0.));
					let b = sample((t + 15.).min(total));
					let along = (b.xz() - a.xz()).normalize_or(Vec2::X);
					let out = along.perp() * side;
					let half = form.half();
					let at = p.xz() + out * (w.way.half_width + 2.5 + half.y);
					if d < 0.04 && h.unit(3) < 0.4 {
						t += 60.;
						continue;
					}
					let placed = self.fit_lot(form, seed, rank, at, p, out, w.way.half_width)
						|| (form == CrownForm::Tenements
							&& self.fit_lot(
								CrownForm::Townhouses,
								seed,
								rank,
								p.xz() + out * (w.way.half_width + 16.5),
								p,
								out,
								w.way.half_width,
							));
					if placed {
						budget[band] -= 1;
					}
					t += if placed { 2. * half.x + gap } else { 14. };
				}
			}
		}
	}

	/// Fit one block beside a street, facing uphill whichever side it is on.
	#[allow(clippy::too_many_arguments)]
	fn fit_lot(
		&mut self,
		form: CrownForm,
		seed: u32,
		rank: u8,
		at: Vec2,
		road: Vec3,
		out: Vec2,
		width: f32,
	) -> bool {
		let half = form.half();
		let near = self.g(at - out * half.y);
		let far = self.g(at + out * half.y);
		let uphill = far >= near - 0.5;
		let up = if uphill { out } else { -out };
		let yaw = yaw_of(up);
		let flip = SeededHash::new(seed).unit(5) < 0.5;
		let block = CrownBlock::new(form, self.style, (far - near).abs(), rank, flip);
		let y = if uphill { road.y } else { road.y - block.rise() };
		let district = match form {
			CrownForm::Tenements => "Tenements",
			CrownForm::Townhouses => "Townhouses",
			CrownForm::EastRidge => "East Ridge",
			_ => "Orchards",
		};
		let lot = Lot { block, seed, at, y, yaw, district };
		let s = lot.strip();
		if !self.free(Strip { half: s.half - 0.2, ..s }) || !self.dry(s) {
			return false;
		}
		for a in [-1., 0., 1.] {
			for b in [-1., 0., 1.] {
				let q = lot.world(vec3(a * half.x, 0., b * half.y)).xz();
				let want = y + block.rise() * (b + 1.) * 0.5;
				let d = self.g(q) - want;
				if !(-12. ..9.).contains(&d) {
					return false;
				}
			}
		}
		// Doorstep from the street to the block's gate.
		let gate = if uphill { lot.front() } else { lot.rear() };
		let along = (gate.xz() - road.xz()).dot(out.perp());
		let Some(foot) = self.nearest_on_way(road.xz() + out.perp() * along) else { return false };
		let run = foot.xz().distance(gate.xz());
		if run > width + 8. || (foot.y - gate.y).abs() > (run - width).max(0.5) * 0.45 + 0.6 {
			return false;
		}
		self.place(lot);
		if (foot.y - gate.y).abs() > 0.05 || run > width + 0.3 {
			let edge = foot.lerp(gate, ((width - 0.5) / run.max(0.1)).min(0.9)).with_y(foot.y);
			let kind = if (foot.y - gate.y).abs() > 0.2 { WayKind::Stair } else { WayKind::Lane };
			self.way("Doorstep", kind, vec![edge, gate], 1.8);
		}
		true
	}

	fn nearest_on_way(&self, p: Vec2) -> Option<Vec3> {
		let mut best: Option<(f32, Vec3)> = None;
		for w in &self.ways {
			if w.name == "Doorstep" {
				continue;
			}
			for [a, b] in w.way.path.array_windows() {
				let d = b.xz() - a.xz();
				let t = ((p - a.xz()).dot(d) / d.length_squared().max(1e-4)).clamp(0., 1.);
				let q = a.lerp(*b, t);
				let dist = q.xz().distance_squared(p);
				if best.is_none_or(|b| dist < b.0) {
					best = Some((dist, q));
				}
			}
		}
		best.map(|b| b.1)
	}

	#[allow(clippy::too_many_arguments)]
	fn piece(&mut self, kind: InfillKind, at: Vec3, yaw: f32, half: Vec2, height: f32) -> bool {
		let s = Strip { p: at.xz(), dir: right_of(yaw), half };
		if !self.free(Strip { half: half - 0.3, ..s }) || !self.dry(s) {
			return false;
		}
		let (r, f) = (right_of(yaw) * half.x, ahead_of(yaw) * half.y);
		let mut lo = f32::MAX;
		let mut hi = f32::MIN;
		for c in [r + f, r - f, -r + f, -r - f] {
			let g = self.g(at.xz() + c);
			lo = lo.min(g);
			hi = hi.max(g);
		}
		if hi - at.y > 7. || at.y - lo > 12. {
			return false;
		}
		let seed = self.next();
		self.taken.push(s);
		self.pieces.push(Piece {
			piece: CrownInfill {
				kind,
				at,
				yaw,
				half,
				height,
				foot: (at.y - lo).max(0.) + 3.,
				seed,
			},
		});
		true
	}

	/// Close the gaps left between developments.
	pub(super) fn infill(&mut self) {
		use InfillKind::*;
		let ladders = self.ladders.clone();
		for l in &ladders {
			let yaw = yaw_of(-l.v);
			let dense = l.rank >= 2;
			for (r, row) in l.rows.iter().enumerate() {
				// Where one row overhangs the next, fill the bare street edge.
				let (lo, _) = l.extent(r + 1);
				let (_, hi) = l.extent(r + 1);
				let (lo0, hi0) = l.extent(r);
				for (a, b, upper) in [
					(lo + 6., row.shift, false),
					(row.shift + row.len(), hi - 6., false),
					(lo0 + 6., row.shift, true),
					(row.shift + row.len(), hi0 - 6., true),
				] {
					let len = b - a;
					if len < 5. {
						continue;
					}
					let depth = (row.depth * 0.5).min(if dense { 14. } else { 10. });
					let seed = self.next();
					let h = SeededHash::new(seed);
					let kind = if dense && len > 7. {
						if h.unit(1) < 0.7 {
							Party
						} else {
							Fountain
						}
					} else if h.unit(1) < 0.5 {
						Garden
					} else {
						Overlook
					};
					let len = if kind == Party { len } else { len.min(14.) };
					let u = if a >= row.shift { a + len * 0.5 } else { b - len * 0.5 };
					let (v, y, yaw) = if upper {
						(l.line(r) + STREET + depth * 0.5, l.level(r), yaw_of(l.v))
					} else {
						(l.line(r + 1) - STREET - depth * 0.5, l.level(r + 1), yaw)
					};
					self.piece(
						kind,
						p3(l.at(u, v), y),
						yaw,
						vec2(len * 0.5, depth * 0.5),
						7. + 5. * h.unit(2),
					);
				}
			}
			// A retaining edge and overlooks above the high street.
			let (lo, hi) = l.extent(0);
			let mut u = lo + 20.;
			while u < hi - 10. {
				let h = SeededHash::new(self.next());
				let depth = 10.;
				let c = l.at(u, -STREET - depth * 0.5);
				let y = l.level(0);
				let behind = self.g(l.at(u, -STREET - 14.));
				if dense && h.unit(1) < 0.7 {
					self.piece(
						Party,
						p3(c, y),
						yaw_of(-l.v),
						vec2(8., depth * 0.5),
						6. + 6. * h.unit(2),
					);
				} else if behind > y + 4. {
					self.piece(
						Retaining,
						p3(l.at(u, -STREET - 0.8), y),
						yaw_of(-l.v),
						vec2(8., 0.8),
						(behind - y).min(8.),
					);
				} else if h.unit(4) < 0.4 {
					self.piece(
						if dense && h.unit(3) < 0.5 { Stall } else { Garden },
						p3(l.at(u, -STREET - 3.), y),
						yaw_of(-l.v),
						vec2(4., 3.),
						3.,
					);
				}
				u += 16.;
			}
			// Below the lowest street.
			let k = l.rows.len();
			let (lo, hi) = l.extent(k);
			let mut u = lo + 14.;
			while u < hi - 8. {
				let h = SeededHash::new(self.next());
				let (kind, half) = match (h.unit(1) * 4.) as u32 {
					0 => (Overlook, vec2(5., 4.)),
					1 | 2 if dense => (Party, vec2(6., 5.)),
					3 if dense => (Stall, vec2(3., 2.5)),
					_ => (Garden, vec2(6., 4.)),
				};
				self.piece(
					kind,
					p3(l.at(u, l.line(k) + STREET + half.y), l.level(k)),
					yaw_of(l.v),
					half,
					6.,
				);
				u += 2. * half.x + if dense { 1. } else { 24. };
			}
		}

		// Small landings in the leftover frontage of free streets.
		let ways = self.ways.clone();
		for w in &ways {
			if !matches!(
				w.name,
				"Summit road"
					| "Descent road"
					| "Ridge road" | "Saddle road"
					| "Contour road"
					| "Quarter lane"
					| "Country road"
					| "Contour lane"
			) {
				continue;
			}
			if w.way.kind == WayKind::Gallery {
				continue;
			}
			for [a, b] in w.way.path.array_windows().copied().step_by(2) {
				let along = (b.xz() - a.xz()).normalize_or_zero();
				if along == Vec2::ZERO || (b.y - a.y).abs() > 1. {
					continue;
				}
				let m = a.midpoint(b);
				let d = self.density(m.xz());
				for side in [-1., 1.] {
					let h = SeededHash::new(self.next());
					if h.unit(1) > 0.06 + d * d * 0.9 {
						continue;
					}
					let out = along.perp() * side;
					let (kind, half) = if d > 0.5 {
						[
							(Party, vec2(5., 5.)),
							(Party, vec2(6., 5.)),
							(Stall, vec2(3., 2.5)),
							(Fountain, vec2(5., 5.)),
						][(h.unit(2) * 3.99) as usize]
					} else if d > 0.2 {
						[
							(Overlook, vec2(4.5, 3.5)),
							(Garden, vec2(5., 4.)),
							(Cottage, vec2(5.5, 5.5)),
						][(h.unit(2) * 2.99) as usize]
					} else {
						[(Cottage, vec2(5.5, 5.5)), (Garden, vec2(5., 4.))]
							[(h.unit(2) * 1.99) as usize]
					};
					let c = m.xz() + out * (w.way.half_width + 0.4 + half.y);
					if (self.g(c) - m.y).abs() > 4. {
						continue;
					}
					self.piece(kind, p3(c, m.y), yaw_of(out), half, 5. + 6. * d);
				}
			}
		}

		// Orchard rows and groves where the city thins out.
		let lots = self.lots.clone();
		for lot in lots
			.iter()
			.filter(|l| matches!(l.block.form, CrownForm::Orchard | CrownForm::EastRidge))
		{
			let half = lot.block.half();
			for i in 0..8u32 {
				let h = SeededHash::new(lot.seed.wrapping_add(i * 101));
				let side = if i % 2 == 0 { 1. } else { -1. };
				let x = side * (half.x + 6. + 7. * (i / 4) as f32 + h.unit(1) * 2.);
				let z = (h.unit(2) - 0.5) * 2. * half.y + if i % 4 < 2 { 0. } else { half.y };
				let p = lot.world(vec3(x, 0., z)).xz();
				let s = Strip { p, dir: Vec2::X, half: Vec2::splat(4.) };
				if self.free(s) && !self.land.is_wet(p) {
					let y = self.g(p) - 0.2;
					self.taken.push(s);
					self.pieces.push(Piece {
						piece: CrownInfill {
							kind: Tree,
							at: p3(p, y),
							yaw: 0.,
							half: Vec2::ONE,
							height: 6.,
							foot: 0.,
							seed: lot.seed,
						},
					});
				}
			}
		}
	}
}
