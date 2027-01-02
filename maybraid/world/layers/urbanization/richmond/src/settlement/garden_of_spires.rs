//! Garden of Spires, an opt-in temple city on the reserved Discovery shelf.
//! Level wards hold tightly packed developments. Graded roads join the
//! wards, an aqueduct feeds their gardens and orchards thin into country.
use super::*;
use crate::built::{Connectivity, DistrictSite, SettlementCell};
use procedural_common::SeededHash;
use std::f32::consts::{PI, TAU};
use urbanization_developments::quarters::{
	CloisterForm, CloisterSite, GarthContract, GarthPlot, GarthPlotKind, GarthWorks, Gate,
	GateRole, Housing, MarketPlot, Precinct, PrecinctUse, QuarterSite, SpireForm, SpirePlot,
	SpireRank, SpireSite, StreetStyle, Strip, WorksEnd,
};
use urbanization_developments::PadForm;

mod fabric;
mod plan;
#[cfg(test)]
mod tests;
mod ward;
mod water;

use plan::{Layout, Plan};

/// What `MAYBRAID_GARDEN_OF_SPIRES` asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GardenStudy {
	/// The whole city for a layout seed.
	City(u32),
	/// One development alone on the same shelf.
	Spire(u32),
	Cloister(u32),
}

impl std::str::FromStr for GardenStudy {
	type Err = std::num::ParseIntError;
	fn from_str(s: &str) -> Result<Self, Self::Err> {
		match s.split_once(':') {
			Some(("spire", n)) => n.parse().map(Self::Spire),
			Some(("cloister", n)) => n.parse().map(Self::Cloister),
			_ => s.parse().map(Self::City),
		}
	}
}

pub(crate) fn center() -> Vec2 {
	Vec2::new(-9720., 18680.)
}

/// Four Crossmarkets of land. Shares the shelf surveyed for Three Markets.
pub(crate) fn reservation() -> Aabb3d {
	let c = center();
	Aabb3d::new(vec3(c.x, 0., c.y), vec3(980., 1., 980.))
}

const TIGHT: PadParams = PadParams { berm: 0., ease: 6., round: 0.5 };

fn point(at: Vec2, y: f32) -> Vec3 {
	vec3(at.x, y, at.y)
}
fn turn(yaw: f32, p: Vec2) -> Vec2 {
	let (s, c) = yaw.sin_cos();
	Vec2::new(c * p.x + s * p.y, -s * p.x + c * p.y)
}
fn yaw_to(d: Vec2) -> f32 {
	d.x.atan2(d.y)
}
fn rect(p: Vec2, yaw: f32, half: Vec2) -> Strip {
	Strip { p, dir: turn(yaw, Vec2::X), half }
}
fn grow(s: Strip, by: f32) -> Strip {
	Strip { half: s.half + Vec2::splat(by), ..s }
}
fn corners(s: Strip) -> [Vec2; 4] {
	let (a, b) = (s.dir * s.half.x, s.dir.perp() * s.half.y);
	[s.p + a + b, s.p + a - b, s.p - a - b, s.p - a + b]
}
fn bounds(s: Strip) -> Rect {
	let c = corners(s);
	c.iter().fold(Rect::from_corners(c[0], c[0]), |r, &p| r.union_point(p))
}

/// A placed development with its contract in world space.
#[derive(Clone, Debug)]
pub(crate) struct Lot {
	pub kind: QuarterKind,
	pub seed: u32,
	pub at: Vec2,
	pub yaw: f32,
	pub y: f32,
	pub contract: Option<GarthContract>,
}

impl Lot {
	fn new(kind: QuarterKind, seed: u32, at: Vec2, yaw: f32, y: f32) -> Self {
		Self { kind, seed, at, yaw, y, contract: kind.garth_contract(seed) }
	}
	fn world(&self, p: Vec3) -> Vec3 {
		point(self.at + turn(self.yaw, p.xz()), self.y + p.y)
	}
	fn dir(&self, d: Vec2) -> Vec2 {
		turn(self.yaw, d)
	}
	fn strip(&self) -> Strip {
		rect(self.at, self.yaw, self.kind.reservation())
	}
	fn gate(&self, role: GateRole) -> Option<(Vec3, Vec2)> {
		let g: Gate = self.contract.as_ref()?.find(role)?;
		Some((self.world(g.at), self.dir(g.out)))
	}
	fn route(&self, name: &str) -> Vec<Vec3> {
		self.contract
			.as_ref()
			.and_then(|c| c.path(name))
			.map(|r| r.iter().map(|&p| self.world(p)).collect())
			.unwrap_or_default()
	}
}

