use super::plan::{crossing_ok, Pattern, Use};
use super::route::{self, Graph};
use super::*;
use std::fmt::Write as _;
use terrain_layer_model::OnTerrain;

/// A gently bending river in a broad valley.
struct Valley {
	half: f32,
	grade: f32,
	wall: f32,
	dry: bool,
}

impl Default for Valley {
	fn default() -> Self {
		Self { half: 14., grade: 0.002, wall: 600., dry: false }
	}
}

impl Valley {
	fn axis(z: f32) -> f32 {
		60. * (z / 700.).sin()
	}
	fn level(&self, z: f32) -> f32 {
		100. - self.grade * z
	}
	fn off(x: f32, z: f32) -> (f32, f32) {
		let l = vec2(x, z) - reservation_center();
		(l.x - Self::axis(l.y), l.y)
	}
}

impl SiteGround for Valley {
	fn height_at(&mut self, x: f32, z: f32) -> Option<f32> {
		let (o, l) = Self::off(x, z);
		let d = o.abs() - self.half;
		let y = self.level(l);
		Some(if d < 0. { y - 3. } else { y + 0.5 + d * 0.012 + (d - self.wall).max(0.) * 0.5 })
	}
	fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
		false
	}
	fn water_surface_at(&mut self, x: f32, z: f32) -> Option<f32> {
		let (o, l) = Self::off(x, z);
		(!self.dry && o.abs() < self.half).then(|| self.level(l))
	}
}

fn city(seed: u32) -> anyhow::Result<Survey> {
	survey(seed, &mut Valley::default()).ok_or_else(|| anyhow::anyhow!("no city for seed {seed}"))
}

fn count(s: &Survey, label: &str) -> usize {
	s.works.marks.iter().filter(|m| m.label == label).count()
}

fn discovery() -> lod::hcsg::HcsgStorage {
	use durham::{
		mesh_assets, playable_world_cell_layout, terrain::host::TerrainCoverage, TerrainConfig,
		TerrainStampConfigs, WatershedConfigs, WORLD_FINE_HALF_EXTENT_CELLS,
	};
	use lod::hcsg::universal_bounds;
	let storage = lod::hcsg::HcsgStorage::default();
	storage.seed(playable_world_cell_layout(), universal_bounds());
	storage.seed(TerrainStampConfigs::default(), universal_bounds());
	storage.seed(WatershedConfigs::default(), universal_bounds());
	storage.seed(
		mesh_assets(
			TerrainConfig::new(42),
			bevy::asset::Handle::default(),
			TerrainCoverage::PlayableWorld,
			WORLD_FINE_HALF_EXTENT_CELLS,
		),
		universal_bounds(),
	);
	storage
}

