use super::*;
use anyhow::{ensure, Context};
use std::fmt::Write;

type Ground = terrain_layer_model::OnTerrain<durham::Durham>;

/// Rolling ground falling gently to the east.
struct Shelf {
	wet: bool,
}
impl SiteGround for Shelf {
	fn height_at(&mut self, x: f32, z: f32) -> Option<f32> {
		let d = Vec2::new(x, z) - center();
		Some(500. - 0.025 * d.x + 6. * (d.x / 170.).sin() * (d.y / 210.).cos())
	}
	fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
		self.wet
	}
}

fn city(seed: u32) -> anyhow::Result<Fitted> {
	compose(seed, &mut Shelf { wet: false }).with_context(|| format!("no city for {seed}"))
}

fn discovery() -> lod::hcsg::HcsgStorage {
	use durham::{
		mesh_assets, playable_world_cell_layout, terrain::host::TerrainCoverage, TerrainConfig,
		TerrainStampConfigs, WatershedConfigs, WORLD_FINE_HALF_EXTENT_CELLS,
	};
	use lod::hcsg::universal_bounds;
	let world = crate::RichmondConfig::world_defaults();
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
	storage.seed(world.development_config(), universal_bounds());
	storage.seed(world.urbanization_selection(), universal_bounds());
	storage.seed(crate::AuthoredDevelopments::default(), universal_bounds());
	storage
}

fn real(study: GardenStudy) -> anyhow::Result<Fitted> {
	let storage = discovery();
	let mut cx = GenerationContext::new(&storage);
	let mut ground = GroundCells::<Ground>::generate(&mut cx, crate::column_bounds(reservation()));
	super::study(study, &mut ground).context("no city on Discovery terrain")
}

fn count(f: &Fitted, pick: impl Fn(QuarterKind) -> bool) -> usize {
	f.lots.iter().filter(|l| pick(l.kind)).count()
}

fn sound(f: &Fitted) -> anyhow::Result<()> {
	for (i, a) in f.lots.iter().enumerate() {
		let s = grow(a.strip(), -0.1);
		for b in &f.lots[i + 1..] {
			ensure!(!s.hits(b.strip()), "{:?} overlaps {:?}", a.kind, b.kind);
		}
		for c in corners(a.strip()) {
			ensure!((c - center()).abs().max_element() < 980.);
		}
	}
	let mut keys: Vec<u32> =
		f.lots.iter().map(|l| l.seed).chain(f.cells.iter().map(|c| c.0.seed)).collect();
	let n = keys.len();
	keys.sort_unstable();
	keys.dedup();
	ensure!(keys.len() == n, "duplicate keys");
	ensure!(count(f, |k| matches!(k, QuarterKind::SpireCourt(_))) >= 2);
	ensure!(count(f, |k| matches!(k, QuarterKind::HangingCloisters(_))) >= 1);
	ensure!(matches!(
		f.lots[0].kind,
		QuarterKind::SpireCourt(SpireSite { rank: SpireRank::Principal, .. })
	));
	for q in &f.aqueducts {
		ensure!(q.windows(2).all(|w| w[1].y <= w[0].y + 1e-3), "aqueduct climbs");
		let end = q[q.len() - 1];
		ensure!(f.lots.iter().any(|l| l
			.contract
			.as_ref()
			.and_then(|c| c.inlet())
			.is_some_and(|i| l.world(i).distance(end) < 0.05)));
	}
	ensure!(!f.aqueducts.is_empty());
	for (path, _, _) in &f.roads {
		for w in path.windows(2) {
			let run = w[0].xz().distance(w[1].xz());
			ensure!((w[1].y - w[0].y).abs() <= run * 0.13 + 0.05, "steep road {w:?}");
		}
	}
	Ok(())
}

#[test]
fn cities_are_deterministic_and_sound() -> anyhow::Result<()> {
	for seed in [2, 3, 8] {
		let a = city(seed)?;
		sound(&a).with_context(|| format!("seed {seed}"))?;
		let b = city(seed)?;
		assert_eq!(a.lots.len(), b.lots.len());
		for (x, y) in a.lots.iter().zip(&b.lots) {
			assert_eq!((x.kind, x.seed, x.at, x.y), (y.kind, y.seed, y.at, y.y));
		}
		assert_eq!(a.cells.len(), b.cells.len());
		ensure!(a.lots.len() > 30, "seed {seed}: {} lots", a.lots.len());
	}
	Ok(())
}

