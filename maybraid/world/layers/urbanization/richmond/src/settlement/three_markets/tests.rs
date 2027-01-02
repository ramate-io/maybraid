use super::*;
use terrain_layer_model::OnTerrain;
use urbanization_developments::quarters::Housing;

struct Slope;
impl SiteGround for Slope {
	fn height_at(&mut self, x: f32, z: f32) -> Option<f32> {
		Some(123. + 0.03 * x - 0.02 * z)
	}
	fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
		false
	}
}

#[test]
fn seeded_blocks_have_clear_street_access() -> anyhow::Result<()> {
	for seed in [0, 1, 2, 42, u32::MAX] {
		let city = fit::<OnTerrain<durham::Durham>>(seed, &mut Slope)
			.ok_or_else(|| anyhow::anyhow!("no city on dry hillside for {seed}"))?;
		let repeat = fit::<OnTerrain<durham::Durham>>(seed, &mut Slope)
			.ok_or_else(|| anyhow::anyhow!("no replay for {seed}"))?;
		let cells = city.cells();
		assert_eq!(city.members().count(), repeat.members().count());
		let mut bounds: Vec<Strip> = vec![];
		let mut seen = [0; 4];
		for (site, again) in cells.iter().zip(repeat.cells()) {
			assert_eq!(site.0, again.0);
			let QuarterKind::Housing(kind) = site.0.kind else { continue };
			assert!(matches!(site.1, SettlementCell::Development));
			seen[match kind {
				Housing::PalmRow => 0,
				Housing::ShopLane => 1,
				Housing::RentalCourt => 2,
				Housing::Arcade => 3,
			}] += 1;
			let (sin, cos) = site.0.yaw.sin_cos();
			let axis = Vec2::new(sin, cos);
			let rect =
				Strip { p: site.0.center, dir: axis.perp(), half: site.0.kind.reservation() };
			assert!(bounds.iter().all(|b| !b.hits(rect)));
			bounds.push(rect);
			let connected = cells.iter().any(|r| {
				let SettlementCell::Connectivity(Connectivity::Avenue { path, half_width }) = &r.1
				else {
					return false;
				};
				let mouth = site.0.center - axis * (kind.half_depth() + 2.75 + half_width);
				path.array_windows().any(|[a, b]| {
					let d = b.xz() - a.xz();
					let t = ((mouth - a.xz()).dot(d) / d.length_squared()).clamp(0., 1.);
					a.lerp(*b, t).distance(point(mouth, site.0.pad.height)) < 0.01
				})
			});
			assert!(connected, "unreachable block {:?}", site.0);
		}
		assert!(seen.into_iter().all(|n| n > 0), "{seed} {seen:?}");
		assert!(bounds.len() > 80);
	}
	Ok(())
}

#[test]
fn downtown_lands_at_seeded_gates_without_displacing_the_markets() -> anyhow::Result<()> {
	for seed in [0, 1, 2, 42, u32::MAX] {
		let city = fit::<OnTerrain<durham::Durham>>(seed, &mut Slope)
			.ok_or_else(|| anyhow::anyhow!("no city for {seed}"))?;
		let cells = city.cells();
		let mut destinations = Vec::new();
		let mut blocks: Vec<Strip> = vec![];
		let mut markets = 0;
		for DistrictSite(site, cell) in &cells {
			if !matches!(cell, SettlementCell::Development) {
				continue;
			}
			let (sin, cos) = site.yaw.sin_cos();
			let axis = Vec2::new(sin, cos);
			let dir = Vec2::new(cos, -sin);
			let rect = Strip { p: site.center, dir, half: site.kind.reservation() };
			assert!(blocks.iter().all(|b| !b.hits(rect)), "overlap at {:?}", site.kind);
			blocks.push(rect);
			let Some(gate) = site.kind.precinct_entrance(site.seed) else {
				if !matches!(site.kind, QuarterKind::Housing(_)) {
					markets += 1;
				}
				continue;
			};
			assert!(!destinations.contains(&site.kind));
			destinations.push(site.kind);
			let end = point(site.center + dir * gate.x + axis * gate.y, site.pad.height);
			assert!(
				cells.iter().any(|r| {
					let SettlementCell::Connectivity(Connectivity::Avenue { path, .. }) = &r.1
					else {
						return false;
					};
					path.len() == 2 && path[1].distance(end) < 0.01
				}),
				"missing gate for {:?}",
				site.kind
			);
		}
		assert_eq!(markets, 6);
		assert!(destinations.len() >= 3, "seed {seed}: {destinations:?}");
		if seed == 42 {
			assert_eq!(destinations.len(), 4);
		}
	}
	Ok(())
}
