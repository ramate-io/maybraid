//! Runtime free-surface audit, separate from the graph's monotone-level contract.
//! No mesh or terrain bed is generated: this measures HydroComplexCell's actual
//! resting surface, not water velocity or a continuous downhill certificate.
use super::*;

const RISE_TOLERANCE: f32 = 0.02;

#[derive(Default)]
struct Counts {
	pairs: usize,
	falling: usize,
	flat: usize,
	rising: usize,
	max_rise: f32,
}
impl Counts {
	fn add(&mut self, rise: f32) {
		self.pairs += 1;
		if rise > RISE_TOLERANCE {
			self.rising += 1;
			self.max_rise = self.max_rise.max(rise);
		} else if rise < -RISE_TOLERANCE {
			self.falling += 1;
		} else {
			self.flat += 1;
		}
	}
	fn print(&self, seed: u32, class: &str) {
		eprintln!("channel-downhill seed={seed} class={class} pairs={} falling={} flat={} rising={} maximum_rise_m={:.6} tolerance_m={RISE_TOLERANCE}",self.pairs,self.falling,self.flat,self.rising,self.max_rise);
	}
}

#[test]
fn downhill_counter_accepts_flat_water_and_reports_real_rises() {
	let mut counts = Counts::default();
	for rise in [-1.0, 0.0, 0.001, 0.1] {
		counts.add(rise);
	}
	assert_eq!(counts.pairs, 4);
	assert_eq!(counts.falling, 1);
	assert_eq!(counts.flat, 2);
	assert_eq!(counts.rising, 1);
}

#[test]
#[ignore = "bounded runtime surface diagnostic; run with --ignored --nocapture"]
fn evaluated_channel_surfaces_report_downhillness_across_eight_seeds() -> anyhow::Result<()> {
	let owner = OffsetControllerGrid::new(40_960.0, Vec2::ZERO).cell_bounds(0, 0);
	for world_seed in [42, 71, 127, 256, 7, 19, 314, 4096] {
		let storage = HcsgStorage::default();
		seed(&storage, world_seed);
		let mut cx = GenerationContext::new(&storage);
		let graph = cx
			.get_or_generate::<DrainageComplexCell>(Id::from_cell(owner))
			.ok_or_else(|| anyhow::anyhow!("missing graph seed={world_seed}"))?;
		let layout = cx
			.get_or_generate::<TerrainCellLayout>(Id::Universal)
			.ok_or_else(|| anyhow::anyhow!("missing terrain layout"))?;
		let mut all = Counts::default();
		let mut isolated = Counts::default();
		let mut overlap = Counts::default();
		let mut junction = Counts::default();
		let mut multiple = Counts::default();
		let mut lake_pairs = 0;
		let mut missing_pairs = 0;
		let mut planned_rises = 0;
		let mut max_plan_error = 0.0_f32;
		let mut worst = None;
		for reach in &graph.plan.reaches {
			let path = PathMetrics::new(&reach.path);
			if path.length < 1.0 {
				continue;
			}
			// Fixed regular stations plus selected actual segment joins and
			// near-endpoint stations. <=29 centers/reach; each uses two samples.
			let mut stations: Vec<_> = (0..=16).map(|i| path.length * i as f32 / 16.0).collect();
			stations.extend(
				[25.0, 50.0, path.length - 50.0, path.length - 25.0]
					.into_iter()
					.map(|d| d.clamp(0.0, path.length)),
			);
			let mut prefix = vec![0.0];
			for edge in reach.path.windows(2) {
				prefix.push(prefix.last().copied().unwrap_or(0.0) + edge[0].distance(edge[1]));
			}
			for i in 1..=8 {
				stations.push(prefix[i * (prefix.len() - 1) / 9]);
			}
			stations.sort_by(f32::total_cmp);
			stations.dedup_by(|a, b| (*a - *b).abs() < 0.1);
			for distance in stations {
				// A short directed pair detects local reversals that would be
				// hidden by a long net downhill interval. Endpoints are clipped.
				let a_distance = (distance - 5.0).max(0.0);
				let b_distance = (distance + 5.0).min(path.length);
				let a = path.at(a_distance);
				let b = path.at(b_distance);
				if inside_lake(&graph.plan, a) || inside_lake(&graph.plan, b) {
					lake_pairs += 1;
					continue;
				}
				let planned_a = path.level_at(&reach.levels, a_distance);
				let planned_b = path.level_at(&reach.levels, b_distance);
				planned_rises += usize::from(planned_b - planned_a > 0.001);
				let near_junction = distance < reach.channel_half_width * 2.0
					|| path.length - distance < reach.channel_half_width * 2.0;
				// Geometric other-reach overlap is distinct from ordinary
				// neighboring segments of this same reach contributing together.
				let other_reach =
					graph.plan.reaches.iter().filter(|r| r.key != reach.key).any(|other| {
						[a, b].into_iter().any(|p| {
							terrain_stamps::closest_on_polyline(&other.path, p).distance
								<= other.channel_half_width
						})
					});
				let mut samples = Vec::with_capacity(2);
				let mut multi = false;
				for p in [a, b] {
					let id = Id::from_cell(layout.fine_cell_bounds_containing(p.x, p.y));
					let hydro = cx.get_or_generate::<HydroComplexCell>(id).ok_or_else(|| {
						anyhow::anyhow!("missing runtime hydro seed={world_seed} p={p:?}")
					})?;
					multi |= hydro.complex.surface_contributors(p).len() > 1;
					samples.push(hydro.complex.surface_at(p.x, p.y));
				}
				let (Some(first), Some(last)) = (samples[0], samples[1]) else {
					missing_pairs += 1;
					continue;
				};
				assert!(first.is_finite() && last.is_finite());
				max_plan_error =
					max_plan_error.max((first - planned_a).abs()).max((last - planned_b).abs());
				let rise = last - first;
				if rise > all.max_rise {
					worst = Some((reach.key, a, b, first, last, other_reach, near_junction, multi));
				}
				all.add(rise);
				if other_reach {
					overlap.add(rise);
				}
				if near_junction {
					junction.add(rise);
				}
				if multi {
					multiple.add(rise);
				}
				if !other_reach && !near_junction && !multi {
					isolated.add(rise);
				}
			}
		}
		// Categories intentionally overlap; their counts must not be summed.
		for (class, counts) in [
			("all_exposed", &all),
			("single_contributor_away_from_junction", &isolated),
			("other_reach_corridor_overlap", &overlap),
			("near_graph_junction", &junction),
			("multiple_surface_contributors", &multiple),
		] {
			counts.print(world_seed, class);
		}
		eprintln!("channel-downhill-summary seed={world_seed} reaches={} lake_pairs_excluded={lake_pairs} missing_surface_pairs={missing_pairs} planned_rising_pairs={planned_rises} maximum_surface_plan_difference_m={max_plan_error:.6} hydro_cells={} worst={worst:?}",graph.plan.reaches.len(),storage.len::<HydroComplexCell>());
		assert_eq!(planned_rises, 0, "stored hydraulic grades must remain nonascending");
		assert!(all.pairs > 100, "diagnostic needs meaningful exposed coverage");
		// Reversals and missing surfaces are reported, not silently excluded or
		// asserted away: this diagnostic audits current runtime composition.
	}
	Ok(())
}
