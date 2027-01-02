use super::*;
use terrain_layer_model::OnTerrain;
use urbanization_developments::{cell_salt, quarters::survey::Survey, PadForm};

type Row = Settlement<OnTerrain<durham::Durham>>;

#[derive(Default)]
struct Ground {
	wet_south: bool,
	slope: f32,
}

impl SiteGround for Ground {
	fn height_at(&mut self, _: f32, z: f32) -> Option<f32> {
		Some(42. + self.slope * z)
	}

	fn hydro_overlaps(&mut self, pad: &PadPlan) -> bool {
		self.wet_south && matches!(&pad.forms[..], [PadForm::Grade { a, .. }] if a.y < 0.)
	}
}

fn fixture(kind: QuarterKind, half: f32, seed: u32) -> (DevelopmentSite, DevelopmentConfig) {
	let cell = Aabb3d::new(Vec3::ZERO, vec3(half, 1., half));
	let site = DevelopmentSite {
		cell,
		neighborhood: None,
		kind: DevelopmentKind::Quarter(kind),
		authored: None,
	};
	let config = DevelopmentConfig { seed: seed ^ cell_salt(cell), ..Default::default() };
	(site, config)
}

#[test]
fn a_row_composes_three_independent_developments_and_two_paths() -> anyhow::Result<()> {
	for kind in [QuarterKind::Bourse, QuarterKind::IronHall] {
		let (site, config) = fixture(kind, 190., 0);
		let row = Row::fit(&site, &config, &mut Ground::default());
		let replay = Row::fit(&site, &config, &mut Ground::default());
		assert_eq!(row.members().count(), 3);
		assert_eq!(row.pad_complexes().count(), 5);
		assert_eq!(row.clearings().count(), 5);
		let mut seeds = std::collections::BTreeSet::new();
		let mut parts = Vec::new();
		for (member, other) in row.members().zip(replay.members()) {
			let (
				RichmondDevelopment::Quarter { plan, .. },
				RichmondDevelopment::Quarter { plan: again, .. },
			) = (member, other)
			else {
				anyhow::bail!("unexpected development")
			};
			assert_eq!(plan, again);
			assert!(seeds.insert(plan.seed));
			let offset = vec3(plan.center.x, 0., plan.center.y);
			let mut q =
				urbanization_developments::quarters::Quarter::generate(plan.kind, plan.seed);
			if plan.center == Vec2::ZERO {
				assert_eq!(plan.kind, kind);
				assert_eq!(plan.seed, 0);
				for link in row.links.iter() {
					assert_ne!(link.development.kind(), member.kind());
					q.pave_street(link.path.map(|p| p - Vec3::Y * 42.), HALF_WIDTH);
				}
			}
			parts.extend(q.parts.into_iter().map(|mut p| {
				p.center += offset;
				p
			}));
		}
		let survey = Survey::new(parts);
		let x = row.links[0].path[0].x;
		for step in -670..=670 {
			let at = vec3(x, 0., step as f32 / 5.);
			let floor =
				survey.step(at).ok_or_else(|| anyhow::anyhow!("blocked {kind:?} at {at}"))?;
			anyhow::ensure!(floor.y.abs() < 0.06, "unexpected height at {floor}");
		}
	}
	Ok(())
}

#[test]
fn authored_lattice_lone_and_constrained_sites_stay_single() {
	for (kind, half, seed) in [(QuarterKind::Bourse, 167., 0), (QuarterKind::Choir, 200., 0)] {
		let (site, config) = fixture(kind, half, seed);
		let s = Row::fit(&site, &config, &mut Ground::default());
		assert_eq!(s.members().count(), 1);
		assert_eq!(s.pad_complexes().count(), 1);
		assert_eq!(s.anchor.kind(), site.kind);
	}
	let (mut site, mut config) = fixture(QuarterKind::Bourse, 200., 0);
	config.sites = DevelopmentSites::Lattice;
	assert_eq!(SettlementRecipe::select(&site, &config), SettlementRecipe::Single);
	config.sites = DevelopmentSites::Urbanization;
	site.authored = Some(crate::AuthoredDevelopment {
		cell: site.cell,
		kinds: vec![site.kind],
		height: 42.,
		config: config.clone(),
		courtyard: None,
	});
	assert_eq!(SettlementRecipe::select(&site, &config), SettlementRecipe::Single);
}