#[test]
fn seeds_change_the_plan() -> anyhow::Result<()> {
	let (crown, hills) = (city(2)?, city(3)?);
	assert_eq!(crown.layout, Layout::Crown);
	assert_eq!(hills.layout, Layout::Hills);
	let spread = |f: &Fitted| {
		let s: Vec<Vec2> = f
			.lots
			.iter()
			.filter(|l| {
				matches!(
					l.kind,
					QuarterKind::SpireCourt(SpireSite {
						rank: SpireRank::Principal | SpireRank::Major,
						..
					})
				)
			})
			.map(|l| l.at)
			.collect();
		s.iter().map(|p| p.distance(s[0])).fold(0., f32::max)
	};
	ensure!(spread(&hills) > 300., "hills spread {}", spread(&hills));
	ensure!(crown.lots[0].at.distance(hills.lots[0].at) > 100.);
	Ok(())
}

#[test]
fn the_core_sustains_its_temples() -> anyhow::Result<()> {
	let f = city(2)?;
	for kind in Precinct::ALL {
		ensure!(
			count(&f, |k| matches!(k, QuarterKind::Garth(p) if p.kind == kind)) > 0,
			"missing {kind:?}"
		);
	}
	ensure!(count(&f, |k| matches!(k, QuarterKind::Housing(Housing::Medina(_)))) > 0);
	// Developments in the core abut one another.
	let core: Vec<_> = f.lots.iter().filter(|l| l.at.distance(f.lots[0].at) < 150.).collect();
	let tight = core
		.iter()
		.filter(|a| core.iter().any(|b| a.seed != b.seed && grow(a.strip(), 1.5).hits(b.strip())))
		.count();
	ensure!(tight * 2 >= core.len(), "{tight} of {} abut", core.len());
	for kind in
		[GarthPlotKind::Square, GarthPlotKind::Orchard, GarthPlotKind::Shrine, GarthPlotKind::Grove]
	{
		ensure!(f.plots.iter().any(|p| p.0 == kind), "missing {kind:?}");
	}
	Ok(())
}

#[test]
fn one_settlement_owns_all_three_roles() -> anyhow::Result<()> {
	let s = fit::<Ground>(GardenStudy::City(2), &mut Shelf { wet: false }).context("fit")?;
	let cells = s.cells();
	let n = |f: fn(&SettlementCell) -> bool| cells.iter().filter(|c| f(&c.1)).count();
	ensure!(n(|c| matches!(c, SettlementCell::Development)) > 30);
	ensure!(n(|c| matches!(c, SettlementCell::Liminal(_))) > 5);
	ensure!(n(|c| matches!(c, SettlementCell::Connectivity(_))) > 10);
	ensure!(cells.iter().any(|c| matches!(
		&c.1,
		SettlementCell::Connectivity(Connectivity::Garth(GarthWorks::Crossing { .. }))
	)));
	for c in &cells {
		if !matches!(c.1, SettlementCell::Development) {
			ensure!(c.skyline_reach().is_none());
		}
	}
	assert_eq!(s.anchor.cell(), reservation());
	Ok(())
}

#[test]
fn water_vetoes_and_studies_parse() -> anyhow::Result<()> {
	ensure!(compose(3, &mut Shelf { wet: true }).is_none());
	assert_eq!("12".parse::<GardenStudy>()?, GardenStudy::City(12));
	assert_eq!("spire:4".parse::<GardenStudy>()?, GardenStudy::Spire(4));
	assert_eq!("cloister:5".parse::<GardenStudy>()?, GardenStudy::Cloister(5));
	let alone = study(GardenStudy::Cloister(5), &mut Shelf { wet: false }).context("alone")?;
	assert_eq!(alone.lots.len(), 1);
	Ok(())
}

/// Every shared bridge meets an upper threshold at both ends.
#[test]
fn bridges_join_upper_thresholds() -> anyhow::Result<()> {
	for seed in [2, 3] {
		let f = city(seed)?;
		let gates: Vec<Vec3> =
			f.lots.iter().filter_map(|l| l.gate(GateRole::Upper)).map(|g| g.0).collect();
		for c in &f.cells {
			if let SettlementCell::Connectivity(Connectivity::Garth(GarthWorks::Crossing {
				path,
				..
			})) = &c.1
			{
				let o = point(c.0.center, c.0.pad.height);
				for end in [path[0] + o, path[path.len() - 1] + o] {
					ensure!(gates.iter().any(|g| g.distance(end) < 0.05), "loose bridge end {end}");
				}
			}
		}
		for name in ["approach", "ascent", "return", "gate", "aqueduct"] {
			let w = f.walks.iter().find(|w| w.0 == name).with_context(|| name.to_string())?;
			ensure!(w.1.len() > 3, "{name}");
			for s in w.1.windows(2) {
				ensure!((s[1].y - s[0].y).abs() < 12., "{name} jumps {s:?}");
			}
		}
	}
	Ok(())
}

