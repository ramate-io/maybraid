use super::super::survey::Survey;
use super::*;
use bevy_math::Vec3Swizzles;

// In the full walk use the preview's small strides so that a floating
// threshold or a missing landing cannot pass on the strength of its ends.
struct Path<'a> {
	map: &'a Survey,
	foot: Vec3,
	short: bool,
}
impl Path<'_> {
	fn to(&mut self, target: Vec3) {
		let start = self.foot;
		let steps = (start.xz().distance(target.xz()) / if self.short { 0.064 } else { 0.48 })
			.ceil()
			.max(1.) as usize;
		for i in 1..=steps {
			let p = start.lerp(target, i as f32 / steps as f32).with_y(self.foot.y);
			self.foot = self.map.step(p).unwrap_or_else(|| {
				self.map.probe(p);
				panic!("blocked from {start:?} toward {target:?} at {p:?}")
			});
		}
		assert!((self.foot.y - target.y).abs() < 0.095, "{:?} instead of {target:?}", self.foot);
	}
}
fn suspended_routes(seed: u32, short: bool) -> usize {
	let mut q = Quarter::ring(RingPlan::with_style(seed, RingStyle::Suspended));
	let plan = q.ring.unwrap();
	let count = q.parts.len();
	assert_eq!(plan.rooms().count(), 48);
	for room in plan.rooms() {
		let detail = plan.detail(room);
		assert!(!detail.parts.is_empty());
		assert!(plan.select(plan.position(room), &[]).contains(&room));
		q.parts.extend(detail.parts);
	}
	let map = Survey::new(q.parts);
	let path = |p: Vec3| {
		let foot = map.step(p).unwrap_or_else(|| {
			map.probe(p);
			panic!("start at {p:?}")
		});
		Path { map: &map, foot, short }
	};
	// Walk through every furnished shop from the public arcade to the freight rim.
	for room in plan.rooms() {
		let r = |radius, h| ray(room.angle(), radius, room.floor() + h);
		let mut visitor = path(r(12., 0.));
		let lift = plan.lift(room);
		visitor.to(r(13.76, 0.));
		if lift > 0. {
			visitor.to(r(14.18, 0.18));
			visitor.to(r(14.58, 0.36));
			visitor.to(r(15.04, 0.54));
		}
		visitor.to(r(17.61, lift));
		visitor.to(r(19.9, lift));
		if lift > 0. {
			visitor.to(r(20.35, 0.36));
			visitor.to(r(20.79, 0.18));
			visitor.to(r(21.2, 0.));
		}
		visitor.to(r(22.16, 0.));
	}
	for level in 0..4 {
		let y = level as f32 * H;
		// Each retained gallery fragment leads to a through shop. The
		// outer circuit always closes, including behind the four light wells.
		for i in 0..20 {
			let a = i as f32 * 18.;
			let mut outer = path(ray(a, 22.16, y));
			outer.to(ray(a + 9., 22.16, y));
			outer.to(ray(a + 18., 22.16, y));
			if !plan.gap(level, i) && !plan.gap(level, (i + 1) % 20) {
				let mut inner = path(ray(a, 12., y));
				inner.to(ray(a + 9., 12., y));
				inner.to(ray(a + 18., 12., y));
			}
		}
		if let Some(a) = plan.bridge(level) {
			let mut bridge = path(ray(a, 12., y));
			bridge.to(ray(a + 180., 12., y));
		}
		if level == 3 {
			for i in 0..4 {
				let a = i as f32 * 90.;
				let mut roof = path(ray(a, 12., y));
				roof.to(ray(a, 22.16, y));
				let mut party = path(ray(a + 34., 12., y));
				party.to(ray(a + 34., 15.23, y));
			}
		}
		if level == 0 {
			for i in 0..4 {
				let a = i as f32 * 90.;
				let mut street = path(ray(a, if i % 2 == 0 { 31. } else { 28. }, 0.));
				street.to(Vec3::ZERO);
			}
		}
		if level < 3 {
			for side in [-1., 1.] {
				let mut stair = path(ray(side * 35., 12., y));
				stair.to(ray(side * 35., 8.67, y));
				for j in 0..25 {
					stair.to(ray(side * (46.5 + 3. * j as f32), 8.67, y + 0.18 * (j + 1) as f32));
				}
				stair.to(ray(side * 130., 8.67, y + H));
				stair.to(ray(side * 130., 12., y + H));
			}
		}
	}
	count
}
#[test]
fn ring_routes() {
	for seed in [73, 0, 114, u32::MAX] {
		suspended_routes(seed, true);
	}
}

