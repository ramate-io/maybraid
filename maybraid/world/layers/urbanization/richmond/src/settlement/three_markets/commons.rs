//! Link the backs of inhabited blocks across residual land. Keep the
//! development layout fixed and let paths claim ground before small lots.
use super::*;
use urbanization_developments::quarters::{Commons, Verge};

const R: f32 = Commons::RADIUS;

struct Door {
	at: Vec3,
	out: Vec2,
	seed: u32,
}
struct Link {
	seed: u32,
	dir: Vec2,
	path: Vec<Vec3>,
	bounds: Strip,
	pad: PadPlan,
}

impl Door {
	fn link(&self, center: Vec3, occupied: &[Strip], ground: &mut impl SiteGround) -> Option<Link> {
		let delta = self.at.xz() - center.xz();
		let distance = delta.length();
		if !(R + 5. ..=60.).contains(&distance)
			|| (self.at.y - center.y).abs() > (distance - R) * 0.135
		{
			return None;
		}
		let dir = delta / distance;
		if dir.dot(self.out) > -0.12 {
			return None;
		}
		let edge = center + point(dir * (R - 0.65), 0.);
		let bounds = Strip::between(self.at.xz(), edge.xz(), 1.6);
		if occupied.iter().any(|b| b.hits(bounds)) {
			return None;
		}
		let mid = self.at.midpoint(edge);
		if (height(ground, mid.xz())? - mid.y).abs() > 5. {
			return None;
		}
		// Lower the earth under the 48 cm stone slab. The shoulder spans
		// a terrain sample on either side of the path on cross slopes.
		let pad = PadPlan::graded_polyline(
			&[self.at.xz(), edge.xz()],
			&[self.at.y - 0.30, edge.y - 0.30],
			3.25,
			PadParams::path(),
		);
		if ground.hydro_overlaps(&pad) {
			return None;
		}
		Some(Link { seed: self.seed, dir, path: vec![self.at, edge], bounds, pad })
	}
}

// Only add a spur once two housing exits already share the space. The
// rear corners of Ring Hall land on the new paved edge of the terrace.
fn hall_link(
	hall: &QuarterSite,
	center: Vec3,
	occupied: &[Strip],
	ground: &mut impl SiteGround,
) -> Option<Link> {
	let (sin, cos) = hall.yaw.sin_cos();
	let half = hall.kind.reservation();
	let back = hall.center - Vec2::new(sin, cos) * half.y;
	let right = Vec2::new(cos, -sin);
	let side = right * (center.xz() - back).dot(right).signum();
	let corner = back + side * half.x;
	let delta = center.xz() - corner;
	if delta.dot(side) < 0. || delta.dot(Vec2::new(sin, cos)) > 0. {
		return None;
	}
	let out = (corner - hall.center).normalize();
	// Exclude only this landing from the approach test.
	let avoid: Vec<_> = occupied.iter().filter(|b| b.p != hall.center).copied().collect();
	let door = Door { at: point(corner, hall.pad.height), out, seed: hall.seed };
	door.link(center, &avoid, ground)
}

