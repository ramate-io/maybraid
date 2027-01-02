use super::*;
use std::fmt::Write;
use terrain_layer_model::OnTerrain;

type Ground = OnTerrain<durham::Durham>;

fn discovery() -> hcsg::HcsgStorage {
	use durham::{
		mesh_assets, playable_world_cell_layout, terrain::host::TerrainCoverage, TerrainConfig,
		TerrainStampConfigs, WatershedConfigs, WORLD_FINE_HALF_EXTENT_CELLS,
	};
	use hcsg::universal_bounds;
	let world = crate::RichmondConfig::world_defaults();
	let storage = hcsg::HcsgStorage::default();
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
	storage.seed(world.development_config(), universal_bounds());
	storage.seed(world.urbanization_selection(), universal_bounds());
	storage.seed(crate::AuthoredDevelopments::default(), universal_bounds());
	storage
}

fn real(seed: u32) -> Option<City> {
	let storage = discovery();
	let mut cx = GenerationContext::new(&storage);
	let mut g = GroundCells::<Ground>::generate(
		&mut cx,
		crate::column_bounds(three_markets::reservation()),
	);
	plan(seed, &mut g)
}

fn pts(p: &[Vec2]) -> String {
	p.iter()
		.map(|p| format!("[{:.1},{:.1}]", p.x, p.y))
		.collect::<Vec<_>>()
		.join(",")
}
fn pts3(p: &[Vec3]) -> String {
	p.iter()
		.map(|p| format!("[{:.2},{:.2},{:.2}]", p.x, p.y, p.z))
		.collect::<Vec<_>>()
		.join(",")
}
fn quad(s: Strip) -> String {
	pts(&[(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
		.map(|(a, b)| s.p + s.dir * s.half.x * a + s.dir.perp() * s.half.y * b))
}
fn label(k: QuarterKind) -> String {
	match k {
		QuarterKind::Housing(Housing::Works(b)) => b.name().into(),
		QuarterKind::Housing(h) => format!("{h:?}"),
		k => format!("{k:?}"),
	}
}

fn dump(c: &City) -> String {
	let mut o = String::new();
	let (n, hs) = c.site.samples();
	let _ = write!(
		o,
		"{{\"seed\":{},\"pattern\":\"{:?}\",\"center\":[{},{}],\"n\":{n},\"terrain\":[{}],",
		c.seed,
		c.pattern,
		center().x,
		center().y,
		hs.iter().map(|h| format!("{h:.0}")).collect::<Vec<_>>().join(",")
	);
	let _ = write!(o, "\"wet\":[{}],", pts(&c.site.wet_points().collect::<Vec<_>>()));
	let list = |v: Vec<String>| v.join(",");
	let _ = write!(
		o,
		"\"terraces\":[{}],",
		list(
			c.terraces
				.iter()
				.map(|t| format!("{{\"q\":[{}],\"y\":{:.1}}}", quad(t.strip()), t.level))
				.collect()
		)
	);
	let _ = write!(o, "\"plots\":[{}],", list(c.plots.iter().map(|p| format!("{{\"k\":\"{}\",\"z\":\"{:?}\",\"q\":[{}],\"c\":[{:.1},{:.1},{:.1}],\"yaw\":{:.3}}}", label(p.kind), p.zone, quad(p.strip()), p.center.x, p.level, p.center.y, p.yaw)).collect()));
	let _ = write!(
		o,
		"\"roads\":[{}],",
		list(
			c.roads
				.iter()
				.map(|r| format!(
					"{{\"k\":\"{:?}\",\"h\":{},\"p\":[{}]}}",
					r.class,
					r.class.half(),
					pts3(&r.path)
				))
				.collect()
		)
	);
	let _ = write!(
		o,
		"\"works\":[{}],",
		list(
			c.works
				.iter()
				.map(|w| format!(
					"{{\"k\":\"{}\",\"h\":{},\"p\":[{}]}}",
					w.name,
					w.half,
					pts(&w.outline)
				))
				.collect()
		)
	);
	let _ = write!(
		o,
		"\"lots\":[{}],",
		list(
			c.lots
				.iter()
				.map(|l| format!(
					"{{\"k\":\"{:?}\",\"q\":[{}]}}",
					l.kind,
					quad(Strip { p: l.center, dir: turn(l.yaw, Vec2::X), half: l.half })
				))
				.collect()
		)
	);
	let _ = write!(
		o,
		"\"walks\":{{{}}},",
		list(c.walks.iter().map(|(k, w)| format!("\"{k}\":[{}]", pts3(w))).collect())
	);
	let _ = write!(
		o,
		"\"views\":{{{}}},",
		list(
			c.views
				.iter()
				.map(|(k, a, b)| format!("\"{k}\":[{}]", pts3(&[*a, *b])))
				.collect()
		)
	);
	let _ = write!(o, "\"crossings\":[{}]}}", pts3(&c.crossings));
	o
}

#[test]
#[ignore = "writes plan data for review maps"]
fn export_plans() -> anyhow::Result<()> {
	let dir = std::env::var("MERIDIAN_EXPORT")?;
	let seeds = std::env::var("MERIDIAN_SEEDS").unwrap_or("42,7".into());
	for s in seeds.split(',') {
		let seed: u32 = s.parse()?;
		match real(seed) {
			Some(c) => {
				eprintln!(
					"seed {seed}: {:?} plots {} roads {} works {} lots {}",
					c.pattern,
					c.plots.len(),
					c.roads.len(),
					c.works.len(),
					c.lots.len()
				);
				std::fs::write(format!("{dir}/plan-{seed}.json"), dump(&c))?;
			}
			None => eprintln!("seed {seed}: no plan"),
		}
	}
	Ok(())
}

struct Slope;
impl SiteGround for Slope {
	fn height_at(&mut self, x: f32, z: f32) -> Option<f32> {
		let d = vec2(x, z) - center();
		Some(400. - 0.02 * d.x + 0.015 * d.y)
	}
	fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
		false
	}
}

fn sloped(seed: u32) -> anyhow::Result<City> {
	plan(seed, &mut Slope).ok_or_else(|| anyhow::anyhow!("no plan for seed {seed}"))
}

fn count(c: &City, f: impl Fn(&Plot) -> bool) -> usize {
	c.plots.iter().filter(|p| f(p)).count()
}

fn has(c: &City, b: WorksBlock) -> bool {
	c.plots.iter().any(|p| {
		p.block()
			.is_some_and(|k| std::mem::discriminant(&k) == std::mem::discriminant(&b))
	})
}

#[test]
fn plans_hold_every_required_part_without_overlap() -> anyhow::Result<()> {
	for seed in [0, 1, 2, 3, 42, 43] {
		let c = sloped(seed)?;
		assert_eq!(c.plots[0].block(), Some(WorksBlock::Vault));
		for b in [
			WorksBlock::Assembly,
			WorksBlock::Yard,
			WorksBlock::Interchange,
			WorksBlock::Cistern,
			WorksBlock::Terrace(1),
			WorksBlock::Court(1),
			WorksBlock::Market,
			WorksBlock::Offices(1),
			WorksBlock::Foundry,
			WorksBlock::Workshops,
			WorksBlock::Suburb,
		] {
			assert!(has(&c, b), "seed {seed} lacks {b:?}");
		}
		for k in [QuarterKind::Bourse, QuarterKind::IronHall, QuarterKind::Fold] {
			assert!(count(&c, |p| p.kind == k) > 0, "seed {seed} lacks {k:?}");
		}
		assert!(c.poles.len() >= 3);
		for (i, a) in c.plots.iter().enumerate() {
			let s = a.strip();
			let s = Strip { half: s.half - 0.1, ..s };
			assert!(!c.launch.hits(s), "seed {seed}: {:?} in the launch corridor", a.kind);
			for b in &c.plots[i + 1..] {
				assert!(!s.hits(b.strip()), "seed {seed}: {:?} overlaps {:?}", a.kind, b.kind);
			}
			if a.block() == Some(WorksBlock::Cistern) {
				continue;
			}
			for w in c.works.iter().filter(|w| w.name == "Freight cut" || w.name == "Supply arcade")
			{
				assert!(
					!s.hits(Strip::between(w.outline[0], w.outline[1], w.half - 0.5)),
					"seed {seed}: {:?} under {}",
					a.kind,
					w.name
				);
			}
		}
		for w in c.works.iter().filter(|w| w.name != "Launch corridor") {
			for [a, b] in w.outline.array_windows() {
				assert!(
					!c.launch.hits(Strip::between(*a, *b, 1.)),
					"seed {seed}: {} crosses the launch corridor",
					w.name
				);
			}
		}
		for name in ["Freight cut", "Footbridge", "Supply arcade", "Reservoir", "Boundary wall"] {
			assert!(c.works.iter().any(|w| w.name == name), "seed {seed} lacks {name}");
		}
	}
	Ok(())
}

#[test]
fn seeds_choose_between_dense_and_distributed_plans() -> anyhow::Result<()> {
	let dense = sloped(42)?;
	let spread = sloped(43)?;
	assert_eq!(dense.pattern, Pattern::Spine);
	assert_eq!(spread.pattern, Pattern::Constellation);
	assert!(dense.plots.len() > spread.plots.len());
	let levels = |c: &City| {
		let mut l: Vec<i32> = c.terraces.iter().map(|t| (t.level * 10.) as i32).collect();
		l.dedup();
		l.len()
	};
	assert_eq!(levels(&dense), 1);
	assert!(levels(&spread) >= 3);
	// The dense street abuts its neighbours.
	let touching = dense
		.plots
		.iter()
		.filter(|a| {
			dense.plots.iter().any(|b| {
				a.seed != b.seed
					&& Strip { half: a.strip().half + 0.3, ..a.strip() }.hits(b.strip())
			})
		})
		.count();
	assert!(touching >= 10, "only {touching} abutting plots");
	// Heights fall away from the centres.
	let lofts = |near: bool| {
		let v: Vec<f32> = dense
			.plots
			.iter()
			.filter(|p| (p.zone == Zone::Workers) == near)
			.filter_map(|p| match p.block() {
				Some(WorksBlock::Terrace(n) | WorksBlock::Court(n)) => Some(f32::from(n)),
				_ => None,
			})
			.collect();
		v.iter().sum::<f32>() / v.len().max(1) as f32
	};
	assert!(lofts(true) > lofts(false) + 0.5);
	Ok(())
}

#[test]
fn supply_runs_downhill_from_reservoir_to_works_over_the_crossing() -> anyhow::Result<()> {
	for seed in [42, 43] {
		let c = sloped(seed)?;
		for [a, b] in c.supply.array_windows() {
			assert!(b.y <= a.y + 0.01);
		}
		let x = c.crossings[0];
		assert!(c.supply.array_windows().any(|[a, b]| {
			let d = b.xz() - a.xz();
			let s = ((x.xz() - a.xz()).dot(d) / d.length_squared()).clamp(0., 1.);
			let p = a.lerp(*b, s);
			p.xz().distance(x.xz()) < 2. && p.y - x.y > WorksLink::BRIDGE_LIFT + 8.
		}));
		let end = c.supply[c.supply.len() - 1];
		let cistern = c
			.plots
			.iter()
			.find(|p| p.block() == Some(WorksBlock::Cistern))
			.ok_or_else(|| anyhow::anyhow!("no cistern"))?;
		assert!(end.xz().distance(cistern.center) < 10.);
		for w in &c.works {
			for s in &w.spans {
				if let WorksSpan::Arcade { piers, .. } = s {
					for (p, _) in piers.iter() {
						let foot = Strip { p: p.xz(), dir: Vec2::X, half: Vec2::ONE };
						for r in &c.roads {
							assert!(
								!Strip::between(r.a().xz(), r.b().xz(), r.class.half()).hits(foot),
								"pier in a street"
							);
						}
					}
				}
			}
		}
		for r in &c.roads {
			for [a, b] in r.path.array_windows() {
				assert!(
					(a.y - b.y).abs() <= a.xz().distance(b.xz()) * 0.135 + 0.01,
					"steep street"
				);
			}
		}
	}
	Ok(())
}

#[test]
fn cells_are_stable_and_cover_all_three_roles() -> anyhow::Result<()> {
	let a = fit::<Ground>(42, &mut Slope).ok_or_else(|| anyhow::anyhow!("no city"))?;
	let b = fit::<Ground>(42, &mut Slope).ok_or_else(|| anyhow::anyhow!("no city"))?;
	let (ca, cb) = (a.cells(), b.cells());
	assert_eq!(ca.len(), cb.len());
	let mut roles = [0; 3];
	let mut keys = std::collections::HashSet::new();
	for (x, y) in ca.iter().zip(&cb) {
		assert_eq!(x.0, y.0);
		assert_eq!(format!("{:?}", x.1), format!("{:?}", y.1));
		let role = match x.1 {
			SettlementCell::Development => 0,
			SettlementCell::Liminal(_) => 1,
			SettlementCell::Connectivity(_) => 2,
		};
		roles[role] += 1;
		assert!(keys.insert((role, x.0.seed, x.0.center.x.to_bits(), x.0.center.y.to_bits())));
	}
	assert!(roles.iter().all(|&n| n > 10), "{roles:?}");
	assert_eq!(a.anchor.cell(), three_markets::reservation());
	Ok(())
}

/// Walk a route across the assembled geometry of every nearby cell.
fn traverse(cells: &[DistrictSite], route: &[Vec3], ramps: bool) -> anyhow::Result<()> {
	use urbanization_developments::quarters::{survey::Survey, Instance};
	let mut parts: Vec<Instance> = Vec::new();
	let near = |p: Vec2, r: f32| {
		route.windows(2).any(|w| {
			let (a, b) = (w[0].xz(), w[1].xz());
			let d = b - a;
			let t = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0., 1.);
			(a + d * t).distance(p) < r
		})
	};
	for cell in cells {
		let reach = match &cell.1 {
			SettlementCell::Development => cell.0.kind.reservation().length() + 5.,
			_ => 260.,
		};
		if !near(cell.0.center, reach) {
			continue;
		}
		let tf = cell.transform();
		let mut q = cell.generate();
		if let Some(h) = q.hollow.take() {
			for id in h.rooms() {
				q.parts.extend(h.detail(id).parts);
			}
		}
		for mut p in q.parts {
			p.center = tf.transform_point(p.center) - Vec3::Y * 0.12;
			p.rotation = tf.rotation * p.rotation;
			if near(p.center.xz(), p.scale.max_element() + 3.) {
				parts.push(p);
			}
		}
	}
	let mut y = route[0].y;
	for w in route.windows(2) {
		let (a, b) = (w[0], w[1]);
		let len = a.xz().distance(b.xz());
		let sloped = (a.y - b.y).abs() > 0.3;
		if ramps && sloped {
			y = b.y;
			continue;
		}
		let o = a.midpoint(b);
		let local: Vec<Instance> = parts
			.iter()
			.filter(|p| p.center.xz().distance(o.xz()) < len * 0.5 + p.scale.max_element() + 3.)
			.map(|p| Instance { center: p.center - o, ..*p })
			.collect();
		let map = Survey::new(local);
		let n = (len / 0.1).ceil().max(1.) as usize;
		for i in 0..=n {
			let p = a.lerp(b, i as f32 / n as f32).with_y(y);
			let next = map
				.step(p - o)
				.ok_or_else(|| anyhow::anyhow!("blocked at {p:?} between {a:?} and {b:?}"))?;
			y = next.y + o.y;
		}
		anyhow::ensure!((y - b.y).abs() < 0.25, "ended at {y} instead of {b:?}");
	}
	Ok(())
}

