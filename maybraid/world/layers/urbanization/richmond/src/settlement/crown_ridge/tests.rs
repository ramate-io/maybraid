use super::*;
use anyhow::{anyhow, ensure, Context, Result};
use terrain_layer_model::OnTerrain;

type Ground = OnTerrain<durham::Durham>;

/// Two peaks joined by a saddle, with gullies cut into the flanks.
struct Massif;

impl SiteGround for Massif {
	fn height_at(&mut self, x: f32, z: f32) -> Option<f32> {
		let p = vec2(x, z) - center();
		let hill = |c: Vec2, h: f32, r: f32| h * (-(p - c).length_squared() / (r * r)).exp();
		let mut y = 500. + hill(vec2(-280., -80.), 110., 480.) + hill(vec2(380., -40.), 90., 380.);
		y += hill(vec2(50., -60.), 40., 300.);
		for (gx, gz, a) in
			[(-120., 260., 0.3), (-560., 120., -0.9), (120., -330., 0.2), (520., 250., -0.4)]
		{
			let d = Vec2::from_angle(a).rotate(p - vec2(gx, gz));
			y -= 26. * (-(d.x / 55.).powi(2) - (d.y / 220.).powi(4)).exp();
		}
		Some(y)
	}
	fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
		false
	}
}

fn city(seed: u32, g: &mut Massif) -> Result<City<'_, Massif>> {
	plan(seed, g).ok_or_else(|| anyhow!("no city for seed {seed}"))
}

fn length(path: &[Vec3]) -> f32 {
	path.array_windows().map(|[a, b]| a.distance(*b)).sum()
}

#[test]
fn crossing_keeps_piers_clearance_and_grades() -> Result<()> {
	for seed in [42, 43, 44] {
		let mut g = Massif;
		let c = city(seed, &mut g)?;
		let x = c.crossing.as_ref().context("crossing")?;
		let s = &x.span;
		ensure!(s.clearance() > 8., "clearance {}", s.clearance());
		ensure!(s.piers().len() >= 4);
		for pier in s.piers() {
			ensure!((pier - s.under.x).abs() - CrownSpan::PIER > 3.5, "pier on the lower route");
		}
		for [a, b] in s.stair().array_windows() {
			let run = a.xz().distance(b.xz());
			ensure!((b.y - a.y).abs() <= run * 0.5 + 0.01, "stair grade {a} -> {b}");
		}
		// The channel reaches the cistern intake.
		let baths = c.lots.iter().find(|l| l.block.form == CrownForm::Baths).context("baths")?;
		let end = x.world(x.channel.last().context("channel")?.0);
		ensure!(end.distance(baths.world(baths.block.intake())) < 0.05);
		// Both ends of the deck meet an approach at deck height.
		for e in s.crossing() {
			let e = x.world(e);
			ensure!(c.ways.iter().any(|w| w.way.path.iter().any(|p| p.distance(e) < 0.05)));
		}
	}
	Ok(())
}

#[test]
fn signature_walk_is_continuous_and_returns_independently() -> Result<()> {
	for seed in [42, 43, 44] {
		let mut g = Massif;
		let c = city(seed, &mut g)?;
		let names: Vec<_> = c.walk.iter().map(|w| w.0).collect();
		for need in
			["Stair market", "Through hall", "High crossing", "Civic summit", "Descent road"]
		{
			ensure!(names.contains(&need), "seed {seed} lacks {need}: {names:?}");
		}
		for [a, b] in c.walk.array_windows() {
			let (end, start) = (a.1[a.1.len() - 1], b.1[0]);
			ensure!(end.distance(start) < 0.05, "{} -> {}: {end} vs {start}", a.0, b.0);
		}
		let leg = |n: &str| c.walk.iter().find(|w| w.0 == n).map(|w| w.1.clone()).context("leg");
		let (up, down) = (leg("Summit road")?, leg("Descent road")?);
		let mid = down[down.len() / 2];
		ensure!(up.iter().all(|p| p.distance(mid) > 20.), "descent retraces the ascent");
		for w in &c.ways {
			let limit = if w.way.kind == WayKind::Stair { 0.75 } else { 0.2 };
			if w.name != "Doorstep" {
				ensure!(w.way.grade() < limit, "seed {seed} {} grade {}", w.name, w.way.grade());
			}
		}
	}
	Ok(())
}