#[test]
fn water_vetoes_only_its_own_end_and_steep_slopes_veto_both() {
	let (site, config) = fixture(QuarterKind::Bourse, 190., 0);
	let row = Row::fit(&site, &config, &mut Ground { wet_south: true, slope: 0.01 });
	assert_eq!(row.links.len(), 1);
	assert_eq!(row.pad_complexes().count(), 3);
	let [_, a, b, _] = row.links[0].path;
	assert!(b.z > a.z && b.y > a.y);
	let pads = Row::merge_pads(site.cell, [&row]);
	let mid = a.lerp(b, 0.5);
	assert!((pads.modify_elevation(40., mid.x, mid.z) - mid.y).abs() < 0.001);
	assert!(row.clearings().any(|rect| rect.contains(mid.xz())));
	let steep = Row::fit(&site, &config, &mut Ground { wet_south: false, slope: 0.2 });
	assert!(steep.links.is_empty());
}

#[test]
fn compact_block_shares_one_datum_without_regrading_the_seams() {
	let (mut site, config) = fixture(QuarterKind::Bourse, 155., 0);
	site.neighborhood = Some(UrbanizationKind::MixedAgeCity);
	let block = Row::fit(&site, &config, &mut Ground { slope: 0.01, wet_south: false });
	assert_eq!(block.members().count(), 3);
	assert_eq!(block.pad_complexes().count(), 3);
	assert_eq!(block.clearings().count(), 5);
	let pads = Row::merge_pads(site.cell, [&block]);
	let y = block.anchor.pads()[0].height;
	for link in block.links.iter() {
		assert!(link.grade.is_none());
		assert_eq!(link.development.pads()[0].height, y);
		assert_eq!(link.path[0].distance(link.path[3]), 11.);
		for point in link.path {
			assert_eq!(pads.modify_elevation(39., point.x, point.z), y);
		}
	}
	site.neighborhood = Some(UrbanizationKind::Frontier);
	assert!(Row::fit(&site, &config, &mut Ground::default()).links.is_empty());
}

#[test]
fn block_turns_the_whole_street_to_fit_a_wide_parcel() {
	let (mut site, config) = fixture(QuarterKind::Bourse, 190., 0);
	site.cell.min.z = -120.;
	site.cell.max.z = 120.;
	site.neighborhood = Some(UrbanizationKind::MixedAgeCity);
	let block = Row::fit(&site, &config, &mut Ground::default());
	assert_eq!(block.members().count(), 3);
	for member in block.members() {
		let RichmondDevelopment::Quarter { plan, .. } = member else {
			panic!("expected a quarter")
		};
		assert_eq!(plan.yaw, std::f32::consts::FRAC_PI_2);
	}
	for link in block.links.iter() {
		assert!(link.grade.is_none());
		assert!(link.path.iter().all(|point| point.z.abs() < 0.001));
		assert_eq!((link.path[0].x - link.path[3].x).abs(), 11.);
		assert!(block.clearings().any(|r| r.contains(link.path[2].xz())));
	}
}

#[test]
fn streets_reach_the_exchange_gates_and_only_the_open_side_of_ring_hall() -> anyhow::Result<()> {
	for (kind, ends) in [(QuarterKind::Halles, 1), (QuarterKind::Exchange, 2)] {
		for seed in [0, 17, 73] {
			let (mut site, config) = fixture(kind, 200., seed);
			site.neighborhood = Some(UrbanizationKind::Townships);
			let block = Row::fit(&site, &config, &mut Ground::default());
			assert_eq!(block.links.len(), ends);
			let mut q = urbanization_developments::quarters::Quarter::generate(kind, seed);
			for link in block.links.iter() {
				if kind == QuarterKind::Halles {
					assert!(link.path[0].z > 0.);
				}
				q.pave_street(link.path.map(|p| p - Vec3::Y * 42.), HALF_WIDTH);
			}
			let survey = Survey::new(q.parts);
			for link in block.links.iter() {
				let toward = link.path[0].z.signum();
				let start = if kind == QuarterKind::Halles { 26. } else { 37. };
				let end = link.path[3].z.abs();
				for step in 0..=((end - start) * 5.) as i32 {
					let at = vec3(0., 0., toward * (start + step as f32 / 5.));
					let floor = survey
						.step(at)
						.ok_or_else(|| anyhow::anyhow!("blocked {kind:?} at {at}"))?;
					anyhow::ensure!(floor.y.abs() < 0.06, "unexpected step at {floor}");
				}
			}
		}
	}
	Ok(())
}

