//! Crown of the Ridge: an opt-in mountain city on one reserved Discovery
//! massif. The planner reads the landform, fixes the summit and the layered
//! crossing, hangs terraced districts from them and then lets ordinary
//! streets follow the contours out into the countryside.
use super::*;
use crate::built::{Connectivity, DistrictSite, SettlementCell};
use bevy::math::vec2;
use procedural_common::SeededHash;
use std::f32::consts::{PI, TAU};
use urbanization_developments::quarters::{
	segment_distance, CrownBlock, CrownForm, CrownInfill, CrownPlan, CrownSpan, CrownStyle,
	CrownWay, CrownWorks, Housing, InfillKind, MarketPlot, QuarterSite, Strip, WayKind,
	CROWN_STOREY,
};
use urbanization_developments::PadForm;

mod downtown;
mod land;
mod network;
mod outer;
#[cfg(test)]
mod tests;

use land::{Land, Landform};

/// Half side of the reservation: 3.84 km², four Crossmarkets.
const HALF: f32 = 980.;

fn center() -> Vec2 {
	vec2(10000., -6700.)
}

pub(crate) fn reservation() -> Aabb3d {
	let c = center();
	Aabb3d::new(vec3(c.x, 0., c.y), vec3(HALF, 1., HALF))
}

/// Tall silhouettes stay in view across the whole massif.
pub(crate) fn demand(site: &DistrictSite, eye: Vec3) -> Option<(f32, f32)> {
	let p = eye.xz();
	match &site.1 {
		SettlementCell::Connectivity(Connectivity::Crown(works)) => {
			let d = p - site.0.center;
			let local = vec2(d.dot(right_of(site.0.yaw)), d.dot(ahead_of(site.0.yaw)));
			let radius = if works.span.is_some() { 1300. } else { 800. };
			Some((works.distance(local), radius))
		}
		SettlementCell::Development => match site.0.kind {
			QuarterKind::Housing(Housing::Crown(b)) => {
				let radius = match b.form {
					CrownForm::Summit | CrownForm::TowerHill => 1500.,
					CrownForm::Orchard | CrownForm::EastRidge => 800.,
					_ => 1100.,
				};
				Some((p.distance(site.0.center), radius))
			}
			_ => None,
		},
		_ => None,
	}
}

fn height(ground: &mut impl SiteGround, at: Vec2) -> Option<f32> {
	ground.height_at(at.x, at.y).filter(|y| y.is_finite())
}

fn is_wet(ground: &mut impl SiteGround, at: Vec2, half: f32) -> bool {
	let params = PadParams { berm: 0., ease: 0., round: 0. };
	ground.hydro_overlaps(&PadPlan::building_skirt(at, Vec2::splat(half), 0., 0., params))
}

fn p3(at: Vec2, y: f32) -> Vec3 {
	vec3(at.x, y, at.y)
}

/// Yaw that turns local +Z onto `dir`.
fn yaw_of(dir: Vec2) -> f32 {
	dir.x.atan2(dir.y)
}

/// World direction of local +X for a given yaw.
fn right_of(yaw: f32) -> Vec2 {
	vec2(yaw.cos(), -yaw.sin())
}
fn ahead_of(yaw: f32) -> Vec2 {
	vec2(yaw.sin(), yaw.cos())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Variant {
	/// One dominant summit over a dense downtown.
	Dominant,
	/// Two comparable crowns with the town shared between them.
	Twin,
	/// A long inhabited crest.
	Crest,
}

impl Variant {
	fn of(seed: u32) -> Self {
		[Self::Dominant, Self::Twin, Self::Crest][(seed % 3) as usize]
	}
	fn name(self) -> &'static str {
		match self {
			Self::Dominant => "Dominant summit",
			Self::Twin => "Twin peaks",
			Self::Crest => "Long ridge",
		}
	}
}

/// A placed development.
#[derive(Clone, Debug)]
struct Lot {
	block: CrownBlock,
	seed: u32,
	at: Vec2,
	y: f32,
	yaw: f32,
	district: &'static str,
}