#[test]
fn developments_do_not_overlap_and_stay_inside() -> Result<()> {
	let mut g = Massif;
	let c = city(42, &mut g)?;
	ensure!(c.lots.len() > 40, "only {} lots", c.lots.len());
	for (i, a) in c.lots.iter().enumerate() {
		ensure!((a.at - center()).abs().max_element() < HALF);
		let s = a.strip();
		let s = Strip { half: s.half - 0.25, ..s };
		for b in &c.lots[i + 1..] {
			ensure!(!s.hits(b.strip()), "{:?} overlaps {:?}", a.block.form, b.block.form);
		}
	}
	for w in &c.ways {
		ensure!(w.way.path.iter().all(|p| (p.xz() - center()).abs().max_element() < HALF));
	}
	for form in
		[CrownForm::Tenements, CrownForm::Townhouses, CrownForm::EastRidge, CrownForm::Orchard]
	{
		ensure!(c.lots.iter().any(|l| l.block.form == form), "missing {form:?}");
	}
	ensure!(c.centers.len() >= 3);
	Ok(())
}

#[test]
fn seeds_change_the_plan() -> Result<()> {
	let mut g = Massif;
	let core = |c: &City<Massif>| c.lots.iter().filter(|l| l.district == "Downtown").count();
	let a = city(42, &mut g)?;
	let (dense, deck, style) = (core(&a), a.crossing.as_ref().map(|x| x.at), a.style);
	let saddle = a.centers.iter().find(|c| c.0 == "Saddle market").map(|c| c.1);
	let b = city(43, &mut g)?;
	ensure!(b.variant == Variant::Twin && b.style != style);
	ensure!(core(&b) < dense);
	ensure!(b.lots.iter().filter(|l| l.block.form == CrownForm::Summit).count() == 2);
	let market = |c: &City<Massif>| c.centers.iter().find(|c| c.0 == "Saddle market").map(|c| c.1);
	let c = city(44, &mut g)?;
	ensure!(c.crossing.as_ref().map(|x| x.at) != deck || market(&c) != saddle);
	Ok(())
}

#[test]
fn settlement_is_reproducible_with_stable_keys() -> Result<()> {
	let a = fit::<Ground>(42, &mut Massif).context("fit")?;
	let b = fit::<Ground>(42, &mut Massif).context("fit")?;
	let (ca, cb) = (a.cells(), b.cells());
	ensure!(ca.len() == cb.len());
	let mut keys = std::collections::HashSet::new();
	let (mut dev, mut lim, mut con) = (0, 0, 0);
	for (x, y) in ca.iter().zip(&cb) {
		ensure!(x.0 == y.0);
		ensure!(keys.insert(x.0.seed), "duplicate key {}", x.0.seed);
		match x.1 {
			SettlementCell::Development => dev += 1,
			SettlementCell::Liminal(_) => lim += 1,
			SettlementCell::Connectivity(_) => con += 1,
		}
	}
	ensure!(dev > 40 && lim > 5 && con > 20, "{dev} {lim} {con}");
	// The crossing streams on its own, without any development nearby.
	let span = ca
		.iter()
		.find(
			|c| matches!(&c.1, SettlementCell::Connectivity(Connectivity::Crown(w)) if w.span.is_some()),
		)
		.context("span cell")?;
	let q = span.generate();
	ensure!(!q.ramps.is_empty() && !q.parts.is_empty());
	let (d, r) = span.demand(span.transform().translation);
	ensure!(d < r);
	Ok(())
}