#[test]
fn prefer_more_members_then_shorter_connections() {
	let (mut site, config) = fixture(QuarterKind::Bourse, 200., 0);
	let row = Row::fit(&site, &config, &mut Ground::default());
	site.neighborhood = Some(UrbanizationKind::Townships);
	let block = Row::fit(&site, &config, &mut Ground::default());
	site.kind = DevelopmentKind::Quarter(QuarterKind::Exchange);
	let gates = Row::fit(&site, &config, &mut Ground::default());
	site.kind = DevelopmentKind::Quarter(QuarterKind::Halles);
	let pair = Row::fit(&site, &config, &mut Ground::default());
	assert!(block.compactness() > gates.compactness());
	assert!(gates.compactness() > row.compactness());
	assert!(row.compactness() > pair.compactness());
}

#[test]
fn court_depth_responds_to_terrain_and_respects_the_original_owner() {
	struct Hillside(f32);
	impl SiteGround for Hillside {
		fn height_at(&mut self, x: f32, _: f32) -> Option<f32> {
			Some(if x > self.0 { 60. } else { 42. })
		}
		fn hydro_overlaps(&mut self, pad: &PadPlan) -> bool {
			matches!(&pad.forms[..], [PadForm::Flatten{center,..}] if center.x<0.)
		}
	}
	let (mut site, config) = fixture(QuarterKind::Bourse, 155., 0);
	site.neighborhood = Some(UrbanizationKind::MixedAgeCity);
	let mut block = Row::fit(&site, &config, &mut Ground::default());
	block.courts = block.fit_courts(&mut Ground::default());
	assert_eq!(block.courts.len(), 15);
	assert_eq!(block.pad_complexes().count(), 18);
	assert!(block.clearings().any(|r| r.contains(Vec2::new(-60., 18.))));
	let merged = Row::merge_pads(site.cell, [&block]);
	assert_eq!(merged.modify_elevation(30., -60., 18.), 42.);
	// The Iron Hall center is displaced by 1.4 m to align its aisle.
	// At 50 m only the Bourse corners fit. Moving the ridge one meter
	// farther out also admits the two shallow courts on each hall.
	let narrow = block.fit_courts(&mut Hillside(50.));
	assert_eq!(narrow.len(), 2);
	assert!(narrow.iter().all(|plot| plot.member == 0));
	let partial = block.fit_courts(&mut Hillside(51.));
	assert_eq!(partial.len(), 6);
	for plot in partial {
		assert!(plot.clearing.min.x > 0.);
		assert!(plot.clearing.max.x < 55.);
	}
}

#[test]
fn staggered_storefronts_leave_the_center_grade_clear() {
	use urbanization_developments::quarters::MarketPlot;
	let (site, config) = fixture(QuarterKind::Bourse, 200., 0);
	let mut terrain = Ground { slope: 0.01, wet_south: false };
	let mut row = Row::fit(&site, &config, &mut terrain);
	let original = Row::merge_pads(site.cell, [&row]);
	row.courts = row.fit_courts(&mut terrain);
	let pads = Row::merge_pads(site.cell, [&row]);
	let mut count = 0;
	for plot in &row.courts {
		if let MarketPlot::Landing { porch, side, .. } = plot.plot {
			count += 1;
			assert!(porch.y >= 0.);
			assert!(porch.x * side > 10.);
			assert!(!plot.clearing.contains(plot.clearing.center().with_x(0.)));
			let center = plot.clearing.center();
			assert!(
				(pads.modify_elevation(40., center.x, center.y) - plot.pad.height).abs() < 0.01
			);
		}
	}
	assert_eq!(count, 12);
	for link in row.links.iter() {
		let [_, a, b, _] = link.path;
		for i in 0..=36 {
			let p = a.lerp(b, i as f32 / 36.);
			// Compare the original eased grade, including both terrace transitions.
			for offset in [-HALF_WIDTH, 0., HALF_WIDTH] {
				let x = p.x + offset;
				let base = 42. + terrain.slope * p.z;
				let before = original.modify_elevation(base, x, p.z);
				let after = pads.modify_elevation(base, x, p.z);
				assert!((after - before).abs() < 0.001, "grade changed at {x}, {}", p.z);
			}
		}
	}
}

