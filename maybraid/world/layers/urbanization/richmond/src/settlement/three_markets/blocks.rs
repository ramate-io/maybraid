//! Claim complete, independently streamed developments first. Small stalls,
//! gardens and detached homes can only occupy the remaining gaps.
use super::*;
use urbanization_developments::quarters::Housing;

pub(super) fn fit<G: RichmondGround>(
	plan: &Plan,
	roads: &[Reach],
	ground: &mut impl SiteGround,
	developments: &mut Vec<RichmondDevelopment<G>>,
	works: &mut Works,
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
	for precinct in &plan.precincts {
		let road = &roads[precinct.edge];
		let seed = road.salt.wrapping_add(0x5040_0000);
		let kind = precinct.kind;
		let Some(gate) = kind.precinct_entrance(seed) else { continue };
		let half = kind.reservation();
		let steps = road.path.len() - 1;
		let delta = road.path[steps].xz() - road.path[0].xz();
		let dir = delta.normalize();
		let normal = dir.perp() * precinct.side;
		let axis = -normal * gate.y.signum();
		let right = Vec2::new(axis.y, -axis.x);
		let yaw = axis.x.atan2(axis.y);
		// Slide along the frontage until the entire precinct clears the bend.
		for shift in [0., -4., 4., 8., -8., 16., -16., 24., -24., 32., -32.] {
			let along = delta.length() * 0.5 + shift;
			if along < half.x || along > delta.length() - half.x {
				continue;
			}
			let u = (along + gate.x * right.dot(dir)) / delta.length() * steps as f32;
			let i = u.floor() as usize;
			let door = road.path[i].lerp(road.path[i + 1], u.fract());
			let center = door.xz() - right * gate.x + normal * (road.width + 2.75 + half.y);
			let site = Strip { p: center, dir, half };
			if !claim(site, kind, seed, yaw, door.y, ground, developments, &mut occupied) {
				continue;
			}
			let end = point(center + right * gate.x + axis * gate.y, door.y);
			let start = door + point(normal * (road.width - 0.3), 0.);
			works.clearings.push(Rect::from_corners(start.xz(), end.xz()).inflate(2.6));
			works.streets.push(DistrictSite(
				frame(start.midpoint(end).xz(), door.y, seed),
				SettlementCell::Connectivity(Connectivity::Avenue {
					path: vec![start, end].into(),
					half_width: 2.,
				}),
			));
			break;
		}
	}
	// Resolve competition at corners in favor of the main shopping streets.
	// Only fill shallow parcels once all full blocks have had first choice.
	for (route, shallow) in [
		(Route::Avenue, false),
		(Route::Street, false),
		(Route::Lane, false),
		(Route::Avenue, true),
		(Route::Street, true),
	] {
		let depth = if shallow { Housing::Arcade } else { Housing::ShopLane }.half_depth();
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
					let seed = salt.wrapping_add(along as u32).wrapping_add(if shallow {
						0x1000_0000
					} else {
						0
					});
					let h = SeededHash::new(seed);
					let u = along / length * steps as f32;
					let k = u.floor() as usize;
					let door = road.path[k].lerp(road.path[k + 1], u.fract());
					let center = door.xz() + inward * (road.width + depth + 2.75);
					let (trade, score) = plan.influence(center);
					let density = score
						+ match route {
							Route::Avenue => 0.19,
							Route::Street => 0.,
							Route::Lane => -0.24,
						};
					if shallow && score < 0.35 {
						along += 6.;
						continue;
					}
					if density < -0.12 || h.unit(1) > 0.7 + density {
						along += 52.;
						continue;
					}
					// On the wholesale avenue keep more of the wider trading courts.
					let alley_share = if trade == MarketSquare::Wholesale { 0.36 } else { 0.54 };
					let form = if shallow {
						Housing::Arcade
					} else if density > 0.52 && h.unit(2) < (density - 0.40) * 1.25 {
						Housing::PalmRow
					} else if route != Route::Lane && density > 0.17 && h.unit(6) < 0.65 {
						Housing::Medina(0)
					} else if density > 0.19 && h.unit(5) < alley_share {
						// Sample the second landing after the lot clears the other claims.
						Housing::Alley(0)
					} else if trade == MarketSquare::Food || h.unit(4) < 0.37 {
						Housing::RentalCourt
					} else {
						Housing::ShopLane
					};
					let kind = QuarterKind::Housing(form);
					let half = kind.reservation();
					let site = Strip { p: center, dir, half };
					along += 6.;
					if !claim(site, kind, seed, yaw, door.y, ground, developments, &mut occupied) {
						continue;
					}
					along += 45. + h.unit(8) * 3.;
				}
			}
		}
	}
	occupied
}

#[allow(clippy::too_many_arguments)]
fn claim<G: RichmondGround>(
	site: Strip,
	kind: QuarterKind,
	seed: u32,
	yaw: f32,
	level: f32,
	ground: &mut impl SiteGround,
	developments: &mut Vec<RichmondDevelopment<G>>,
	occupied: &mut Vec<Strip>,
) -> bool {
	let Strip { p: center, dir, half } = site;
	let bounds = Strip { half: half + Vec2::splat(1.), ..site };
	if occupied.iter().any(|b| b.hits(bounds)) {
		return false;
	}
	let inward = dir.perp();
	let limit = if matches!(kind, QuarterKind::Housing(_)) { 8. } else { 14. };
	let mut corners = [0.; 4];
	for (i, y) in corners.iter_mut().enumerate() {
		let corner = center
			+ dir * half.x * if i % 2 == 0 { 1. } else { -1. }
			+ inward * half.y * if i < 2 { 1. } else { -1. };
		*y = height(ground, corner).unwrap_or(f32::INFINITY);
	}
	if corners.iter().any(|y| (y - level).abs() > limit) {
		return false;
	}
	let params = PadParams { berm: 0., ease: 5., round: 1. };
	let (kind, pad) = if let QuarterKind::Housing(form @ (Housing::Alley(_) | Housing::Medina(_))) =
		kind
	{
		let out = Vec2::new(yaw.sin(), yaw.cos());
		let rear = center + out * Housing::LANDING;
		let Some(y) = height(ground, rear) else { return false };
		let alley = form.terraced(y + 1.6 - level);
		let back = level + alley.rear_rise();
		let size = Vec2::new(half.x, half.y - Housing::LANDING);
		let mut pad =
			PadPlan::building_skirt(center - out * Housing::LANDING, size, yaw, level, params);
		pad.forms.extend(PadPlan::building_skirt(rear, size, yaw, back, params).forms);
		// Parallel strips grade the whole cut, including both rims.
		for x in [-18., -6., 6., 18.] {
			let p = center + dir * x;
			let span = out * Housing::RAMP;
			pad.forms.extend(
				PadPlan::graded_polyline(&[p - span, p + span], &[level, back], 6.1, params).forms,
			);
		}
		(QuarterKind::Housing(alley), pad)
	} else {
		(kind, PadPlan::building_skirt(center, half, yaw, level, params))
	};
	if ground.hydro_overlaps(&pad) {
		return false;
	}
	let extent = dir.abs() * half.x + inward.abs() * half.y + Vec2::splat(5.);
	let cell = Aabb3d::new(point(center, 0.), point(extent, 1.));
	developments.push(RichmondDevelopment::Quarter {
		cell,
		pads: vec![DevelopmentPad::from(&pad)],
		plan: Box::new(QuarterSite { kind, seed, center, yaw, pad }),
	});
	occupied.push(bounds);

	true
}
