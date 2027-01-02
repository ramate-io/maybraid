//! Generate the public routes before fitting any room. The two banks
//! share canal datums but have independent back streets and trades.
use super::*;
use rooms::Trade;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Plot {
	pub x: f32,
	pub z: f32,
	pub curb: f32,
	pub top: u8,
	pub trade: Trade,
	pub mirror: bool,
	pub phase: u8,
}
impl Plot {
	pub fn facing(self) -> f32 {
		(self.curb - self.x).signum()
	}
	pub fn position(self, level: u8) -> Vec3 {
		vec3(self.x, QUAY + FLOOR * level as f32, self.z)
	}
	pub fn door(self, level: u8) -> Vec3 {
		self.position(level) + Vec3::X * self.facing() * FACE
	}
	pub fn hall(self) -> hall::Hall {
		hall::Hall {
			rise: FLOOR,
			wall: stone_face,
			base: IRON,
			dye: self.trade.pigment(),
			levels: self.top + 1,
		}
	}
}

/// A local key travels with its owning plan, never with per-room geometry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WeirFloor {
	pub(super) tower: u8,
	pub(super) level: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Route {
	Gallery,
	AlongBank,
	OverStreet,
}

/// All doorways face the centre of the front bay. The plot supplies
/// orientation and span. Each edge owns both matching portal cuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Link {
	pub route: Route,
	pub ends: [WeirFloor; 2],
}

#[derive(Debug, PartialEq)]
pub struct WeirPlan {
	pub(super) plots: [Plot; 20],
	pub(super) links: Vec<Link>,
	pub(super) streets: [f32; 2],
	pub(super) alleys: [f32; 3],
	pub(super) crossings: [f32; 5],
}

fn pick(hash: &SeededHash, key: u32, count: usize) -> usize {
	((hash.unit(key) * count as f32) as usize).min(count - 1)
}

fn shuffle<T>(values: &mut [T], hash: &SeededHash) {
	for end in (1..values.len()).rev() {
		values.swap(end, pick(hash, end as u32, end + 1));
	}
}

impl WeirPlan {
	pub const LIMIT: usize = 16;
	pub fn generate(seed: u32) -> Self {
		use Trade::*;
		let layout = SeededHash::new(seed ^ 0xd49a6842);
		let tenants = SeededHash::new(seed ^ 0x8b17dd43);
		let fit = SeededHash::new(seed ^ 0x4631ce15);
		// Each inner gap leaves room for two projecting fins and an alley.
		// Picking the middle plot last guarantees at least 28 m centre pitch.
		let head = -8. + layout.unit(0) * 2.;
		let tail = 50. + layout.unit(1) * 2.;
		let middle = head + 28. + layout.unit(2) * (tail - head - 56.);
		let canal = [head, middle, tail];
		let streets = [-39.5 - 4. * layout.unit(3), 39.5 + 4. * layout.unit(4)];
		let upstream = -64. - layout.unit(5) * 2.;
		let inner = [upstream, -36., head, middle, tail];
		let gap = 2 + pick(&layout, 6, 2);
		let alleys = [(inner[1] + head) * 0.5, (inner[gap] + inner[gap + 1]) * 0.5, 67.];
		// Some footbridges lead to a workroom, others to the lane between two houses.
		let crossings =
			[-25., head, if layout.unit(7) < 0.5 { middle } else { alleys[1] }, tail, 67.];
		let mut service = [
			Signal, Survey, Foundry, Glass, Clock, School, Joiner, Clinic, Loom, Bindery, Pottery,
			Kitchen, Tailor, Hostel,
		];
		shuffle(&mut service, &tenants);
		let mut quay = [Pump, Archive, Market, Exchange, Dye, Inn];
		if tenants.unit(36) < 0.5 {
			quay.swap(0, 1);
		}
		shuffle(&mut quay[2..], &SeededHash::new(seed ^ 0xb3518092));

		// One high crossing per service street. Snap its two plots to a
		// common datum. Spread the remaining shops over the available run.
		let returns = [pick(&layout, 8, 2), pick(&layout, 9, 2)];
		let outer: [[f32; 5]; 2] = std::array::from_fn(|bank| {
			let a = if returns[bank] == 0 {
				upstream
			} else {
				-67. + 3. * layout.unit(20 + bank as u32)
			};
			let b =
				if returns[bank] == 1 { -36. } else { -36. + 3. * layout.unit(22 + bank as u32) };
			let end = 57. + 10. * layout.unit(30 + bank as u32);
			let slack = end - b - 82.5;
			let u = layout.unit(42 + bank as u32);
			let v = layout.unit(44 + bank as u32);
			[a, b, b + 27.5 + slack * u.min(v), b + 55. + slack * u.max(v), end]
		});
		let plots = std::array::from_fn(|id| {
			let bank = id % 2;
			let row = id / 2;
			let side = streets[bank].signum();
			let key = 100 + id as u32 * 7;
			let (x, z, curb, trade) = if row < 2 {
				let x = if row == 0 { 25. + 4. * layout.unit(key) } else { 29. };
				(side * x, inner[row], streets[bank] - side * 3., service[id])
			} else if row < 5 {
				(side * CENTRE, canal[row - 2], side * 14.5, quay[id - 4])
			} else {
				let slot = row - 5;
				let z = outer[bank][slot];
				(
					streets[bank] + side * (13. + 12. * layout.unit(key + 1)),
					z,
					streets[bank] + side * 3.,
					service[id - 6],
				)
			};
			let top = if (2..5).contains(&row) {
				4 + pick(&layout, key + 2, 2)
			} else {
				3 + pick(&layout, key + 2, 3)
			};
			Plot {
				x,
				z,
				curb,
				trade,
				top: top as u8,
				mirror: fit.unit(id as u32) < 0.5,
				phase: pick(&fit, id as u32 + 32, 6) as u8,
			}
		});
		let mut plan = Self { plots, streets, alleys, crossings, links: Vec::with_capacity(7) };
		for (bank, row) in returns.into_iter().enumerate() {
			let a = row * 2 + bank;
			plan.link(Route::OverStreet, a, a + 10, 2 + pick(&layout, 52 + bank as u32, 2) as u8);
		}
		// Always cross upstream and at the middle pair. The last gallery
		// can give way to a stretch of unobstructed sky.
		let count = 2 + pick(&layout, 55, 2);
		let first_bank = pick(&layout, 56, 2);
		for row in 0..count {
			let a = 4 + row * 2;
			let level = 4 + pick(&layout, 57 + row as u32, if row == 0 { 3 } else { 2 }) as u8;
			plan.link(Route::Gallery, a, a + 1, level);
		}
		for segment in 0..2 {
			let a = 4 + segment * 2 + (first_bank + segment) % 2;
			plan.link(Route::AlongBank, a, a + 2, 1 + pick(&layout, 60 + segment as u32, 2) as u8);
		}
		plan
	}