#[test]
fn settlement_keeps_internal_links_walkable_without_either_market() -> anyhow::Result<()> {
	use crate::SettlementCell;
	use urbanization_developments::quarters::MarketPlot;
	for turned in [false, true] {
		let (mut site, config) = fixture(QuarterKind::Bourse, 190., 0);
		site.neighborhood = Some(UrbanizationKind::MixedAgeCity);
		if turned {
			site.cell.min.z = -120.;
			site.cell.max.z = 120.;
		}
		let mut block = Row::fit(&site, &config, &mut Ground::default());
		block.courts = block.fit_courts(&mut Ground::default());
		let cells = block.cells();
		let mut counts = [0; 3];
		for cell in cells.iter().rev() {
			let q = cell.generate();
			match &cell.1 {
				SettlementCell::Development => {
					counts[0] += 1;
					assert!(q.public_walk.is_some());
					assert!(q.court_walks.is_empty());
				}
				SettlementCell::Liminal(plots) => {
					counts[1] += 1;
					assert!(q.public_walk.is_none());
					assert!(
						plots.iter().filter(|p| matches!(p, MarketPlot::Green(_))).count() <= 1
					);
					let survey = Survey::new(q.parts);
					for path in q.court_walks {
						for i in 0..path.len() {
							let a = path[i];
							let b = path[(i + 1) % path.len()];
							for step in 0..=64 {
								let p = a.lerp(b, step as f32 / 64.);
								anyhow::ensure!(
									survey.step(p).is_some(),
									"blocked at {p} on {a} to {b}"
								);
							}
						}
					}
				}
				SettlementCell::Connectivity(
					crate::built::Connectivity::Perimeter(_)
					| crate::built::Connectivity::Footpaths(_)
					| crate::built::Connectivity::Avenue { .. }
					| crate::built::Connectivity::Waterworks(_),
				) => {
					anyhow::bail!("unexpected connection in a market block")
				}
				SettlementCell::Connectivity(crate::built::Connectivity::Street { path }) => {
					counts[2] += 1;
					assert!(q.public_walk.is_none() && q.court_walks.is_empty());
					let survey = Survey::new(q.parts);
					let inverse = cell.transform().to_matrix().inverse();
					for i in 1..55 {
						let at = path[0].lerp(path[3], i as f32 / 55.);
						assert!(cell.demand(at).0 < 0.001);
						let local = inverse.transform_point3(at + Vec3::Y * 0.12);
						anyhow::ensure!(survey.step(local).is_some(), "missing street at {at}");
					}
				}
			}
		}
		assert_eq!(counts, [3, 3, 2]);
	}
	Ok(())
}

#[test]
fn formal_perimeter_has_a_supported_loop_and_two_clear_gates() -> anyhow::Result<()> {
	use crate::built::{Connectivity, SettlementCell};
	struct Marsh;
	impl SiteGround for Marsh {
		fn height_at(&mut self, _: f32, _: f32) -> Option<f32> {
			Some(42.)
		}
		fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
			true
		}
	}
	for kind in [QuarterKind::Bourse, QuarterKind::IronHall] {
		let (mut site, config) = fixture(kind, 195., 73);
		site.neighborhood = Some(UrbanizationKind::MixedAgeCity);
		let mut block = Row::fit(&site, &config, &mut Ground::default());
		block.courts = block.fit_courts(&mut Ground::default());
		assert!(block.fit_perimeter(&mut Marsh).is_none());
		block.perimeter = block.fit_perimeter(&mut Ground::default());
		let cells = block.cells();
		let cell = cells
			.iter()
			.find(|c| matches!(c.1, SettlementCell::Connectivity(Connectivity::Perimeter(_))))
			.ok_or_else(|| anyhow::anyhow!("no perimeter"))?;
		let SettlementCell::Connectivity(Connectivity::Perimeter(walk)) = &cell.1 else {
			unreachable!()
		};
		assert!(walk.corners.len() > 5);
		assert_eq!(walk.corners.first(), walk.corners.last());
		assert_eq!(walk.entrances.len(), 2);
		let survey = Survey::new(cell.generate().parts);
		let check = |a: Vec2, b: Vec2| -> anyhow::Result<()> {
			let steps = (a.distance(b) / 0.25).ceil() as usize;
			for i in 0..=steps {
				let p = a.lerp(b, i as f32 / steps as f32);
				anyhow::ensure!(
					survey.step(vec3(p.x, 0., p.y)).is_some(),
					"bad passage at {p} from {a} to {b}"
				);
			}
			Ok(())
		};
		for pair in walk.corners.windows(2) {
			check(pair[0], pair[1])?;
		}
		for &(a, b) in &walk.entrances {
			for side in [-1., 0., 1.] {
				let margin = Vec2::X * side * 1.8;
				check(a + margin, b + margin + (b - a).normalize() * 4.8)?;
			}
		}
	}
	Ok(())
}