fn dump(s: &Survey, ground: &mut impl SiteGround) -> String {
	let mut o = String::from("{");
	let c = reservation_center();
	let _ = write!(
		o,
		"\"center\":[{},{}],\"half\":{HALF},\"pattern\":\"{:?}\",\"seed\":{},",
		c.x, c.y, s.plan.pattern, s.plan.seed
	);
	let n = 196;
	let mut hs = vec![];
	let mut ws = vec![];
	for j in 0..n {
		for i in 0..n {
			let p = c - Vec2::splat(HALF)
				+ vec2(i as f32 + 0.5, j as f32 + 0.5) * (2. * HALF / n as f32);
			hs.push(format!("{:.1}", ground.height_at(p.x, p.y).unwrap_or(0.)));
			ws.push(if ground.water_surface_at(p.x, p.y).is_some() { "1" } else { "0" });
		}
	}
	let _ = write!(o, "\"n\":{n},\"h\":[{}],\"w\":[{}],", hs.join(","), ws.join(","));
	let list = |v: Vec<String>| format!("[{}]", v.join(","));
	let p3 = |p: &Vec3| format!("[{:.2},{:.2},{:.2}]", p.x, p.y, p.z);
	let _ = write!(
		o,
		"\"marks\":{},",
		list(
			s.works
				.marks
				.iter()
				.map(|m| format!(
					"[\"{:?}\",\"{}\",{:.1},{:.1},{:.4},{:.4},{:.1},{:.1},{:.1}]",
					m.role, m.label, m.at.x, m.at.y, m.dir.x, m.dir.y, m.half.x, m.half.y, m.level
				))
				.collect()
		)
	);
	let _ = write!(
		o,
		"\"ways\":{},",
		list(
			s.works
				.ways
				.iter()
				.map(|w| format!("[\"{}\",{}]", w.kind, list(w.path.iter().map(p3).collect())))
				.collect()
		)
	);
	let _ = write!(
		o,
		"\"places\":{},",
		list(s.works.places.iter().map(|(n, p)| format!("[\"{n}\",{}]", p3(p))).collect())
	);
	let _ = write!(
		o,
		"\"centers\":{},",
		list(
			s.plan
				.centers
				.iter()
				.map(|c| format!("[\"{}\",{:.1},{:.1}]", c.name, c.at.x, c.at.y))
				.collect()
		)
	);
	let _ = write!(
		o,
		"\"outline\":{},",
		list(s.plan.outline.iter().map(|p| format!("[{:.1},{:.1}]", p.x, p.y)).collect())
	);
	let _ = write!(
		o,
		"\"sites\":{}",
		list(
			s.works
				.sites
				.iter()
				.map(|(q, _)| format!(
					"[\"{:?}\",{},{:.2},{:.2},{:.2},{:.4}]",
					q.kind, q.seed, q.center.x, q.pad.height, q.center.y, q.yaw
				))
				.collect()
		)
	);
	let g = Graph::of(&s);
	match route::signature(s, &g) {
		Ok(legs) => {
			if std::env::var("NINE_LOCKS_PROBE").is_ok() {
				let mut all: Vec<(String, Vec<Vec3>)> =
					legs.iter().map(|l| (l.name.to_string(), l.path.clone())).collect();
				all.extend(
					s.works
						.ways
						.iter()
						.filter(|w| w.kind == "towpath")
						.map(|w| ("towpath".to_string(), w.path.clone())),
				);
				for (n, p) in all {
					let mut scene = route::Scene::new(&s, &p);
					scene.follow_slopes = n == "towpath";
					for e in scene.probe(&p) {
						eprintln!("{n}: {e}");
					}
				}
			}
			let _ = write!(
				o,
				",\"route\":{}",
				list(legs.iter().flat_map(|l| l.path.iter().map(p3)).collect())
			);
			let _ = write!(
				o,
				",\"legs\":{}",
				list(
					legs.iter()
						.map(|l| format!(
							"[\"{}\",{}]",
							l.name,
							list(l.path.iter().map(p3).collect())
						))
						.collect()
				)
			);
		}
		Err(e) => eprintln!("route: {e}"),
	}
	let visits = s.works.waterfront.iter().filter_map(|&(i, ci, b)| {
		let (cb, f, q) = route::block(s, i)?;
		let v = route::visit(s, i, ci, b).unwrap_or_else(|| {
			cb.visit(q.seed).into_iter().map(|p| f.world3(q.pad.height, p)).collect()
		});
		let r: Vec<String> = cb
			.routes(q.seed)
			.iter()
			.map(|r| list(r.iter().map(|p| p3(&f.world3(q.pad.height, *p))).collect()))
			.collect();
		Some(format!(
			"[\"{:?}\",\"{}\",{},{},{}]",
			cb.form,
			s.plan.cuts[ci].name,
			cb.rank,
			list(v.iter().map(p3).collect()),
			list(r)
		))
	});
	let _ = write!(o, ",\"visits\":{}", list(visits.collect()));
	let _ = write!(
		o,
		",\"frame\":[{},{},{},{},{},{}]",
		s.plan.f.o.x, s.plan.f.o.y, s.plan.f.axis.x, s.plan.f.axis.y, s.plan.works, s.plan.tail
	);
	o.push('}');
	o
}

#[test]
#[ignore = "writes plan dumps for review maps"]
fn dump_plans() -> anyhow::Result<()> {
	let dir = std::env::var("NINE_LOCKS_DUMP").unwrap_or_else(|_| "/tmp".into());
	let seeds = std::env::var("NINE_LOCKS_SEEDS").unwrap_or_else(|_| "2,3".into());
	let storage = discovery();
	let mut cx = GenerationContext::new(&storage);
	let mut real = GroundCells::<OnTerrain<durham::Durham>>::generate(
		&mut cx,
		crate::column_bounds(reservation()),
	);
	for seed in seeds.split(',').filter_map(|s| s.parse::<u32>().ok()) {
		let mut synth = Valley::default();
		let g: &mut dyn SiteGround =
			if std::env::var("NINE_LOCKS_SYNTH").is_ok() { &mut synth } else { &mut real };
		let mut g = Dyn(g);
		let t = std::time::Instant::now();
		let s = survey(seed, &mut g).ok_or_else(|| anyhow::anyhow!("no city {seed}"))?;
		eprintln!(
			"seed {seed} {:?} in {:?}: {} sites {} cells",
			s.plan.pattern,
			t.elapsed(),
			s.works.sites.len(),
			s.works.cells.len()
		);
		std::fs::write(format!("{dir}/plan-{seed}.json"), dump(&s, &mut g))?;
	}
	Ok(())
}

