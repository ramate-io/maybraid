//! A second street under the last two shops. Its datum is either a surveyed
//! waterline or the floor of a covered spring house above undisturbed ground.
use super::*;
mod landing;
mod works;
const TREAD: f32 = 0.36;
const STREET: f32 = 3.6;
const STONE: u32 = ashlar(0x967762);
const TIDE: u32 = basalt(0x415152);
const TILE: u32 = glaze(0x266361);
const BRONZE: u32 = alloy(0x916744);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waterfront {
	/// Market junction in quarter coordinates.
	pub start: Vec3,
	/// Lower street, at the landward edge. Local +Z points out of town.
	pub origin: Vec3,
	pub yaw: f32,
	/// Only true where the outer landing meets measured open water.
	pub wet: bool,
	hand: f32,
	twin: bool,
	bottom: f32,
	reach: f32,
	crest: f32,
}
impl Waterfront {
	fn point(self, x: f32, y: f32, z: f32) -> Vec3 {
		self.origin + Quat::from_rotation_y(self.yaw) * v(x, y, z)
	}
	fn start_y(self) -> f32 {
		self.start.y - self.origin.y
	}
	fn up(self) -> f32 {
		self.crest - self.start_y()
	}
	fn down(self) -> f32 {
		self.crest - STREET
	}
	fn run(h: f32) -> f32 {
		(h / 0.175).ceil() * TREAD
	}
	fn pier(self, s: f32) -> bool {
		self.wet && (self.twin || s != self.hand)
	}
	fn length(self) -> f32 {
		self.origin.xz().distance(self.start.xz())
	}
	fn clear(self, point: Vec3) -> bool {
		let p = Quat::from_rotation_y(-self.yaw) * (point - self.origin);
		(p.x.abs() > 14. || !(-3.5..self.reach + 4.).contains(&p.z))
			&& lanes::distance(point.xz(), self.start.xz(), self.origin.xz()) > 4.
	}
}

pub(in crate::quarters) fn attach(
	q: &mut Quarter,
	market: &OldCityMarket,
	ground: &mut impl SiteGround,
	seed: u32,
	shrine: Option<Vec2>,
) {
	let hash = SeededHash::new(seed);
	let Some(w) = fit(q.hollow.as_ref().unwrap(), market, ground, hash, shrine) else { return };
	q.trees.retain(|&p| w.clear(p));
	q.saplings.retain(|&p| w.clear(p));
	// A spring grove follows the outer stairs. Keep the intake clear.
	if !w.wet {
		for (x, z) in [(-15., 3.), (15., 9.), (-11., 16.), (12., -1.), (-13., 10.), (8., 15.)] {
			let mut root = w.point(x, 0., z);
			if let Some(h) = ground.height_at(root.x, root.z) {
				if ground.water_surface_at(root.x, root.z).is_none()
					&& q.trees.iter().chain(&q.saplings).all(|t| t.xz().distance(root.xz()) > 3.)
				{
					root.y = h;
					if x.abs() > 14. {
						q.trees.push(root);
					} else {
						q.saplings.push(root);
					}
				}
			}
		}
	}
	q.section(w.origin, w.yaw, |q| {
		landing::build(q, w);
		works::build(q, w);
		views(q, w);
	});
	// Register both ends as normal shops so they share the same room selection,
	// trade, furnishing, upper door and bridge code as the old hillside.
	let mut plan = q.hollow.take().unwrap();
	let mut homes = plan.homes.into_vec();
	let first = homes.len();
	let z = 5.52 + 0.51 * hash.unit(4100);
	for (i, s) in [-1., 1.].into_iter().enumerate() {
		let b = 2.15 + 0.36 * hash.unit(4101 + i as u32);
		q.section(w.origin, w.yaw, |q| works::screens(q, s, z, b));
		homes.push(Home {
			at: w.point((2.12 + b) * s, STREET, z),
			yaw: w.yaw + s * FRAC_PI_2,
			style: None,
			a: 2.48,
			b,
			side: s * w.hand,
			court: 0.,
			raised: false,
			loft_count: None,
			bridge: Some(HollowRoom((first + 1 - i) as u8)),
			alley: None,
		});
	}
	plan.homes = homes.into_boxed_slice();
	let [a, b] = [first, first + 1].map(|i| {
		let id = HollowRoom(i as u8);
		let h = plan.home(id);
		q.section(h.at, h.yaw, |q| house::build(q, h, plan.hash(id), plan.trade(id), market));
		h.front()
	});
	lanes::span(q, a, b, 0., 0., true, hash.unit(4103));
	q.hollow = Some(plan);
	q.waterfront = Some(w);
}