#[test]
fn outlying_yards_preserve_the_hillside_and_skip_water() {
	use urbanization_developments::quarters::Outbuilding;
	let (mut site, config) = fixture(QuarterKind::Bourse, 245., 73);
	site.neighborhood = Some(UrbanizationKind::MixedAgeCity);
	let mut land = Ground { slope: 0.015, wet_south: false };
	let mut block = Row::fit(&site, &config, &mut land);
	block.courts = block.fit_courts(&mut land);
	block.perimeter = block.fit_perimeter(&mut land);
	let original = Row::merge_pads(site.cell, [&block]);
	block.outskirts = block.fit_outskirts(&original, &mut land);
	assert!(block.outskirts.iter().any(|s| s.plot.kind == Outbuilding::Tree));
	assert!(block.outskirts.iter().any(|s| s.plot.kind != Outbuilding::Tree));
	let after = Row::merge_pads(site.cell, [&block]);
	assert_eq!(original.pads.len(), after.pads.len());
	for (i, lot) in block.outskirts.iter().enumerate() {
		let at = lot.clearing.center();
		let base = land.height_at(at.x, at.y).expect("dry hillside");
		assert!(after.classification_at(at.x, at.y).is_none());
		assert_eq!(after.modify_elevation(base, at.x, at.y), base);
		let floor = block.anchor.pads()[0].height + lot.plot.at.y;
		assert!((floor - base).abs() < 0.3);
		for next in &block.outskirts[i + 1..] {
			assert!(!lot.clearing.contains(next.clearing.center()));
		}
	}
	struct Lake;
	impl SiteGround for Lake {
		fn height_at(&mut self, _: f32, _: f32) -> Option<f32> {
			Some(42.)
		}
		fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
			true
		}
	}
	assert!(block.fit_outskirts(&after, &mut Lake).is_empty());
}

#[test]
fn market_seeds_choose_both_enclosures_and_repeat_the_same_yards() {
	use urbanization_developments::quarters::Outbuilding;
	let mut counts = [Vec::new(), Vec::new()];
	for seed in 0..64 {
		let (mut site, config) = fixture(QuarterKind::Bourse, 245., seed);
		site.neighborhood = Some(UrbanizationKind::MixedAgeCity);
		let mut land = Ground::default();
		let mut block = Row::fit(&site, &config, &mut land);
		assert_eq!(block.links.len(), 2);
		block.courts = block.fit_courts(&mut land);
		block.perimeter = block.fit_perimeter(&mut land);
		assert_eq!(block.market_enclosure(), Some(MarketEnclosure::preferred(seed)));
		let before = Row::merge_pads(site.cell, [&block]);
		block.outskirts = block.fit_outskirts(&before, &mut land);
		let repeat = block.fit_outskirts(&before, &mut land);
		assert!(block.outskirts.iter().map(|s| s.plot).eq(repeat.iter().map(|s| s.plot)));
		assert_eq!(Row::merge_pads(site.cell, [&block]).pads.len(), before.pads.len());
		let open = block.market_enclosure() == Some(MarketEnclosure::Open);
		assert_eq!(block.outskirts.iter().any(|s| s.plot.kind == Outbuilding::HillHouse), open);
		let structures =
			block.outskirts.iter().filter(|s| s.plot.kind != Outbuilding::Tree).count();
		counts[usize::from(open)].push(structures);
	}
	let [closed, open] = counts;
	assert!(!closed.is_empty() && !open.is_empty());
	assert!(open.iter().sum::<usize>() * closed.len() > closed.iter().sum::<usize>() * open.len());
	eprintln!("freestanding structures on flat land, closed={closed:?} open={open:?}");
}