/// Local +Z of a lot's public front.
fn front_of(kind: QuarterKind) -> f32 {
	match kind {
		QuarterKind::Housing(_) => -1.,
		_ => 1.,
	}
}

#[derive(Clone, Debug)]
struct Road {
	path: Vec<Vec3>,
	half: f32,
	style: StreetStyle,
	/// Inside a level ward.
	level: bool,
}

impl Road {
	fn length(&self) -> f32 {
		self.path.windows(2).map(|w| w[0].xz().distance(w[1].xz())).sum()
	}
	fn sample(&self, along: f32) -> (Vec3, Vec2) {
		let mut left = along;
		for (i, w) in self.path.windows(2).enumerate() {
			let d = w[1].xz() - w[0].xz();
			let len = d.length();
			if left <= len || i + 2 == self.path.len() {
				return (
					w[0].lerp(w[1], (left / len.max(1e-3)).clamp(0., 1.)),
					d.normalize_or_zero(),
				);
			}
			left -= len;
		}
		(self.path[0], Vec2::X)
	}
	fn strips(&self, extra: f32) -> impl Iterator<Item = Strip> + '_ {
		self.path
			.windows(2)
			.filter(|w| w[0].xz().distance(w[1].xz()) > 0.05)
			.map(move |w| Strip::between(w[0].xz(), w[1].xz(), self.half + extra))
	}
}

/// A named place kept for maps and replays.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct Mark {
	pub name: &'static str,
	pub at: Vec3,
}

struct City<'g, G> {
	ground: &'g mut G,
	plan: Plan,
	hash: SeededHash,
	salt: u32,
	lots: Vec<Lot>,
	roads: Vec<Road>,
	taken: Vec<Strip>,
	cells: Vec<DistrictSite>,
	forms: Vec<PadForm>,
	clearings: Vec<Rect>,
	wards: Vec<ward::Ward>,
	aqueducts: Vec<Vec<Vec3>>,
	marks: Vec<Mark>,
	walks: Vec<(&'static str, Vec<Vec3>)>,
	plots: Vec<(GarthPlotKind, Vec3, f32, Vec2)>,
}

/// The finished plan, before it becomes a [`Settlement`].
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct Fitted {
	pub lots: Vec<Lot>,
	pub cells: Vec<DistrictSite>,
	pub forms: Vec<PadForm>,
	pub clearings: Vec<Rect>,
	pub roads: Vec<(Vec<Vec3>, f32, StreetStyle)>,
	pub aqueducts: Vec<Vec<Vec3>>,
	pub marks: Vec<Mark>,
	pub walks: Vec<(&'static str, Vec<Vec3>)>,
	pub plots: Vec<(GarthPlotKind, Vec3, f32, Vec2)>,
	pub layout: Layout,
}

impl<G: SiteGround> City<'_, G> {
	fn next(&mut self) -> u32 {
		self.salt = self.salt.wrapping_add(0x9E37_79B9);
		self.salt ^ (self.salt >> 15)
	}
	fn height(&mut self, p: Vec2) -> Option<f32> {
		self.ground.height_at(p.x, p.y).filter(|y| y.is_finite())
	}
	fn wet(&mut self, s: Strip) -> bool {
		let yaw = yaw_to(s.dir.perp());
		self.ground
			.hydro_overlaps(&PadPlan::building_skirt(s.p, s.half, yaw, 0., TIGHT))
	}
	fn inside(&self, s: Strip) -> bool {
		corners(s).iter().all(|c| (*c - center()).abs().max_element() < 960.)
	}
	fn free(&self, s: Strip) -> bool {
		self.inside(s) && !self.taken.iter().any(|t| t.hits(s))
	}
	/// Lowest and highest ground under a footprint.
	fn relief(&mut self, s: Strip) -> Option<(f32, f32, f32)> {
		let (mut lo, mut hi, mut sum) = (f32::INFINITY, f32::NEG_INFINITY, 0.);
		for i in -2..=2 {
			for j in -2..=2 {
				let p = s.p
					+ s.dir * s.half.x * i as f32 / 2.
					+ s.dir.perp() * s.half.y * j as f32 / 2.;
				let y = self.height(p)?;
				lo = lo.min(y);
				hi = hi.max(y);
				sum += y;
			}
		}
		Some((lo, hi, sum / 25.))
	}
	fn frame(&mut self, at: Vec2, y: f32) -> QuarterSite {
		QuarterSite {
			// The frame only selects planting and the material path.
			kind: QuarterKind::Garth(Precinct::new(PrecinctUse::GardenHomes, 0)),
			center: at,
			yaw: 0.,
			pad: PadPlan { height: y, forms: vec![] },
			seed: self.next(),
		}
	}
	fn connect(&mut self, at: Vec3, works: impl FnOnce(Vec3) -> GarthWorks) {
		let site = self.frame(at.xz(), at.y);
		self.cells
			.push(DistrictSite(site, SettlementCell::Connectivity(Connectivity::Garth(works(at)))));
	}
	fn liminal(&mut self, plots: Vec<(GarthPlotKind, Vec3, f32, Vec2)>) {
		let Some(&(_, first, ..)) = plots.first() else { return };
		let mid = plots.iter().map(|p| p.1).sum::<Vec3>() / plots.len() as f32;
		let origin = mid.with_y(plots.iter().map(|p| p.1.y).fold(first.y, f32::min));
		let site = self.frame(origin.xz(), origin.y);
		let mut out = Vec::new();
		for (kind, at, yaw, half) in plots {
			self.plots.push((kind, at, yaw, half));
			if !matches!(kind, GarthPlotKind::Grove | GarthPlotKind::Orchard | GarthPlotKind::Copse)
			{
				self.clearings.push(bounds(rect(at.xz(), yaw, half)));
			}
			let seed = self.next();
			out.push(MarketPlot::Garth(GarthPlot { kind, at: at - origin, yaw, half, seed }));
		}
		self.cells.push(DistrictSite(site, SettlementCell::Liminal(out)));
	}
	fn road(&mut self, road: Road) -> usize {
		let strips: Vec<_> = road.strips(0.).collect();
		self.taken.extend(strips);
		self.roads.push(road);
		self.roads.len() - 1
	}
	fn place(&mut self, lot: Lot) -> usize {
		self.taken.push(lot.strip());
		self.lots.push(lot);
		self.lots.len() - 1
	}
	fn mark(&mut self, name: &'static str, at: Vec3) {
		self.marks.push(Mark { name, at });
	}
}

