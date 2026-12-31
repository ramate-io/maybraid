//! Regional bank profiles for paired world-generation comparisons. This measures
//! the coarse wet mask, before pocket terrain and renderer tessellation.
use super::*;

const SEGMENTS_PER_REACH: usize = 6;
const MIN_SEGMENT_M: f32 = 10.0;
const MIN_RADIUS_M: f32 = 600.0;
const SPOKES: usize = 96;
const LEVEL_TOLERANCE_M: f32 = 4.0;
const EDGE_TOLERANCE_M: f32 = 0.5;
const BISECTIONS: usize = 14;

#[test]
#[ignore = "four-seed regional shoreline diagnostic, run with --ignored --nocapture"]
fn shore_scan() -> anyhow::Result<()> {
	for seed in [71, 42, 1, 127] {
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
		let survey =
			|kind: &str, key: u64, i: usize, origin: Vec2, dir: Vec2, level: f32, cap: f32| {
				let depth_at = |distance: f32| {
					let q = origin + dir * distance;
					hydro
						.surface_at(q.x, q.y)
						.filter(|h| (h - level).abs() < LEVEL_TOLERANCE_M)
						.map(|h| h - sample(q))
						.filter(|depth| *depth > 0.0)
				};
				let wet = |distance| depth_at(distance).is_some();
				// Skip unbracketed rays. Multiple crossings on one ray can
				// select an island shore instead of the outer bank.
				if !wet(0.0) || wet(cap) {
					return;
				}
				let (mut lo, mut hi) = (0.0, cap);
				for _ in 0..BISECTIONS {
					if hi - lo < EDGE_TOLERANCE_M {
						break;
					}
					let mid = (lo + hi) * 0.5;
					if wet(mid) {
						lo = mid;
					} else {
						hi = mid;
					}
				}
				let bank = origin + dir * hi;
				let rise = |distance: f32| sample(bank + dir * distance) - level;
				// Skip dry samples and distances past the survey origin.
				let depth = |distance: f32| {
					let d = hi - distance;
					if d < 0.0 {
						f32::NAN
					} else {
						depth_at(d).unwrap_or(f32::NAN)
					}
				};
				println!(
					"face {seed} {kind} {key} {i} {} {} {} {} {level} {} {} {} {hi} {} {} {} {}",
					bank.x,
					bank.y,
					dir.x,
					dir.y,
					rise(10.0),
					rise(30.0),
					rise(100.0),
					rise(5.0),
					depth(5.0),
					depth(10.0),
					depth(20.0),
				);
			};
		for r in &plan.reaches {
			let step = (r.path.len() / SEGMENTS_PER_REACH).max(1);
			for (i, v) in r.path.windows(2).enumerate().step_by(step) {
				if v[0].distance(v[1]) < MIN_SEGMENT_M {
					continue;
				}
				let p = v[0].midpoint(v[1]);
				let normal = (v[1] - v[0]).normalize().perp();
				let level = (r.levels[i] + r.levels[i + 1]) * 0.5;
				for (side, dir) in [normal, -normal].into_iter().enumerate() {
					survey("r", r.key, i * 2 + side, p, dir, level, r.channel_half_width * 1.9);
				}
			}
		}
		for point in &plan.points {
			if point.radii.min_element() < MIN_RADIUS_M {
				continue;
			}
			for i in 0..SPOKES {
				let angle = std::f32::consts::TAU * i as f32 / SPOKES as f32;
				let v =
					Vec2::from_angle(point.rotation).rotate(Vec2::from_angle(angle) * point.radii);
				survey(
					"l",
					point.key.0,
					i,
					point.position,
					v.normalize(),
					point.surface,
					v.length() * 1.1,
				);
			}
		}
	}
	Ok(())
}
