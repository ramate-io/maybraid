//! Hard runtime free-surface regression, separate from the graph's grade contract.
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

type SurfaceCache = std::collections::BTreeMap<(u32, u32), (Option<f32>, bool)>;

fn surface_sample(
	cx: &mut GenerationContext,
	layout: &TerrainCellLayout,
	cache: &mut SurfaceCache,
	p: Vec2,
) -> (Option<f32>, bool) {
	let key = (p.x.to_bits(), p.y.to_bits());
	if let Some(&sample) = cache.get(&key) {
		return sample;
	}
	let id = Id::from_cell(layout.fine_cell_bounds_containing(p.x, p.y));
	let sample = if let Some(hydro) = cx.get_or_generate::<HydroComplexCell>(id) {
		(hydro.complex.surface_at(p.x, p.y), hydro.complex.surface_contributors(p).len() > 1)
	} else {
		(None, false)
	};
	cache.insert(key, sample);
	sample
}

#[test]
fn evaluated_channel_surfaces_report_downhillness_across_eight_seeds() -> anyhow::Result<()> {
	let mut failures = Vec::new();
	let mut total_sites = 0;
	for world_seed in [42, 71, 127, 256, 7, 19, 314, 4096] {
		let storage = HcsgStorage::default();
		seed(&storage, world_seed);
		let owner = DrainageLayout::owner(&BasinPlanningConfig::default(), world_seed, Vec2::ONE);
		let mut cx = GenerationContext::new(&storage);
		let Some(graph) = cx.get_or_generate::<DrainageComplexCell>(Id::from_cell(owner)) else {
			failures.push(format!("seed={world_seed}: missing graph"));
			continue;
		};
		let Some(layout) = cx.get_or_generate::<TerrainCellLayout>(Id::Universal) else {
			failures.push(format!("seed={world_seed}: missing terrain layout"));
			continue;
		};
		let plan = &graph.plan;
		let outlet_area: f32 = plan
			.points
			.iter()
			.filter(|p| plan.candidate_outlets.contains(&p.key))
			.map(|p| p.contributing_area)
			.sum();
		let area = (owner.max.x - owner.min.x) * (owner.max.z - owner.min.z);
		if (outlet_area - area).abs() > area * 1e-6 {
			failures.push(format!(
				"seed={world_seed} expected {area} m² draining to outlet, got {outlet_area}"
			));
		}
		let splits = plan.points.iter().filter(|p| p.key.0 & 255 == 128).count();
		let bends = plan.reaches.iter().map(|r| r.channel_bends.len()).sum::<usize>();
		eprintln!("channel-network seed={world_seed} reaches={} splits={splits} bends={bends} falls={} outlet_area={outlet_area}",plan.reaches.len(),plan.falls.len());
		for site in &plan.falls {
			eprintln!(
				"channel-fall seed={world_seed} reach={} lips={:?}/{:?} drop_m={}",
				site.reach_key,
				site.upstream_lip,
				site.downstream_lip,
				site.drop_height()
			);
			total_sites += 1;
			for (p, level) in [
				(site.upstream_lip, site.upstream_level),
				(site.downstream_lip, site.downstream_level),
			] {
				let id = Id::from_cell(layout.fine_cell_bounds_containing(p.x, p.y));
				let present = cx.get_or_generate::<HydroComplexCell>(id).is_some_and(|cell| {
					cell.complex.falls.iter().any(|fall| fall.key == site.key)
						&& cell
							.complex
							.surface_at(p.x, p.y)
							.is_some_and(|h| (h - level).abs() <= RISE_TOLERANCE)
				});
				if !present {
					failures.push(format!(
						"seed={world_seed} fall {} missing metadata or solved level at {p:?}",
						site.key
					));
				}
			}
		}
		let mut cache = SurfaceCache::new();
		let mut all = Counts::default();
		let mut lake = Counts::default();
		let mut prior = Counts::default();
		let mut endpoints = Counts::default();
		let mut isolated = Counts::default();
		let mut overlap = Counts::default();
		let mut junction = Counts::default();
		let mut multiple = Counts::default();
		let mut lake_pairs = [0; 2];
		let mut missing_pairs = [0; 2];
		let mut planned_intervals = 0;
		let mut planned_rises = 0;
		let mut planned_invalid = 0;
		let mut max_plan_error = 0.0_f32;
		// Bounded worst actual and planned records; summaries retain every count.
		let mut worst: Vec<(
			f32,
			u64,
			&str,
			Vec2,
			Vec2,
			Option<f32>,
			Option<f32>,
			bool,
			bool,
			bool,
		)> = Vec::new();
		let mut worst_planned = Vec::new();
		// Bound the classification cost on large systems. The runtime
		// samples and stations still cover every segment of every reach.
		let corridors: Vec<_> = plan
			.reaches
			.iter()
			.map(|r| {
				let pad = Vec2::splat(r.channel_half_width);
				let lo = r.path.iter().copied().fold(Vec2::INFINITY, Vec2::min) - pad;
				let hi = r.path.iter().copied().fold(Vec2::NEG_INFINITY, Vec2::max) + pad;
				(r, lo, hi)
			})
			.collect();
		for reach in &graph.plan.reaches {
			if reach.path.len() != reach.levels.len() || reach.path.len() < 2 {
				planned_invalid += 1;
				continue;
			}
			// Every stored interval is checked, including submerged/short ones.
			for (i, h) in reach.levels.windows(2).enumerate() {
				planned_intervals += 1;
				if !h[0].is_finite() || !h[1].is_finite() {
					planned_invalid += 1;
				} else if h[1] - h[0] > 0.001 {
					planned_rises += 1;
					worst_planned.push((h[1] - h[0], reach.key, i, h[0], h[1]));
					worst_planned.sort_by(|a, b| b.0.total_cmp(&a.0));
					worst_planned.truncate(4);
				}
			}
			let path = PathMetrics::new(&reach.path);
			let mut prefix = vec![0.0];
			for edge in reach.path.windows(2) {
				prefix.push(prefix.last().copied().unwrap_or(0.0) + edge[0].distance(edge[1]));
			}
			// Preserve all prior short-pair stations. Add all actual segment
			// endpoint pairs, which also exercise both sides of every node join.
			let mut pairs = Vec::new();
			if path.length >= 1.0 {
				let mut stations: Vec<_> =
					(0..=16).map(|i| path.length * i as f32 / 16.0).collect();
				stations.extend(
					[25.0, 50.0, path.length - 50.0, path.length - 25.0]
						.into_iter()
						.map(|d| d.clamp(0.0, path.length)),
				);
				for i in 1..=8 {
					stations.push(prefix[i * (prefix.len() - 1) / 9]);
				}
				stations.sort_by(f32::total_cmp);
				stations.dedup_by(|a, b| (*a - *b).abs() < 0.1);
				for distance in stations {
					let a_distance = (distance - 5.0).max(0.0);
					let b_distance = (distance + 5.0).min(path.length);
					pairs.push((
						0,
						path.at(a_distance),
						path.at(b_distance),
						a_distance,
						b_distance,
						path.level_at(&reach.levels, a_distance),
						path.level_at(&reach.levels, b_distance),
					));
				}
			}
			for (i, edge) in reach.path.windows(2).enumerate() {
				// Exact vertex levels avoid reprojecting cumulative f32
				// distances across very short or very steep segments.
				pairs.push((
					1,
					edge[0],
					edge[1],
					prefix[i],
					prefix[i + 1],
					reach.levels[i],
					reach.levels[i + 1],
				));
			}
			for (method, a, b, a_distance, b_distance, planned_a, planned_b) in pairs {
				let touches_lake = inside_lake(&graph.plan, a) || inside_lake(&graph.plan, b);

				let near_junction = a_distance < reach.channel_half_width * 2.0
					|| path.length - b_distance < reach.channel_half_width * 2.0;
				let other_reach = corridors.iter().filter(|(r, _, _)| r.key != reach.key).any(
					|(other, lo, hi)| {
						[a, b].into_iter().any(|p| {
							p.cmpge(*lo).all()
								&& p.cmple(*hi).all() && terrain_stamps::closest_on_polyline(
								&other.path,
								p,
							)
							.distance <= other.channel_half_width
						})
					},
				);
				let (first, multi_a) = surface_sample(&mut cx, &layout, &mut cache, a);
				let (last, multi_b) = surface_sample(&mut cx, &layout, &mut cache, b);
				let multi = multi_a || multi_b;
				let label =
					if method == 0 { "prior_short_pair" } else { "planned_interval_endpoints" };
				let valid = first.zip(last).filter(|(a, b)| a.is_finite() && b.is_finite());
				let rise = valid.map(|(a, b)| b - a).unwrap_or(f32::INFINITY);
				if rise > RISE_TOLERANCE {
					worst.push((
						rise,
						reach.key,
						label,
						a,
						b,
						first,
						last,
						other_reach,
						near_junction,
						multi,
					));
					worst.sort_by(|a, b| b.0.total_cmp(&a.0));
					worst.truncate(4);
				}
				let Some((first, last)) = valid else {
					missing_pairs[method] += 1;
					continue;
				};
				let error = (first - planned_a).abs().max((last - planned_b).abs());
				max_plan_error = max_plan_error.max(error);
				if method == 1 && error > RISE_TOLERANCE {
					failures.push(format!(
						"seed={world_seed} reach={} endpoint error={error} at {a:?} to {b:?}",
						reach.key
					));
				}
				if touches_lake {
					lake_pairs[method] += 1;
					lake.add(rise);
					continue;
				}
				all.add(rise);
				if method == 0 {
					prior.add(rise);
				} else {
					endpoints.add(rise);
				}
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
		// Historical seed42 crossing is reported even if rerouting moves it
		// off-channel; it never replaces or filters the current plan coverage.
		if world_seed == 42 {
			let key = 12886208813354964481_u64;
			let a = Vec2::new(24484.137, 3259.4102);
			let b = Vec2::new(24479.422, 3268.2295);
			let reach = graph.plan.reaches.iter().find(|r| r.key == key);
			let corridor_distance =
				reach.map(|r| terrain_stamps::closest_on_polyline(&r.path, a).distance);
			let first = surface_sample(&mut cx, &layout, &mut cache, a).0;
			let last = surface_sample(&mut cx, &layout, &mut cache, b).0;
			eprintln!("channel-downhill-historical seed=42 key={key} a={a:?} b={b:?} corridor_distance_m={corridor_distance:?} surfaces={first:?}/{last:?} rise_m={:?}",first.zip(last).map(|(a,b)|b-a));
		}
		// Categories intentionally overlap. Only prior/endpoint method counts
		// partition evaluated pairs; the other category counts must not be summed.
		for (class, counts) in [
			("all_exposed", &all),
			("lake_and_mouth", &lake),
			("prior_short_pairs", &prior),
			("planned_interval_endpoints", &endpoints),
			("single_contributor_away_from_junction", &isolated),
			("other_reach_corridor_overlap", &overlap),
			("near_graph_junction", &junction),
			("multiple_surface_contributors", &multiple),
		] {
			counts.print(world_seed, class);
		}
		eprintln!("channel-downhill-summary seed={world_seed} reaches={} planned_intervals={planned_intervals} planned_rising_intervals={planned_rises} planned_invalid={planned_invalid} lake_pairs_prior={} lake_pairs_endpoints={} missing_surface_pairs_prior={} missing_surface_pairs_endpoints={} maximum_surface_plan_difference_m={max_plan_error:.6} hydro_cells={} unique_surface_queries={} worst_actual={worst:?} worst_planned={worst_planned:?}",graph.plan.reaches.len(),lake_pairs[0],lake_pairs[1],missing_pairs[0],missing_pairs[1],storage.len::<HydroComplexCell>(),cache.len());
		if planned_rises > 0
			|| planned_invalid > 0
			|| lake.rising > 0
			|| all.rising > 0
			|| missing_pairs.iter().any(|&n| n > 0)
			|| prior.pairs <= 100
			|| endpoints.pairs == 0
		{
			failures.push(format!("seed={world_seed}: planned_rises={planned_rises} planned_invalid={planned_invalid} runtime_rises={} missing_prior={} missing_endpoints={} prior_pairs={} endpoint_pairs={}",all.rising+lake.rising,missing_pairs[0],missing_pairs[1],prior.pairs,endpoints.pairs));
		}
	}
	if total_sites == 0 {
		failures.push("no authored grade breaks across production seeds".to_owned());
	}
	anyhow::ensure!(
		failures.is_empty(),
		"downhill regression failed after all eight seeds:\n{}",
		failures.join("\n")
	);
	Ok(())
}