fn local(path: &[Vec3], o: Vec3) -> Arc<[Vec3]> {
	path.iter().map(|&p| p - o).collect()
}

pub(crate) fn compose(seed: u32, ground: &mut impl SiteGround) -> Option<Fitted> {
	let plan = Plan::new(seed, ground)?;
	let mut city = City {
		ground,
		plan,
		hash: SeededHash::new(seed ^ 0x5bd1_e995),
		salt: seed.wrapping_mul(2_654_435_761).wrapping_add(1794),
		lots: vec![],
		roads: vec![],
		taken: vec![],
		cells: vec![],
		forms: vec![],
		clearings: vec![],
		wards: vec![],
		aqueducts: vec![],
		marks: vec![],
		walks: vec![],
		plots: vec![],
	};
	city.raise_wards()?;
	city.feed_wards();
	city.link_wards();
	city.fill_wards();
	city.line_roads();
	city.backfill();
	city.infill();
	city.fringe();
	city.signature();
	city.bed_roads();
	for road in std::mem::take(&mut city.roads) {
		let low = road.path.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
		let o = road.path[road.path.len() / 2].with_y(low);
		let (half_width, style) = (road.half, road.style);
		city.connect(o, |o| GarthWorks::Street { path: local(&road.path, o), half_width, style });
		city.roads.push(road);
	}
	Some(Fitted {
		roads: city.roads.into_iter().map(|r| (r.path, r.half, r.style)).collect(),
		lots: city.lots,
		cells: city.cells,
		forms: city.forms,
		clearings: city.clearings,
		aqueducts: city.aqueducts,
		marks: city.marks,
		walks: city.walks,
		plots: city.plots,
		layout: city.plan.layout,
	})
}

fn development<G>(lot: &Lot, cell: Option<Aabb3d>) -> RichmondDevelopment<G> {
	let pad = lot_pad(lot);
	let b = bounds(lot.strip()).half_size() + Vec2::splat(5.);
	RichmondDevelopment::Quarter {
		cell: cell.unwrap_or_else(|| Aabb3d::new(point(lot.at, 0.), point(b, 1.))),
		pads: vec![DevelopmentPad::from(&pad)],
		plan: Box::new(QuarterSite {
			kind: lot.kind,
			center: lot.at,
			yaw: lot.yaw,
			pad,
			seed: lot.seed,
		}),
	}
}

