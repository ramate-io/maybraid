use super::blocks::Layout;
use super::house::{hash, lofts};
use super::*;
use crate::quarters::survey::Survey;

const FORMS: [CanalForm; 8] = [
	CanalForm::Frontage,
	CanalForm::Court,
	CanalForm::Bridgehead,
	CanalForm::Warehouse,
	CanalForm::DyeWorks,
	CanalForm::Homes,
	CanalForm::Mews,
	CanalForm::BridgeShops,
];

fn walk(map: &Survey, path: &[Vec3], what: &str) -> anyhow::Result<()> {
	for pair in path.windows(2) {
		for (a, b) in [(pair[0], pair[1]), (pair[1], pair[0])] {
			let n = (a.distance(b) / 0.08).ceil().max(1.) as usize;
			let mut at = a;
			// On a flight, probe each tread from above as the stair tests do.
			let steep = (b.y - a.y).abs() > 0.4 * a.xz().distance(b.xz());
			for i in 0..=n {
				let on = a.lerp(b, i as f32 / n as f32);
				if steep {
					let hit =
						[0.15, 0., 0.3, -0.15].iter().find_map(|o| map.step(on + Vec3::Y * *o));
					if let Some(hit) = hit {
						anyhow::ensure!(
							(hit.y - at.y).abs() < 0.4 || i == 0,
							"{what}: jump at {hit:?}"
						);
						at = hit;
						continue;
					}
				}
				let p = on.with_y(at.y);
				at = match map.step(p) {
					Some(p) => p,
					None => {
						let why =
							std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| map.probe(p)));
						let msg = why
							.err()
							.and_then(|e| e.downcast::<String>().ok())
							.map(|s| *s)
							.unwrap_or_default();
						anyhow::bail!("{what}: {a:?} -> {b:?} blocked at {p:?} {msg}");
					}
				};
			}
			anyhow::ensure!((at.y - b.y).abs() < 0.25, "{what}: reached {at:?}, expected {b:?}");
		}
	}
	Ok(())
}

fn furnished(block: CanalBlock, seed: u32) -> anyhow::Result<(Quarter, HollowPlan)> {
	let mut q = Quarter::generate(QuarterKind::Housing(Housing::Canal(block)), seed);
	let plan = q.hollow.take().ok_or_else(|| anyhow::anyhow!("{block:?} has no rooms"))?;
	for id in plan.rooms() {
		q.parts.extend(plan.detail(id).parts);
	}
	if block.form == CanalForm::BridgeShops {
		let half = block.half();
		slab(&mut q, v(-half.x, -0.5, -half.y - 4.), v(half.x, 0., half.y), FLAGS);
	}
	Ok((q, plan))
}

fn inset(path: &[Vec3], half: Vec2) -> Vec<Vec3> {
	let lim = half - Vec2::splat(0.3);
	path.iter()
		.map(|p| v(p.x.clamp(-lim.x, lim.x), p.y, p.z.clamp(-lim.y, lim.y)))
		.collect()
}

#[test]
fn canal_blocks_keep_routes_doors_and_lofts_open() -> anyhow::Result<()> {
	let mut errors = vec![];
	for form in FORMS {
		for (seed, rank) in [(0, 3), (9, 2), (42, 1), (u32::MAX, 0), (77, 3)] {
			if let Err(e) = check_block(CanalBlock::new(form, rank), seed) {
				errors.push(e.to_string());
				break;
			}
		}
	}
	anyhow::ensure!(errors.is_empty(), "{}", errors.join("\n"));
	Ok(())
}

fn check_block(block: CanalBlock, seed: u32) -> anyhow::Result<()> {
	let what = format!("{block:?} seed {seed}");
	let (q, plan) = furnished(block, seed)?;
	let far = Housing::Canal(block).skyline(seed);
	assert!(far.hollow.is_none() && far.parts.len() < q.parts.len(), "{what}");
	for p in q.parts.iter().chain(&far.parts) {
		assert!(
			p.center.is_finite() && p.scale.min_element() > 0. && p.rotation.is_normalized(),
			"{what} {p:?}"
		);
	}
	let map = Survey::new(q.parts);
	for r in block.routes(seed) {
		walk(&map, &inset(&r, block.half()), &what)?;
	}
	for c in &q.court_walks {
		let mut c = c.to_vec();
		c.push(c[0]);
		walk(&map, &c, &what)?;
	}
	walk(&map, &block.visit(seed), &what)?;
	walk(&map, &block.through(seed), &what)?;
	let layout = Layout::new(block, seed);
	assert_eq!(layout.lots.len(), plan.rooms().count());
	for (i, lot) in layout.lots.iter().enumerate() {
		let h = lot.home;
		let (n, rise) = lofts(h, hash(seed, i));
		assert!(n >= 1, "{what}");
		let (start, turn) = (-h.b + 0.75, h.b - 0.75);
		let mut path = vec![h.world(0., 0., -h.b - 0.8), h.world(0., 0.034, start)];
		if lot.rear {
			walk(&map, &[h.world(-0.67, 0.034, start), h.world(-0.67, 0., h.b + 0.8)], &what)?;
		}
		if lot.gallery {
			walk(&map, &[h.world(0., EAVES, start), h.world(0., EAVES, -h.b - 1.)], &what)?;
		}
		for f in 0..n {
			let y = EAVES + f32::from(f) * rise;
			let low = if f == 0 { 0. } else { y - rise };
			let mid = (low + y) * 0.5;
			path.extend([
				h.world(h.a - 0.595, low.max(0.034), start),
				h.world(h.a - 0.595, mid, turn),
				h.world(h.a - 1.56, mid, turn),
				h.world(h.a - 1.56, y, start),
				h.world(-0.67, y, start),
			]);
		}
		walk(&map, &path, &what)?;
	}
	Ok(())
}

