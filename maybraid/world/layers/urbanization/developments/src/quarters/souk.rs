//! Materialize the hillside planner's poses directly, including each
//! threshold and stair. This study uses local XZ and heights above the
//! terrain sample at the origin, without a district-wide base plane.
use super::*;
use crate::{development::old_city_market::hillside, SiteGround, MARKET_PLATFORM_HEIGHT};
use bevy_math::{Vec2, Vec3Swizzles};
use houses::Style;

fn xyz(p: Vec2, y: f32) -> Vec3 {
	vec3(p.x, y, p.y)
}
fn yaw(p: Vec2) -> f32 {
	p.x.atan2(p.y)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarketTradition {
	/// Upper lodges and a water street.
	Hollow,
	/// The same landing with the first generation of vaulted houses.
	Waterfront,
	Bridges,
	Legacy,
	Ridge,
	LegacyRidge,
	Confluence,
}

impl Quarter {
	pub fn hillside(
		ground: &mut impl SiteGround,
		seed: u32,
	) -> Option<(Self, crate::OldCityMarket)> {
		Self::hillside_with(ground, seed, MarketTradition::Confluence)
	}
	pub fn hillside_with(
		ground: &mut impl SiteGround,
		seed: u32,
		tradition: MarketTradition,
	) -> Option<(Self, crate::OldCityMarket)> {
		let lodges = tradition == MarketTradition::Hollow;
		let with_waterfront = lodges || tradition == MarketTradition::Waterfront;
		let tradition =
			if matches!(tradition, MarketTradition::Bridges | MarketTradition::Waterfront) {
				MarketTradition::Hollow
			} else {
				tradition
			};
		let mixed = tradition == MarketTradition::Confluence;
		let ridge = tradition == MarketTradition::Ridge;
		let inhabited = mixed || ridge || tradition == MarketTradition::Hollow;
		let (plan, _) = hillside::layout(ground, Vec2::ZERO, seed, inhabited)?;
		let mut q = Self::default();
		let h = SeededHash::new(seed);

		// A downhill street can fall below the site origin. Keep the same
		// joint scale there instead of picking up the court inlay.
		let flags =
			|rgb| if mixed || ridge { Finish::StreetFlags.tint(rgb) } else { flagstone(rgb) };
		for n in &plan.nodes {
			let level = n.elevation + MARKET_PLATFORM_HEIGHT;
			// Wide square corners can rise through a neighbouring stair on
			// oblique lots. The radial paving continues into the landing.
			if inhabited {
				q.cylinder(xyz(n.position, level - 1.), 1.55, 2., flags(0xbfa081));
			} else {
				let w = n.terrace.footprint.x;
				q.block(xyz(n.position, level - 1.), vec3(w, 2., w), stone(0xae9d84));
			}
			for piece in &n.terrace.building.paving {
				q.rot(
					piece.center,
					piece.size,
					Quat::from_rotation_y(piece.yaw),
					if ridge && piece.size.z > 4. && piece.size.x > 4. {
						// The steep face below each timber house is cut from
						// larger stone than the coping or treads above it.
						if piece.size.y > 2. {
							basalt(0x68574f)
						} else {
							ashlar(0x967c64)
						}
					} else if piece.size.z < 1. {
						stone(0x978673)
					} else {
						flags(0xb9a793)
					},
				);
			}
		}
		for (id, b) in plan.buildings().enumerate() {
			let k = SeededHash::new(seed.wrapping_add(3571 * id as u32));
			let trade = (id as u32 + seed % 4) % 4;
			let (w, d) = (b.footprint.x, b.footprint.y);
			q.section(xyz(b.center_xz, b.ground_height), b.yaw, |q| {
				// The shop foundation includes both display bays. A worn
				// coping overlaps the masonry by 4 cm and stops at the stair.
				let shelf = w * 0.5 - 1.17;
				for side in [-1., 1.] {
					q.batter(
						vec3(side * (1.17 + shelf * 0.5), -0.08, -d * 0.5 - 0.22),
						vec3(shelf + 0.046, 0.16, 0.856),
						0.97,
						flags(0xbca286),
					);
				}
				if inhabited {
					return;
				}
				// Keep some of the old shopfronts when a district changes hands.
				let style = if tradition == MarketTradition::LegacyRidge {
					Style::Ridge
				} else {
					Style::at(k, id, b.center_xz.x, b.center_xz.y)
				};
				houses::build(q, k, w, d, trade, style, false);
				shop::fit(q, k, w, d, trade);
				if trade == 2 && !q.views.iter().any(|view| view.name == "potter") {
					q.view(
						"potter",
						vec3(-0.26, 1.52, -d * 0.5 - 0.89),
						vec3(0.25, 1.11, 0.54),
						1.12,
					);
				}
			});
		}
		let mut alleys = Vec::new();
		let mut wires = Vec::new();
		for (i, link) in plan.edges.iter().enumerate() {
			let road = &link.payload;
			let a = road.path[0];
			let b = road.path[5];
			let mid = a.midpoint(b);
			let dir = (b - a).normalize();
			let side = dir.perp();
			let l = road.levels[2];
			let mut frontages = 0;
			let mut wire = l;
			for shop in &plan.nodes[link.from].buildings {
				if shop.center_xz.distance(mid) < 5.6
					&& (!(mixed || ridge) || (shop.center_xz - mid).dot(dir).abs() < 0.01)
				{
					// A steep approach can put the last few steps right
					// underneath a lantern. Hang it from the higher shop.
					if mixed || ridge {
						wire = wire.max(shop.ground_height - 0.16);
					}
					frontages += 1;
				}
			}
			if frontages == 2 && tradition != MarketTradition::Hollow {
				wires.push((i, mid, wire, dir, road.half_width));
			}
			if frontages > 0 {
				let up = road.levels[0] < road.levels[5];
				let (start, end, y, z) = if up {
					(a, b, road.levels[0], road.levels[5])
				} else {
					(b, a, road.levels[5], road.levels[0])
				};
				let eye = xyz(start.lerp(end, 0.04), y + 1.58);
				let aim = xyz(end, z + 2.0);
				alleys.push((frontages as f32 * 2. + (z - y).min(1.8), eye, aim));
			}
			// Low parapets mark the exposed sides of a flight. Keep door
			// landings and junctions clear.
			for sign in [-1., 1.] {
				for (lo, hi) in [(1, 2), (3, 4)] {
					let half =
						if inhabited { hillside::FLIGHT_HALF_WIDTH } else { road.half_width };
					let delta = side * sign * (half - 0.11);
					let p = road.path[lo] + delta;
					let t = road.path[hi] + delta;
					let foot = p.midpoint(t);
					let (y, z) = (road.levels[lo], road.levels[hi]);
					if (y + z) * 0.5 - ground.height_at(foot.x, foot.y)? < 0.51 {
						continue;
					}
					if inhabited
						&& plan.corridors().enumerate().any(|(j, other)| {
							i != j
								&& [p, foot, t].into_iter().any(|at| {
									hollow::lanes::distance(at, other.path[0], other.path[5]) < 1.
								})
						}) {
						continue;
					}
					let mat = wood(0x62452d);
					for (point, level) in [(p, y), (t, z)] {
						q.block(xyz(point, level + 0.38), vec3(0.145, 0.96, 0.145), mat);
						q.block(xyz(point, level + 0.87), vec3(0.19, 0.08, 0.19), brass(0xab8459));
					}
					for height in [0.35, 0.78] {
						q.beam(xyz(p, y + height), xyz(t, z + height), 0.085, mat);
					}
				}
			}
		}
		// The hilltop shrine faces the last bend of its approach.
		let mut seats = Vec::new();
		for n in &plan.nodes {
			let dir = n.position.normalize_or_zero();
			let pos = n.position + dir * 9.6;
			if n.position.length() < 26.
				|| plan
					.buildings()
					.any(|b| b.center_xz.distance(pos) < if inhabited { 13.5 } else { 10.1 })
				|| plan.nodes.iter().any(|j| j.position.distance(pos) < 9.)
			{
				continue;
			}
			let mut high = n.elevation + 0.35;
			let mut low = high;
			for i in 0..12 {
				let p = pos + Vec2::from_angle(i as f32 * TAU / 12.) * 7.5;
				let y = ground.height_at(p.x, p.y)?;
				high = high.max(y + 0.09);
				low = low.min(y);
			}
			// Preserve the full circular junction on the inhabited bridge
			// market. Between the 1.55 m radius and the shrine foundation
			// there is room for six full treads.
			if tradition == MarketTradition::Hollow
				&& high - n.elevation - MARKET_PLATFORM_HEIGHT > 6. * 0.18
			{
				continue;
			}
			if high - n.elevation < 2.75 {
				seats.push((high, low, n, pos, dir));
			}
		}
		let seat = seats.into_iter().max_by(|a, b| a.0.total_cmp(&b.0));
		if let Some((high, low, n, pos, dir)) = seat {
			let level = n.elevation + MARKET_PLATFORM_HEIGHT;
			let rise = high - level;
			q.section(xyz(pos, high), yaw(dir), |q| {
				let deep = high - low + 1.2;
				q.block(-Vec3::Y * deep * 0.5, vec3(14., deep, 11.4), stone(0x847568));
				let (steps, begin, tread) = if tradition == MarketTradition::Hollow {
					(6, -8.04, 0.39)
				} else {
					(13, -9.5, 0.30)
				};
				for j in 0..steps {
					let height = deep - rise * (steps - 1 - j) as f32 / steps as f32;
					q.block(
						vec3(0., height * 0.5 - deep, begin + (j as f32 + 0.5) * tread),
						vec3(3.6, height, tread + 0.01),
						stone(0xb5a48d),
					);
				}
				if ridge {
					bell_gate::ridge(q, seed);
				} else {
					bell_gate::build(q, seed);
				}
				if ridge || tradition == MarketTradition::LegacyRidge {
					q.view("bell", vec3(7., 8.6, -25.5), vec3(0., 10.94, 0.), 1.02);
					q.view("bell-high", vec3(-16., 17., -20.), vec3(0., 12.7, 0.), 1.01);
					q.view("bell-street", vec3(1., 1.92, -13.), vec3(0., 9.2, 0.), 1.43);
				}
			});
		}
		if inhabited {
			hollow::build(&mut q, &plan, seed, ground, seat.map(|s| s.3), tradition, lodges)?;
		}
		for (i, mid, wire, dir, width) in wires {
			if ridge && q.hollow.as_ref()?.crosses(mid) {
				continue;
			}
			q.section(xyz(mid, wire), yaw(dir), |q| {
				for hand in [-1., 1.] {
					// Fix the rope to the lintel, leaving the entrance open.
					let p = vec3(hand * if mixed || ridge { 1.55 } else { 2. }, 2.89, 0.);
					let hook = if mixed || ridge {
						vec3(hand * (width + 0.49), 2.89, 0.)
					} else {
						p + vec3(hand * 0.74, 0.2, 0.)
					};
					q.beam(p, hook, 0.076, wood(0x593f2c));
					q.ball(p, Vec3::splat(0.082), brass(0xa48146));
				}
				old_city::garland(q, i, if mixed || ridge { 1.55 } else { 2. });
			});
			q.light(xyz(mid, wire + 2.16), 0xffb775, 290., 4.8);
		}
		// Sample vacant, dry pockets between roads. Leave room for each
		// canopy, and never scatter through the fabric of the district.
		for i in 0..620 {
			let p = Vec2::new(h.unit(i * 2 + 5000) - 0.5, h.unit(i * 2 + 5001) - 0.5) * 87.;
			let sapling = i % 3 == 0;
			let margin = if sapling { 1.2 } else { 3. };
			if q.hollow.as_ref().is_some_and(|plan| plan.under_deck(p, margin))
				|| seat.is_some_and(|s| p.distance(s.3) < 10.)
				|| q.trees.iter().chain(&q.saplings).any(|t| t.xz().distance(p) < margin + 3.)
				|| plan.buildings().any(|b| b.center_xz.distance(p) < 3.65 + margin)
				|| plan.corridors().any(|c| {
					let a = c.path[0];
					let d = c.path[5] - a;
					let t = ((p - a).dot(d) / d.length_squared()).clamp(0., 1.);
					p.distance(a + d * t) < 2.35 + margin
				}) {
				continue;
			}
			let point = xyz(p, ground.height_at(p.x, p.y)? - 0.09);
			if sapling {
				q.saplings.push(point);
			} else {
				q.trees.push(point);
			}
		}
		alleys.sort_by(|a, b| b.0.total_cmp(&a.0));
		for (name, (_, eye, aim)) in
			["crook", "incline", "fork", "stairs", "row", "bend"].into_iter().zip(alleys)
		{
			q.view(name, eye, aim, 1.12);
		}
		q.view("souk", vec3(49., 61., -58.), vec3(0., 1.5, 0.), 0.97);
		q.view("hillside", vec3(24., 23., -54.), vec3(-6., 3., 4.), 1.02);
		q.view("survey", vec3(0., 97., -0.2), Vec3::ZERO, 1.00);
		q.view("river", vec3(-48., 33., 55.), vec3(0., 1., -7.), 1.0);
		if with_waterfront {
			hollow::water::attach(&mut q, &plan, ground, seed, seat.map(|s| s.3));
		}
		if lodges {
			hollow::pebble::attach(&mut q, &plan, ground, seed, seat.map(|s| s.3));
		}
		Some((q, plan))
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	struct Slope;
	impl SiteGround for Slope {
		fn height_at(&mut self, x: f32, z: f32) -> Option<f32> {
			Some(80. - 0.115 * x + 0.07 * z)
		}
		fn hydro_overlaps(&mut self, _: &crate::PadPlan) -> bool {
			false
		}
	}
	#[test]
	fn each_display_cap_bears_on_a_full_height_wing() {
		let (q, plan) = Quarter::hillside(&mut Slope, 73).unwrap();
		let mut count = 0;
		for cap in q.parts.iter().filter(|p| p.finish == Finish::StreetFlags.tint(0xbca286)) {
			let support = q
				.parts
				.iter()
				.find(|p| {
					p.finish == stone(0x978673)
						&& (p.center - cap.center).with_y(0.).length() < 0.001
				})
				.unwrap();
			assert!(support.center.y + 0.5 * support.scale.y > cap.center.y - cap.scale.y * 0.5);
			assert!(support.scale.y > 0.74);
			assert!(support.scale.x > cap.scale.x - 0.05 && support.scale.z > cap.scale.z - 0.04);
			count += 1;
		}
		assert_eq!(count, plan.buildings().count() * 2);
	}
	#[test]
	fn traditions_change_houses_without_moving_streets_or_plantings() {
		let (ridge, old) =
			Quarter::hillside_with(&mut Slope, 73, MarketTradition::LegacyRidge).unwrap();
		let (mixed, new) = Quarter::hillside_with(&mut Slope, 73, MarketTradition::Legacy).unwrap();
		let poses = |p: &crate::OldCityMarket| {
			p.buildings().map(|b| (b.center_xz, b.ground_height, b.yaw)).collect::<Vec<_>>()
		};
		assert_eq!(poses(&old), poses(&new));
		assert_eq!(ridge.trees, mixed.trees);
		assert_eq!(ridge.saplings, mixed.saplings);
		let eaves = |q: &Quarter| q.parts.iter().filter(|p| p.form == Form::Giwa(0)).count();
		assert!(eaves(&ridge) > eaves(&mixed));
		assert!(mixed.parts.iter().any(|p| p.form == Form::Vault));
		assert!(!ridge.parts.iter().any(|p| p.form == Form::Vault));
	}
}
