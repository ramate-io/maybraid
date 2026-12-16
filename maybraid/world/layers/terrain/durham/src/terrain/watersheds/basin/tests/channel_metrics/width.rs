//! Measure the realized footprint, including the union of adjacent segment caps.
use super::*;

#[test]
fn wet_width_changes_inside_seeded_reaches() -> anyhow::Result<()> {
	let mut spreads = Vec::new();
	for world_seed in [42, 71, 127, 256, 7, 19, 314, 4096] {
		let storage = HcsgStorage::default();
		seed(&storage, world_seed);
		let owner = DrainageLayout::owner(&BasinPlanningConfig::default(), world_seed, Vec2::ONE);
		let mut cx = GenerationContext::new(&storage);
		let graph = cx
			.get_or_generate::<DrainageComplexCell>(Id::from_cell(owner))
			.ok_or_else(|| anyhow::anyhow!("missing graph"))?;
		let plan = &graph.plan;
		for f in plan
			.features
			.iter()
			.filter(|f| f.kind == BasinFeatureKind::River && f.reach_keys.len() == 1)
		{
			let r = plan
				.reaches
				.iter()
				.find(|r| r.key == f.reach_keys[0])
				.ok_or_else(|| anyhow::anyhow!("missing river"))?;
			let path = PathMetrics::new(&r.path);
			let half = r.channel_half_width;
			// Keep the entire survey clear of junction and mouth tapers.
			if path.length < half * 30.0 {
				continue;
			}
			let feature = BasinFeatureCell::realize(owner, plan, f)
				.ok_or_else(|| anyhow::anyhow!("missing river nodes"))?;
			let main: Vec<_> =
				feature.nodes.into_iter().filter(|n| n.river_section.is_some()).collect();
			let mut widths = Vec::new();
			for i in 0..21 {
				let s = half * 5.0 + (path.length - half * 10.0) * i as f32 / 20.0;
				let p = path.at(s);
				if inside_lake(plan, p) {
					continue;
				}
				let axis = (path.at(s + 1.0) - path.at(s - 1.0)).normalize_or_zero();
				let normal = Vec2::new(-axis.y, axis.x);
				let wet = |x: f32| main.iter().any(|n| n.phi(p + normal * x) <= 0.0);
				assert!(wet(0.0));
				// Omit cross sections that run into another arm of a tight meander.
				if wet(half * 1.1) || wet(-half * 1.1) {
					continue;
				}
				let shore = |sign: f32| {
					let (mut lo, mut hi) = (0.0, half * 1.1);
					for _ in 0..10 {
						let mid = (lo + hi) * 0.5;
						if wet(sign * mid) {
							lo = mid;
						} else {
							hi = mid;
						}
					}
					lo
				};
				widths.push(shore(-1.0) + shore(1.0));
			}
			if widths.len() >= 12 {
				widths.sort_by(f32::total_cmp);
				let q =
					|fraction: f32| widths[((widths.len() - 1) as f32 * fraction).round() as usize];
				let spread = (q(0.9) - q(0.1)) / q(0.5);
				spreads.push(spread);
				eprintln!("wet-width seed={world_seed} key={} samples={} nominal_m={:.2} p10_m={:.2} median_m={:.2} p90_m={:.2} spread={:.4}",r.key,widths.len(),2.0*half,q(0.1),q(0.5),q(0.9),spread);
			}
		}
	}
	spreads.sort_by(f32::total_cmp);
	assert!(!spreads.is_empty());
	let median = spreads[spreads.len() / 2];
	assert!((0.03..0.30).contains(&median), "interior wet-width spread {median}");
	Ok(())
}