#[test]
fn stretched_frontages_fill_their_party_lines() {
	for half in [8., 10., 12., 15., 23., 30.] {
		let block = CanalBlock::new(CanalForm::Frontage, 3).with_span(half);
		for seed in 0..6 {
			let l = Layout::new(block, seed);
			let lo = l.lots.iter().map(|l| l.home.at.x - l.home.a).fold(f32::MAX, f32::min);
			let hi = l.lots.iter().map(|l| l.home.at.x + l.home.a).fold(f32::MIN, f32::max);
			assert!((lo + half).abs() < 0.01 && (hi - half).abs() < 0.01, "{half} {seed}");
			assert!(l.lots.iter().all(|l| l.rear && l.home.a >= 3.6));
			assert!(!block.through(seed).is_empty());
		}
	}
}

#[test]
fn canal_rooms_keep_stable_keys_across_reentry() -> anyhow::Result<()> {
	let block = CanalBlock::new(CanalForm::Court, 3);
	let a = block.build(5, false);
	let b = block.build(5, false);
	assert_eq!(a, b);
	let (pa, pb) = (
		a.hollow.ok_or_else(|| anyhow::anyhow!("a"))?,
		b.hollow.ok_or_else(|| anyhow::anyhow!("b"))?,
	);
	let eye = block.visit(5)[1] + Vec3::Y * 1.6;
	let first = pa.select(eye, &[]);
	assert!(!first.is_empty());
	assert!(pa.select(eye + Vec3::X * 500., &first).is_empty());
	assert_eq!(first, pb.select(eye, &[]));
	Ok(())
}

#[test]
fn spans_pounds_and_feeders_carry_walkers_both_ways() -> anyhow::Result<()> {
	let mut pieces = vec![];
	for (kind, shops, lane) in
		[(SpanKind::Stone, 0., 2.5), (SpanKind::Timber, 0., 1.4), (SpanKind::Inhabited, 9., 3.)]
	{
		pieces.push(Waterworks::Span(Span {
			a: v(-30., 0., 0.),
			b: v(30., 0., 0.),
			rise: 1.6,
			lane,
			shops,
			water: -1.,
			kind,
			seed: 3,
		}));
	}
	pieces.push(Waterworks::Pound(Pound {
		caps: [5., 0.],
		lift: 3.,
		..Pound::new(v(0., -1., -40.), v(0., -1., 40.), 12., 1., [5., 5.], 4)
	}));
	pieces.push(Waterworks::Pound(Pound {
		clear: [vec![(40., 50.)], vec![]],
		gaps: [vec![], vec![(20., 30.)]],
		fall: 1.8,
		overlap: 2.,
		..Pound::new(v(0., -1., -50.), v(0., -1., 50.), 12., 1., [5., 5.], 8)
	}));
	let feeder = Feeder {
		path: vec![v(0., 8., -60.), v(0., 7.6, 60.)],
		ground: vec![0., 0.],
		terrace: None,
		side: 1.,
		seed: 1,
		outlet: -1.,
		inlet: -1.,
		crossings: vec![60.],
	};
	assert!(feeder.fall() > 0.);
	let mut q = Quarter::default();
	let upper = Waterworks::Feeder(feeder.clone()).routes();
	Waterworks::Feeder(feeder).build(&mut q);
	slab(&mut q, v(-20., -1., -5.), v(20., 0., 5.), FLAGS);
	let map = Survey::new(q.parts.clone());
	walk(&map, &[v(-15., 0., 0.), v(15., 0., 0.)], "under feeder")?;
	for r in upper {
		walk(&map, &r, "feeder")?;
	}
	for p in pieces {
		let mut q = Quarter::default();
		p.build(&mut q);
		for r in p.routes() {
			for e in [r[0], r[r.len() - 1]] {
				slab(&mut q, e - v(1., 0.5, 1.), e + v(1., 0., 1.), FLAGS);
			}
		}
		let map = Survey::new(q.parts);
		for r in p.routes() {
			walk(&map, &r, &format!("{p:?}"))?;
		}
	}
	Ok(())
}

#[test]
fn margins_build_valid_parts() {
	use MarginKind::*;
	for kind in [Infill, DryingGreen, Reeds, Jetty, WashHouse, Wharf, Garden, Keeper, Mooring] {
		for seed in 0..3 {
			let mut q = Quarter::default();
			Margin { kind, at: Vec3::ZERO, yaw: 0.3, half: vec2(7., 8.), seed }.build(&mut q);
			assert!(!q.parts.is_empty());
			assert!(
				q.parts.iter().all(|p| p.scale.min_element() > 0. && p.center.is_finite()),
				"{kind:?}"
			);
		}
	}
}