struct Dyn<'a>(&'a mut dyn SiteGround);
impl SiteGround for Dyn<'_> {
	fn height_at(&mut self, x: f32, z: f32) -> Option<f32> {
		self.0.height_at(x, z)
	}
	fn hydro_overlaps(&mut self, p: &PadPlan) -> bool {
		self.0.hydro_overlaps(p)
	}
	fn water_surface_at(&mut self, x: f32, z: f32) -> Option<f32> {
		self.0.water_surface_at(x, z)
	}
}

fn has(s: &Survey, name: &str) -> bool {
	route::place(s, name).is_some()
}

fn feeders(s: &Survey) -> Vec<Feeder> {
	s.works
		.cells
		.iter()
		.filter_map(|c| match &c.1 {
			SettlementCell::Connectivity(Connectivity::Waterworks(w)) => match w.as_ref() {
				Waterworks::Feeder(f) => Some(f.clone()),
				_ => None,
			},
			_ => None,
		})
		.collect()
}

fn check_city(s: &Survey) -> anyhow::Result<()> {
	let seed = s.plan.seed;
	assert_eq!(count(s, "Black Weir"), 1);
	assert_eq!(count(s, "Orra"), 1, "seed {seed}");
	assert_eq!(count(s, "Bourse") + count(s, "Saffron Exchange"), 1, "seed {seed}");
	for label in [
		"Frontage",
		"Court",
		"Bridgehead",
		"BridgeShops",
		"Warehouse",
		"DyeWorks",
		"Homes",
		"Inhabited bridge",
		"Raised feeder",
		"Orra head race",
		"Feeder intake",
		"Wheel basin",
	] {
		assert!(count(s, label) > 0, "seed {seed} lacks {label}");
	}
	for name in ["market", "under-feeder", "over-feeder", "bridgehead", "mill"] {
		assert!(has(s, name), "seed {seed} lacks {name}");
	}
	assert!(s.plan.centers.len() >= 3);
	let liminal = s
		.works
		.cells
		.iter()
		.filter(|c| matches!(c.1, SettlementCell::Liminal(_)))
		.count();
	let links = s
		.works
		.cells
		.iter()
		.filter(|c| matches!(c.1, SettlementCell::Connectivity(_)))
		.count();
	assert!(liminal > 5 && links > 10, "seed {seed}: {liminal} {links}");

	// Grounded developments never overlap each other or engineered water.
	let grounded: Vec<_> = s
		.works
		.sites
		.iter()
		.filter(|(q, _)| {
			!matches!(
				q.kind,
				QuarterKind::Housing(Housing::Canal(CanalBlock {
					form: CanalForm::BridgeShops,
					..
				}))
			)
		})
		.collect();
	for (i, (q, a)) in grounded.iter().enumerate() {
		for (o, b) in &grounded[i + 1..] {
			assert!(
				!grow(*a, -0.1).hits(grow(*b, -0.1)),
				"seed {seed}: {:?} overlaps {:?}",
				q.kind,
				o.kind
			);
		}
		for (water, _) in &s.works.water {
			assert!(
				!grow(*a, -0.1).hits(grow(*water, -0.1)),
				"seed {seed}: {:?} stands in water",
				q.kind
			);
		}
		// Every floor stays above the nearest water.
		let gap = |c: &super::plan::Cut| {
			let l = c.frame().local(q.center);
			vec2((l.x.abs() - c.half).max(0.), (-l.y).max(l.y - c.len()).max(0.)).length()
		};
		if let Some(c) = s.plan.cuts.iter().min_by(|x, y| gap(x).total_cmp(&gap(y))) {
			if gap(c) < 40. && q.kind != QuarterKind::BlackWeir {
				assert!(
					q.pad.height > c.level + 0.5,
					"seed {seed}: {:?} floods beside {}",
					q.kind,
					c.name
				);
			}
		}
	}
	// Reeds beside engineered water are rooted in its graded bank.
	for m in s.works.marks.iter().filter(|m| m.label == "Reeds") {
		if s.works.terrace(m.at, 0.).is_some() {
			assert!(
				s.plan.cuts.iter().any(|c| (m.level - (c.deck() - 0.8)).abs() < 0.01),
				"seed {seed}: reeds float at {:?}",
				m.at
			);
		}
	}
	// Water only falls on its way downstream.
	let main: Vec<_> = s
		.plan
		.cuts
		.iter()
		.filter(|c| !c.name.contains("basin") || c.caps[0] > 0. || c.name == "Grand basin")
		.collect();
	for w in main.windows(2) {
		assert!(
			w[1].level <= w[0].level + 0.01,
			"seed {seed}: {} rises after {}",
			w[1].name,
			w[0].name
		);
	}
	// The feeder falls from its inlet to an outlet above the wheel basin.
	let f = feeders(s);
	assert_eq!(f.len(), 1);
	assert!(f[0].fall() > 0.5 && f[0].outlet < f[0].path[1].y - 4.);
	let out = place_of(s, "feeder-outlet")?;
	let sump = s
		.plan
		.cuts
		.iter()
		.find(|c| c.name == "Wheel basin")
		.ok_or_else(|| anyhow::anyhow!("sump"))?;
	assert!(sump.strip().hits(Strip {
		p: out.xz() + s.plan.f.axis * Feeder::CASCADE,
		dir: Vec2::X,
		half: Vec2::ONE
	}));
	Ok(())
}