#[test]
fn discovery_shelf_holds_both_layouts() -> anyhow::Result<()> {
	for seed in [4, 3] {
		let f = real(GardenStudy::City(seed))?;
		sound(&f).with_context(|| format!("seed {seed}"))?;
	}
	Ok(())
}

/// The composed ground stays beneath the full width of the paving.
#[test]
fn roads_ride_on_the_composed_ground() -> anyhow::Result<()> {
	let storage = discovery();
	let mut cx = GenerationContext::new(&storage);
	let mut ground = GroundCells::<Ground>::generate(&mut cx, crate::column_bounds(reservation()));
	let f = compose(4, &mut ground).context("plan")?;
	let s = fit::<Ground>(GardenStudy::City(4), &mut ground).context("fit")?;
	let pads = Settlement::<Ground>::merge_pads(reservation(), [&s]);
	let (mut all, mut buried) = (0, 0);
	for (path, half, _) in &f.roads {
		for w in path.windows(2) {
			let side = (w[1] - w[0]).xz().normalize_or_zero().perp() * *half;
			let p = w[0].lerp(w[1], 0.5);
			let mut worst = f32::NEG_INFINITY;
			for q in [p.xz() - side, p.xz(), p.xz() + side] {
				let raw = ground.height_at(q.x, q.y).context("ground")?;
				worst = worst.max(pads.modify_elevation(raw, q.x, q.y) - p.y);
			}
			ensure!(worst < 0.5, "road at {p} lies {worst} m under the ground");
			all += 1;
			buried += usize::from(worst > 0.12);
		}
	}
	ensure!(buried * 100 < all, "{buried} of {all} road reaches lie under the ground");
	Ok(())
}

/// Walk the recorded routes over the assembled geometry of the core.
fn survey_walks(f: &Fitted) -> anyhow::Result<()> {
	use urbanization_developments::quarters::{survey::Survey, Instance};
	let heart = f.lots[0].at;
	let o = point(heart, f.lots[0].y);
	let mut parts: Vec<Instance> = vec![];
	let mut add = |site: DistrictSite| {
		let t = site.transform();
		let shift = t.translation - o - Vec3::Y * 0.12;
		let q = site.generate();
		for mut p in q.parts {
			p.center = t.rotation * p.center + shift;
			p.rotation = t.rotation * p.rotation;
			if p.center.xz().length() < 260. {
				parts.push(p);
			}
		}
	};
	for l in f.lots.iter().filter(|l| l.at.distance(heart) < 240.) {
		add(DistrictSite(
			QuarterSite {
				kind: l.kind,
				center: l.at,
				yaw: l.yaw,
				pad: PadPlan { height: l.y, forms: vec![] },
				seed: l.seed,
			},
			SettlementCell::Development,
		));
	}
	for c in f.cells.iter().filter(|c| c.0.center.distance(heart) < 260.) {
		add(c.clone());
	}
	let s = Survey::new(parts);
	let mut errors = vec![];
	for (name, walk) in &f.walks {
		if *name == "aqueduct" {
			continue;
		}
		let walk: Vec<Vec3> = walk.iter().map(|p| *p - o).collect();
		let from = if *name == "approach" {
			walk.iter().rposition(|p| p.y.abs() >= 0.01).map_or(0, |i| i + 1)
		} else {
			0
		};
		let walk = &walk[from..];
		let mut at = walk[0];
		'w: for w in walk.windows(2) {
			let n = (w[0].distance(w[1]) / 0.1).ceil().max(1.) as usize;
			for i in 0..=n {
				let p = w[0].lerp(w[1], i as f32 / n as f32).with_y(at.y);
				match s.step(p) {
					Some(q) => at = q,
					None => {
						errors.push(format!(
							"{name}: blocked at {p} on {w:?}: {:?}",
							s.obstruction(p)
						));
						break 'w;
					}
				}
			}
		}
	}
	ensure!(errors.is_empty(), "{}", errors.join("\n"));
	Ok(())
}

#[test]
fn signature_walks_cross_the_assembled_core() -> anyhow::Result<()> {
	for seed in [2, 3, 4, 5] {
		survey_walks(&city(seed)?).with_context(|| format!("seed {seed}"))?;
	}
	Ok(())
}

fn label(k: QuarterKind) -> String {
	match k {
		QuarterKind::SpireCourt(s) => format!("SpireCourt-{:?}", s.rank),
		QuarterKind::HangingCloisters(_) => "HangingCloisters".into(),
		QuarterKind::Garth(p) => format!("{:?}", p.kind),
		QuarterKind::Housing(Housing::Medina(_)) => "Medina".into(),
		QuarterKind::Housing(Housing::Alley(_)) => "Alley".into(),
		QuarterKind::Housing(h) => format!("{h:?}"),
		k => format!("{k:?}"),
	}
}