impl Lot {
	fn world(&self, l: Vec3) -> Vec3 {
		p3(self.at + right_of(self.yaw) * l.x + ahead_of(self.yaw) * l.z, self.y + l.y)
	}
	fn strip(&self) -> Strip {
		Strip { p: self.at, dir: right_of(self.yaw), half: self.block.half() }
	}
	fn front(&self) -> Vec3 {
		self.world(self.block.front(self.seed))
	}
	fn rear(&self) -> Vec3 {
		self.world(self.block.rear(self.seed))
	}
	fn plan(&self) -> CrownPlan {
		self.block.plan(self.seed)
	}
	fn route(&self, i: usize) -> Vec<Vec3> {
		self.plan().routes[i].points.iter().map(|&p| self.world(p)).collect()
	}
}

/// A way in world coordinates.
#[derive(Clone, Debug)]
struct Way {
	name: &'static str,
	way: CrownWay,
}

#[derive(Clone, Debug)]
struct Crossing {
	at: Vec2,
	yaw: f32,
	base: f32,
	span: CrownSpan,
	channel: Vec<(Vec3, f32)>,
}

impl Crossing {
	fn world(&self, l: Vec3) -> Vec3 {
		p3(self.at + right_of(self.yaw) * l.x + ahead_of(self.yaw) * l.z, self.base + l.y)
	}
	fn local(&self, w: Vec3) -> Vec3 {
		let d = w.xz() - self.at;
		vec3(d.dot(right_of(self.yaw)), w.y - self.base, d.dot(ahead_of(self.yaw)))
	}
}

#[derive(Clone, Debug)]
struct Piece {
	piece: CrownInfill,
}

struct City<'g, G: SiteGround> {
	seed: u32,
	h: SeededHash,
	variant: Variant,
	style: CrownStyle,
	land: Land,
	form: Landform,
	ground: &'g mut G,
	lots: Vec<Lot>,
	ladders: Vec<downtown::Ladder>,
	ways: Vec<Way>,
	crossing: Option<Crossing>,
	pieces: Vec<Piece>,
	taken: Vec<Strip>,
	/// Ground kept open: the ravine and sightlines.
	open: Vec<Strip>,
	centers: Vec<(&'static str, Vec2, f32)>,
	/// Signature walk in world space.
	walk: Vec<(&'static str, Vec<Vec3>)>,
	salt: u32,
}

impl<G: SiteGround> City<'_, G> {
	fn next(&mut self) -> u32 {
		self.salt = self.salt.wrapping_add(1);
		self.seed
			.wrapping_mul(0x9E37_79B9)
			.wrapping_add(self.salt.wrapping_mul(0x85EB_CA6B))
	}
	fn g(&mut self, p: Vec2) -> f32 {
		let c = center();
		let p = p.clamp(c - HALF + 1., c + HALF - 1.);
		height(self.ground, p).unwrap_or_else(|| self.land.h(p))
	}
	fn inside(&self, p: Vec2, margin: f32) -> bool {
		(p - center()).abs().max_element() < HALF - margin
	}
	fn free(&self, s: Strip) -> bool {
		let reach = s.half.length();
		self.inside(s.p, 40. + reach * 0.7)
			&& !self.taken.iter().any(|t| t.hits(s))
			&& !self.open.iter().any(|t| t.hits(s))
	}
	fn dry(&self, s: Strip) -> bool {
		let n = s.dir.perp();
		[(-1., -1.), (1., -1.), (1., 1.), (-1., 1.), (0., 0.)]
			.iter()
			.all(|&(a, b)| !self.land.is_wet(s.p + s.dir * s.half.x * a + n * s.half.y * b))
	}
	fn place(&mut self, lot: Lot) -> usize {
		self.taken.push(lot.strip());
		self.lots.push(lot);
		self.lots.len() - 1
	}
	/// Record a way, sampling the ground beneath it.
	fn way(
		&mut self,
		name: &'static str,
		kind: WayKind,
		path: Vec<Vec3>,
		half_width: f32,
	) -> usize {
		let path = resample(&path, if kind == WayKind::Gallery { 24. } else { 8. });
		let ground: Vec<f32> = path.iter().map(|p| self.g(p.xz())).collect();
		for [a, b] in path.array_windows() {
			if a.xz().distance(b.xz()) > 0.1 {
				self.taken.push(Strip::between(a.xz(), b.xz(), half_width));
			}
		}
		if kind == WayKind::Square {
			self.taken
				.push(Strip { p: path[0].xz(), dir: Vec2::X, half: Vec2::splat(half_width) });
		}
		self.ways.push(Way {
			name,
			way: CrownWay { kind, path, ground, half_width, rails: [false, false] },
		});
		self.ways.len() - 1
	}
}

