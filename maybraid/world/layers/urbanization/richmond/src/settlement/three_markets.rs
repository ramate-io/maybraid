//! A seeded large-city study on one reserved Discovery hillside. Streets
//! share junction elevations. Secondary centers can grow independently.
use super::*;
use crate::built::{Connectivity, DistrictSite, SettlementCell};
use procedural_common::SeededHash;
use urbanization_developments::quarters::{
	Frontage, MarketCourt, MarketPlot, MarketSquare, QuarterSite, Strip,
};

mod blocks;
mod commons;
mod plan;
use plan::{Plan, Route};

const TRADES: [MarketSquare; 3] =
	[MarketSquare::Wholesale, MarketSquare::Cloth, MarketSquare::Food];

fn reservation_center() -> Vec2 {
	Vec2::new(-9720., 18680.)
}

pub(crate) fn reservation() -> Aabb3d {
	let c = reservation_center();
	Aabb3d::new(vec3(c.x, 0., c.y), vec3(980., 1., 980.))
}

pub(crate) struct City<G> {
	pub markets: Vec<RichmondDevelopment<G>>,
	pub streets: Vec<DistrictSite>,
	pub support: PadComplex,
	pub clearings: Vec<Rect>,
}

struct Works {
	streets: Vec<DistrictSite>,
	forms: Vec<urbanization_developments::PadForm>,
	clearings: Vec<Rect>,
}

fn frame(center: Vec2, height: f32, seed: u32) -> QuarterSite {
	// A datum for a group of street details. Earthworks belong to the plan.
	QuarterSite {
		center,
		yaw: 0.,
		seed,
		kind: QuarterKind::Bourse,
		pad: PadPlan { height, forms: vec![] },
	}
}

fn height(ground: &mut impl SiteGround, at: Vec2) -> Option<f32> {
	ground.height_at(at.x, at.y).filter(|y| y.is_finite())
}

pub(super) fn fit<G: RichmondGround>(
	seed: u32,
	ground: &mut impl SiteGround,
) -> Option<Settlement<G>> {
	let plan = Plan::new(seed);
	let mut works = Works { streets: vec![], forms: vec![], clearings: vec![] };
	let mut markets = Vec::new();
	let mut levels = Vec::new();
	for (i, center) in plan.poles.into_iter().enumerate() {
		let y = height(ground, center)? + 1.8;
		let params = PadParams { berm: 0., ease: 22., round: 9. };
		let half = Vec2::new(52., if i == 1 { 114. } else { 97. });
		let support = PadPlan::building_skirt(center, half, 0., y, params);
		if ground.hydro_overlaps(&support) {
			return None;
		}
		for x in [-1., 0., 1.] {
			for z in [-1., 0., 1.] {
				let at = center + half * Vec2::new(x, z);
				if (height(ground, at)? - y).abs() > 18. {
					return None;
				}
			}
		}
		levels.push(y);
		works.forms.extend(support.forms);
		works.clearings.push(Rect::from_center_size(center, half * 2.));
		let salt = seed.wrapping_add(i as u32 * 1777);
		works.streets.push(DistrictSite(
			frame(center, y, salt),
			SettlementCell::Liminal(vec![MarketPlot::Square(TRADES[i])]),
		));
		for (side, sign) in [-1., 1.].into_iter().enumerate() {
			let kind = match (i, side) {
				(0, _) => QuarterKind::Bourse,
				(1, 0) => QuarterKind::Exchange,
				_ => QuarterKind::IronHall,
			};
			let mouth = kind.street_entrance(sign < 0.)?;
			let pos = center + Vec2::new(-mouth.x, sign * (mouth.y.abs() + 14.6));
			let pad = PadPlan::building_skirt(pos, kind.reservation(), 0., y, PadParams::market());
			let site = QuarterSite {
				kind,
				center: pos,
				yaw: 0.,
				pad,
				seed: salt.wrapping_add(side as u32 + 1),
			};
			if kind != QuarterKind::Exchange {
				let mut plots = Vec::new();
				for sx in [-1., 1.] {
					for sz in [-1., 1.] {
						let court = MarketCourt::new(Vec2::new(sx, sz), false, site.seed);
						plots.push(MarketPlot::Court(court));
					}
				}
				works.streets.push(DistrictSite(site.clone(), SettlementCell::Liminal(plots)));
			}
			let cell = if markets.is_empty() {
				reservation()
			} else {
				Aabb3d::new(vec3(pos.x, 0., pos.y), vec3(52., 1., 52.))
			};
			markets.push(RichmondDevelopment::Quarter {
				cell,
				pads: vec![DevelopmentPad::from(&site.pad)],
				plan: Box::new(site),
			});
		}
	}
	works.streets(&plan, &levels, ground, seed, &mut markets)?;
	let anchor = markets.remove(0);
	let support = PadComplex::from(&PadPlan { height: levels[0], forms: works.forms });
	let mut result = Settlement::single(anchor);
	result.city = Some(Box::new(City {
		markets,
		streets: works.streets,
		support,
		clearings: works.clearings,
	}));
	Some(result)
}

fn point(at: Vec2, y: f32) -> Vec3 {
	vec3(at.x, y, at.y)
}

struct Reach {
	path: Vec<Vec3>,
	width: f32,
	route: Route,
	salt: u32,
}

