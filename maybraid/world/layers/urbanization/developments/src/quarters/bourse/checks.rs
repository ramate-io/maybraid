use super::super::survey::Survey;
use super::*;
use bevy_math::Vec3Swizzles;

fn routes(seed: u32, short: bool) -> usize {
	let mut q = Quarter::generate(QuarterKind::Bourse, seed);
	let p = q.overhang.unwrap();
	for w in p.rooms() {
		let room = p.detail(w);
		assert!(!room.parts.is_empty());
		q.parts.extend(room.parts);
	}
	let map = Survey::new(q.parts);
	let line = |from: Vec3, to: Vec3| {
		let steps =
			(from.xz().distance(to.xz()) / if short { 0.06 } else { 0.25 }).ceil().max(1.) as usize;
		let mut at = from;
		for i in 0..=steps {
			let step = from.lerp(to, i as f32 / steps as f32).with_y(at.y);
			at = map.step(step).unwrap_or_else(|| {
				eprintln!("site {seed} from {from:?} toward {to:?}");
				map.probe(step);
				panic!("blocked at {step:?}")
			});
		}
		assert!((to.y - at.y).abs() < 0.08, "{at:?} instead of {to:?}");
	};
	line(v(0., 0., 34.), v(0., 0., -34.));
	for side in [-1., 1.] {
		let x = WALK * side;
		line(v(0., 0., 34.), v(x, 0., 34.));
		line(v(x, 0., 34.), v(x, 0., 28.));
		for level in 0..=TOP {
			let y = H * level as f32;
			line(v(x, y, -28.5), v(x, y, 28.5));
			for s in [-1., 1.] {
				let foot = v(side * STAIR, y, s * 25.);
				let top = v(side * STAIR, y + H, s * 6.85);
				if level < TOP {
					line(foot.with_x(x), foot);
					line(foot, top);
					line(top, foot);
					line(top, top.with_x(x));
				}
			}
		}
	}
	for w in p.rooms() {
		let end = w.origin() + v(-w.sign() * (p.length(w) - 0.53), 0., 0.);
		line(w.origin().with_x(w.sign() * WALK), end);
		for point in [w.origin(), end] {
			assert!(p.select(point + Vec3::Y * 1.62, &[]).contains(&w));
		}
	}
	for level in 1..=TOP {
		for lot in 0..4 {
			if lot == p.link(level) || p.lane(level, lot) {
				let a = v(-WALK, H * level as f32, street(lot));
				line(a, a.with_x(WALK));
			}
		}
	}
	p.rooms().count()
}

#[test]
fn overhang_routes() {
	for seed in [0, 1, 73, u32::MAX] {
		routes(seed, true);
	}
}

#[test]
#[ignore = "All Overhang rooms, stair runs and crossings, seeds 0–511"]
fn overhang_corpus() {
	let mut total = 0;
	let mut crossings = std::collections::HashSet::new();
	let mut patterns = std::collections::HashSet::new();
	let short = std::env::var_os("MAYBRAID_OVERHANG_STRIDES").is_some();
	for seed in 0..512 {
		total += routes(seed, short);
		let plan = OverhangPlan(seed);
		let links = (1..=TOP).map(|level| plan.link(level)).collect::<Vec<_>>();
		assert!(links.windows(2).all(|pair| pair[0] != pair[1]));
		crossings.insert(links);
		patterns.insert(plan.rooms().collect::<Vec<_>>());
	}
	eprintln!(
		"{} footprints, {} crossing patterns and {total} occupied wings",
		patterns.len(),
		crossings.len()
	);
	assert!(crossings.len() > 150);
	assert!(patterns.len() > 400);
}