fn pts(p: &[Vec3]) -> String {
	let v: Vec<String> = p.iter().map(|p| format!("[{:.2},{:.2},{:.2}]", p.x, p.y, p.z)).collect();
	format!("[{}]", v.join(","))
}

/// Writes the plan as JSON for maps and replay scripts.
/// `GARDEN_DUMP=dir GARDEN_STUDY=2 cargo test -p richmond dump_plan -- --ignored`
#[test]
#[ignore = "writes a plan dump for review"]
fn dump_plan() -> anyhow::Result<()> {
	let dir = std::env::var("GARDEN_DUMP")?;
	for name in std::env::var("GARDEN_STUDY")?.split(',') {
		let f = real(name.parse()?)?;
		let mut o =
			format!("{{\"layout\":\"{:?}\",\"center\":[{},{}],", f.layout, center().x, center().y);
		let lots: Vec<String> = f
			.lots
			.iter()
			.map(|l| {
				let c: Vec<String> = corners(l.strip()).iter().map(|c| format!("[{:.1},{:.1}]", c.x, c.y)).collect();
				let crown = l.contract.as_ref().map_or(15., |c| c.crown);
				let q = if l.kind.garth() && !matches!(l.kind, QuarterKind::Garth(_)) {
					urbanization_developments::quarters::Quarter::generate(l.kind, l.seed).views
				} else {
					vec![]
				};
				let views: Vec<String> = q.iter().map(|v| format!("[\"{}\",{}]", v.name, pts(&[l.world(v.eye), l.world(v.target)]))).collect();
				format!("{{\"kind\":\"{}\",\"desc\":\"{:?}\",\"seed\":{},\"at\":[{:.2},{:.2},{:.2}],\"yaw\":{:.4},\"crown\":{:.1},\"c\":[{}],\"views\":[{}]}}", label(l.kind), l.kind, l.seed, l.at.x, l.y, l.at.y, l.yaw, crown, c.join(","), views.join(","))
			})
			.collect();
		write!(o, "\"lots\":[{}],", lots.join(","))?;
		let roads: Vec<String> = f
			.roads
			.iter()
			.map(|(p, h, s)| format!("{{\"w\":{h},\"s\":\"{s:?}\",\"p\":{}}}", pts(p)))
			.collect();
		write!(o, "\"roads\":[{}],", roads.join(","))?;
		let mut works = vec![];
		let (mut lim, mut con) = (0, 0);
		for c in &f.cells {
			let o3 = point(c.0.center, c.0.pad.height);
			match &c.1 {
				SettlementCell::Liminal(_) => lim += 1,
				SettlementCell::Connectivity(Connectivity::Garth(w)) => {
					con += 1;
					let k = match w {
						GarthWorks::Crossing { .. } => "bridge",
						GarthWorks::Rill { .. } => "rill",
						GarthWorks::Aqueduct { .. } => "aqueduct",
						_ => continue,
					};
					let p: Vec<Vec3> = w.path().iter().map(|p| *p + o3).collect();
					works.push(format!("{{\"k\":\"{k}\",\"p\":{}}}", pts(&p)));
				}
				_ => {}
			}
		}
		write!(o, "\"works\":[{}],\"liminal\":{lim},\"connectivity\":{con},", works.join(","))?;
		let plots: Vec<String> = f
			.plots
			.iter()
			.map(|(k, at, yaw, h)| {
				let c: Vec<String> = corners(rect(at.xz(), *yaw, *h))
					.iter()
					.map(|c| format!("[{:.1},{:.1}]", c.x, c.y))
					.collect();
				format!("{{\"k\":\"{k:?}\",\"y\":{:.1},\"c\":[{}]}}", at.y, c.join(","))
			})
			.collect();
		write!(o, "\"plots\":[{}],", plots.join(","))?;
		let marks: Vec<String> =
			f.marks.iter().map(|m| format!("[\"{}\",{}]", m.name, pts(&[m.at]))).collect();
		write!(o, "\"marks\":[{}],", marks.join(","))?;
		let walks: Vec<String> =
			f.walks.iter().map(|(n, p)| format!("\"{n}\":{}", pts(p))).collect();
		write!(o, "\"walks\":{{{}}}}}", walks.join(","))?;
		std::fs::write(format!("{dir}/{}.json", name.replace(':', "-")), o)?;
	}
	Ok(())
}