pub(super) fn fit<G: RichmondGround>(
	plan: &Plan,
	developments: &[RichmondDevelopment<G>],
	ground: &mut impl SiteGround,
	works: &mut Works,
	occupied: &mut Vec<Strip>,
) {
	let doors: Vec<_> = developments
		.iter()
		.filter_map(|dev| {
			let RichmondDevelopment::Quarter { plan: site, .. } = dev else { return None };
			let QuarterKind::Housing(kind) = site.kind else { return None };
			let out = Vec2::new(site.yaw.sin(), site.yaw.cos());
			let mouth = site.center + out * (kind.half_depth() + 3.);
			Some(Door {
				at: point(mouth, site.pad.height + kind.rear_rise()),
				out,
				seed: site.seed,
			})
		})
		.collect();
	let hall = developments.iter().find_map(|dev| match dev {
		RichmondDevelopment::Quarter { plan, .. } if plan.kind == QuarterKind::Halles => {
			Some(plan.as_ref())
		}
		_ => None,
	});
	let mut terraces = Vec::new();
	let mut used = Vec::new();
	let mut centers: Vec<Vec2> = Vec::new();
	for (index, hub) in plan.poles.into_iter().enumerate() {
		let mut nearby: Vec<_> =
			doors.iter().filter(|d| d.at.xz().distance_squared(hub) < 260. * 260.).collect();
		nearby.sort_by_key(|d| d.at.xz().distance_squared(hub) as u32);
		let mut remaining = if index == 0 { 4 } else { 2 };
		for door in &nearby {
			if remaining == 0 {
				break;
			}
			if used.contains(&door.seed) {
				continue;
			}
			let mut best = None;
			let mut count = 1;
			for (forward, side) in
				[(24., 0.), (30., -16.), (30., 16.), (21., -10.), (21., 10.), (41., 0.)]
			{
				let p = door.at.xz() + door.out * forward + door.out.perp() * side;
				if centers.iter().any(|c| c.distance_squared(p) < 54. * 54.) {
					continue;
				}
				let bounds = Strip { p, dir: Vec2::X, half: Vec2::splat(R + 1.) };
				if occupied.iter().any(|b| b.hits(bounds)) {
					continue;
				}
				let Some(y) = height(ground, p) else { continue };
				// Interpolate between the existing landing and the local
				// grade, limiting the slope of each approach independently.
				let y = (door.at.y + y + 1.6) * 0.5;
				let center = point(p, y);
				let Some(first) = door.link(center, occupied, ground) else { continue };
				let mut links = vec![first];
				for other in &nearby {
					if other.seed == door.seed || used.contains(&other.seed) {
						continue;
					}
					if let Some(link) = other.link(center, occupied, ground) {
						if links.iter().all(|l| l.dir.dot(link.dir) < 0.8) {
							links.push(link);
							if links.len() == 4 {
								break;
							}
						}
					}
				}
				if links.len() <= count {
					continue;
				}
				let pad = PadPlan::building_skirt(
					p,
					Vec2::splat(R),
					0.,
					y,
					PadParams { berm: 0., ease: 4., round: R },
				);
				if ground.hydro_overlaps(&pad)
					|| [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y]
						.iter()
						.any(|d| height(ground, p + *d * R).is_none_or(|h| (h - y).abs() > 5.))
				{
					continue;
				}
				count = links.len();
				best = Some((bounds, pad, links));
				if count == 4 {
					break;
				}
			}
			let Some((bounds, pad, mut links)) = best else { continue };
			if let Some(hall) = hall.filter(|h| {
				links.len() < 4
					&& !used.contains(&h.seed)
					&& h.center.distance_squared(bounds.p) < 100. * 100.
			}) {
				if let Some(link) = hall_link(hall, point(bounds.p, pad.height), occupied, ground) {
					if links.iter().all(|l| l.dir.dot(link.dir) < 0.8) {
						links.push(link);
					}
				}
			}
			let p = bounds.p;
			let site = frame(p, pad.height, door.seed.wrapping_add(0x2400_0000));
			let plot = Commons {
				seed: site.seed,
				trade: TRADES[index],
				gates: std::array::from_fn(|i| links.get(i).map(|l| l.dir)),
			};
			works.forms.extend(pad.forms);
			works.clearings.push(Rect::from_center_size(p, Vec2::splat(R * 2.)));
			occupied.push(bounds);
			centers.push(p);
			let mut paths = Vec::new();
			for link in links {
				used.push(link.seed);
				works
					.clearings
					.push(Rect::from_corners(link.path[0].xz(), link.path[1].xz()).inflate(2.));
				works.forms.extend(link.pad.forms);
				occupied.push(link.bounds);
				paths.push(link.path);
			}
			let paths: Arc<[Vec<Vec3>]> = paths.into();
			terraces.push((site.clone(), plot, paths.clone()));
			works.streets.push(DistrictSite(
				site,
				SettlementCell::Connectivity(Connectivity::Footpaths(paths)),
			));
			remaining -= 1;
		}
	}

	// All the through routes have priority over optional planting. Keep
	// entrances clear even when a later route bends around an earlier one.
	for (site, plot, paths) in terraces {
		let mut plots = vec![MarketPlot::Commons(plot)];
		for (i, path) in paths.iter().enumerate() {
			let [a, b] = path.as_slice() else { continue };
			let delta = b.xz() - a.xz();
			let dir = delta.normalize();
			let n = (delta.length() / 9.5) as u32;
			for j in 0..n {
				let porch = a.lerp(*b, (j as f32 + 0.5) / n as f32);
				for (k, sign) in [-1., 1.].into_iter().enumerate() {
					let outward = dir.perp() * sign;
					let center = porch + point(outward * 6.4, 0.);
					let seed = site.seed.wrapping_add((i as u32) * 100 + 2 * j + k as u32);
					if let Some(plot) = verge(center, outward, seed, &site, ground, works, occupied)
					{
						plots.push(plot);
					}
				}
			}
		}
		works.streets.push(DistrictSite(site, SettlementCell::Liminal(plots)));
	}
	// Ring Hall has a single public entrance. Give its exposed flanks
	// planted seating facing the hall without fencing in its approaches.
	if let Some(hall) = hall {
		let (s, c) = hall.yaw.sin_cos();
		let site = frame(hall.center, hall.pad.height, hall.seed.wrapping_add(0x0150_0000));
		let mut plots = vec![MarketPlot::HallApron { yaw: hall.yaw }];
		let half = hall.kind.reservation();
		for (i, (out, offset)) in
			[(Vec2::new(c, -s), half.x), (Vec2::new(-c, s), half.x), (Vec2::new(-s, -c), half.y)]
				.into_iter()
				.enumerate()
		{
			for j in 0..6 {
				let seed = site.seed.wrapping_add(i as u32 * 10 + j);
				if SeededHash::new(seed).unit(4) < 0.22 {
					continue;
				}
				let center = point(
					hall.center + out * (offset + 5.7) + out.perp() * (j as f32 - 2.5) * 9.5,
					hall.pad.height,
				);
				if let Some(plot) = verge(center, out, seed, &site, ground, works, occupied) {
					plots.push(plot);
				}
			}
		}
		works.streets.push(DistrictSite(site, SettlementCell::Liminal(plots)));
	}
}

fn verge(
	center: Vec3,
	out: Vec2,
	seed: u32,
	site: &QuarterSite,
	ground: &mut impl SiteGround,
	works: &mut Works,
	occupied: &mut Vec<Strip>,
) -> Option<MarketPlot> {
	let p = center.xz();
	let bounds = Strip { p, dir: out.perp(), half: Vec2::splat(4.6) };
	if occupied.iter().any(|b| b.hits(bounds)) || (height(ground, p)? - center.y).abs() > 3. {
		return None;
	}
	let yaw = out.x.atan2(out.y);
	let pad = PadPlan::building_skirt(
		p,
		Vec2::splat(4.3),
		yaw,
		center.y,
		PadParams { berm: 0., ease: 3., round: 0.5 },
	);
	if ground.hydro_overlaps(&pad) {
		return None;
	}
	works.forms.extend(pad.forms);
	works.clearings.push(Rect::from_center_size(p, Vec2::splat(10.)));
	occupied.push(bounds);
	Some(MarketPlot::Verge(Verge { at: center - point(site.center, site.pad.height), yaw, seed }))
}
