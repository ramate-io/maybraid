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
	assert_eq!(block.courts.len(), 12);
	assert_eq!(block.pad_complexes().count(), 15);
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