#[test]
fn study_is_opt_in() {
	let authored = crate::AuthoredDevelopments::default();
	let mut config = DevelopmentConfig::default();
	assert!(crate::developments::site::city_site(&config, &authored).is_none());
	config.crown_of_the_ridge = Some(42);
	assert_eq!(crate::developments::site::city_site(&config, &authored), Some((reservation(), 42)));
	config.three_markets = Some(7);
	assert_eq!(
		crate::developments::site::city_site(&config, &authored),
		Some((three_markets::reservation(), 7))
	);
}

fn v3(p: Vec3) -> String {
	format!("[{:.2},{:.2},{:.2}]", p.x, p.y, p.z)
}
fn v2(p: Vec2) -> String {
	format!("[{:.1},{:.1}]", p.x, p.y)
}
fn list(p: &[Vec3]) -> String {
	format!("[{}]", p.iter().map(|&p| v3(p)).collect::<Vec<_>>().join(","))
}

fn dump<G: SiteGround>(c: &City<G>) -> String {
	let mut o = vec![];
	o.push(format!(
		"\"seed\":{},\"variant\":\"{}\",\"style\":\"{:?}\"",
		c.seed,
		c.variant.name(),
		c.style
	));
	o.push(format!("\"center\":{},\"half\":{HALF}", v2(center())));
	o.push(format!(
		"\"land\":{{\"origin\":{},\"step\":{},\"n\":{},\"h\":[{}]}}",
		v2(c.land.origin),
		land::STEP,
		land::N,
		c.land.heights.iter().map(|h| format!("{h:.1}")).collect::<Vec<_>>().join(",")
	));
	let f = &c.form;
	o.push(format!(
		"\"form\":{{\"summit\":{},\"twin\":{},\"saddle\":{},\"down\":[{},{}],\"low\":{},\"relief\":{},\"ravine\":[{}]}}",
		v2(f.summit), v2(f.twin), v2(f.saddle), f.down.x, f.down.y, v2(f.low), f.relief,
		f.ravine.iter().map(|&p| v2(p)).collect::<Vec<_>>().join(",")
	));
	let lots: Vec<String> = c.lots.iter().map(|l| {
		let plan = l.plan();
		let views: Vec<String> = plan.views.iter().map(|v| format!("{{\"name\":\"{}\",\"eye\":{},\"target\":{}}}", v.name, v3(l.world(v.eye)), v3(l.world(v.target)))).collect();
		let routes: Vec<String> = plan.routes.iter().enumerate().map(|(i, r)| format!("{{\"name\":\"{}\",\"points\":{}}}", r.name, list(&l.route(i)))).collect();
		let doors: Vec<String> = plan.doors.iter().map(|d| list(&[l.world(d[0]), l.world(d[1])])).collect();
		format!("{{\"form\":\"{}\",\"district\":\"{}\",\"at\":{},\"yaw\":{},\"half\":{},\"rise\":{},\"top\":{},\"rank\":{},\"views\":[{}],\"routes\":[{}],\"doors\":[{}]}}",
			l.block.form.name(), l.district, v3(p3(l.at, l.y)), l.yaw, v2(l.block.half()), l.block.rise(), plan.top, l.block.rank, views.join(","), routes.join(","), doors.join(","))
	}).collect();
	o.push(format!("\"lots\":[{}]", lots.join(",")));
	let ways: Vec<String> = c
		.ways
		.iter()
		.map(|w| {
			format!(
				"{{\"name\":\"{}\",\"kind\":\"{:?}\",\"w\":{},\"path\":{}}}",
				w.name,
				w.way.kind,
				w.way.half_width,
				list(&w.way.path)
			)
		})
		.collect();
	o.push(format!("\"ways\":[{}]", ways.join(",")));
	let pieces: Vec<String> = c
		.pieces
		.iter()
		.map(|Piece { piece: p }| {
			format!(
				"{{\"kind\":\"{:?}\",\"at\":{},\"yaw\":{},\"half\":{}}}",
				p.kind,
				v3(p.at),
				p.yaw,
				v2(p.half)
			)
		})
		.collect();
	o.push(format!("\"pieces\":[{}]", pieces.join(",")));
	if let Some(x) = &c.crossing {
		let w = |p: Vec3| x.world(p);
		let stair: Vec<Vec3> = x.span.stair().into_iter().map(w).collect();
		let ch: Vec<Vec3> = x.channel.iter().map(|c| w(c.0)).collect();
		let aq = x.span.side * CrownSpan::OFFSET;
		let (l, y) = (x.span.half_length, x.span.deck + CrownSpan::LIFT);
		o.push(format!("\"crossing\":{{\"deck\":{},\"aqueduct\":{},\"stair\":{},\"channel\":{},\"under\":{},\"clearance\":{}}}",
			list(&x.span.crossing().map(w)), list(&[w(vec3(-l, y, aq)), w(vec3(l, y, aq))]), list(&stair), list(&ch), v3(w(vec3(x.span.under.x, x.span.under.y, 0.))), x.span.clearance()));
	}
	let walk: Vec<String> = c
		.walk
		.iter()
		.map(|(n, p)| format!("{{\"name\":\"{n}\",\"points\":{}}}", list(p)))
		.collect();
	o.push(format!("\"walk\":[{}]", walk.join(",")));
	let cs: Vec<String> = c
		.centers
		.iter()
		.map(|(n, p, w)| format!("{{\"name\":\"{n}\",\"at\":{},\"w\":{w}}}", v2(*p)))
		.collect();
	o.push(format!("\"centers\":[{}]", cs.join(",")));
	format!("{{{}}}", o.join(",\n"))
}

