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
fn routes(seed: u32, short: bool) -> usize {
	let mut q = Quarter::generate(QuarterKind::Halles, seed);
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
		routes(seed, true);
	}
}

#[test]
#[ignore = "Ring Hall thresholds, wells, bridges, stairs and freight routes"]
fn ring_corpus() {
	let mut n = [0; 3];
	let mut bounds = (usize::MAX, 0);
	let short = std::env::var_os("MAYBRAID_RING_STRIDES").is_some();
	for seed in 0..512 {
		n[RingPlan::new(seed).layout() as usize] += 1;
		let k = routes(seed, short);
		bounds = (bounds.0.min(k), bounds.1.max(k));
	}
	eprintln!("{n:?} layouts, {bounds:?} base instances");
	assert!(n.iter().all(|&k| k > 0));
}
