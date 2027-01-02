//! River Hollow. Keep the graded landings of the hillside market. A shop
//! may have up to two occupied lofts, a service passage or a private
//! rear deck. The bridge variant pairs houses across a landing.
use super::*;
use crate::{OldCityMarket, SiteGround};
use bevy_math::{vec2, vec3 as v, Vec2, Vec3Swizzles};
pub(super) mod block;
#[cfg(test)]
mod checks;
pub(super) mod chime;
mod confluence;
mod house;
pub(super) mod lanes;
mod locks;
pub use locks::{
	CanalBlock, CanalForm, Feeder, Margin, MarginKind, Pound, Span, SpanKind, Waterworks,
};
mod lodge;
pub(super) mod medina;
pub(super) mod pebble;
pub use pebble::RiverHouse;
mod ridge;
mod rooms;
mod stairs;
pub(super) mod water;
pub use water::Waterfront;
const FLOOR: f32 = 2.88;
const INK: u32 = alloy(0x1f3039);
const JADE: u32 = glaze(0x226264);
const GOLD: u32 = brass(0xd4994d);
const DARK: u32 = wood(0x573327);
const WOOD: u32 = wood(0xab714c);
const LIME: u32 = Finish::Cast.tint(0xe6c99d);
const AMBER: u32 = glow(0xffbf74);
const SILK: u32 = Finish::Sailcloth.tint(0xe9b059);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HollowRoom(u8);
#[derive(Clone, Debug, PartialEq)]
pub struct HollowPlan {
	chime: Option<chime::Pattern>,
	seed: u32,
	homes: Box<[Home]>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Home {
	style: Option<houses::Style>,
	at: Vec3,
	yaw: f32,
	a: f32,
	b: f32,
	side: f32,
	court: f32,
	/// East Ridge puts the garden and its outlet on the residential floor.
	raised: bool,
	loft_count: Option<u8>,
	bridge: Option<HollowRoom>,
	alley: Option<Exit>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Exit {
	Court(HollowRoom),
	Street(Vec3),
}
impl Home {
	fn lofts(self, hash: SeededHash) -> (u8, f32) {
		let (n, rise) = self.style.map_or((1, FLOOR), |style| style.lofts(hash));
		// Each inhabited flight has sixteen steps. A tall single-storey
		// ridge roof can exceed their rise budget when repeated vertically.
		if let Some(count) = self.loft_count {
			return (count, rise.clamp(2.72, 3.04));
		}
		(if self.raised { 1 } else { n }, rise)
	}
	fn world(self, x: f32, y: f32, z: f32) -> Vec3 {
		self.at + Quat::from_rotation_y(self.yaw) * v(x * self.side, y, z)
	}
	fn front(self) -> Vec3 {
		self.world(0., if self.raised { houses::EAVES } else { FLOOR }, -self.b)
	}
	fn back(self) -> Vec3 {
		self.world(-0.67, if self.raised { houses::EAVES } else { 0. }, self.b)
	}
	fn outlet(self) -> Vec3 {
		self.back() + self.axis() * (self.court - 0.47)
	}
	fn yard(self) -> Vec3 {
		self.back() + self.axis() * self.court * 0.5
	}
	fn axis(self) -> Vec3 {
		Quat::from_rotation_y(self.yaw) * Vec3::Z
	}
	fn local(self, p: Vec2) -> Vec2 {
		let z = self.axis().xz();
		let d = p - self.at.xz();
		vec2(d.perp_dot(z) * self.side, d.dot(z))
	}
}

impl HollowPlan {
	pub(super) fn crosses(&self, mid: Vec2) -> bool {
		self.homes.iter().any(|h| {
			h.bridge.is_some_and(|id| {
				h.front().midpoint(self.home(id).front()).xz().distance(mid) < 0.4
			})
		})
	}
	pub const LIMIT: usize = 6;
	pub fn seed(&self) -> u32 {
		self.seed
	}
	/// Number of addresses with zero through four lofts.
	pub fn storeys(&self) -> [usize; 5] {
		let mut counts = [0; 5];
		for id in self.rooms() {
			let n = self.home(id).lofts(self.hash(id)).0;
			counts[n as usize] += 1;
		}
		counts
	}
	/// Rear decks, upper crossings and through passages, counting shared spans once.
	pub fn connections(&self) -> (usize, usize, usize) {
		let mut counts = (0, 0, 0);
		for id in self.rooms() {
			let h = self.home(id);
			if let Some(pattern) = self.chime {
				// Merchant courts have a separate passage on each floor.
				if matches!(h.alley, Some(Exit::Court(to)) if to.0 > id.0) {
					if h.raised {
						counts.1 += 1;
						if pattern.house(id.0 as usize) {
							counts.2 += 1;
						}
					} else {
						counts.2 += 1;
					}
				}
				continue;
			}
			counts.0 += usize::from(h.court > 0.);
			counts.1 += usize::from(h.bridge.is_some_and(|to| to.0 > id.0));
			counts.2 += usize::from(match h.alley {
				None => false,
				Some(Exit::Street(_)) => true,
				Some(Exit::Court(to)) => to.0 > id.0,
			});
		}
		counts
	}
	pub fn rooms(&self) -> impl Iterator<Item = HollowRoom> {
		let pattern = self.chime;
		(0..self.homes.len())
			.filter(move |&i| pattern.is_none_or(|p| p.active(i)))
			.map(|i| HollowRoom(i as u8))
	}
	fn home(&self, id: HollowRoom) -> Home {
		self.homes[id.0 as usize]
	}
	fn hash(&self, id: HollowRoom) -> SeededHash {
		SeededHash::new(self.seed.wrapping_add(3571 * u32::from(id.0)))
	}
	fn trade(&self, id: HollowRoom) -> u32 {
		if let Some(p) = self.chime {
			return p.trade(self.seed, id.0 as usize);
		}
		(self.seed % 4 + u32::from(id.0)) % 4
	}
	pub fn select(&self, eye: Vec3, previous: &[HollowRoom]) -> Vec<HollowRoom> {
		let mut near = Vec::new();
		for id in self.rooms() {
			let h = self.home(id);
			let d = (h.local(eye.xz()).abs() - vec2(h.a, h.b)).max(Vec2::ZERO);
			let top = h.style.map_or(FLOOR * 2., |_| {
				let (n, rise) = h.lofts(self.hash(id));
				houses::EAVES + n as f32 * rise
			});
			let vertical = (eye.y - h.at.y - (eye.y - h.at.y).clamp(0., top)).abs();
			let distance =
				d.length().hypot(vertical * 1.6) - if previous.contains(&id) { 1.35 } else { 0. };
			if distance < 9. {
				near.push((distance, id))
			}
		}
		near.sort_by(|a, b| a.0.total_cmp(&b.0));
		near.into_iter().take(Self::LIMIT).map(|(_, id)| id).collect()
	}
	pub fn detail(&self, id: HollowRoom) -> Quarter {
		let home = self.home(id);
		let mut q = Quarter::default();
		q.section(home.at, home.yaw, |q| match home.style {
			_ if self.chime.is_some() => chime::fit(q, self, id),
			Some(style) => confluence::fit(q, home, style, self.hash(id), self.trade(id)),
			None => rooms::fit(q, home, self.hash(id), self.trade(id)),
		});
		q
	}
	pub(super) fn under_deck(&self, p: Vec2, margin: f32) -> bool {
		self.homes.iter().any(|h| {
			if h.court == 0. {
				return false;
			}
			let delta = h.local(p) - vec2(-0.67, h.b + h.court * 0.5);
			if delta.x.abs() < 1.3 + margin && delta.y.abs() < h.court * 0.5 + margin {
				return true;
			}
			h.alley.is_some_and(|exit| {
				let end = match exit {
					Exit::Court(id) => self.home(id).outlet(),
					Exit::Street(at) => at,
				};
				lanes::distance(p, h.outlet().xz(), end.xz()) < 1. + margin
			})
		})
	}
}
pub(super) fn build(
	q: &mut Quarter,
	market: &OldCityMarket,
	seed: u32,
	ground: &mut impl SiteGround,
	shrine: Option<Vec2>,
	tradition: MarketTradition,
	lodges: bool,
) -> Option<()> {
	let mixed = tradition == MarketTradition::Confluence;
	let east = tradition == MarketTradition::Ridge;
	let homes = market
		.buildings()
		.enumerate()
		.map(|(i, b)| {
			let h = SeededHash::new(seed.wrapping_add(3571 * i as u32));
			Home {
				style: if east {
					Some(houses::Style::Ridge)
				} else {
					mixed.then(|| houses::Style::at(h, i, b.center_xz.x, b.center_xz.y))
				},
				loft_count: None,
				raised: east && h.unit(30) < 0.73,
				at: v(b.center_xz.x, b.ground_height, b.center_xz.y),
				yaw: b.yaw,
				a: b.footprint.x * 0.5,
				b: b.footprint.y * 0.5,
				side: if h.unit(37) < 0.5 { -1. } else { 1. },
				court: 0.,
				bridge: None,
				alley: None,
			}
		})
		.collect();
	let mut plan = HollowPlan { seed, homes, chime: None };
	lanes::connect(&mut plan, market, ground, shrine, tradition)?;
	let sites = if mixed || east { Vec::new() } else { lodge::select(q, &plan) };
	for id in plan.rooms() {
		let h = plan.home(id);
		q.section(h.at, h.yaw, |q| match h.style {
			_ if east => ridge::build(q, h, plan.hash(id), plan.trade(id)),
			Some(style) => confluence::build(q, h, style, plan.hash(id), plan.trade(id)),
			None if lodges && sites.contains(&id) => {
				lodge::build(q, h, plan.hash(id), plan.trade(id))
			}
			None => house::build(q, h, plan.hash(id), plan.trade(id), market),
		});
	}
	lanes::build(q, &plan);
	if mixed || east {
		if east {
			ridge::views(q, &plan)?;
		} else {
			confluence::views(q, &plan)?;
		}
		q.hollow = Some(plan);
		return Some(());
	}
	let hero = plan.rooms().max_by_key(|&id| {
		let h = plan.home(id);
		(h.bridge.is_some(), h.alley.is_some(), h.court > 0., (h.a * 100.) as u32)
	})?;
	let h = plan.home(hero);
	let upper = h.world(-0.65, FLOOR + 1.62, -h.b + 0.49);
	q.view("hollow-home", upper, h.world(-0.88, FLOOR + 1.28, h.b), 1.52);
	q.view(
		"hollow-stair",
		h.world(h.a - 0.59, 1.62, -h.b + 0.48),
		h.world(h.a - 0.59, 2.45, h.b),
		1.46,
	);
	q.view("hollow-shop", h.world(0., 1.62, -h.b + 0.46), h.world(-1.3, 1.39, 0.84), 1.47);
	q.view(
		"hollow-door",
		h.front().with_y(h.at.y + 1.62) - h.axis() * 1.92,
		h.world(0., 2., 0.),
		1.5,
	);
	q.view(
		"hollow-crossing",
		h.world(0., FLOOR + 1.62, -h.b + 0.5),
		h.front() - h.axis() * 4. + Vec3::Y * 1.34,
		1.49,
	);
	if let Some(g) = plan
		.homes
		.iter()
		.filter(|g| g.court > 0.)
		.max_by_key(|g| (g.alley.is_some(), (g.court * 100.) as u32))
	{
		q.view("hollow-court", g.world(-0.67, 1.61, g.b - 0.73), g.yard() + Vec3::Y * 1.63, 1.52);
		q.view("hollow-rear", g.yard() + Vec3::Y * 1.62, g.world(-0.11, 2., 0.), 1.54);
	}
	if let Some(home) = plan.rooms().find(|&id| plan.trade(id) == 2).map(|id| plan.home(id)) {
		q.view("potter", home.world(0., 1.53, -home.b + 0.54), home.world(-1.58, 1.18, 0.25), 1.39);
	}
	q.view("hollow-weave", v(-27., 15., -34.), v(3., 3., 3.), 1.12);
	if let Some(other) = h.bridge {
		let g = plan.home(other);
		q.view(
			"hollow-span",
			h.front().midpoint(g.front()) + Vec3::Y * 1.62,
			g.world(0., FLOOR + 1.23, 0.),
			1.63,
		);
	}
	q.hollow = Some(plan);
	Some(())
}