fn lot_pad(lot: &Lot) -> PadPlan {
	let half = lot.kind.reservation();
	let mut pad = PadPlan::building_skirt(lot.at, half, lot.yaw, lot.y, TIGHT);
	if let QuarterKind::HangingCloisters(site) = lot.kind {
		if site.rear_rise() > 0. {
			let r = CloisterSite::REAR;
			let front = lot.world(vec3(0., 0., r / 2.)).xz();
			let rear = lot.world(vec3(0., 0., -half.y + r / 2.)).xz();
			pad = PadPlan::building_skirt(
				front,
				Vec2::new(half.x, half.y - r / 2.),
				lot.yaw,
				lot.y,
				TIGHT,
			);
			pad.forms.extend(
				PadPlan::building_skirt(
					rear,
					Vec2::new(half.x, r / 2.),
					lot.yaw,
					lot.y + site.rear_rise(),
					TIGHT,
				)
				.forms,
			);
		}
	}
	pad
}

/// One development alone, with a short approach street.
fn isolate(kind: QuarterKind, seed: u32, ground: &mut impl SiteGround) -> Option<Fitted> {
	let at = center();
	let half = kind.reservation();
	let mut hi = f32::NEG_INFINITY;
	for c in corners(rect(at, 0., half)).into_iter().chain([at]) {
		hi = hi.max(ground.height_at(c.x, c.y)?);
	}
	let y = hi + 0.5;
	let kind = match kind {
		QuarterKind::HangingCloisters(s) => QuarterKind::HangingCloisters(s.fitted(2.4)),
		k => k,
	};
	let lot = Lot::new(kind, seed, at, 0., y);
	let mut cells = vec![];
	let forms =
		PadPlan::building_skirt(at + Vec2::Y * (half.y + 8.), Vec2::new(half.x, 8.), 0., y, TIGHT)
			.forms;
	let o = point(at + Vec2::Y * (half.y + 6.), y);
	let path: Vec<Vec3> = vec![o - Vec3::X * half.x, o + Vec3::X * half.x];
	cells.push(DistrictSite(
		QuarterSite {
			kind: QuarterKind::Garth(Precinct::new(PrecinctUse::GardenHomes, 0)),
			center: o.xz(),
			yaw: 0.,
			pad: PadPlan { height: y, forms: vec![] },
			seed,
		},
		SettlementCell::Connectivity(Connectivity::Garth(GarthWorks::Street {
			path: local(&path, o),
			half_width: 6.,
			style: StreetStyle::Street,
		})),
	));
	let walks = lot
		.contract
		.iter()
		.flat_map(|c| c.routes.iter().map(|r| (r.name, lot.route(r.name))))
		.collect();
	Some(Fitted {
		lots: vec![lot],
		cells,
		forms,
		clearings: vec![Rect::from_center_size(at, half * 2. + Vec2::splat(40.))],
		roads: vec![(path, 6., StreetStyle::Street)],
		aqueducts: vec![],
		marks: vec![],
		walks,
		plots: vec![],
		layout: Layout::Crown,
	})
}

pub(crate) fn study(study: GardenStudy, ground: &mut impl SiteGround) -> Option<Fitted> {
	match study {
		GardenStudy::City(seed) => compose(seed, ground),
		GardenStudy::Spire(seed) => isolate(
			QuarterKind::SpireCourt(SpireSite { rank: SpireRank::Principal, ..Default::default() }),
			seed,
			ground,
		),
		GardenStudy::Cloister(seed) => {
			isolate(QuarterKind::HangingCloisters(CloisterSite::default()), seed, ground)
		}
	}
}

pub(super) fn fit<G: RichmondGround>(
	which: GardenStudy,
	ground: &mut impl SiteGround,
) -> Option<Settlement<G>> {
	let fitted = study(which, ground)?;
	let mut members: Vec<_> = fitted
		.lots
		.iter()
		.enumerate()
		.map(|(i, lot)| development(lot, (i == 0).then(reservation)))
		.collect();
	if members.is_empty() {
		return None;
	}
	let anchor = members.remove(0);
	let height = fitted.lots[0].y;
	let mut result = Settlement::single(anchor);
	result.city = Some(Box::new(three_markets::City {
		markets: members,
		streets: fitted.cells,
		support: PadComplex::from(&PadPlan { height, forms: fitted.forms }),
		clearings: fitted.clearings,
	}));
	Some(result)
}
