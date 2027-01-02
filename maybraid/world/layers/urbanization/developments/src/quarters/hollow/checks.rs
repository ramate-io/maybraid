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

fn routes(seed: u32, tradition: MarketTradition) -> Option<[usize; 9]> {
	routes_on(&mut Slope, seed, tradition, false)
}

fn routes_on(
	ground: &mut impl SiteGround,
	seed: u32,
	tradition: MarketTradition,
	wet: bool,
) -> Option<[usize; 9]> {
	let (mut q, market) = Quarter::hillside_with(ground, seed, tradition)?;
	if tradition == MarketTradition::Hollow {
		assert_eq!(q.waterfront.map(|w| w.wet), Some(wet), "seed {seed}");
	} else {
		assert!(q.waterfront.is_none());
	}
	let plan = q.hollow.take().unwrap();
	let mut stats =
		[market.edges.len() + 1 - market.nodes.len(), plan.homes.len(), 0, 0, 0, 0, 0, 0, 0];
	assert_eq!(
		market.stall_count()
			+ 2 * usize::from(q.waterfront.is_some())
			+ usize::from(q.river_house.is_some()),
		plan.homes.len()
	);
	let mut nearby = Vec::new();
	for id in plan.rooms() {
		let h = plan.home(id);
		q.parts.extend(plan.detail(id).parts);
		let top = h.style.map_or(FLOOR, |_| {
			let (n, rise) = h.lofts(plan.hash(id));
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
	if let Some(w) = q.waterfront {
		w.check(&both);
	}
	for road in market.corridors() {
		let a = road.path[0];
		let b = road.path[5];
		both(v(a.x, road.levels[0], a.y), v(b.x, road.levels[5], b.y));
	}
	for id in plan.rooms() {
		let h = plan.home(id);
		let (n, rise) = h.lofts(plan.hash(id));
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
		let outside = if let Some(site) = q.river_house.filter(|c| c.room == id) {
			site.street
		} else if usize::from(id.0) >= market.stall_count() {
			h.at - h.axis() * (h.b + 2.12)
		} else {
			v(mid.x, road.levels[2], mid.y)
		};
		both(outside, foot);
		let work = h.world(-0.67, ground, start);
		let first = if h.style.is_some() { houses::EAVES } else { FLOOR };
		let home = h.world(-0.67, first, start);
		let deck = if tradition == MarketTradition::Ridge {
			let roof = ridge::roof(h, plan.hash(id));
			stats[match roof {
				ridge::Roof::Flat => 6,
				ridge::Roof::Tile => 7,
				ridge::Roof::Terrace => 8,
			}] += 1;
			roof == ridge::Roof::Terrace
		} else {
			false
		};
		for floor in 0..n + u8::from(deck) {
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
			both(if h.raised { home } else { work }, h.yard());
			stats[2] += 1;
		}
		if let Some(id) = h.bridge {
			let other = plan.home(id);
			both(home, h.world(0., first, start));
			line(h.world(0., first, start), other.world(0., first, -other.b + 0.48));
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
	assert!(plan.storeys()[..3].iter().all(|&n| n > 0));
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
	let mut totals = [0usize; 9];
	std::thread::scope(|scope| {
		let workers = [0, 1, 2, 3].map(|first| {
			scope.spawn(move || {
				let mut tally = [0usize; 9];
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
	eprintln!("512 hillsides. Circuits, homes, courts, bridges, alleys, lofts: {:?}", &totals[..6]);
	if tradition == MarketTradition::Ridge {
		eprintln!("Flat, tiled and accessible wing roofs: {:?}", &totals[6..]);
		assert_eq!(totals[6..].iter().sum::<usize>(), totals[1]);
		assert!(totals[6..].iter().all(|&n| n > 0));
	}
	assert!(totals[2] > 0 && totals[4] > 0);
	assert_eq!(totals[3] > 0, tradition != MarketTradition::Confluence);
}

#[test]
fn ridge_shops_reach_their_gardens() {
	// The oblique garden exits on 361 and 375 pass a bench and planter.
	for seed in [0, 1, 2, 17, 73, 361, 375, 389] {
		routes(seed, MarketTradition::Ridge).unwrap();
	}
}

#[test]
#[ignore = "Walk every occupied East Ridge floor, garden and crossing"]
fn ridge_corpus() {
	corpus(MarketTradition::Ridge);
}

#[test]
fn ridge_keeps_legacy_lots_and_varies_the_upper_routes() {
	let mut cases = [false; 4];
	for seed in [0, 1, 2, 17, 73, 389] {
		let (old, before) =
			Quarter::hillside_with(&mut Slope, seed, MarketTradition::LegacyRidge).unwrap();
		let (new, after) =
			Quarter::hillside_with(&mut Slope, seed, MarketTradition::Ridge).unwrap();
		let poses = |p: &OldCityMarket| {
			p.buildings()
				.map(|b| (b.center_xz, b.ground_height, b.footprint, b.yaw))
				.collect::<Vec<_>>()
		};
		assert_eq!(poses(&before), poses(&after));
		assert!(old.hollow.is_none());
		assert!(new.parts.iter().any(|p| p.finish_kind() == Finish::Porcelain));
		assert!(new.parts.iter().any(|p| p.form == Form::Giwa(0)));
		let plan = new.hollow.unwrap();
		for h in &plan.homes {
			cases[0] |= !h.raised;
			cases[1] |= h.raised && h.court > 0. && h.alley.is_none();
			cases[2] |= h.raised && h.alley.is_some();
			cases[3] |= h.bridge.is_some();
			if let Some(to) = h.bridge {
				assert!(h.raised && plan.home(to).raised);
			}
		}
	}
	assert!(cases.into_iter().all(|found| found), "{cases:?}");
}

struct Bank;
impl SiteGround for Bank {
	fn height_at(&mut self, x: f32, z: f32) -> Option<f32> {
		if x > 50. {
			Some(72. - (x - 50.) * 0.08)
		} else {
			Slope.height_at(x, z)
		}
	}
	fn hydro_overlaps(&mut self, _: &crate::PadPlan) -> bool {
		false
	}
	fn water_surface_at(&mut self, x: f32, _: f32) -> Option<f32> {
		(x > 50.).then_some(74.)
	}
}
#[test]
fn hollow_uses_measured_water_and_preserves_the_old_market() {
	for seed in [0, 1, 73, 389] {
		routes_on(&mut Bank, seed, MarketTradition::Hollow, true).unwrap();
		let old = Quarter::hillside_with(&mut Bank, seed, MarketTradition::Bridges).unwrap().0;
		let new = Quarter::hillside_with(&mut Bank, seed, MarketTradition::Waterfront).unwrap().0;
		assert!(old.waterfront.is_none());
		assert!(new.parts.starts_with(&old.parts));
		assert!(new.hollow.unwrap().homes.starts_with(&old.hollow.unwrap().homes));
	}
}

#[test]
#[ignore = "Walk both streets and each occupied room on a simulated riverbank"]
fn hollow_bank_corpus() {
	std::thread::scope(|scope| {
		for first in 0..4 {
			scope.spawn(move || {
				for seed in (first..512).step_by(4) {
					routes_on(&mut Bank, seed, MarketTradition::Hollow, true).expect("test bank");
				}
			});
		}
	});
}

#[test]
fn lodges_keep_the_shop_catalog_and_exclude_bridge_doors() {
	for seed in [0, 1, 73, 389] {
		let new = Quarter::hillside_with(&mut Slope, seed, MarketTradition::Hollow).unwrap().0;
		let old = Quarter::hillside_with(&mut Slope, seed, MarketTradition::Waterfront).unwrap().0;
		assert_eq!(new.waterfront, old.waterfront);
		let before = old.hollow.unwrap();
		let mut plan = new.hollow.unwrap();
		let stone = new.river_house.unwrap();
		assert_eq!(stone.room.0 as usize, before.homes.len());
		assert_eq!(plan.homes.len(), before.homes.len() + 1);
		assert_eq!(plan.home(stone.room).at, stone.center);
		assert_eq!(new.parts.iter().filter(|p| p.form == Form::RiverHouse).count(), 1);
		plan.homes = plan.homes[..before.homes.len()].into();
		assert_eq!(plan, before);

		let core = plan.homes.len() - 2;
		plan.homes = plan.homes[..core].into();
		let lodges = lodge::select(&mut Quarter::default(), &plan);
		assert!(!lodges.is_empty() && lodges.len() < core);
		assert!(lodges.iter().all(|&id| plan.home(id).bridge.is_none()));
		for finish in [Finish::RiverRock, Finish::RiverGravel, Finish::Outcrop] {
			assert!(old.parts.iter().all(|p| p.finish_kind() != finish));
			assert!(new.parts.iter().any(|p| p.finish_kind() == finish));
		}
	}
}

#[test]
fn alley_shopfronts_and_stairs_reach_every_loft() -> anyhow::Result<()> {
	for attached in [false, true] {
		let mut counts = [0; 5];
		let mut shapes = [0usize; 2];
		for (seed, dm) in [(0, -13), (42, 0), (73, 13), (u32::MAX, 7), (1211263422, -13)] {
			let kind = if attached { Housing::Medina(dm) } else { Housing::Alley(dm) };
			let mut q = Quarter::generate(QuarterKind::Housing(kind), seed);
			let distant = kind.skyline(seed);
			assert!(distant.parts.len() < q.parts.len() && distant.hollow.is_none());
			let plan = q.hollow.take().ok_or_else(|| anyhow::anyhow!("missing alley homes"))?;
			assert_eq!(plan.rooms().count(), if attached { 24 } else { 18 });
			for (sum, n) in counts.iter_mut().zip(plan.storeys()) {
				*sum += n;
			}
			for id in plan.rooms() {
				q.parts.extend(plan.detail(id).parts);
			}
			// Upper bound of CharacterSpecies::PLAYER_SCALE_BIPEDS.
			let map = Survey::for_body(q.parts, 0.50, 2.10);
			let line = |a: Vec3, b: Vec3| -> anyhow::Result<()> {
				let steps = (a.distance(b) / 0.06).ceil().max(1.) as usize;
				let mut at = a;
				for i in 0..=steps {
					let p = a.lerp(b, i as f32 / steps as f32).with_y(at.y);
					at = map
						.step(p)
						.ok_or_else(|| anyhow::anyhow!("{seed} {a:?} to {b:?} at {p:?}"))?;
				}
				assert!((at.y - b.y).abs() < 0.08, "{seed} {at:?} to {b:?}");
				Ok(())
			};
			for id in plan.rooms() {
				let h = plan.home(id);
				let (n, rise) = h.lofts(plan.hash(id));
				let start = -h.b + 0.86;
				let turn = h.b - 0.86;
				let corner = stairs::Plan::for_home(h, plan.hash(id)) == stairs::Plan::Corner;
				shapes[usize::from(corner)] += 1;
				let end = h.at.z.signum();
				let mut at = h.at.with_z(if attached {
					medina::lane(seed, end, h.at.x)
				} else {
					Housing::LANDING * end
				});
				let mut path = vec![at];
				if !attached || (medina::fork(seed, end) && h.axis().z * end > 0.) {
					path.push(h.world(0., 0., -h.b - 1.2));
				}
				path.push(h.world(0., 0.034, start));
				for floor in 0..n {
					let y = houses::EAVES + f32::from(floor) * rise;
					let low = if floor == 0 { 0. } else { y - rise };
					let mid = (low + y) * 0.5;
					let lower = h.a - if corner { 0.82 } else { 0.76 };
					path.extend([h.world(lower, low.max(0.034), start), h.world(lower, mid, turn)]);
					if corner {
						let exit = -h.a + 1.0;
						let aisle = h.b - 2.35;
						path.extend([
							h.world(exit, y, turn),
							h.world(exit, y, aisle),
							h.world(-0.67, y, aisle),
						]);
					} else {
						path.extend([
							h.world(h.a - 2.03, mid, turn),
							h.world(h.a - 2.03, y, start),
						]);
					}
					path.push(h.world(-0.67, y, start));
				}
				for &p in &path[1..] {
					line(at, p)?;
					line(p, at)?;
					at = p;
				}
			}
			if attached {
				for end in [-1., 1.] {
					let y = if end < 0. { 0. } else { kind.rear_rise() };
					let turn = medina::turn(seed, end);
					let at = |x| v(x, y, medina::lane(seed, end, x));
					let entry = v(0., y, 35. * end);
					if medina::fork(seed, end) {
						let split = v(0., y, 23.05 * end);
						line(entry, split)?;
						for s in [-1., 1.] {
							let join = v(s * 3.6, y, 20.8 * end);
							line(split, join)?;
							line(join, at(s * 8.))?;
						}
					} else {
						line(entry, at(0.))?;
					}
					line(at(turn), v(turn, y, Housing::RAMP * end))?;
					for i in -22..22 {
						line(at(i as f32), at((i + 1) as f32))?;
					}
				}
			}
			for walk in q.court_walks {
				for i in 0..walk.len() {
					line(walk[i], walk[(i + 1) % walk.len()])?;
				}
			}
		}
		assert!(shapes.iter().all(|&n| n > 0));
		assert_eq!(counts[0], 0);
		assert!(counts[1..].iter().all(|&n| n > 0));
	}
	Ok(())
}

#[test]
fn alley_handrails_follow_both_flights_through_the_turn() -> anyhow::Result<()> {
	let q = Quarter::generate(QuarterKind::Housing(Housing::Medina(0)), 1211263422);
	let plan = q.hollow.ok_or_else(|| anyhow::anyhow!("missing medina homes"))?;
	for id in plan.rooms() {
		let h = plan.home(id);
		let shape = stairs::Plan::for_home(h, plan.hash(id));
		let mut flight = Quarter::default();
		shape.build(&mut flight, h, houses::EAVES, true, false);
		// Follow the endpoints of the sloping handrails, independently of
		// the waypoints. A walk can succeed with a completely missing rail.
		let mut rails = Vec::new();
		for p in flight.parts {
			let span = p.rotation * Vec3::Y * p.scale.y;
			if span.xz().length() > 1. && (span.y - houses::EAVES * 0.5).abs() < 0.001 {
				let start = p.center - span * 0.5;
				let above_step = start.y.rem_euclid(houses::EAVES * 0.5);
				if (0.9..=1.1).contains(&above_step) {
					rails.push((start, start + span));
				}
			}
		}
		rails.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
		assert_eq!(rails.len(), 2);
		let [(foot, turn), (joint, exit)] = [rails[0], rails[1]];
		assert!(turn.distance(joint) < 0.001);
		let direction = (turn - foot).xz().normalize().dot((exit - joint).xz().normalize());
		let expected = if shape == stairs::Plan::Corner { 0. } else { -1. };
		assert!((direction - expected).abs() < 0.001);
	}
	Ok(())
}
