use super::super::survey::Survey;
use super::*;
struct Slope;
impl SiteGround for Slope {
	fn height_at(&mut self, x: f32, z: f32) -> Option<f32> {
		Some(80. - 0.115 * x + 0.07 * z)
	}
	fn hydro_overlaps(&mut self, _: &crate::PadPlan) -> bool {
		false
	}
}

fn routes(seed: u32, tradition: MarketTradition) -> Option<[usize; 6]> {
	let (mut q, market) = Quarter::hillside_with(&mut Slope, seed, tradition)?;
	let plan = q.hollow.take().unwrap();
	let mut stats = [market.edges.len() + 1 - market.nodes.len(), plan.homes.len(), 0, 0, 0, 0];
	assert_eq!(market.stall_count(), plan.homes.len());
	let mut nearby = Vec::new();
	for id in plan.rooms() {
		let h = plan.home(id);
		q.parts.extend(plan.detail(id).parts);
		let top = h.style.map_or(FLOOR, |style| {
			let (n, rise) = style.lofts(plan.hash(id));
			match n {
				0 => 0.,
				1 => houses::EAVES,
				_ => houses::EAVES + rise,
			}
		});
		for point in [h.at, h.at + Vec3::Y * top, h.yard()] {
			nearby = plan.select(point + Vec3::Y * 1.62, &nearby);
			assert!(nearby.contains(&id) && nearby.len() <= HollowPlan::LIMIT);
		}
	}
	let map = Survey::new(q.parts);
	let line = |a: Vec3, b: Vec3| {
		let count = (a.distance(b) / 0.055).ceil().max(1.) as usize;
		let mut at = a;
		for i in 0..=count {
			let p = a.lerp(b, i as f32 / count as f32).with_y(at.y);
			at = map.step(p).unwrap_or_else(|| {
				eprintln!("seed {seed} from {a:?} to {b:?} at {p:?}");
				map.probe(p);
				panic!("unsupported step")
			});
		}
		assert!((at.y - b.y).abs() < 0.08, "seed {seed} reached {at:?} expected {b:?}");
	};
	let both = |a, b| {
		line(a, b);
		line(b, a)
	};
	for road in market.corridors() {
		let a = road.path[0];
		let b = road.path[5];
		both(v(a.x, road.levels[0], a.y), v(b.x, road.levels[5], b.y));
	}
	for id in plan.rooms() {
		let h = plan.home(id);
		let (n, rise) = h.style.map_or((1, FLOOR), |style| style.lofts(plan.hash(id)));
		stats[5] += usize::from(n);
		let ground = 0.034;
		let start = -h.b + if h.style.is_some() { 0.495 } else { 0.48 };
		let turn = h.b - 0.48;
		let foot = h.world(0., ground, start);
		let road = market
			.corridors()
			.min_by(|a, b| {
				let dist = |r: &crate::OldCityMarketCorridor| {
					r.path[2].midpoint(r.path[3]).distance(h.front().xz())
				};
				dist(a).total_cmp(&dist(b))
			})
			.unwrap();
		let mid = road.path[2].midpoint(road.path[3]);
		let outside = v(mid.x, road.levels[2], mid.y);
		both(outside, foot);
		let work = h.world(-0.67, ground, start);
		let first = if h.style.is_some() { houses::EAVES } else { FLOOR };
		let home = h.world(-0.67, first, start);
		for floor in 0..n {
			let y = first + floor as f32 * rise;
			let low = if floor == 0 { 0. } else { y - rise };
			let mid = (low + y) * 0.5;
			let path = [
				if floor == 0 { foot } else { home },
				h.world(h.a - 0.595, low.max(ground), start),
				h.world(h.a - 0.595, mid, turn),
				h.world(h.a - 1.56, mid, turn),
				h.world(h.a - 1.56, y, start),
				h.world(-0.67, y, start),
				h.world(-0.67, y, h.b - 1.41),
			];
			for pair in path.windows(2) {
				both(pair[0], pair[1]);
			}
		}
		both(foot, work);
		both(work, h.world(-0.67, ground, h.b - 0.58));
		if h.court > 0. {
			both(work, h.yard());
			stats[2] += 1;
		}
		if let Some(id) = h.bridge {
			let other = plan.home(id);
			line(home, h.world(0., FLOOR, start));
			line(h.world(0., FLOOR, start), other.world(0., FLOOR, -other.b + 0.48));
			stats[3] += 1;
		}
		if let Some(Exit::Street(b)) = h.alley {
			both(h.yard(), h.outlet());
			both(h.outlet(), b);
			stats[4] += 2;
		}
		if let Some(Exit::Court(id)) = h.alley {
			both(h.yard(), h.outlet());
			line(h.outlet(), plan.home(id).outlet());
			stats[4] += 1;
		}
	}
	stats[3] /= 2;
	stats[4] /= 2;
	let (courts, bridges, alleys) = plan.connections();
	assert_eq!(stats[2..5], [courts, bridges, alleys]);
	Some(stats)
}

