//! Frontage fitting. Complete developments claim land first; liminal
//! lots take only what remains.
use super::*;
use WorksBlock::*;

fn corners(s: Strip) -> [Vec2; 4] {
	[(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
		.map(|(a, b)| s.p + s.dir * s.half.x * a + s.dir.perp() * s.half.y * b)
}

impl City {
	/// Whether a footprint can stand at `level`. On a terrace it must lie
	/// wholly inside; off it, the earthwork must stay modest.
	fn fits(&self, s: Strip, level: f32, on: bool, limit: f32) -> bool {
		let pts = corners(s);
		if !self.free(s) || pts.iter().any(|&p| !self.inside(p, 40.)) {
			return false;
		}
		if on {
			return pts
				.iter()
				.all(|&p| self.terrace_at(p).is_some_and(|l| (l - level).abs() < 0.01));
		}
		if self.terraces.iter().any(|t| Strip { half: t.half + 3., ..t.strip() }.hits(s)) {
			return false;
		}
		self.site
			.relief(s)
			.is_some_and(|(lo, _, hi)| level - lo < limit && hi - level < limit * 0.7)
	}

	fn density(&self, p: Vec2) -> f32 {
		let (score, _) = self.influence(p);
		score
	}
}

fn choose(zone: Zone, d: f32, r: f32, q: f32) -> QuarterKind {
	let lofts = ((d * 4.) + q * 1.5 - 0.5).round().clamp(1., 4.) as u8;
	let pick = |list: &[QuarterKind]| list[((r * list.len() as f32) as usize).min(list.len() - 1)];
	let w = works;
	match zone {
		Zone::Industry => pick(&[w(Workshops), w(Yard), w(Repair)]),
		Zone::Civic if d > 0.75 => {
			pick(&[w(Offices(6 + (q * 6.) as u8)), w(Offices(8)), w(Terrace(4)), w(Court(4))])
		}
		Zone::Old if d > 0.45 => pick(&[
			w(Terrace(lofts)),
			w(Court(lofts)),
			w(Workshops),
			w(Court(lofts)),
			QuarterKind::Housing(Housing::ShopLane),
			w(Terrace(lofts)),
			w(Market),
		]),
		Zone::Civic | Zone::Workers | Zone::Old if d > 0.5 => pick(&[
			w(Terrace(lofts)),
			w(Terrace(lofts)),
			w(Court(lofts)),
			w(Court(lofts)),
			w(Terrace(lofts)),
			w(Workshops),
			w(Court(lofts)),
			w(Market),
		]),
		_ if d > 0.3 => pick(&[
			w(Terrace(lofts.min(2))),
			w(Court(lofts.min(2))),
			w(Workshops),
			w(Terrace(2)),
			QuarterKind::Housing(Housing::RentalCourt),
		]),
		_ if d > 0.05 => pick(&[w(Workshops), w(Terrace(1)), w(Court(1)), w(Suburb), w(Suburb)]),
		_ if d > -0.25 => pick(&[w(Suburb), w(Suburb), w(Suburb), w(Workshops)]),
		_ => w(Suburb),
	}
}

/// Larger blocks claim every street before smaller ones take the rest.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
	Full,
	Small,
}

fn lane(c: &mut City, a: Vec3, b: Vec3, half: f32) {
	c.work(
		"Doorstep",
		vec![a.xz(), b.xz()],
		half,
		vec![WorksSpan::Street { path: vec![a, b].into(), half, rails: false, kerbs: false }],
	);
}

fn lofts(d: f32) -> u8 {
	(d * 4.).round().clamp(1., 4.) as u8
}

fn frontage(c: &mut City, order: &[usize], pass: Pass) {
	for &i in order {
		let road = c.roads[i].clone();
		let (len, dir) = (road.length(), road.dir());
		for side in [-1., 1.] {
			let n = dir.perp() * side;
			// On a terrace a block may run past the end of a short segment
			// so long as its entrance stays on the street.
			let mut s = if road.level { -20. } else { 4. };
			while s < len - 4. {
				let salt = c.salt();
				let h = SeededHash::new(salt);
				let probe = road.sample((s + 24.).clamp(0., len)).xz() + n * 28.;
				let (_, zone) = c.influence(probe);
				let d = c.density(probe);
				let zone = if road.level {
					road.zone
				} else if zone == Zone::Civic && d > 0.95 {
					zone
				} else {
					Zone::Middle
				};
				let small = pass == Pass::Small;
				let keep = if road.level {
					1.
				} else if small {
					((d - 0.3) * 2.).clamp(0., 0.9)
				} else {
					(0.6 + d * 1.2).clamp(0.3, 0.97)
				};
				if d < -0.6 || h.unit(1) > keep {
					s += 40.;
					continue;
				}
				if !road.level && !small && (0.0..0.4).contains(&d) && h.unit(2) < 0.12 {
					let half = vec2(22., 20.);
					let door = road.sample((s + 22.).min(len));
					let ctr = door.xz() + n * (road.class.half() + 0.5 + half.y);
					let strip = Strip { p: ctr, dir, half };
					if c.fits(strip, door.y, false, 6.) {
						c.taken.push(strip);
						let kind =
							if h.unit(3) < 0.6 { WorksUse::Park } else { WorksUse::Allotment };
						c.lots.push(Lot {
							center: ctr,
							yaw: yaw_of(n),
							half,
							level: door.y,
							seed: salt,
							kind,
						});
						s += 46.;
						continue;
					}
				}
				let row = works(Row(lofts(d)));
				let kinds = if !small {
					vec![choose(zone, d, h.unit(4), h.unit(5))]
				} else if h.unit(9) < 0.5 {
					vec![works(Workshops), row]
				} else {
					vec![row]
				};
				let mut placed = None;
				for kind in kinds {
					let half = kind.reservation();
					let along = s + half.x;
					let inside = if road.level {
						(3. ..len - 3.).contains(&along)
					} else {
						along <= len - 4.
					};
					if !inside {
						continue;
					}
					let door = road.sample(along);
					let setback = if road.level {
						0.5
					} else {
						1.5 + (0.3 - d).clamp(0., 1.) * 8. * h.unit(6)
					};
					let ctr = door.xz() + n * (road.class.half() + setback + half.y);
					let strip = Strip { p: ctr, dir, half };
					if c.fits(strip, door.y, road.level, if d > 0.5 { 9. } else { 8. }) {
						let z = if road.level {
							zone
						} else if d > 0.1 {
							Zone::Middle
						} else {
							Zone::Fringe
						};
						if c.place(kind, ctr, n, door.y, z).is_some() {
							if setback > 1. {
								let a = door + at(n * (road.class.half() - 0.3), 0.);
								let b =
									at(door.xz() + n * (road.class.half() + setback + 0.3), door.y);
								lane(c, a, b, 2.);
							}
							placed = Some(half.x);
							break;
						}
					}
				}
				match placed {
					Some(w) => {
						let gap = if road.level {
							0.
						} else {
							1. + (0.5 - d).clamp(0., 1.2) * 26. * (0.5 + h.unit(7))
						};
						s += 2. * w + gap;
					}
					None => s += if road.level { 2. } else { 5. },
				}
			}
		}
	}
}

pub(super) fn developments(c: &mut City) {
	let mut order: Vec<usize> = (0..c.roads.len())
		.filter(|&i| c.roads[i].frontage && c.roads[i].length() > 12.)
		.collect();
	order.sort_by_key(|&i| (!c.roads[i].level, c.roads[i].class as u8));
	let split = order.iter().take_while(|&&i| c.roads[i].level).count();
	let (inner, outer) = order.split_at(split);
	for pass in [Pass::Full, Pass::Small] {
		frontage(c, inner, pass);
		c.rear_rank(true, pass);
		c.backfill(inner, pass);
	}
	for pass in [Pass::Full, Pass::Small] {
		frontage(c, outer, pass);
		c.rear_rank(false, pass);
	}
}

fn candidates(pass: Pass, d: f32, flip: bool) -> Vec<WorksBlock> {
	let n = lofts(d);
	match (pass, flip) {
		(Pass::Full, true) => vec![Court(n), Terrace(n)],
		(Pass::Full, false) => vec![Terrace(n), Court(n)],
		(Pass::Small, true) => vec![Workshops, Row(n)],
		(Pass::Small, false) => vec![Row(n)],
	}
}

impl City {
	/// A second rank behind the frontage of each terrace, reached from the
	/// street by its own paved lane.
	fn backfill(&mut self, order: &[usize], pass: Pass) {
		for depth in [0.5, 12., 22., 30., 44., 54.] {
			for &i in order {
				let road = self.roads[i].clone();
				let (len, dir) = (road.length(), road.dir());
				for side in [-1., 1.] {
					let n = dir.perp() * side;
					let mut s = 4.;
					while s < len - 4. {
						let door = road.sample(s);
						s += 4.;
						let edge = road.class.half();
						let end = door.xz() + n * (edge + depth);
						let way = Strip::between(door.xz() + n * (edge + 0.2), end, 1.6);
						if !self.free(way) {
							continue;
						}
						let flip = SeededHash::new(self.salt()).unit(1) < 0.5;
						let kinds = candidates(pass, self.density(end), flip);
						if let Some(w) = self.behind(&kinds, end, n, door.y, true, road.zone) {
							if depth > 1. {
								self.taken.push(way);
								let a = door + at(n * (edge - 0.3), 0.);
								lane(self, a, at(end + n * 0.3, door.y), 1.6);
							}
							s += w;
						}
					}
				}
			}
		}
	}

	/// Stand the first block that fits with an entrance on `door`.
	fn behind(
		&mut self,
		kinds: &[WorksBlock],
		door: Vec2,
		n: Vec2,
		level: f32,
		on: bool,
		zone: Zone,
	) -> Option<f32> {
		for &b in kinds {
			let half = b.half();
			// Each house of an infill row has its own door.
			let shifts: &[f32] = if matches!(b, Row(_)) { &[0., -8., 8.] } else { &[0.] };
			for &shift in shifts {
				let ctr = door + n * half.y + n.perp() * shift;
				let strip = Strip { p: ctr, dir: n.perp(), half };
				if self.fits(strip, level, on, 9.)
					&& self.place(works(b), ctr, n, level, zone).is_some()
				{
					return Some(half.x);
				}
			}
		}
		None
	}

	/// Fill the ground behind permeable blocks. The way in runs through
	/// the passages of the block in front and out of its rear gate.
	fn rear_rank(&mut self, on: bool, pass: Pass) {
		let mut i = 0;
		while i < self.plots.len() {
			let p = self.plots[i].clone();
			i += 1;
			let Some(b) = p.block() else { continue };
			if !matches!(b, Terrace(_) | Court(_) | Market | Workshops | Offices(_))
				|| self.on_terrace(p.strip()) != on
			{
				continue;
			}
			let d = self.density(p.center);
			if !on && d < 0.6 {
				continue;
			}
			let n = turn(p.yaw, Vec2::Y);
			let door = p.center + turn(p.yaw, b.gates()[1]);
			let kinds = candidates(pass, d, p.seed.is_multiple_of(2));
			if self.behind(&kinds, door, n, p.level, on, p.zone).is_some() {
				continue;
			}
			for depth in [8., 16.] {
				let end = door + n * depth;
				let way = Strip::between(door + n * 0.2, end, 1.6);
				if !self.free(way) {
					break;
				}
				if self.behind(&kinds, end, n, p.level, on, p.zone).is_some() {
					self.taken.push(way);
					lane(self, at(door - n * 0.3, p.level), at(end + n * 0.3, p.level), 1.6);
					break;
				}
			}
		}
	}
}

pub(super) fn liminal(c: &mut City) {
	// Furnish the larger spaces left open on the terraces.
	let terraces = c.terraces.clone();
	for t in terraces {
		let cell = 8.;
		let nx = (t.half.x * 2. / cell) as i32;
		let ny = (t.half.y * 2. / cell) as i32;
		let o = t.strip_c - turn(t.yaw, t.half);
		let pos = |i: f32, j: f32| o + turn(t.yaw, vec2(i, j) * cell);
		let dir = turn(t.yaw, Vec2::X);
		let mut open = vec![false; (nx * ny).max(0) as usize];
		let near: Vec<Strip> = c.taken.iter().copied().filter(|s| s.hits(t.strip())).collect();
		for j in 0..ny {
			for i in 0..nx {
				let s = Strip {
					p: pos(i as f32 + 0.5, j as f32 + 0.5),
					dir,
					half: Vec2::splat(cell * 0.5 - 0.1),
				};
				open[(j * nx + i) as usize] = !near.iter().any(|n| n.hits(s));
			}
		}
		// Greedy rectangles.
		for j in 0..ny {
			for i in 0..nx {
				if !open[(j * nx + i) as usize] {
					continue;
				}
				let mut w = 1;
				while i + w < nx && w < 5 && open[(j * nx + i + w) as usize] {
					w += 1;
				}
				let mut d = 1;
				while j + d < ny && d < 5 && (0..w).all(|k| open[((j + d) * nx + i + k) as usize]) {
					d += 1;
				}
				for b in 0..d {
					for a in 0..w {
						open[((j + b) * nx + i + a) as usize] = false;
					}
				}
				let ctr = pos(i as f32 + w as f32 * 0.5, j as f32 + d as f32 * 0.5);
				let half = vec2(w as f32, d as f32) * cell * 0.5;
				let salt = c.salt();
				let r = SeededHash::new(salt).unit(0);
				let industrial = c
					.plots
					.iter()
					.filter(|p| p.center.distance(ctr) < 70. + p.kind.reservation().x)
					.min_by(|a, b| a.center.distance(ctr).total_cmp(&b.center.distance(ctr)))
					.is_some_and(|p| p.zone == Zone::Industry);
				let small = w.min(d);
				let rim = i == 0 || j == 0 || i + w == nx || j + d == ny;
				c.taken.push(Strip { p: ctr, dir, half });
				// Narrow seams and some yards stay open paving.
				if small < 2 || (industrial && r >= 0.8) {
					continue;
				}
				let kind = if industrial {
					WorksUse::Service
				} else if small >= 3 && rim {
					WorksUse::Park
				} else if small >= 4 {
					if r < 0.5 {
						WorksUse::Park
					} else {
						WorksUse::Rest
					}
				} else if r < 0.35 {
					WorksUse::Kiosk
				} else if r < 0.8 {
					WorksUse::Rest
				} else {
					WorksUse::Shed
				};
				c.lots.push(Lot {
					center: ctr,
					yaw: t.yaw,
					half,
					level: t.level,
					seed: salt,
					kind,
				});
			}
		}
	}
	// Small lots in the gaps along outer streets.
	let roads: Vec<Road> = c.roads.iter().filter(|r| !r.level && r.frontage).cloned().collect();
	for road in roads {
		let (len, dir) = (road.length(), road.dir());
		for side in [-1., 1.] {
			let n = dir.perp() * side;
			let mut s = 12.;
			while s < len - 10. {
				let salt = c.salt();
				let h = SeededHash::new(salt);
				let door = road.sample(s);
				let d = c.density(door.xz());
				let r = h.unit(1);
				let (kind, half) = if d > 0.35 {
					(if r < 0.5 { WorksUse::Kiosk } else { WorksUse::Rest }, vec2(7., 7.))
				} else if d > 0. {
					(
						if r < 0.4 {
							WorksUse::Shed
						} else if r < 0.7 {
							WorksUse::Allotment
						} else {
							WorksUse::Cottage
						},
						vec2(10., 11.),
					)
				} else {
					(
						if r < 0.55 {
							WorksUse::Cottage
						} else if r < 0.85 {
							WorksUse::Allotment
						} else {
							WorksUse::Shed
						},
						vec2(10., 11.),
					)
				};
				let chance = (0.5 + d).clamp(0.25, 0.8);
				let setback = 1. + h.unit(2) * 6. * (0.4 - d).clamp(0., 1.);
				let ctr = door.xz() + n * (road.class.half() + setback + half.y);
				let strip = Strip { p: ctr, dir, half };
				if h.unit(3) < chance && d > -0.9 && c.fits(strip, door.y, false, 4.5) {
					c.taken.push(strip);
					c.lots.push(Lot {
						center: ctr,
						yaw: yaw_of(n),
						half,
						level: door.y,
						seed: salt,
						kind,
					});
					s += half.x * 2. + 4. + h.unit(4) * 16.;
				} else {
					s += 8.;
				}
			}
		}
	}
}