impl<G: SiteGround> City<'_, G> {
	/// Summarise the plan for anyone replaying a seed.
	fn report(&self) {
		eprintln!(
			"CROWN seed={} variant={} style={:?} relief={:.0} lots={} ways={} infill={}",
			self.seed,
			self.variant.name(),
			self.style,
			self.form.relief,
			self.lots.len(),
			self.ways.len(),
			self.pieces.len()
		);
		for lot in self.lots.iter().filter(|l| l.block.rank >= 2 || l.district == "Tower group") {
			eprintln!(
				"CROWN lot {} / {} x={:.1} y={:.1} z={:.1}",
				lot.district,
				lot.block.form.name(),
				lot.at.x,
				lot.y,
				lot.at.y
			);
		}
		for (name, path) in &self.walk {
			if let Some(p) = path.first() {
				eprintln!("CROWN walk {name} x={:.1} y={:.1} z={:.1}", p.x, p.y, p.z);
			}
		}
	}
}

fn resample(path: &[Vec3], step: f32) -> Vec<Vec3> {
	let mut out = Vec::new();
	let Some(&first) = path.first() else { return out };
	out.push(first);
	for [a, b] in path.array_windows().copied() {
		let len = a.xz().distance(b.xz());
		if len < 0.05 {
			continue;
		}
		let n = (len / step).ceil().max(1.) as usize;
		for i in 1..=n {
			out.push(a.lerp(b, i as f32 / n as f32));
		}
	}
	out
}

fn plan<G: SiteGround>(seed: u32, ground: &mut G) -> Option<City<'_, G>> {
	let land = Land::sample(center(), ground)?;
	let h = SeededHash::new(seed ^ 0xC0_0F);
	let variant = Variant::of(seed);
	let form = land.read(h)?;
	let style = match variant {
		Variant::Dominant => CrownStyle::Ceremonial,
		Variant::Twin => CrownStyle::Loom,
		Variant::Crest => CrownStyle::Palm,
	};
	let mut city = City {
		seed,
		h,
		variant,
		style,
		land,
		form,
		ground,
		lots: vec![],
		ladders: vec![],
		ways: vec![],
		crossing: None,
		pieces: vec![],
		taken: vec![],
		open: vec![],
		centers: vec![],
		walk: vec![],
		salt: 0,
	};
	city.core()?;
	city.outer();
	city.infill();
	city.clear_channel();
	Some(city)
}

const CUT: PadParams = PadParams { berm: 0., ease: 4., round: 0. };

impl Lot {
	/// Cut the ground below each band of terraces. Bands run across the
	/// slope and take the lowest walking surface they carry.
	fn pads(&self) -> PadPlan {
		let plan = self.plan();
		let half = self.block.half();
		let mut forms = Vec::new();
		let bands = if self.block.rise() < 0.5 { 1 } else { 4 };
		let depth = 2. * half.y / bands as f32;
		// The terrain mesh is coarse, so look a little past each band.
		let reach = 5.;
		for i in 0..bands {
			let z0 = -half.y + depth * i as f32;
			let z1 = z0 + depth;
			let mut low = f32::INFINITY;
			for t in &plan.terraces {
				if t.max.y > z0 - reach && t.min.y < z1 + reach {
					low = low.min(t.y);
				}
			}
			for r in &plan.routes {
				for [a, b] in r.points.array_windows() {
					for k in 0..=8 {
						let p = a.lerp(*b, k as f32 / 8.);
						if p.z > z0 - reach && p.z < z1 + reach {
							low = low.min(p.y);
						}
					}
				}
			}
			if !low.is_finite() {
				low = 0.;
			}
			// Reach past the outer edges but never into the next band.
			let e0 = if i == 0 { z0 - 3. } else { z0 };
			let e1 = if i + 1 == bands { z1 + 3. } else { z1 };
			let c = self.world(vec3(0., 0., (e0 + e1) * 0.5)).xz();
			forms.push(PadForm::Flatten {
				center: c,
				building_half_extents: vec2(half.x + 1., (e1 - e0) * 0.5),
				yaw: self.yaw,
				height: self.y + low - 0.8,
				params: CUT,
			});
		}
		PadPlan { height: self.y, forms }
	}
}