impl Works {
	fn streets<G: RichmondGround>(
		&mut self,
		plan: &Plan,
		levels: &[f32],
		ground: &mut impl SiteGround,
		seed: u32,
		developments: &mut Vec<RichmondDevelopment<G>>,
	) -> Option<()> {
		let mut nodes = Vec::new();
		for &p in &plan.nodes {
			let square = plan.poles.iter().position(|c| {
				let d = (p - *c).abs();
				(d.x < 50. && d.y < 1.) || (d.x < 1. && d.y < 98.)
			});
			let y = match square {
				Some(i) => levels[i],
				None => height(ground, p)? + 1.6,
			};
			nodes.push(point(p, y));
		}
		// Lift the junction before a high landing. All its incident
		// streets must use the same revised height.
		for edge in &plan.edges {
			let a = nodes[edge.a];
			let b = nodes[edge.b];
			let rise = 0.115 * a.xz().distance(b.xz());
			nodes[edge.a].y = a.y.max(b.y - rise);
			nodes[edge.b].y = b.y.max(a.y - rise);
		}
		let mut roads = Vec::new();
		for (index, edge) in plan.edges.iter().enumerate() {
			let (a, b) = (nodes[edge.a], nodes[edge.b]);

			let length = a.xz().distance(b.xz());
			let width = match edge.route {
				Route::Avenue => 4.5,
				Route::Street => 3.1,
				Route::Lane => 1.9,
			};
			let steps = (length / 16.).ceil() as usize;
			let mut path = Vec::with_capacity(steps + 1);
			for i in 0..=steps {
				let t = i as f32 / steps as f32;
				let mut v = a.lerp(b, t);
				if i != 0 && i != steps {
					let raw = height(ground, v.xz())? + 1.6;
					let weight = ((t.min(1. - t) * length) / 48.).min(1.);
					v.y += (raw - v.y) * weight;
				}
				path.push(v);
			}
			// Ease troughs without cutting into the original surface.
			let max_rise = length / steps as f32 * 0.16;
			for k in 1..steps {
				path[k].y = path[k].y.max(path[k - 1].y - max_rise);
			}
			for k in (1..steps).rev() {
				path[k].y = path[k].y.max(path[k + 1].y - max_rise);
			}
			let pad = PadPlan::graded_polyline(
				&path.iter().map(|v| v.xz()).collect::<Vec<_>>(),
				&path.iter().map(|v| v.y).collect::<Vec<_>>(),
				width + 2.,
				PadParams::path(),
			);
			if ground.hydro_overlaps(&pad) {
				return None;
			}
			self.forms.extend(pad.forms);
			for [p, q] in path.array_windows() {
				self.clearings.push(Rect::from_corners(p.xz(), q.xz()).inflate(width + 0.6));
			}
			let salt = seed.wrapping_add(index as u32 * 4051);
			roads.push(Reach { path, width, route: edge.route, salt });
		}
		let mut occupied = blocks::fit(plan, &roads, ground, developments, self);
		commons::fit(plan, developments, ground, self, &mut occupied);
		let mut lots = Vec::new();
		for road in roads {
			let Reach { path, width, route, salt } = road;
			let steps = path.len() - 1;
			let (a, b) = (path[0], path[steps]);
			let dir = (b - a).xz().normalize();
			let length = a.xz().distance(b.xz());
			let site = frame(
				a.midpoint(b).xz(),
				path.iter().map(|p| p.y).fold(f32::INFINITY, f32::min),
				salt,
			);
			let origin = point(site.center, site.pad.height);
			let mut plots = Vec::new();
			let h = SeededHash::new(salt);
			for (side, sign) in [-1., 1.].into_iter().enumerate() {
				let normal = dir.perp() * sign;
				let mut along = 13. + h.unit(side as u32) * 6.;
				let mut n = 0;
				while along < length - 12. {
					let id = salt.wrapping_add(side as u32 * 1703 + n * 13);
					n += 1;
					let lot = SeededHash::new(id);
					let u = along / length * steps as f32;
					let k = u.floor() as usize;
					let road = path[k].lerp(path[k + 1], u.fract());
					let (trade, score) = plan.influence(road.xz());
					let dense = (score
						+ match route {
							Route::Avenue => 0.22,
							Route::Street => 0.,
							Route::Lane => -0.24,
						})
					.clamp(0., 1.);
					along += 11.6 + (1. - dense) * lot.unit(13) * 6.;
					if lot.unit(7) > 0.22 + 0.49 * dense {
						continue;
					}
					let setback = 8. + (1. - dense) * lot.unit(12) * 4.;
					let pos = road.xz() + normal * (setback + width - 0.25);
					let lot_bounds = Strip { p: pos, dir, half: Vec2::splat(6.) };
					if occupied.iter().any(|b| b.hits(lot_bounds))
						|| lots.iter().any(|c: &Vec2| c.distance_squared(pos) < 11.5 * 11.5)
					{
						continue;
					}
					if (height(ground, pos)? - road.y).abs() > 4.5 {
						continue;
					}
					let yaw = normal.x.atan2(normal.y);
					let pad = PadPlan::building_skirt(
						pos,
						Vec2::splat(5.),
						yaw,
						road.y,
						PadParams { berm: 0.35, ease: 5., round: 0.8 },
					);
					if ground.hydro_overlaps(&pad) {
						continue;
					}
					self.forms.extend(pad.forms);
					lots.push(pos);
					let levels = if lot.unit(1) < 0.26 + dense * 0.53 { 0 } else { 1 };
					plots.push(MarketPlot::Front(Frontage {
						at: point(pos, road.y) - origin,
						yaw,
						seed: id,
						levels,
						setback,
						trade,
					}));
					self.clearings.push(Rect::from_center_size(pos, Vec2::splat(15.)));
				}
			}
			if !plots.is_empty() {
				self.streets.push(DistrictSite(site.clone(), SettlementCell::Liminal(plots)));
			}
			self.streets.push(DistrictSite(
				site,
				SettlementCell::Connectivity(Connectivity::Avenue {
					path: path.into(),
					half_width: width,
				}),
			));
		}
		Some(())
	}
}

#[cfg(test)]
mod tests;
