//! Meridian Works, an opt-in industrial capital on the reserved study site.
//! One deterministic plan fixes the ground, the streets, every development
//! and the walks used to verify them.
use super::*;
use crate::built::{Connectivity, DistrictSite, SettlementCell};
use bevy::math::vec2;
use procedural_common::SeededHash;
use urbanization_developments::quarters::{
	Housing, MarketPlot, QuarterSite, Strip, WorksBlock, WorksLink, WorksLot, WorksSpan, WorksUse,
};
use urbanization_developments::PadForm;

mod fill;
mod layout;
mod site;

use site::{Frame, Site};

fn center() -> Vec2 {
	vec2(-9720., 18680.)
}

fn at(p: Vec2, y: f32) -> Vec3 {
	vec3(p.x, y, p.y)
}

fn yaw_of(d: Vec2) -> f32 {
	d.x.atan2(d.y)
}

/// World offset of a local (x, z) under `yaw`.
fn turn(yaw: f32, l: Vec2) -> Vec2 {
	let (s, c) = yaw.sin_cos();
	vec2(c * l.x + s * l.y, -s * l.x + c * l.y)
}

fn works(b: WorksBlock) -> QuarterKind {
	QuarterKind::Housing(Housing::Works(b))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pattern {
	/// A long planned spine with one dense downtown.
	Spine,
	/// Several works gathered around an older trade center.
	Constellation,
}

impl Pattern {
	fn of(seed: u32) -> Self {
		if seed.is_multiple_of(2) {
			Self::Spine
		} else {
			Self::Constellation
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Zone {
	Industry,
	Civic,
	Workers,
	Old,
	Middle,
	Fringe,
}

#[derive(Clone, Debug)]
struct Plot {
	kind: QuarterKind,
	center: Vec2,
	yaw: f32,
	level: f32,
	seed: u32,
	zone: Zone,
}

impl Plot {
	fn world(&self, l: Vec3) -> Vec3 {
		at(self.center + turn(self.yaw, l.xz()), self.level + l.y)
	}
	fn strip(&self) -> Strip {
		Strip { p: self.center, dir: turn(self.yaw, Vec2::X), half: self.kind.reservation() }
	}
	fn block(&self) -> Option<WorksBlock> {
		match self.kind {
			QuarterKind::Housing(Housing::Works(b)) => Some(b),
			_ => None,
		}
	}
	fn route(&self) -> Vec<Vec3> {
		self.block().map_or_else(Vec::new, |b| {
			b.route(self.seed).into_iter().map(|p| self.world(p)).collect()
		})
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
	Freight,
	Avenue,
	Street,
	Lane,
}

impl Class {
	fn half(self) -> f32 {
		match self {
			Self::Freight => 5.,
			Self::Avenue => 5.,
			Self::Street => 3.5,
			Self::Lane => 2.2,
		}
	}
}

#[derive(Clone, Debug)]
struct Road {
	path: Vec<Vec3>,
	class: Class,
	zone: Zone,
	/// Whether frontage may be fitted along this road.
	frontage: bool,
	level: bool,
}

impl Road {
	fn a(&self) -> Vec3 {
		self.path[0]
	}
	fn b(&self) -> Vec3 {
		self.path[self.path.len() - 1]
	}
	fn length(&self) -> f32 {
		self.a().xz().distance(self.b().xz())
	}
	fn dir(&self) -> Vec2 {
		(self.b() - self.a()).xz().normalize_or_zero()
	}
	fn sample(&self, s: f32) -> Vec3 {
		let n = self.path.len() - 1;
		let u = (s / self.length()).clamp(0., 1.) * n as f32;
		let i = (u.floor() as usize).min(n - 1);
		self.path[i].lerp(self.path[i + 1], u - i as f32)
	}
}

/// A named piece of infrastructure, kept for review and tests.
#[derive(Clone, Debug)]
struct Work {
	name: &'static str,
	outline: Vec<Vec2>,
	half: f32,
	spans: Vec<WorksSpan>,
}

#[derive(Clone, Copy, Debug)]
struct Lot {
	center: Vec2,
	yaw: f32,
	half: Vec2,
	level: f32,
	seed: u32,
	kind: WorksUse,
}

/// A level terrace of the core, in world space.
#[derive(Clone, Copy, Debug)]
struct Platform {
	strip_c: Vec2,
	yaw: f32,
	half: Vec2,
	level: f32,
}

impl Platform {
	fn strip(&self) -> Strip {
		Strip { p: self.strip_c, dir: turn(self.yaw, Vec2::X), half: self.half }
	}
	fn contains(&self, p: Vec2) -> bool {
		let l = turn(-self.yaw, p - self.strip_c);
		l.x.abs() <= self.half.x && l.y.abs() <= self.half.y
	}
}

struct City {
	seed: u32,
	pattern: Pattern,
	site: Site,
	plots: Vec<Plot>,
	roads: Vec<Road>,
	works: Vec<Work>,
	lots: Vec<Lot>,
	terraces: Vec<Platform>,
	taken: Vec<Strip>,
	/// Ground beneath elevated works: open to streets, closed to buildings.
	aloft: Vec<Strip>,
	supply: Vec<Vec3>,
	/// The launch corridor, closed to every building and work.
	launch: Strip,
	poles: Vec<(Vec2, f32, Zone)>,
	walks: Vec<(&'static str, Vec<Vec3>)>,
	views: Vec<(&'static str, Vec3, Vec3)>,
	crossings: Vec<Vec3>,
	counter: u32,
	/// Hard edge: ground behind frame line `v`, short of `end`, stays empty.
	edge: Option<(Frame, f32, f32)>,
}

impl City {
	fn salt(&mut self) -> u32 {
		self.counter += 1;
		let h = SeededHash::new(self.seed ^ 0x4d57_0000);
		(h.unit(self.counter) * 4_000_000_000.) as u32 ^ self.counter.wrapping_mul(2654435761)
	}
	fn free(&self, s: Strip) -> bool {
		let probe = Strip { half: s.half - Vec2::splat(0.05), ..s };
		!self.launch.hits(probe) && !self.taken.iter().chain(&self.aloft).any(|t| t.hits(probe))
	}
	fn inside(&self, p: Vec2, margin: f32) -> bool {
		(p - center()).abs().max_element() < 980. - margin
			&& self.edge.is_none_or(|(f, v, end)| {
				let l = f.local(p);
				l.y > v || l.x > end
			})
	}
	fn terrace_at(&self, p: Vec2) -> Option<f32> {
		self.terraces.iter().find(|t| t.contains(p)).map(|t| t.level)
	}
	fn ground(&self, p: Vec2) -> f32 {
		self.terrace_at(p).unwrap_or_else(|| self.site.height(p))
	}

	/// Claim a development whose front (local -Z) faces `facing`.
	fn place(
		&mut self,
		kind: QuarterKind,
		c: Vec2,
		inward: Vec2,
		level: f32,
		zone: Zone,
	) -> Option<usize> {
		let yaw = yaw_of(inward);
		let seed = self.salt();
		let plot = Plot { kind, center: c, yaw, level, seed, zone };
		let s = plot.strip();
		if !self.free(s) {
			return None;
		}
		self.taken.push(s);
		self.plots.push(plot);
		Some(self.plots.len() - 1)
	}

	/// Place a development with its front edge on `door`, facing back
	/// along `-inward`.
	fn front(
		&mut self,
		kind: QuarterKind,
		door: Vec2,
		inward: Vec2,
		level: f32,
		zone: Zone,
	) -> Option<usize> {
		let half = kind.reservation();
		self.place(kind, door + inward * half.y, inward, level, zone)
	}

	fn flat_road(&mut self, a: Vec2, b: Vec2, level: f32, class: Class, zone: Zone) -> usize {
		self.push_road(vec![at(a, level), at(b, level)], class, zone, true)
	}

	fn push_road(&mut self, path: Vec<Vec3>, class: Class, zone: Zone, level: bool) -> usize {
		let (a, b) = (path[0].xz(), path[path.len() - 1].xz());
		self.taken.push(Strip::between(a, b, class.half()));
		self.roads
			.push(Road { path, class, zone, frontage: class != Class::Freight, level });
		self.roads.len() - 1
	}

	/// A street that follows the ground between two fixed ends, holding
	/// the first `hold` metres level. The profile rides over rises where
	/// it can and cuts shallowly elsewhere.
	fn graded(&mut self, a: Vec3, b: Vec3, class: Class, zone: Zone, hold: f32) -> Option<usize> {
		let len = a.xz().distance(b.xz());
		if len < 8. || (a.y - b.y).abs() > (len - hold) * 0.13 {
			return None;
		}
		let n = (len / 12.).ceil().max(2.) as usize;
		let mut path: Vec<Vec3> = (0..=n).map(|i| a.lerp(b, i as f32 / n as f32)).collect();
		let held = (hold / len * n as f32).round() as usize;
		let side = (b - a).xz().normalize().perp() * class.half();
		let mut raw = vec![0.; n + 1];
		for i in 1..n {
			let q = path[i].xz();
			if self.site.wet(q) {
				return None;
			}
			raw[i] = self.ground(q).max(self.ground(q + side)).max(self.ground(q - side));
			if i <= held {
				path[i].y = a.y;
				if (a.y - raw[i]).abs() > 9. {
					return None;
				}
				continue;
			}
			let t = (i - held) as f32 / (n - held) as f32;
			path[i].y = a.y + (b.y - a.y) * t;
			let w = ((t.min(1. - t) * len) / 50.).min(1.);
			path[i].y = (path[i].y + (raw[i] + 0.6 - path[i].y) * w).max(raw[i] + 0.3);
		}
		let step = len / n as f32 * 0.13;
		for i in held + 1..n {
			path[i].y = path[i].y.max(path[i - 1].y - step);
		}
		for i in (held + 1..n).rev() {
			path[i].y = path[i].y.max(path[i + 1].y - step);
		}
		for i in held + 1..n {
			let hi = (a.y + step * (i - held) as f32).min(b.y + step * (n - i) as f32);
			path[i].y = path[i].y.min(hi);
			if path[i].y - raw[i] > 12. || raw[i] - path[i].y > 5. {
				return None;
			}
		}
		Some(self.push_road(path, class, zone, false))
	}

	fn node(&self, p: Vec2) -> Vec3 {
		at(p, self.terrace_at(p).unwrap_or_else(|| self.site.height(p) + 1.))
	}

	fn work(&mut self, name: &'static str, outline: Vec<Vec2>, half: f32, spans: Vec<WorksSpan>) {
		self.works.push(Work { name, outline, half, spans });
	}

	fn influence(&self, p: Vec2) -> (f32, Zone) {
		let mut best = (f32::NEG_INFINITY, Zone::Fringe);
		for &(c, strength, zone) in &self.poles {
			let reach = if self.pattern == Pattern::Spine { 480. } else { 400. };
			let score = strength - p.distance(c) / reach;
			if score > best.0 {
				best = (score, zone);
			}
		}
		best
	}
}

fn plan(seed: u32, ground: &mut impl SiteGround) -> Option<City> {
	let mut site = Site::survey(ground)?;
	let pattern = Pattern::of(seed);
	for attempt in 0..6 {
		let mut city = City {
			seed,
			pattern,
			site,
			plots: Vec::new(),
			roads: Vec::new(),
			works: Vec::new(),
			lots: Vec::new(),
			terraces: Vec::new(),
			taken: Vec::new(),
			aloft: Vec::new(),
			supply: Vec::new(),
			launch: Strip { p: vec2(1e7, 1e7), dir: Vec2::X, half: Vec2::ONE },
			poles: Vec::new(),
			walks: Vec::new(),
			views: Vec::new(),
			crossings: Vec::new(),
			counter: 0,
			edge: None,
		};
		if layout::build(&mut city, attempt).is_none() {
			site = city.site;
			continue;
		}
		fill::developments(&mut city);
		// Climb to an upper room of the terrace nearest the first crossing.
		let x = city.crossings[0].xz();
		let home = city
			.plots
			.iter()
			.filter(|p| matches!(p.block(), Some(WorksBlock::Terrace(_))))
			.min_by(|a, b| a.center.distance(x).total_cmp(&b.center.distance(x)))
			.cloned();
		if let Some(p) = home {
			let climb: Vec<Vec3> = p
				.block()
				.map_or_else(Vec::new, |b| b.climb(p.seed))
				.into_iter()
				.map(|q| p.world(q))
				.collect();
			if let [.., top, a, b] = climb[..] {
				let across = (a - top).normalize_or_zero();
				let inward = (b - a).normalize_or_zero();
				city.views.push((
					"loft",
					a + Vec3::Y * 1.7 - inward * 0.3,
					b + across * 1.6 + inward * 1.5 + Vec3::Y * 0.6,
				));
			}
			city.walks.push(("loft", climb));
		}
		fill::liminal(&mut city);
		return Some(city);
	}
	None
}

pub(super) fn fit<G: RichmondGround>(
	seed: u32,
	ground: &mut impl SiteGround,
) -> Option<Settlement<G>> {
	plan(seed, ground).map(City::settle)
}

const TIGHT: PadParams = PadParams { berm: 0., ease: 6., round: 0.5 };

impl City {
	fn on_terrace(&self, s: Strip) -> bool {
		self.terrace_at(s.p).is_some()
	}

	fn settle<G: RichmondGround>(self) -> Settlement<G> {
		let mut forms: Vec<PadForm> = Vec::new();
		let mut clearings = Vec::new();
		let mut cells = Vec::new();
		let bounds = |s: Strip, m: f32| {
			let e = s.dir.abs() * s.half.x + s.dir.perp().abs() * s.half.y + Vec2::splat(m);
			Rect::from_center_half_size(s.p, e)
		};
		let frame = |c: Vec2, y: f32, seed: u32| QuarterSite {
			center: c,
			yaw: 0.,
			seed,
			kind: QuarterKind::Bourse,
			pad: PadPlan { height: y, forms: vec![] },
		};
		let mut salt = self.seed;
		let mut link = |spans: Vec<WorksSpan>, cells: &mut Vec<DistrictSite>| {
			let probe = WorksLink::new(spans);
			let pts: Vec<Vec3> = probe.anchors().collect();
			if pts.is_empty() {
				return;
			}
			let c = pts.iter().fold(Vec2::ZERO, |a, p| a + p.xz()) / pts.len() as f32;
			let y = pts.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
			let o = at(c, y);
			let spans = probe.spans.iter().map(|s| s.shifted(-o)).collect();
			salt = salt.wrapping_add(7919);
			cells.push(DistrictSite(
				frame(c, y, salt),
				SettlementCell::Connectivity(Connectivity::Works(WorksLink::new(spans))),
			));
		};
		for t in &self.terraces {
			forms.extend(
				PadPlan::building_skirt(
					t.strip_c,
					t.half,
					t.yaw,
					t.level,
					PadParams { berm: 0., ease: 24., round: 0. },
				)
				.forms,
			);
			clearings.push(bounds(t.strip(), 0.));
			// Tile the paving so each piece streams with its neighbourhood.
			let n = (t.half * 2. / 240.).ceil().max(Vec2::ONE);
			let size = t.half * 2. / n;
			for i in 0..n.x as usize {
				for j in 0..n.y as usize {
					let l = -t.half + size * vec2(i as f32 + 0.5, j as f32 + 0.5);
					let c = t.strip_c + turn(t.yaw, l);
					link(
						vec![WorksSpan::Ground {
							at: at(c, t.level),
							half: size * 0.5,
							yaw: t.yaw,
						}],
						&mut cells,
					);
				}
			}
		}
		let mut members = Vec::new();
		for (i, p) in self.plots.iter().enumerate() {
			let s = p.strip();
			let pad = if self.on_terrace(s) {
				PadPlan { height: p.level, forms: vec![] }
			} else {
				PadPlan::building_skirt(p.center, s.half, p.yaw, p.level, TIGHT)
			};
			let r = bounds(s, 5.);
			let cell = if i == 0 {
				three_markets::reservation()
			} else {
				Aabb3d::new(at(r.center(), 0.), at(r.half_size(), 1.))
			};
			members.push(RichmondDevelopment::Quarter {
				cell,
				pads: vec![DevelopmentPad::from(&pad)],
				plan: Box::new(QuarterSite {
					kind: p.kind,
					center: p.center,
					yaw: p.yaw,
					pad,
					seed: p.seed,
				}),
			});
		}
		let mut groups: Vec<(Vec2, Vec<WorksSpan>)> = Vec::new();
		for w in &self.works {
			if w.name == "Doorstep" {
				let m = w.outline[0];
				match groups.iter_mut().find(|g| g.0.distance(m) < 110.) {
					Some(g) => g.1.extend(w.spans.iter().cloned()),
					None => groups.push((m, w.spans.clone())),
				}
				continue;
			}
			for s in w.spans.iter() {
				if let WorksSpan::Cut { at: c, yaw, length, .. } = s {
					let half = vec2(WorksLink::CUT_HALF + WorksLink::BANK - 2., length * 0.5);
					forms.extend(
						PadPlan::building_skirt(
							c.xz(),
							half,
							*yaw,
							c.y - WorksLink::CUT_DEPTH - 0.5,
							PadParams { berm: 0., ease: 2., round: 0. },
						)
						.forms,
					);
				}
			}
			for [a, b] in w.outline.array_windows() {
				// Short pieces keep diagonal corridors from clearing a square.
				let n = (a.distance(*b) / w.half.max(10.)).ceil().max(1.);
				for i in 0..n as usize {
					let (p, q) = (a.lerp(*b, i as f32 / n), a.lerp(*b, (i + 1) as f32 / n));
					clearings.push(bounds(Strip::between(p, q, w.half), 1.));
				}
			}
			link(w.spans.clone(), &mut cells);
		}
		// Group short streets into shared cells.
		for r in &self.roads {
			let half = r.class.half();
			let (a, b) = (r.a(), r.b());
			if !r.level {
				let pts: Vec<Vec2> = r.path.iter().map(|p| p.xz()).collect();
				let ys: Vec<f32> = r.path.iter().map(|p| p.y - 0.1).collect();
				forms.extend(
					PadPlan::graded_polyline(&pts, &ys, half + 2., PadParams::path()).forms,
				);
				// Graded reaches cannot lower ground, so cuttings use short steps.
				for [p, q] in r.path.array_windows() {
					for k in 0..3 {
						let s = p.lerp(*q, (k as f32 + 0.5) / 3.);
						let side = r.dir().perp() * half;
						let top = self
							.site
							.height(s.xz())
							.max(self.site.height(s.xz() + side))
							.max(self.site.height(s.xz() - side));
						if top > s.y - 0.2 && self.terrace_at(s.xz()).is_none() {
							let low =
								p.lerp(*q, k as f32 / 3.).y.min(p.lerp(*q, (k + 1) as f32 / 3.).y);
							let len = p.xz().distance(q.xz()) / 6.;
							forms.extend(
								PadPlan::building_skirt(
									s.xz(),
									vec2(half + 3., len),
									yaw_of(r.dir()),
									low - 0.3,
									PadParams { berm: 0., ease: 4., round: 0. },
								)
								.forms,
							);
						}
					}
				}
			}
			for [p, q] in r.path.array_windows() {
				clearings.push(Rect::from_corners(p.xz(), q.xz()).inflate(half + 1.));
			}
			let mut spans = vec![WorksSpan::Street {
				path: r.path.clone().into(),
				half,
				rails: r.class == Class::Freight,
				kerbs: r.class != Class::Lane,
			}];
			if r.class != Class::Freight {
				spans.push(WorksSpan::Junction { at: a, radius: half });
				spans.push(WorksSpan::Junction { at: b, radius: half });
			}
			let m = a.midpoint(b).xz();
			match groups.iter_mut().find(|g| g.0.distance(m) < 110.) {
				Some(g) => g.1.extend(spans),
				None => groups.push((m, spans)),
			}
		}
		for (_, spans) in groups {
			link(spans, &mut cells);
		}
		let mut groups: Vec<(Vec2, Vec<Lot>)> = Vec::new();
		for l in &self.lots {
			let s = Strip { p: l.center, dir: turn(l.yaw, Vec2::X), half: l.half };
			if !self.on_terrace(s) {
				forms
					.extend(PadPlan::building_skirt(l.center, l.half, l.yaw, l.level, TIGHT).forms);
			}
			clearings.push(bounds(s, 0.5));
			match groups.iter_mut().find(|g| g.0.distance(l.center) < 90.) {
				Some(g) => g.1.push(*l),
				None => groups.push((l.center, vec![*l])),
			}
		}
		for (c, lots) in groups {
			let y = lots.iter().map(|l| l.level).fold(f32::INFINITY, f32::min);
			let o = at(c, y);
			let plots = lots
				.iter()
				.map(|l| {
					MarketPlot::Works(WorksLot {
						at: at(l.center, l.level) - o,
						yaw: l.yaw,
						half: l.half,
						seed: l.seed,
						kind: l.kind,
					})
				})
				.collect();
			cells.push(DistrictSite(frame(c, y, lots[0].seed), SettlementCell::Liminal(plots)));
		}
		let anchor = members.remove(0);
		let level = self.plots[0].level;
		let mut result = Settlement::single(anchor);
		result.city = Some(Box::new(three_markets::City {
			markets: members,
			streets: cells,
			support: PadComplex::from(&PadPlan { height: level, forms }),
			clearings,
		}));
		result
	}
}

#[cfg(test)]
mod tests;