	/// Local X of the two bank streets, which run from Z -74 to Z 70.
	pub fn streets(&self) -> [f32; 2] {
		self.streets
	}

	/// Local Z of the footbridges across the millrace.
	pub fn crossings(&self) -> [f32; 5] {
		self.crossings
	}

	/// Height of the quays and streets above the datum.
	pub const QUAY: f32 = QUAY;
	/// Lip of the highest spillway step, behind the headworks.
	pub const HEAD: Vec3 = Vec3::new(0., 8.28, -38.4);
	/// Tail of the millrace where it leaves the lower quays.
	pub const TAIL: Vec3 = Vec3::new(0., 0.08, 68.5);
	/// Half width of the millrace.
	pub const RACE: f32 = 3.5;

	fn link(&mut self, route: Route, a: usize, b: usize, level: u8) {
		for id in [a, b] {
			self.plots[id].top = self.plots[id].top.max(level);
		}
		self.links
			.push(Link { route, ends: [a, b].map(|i| WeirFloor { tower: i as u8, level }) });
	}
	pub(super) fn portal(&self, key: WeirFloor) -> bool {
		key.level == 0 || self.links.iter().any(|link| link.ends.contains(&key))
	}
	pub(super) fn plot(&self, key: WeirFloor) -> Plot {
		self.plots[key.tower as usize]
	}
	pub(super) fn ends(&self, link: Link) -> [Vec3; 2] {
		link.ends.map(|key| self.plot(key).door(key.level))
	}
	pub fn floors(&self) -> impl Iterator<Item = WeirFloor> + '_ {
		self.plots.iter().enumerate().flat_map(|(i, plot)| {
			(0..=plot.top).map(move |level| WeirFloor { tower: i as u8, level })
		})
	}
	fn distance(&self, key: WeirFloor, eye: Vec3) -> f32 {
		let plot = self.plot(key);
		let height = if plot.trade == Trade::Pump && key.level == 0 { 2. * FLOOR } else { FLOOR };
		let half = vec3(FACE, height * 0.5, 10.);
		((eye - plot.position(key.level) - Vec3::Y * half.y).abs() - half)
			.max(Vec3::ZERO)
			.length()
	}
	/// Load within 16 m, retain to 20 m. Only reuse keys from this plan.
	pub fn select(&self, eye: Vec3, previous: &[WeirFloor]) -> Vec<WeirFloor> {
		self.nearest(eye, previous, 16., 20.)
	}
	/// Keep a short lead over visual selection. A longer lens can request
	/// more detail inside the resident set, never a larger working set.
	pub fn prefetch(&self, eye: Vec3, previous: &[WeirFloor]) -> Vec<WeirFloor> {
		self.nearest(eye, previous, 24., 28.)
	}
	fn nearest(&self, eye: Vec3, previous: &[WeirFloor], enter: f32, exit: f32) -> Vec<WeirFloor> {
		let mut candidates: Vec<_> = self
			.floors()
			.filter_map(|key| {
				let d = self.distance(key, eye);
				(d <= enter || (d <= exit && previous.contains(&key))).then_some((d, key))
			})
			.collect();
		candidates.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
		candidates.into_iter().take(Self::LIMIT).map(|(_, key)| key).collect()
	}
}