/// Export a plan of the real Discovery site as JSON for maps and replays:
/// `CROWN_SEED=42 CROWN_OUT=plan.json cargo test -p richmond --release export_plan -- --ignored`
#[test]
#[ignore = "exports a plan of the Discovery site"]
fn export_plan() -> Result<()> {
	use durham::{
		mesh_assets, playable_world_cell_layout, terrain::host::TerrainCoverage, TerrainConfig,
		TerrainStampConfigs, WatershedConfigs, WORLD_FINE_HALF_EXTENT_CELLS,
	};
	use lod::hcsg::{universal_bounds, HcsgStorage};
	let storage = HcsgStorage::default();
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
	let mut cx = GenerationContext::new(&storage);
	let mut ground = GroundCells::<Ground>::generate(&mut cx, crate::column_bounds(reservation()));
	let out = std::env::var("CROWN_OUT")?;
	for seed in std::env::var("CROWN_SEED")?.split(',') {
		let seed: u32 = seed.parse()?;
		let Some(c) = plan(seed, &mut ground) else {
			eprintln!("seed {seed}: no plan");
			continue;
		};
		let walk: f32 = c.walk.iter().map(|w| length(&w.1)).sum();
		eprintln!(
			"seed {seed} {:?}: {} lots, {} ways, {} pieces, walk {walk:.0} m",
			c.variant,
			c.lots.len(),
			c.ways.len(),
			c.pieces.len()
		);
		std::fs::write(format!("{out}-{seed}.json"), dump(&c))?;
		if std::env::var_os("CROWN_PROBE").is_some() {
			let walk = c.walk.clone();
			let pts: Vec<Vec3> = walk.iter().flat_map(|w| w.1.iter().copied()).collect();
			let cells = fit::<Ground>(seed, &mut ground).context("fit")?.cells();
			eprintln!("{} cells", cells.len());
			for i in Solids::gather(&cells, &pts).probe(&walk) {
				eprintln!("{i}");
			}
		}
	}
	Ok(())
}