#[test]
fn signature_walks_cross_cells_in_both_directions() -> anyhow::Result<()> {
	for seed in [42, 43] {
		let c = real(seed).ok_or_else(|| anyhow::anyhow!("no Discovery plan for {seed}"))?;
		let walks = c.walks.clone();
		let cells = c.settle::<Ground>().cells();
		for (name, route) in walks {
			if name == "outskirts" {
				continue;
			}
			let ramps = name == "freight";
			traverse(&cells, &route, ramps).map_err(|e| anyhow::anyhow!("{seed} {name}: {e}"))?;
			let back: Vec<Vec3> = route.iter().rev().copied().collect();
			traverse(&cells, &back, ramps)
				.map_err(|e| anyhow::anyhow!("{seed} {name} back: {e}"))?;
		}
	}
	Ok(())
}

#[test]
fn discovery_builds_meridian_works_only_on_request() -> anyhow::Result<()> {
	let id = Id::from_cell(three_markets::reservation());
	let storage = discovery();
	let mut cx = GenerationContext::new(&storage);
	assert!(cx.get_or_generate::<Settlement<Ground>>(id).is_none_or(|s| s.city.is_none()));
	let storage = discovery();
	let mut config = crate::RichmondConfig::world_defaults().development_config();
	config.meridian_works = Some(42);
	storage.seed(config, hcsg::universal_bounds());
	let mut cx = GenerationContext::new(&storage);
	let s = cx
		.get_or_generate::<Settlement<Ground>>(id)
		.ok_or_else(|| anyhow::anyhow!("no settlement"))?;
	assert!(s.members().count() > 100);
	Ok(())
}
