//! Nine Locks: a seeded river city on one reserved Discovery reach.
//! The planner measures the natural watercourse, seats Black Weir across
//! it and replaces the built reach with impounded pounds, basins and
//! locks. Water fixes the levels; bridges fix where streets meet.
use super::*;
use crate::built::{Connectivity, DistrictSite, SettlementCell};
use crate::settlement::three_markets::City;
use bevy::math::vec2;
use procedural_common::SeededHash;
use urbanization_developments::quarters::{
	CanalBlock, CanalForm, Feeder, Housing, Margin, MarginKind, MarketPlot, OrraPlan, Outbuilding,
	Outlying, Pound, QuarterSite, Span, SpanKind, Strip, Waterworks, WeirPlan,
};
use urbanization_developments::PadForm;

mod core;
mod fabric;
mod fringe;
mod plan;
mod river;
#[cfg(test)]
mod route;
#[cfg(test)]
mod tests;

use river::{Land, River};

/// Half extent of the reservation: four Crossmarkets of land.
const HALF: f32 = 980.;
/// Quay height above the water it serves.
const FREEBOARD: f32 = CanalBlock::RACE_DROP;

fn reservation_center() -> Vec2 {
	vec2(14373., -7574.)
}

pub(crate) fn reservation() -> Aabb3d {
	let c = reservation_center();
	Aabb3d::new(vec3(c.x, 0., c.y), vec3(HALF, 1., HALF))
}

fn point(at: Vec2, y: f32) -> Vec3 {
	vec3(at.x, y, at.y)
}

fn mix(seed: u32, key: u32) -> u32 {
	let mut x = seed ^ key.wrapping_mul(0x9e37_79b9).wrapping_add(0x7f4a_7c15);
	x ^= x >> 16;
	x = x.wrapping_mul(0x85eb_ca6b);
	x ^= x >> 13;
	x = x.wrapping_mul(0xc2b2_ae35);
	x ^ (x >> 16)
}

/// A posed frame: local +Z runs along `axis`.
#[derive(Clone, Copy, Debug)]
struct Frame {
	o: Vec2,
	axis: Vec2,
}

impl Frame {
	fn right(self) -> Vec2 {
		vec2(self.axis.y, -self.axis.x)
	}
	fn at(self, x: f32, z: f32) -> Vec2 {
		self.o + self.right() * x + self.axis * z
	}
	fn local(self, w: Vec2) -> Vec2 {
		let d = w - self.o;
		vec2(d.dot(self.right()), d.dot(self.axis))
	}
	fn yaw(self) -> f32 {
		self.axis.x.atan2(self.axis.y)
	}
	fn strip(self, x: f32, z: f32, half: Vec2) -> Strip {
		Strip { p: self.at(x, z), dir: self.right(), half }
	}
	fn child(self, x: f32, z: f32, axis: Vec2) -> Frame {
		Frame { o: self.at(x, z), axis: (self.right() * axis.x + self.axis * axis.y).normalize() }
	}
	fn world3(self, y: f32, l: Vec3) -> Vec3 {
		point(self.at(l.x, l.z), y + l.y)
	}
}

fn bounds(s: Strip) -> Rect {
	let e = s.dir.abs() * s.half.x + s.dir.perp().abs() * s.half.y;
	Rect::from_center_half_size(s.p, e)
}

fn grow(s: Strip, m: f32) -> Strip {
	Strip { half: s.half + Vec2::splat(m), ..s }
}