fn place_of(s: &Survey, n: &str) -> anyhow::Result<Vec3> {
	route::place(s, n).ok_or_else(|| anyhow::anyhow!("missing {n}"))
}

#[test]
fn both_patterns_fit_a_complete_dry_city() -> anyhow::Result<()> {
	for seed in [2, 3, 4, 5] {
		check_city(&city(seed)?)?;
	}
	Ok(())
}

#[test]
fn plans_are_deterministic_and_seeds_differ() -> anyhow::Result<()> {
	let key = |s: &Survey| {
		s.works
			.sites
			.iter()
			.map(|(q, _)| (q.kind, q.seed, q.center))
			.collect::<Vec<_>>()
	};
	let (a, b) = (city(2)?, city(2)?);
	assert_eq!(key(&a), key(&b));
	let (c, d) = (city(3)?, city(4)?);
	assert_eq!(a.plan.pattern, Pattern::Basins);
	assert_eq!(c.plan.pattern, Pattern::Riverfront);
	assert!(a.plan.island.is_some() && c.plan.island.is_none());
	assert_ne!(key(&a), key(&d));
	let bridges = |s: &Survey| s.plan.cuts.iter().map(|c| c.crossings.len()).sum::<usize>();
	assert!(bridges(&a) > bridges(&c), "{} vs {}", bridges(&a), bridges(&c));
	assert!(a.works.sites.len() > c.works.sites.len());
	// The riverfront leaves its trailing bank mostly open.
	let trailing = c.works.sites.iter().filter(|(q, _)| c.plan.trailing(q.center)).count();
	assert!(trailing * 3 < c.works.sites.len(), "{trailing} of {}", c.works.sites.len());
	Ok(())
}

#[test]
fn dense_waterfront_is_continuous() -> anyhow::Result<()> {
	let s = city(2)?;
	let (ci, _) = s.plan.market_at.ok_or_else(|| anyhow::anyhow!("no market"))?;
	let c = &s.plan.cuts[ci];
	let i = super::plan::bank_of(s.plan.civic());
	assert_eq!(c.banks[i], Use::Trade);
	let n = c.len() as usize;
	let built = (0..n)
		.filter(|&t| {
			let p = c.bank(i, t as f32, c.quay[i] + 5.).o;
			!s.works.free(Strip { p, dir: Vec2::X, half: Vec2::splat(0.2) })
		})
		.count();
	assert!(built as f32 > 0.9 * n as f32, "{built} of {n}");
	Ok(())
}

#[test]
fn impossible_crossings_are_rejected() {
	let mut dry = Valley { dry: true, ..Default::default() };
	assert!(survey(2, &mut dry).is_none());
	let mut wide = Valley { half: 70., ..Default::default() };
	assert!(survey(2, &mut wide).is_none());
	let mut gorge = Valley { wall: 20., ..Default::default() };
	assert!(survey(2, &mut gorge).is_none());
	let mut rapids = Valley { grade: 0.08, ..Default::default() };
	assert!(survey(2, &mut rapids).is_none());
	let mut ok = Valley::default();
	let c = reservation_center();
	let mut land = Land::new(&mut ok, Rect::from_center_half_size(c, Vec2::splat(HALF)));
	let river = River::trace(&mut land, c, 1300.);
	assert!(river.is_some_and(|r| crossing_ok(&r, 100., 400., &mut land).is_none()));
}

