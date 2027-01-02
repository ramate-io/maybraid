//! One water-worn stone on an open end of the market. Local -Z faces
//! the street. Both mesh resolutions and the walk survey use this cut.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverHouse {
	pub room: HollowRoom,
	pub street: Vec3,
	pub center: Vec3,
	pub yaw: f32,
}

const A: f32 = 3.12;
const B: f32 = 2.72;
const REACH: f32 = 12.8;
const SILL: u32 = wood(0x8c5434);
const FRAME: u32 = alloy(0x275557);
const EDGE: u32 = brass(0xcd9850);
const DUSK: u32 = Finish::Window.tint(0x29464e);

impl RiverHouse {
	pub const HALF: Vec3 = v(7.5, 6.5, 6.);
	pub const OFFSET: Vec3 = v(0., 2., 0.);

	/// Negative in solid rock, positive in air. All dimensions in metres.
	pub fn field(p: Vec3) -> f32 {
		let y = p.y - 2.12;
		let a = v((p.x + 0.124 * y) / 6.24, y / 5.78, (p.z - 0.08 * p.x) / 5.15);
		// Broad asymmetric shoulders and just a few shallow flats. Keep
		// the grain in the surface shader, out of the geometry samples.
		let r = a.abs();
		let shell = 4.9 * (r.dot(r * v(r.x.sqrt(), r.y.sqrt(), r.z.sqrt())) - 1.) / 2.5
			+ 0.12 * (0.83 * p.x + 0.43 * p.z + 0.26 * p.y).sin()
			+ 0.08 * (1.11 * p.z - 0.67 * p.y).cos();
		let chamber = rounded(p - v(0., 2.85, 0.), v(3.39, 3.06, 2.99), 0.61);
		let entrance = rounded(p - v(0., 1.09, -3.95), v(2.61, 1.39, 2.34), 0.48);
		let window = rounded(p - v(-0.26, 4.22, -3.95), v(2.57, 0.96, 2.34), 0.83);
		let port = (p.y - 4.27).hypot(p.z - 0.38) - 0.83;
		let air = chamber.min(entrance).min(window).min(port.max(2. - p.x));
		// Ease the outer lip of each cut over 40 cm so grazing edges
		// stay rounded even on the lower resolution surface net.
		let lip = (0.4 - (shell + air).abs()).max(0.);
		shell.max(-air) + lip * lip / 1.6
	}

	pub fn point(self, x: f32, y: f32, z: f32) -> Vec3 {
		self.center + Quat::from_rotation_y(self.yaw) * v(x, y, z)
	}
}

fn rounded(p: Vec3, half: Vec3, r: f32) -> f32 {
	let q = p.abs() - half + Vec3::splat(r);
	q.max(Vec3::ZERO).length() + q.max_element().min(0.) - r
}