fn fit(
	plan: &HollowPlan,
	market: &OldCityMarket,
	ground: &mut impl SiteGround,
	hash: SeededHash,
	shrine: Option<Vec2>,
) -> Option<Waterfront> {
	let mut best: Option<Waterfront> = None;
	let mut score = f32::INFINITY;
	let mut obstacles = Vec::with_capacity(76);
	for i in 0..32 {
		let yaw = TAU * i as f32 / 32.;
		let dir = vec2(yaw.sin(), yaw.cos());
		let right = vec2(dir.y, -dir.x);
		// Outward from a supporting line of the street graph. This cannot
		// cross another street, though a rear court or shrine can project out.
		let n = market
			.nodes
			.iter()
			.max_by(|a, b| a.position.dot(dir).total_cmp(&b.position.dot(dir)))?;
		let p = n.position;
		let start = v(p.x, n.elevation + crate::MARKET_PLATFORM_HEIGHT, p.y);
		let end = p + dir * 45.;
		if shrine.is_some_and(|x| lanes::distance(x, p, end) < 11.5)
			|| plan.homes.iter().any(|h| lanes::distance(h.at.xz(), p, end) < 4.95)
			|| (0..=16).any(|j| plan.under_deck(p + dir * j as f32, 1.85))
		{
			continue;
		}
		// Try a compact spring house, then look farther down this axis
		// for a genuine channel. Avoid surveying an entire strip of dry land.
		'sites: for j in 0..=12 {
			let wet = j != 0;
			if !wet && best.is_some_and(|w| w.wet) {
				continue;
			}
			let d = if wet { 14. + 2. * j as f32 } else { 14. + 3. * hash.unit(4106) };
			let at = |x: f32, z: f32| p + dir * (d + z) + right * x;
			let reach = if wet { 15. + 3. * hash.unit(4107) } else { 12. };
			let mut level = f32::NEG_INFINITY;
			if wet {
				let mut lowest = f32::INFINITY;
				for (x, z) in
					[(0., 7.), (0., 3.5), (-8., 3.), (8., 3.), (-5., reach), (5., reach), (0., 12.)]
				{
					let a = at(x, z);
					let Some(y) = ground.water_surface_at(a.x, a.y) else { continue 'sites };
					level = level.max(y);
					lowest = lowest.min(y);
					if level - lowest > 0.3 {
						continue 'sites;
					}
				}
			}
			let mut high = f32::NEG_INFINITY;
			let mut low = f32::INFINITY;
			for x in -6..=6 {
				for z in 0..=9 {
					let a = at(1.77 * x as f32, reach * z as f32 / 9.);
					let Some(h) = ground.height_at(a.x, a.y) else { continue 'sites };
					high = high.max(h);
					low = low.min(h);
					if !wet && ground.water_surface_at(a.x, a.y).is_some() {
						continue 'sites;
					}
				}
			}
			let floor = (level + 0.88).max(high + 0.28);
			if (wet && floor - level > 1.4) || floor - low > 13. {
				continue;
			}
			let o = at(0., 0.);
			let mut w = Waterfront {
				start,
				origin: v(o.x, floor, o.y),
				yaw,
				wet,
				hand: if hash.unit(4105) < 0.5 { -1. } else { 1. },
				twin: wet && hash.unit(4110) > 0.42,
				bottom: low - floor - 0.55,
				reach,
				crest: STREET.max(start.y - floor),
			};
			// The market can be in a hollow behind a natural levee. Fit the
			// shortest pair of stair flights that clears the crest, leaving a
			// level walk in between. Never punch through the bank.
			obstacles.clear();
			for k in 4..(d * 2.) as i32 {
				let t = k as f32 * 0.5;
				let mut h = f32::NEG_INFINITY;
				for x in [-1., 0., 1.] {
					let a = at(x, t - d);
					let Some(y) = ground.height_at(a.x, a.y) else { continue 'sites };
					h = h.max(y - floor + 0.08);
				}
				w.crest = w.crest.max(h);
				obstacles.push((t, h));
			}
			let up = Waterfront::run(w.up());
			let down = Waterfront::run(w.down());
			if up + down + 2.55 > d
				|| obstacles.iter().any(|&(t, h)| {
					let y = if t < 2.25 + up && up > 0. {
						w.crest - w.up() * (1. - ((t - 2.25) / up).max(0.))
					} else if t > d - down {
						STREET + w.down() * (d - t) / down
					} else {
						w.crest
					};
					h > y
				}) {
				continue;
			}
			let cost = if wet { d * 0.25 } else { 0. }
				+ w.up() + w.down()
				+ 0.1 * (high - low)
				+ hash.unit(4200 + i) * 1.8;
			if best.is_some_and(|old| wet && !old.wet) || cost < score {
				best = Some(w);
				score = cost
			}
			if wet {
				break;
			}
		}
	}
	best
}

fn views(q: &mut Quarter, w: Waterfront) {
	let s = w.hand;
	q.view(
		if w.wet { "hollow-port" } else { "hollow-well" },
		v(-19. * s, 14., 30.),
		v(0., 3., 3.8),
		0.84,
	);
	q.view("bank", v(22. * s, 25., 47.), v(0., 2., -10.), 0.89);
	q.view("causeway", v(0., w.start_y() + 1.62, 2. - w.length()), v(0., STREET + 1.6, 5.), 1.);
	q.view(
		"arrival",
		v(0., w.crest + 1.62, -Waterfront::run(w.down()) - 1.4),
		v(0., STREET + 2.1, 5.6),
		1.05,
	);
	q.view("landing", v(-9. * s, STREET + 1.62, 1.2), v(-5. * s, 1.4, 11.), 1.14);
	q.view("quay-kitchen", v(4.7 * s, 1.62, 9.9), v(6. * s, 1.1, 5.4), 1.16);
	q.view("water-gate", v(0., 1.62, 11.), v(0., 1.03, 5.8), 1.24);
	q.view("undercroft", v(-5. * s, 1.62, 2.), v(s, 1.3, 3.), 1.12);
	q.view("low-street", v(-9. * s, 1.62, 11.), v(0., 1.7, 9.2), 1.12);
	q.view("harbor", v(2.4 * s, 2.4, 23.), v(0., 4.45, 8.), 1.02);
	q.view("hoist", v(-3.4 * s, STREET + 1.62, 9.31), v(-6.4 * s, 3.36, 12.18), 1.23);
}

#[cfg(test)]
impl Waterfront {
	pub(super) fn check(self, both: &impl Fn(Vec3, Vec3)) {
		let p = |x, y, z| self.point(x, y, z);
		let entry = p(0., STREET, 1.25);
		both(self.start, entry);
		both(entry, p(0., STREET, 9.4));
		for s in [-1., 1.] {
			let top = p(9.08 * s, STREET, 1.25);
			let foot = p(9.08 * s, 0., 11.);
			let quay = p(5.15 * s, 0., 11.);
			both(entry, top);
			both(top, foot);
			both(foot, quay);
			both(quay, p(5.15 * s, 0., 2.));
			if self.pier(s) {
				both(quay, p(5.15 * s, 0., self.reach - 0.47));
			}
		}
		for z in [2., 11.] {
			both(p(-5.15, 0., z), p(5.15, 0., z));
		}
	}
}
