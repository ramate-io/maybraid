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
		let mut seen = [0; 3];
		for (site, again) in cells.iter().zip(repeat.cells()) {
			assert_eq!(site.0, again.0);
			let QuarterKind::Housing(kind) = site.0.kind else { continue };
			assert!(matches!(site.1, SettlementCell::Development));
			seen[match kind {
				Housing::PalmRow => 0,
				Housing::ShopLane => 1,
				Housing::RentalCourt => 2,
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
				let mouth = site.0.center - axis * (34.75 + half_width);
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