#[test]
fn hollow_shops_connect_to_homes_and_courts() {
	// Seed 389 brings a rising street under a shop awning.
	for seed in [0, 1, 73, 389] {
		routes(seed, MarketTradition::Hollow).unwrap();
	}
}
#[test]
#[ignore = "Survey River Hollow across the hillside seed corpus"]
fn hollow_corpus() {
	corpus(MarketTradition::Hollow);
}

#[test]
fn mixed_shops_open_each_loft() {
	for seed in [0, 1, 73, 389] {
		routes(seed, MarketTradition::Confluence).unwrap();
	}
}

#[test]
fn confluence_keeps_the_shop_mix_and_open_lantern_streets() {
	let (old, reference) = Quarter::hillside_with(&mut Slope, 73, MarketTradition::Legacy).unwrap();
	let (new, market) = Quarter::hillside(&mut Slope, 73).unwrap();
	let poses = |m: &OldCityMarket| {
		m.buildings()
			.map(|b| (b.center_xz, b.yaw, b.footprint, b.ground_height))
			.collect::<Vec<_>>()
	};
	assert_eq!(poses(&market), poses(&reference));
	let plan = new.hollow.as_ref().unwrap();
	assert_eq!(plan.connections().1, 0);
	assert!(plan.storeys().iter().all(|&n| n > 0));
	for style in
		[houses::Style::Rain, houses::Style::Clock, houses::Style::Canal, houses::Style::Ridge]
	{
		assert!(plan.homes.iter().any(|h| h.style == Some(style)));
	}
	// These markers are unique to the original rain jars, vaults, and lamp ropes.
	for marker in [glaze(0x754636), glow(0xfe5824), glow(0xffb649), tessera(0x17444d)] {
		let count = |q: &Quarter| q.parts.iter().filter(|p| p.finish == marker).count();
		assert!(count(&old) > 0);
		assert_eq!(count(&old), count(&new), "{marker:x}");
	}
}

#[test]
#[ignore = "Walk every occupied storey in Confluence"]
fn confluence_corpus() {
	corpus(MarketTradition::Confluence);
}

fn corpus(tradition: MarketTradition) {
	let mut totals = [0usize; 6];
	std::thread::scope(|scope| {
		let workers = [0, 1, 2, 3].map(|first| {
			scope.spawn(move || {
				let mut tally = [0usize; 6];
				for seed in (first..512).step_by(4) {
					let stats = routes(seed, tradition).expect("dry test slope");
					for (t, s) in tally.iter_mut().zip(stats) {
						*t += s;
					}
				}
				tally
			})
		});
		for worker in workers {
			for (t, s) in totals.iter_mut().zip(worker.join().unwrap()) {
				*t += s;
			}
		}
	});
	eprintln!("512 hillsides. Circuits, homes, courts, bridges, alleys, lofts: {totals:?}");
	assert!(totals[2] > 0 && totals[4] > 0);
	assert_eq!(totals[3] > 0, tradition == MarketTradition::Hollow);
}