fn tile(p: Vec2) -> (i32, i32) {
	((p.x / 140.).floor() as i32, (p.y / 140.).floor() as i32)
}

/// Cut the ground from under a way. Level runs share one pad.
fn way_pads(way: &CrownWay, forms: &mut Vec<PadForm>) {
	let w = way.half_width;
	match way.kind {
		WayKind::Gallery => return,
		WayKind::Square => {
			let p = way.path[0];
			forms.push(PadForm::Flatten {
				center: p.xz(),
				building_half_extents: Vec2::splat(w),
				yaw: 0.,
				height: p.y - 0.8,
				params: CUT,
			});
			return;
		}
		_ => {}
	}
	let path = &way.path;
	let mut i = 0;
	while i + 1 < path.len() {
		let p = path[i];
		let dir = (path[i + 1].xz() - p.xz()).normalize_or_zero();
		let mut j = i + 1;
		while j + 1 < path.len()
			&& (path[j].y - p.y).abs() < 0.01
			&& (path[j + 1].y - p.y).abs() < 0.01
			&& (path[j + 1].xz() - path[j].xz()).normalize_or_zero().dot(dir) > 0.999
		{
			j += 1;
		}
		let q = path[j];
		let d = q.xz() - p.xz();
		forms.push(PadForm::Flatten {
			center: p.xz().midpoint(q.xz()),
			building_half_extents: vec2(w + 2., d.length() * 0.5 + 0.5),
			yaw: yaw_of(d),
			height: p.y.min(q.y) - 0.8,
			params: CUT,
		});
		i = j;
	}
}