#[test]
#[ignore = "Ring Hall thresholds, wells, bridges, stairs and freight routes"]
fn ring_corpus() {
	let mut n = [0; 3];
	let mut arcade = 0;
	let mut bounds = (usize::MAX, 0);
	let short = std::env::var_os("MAYBRAID_RING_STRIDES").is_some();
	for seed in 0..512 {
		arcade += usize::from(RingPlan::new(seed).style == RingStyle::Arcade);
		n[RingPlan::with_style(seed, RingStyle::Suspended).layout() as usize] += 1;
		let k = suspended_routes(seed, short);
		arcade_routes(seed, short);
		bounds = (bounds.0.min(k), bounds.1.max(k));
	}
	assert!((1..512).contains(&arcade));
	eprintln!(
		"{arcade} Arcade defaults, {n:?} Suspended layouts, {bounds:?} Suspended base instances"
	);
	assert!(n.iter().all(|&k| k > 0));
}

#[test]
fn seeded_markets_allow_same_site_overrides() {
	for (seed, natural) in [
		(1, RingStyle::Arcade),
		(73, RingStyle::Suspended),
		(114, RingStyle::Suspended),
		(0, RingStyle::Suspended),
	] {
		let mut plan = RingPlan::new(seed);
		assert_eq!(plan.style, natural);
		let automatic = Quarter::generate(QuarterKind::Halles, seed);
		assert_eq!(automatic, Quarter::ring(plan));
		plan.style = match natural {
			RingStyle::Arcade => RingStyle::Suspended,
			RingStyle::Suspended => RingStyle::Arcade,
		};
		let other = Quarter::ring(plan);
		assert_eq!(other.ring.unwrap().seed(), seed);
		assert_ne!(automatic.parts, other.parts);
		for name in ["ring", "trading", "landing"] {
			let camera = |q: &Quarter| *q.views.iter().find(|v| v.name == name).unwrap();
			assert_eq!(camera(&automatic), camera(&other));
		}
	}
}

fn arcade_routes(seed: u32, short: bool) {
	let plan = RingPlan::with_style(seed, RingStyle::Arcade);
	let mut q = Quarter::ring(plan);
	for room in plan.rooms() {
		q.parts.extend(plan.detail(room).parts);
	}
	let map = Survey::new(q.parts);
	let path = |p: Vec3| Path {
		map: &map,
		foot: map.step(p).unwrap_or_else(|| {
			map.probe(p);
			panic!("start {p:?}")
		}),
		short,
	};
	for a in [0., 90., 180., 270.] {
		path(ray(a, 27., 0.)).to(Vec3::ZERO);
	}
	for floor in 0..3 {
		let y = floor as f32 * H;
		let mut walk = path(ray(0., 12.3, y));
		for bay in 1..=20 {
			let a = bay as f32 * 18.;
			walk.to(ray(a, 12.3, y));
			if bay % 5 != 0 {
				walk.to(ray(a, 14.3, y));
				walk.to(ray(a, 12.3, y));
			}
		}
	}
}
#[test]
fn arcade_streets_and_counter_approaches() {
	for seed in [1, 73, u32::MAX] {
		arcade_routes(seed, true);
	}
}
