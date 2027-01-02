//! Claim complete, independently streamed developments first. Small stalls,
//! gardens and detached homes can only occupy the remaining gaps.
use super::*;
use urbanization_developments::quarters::Housing;

pub(super) fn fit<G: RichmondGround>(
	plan: &Plan,
	roads: &[Reach],
	ground: &mut impl SiteGround,
	developments: &mut Vec<RichmondDevelopment<G>>,
) -> Vec<Strip> {
	let mut occupied: Vec<_> = plan
		.poles
		.iter()
		.enumerate()
		.map(|(i, &p)| Strip {
			p,
			dir: Vec2::X,
			half: Vec2::new(53., if i == 1 { 115. } else { 98. }),
		})
		.collect();
	for road in roads {
		let last = road.path.len() - 1;
		occupied.push(Strip::between(road.path[0].xz(), road.path[last].xz(), road.width + 0.5));
	}
	// Resolve competition at corners in favor of the main shopping streets.
	for route in [Route::Avenue, Route::Street, Route::Lane] {
		for road in roads.iter().filter(|r| r.route == route) {
			let steps = road.path.len() - 1;
			let start = road.path[0].xz();
			let delta = road.path[steps].xz() - start;
			let length = delta.length();
			let dir = delta / length;
			for (side, sign) in [-1., 1.].into_iter().enumerate() {
				let inward = dir.perp() * sign;
				let yaw = inward.x.atan2(inward.y);
				let salt = road.salt.wrapping_add(0x4830_0000 + side as u32 * 1024);
				let mut along =
					if length < 61. { 32.5 } else { 26. + 4. * SeededHash::new(salt).unit(3) };
				while along <= length - 25. {
					let seed = salt.wrapping_add(along as u32);
					let h = SeededHash::new(seed);
					let u = along / length * steps as f32;
					let k = u.floor() as usize;
					let door = road.path[k].lerp(road.path[k + 1], u.fract());
					let center = door.xz() + inward * (road.width + 34.75);
					let (trade, score) = plan.influence(center);
					let density = score
						+ match route {
							Route::Avenue => 0.19,
							Route::Street => 0.,
							Route::Lane => -0.24,
						};
					if density < -0.12 || h.unit(1) > 0.7 + density {
						along += 52.;
						continue;
					}
					let form = if density > 0.52 && h.unit(2) < (density - 0.40) * 1.25 {
						Housing::PalmRow
					} else if trade == MarketSquare::Food || h.unit(4) < 0.37 {
						Housing::RentalCourt
					} else {
						Housing::ShopLane
					};
					let kind = QuarterKind::Housing(form);
					let half = kind.reservation();
					let bounds = Strip { p: center, dir, half: half + Vec2::splat(1.) };
					along += 6.;
					if occupied.iter().any(|b| b.hits(bounds)) {
						continue;
					}
					let mut corners = [0.; 4];
					for (i, y) in corners.iter_mut().enumerate() {
						let corner = center
							+ dir * half.x * if i % 2 == 0 { 1. } else { -1. }
							+ inward * half.y * if i < 2 { 1. } else { -1. };
						*y = height(ground, corner).unwrap_or(f32::INFINITY);
					}
					if corners.iter().any(|y| (y - door.y).abs() > 8.) {
						continue;
					}
					let pad = PadPlan::building_skirt(
						center,
						half,
						yaw,
						door.y,
						PadParams { berm: 0., ease: 5., round: 1. },
					);
					if ground.hydro_overlaps(&pad) {
						continue;
					}
					let extent = dir.abs() * half.x + inward.abs() * half.y + Vec2::splat(5.);
					let cell = Aabb3d::new(point(center, 0.), point(extent, 1.));
					developments.push(RichmondDevelopment::Quarter {
						cell,
						pads: vec![DevelopmentPad::from(&pad)],
						plan: Box::new(QuarterSite { kind, seed, center, yaw, pad }),
					});
					occupied.push(bounds);
					along += 45. + h.unit(8) * 3.;
				}
			}
		}
	}
	occupied
}