pub(super) fn fit<G: RichmondGround>(
	seed: u32,
	ground: &mut impl SiteGround,
) -> Option<Settlement<G>> {
	let city = plan(seed, ground)?;
	if std::env::var_os("MAYBRAID_DISTRICT_LOG").is_some() {
		city.report();
	}
	let mut forms: Vec<PadForm> = Vec::new();
	let mut clearings = Vec::new();
	let mut cells = Vec::new();
	let frame = |at: Vec2, y: f32, yaw: f32, seed: u32| QuarterSite {
		center: at,
		yaw,
		seed,
		kind: QuarterKind::Bourse,
		pad: PadPlan { height: y, forms: vec![] },
	};

	let mut members = Vec::new();
	for (i, lot) in city.lots.iter().enumerate() {
		let pad = lot.pads();
		let s = lot.strip();
		let ext = s.dir.abs() * s.half.x + s.dir.perp().abs() * s.half.y + 6.;
		let cell = if i == 0 { reservation() } else { Aabb3d::new(p3(lot.at, 0.), p3(ext, 1.)) };
		members.push(RichmondDevelopment::Quarter {
			cell,
			pads: vec![DevelopmentPad::from(&pad)],
			plan: Box::new(QuarterSite {
				kind: QuarterKind::Housing(Housing::Crown(lot.block)),
				seed: lot.seed,
				center: lot.at,
				yaw: lot.yaw,
				pad,
			}),
		});
	}

	// Ways, split into reaches and grouped by neighbourhood tile.
	let mut key = seed.wrapping_add(0x5100_0000);
	let mut tiles: std::collections::BTreeMap<(i32, i32), Vec<CrownWay>> = Default::default();
	for w in &city.ways {
		let way = &w.way;
		way_pads(way, &mut forms);
		let n = way.path.len();
		let mut start = 0;
		loop {
			let end = (start + 12).min(n - 1);
			let path = &way.path[start..=end];
			let ground = &way.ground[start..=end];
			if way.kind == WayKind::Square {
				clearings
					.push(Rect::from_center_half_size(path[0].xz(), Vec2::splat(way.half_width)));
			}
			for [p, q] in path.array_windows() {
				clearings.push(Rect::from_corners(p.xz(), q.xz()).inflate(way.half_width + 1.));
			}
			let mid = path[path.len() / 2].xz();
			tiles.entry(tile(mid)).or_default().push(CrownWay {
				path: path.to_vec(),
				ground: ground.to_vec(),
				..way.clone()
			});
			if end == n - 1 {
				break;
			}
			start = end;
		}
	}
	for group in tiles.into_values() {
		let pts: Vec<Vec3> = group.iter().flat_map(|w| w.path.iter().copied()).collect();
		let mid = pts.iter().map(|p| p.xz()).sum::<Vec2>() / pts.len() as f32;
		let base = pts.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
		let o = p3(mid, base);
		let ways = group
			.into_iter()
			.map(|w| CrownWay {
				path: w.path.iter().map(|p| *p - o).collect(),
				ground: w.ground.iter().map(|g| g - base).collect(),
				..w
			})
			.collect();
		key = key.wrapping_add(7919);
		cells.push(DistrictSite(
			frame(mid, base, 0., key),
			SettlementCell::Connectivity(Connectivity::Crown(
				CrownWorks { ways, ..Default::default() }.shared(),
			)),
		));
	}
	let crossing = city.crossing.clone();
	if let Some(c) = &crossing {
		let l = c.span.half_length;
		let mut x = -l;
		while x < l {
			let a = c.world(vec3(x, 0., 0.)).xz();
			clearings.push(Rect::from_center_half_size(a, Vec2::splat(20.)));
			x += 10.;
		}
		// Cut the ground from under the public stair. Where the stair rides
		// clear on its piers the hillside is left alone.
		for [a, b] in c.span.stair()[..8].array_windows().copied() {
			let n = (a.distance(b) / 4.).ceil().max(1.) as usize;
			for i in 0..n {
				let (p, q) = (
					c.world(a.lerp(b, i as f32 / n as f32)),
					c.world(a.lerp(b, (i + 1) as f32 / n as f32)),
				);
				let mid = p.xz().midpoint(q.xz());
				let along = (q.xz() - p.xz()).normalize_or(Vec2::X);
				let floor = p.y.min(q.y) - 0.8;
				let intrudes = [(-3.5, -3.), (3.5, -3.), (-3.5, 3.), (3.5, 3.), (0., 0.)]
					.iter()
					.filter_map(|&(s, t)| height(city.ground, mid + along.perp() * s + along * t))
					.any(|g| g > floor);
				if !intrudes {
					continue;
				}
				forms.push(PadForm::Flatten {
					center: mid,
					building_half_extents: vec2(3.5, p.xz().distance(q.xz()) * 0.5 + 2.),
					yaw: yaw_of(q.xz() - p.xz()),
					height: floor,
					params: CUT,
				});
			}
		}
		cells.push(DistrictSite(
			frame(c.at, c.base, c.yaw, seed ^ 0xA0DE),
			SettlementCell::Connectivity(Connectivity::Crown(
				CrownWorks { ways: vec![], span: Some(c.span.clone()), channel: c.channel.clone() }
					.shared(),
			)),
		));
	}

	// Group liminal pieces by neighbourhood tile.
	let mut groups: std::collections::BTreeMap<(i32, i32), Vec<CrownInfill>> = Default::default();
	for Piece { piece } in &city.pieces {
		groups.entry(tile(piece.at.xz())).or_default().push(*piece);
		if piece.kind != InfillKind::Tree {
			let r = piece.half.length();
			clearings.push(Rect::from_center_half_size(piece.at.xz(), Vec2::splat(r)));
			if !matches!(piece.kind, InfillKind::Retaining) {
				forms.push(PadForm::Flatten {
					center: piece.at.xz(),
					building_half_extents: piece.half,
					yaw: piece.yaw,
					height: piece.at.y - 0.5,
					params: CUT,
				});
			}
		}
	}
	for ((i, j), group) in groups {
		let mid = group.iter().map(|p| p.at.xz()).sum::<Vec2>() / group.len() as f32;
		let base = group.iter().map(|p| p.at.y).fold(f32::INFINITY, f32::min);
		let o = p3(mid, base);
		let plots = group
			.into_iter()
			.map(|p| MarketPlot::Crown(CrownInfill { at: p.at - o, ..p }))
			.collect();
		let key = seed ^ ((i as u32).wrapping_mul(73856093) ^ (j as u32).wrapping_mul(19349663));
		cells.push(DistrictSite(frame(mid, base, 0., key), SettlementCell::Liminal(plots)));
	}

	let anchor = members.remove(0);
	let datum = anchor.pads().first().map_or(0., |p| p.height);
	let mut result = Settlement::single(anchor);
	result.city = Some(Box::new(three_markets::City {
		markets: members,
		streets: cells,
		support: PadComplex::from(&PadPlan { height: datum, forms }),
		clearings,
	}));
	Some(result)
}