// A single free-standing landmark. Search outward from the convex hull of
// the street graph. Keep the round shoulders out of rear courts and stairs.
fn fit(
	q: &Quarter,
	market: &OldCityMarket,
	ground: &mut impl SiteGround,
	seed: u32,
	shrine: Option<Vec2>,
) -> Option<RiverHouse> {
	let plan = q.hollow.as_ref()?;
	let mut best = None;
	let mut cost = f32::INFINITY;
	let hash = SeededHash::new(seed);
	'search: for i in 0..32 {
		let angle = TAU * i as f32 / 32.;
		let dir = vec2(angle.sin(), angle.cos());
		let n = market
			.nodes
			.iter()
			.max_by(|a, b| a.position.dot(dir).total_cmp(&b.position.dot(dir)))?;
		let start = n.position;
		let at = start + dir * REACH;
		let level = n.elevation + crate::MARKET_PLATFORM_HEIGHT;
		if shrine.is_some_and(|p| p.distance(at) < 17. || lanes::distance(p, start, at) < 11.)
			|| plan.homes.iter().any(|h| {
				h.at.xz().distance(at) < 11.4 || lanes::distance(h.at.xz(), start, at) < 5.1
			}) || plan.under_deck(at, 7.)
			|| (0..=9).any(|j| plan.under_deck(start + dir * j as f32, 1.77))
		{
			continue;
		}
		if let Some(w) = q.waterfront {
			if lanes::distance(at, w.start.xz(), w.origin.xz()) < 10.
				|| lanes::distance(w.origin.xz(), start, at) < 16.
				|| lanes::distance(w.start.xz(), start, at) < 4.
			{
				continue;
			}
		}
		let mut low = f32::INFINITY;
		let mut high = f32::NEG_INFINITY;
		let mut floor = level;
		for x in -4i32..=4 {
			for z in -4i32..=4 {
				if x * x + z * z > 18 {
					continue;
				}
				let p = at + dir.perp() * x as f32 * 1.59 + dir * z as f32 * 1.28;
				let Some(h) = ground.height_at(p.x, p.y) else { continue 'search };
				if ground.water_surface_at(p.x, p.y).is_some() {
					continue 'search;
				}
				low = low.min(h);
				high = high.max(h);
				if x.abs() <= 2 && z <= 2 {
					floor = floor.max(h + 0.28)
				}
			}
		}
		// Recess the belly in the slope while keeping both rooms dry.
		if floor - low > 2.78 || high - floor > 1.3 {
			continue;
		}
		for t in 4..=15 {
			let d = t as f32 * 0.5;
			for x in [-1., 0., 1.] {
				let p = start + dir * d + dir.perp() * x;
				let Some(h) = ground.height_at(p.x, p.y) else { continue 'search };
				if ground.water_surface_at(p.x, p.y).is_some() {
					continue 'search;
				}
				if d < 2.5 && h > level - 0.04 {
					continue 'search;
				}
				floor = floor.max(h + 0.14);
			}
		}
		if floor - level > 1.76 || floor - low > 2.85 {
			continue;
		}
		let score = hash.unit(9540 + i) * 1.1 + (floor - level) * 0.37 + (high - low) * 0.22;
		if score < cost {
			cost = score;
			best = Some(RiverHouse {
				room: HollowRoom(plan.homes.len() as u8),
				street: v(start.x, level, start.y),
				center: v(at.x, floor, at.y),
				yaw: angle,
			});
		}
	}
	best
}

pub(in crate::quarters) fn attach(
	q: &mut Quarter,
	market: &OldCityMarket,
	ground: &mut impl SiteGround,
	seed: u32,
	shrine: Option<Vec2>,
) {
	let Some(site) = fit(q, market, ground, seed, shrine) else { return };
	let clear = |p: &Vec3| {
		p.xz().distance(site.center.xz()) > 8.3
			&& lanes::distance(p.xz(), site.street.xz(), site.center.xz()) > 3.6
	};
	q.trees.retain(clear);
	q.saplings.retain(clear);
	let h = Home {
		at: site.center,
		yaw: site.yaw,
		a: A,
		b: B,
		side: 1.,
		court: 0.,
		raised: false,
		loft_count: None,
		bridge: None,
		alley: None,
		style: None,
	};
	let mut plan = q.hollow.take().unwrap();
	let mut homes = plan.homes.into_vec();
	homes.push(h);
	plan.homes = homes.into_boxed_slice();
	let k = plan.hash(site.room);
	q.section(site.center, site.yaw, |q| {
		approach(q, site.center.y - site.street.y);
		shell(q, h, k);
		views(q, site.center.y - site.street.y);
	});
	q.hollow = Some(plan);
	q.river_house = Some(site);
}

fn approach(q: &mut Quarter, rise: f32) {
	let n = (rise / 0.17).ceil().max(1.) as usize;
	// The steps start beyond the existing 1.55 m junction. The upper
	// landing runs right through the cut to the timber floor.
	q.block(
		v(0., -rise - 0.24, 1.49 - REACH),
		v(2.56, 0.48, 1.54),
		Finish::StreetFlags.tint(0xb29776),
	);
	for i in 0..n {
		let top = rise * ((i + 1) as f32 / n as f32 - 1.);
		let z = 2.26 - REACH + (i as f32 + 0.5) * 0.42;
		q.block(v(0., top - 0.49, z), v(2.65, 0.98, 0.42), ashlar(0xb59c81));
	}
	let start = 2.26 - REACH + n as f32 * 0.42;
	let end = -4.74;
	q.block(
		v(0., -1.54, (start + end) * 0.5),
		v(2.66, 3.08, end - start),
		Finish::StreetFlags.tint(0xb59a79),
	);
	q.block(v(0., -0.19, (-B + end) * 0.5), v(5.18, 0.38, -B - end), SILL);
	for s in [-1., 1.] {
		q.block(v(s * 1.32, -0.04, (start + end) * 0.5), v(0.13, 0.22, end - start), FRAME);
		for z in [start + 0.16, end - 0.16] {
			q.cylinder(v(s * 1.31, 0.25, z), 0.115, 0.6, INK);
			q.cylinder(v(s * 1.31, 0.52, z), 0.097, 0.17, AMBER);
			q.cylinder(v(s * 1.31, 0.621, z), 0.12, 0.042, EDGE);
		}
	}
}

fn shell(q: &mut Quarter, h: Home, k: SeededHash) {
	let stone = if k.unit(313) < 0.5 { 0x8c8990 } else { 0xa49381 };
	q.instance(
		Form::RiverHouse,
		RiverHouse::OFFSET,
		RiverHouse::HALF,
		Quat::IDENTITY,
		Finish::RiverBoulder.tint(stone),
	);
	q.block(v(0., 0.017, 0.), v(6.76, 0.034, 2. * B), wood(0x855438));
	q.block(v(0., 0.017, B + 0.15), v(6.74, 0.034, 0.3), SILL);
	house::stair(q, h, FLOOR, true);
	for s in [-1., 1.] {
		// Deep, splayed returns at the entry. Recess the screens and
		// work counters well inside the outer surface of the stone.
		let x = s * 1.85;
		q.block(v(x, 0.49, -B - 0.34), v(1.39, 0.98, 0.66), REED);
		q.block(v(x, 1.01, -B - 0.34), v(1.49, 0.10, 0.74), SILL);
		q.block(v(x, 1.72, -B), v(1.45, 1.4, 0.14), DUSK);
		for i in -2..=2 {
			q.block(v(x + i as f32 * 0.253, 1.74, -B - 0.11), v(0.053, 1.39, 0.095), FRAME);
		}
		q.block(v(1.06 * s, 1.18, -B - 0.09), v(0.15, 2.36, 0.25), DARK);
		q.block(v(1.06 * s, 1.17, -B - 0.23), v(0.042, 2.34, 0.035), EDGE);
		for z in [-4.16, -3.85] {
			q.block(v(s * 2.47, 1.21, z), v(0.11, 2.07, 0.087), FRAME);
		}
	}
	q.block(v(0., 2.37, -B - 0.11), v(4.85, 0.22, 0.36), DARK);
	q.block(v(0., 2.281, -B - 0.31), v(2.09, 0.043, 0.038), AMBER);
	q.block(v(0., 2.35, -4.05), v(4.6, 0.12, 0.42), FRAME);
	q.block(v(0., 2.32, -4.28), v(4.31, 0.046, 0.055), EDGE);
	for i in [-1., 1.] {
		q.cylinder(v(1.84 * i, 2., -4.1), 0.021, 0.69, DARK);
		q.cylinder(v(1.84 * i, 1.74, -4.1), 0.124, 0.37, AMBER);
		for y in [1.545, 1.94] {
			q.cylinder(v(1.84 * i, y, -4.1), 0.16, 0.06, EDGE);
		}
	}
	// The lookout stays open in the middle. A copper rail is set back
	// from the lip so the cut reveals the thickness of the river stone.
	q.block(v(-0.26, 3.31, -3.56), v(4.11, 0.10, 1.58), SILL);
	for y in [3.43, 3.94, 5.13] {
		q.block(v(-0.26, y, -3.31), v(4.52, 0.085, 0.12), if y < 4. { EDGE } else { FRAME });
	}
	for i in -3i32..=3 {
		let x = -0.26 + 0.62 * i as f32;
		q.block(v(x, 3.68, -3.31), v(0.045, 0.57, 0.052), FRAME);
		if i.abs() >= 2 {
			q.block(v(x, 4.23, -3.31), v(0.077, 1.82, 0.15), FRAME);
			q.block(v(x, 4.22, -3.4), v(0.028, 1.84, 0.028), EDGE);
		}
	}
	for s in [-1., 1.] {
		q.block(v(-0.26 + s * 1.85, 4.21, -3.24), v(1.13, 1.68, 0.065), DUSK);
	}
	let rot = Quat::from_rotation_z(FRAC_PI_2);
	for x in [3.54, 4.22] {
		q.torus(v(x, 4.27, 0.38), 0.79, 0.065, rot, EDGE);
	}
	q.block(v(3.61, 4.27, 0.38), v(0.11, 0.06, 1.62), FRAME);
	q.light(v(0., 1.83, -3.82), 0xffbf7b, 420., 5.2);
	q.light(v(-1., 4.83, -2.52), 0xffce91, 310., 5.);
}
const REED: u32 = Finish::RiverGravel.tint(0xb19a77);

fn views(q: &mut Quarter, rise: f32) {
	if q.waterfront.is_some_and(|w| w.wet) {
		q.view("river-stone", v(6.7, 3.76, -12.9), v(0., 2.9, -0.4), 0.96);
	}
	q.view("stone-orbit", v(10.12, 9.36, -7.42), v(0., 2.56, 0.), 1.01);
	q.view("stone-street", v(0., 1.62 - rise, -REACH), v(0., 3.06, -0.62), 1.1);
	q.view("stone-sill", v(-1.17, 1.62, -6.3), v(0.32, 1.38, -2.12), 1.35);
	q.view("stone-shop", v(0., 1.65, -2.24), v(-1.35, 1.45, 0.92), 1.43);
	q.view("stone-loft", v(-0.67, FLOOR + 1.62, -2.24), v(-1.58, FLOOR + 1.12, 1.73), 1.53);
	q.view("stone-out", v(-0.68, FLOOR + 1.62, 0.9), v(-0.24, FLOOR + 1.19, -3.), 1.27);
	q.view("stone-court", v(-15., 15., 7.), v(0., 2., -6.), 1.05);
}