#[test]
fn signature_walk_and_feeder_connect_from_both_banks() -> anyhow::Result<()> {
	for seed in [2, 3] {
		let s = city(seed)?;
		let g = Graph::of(&s);
		let legs = route::signature(&s, &g)?;
		assert_eq!(legs.len(), 7);
		let f = s.plan.f;
		let deck = s.plan.tail + FREEBOARD;
		for e in [-1., 1.] {
			let bank = point(f.at(e * super::plan::RING_X, 90.), deck);
			for name in ["feeder-stair-north", "feeder-stair-south"] {
				let to = place_of(&s, name)?;
				let to = g
					.nodes
					.iter()
					.copied()
					.filter(|n| n.distance(to) < 2. && n.distance(to) > 1.)
					.next()
					.unwrap_or(to);
				let tow: Vec<usize> =
					(0..g.kinds.len()).filter(|&k| g.kinds[k] == "towpath").collect();
				assert!(
					g.walk(bank, to, &tow).is_some(),
					"seed {seed}: {name} unreachable from bank {e}"
				);
			}
		}
	}
	Ok(())
}

/// Walk the assembled geometry of every cell along the route, so that
/// seams between separately owned surfaces are covered too.
#[test]
fn signature_walk_is_supported_across_cell_seams() -> anyhow::Result<()> {
	let s = city(2)?;
	let g = Graph::of(&s);
	let mut paths: Vec<(String, Vec<Vec3>)> = route::signature(&s, &g)?
		.into_iter()
		.map(|l| (l.name.to_string(), l.path))
		.collect();
	paths.extend(
		s.works
			.ways
			.iter()
			.filter(|w| w.kind == "towpath" || w.kind.ends_with("bridge"))
			.map(|w| (w.kind.to_string(), w.path.clone())),
	);
	for &(i, ci, b) in s.works.waterfront.iter().step_by(3) {
		if let Some(v) = route::visit(&s, i, ci, b) {
			paths.push((format!("visit {i}"), v[..3].to_vec()));
		}
	}
	let mut errors = vec![];
	for (name, p) in paths {
		let mut scene = route::Scene::new(&s, &p);
		scene.follow_slopes = name == "towpath";
		let back: Vec<_> = p.iter().rev().copied().collect();
		for e in scene.probe(&p).into_iter().chain(scene.probe(&back)) {
			errors.push(format!("{name}: {e}"));
		}
	}
	anyhow::ensure!(errors.is_empty(), "{}", errors.join("\n"));
	Ok(())
}

#[test]
fn city_is_opt_in_and_owns_its_cells() -> anyhow::Result<()> {
	use crate::developments::site::city_site;
	let authored = crate::AuthoredDevelopments::default();
	let mut config =
		DevelopmentConfig { sites: crate::DevelopmentSites::Urbanization, ..Default::default() };
	assert!(city_site(&config, &authored).is_none());
	config.nine_locks = Some(2);
	assert_eq!(city_site(&config, &authored), Some((reservation(), 2)));
	config.three_markets = Some(42);
	assert_eq!(
		city_site(&config, &authored),
		Some((crate::settlement::three_markets::reservation(), 42))
	);

	let city = fit::<OnTerrain<durham::Durham>>(2, &mut Valley::default())
		.ok_or_else(|| anyhow::anyhow!("no city"))?;
	let cells = city.cells();
	let mut keys: Vec<_> = cells.iter().map(|c| c.0.seed).collect();
	keys.sort_unstable();
	keys.dedup();
	assert_eq!(keys.len(), cells.len());
	let area = (2. * HALF).powi(2) / 1e6;
	assert!((area - 3.84).abs() < 0.05);
	Ok(())
}

#[test]
fn discovery_reach_hosts_both_patterns() -> anyhow::Result<()> {
	let storage = discovery();
	let mut cx = GenerationContext::new(&storage);
	let mut real = GroundCells::<OnTerrain<durham::Durham>>::generate(
		&mut cx,
		crate::column_bounds(reservation()),
	);
	for seed in [2, 3] {
		let s = survey(seed, &mut real).ok_or_else(|| anyhow::anyhow!("no city {seed}"))?;
		check_city(&s)?;
	}
	Ok(())
}