/// Solid boxes of the composed city, for probing the walk outdoors.
struct Solids(Vec<(Vec3, bevy::math::Quat, Vec3, bool)>);

impl Solids {
	fn gather(cells: &[DistrictSite], near: &[Vec3]) -> Self {
		use urbanization_developments::quarters::{CrownRamp, Form};
		let mut out = vec![];
		for cell in cells {
			let t = cell.transform();
			let reach = if matches!(cell.1, SettlementCell::Development) { 70. } else { 260. };
			if !near.iter().any(|p| p.xz().distance(t.translation.xz()) < reach) {
				continue;
			}
			let q = cell.generate();
			for p in &q.parts {
				if CrownRamp::carries(&q, p) {
					continue;
				}
				let (half, round) = match p.form {
					Form::Block
						if p.scale.max_element() >= 0.32 && p.scale.min_element() >= 0.06 =>
					{
						(p.scale * 0.5, false)
					}
					Form::Frustum(1000) => (vec3(p.scale.x, p.scale.y * 0.5, p.scale.x), true),
					_ => continue,
				};
				out.push((
					t.transform_point(p.center),
					(t.rotation * p.rotation).inverse(),
					half,
					round,
				));
			}
			for r in &q.ramps {
				let (a, b) = (t.transform_point(r.a), t.transform_point(r.b));
				let d = b - a;
				let dir = d.normalize_or(Vec3::Z);
				let right = Vec3::Y.cross(dir).normalize_or(Vec3::X);
				let up = dir.cross(right);
				let rot = bevy::math::Quat::from_mat3(&bevy::math::Mat3::from_cols(right, up, dir));
				out.push((
					a.midpoint(b) - up * 0.15,
					rot.inverse(),
					vec3(r.width * 0.5, 0.15, d.length() * 0.5),
					false,
				));
			}
		}
		Self(out)
	}
	fn inside(&self, p: Vec3) -> bool {
		self.0.iter().any(|&(c, inv, h, round)| {
			if (c - p).abs().max_element() > h.max_element() * 1.8 {
				return false;
			}
			let l = inv * (p - c);
			if round {
				l.y.abs() < h.y && l.xz().length() < h.x
			} else {
				l.abs().cmple(h).all()
			}
		})
	}
	/// Report stretches of the walk that are blocked or unsupported.
	fn probe(&self, walk: &[(&'static str, Vec<Vec3>)]) -> Vec<String> {
		let mut out = vec![];
		for (name, path) in walk {
			if *name == "Through hall" {
				continue;
			}
			let mut last = Vec3::splat(f32::MAX);
			for [a, b] in path.array_windows().copied() {
				let n = (a.distance(b) / 0.5).ceil().max(1.) as usize;
				for i in 0..n {
					let p = a.lerp(b, (i as f32 + 0.5) / n as f32) + Vec3::Y * 0.12;
					if p.distance(last) < 4. {
						continue;
					}
					let blocked = [0.7, 1.2, 1.7].iter().any(|&h| self.inside(p + Vec3::Y * h));
					let held = (0..16).any(|k| self.inside(p + Vec3::Y * (0.4 - k as f32 * 0.08)));
					if blocked || !held {
						out.push(format!(
							"{name}: {} at {p}",
							if blocked { "blocked" } else { "unsupported" }
						));
						last = p;
					}
				}
			}
		}
		out
	}
}

#[test]
fn composed_city_supports_the_walk() -> Result<()> {
	let mut g = Massif;
	let walk = city(42, &mut g)?.walk.clone();
	let pts: Vec<Vec3> = walk.iter().flat_map(|w| w.1.iter().copied()).collect();
	let cells = fit::<Ground>(42, &mut Massif).context("fit")?.cells();
	let issues = Solids::gather(&cells, &pts).probe(&walk);
	ensure!(issues.is_empty(), "{}", issues.join("\n"));
	Ok(())
}