#[test]
fn an_open_market_can_place_houses_across_steeper_ground() {
	use urbanization_developments::quarters::Outbuilding;
	let (mut site, config) = fixture(QuarterKind::IronHall, 245., 73);
	site.neighborhood = Some(UrbanizationKind::MixedAgeCity);
	let mut land = Ground::default();
	let mut block = Row::fit(&site, &config, &mut land);
	block.courts = block.fit_courts(&mut land);
	// Keep the planned market fixed and let the outer ground rise at 20%.
	land.slope = 0.20;
	block.perimeter = block.fit_perimeter(&mut land);
	assert_eq!(block.market_enclosure(), Some(MarketEnclosure::Open));
	let pads = Row::merge_pads(site.cell, [&block]);
	let lots = block.fit_outskirts(&pads, &mut land);
	let mut trees = 0;
	for lot in &lots {
		let at = lot.clearing.center();
		if let Some(stage) = pads.classification_at(at.x, at.y) {
			assert_eq!(stage, crate::pad::PadStage::Ease);
			assert_eq!(lot.plot.kind, Outbuilding::Tree);
			let raw = land.height_at(at.x, at.y).unwrap();
			let y = pads.modify_elevation(raw, at.x, at.y);
			let root = block.anchor.pads()[0].height + lot.plot.at.y;
			assert!((root + 0.45 - y).abs() < 0.01);
			trees += 1;
		}
	}
	assert!(trees > 0);
	assert!(lots.iter().any(|s| s.plot.kind == Outbuilding::HillHouse));
	for s in lots.iter().filter(|s| s.plot.kind == Outbuilding::HillHouse) {
		let step = s.clearing.center() - Vec2::new(s.plot.yaw.sin(), s.plot.yaw.cos()) * 6.9;
		let rise =
			block.anchor.pads()[0].height + s.plot.at.y - land.height_at(step.x, step.y).unwrap();
		assert!((0.0..=1.4).contains(&rise));
	}
}

#[test]
fn winding_paths_connect_porch_steps_and_share_walkable_segments() -> anyhow::Result<()> {
	use crate::built::{Connectivity, SettlementCell};
	use urbanization_developments::quarters::{Form, Outbuilding};
	let (mut site, config) = fixture(QuarterKind::Bourse, 245., 0);
	site.neighborhood = Some(UrbanizationKind::MixedAgeCity);
	let mut land = Ground::default();
	let mut block = Row::fit(&site, &config, &mut land);
	block.courts = block.fit_courts(&mut land);
	let pads = Row::merge_pads(site.cell, [&block]);
	block.outskirts = block.fit_outskirts(&pads, &mut land);
	block.connect_yards(&pads, &mut land);
	assert_eq!(Row::merge_pads(site.cell, [&block]).pads.len(), pads.pads.len());
	let cell = block
		.cells()
		.into_iter()
		.find(|s| matches!(&s.1, SettlementCell::Connectivity(Connectivity::Footpaths(_))))
		.ok_or_else(|| anyhow::anyhow!("no footpaths"))?;
	let paving = cell.generate().parts;
	let local = cell.transform().to_matrix().inverse();
	let mut shared = 0;
	for (i, path) in block.footpaths.iter().enumerate() {
		let start = path[0].xz();
		assert!(block.outskirts.iter().any(|s| {
			let a = s.plot.yaw;
			matches!(s.plot.kind, Outbuilding::HillHouse | Outbuilding::Cottage)
				&& start.distance(s.clearing.center() - Vec2::new(a.sin(), a.cos()) * 7.35) < 0.01
		}));
		let end = path.last().unwrap();
		if block.footpaths[..i].iter().flatten().any(|p| p.distance(*end) < 1.3) {
			shared += 1;
		}
		for [a, b] in path.array_windows() {
			for t in 0..=6 {
				let pos = a.lerp(*b, t as f32 / 6.);
				let at = local.transform_point3(pos + Vec3::Y * 0.12);
				// Survey::step only recognizes horizontal floors. Check the
				// top face in each pitched slab's own frame, including the sill.
				assert!(
					paving.iter().any(|p| {
						let d = p.rotation.inverse() * (at - p.center);
						let half = p.scale * 0.5;
						matches!(p.form, Form::Block)
							&& d.x.abs() <= half.x
							&& d.z.abs() <= half.z
							&& (d.y - half.y).abs() < 0.004
					}),
					"path {i} at {pos}"
				);
			}
		}
	}
	assert!(shared > 0);
	Ok(())
}
