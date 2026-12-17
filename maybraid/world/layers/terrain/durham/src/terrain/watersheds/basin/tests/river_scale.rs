//! Regional bank profiles for paired world-generation comparisons. This measures
//! the coarse wet mask, before pocket terrain and renderer tessellation.
use super::*;

#[test]
#[ignore = "twelve-seed channel diagnostic, run with --ignored --nocapture"]
fn river_scale() -> anyhow::Result<()> {
	let mut seeds = [71, 42, 1, 0, 127, 6, 13, 15, 4, 8, 9, 2].as_slice();
	if std::env::var_os("SURVEY_QUICK").is_some() {
		seeds = &seeds[..4];
	}
	for &seed in seeds {
		let config = BasinPlanningConfig::default();
		let owner = DrainageLayout::owner(&config, seed, Vec2::ONE);
		let field = RegionalTerrain::from_config(
			&TerrainConfig::new(seed),
			&TerrainStampConfigs::from_world_seed(seed),
			owner,
		);
		let plan =
			DrainageComplexCell::build_plan(owner, seed, &config, |p| field.height_at(p.x, p.y));
		assert!(plan.is_valid());
		let features = plan
			.features
			.iter()
			.map(|f| {
				BasinFeatureCell::realize(owner, &plan, f)
					.ok_or_else(|| anyhow::anyhow!("missing feature {}", f.slot))
			})
			.collect::<anyhow::Result<Vec<_>>>()?;
		let hydro = HydroComplex::new(plan.bounds, seed)
			.with_hydro(features.iter().flat_map(|f| f.nodes.iter().cloned()).collect());
		let sample = |p: Vec2| {
			let mut height = field.height_at(p.x, p.y);
			for f in &features {
				if (f.cell.min.x..=f.cell.max.x).contains(&p.x)
					&& (f.cell.min.z..=f.cell.max.z).contains(&p.y)
				{
					height = f.stamps.apply_elevation(height, p.x, p.y);
				}
			}
			hydro.modify_elevation(height, p.x, p.y)
		};
		for r in &plan.reaches {
			let length: f32 = r.path.windows(2).map(|v| v[0].distance(v[1])).sum();
			let count = (length / 750.).ceil().max(1.) as usize;
			let step = length / count as f32;
			let mut prefix = 0.;
			let mut station = 0;
			let head = !plan.reaches.iter().any(|u| u.to == r.from);
			println!(
				"r {seed} {} {length} {} {} {} {} {}",
				r.key,
				2. * r.channel_half_width,
				r.contributing_area * 1e-6,
				head,
				r.channel_bends.len(),
				r.sediment
			);
			for v in &r.path {
				println!("p {} {}", v.x, v.y);
			}
			for (i, v) in r.path.windows(2).enumerate() {
				let delta = v[0].distance(v[1]);
				while station < count && (station as f32 + 0.5) * step <= prefix + delta {
					let distance = (station as f32 + 0.5) * step;
					station += 1;
					let t = (distance - prefix) / delta;
					let p = v[0].lerp(v[1], t);
					if inside_lake(&plan, p) {
						continue;
					}
					let normal = (v[1] - v[0]).normalize().perp();
					let level = r.levels[i] + (r.levels[i + 1] - r.levels[i]) * t;
					let wet = |x: f32| {
						let q = p + normal * x;
						hydro
							.surface_at(q.x, q.y)
							.is_some_and(|h| (h - level).abs() < 4. && sample(q) < h)
					};
					let cap = 1.35 * r.channel_half_width;
					if !wet(0.) || wet(-cap) || wet(cap) {
						println!("skip {distance} {step}");
						continue;
					}
					let bank = |side: f32| {
						let (mut a, mut b) = (0., cap);
						for _ in 0..10 {
							let mid = 0.5 * (a + b);
							if wet(side * mid) {
								a = mid;
							} else {
								b = mid;
							}
						}
						(a + b) * 0.5
					};
					println!("w {distance} {step} {} {}", bank(1.), bank(-1.));
				}
				prefix += delta;
			}
		}
	}
	Ok(())
}
fn inside_lake(plan: &BasinPlan, p: Vec2) -> bool {
	plan.points.iter().any(|point| {
		if point.lake_group.is_none() || point.radii.min_element() <= 0.0 {
			return false;
		}
		let d = p - point.position;
		let (sin, cos) = point.rotation.sin_cos();
		let q = Vec2::new(cos * d.x + sin * d.y, -sin * d.x + cos * d.y) / point.radii;
		q.length_squared() <= 1.0
	})
}