fn datum(center: Vec2, height: f32, seed: u32) -> QuarterSite {
	QuarterSite {
		center,
		yaw: 0.,
		seed,
		kind: QuarterKind::Bourse,
		pad: PadPlan { height, forms: vec![] },
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
	Development,
	Liminal,
	Connectivity,
	Water,
}

/// One footprint of the finished plan, kept for review and tests.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
struct Mark {
	role: Role,
	label: String,
	at: Vec2,
	dir: Vec2,
	half: Vec2,
	level: f32,
}

/// A walkable edge of the circulation graph.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
struct Way {
	path: Vec<Vec3>,
	kind: &'static str,
}

struct Works {
	seed: u32,
	counter: u32,
	sites: Vec<(QuarterSite, Strip)>,
	cells: Vec<DistrictSite>,
	forms: Vec<PadForm>,
	clearings: Vec<Rect>,
	taken: Vec<Strip>,
	/// Footprints that no joining street may cross.
	solid: Vec<Strip>,
	/// Engineered water with its surface level.
	water: Vec<(Strip, f32)>,
	/// Level ground graded around the engineered water.
	terraces: Vec<(Strip, f32)>,
	marks: Vec<Mark>,
	ways: Vec<Way>,
	/// Named places for routes and review.
	#[cfg_attr(not(test), allow(dead_code))]
	places: Vec<(&'static str, Vec3)>,
	margins: Vec<(Vec2, f32, Vec<(Margin, Vec3)>)>,
	pending: Vec<fabric::Street>,
	streets: Vec<fabric::Street>,
	pending_fill: Vec<(Frame, f32, Vec2)>,
	/// Small paving pieces waiting to share a cell.
	paving: Vec<(Vec3, Vec<Waterworks>)>,
	/// Frontage blocks on the water: site index, cut and bank.
	#[cfg_attr(not(test), allow(dead_code))]
	waterfront: Vec<(usize, usize, usize)>,
}

const TIGHT: PadParams = PadParams { berm: 0., ease: 6., round: 0. };

impl Works {
	fn new(seed: u32) -> Self {
		Self {
			seed,
			counter: 0,
			sites: vec![],
			cells: vec![],
			forms: vec![],
			clearings: vec![],
			taken: vec![],
			solid: vec![],
			water: vec![],
			terraces: vec![],
			marks: vec![],
			ways: vec![],
			places: vec![],
			margins: vec![],
			pending: vec![],
			streets: vec![],
			pending_fill: vec![],
			paving: vec![],
			waterfront: vec![],
		}
	}

	fn next(&mut self) -> u32 {
		self.counter += 1;
		mix(self.seed, self.counter)
	}

	fn free(&self, s: Strip) -> bool {
		let r = bounds(reservation_strip()).inflate(-30.);
		let b = bounds(s);
		r.contains(b.min) && r.contains(b.max) && !self.taken.iter().any(|t| t.hits(s))
	}

	/// Height of the graded terrace at `p`, if one lies within `reach`.
	fn terrace(&self, p: Vec2, reach: f32) -> Option<f32> {
		self.terraces
			.iter()
			.map(|&(s, y)| (gap(s, p), y))
			.filter(|&(g, _)| g <= reach)
			.min_by(|a, b| a.0.total_cmp(&b.0))
			.map(|(_, y)| y)
	}

	fn mark(&mut self, role: Role, label: impl Into<String>, s: Strip, level: f32) {
		self.marks.push(Mark {
			role,
			label: label.into(),
			at: s.p,
			dir: s.dir,
			half: s.half,
			level,
		});
	}

	fn way(&mut self, kind: &'static str, path: Vec<Vec3>) {
		if path.len() >= 2 {
			self.ways.push(Way { path, kind });
		}
	}

	fn place(&mut self, name: &'static str, at: Vec3) {
		self.places.push((name, at));
	}

	fn pad(&mut self, s: Strip, y: f32, params: PadParams) {
		let axis = vec2(-s.dir.y, s.dir.x);
		self.forms.push(PadForm::Flatten {
			center: s.p,
			building_half_extents: s.half,
			yaw: axis.x.atan2(axis.y),
			height: y,
			params,
		});
	}

	fn clear(&mut self, s: Strip) {
		// Split long oblique strips so their boxes stay tight.
		let n = (s.half.x / 20.).ceil().max(1.) as usize;
		let step = 2. * s.half.x / n as f32;
		for i in 0..n {
			let p = s.p + s.dir * (-s.half.x + step * (i as f32 + 0.5));
			self.clearings
				.push(bounds(Strip { p, dir: s.dir, half: vec2(step * 0.5, s.half.y) }));
		}
	}

	fn develop(&mut self, kind: QuarterKind, f: Frame, y: f32, seed: u32, label: &str) -> usize {
		let s = f.strip(0., 0., kind.reservation());
		let mut pad = PadPlan { height: y, forms: vec![] };
		let grounded = !matches!(
			kind,
			QuarterKind::Housing(Housing::Canal(CanalBlock { form: CanalForm::BridgeShops, .. }))
		);
		if grounded {
			let sink =
				if matches!(kind, QuarterKind::Housing(Housing::Canal(_))) { 0.6 } else { 0. };
			let params =
				if sink > 0. { TIGHT } else { PadParams { berm: 0., ease: 10., round: 1. } };
			let reach = if sink > 0. { s.half + Vec2::splat(1.5) } else { s.half };
			pad.forms = PadPlan::building_skirt(f.o, reach, f.yaw(), y - sink, params).forms;
			self.taken.push(s);
			self.solid.push(s);
		}
		self.mark(Role::Development, label, s, y);
		self.sites.push((QuarterSite { kind, center: f.o, yaw: f.yaw(), pad, seed }, s));
		self.sites.len() - 1
	}

	fn block(&mut self, b: CanalBlock, f: Frame, y: f32, seed: u32) -> usize {
		let i = self.develop(
			QuarterKind::Housing(Housing::Canal(b)),
			f,
			y,
			seed,
			&format!("{:?}", b.form),
		);
		for r in b.routes(seed) {
			self.way("passage", r.into_iter().map(|p| f.world3(y, p)).collect());
		}
		i
	}

	/// Emit shared infrastructure authored in world coordinates.
	fn works(&mut self, w: Waterworks) {
		if let Waterworks::Apron { at, .. }
		| Waterworks::Steps { low: at, .. }
		| Waterworks::Road { a: at, .. } = &w
		{
			let at = *at;
			match self
				.paving
				.iter_mut()
				.find(|(c, v)| c.xz().distance(at.xz()) < 80. && v.len() < 32)
			{
				Some((_, v)) => v.push(w),
				None => self.paving.push((at, vec![w])),
			}
			return;
		}
		self.emit(w);
	}

	fn emit(&mut self, w: Waterworks) {
		let (c, y) = match &w {
			Waterworks::Pound(p) => (p.a.midpoint(p.b).xz(), p.a.y),
			Waterworks::Span(s) => (s.a.midpoint(s.b).xz(), s.a.y),
			Waterworks::Feeder(f) => {
				let (m, _, g) = f.at(f.length() * 0.5);
				(m.xz(), g)
			}
			Waterworks::Apron { at, .. } => (at.xz(), at.y),
			Waterworks::Race { path, .. } => (path[path.len() / 2].xz(), path[0].y),
			Waterworks::Road { a: low, .. } | Waterworks::Steps { low, .. } => (low.xz(), low.y),
			Waterworks::HeadRace { from, ground, .. } => (from.xz(), *ground),
			Waterworks::Group(all) => match all.first() {
				Some(Waterworks::Apron { at, .. }) => (at.xz(), at.y),
				Some(Waterworks::Race { path, .. }) => (path[0].xz(), path[0].y),
				Some(Waterworks::Span(s)) => (s.a.xz(), s.a.y),
				Some(Waterworks::Road { a: low, .. } | Waterworks::Steps { low, .. }) => {
					(low.xz(), low.y)
				}
				_ => return,
			},
		};
		let kind = match &w {
			Waterworks::Pound(_) => "quay",
			Waterworks::Span(_) => "bridge",
			Waterworks::Feeder(_) => "towpath",
			_ => "way",
		};
		for r in w.routes() {
			self.way(kind, r);
		}
		let seed = self.next();
		let local = shift(w, point(c, y));
		self.cells.push(DistrictSite(
			datum(c, y, seed),
			SettlementCell::Connectivity(Connectivity::Waterworks(Arc::new(local))),
		));
	}

	fn apron(&mut self, s: Strip, y: f32, label: &str) {
		let axis = vec2(-s.dir.y, s.dir.x);
		self.taken.push(s);
		self.solid.push(s);
		self.pad(grow(s, 1.5), y - 0.6, TIGHT);
		self.clear(s);
		self.mark(Role::Connectivity, label, s, y);
		// Long aprons are split so each piece streams with its neighbours.
		let n = (s.half.y / 30.).ceil().max(1.) as usize;
		let h = s.half.y / n as f32;
		for i in 0..n {
			let p = s.p + axis * (-s.half.y + h * (2 * i + 1) as f32);
			self.works(Waterworks::Apron {
				at: point(p, y),
				yaw: axis.x.atan2(axis.y),
				half: vec2(s.half.x, h),
			});
		}
	}

	fn road(&mut self, path: Vec<Vec3>, half: f32, label: &str) {
		if path.len() < 2 {
			return;
		}
		for [a, b] in path.array_windows() {
			if a.xz().distance(b.xz()) < 0.2 {
				continue;
			}
			let s = Strip::between(a.xz(), b.xz(), half);
			self.taken.push(s);
			self.clear(grow(s, 0.6));
			self.mark(Role::Connectivity, label, s, a.y);
		}
		let flat: Vec<_> = path.iter().map(|p| p.xz()).collect();
		let levels: Vec<_> = path.iter().map(|p| p.y - 0.3).collect();
		self.forms.extend(
			PadPlan::graded_polyline(
				&flat,
				&levels,
				half + 3.,
				PadParams { berm: 1., ease: 10., round: 0. },
			)
			.forms,
		);
		// Grading only raises. Cut the ground away beneath each leg.
		for [a, b] in path.array_windows() {
			let len = a.xz().distance(b.xz());
			if len < 1. {
				continue;
			}
			let n = ((b.y - a.y).abs() / 0.5).ceil().max(1.) as usize;
			for k in 0..n {
				let (p, q) =
					(a.lerp(*b, k as f32 / n as f32), a.lerp(*b, (k + 1) as f32 / n as f32));
				let s = Strip::between(p.xz(), q.xz(), half + 2.5);
				self.pad(s, p.y.min(q.y) - 0.5, PadParams { berm: 0., ease: 4., round: 0. });
			}
		}
		for [a, b] in path.array_windows() {
			let len = a.xz().distance(b.xz());
			if len < 0.2 {
				continue;
			}
			let n = (len / 60.).ceil() as usize;
			for k in 0..n {
				let at = |k: usize| a.lerp(*b, k as f32 / n as f32);
				self.works(Waterworks::Road { a: at(k), b: at(k + 1), half });
			}
		}
		self.way("street", path);
	}

	/// Queue a liminal plot; plots near each other share one cell.
	fn margin(&mut self, kind: MarginKind, f: Frame, y: f32, half: Vec2) {
		let s = f.strip(0., 0., half);
		let seed = self.next();
		if !matches!(kind, MarginKind::Reeds | MarginKind::Jetty | MarginKind::Mooring) {
			self.taken.push(s);
			self.pad(s, y - 0.6, TIGHT);
			self.clear(s);
		}
		self.mark(Role::Liminal, format!("{kind:?}"), s, y);
		let m = Margin { kind, at: Vec3::ZERO, yaw: f.yaw(), half, seed };
		let at = point(f.o, y);
		match self.margins.iter_mut().find(|(c, _, v)| c.distance(f.o) < 70. && v.len() < 12) {
			Some((_, _, v)) => v.push((m, at)),
			None => self.margins.push((f.o, y, vec![(m, at)])),
		}
	}

	fn flush(&mut self) {
		for (_, all) in std::mem::take(&mut self.paving) {
			self.emit(Waterworks::Group(all));
		}
		for (c, y, plots) in std::mem::take(&mut self.margins) {
			let o = point(c, y);
			let seed = self.next();
			let plots = plots
				.into_iter()
				.map(|(m, at)| MarketPlot::Margin(Margin { at: at - o, ..m }))
				.collect();
			self.cells.push(DistrictSite(datum(c, y, seed), SettlementCell::Liminal(plots)));
		}
	}
}

/// Distance from `p` to the edge of `s`, zero inside.
fn gap(s: Strip, p: Vec2) -> f32 {
	let d = p - s.p;
	(vec2(d.dot(s.dir), d.dot(s.dir.perp())).abs() - s.half)
		.max(Vec2::ZERO)
		.length()
}

fn reservation_strip() -> Strip {
	Strip { p: reservation_center(), dir: Vec2::X, half: Vec2::splat(HALF) }
}

fn shift(w: Waterworks, o: Vec3) -> Waterworks {
	match w {
		Waterworks::Pound(p) => Waterworks::Pound(Pound { a: p.a - o, b: p.b - o, ..p }),
		Waterworks::Span(s) => Waterworks::Span(Span { a: s.a - o, b: s.b - o, ..s }),
		Waterworks::Feeder(f) => Waterworks::Feeder(Feeder {
			path: f.path.iter().map(|p| *p - o).collect(),
			ground: f.ground.iter().map(|g| g - o.y).collect(),
			outlet: f.outlet - o.y,
			inlet: f.inlet - o.y,
			..f
		}),
		Waterworks::Group(all) => Waterworks::Group(all.into_iter().map(|w| shift(w, o)).collect()),
		Waterworks::Apron { at, yaw, half } => Waterworks::Apron { at: at - o, yaw, half },
		Waterworks::Race { path, half, lip } => {
			Waterworks::Race { path: path.into_iter().map(|p| p - o).collect(), half, lip }
		}
		Waterworks::Road { a, b, half } => Waterworks::Road { a: a - o, b: b - o, half },
		Waterworks::Steps { low, high, half } => {
			Waterworks::Steps { low: low - o, high: high - o, half }
		}
		Waterworks::HeadRace { from, to, ground, source } => Waterworks::HeadRace {
			from: from - o,
			to: to - o,
			ground: ground - o.y,
			source: source - o.y,
		},
	}
}

/// Everything the planner decided, before it becomes a settlement.
struct Survey {
	works: Works,
	#[cfg_attr(not(test), allow(dead_code))]
	plan: plan::Plan,
}

fn survey(seed: u32, ground: &mut impl SiteGround) -> Option<Survey> {
	let c = reservation_center();
	let mut land = Land::new(ground, Rect::from_center_half_size(c, Vec2::splat(HALF)));
	let river = River::trace(&mut land, c, 1300.)?;
	let mut plan = plan::Plan::new(seed, &river, &mut land)?;
	let mut works = Works::new(seed);
	core::build(&mut plan, &mut land, &mut works)?;
	fabric::build(&plan, &mut land, &mut works);
	fringe::build(&plan, &mut land, &mut works);
	works.flush();
	Some(Survey { works, plan })
}

pub(super) fn fit<G: RichmondGround>(
	seed: u32,
	ground: &mut impl SiteGround,
) -> Option<Settlement<G>> {
	let Survey { works, .. } = survey(seed, ground)?;
	let mut members: Vec<RichmondDevelopment<G>> = works
		.sites
		.into_iter()
		.enumerate()
		.map(|(i, (site, s))| {
			let b = bounds(s).inflate(6.);
			let cell = if i == 0 {
				reservation()
			} else {
				Aabb3d::new(point(b.center(), 0.), point(b.half_size(), 1.))
			};
			let pads = if site.pad.forms.is_empty() {
				vec![]
			} else {
				vec![DevelopmentPad::from(&site.pad)]
			};
			RichmondDevelopment::Quarter { cell, pads, plan: Box::new(site) }
		})
		.collect();
	if members.is_empty() {
		return None;
	}
	let anchor = members.remove(0);
	let height = anchor.pads().first().map_or(0., |p| p.height);
	let mut result = Settlement::single(anchor);
	result.city = Some(Box::new(City {
		markets: members,
		streets: works.cells,
		support: PadComplex::from(&PadPlan { height, forms: works.forms }),
		clearings: works.clearings,
	}));
	Some(result)
}
