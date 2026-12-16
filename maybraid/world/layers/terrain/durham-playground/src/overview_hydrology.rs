//! Optional coarse drainage diagnostics: production planner, realization and local hydro index.
use crate::overview::OverviewOptions;
use bevy::prelude::*;
use durham::{
	terrain::{
		regional::RegionalTerrain,
		watersheds::{BasinFeatureCell, DrainageComplexCell, DrainageLayout},
	},
	TerrainConfig, TerrainStampConfigs,
};

use std::{fmt::Write as _, io::Write as _, time::Instant};
use terrain_watersheds::{BasinPlan, BasinPlanningConfig, HydroComplex};

struct Owner {
	plan: BasinPlan,
	features: Vec<BasinFeatureCell>,
	hydro: HydroComplex,
}

pub(crate) fn export(
	options: &OverviewOptions,
	regional: &RegionalTerrain,
) -> Result<(), Box<dyn std::error::Error>> {
	let started = Instant::now();
	let config = BasinPlanningConfig::default();
	let size = config.complex_size();
	let map_min =
		Vec2::new(options.center[0], options.center[1]) - Vec2::splat(options.extent * 0.5);
	let map_max = map_min + Vec2::splat(options.extent);
	let first = (map_min / size).floor().as_ivec2();
	let last = (map_max / size).ceil().as_ivec2();
	if (last.x - first.x) * (last.y - first.y) > 64 {
		return Err("overview supports at most 64 regional tiles".into());
	}
	let terrain_config = TerrainConfig::new(options.seed);
	let mut stamps = TerrainStampConfigs::from_world_seed(options.seed);
	stamps.character.enabled = !options.legacy_base;
	let mut owners = Vec::new();
	for z in first.y..last.y {
		for x in first.x..last.x {
			let center = (Vec2::new(x as f32, z as f32) + Vec2::splat(0.5)) * size;
			let bounds = DrainageLayout::owner(&config, options.seed, center);
			if owners.iter().any(|owner: &Owner| owner.plan.bounds.contains(center)) {
				continue;
			}
			// A cropped lake view must still plan from its complete owner allocation.
			let field = RegionalTerrain::from_config(&terrain_config, &stamps, bounds);
			let plan = DrainageComplexCell::build_plan(bounds, options.seed, &config, |p| {
				field.height_at(p.x, p.y)
			});
			if plan.reaches.is_empty() || !plan.is_valid() {
				return Err("invalid production basin plan".into());
			}
			let features: Vec<_> = plan
				.features
				.iter()
				.map(|f| {
					BasinFeatureCell::realize(bounds, &plan, f)
						.ok_or_else(|| format!("feature {} failed support validation", f.slot))
				})
				.collect::<Result<_, _>>()?;
			let nodes = features.iter().flat_map(|f| f.nodes.clone()).collect();
			let hydro = HydroComplex::new(plan.bounds, options.seed).with_hydro(nodes);
			owners.push(Owner { plan, features, hydro });
		}
	}
	let setup_ms = started.elapsed().as_secs_f64() * 1000.0;
	let sample_start = Instant::now();
	let n = options.pixels;
	let pitch = options.extent / (n - 1) as f32;
	let mut beds = Vec::with_capacity(n * n);
	let mut depths = Vec::with_capacity(n * n);
	let mut checksum = 0xcbf29ce484222325_u64;
	for z in 0..n {
		for x in 0..n {
			let p = map_min + Vec2::new(x as f32, z as f32) * pitch;
			let mut bed = regional.height_at(p.x, p.y);
			for owner in owners.iter().filter(|o| o.plan.bounds.contains(p)) {
				for feature in &owner.features {
					if p.x >= feature.cell.min.x
						&& p.x <= feature.cell.max.x
						&& p.y >= feature.cell.min.z
						&& p.y <= feature.cell.max.z
					{
						bed = feature.stamps.apply_elevation(bed, p.x, p.y);
					}
				}
			}
			for owner in owners.iter().filter(|o| o.plan.bounds.contains(p)) {
				bed = owner.hydro.modify_elevation(bed, p.x, p.y);
			}
			let surface = owners
				.iter()
				.filter(|o| o.plan.bounds.contains(p))
				.filter_map(|o| o.hydro.surface_at(p.x, p.y))
				.fold(f32::NEG_INFINITY, f32::max);
			let depth = (surface - bed).max(0.0);
			if !bed.is_finite() || !depth.is_finite() {
				return Err("nonfinite coarse hydrology sample".into());
			}
			beds.push(bed);
			depths.push(depth);
			checksum = (checksum ^ u64::from(bed.to_bits())).wrapping_mul(0x100000001b3);
			checksum = (checksum ^ u64::from(depth.to_bits())).wrapping_mul(0x100000001b3);
		}
	}
	let sample_ms = sample_start.elapsed().as_secs_f64() * 1000.0;
	for (name, water) in [("drainage-wet.ppm", true), ("drainage-dry.ppm", false)] {
		let mut file = std::fs::File::create(options.output.join(name))?;
		write!(file, "P6\n{n} {n}\n255\n")?;
		let mut rgb = Vec::with_capacity(n * n * 3);
		for z in 0..n {
			for x in 0..n {
				let i = z * n + x;
				let left = x.saturating_sub(1);
				let right = (x + 1).min(n - 1);
				let up = z.saturating_sub(1);
				let down = (z + 1).min(n - 1);
				let dx =
					(beds[z * n + right] - beds[z * n + left]) / ((right - left) as f32 * pitch);
				let dz = (beds[down * n + x] - beds[up * n + x]) / ((down - up) as f32 * pitch);
				let normal = Vec3::new(-dx, 1.0, -dz).normalize();
				let light =
					0.38 + 0.62 * normal.dot(Vec3::new(-0.5, 0.8, -0.3).normalize()).max(0.0);
				let mut color = Vec3::new(0.26, 0.42, 0.28).lerp(
					Vec3::new(0.69, 0.66, 0.52),
					((beds[i] + 200.0) / 1700.0).clamp(0.0, 1.0),
				) * light;
				if water && depths[i] > 0.0 {
					color = Vec3::new(0.17, 0.65, 0.65)
						.lerp(Vec3::new(0.035, 0.16, 0.32), (depths[i] / 40.0).clamp(0.0, 1.0));
				}
				rgb.extend(color.to_array().map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8));
			}
		}
		file.write_all(&rgb)?;
	}
	let mut graph=String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1200\" height=\"1280\" viewBox=\"0 0 1200 1280\"><defs><marker id=\"arrow\" markerWidth=\"8\" markerHeight=\"8\" refX=\"7\" refY=\"3\" orient=\"auto\"><path d=\"M0,0 L0,6 L8,3 z\" fill=\"#123d66\"/></marker></defs><rect width=\"1200\" height=\"1280\" fill=\"#f0efe2\"/><text x=\"20\" y=\"30\" font-size=\"23\">Generated drainage graph: arrows downstream; labels resting metres</text><text x=\"20\" y=\"56\" font-size=\"16\">Ellipses are planned lake lobes, not final wet shoreline. Boxes reserve full feature effects.</text><g transform=\"translate(0 80)\">");
	let project = |p: Vec2| (p - map_min) / options.extent * 1200.0;
	let mut points = std::fs::File::create(options.output.join("basin-points.csv"))?;
	writeln!(points, "key,x,z,surface,area,lake_group,closed")?;
	let mut reaches = std::fs::File::create(options.output.join("basin-reaches.csv"))?;
	writeln!(
		reaches,
		"key,from,to,start_level,end_level,area,channel_half_width,valley_half_width"
	)?;
	let mut islands = std::fs::File::create(options.output.join("island-reaches.csv"))?;
	writeln!(islands, "lake,catchment,from,to,station,x,z,level,area,half_width,sea,pond_radius")?;
	for owner in &owners {
		for f in &owner.plan.features {
			for child in f.lake_grade.iter().flat_map(|g| &g.catchments) {
				let sea = child
					.points
					.iter()
					.find(|p| child.candidate_outlets.contains(&p.key))
					.ok_or("missing island outlet")?
					.surface;
				for r in &child.reaches {
					for (i, (p, h)) in r.path.iter().zip(&r.levels).enumerate() {
						writeln!(
							islands,
							"{},{},{},{},{},{},{},{},{},{},{},{}",
							f.body_key,
							child.hydraulic_body_key(),
							r.from.0,
							r.to.0,
							i,
							p.x,
							p.y,
							h,
							r.contributing_area,
							r.channel_half_width,
							sea,
							child
								.points
								.iter()
								.find(|p| p.key == r.from)
								.map_or(0.0, |p| p.radii.x)
						)?;
					}
				}
			}
		}
		for feature in &owner.plan.features {
			let p = project(feature.max_effect_bounds.min);
			let e = (feature.max_effect_bounds.max - feature.max_effect_bounds.min)
				/ options.extent
				* 1200.0;
			write!(graph,"<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"#a3aa92\" stroke-dasharray=\"3 5\"/>",p.x,p.y,e.x,e.y)?;
		}
		for reach in &owner.plan.reaches {
			let path = reach
				.path
				.iter()
				.map(|p| {
					let q = project(*p);
					format!("{},{}", q.x, q.y)
				})
				.collect::<Vec<_>>()
				.join(" ");
			write!(graph,"<polyline points=\"{path}\" fill=\"none\" stroke=\"#123d66\" stroke-width=\"2\" marker-end=\"url(#arrow)\"/>")?;
			writeln!(
				reaches,
				"{},{},{},{},{},{},{},{}",
				reach.key,
				reach.from.0,
				reach.to.0,
				reach.levels.first().copied().unwrap_or(0.0),
				reach.levels.last().copied().unwrap_or(0.0),
				reach.contributing_area,
				reach.channel_half_width,
				reach.valley_half_width
			)?;
		}
		for point in &owner.plan.points {
			let p = project(point.position);
			if point.lake_group.is_some() {
				write!(graph,"<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"#37a4b8\" fill-opacity=\"0.4\" stroke=\"#16758d\" transform=\"rotate({} {} {})\"/>",p.x,p.y,point.radii.x/options.extent*1200.0,point.radii.y/options.extent*1200.0,point.rotation.to_degrees(),p.x,p.y)?;
			}
			write!(graph,"<circle cx=\"{}\" cy=\"{}\" r=\"3\" fill=\"#142c32\"/><text x=\"{}\" y=\"{}\" font-size=\"11\">{:.1}</text>",p.x,p.y,p.x+5.0,p.y-4.0,point.surface)?;
			writeln!(
				points,
				"{},{},{},{},{},{:?},{}",
				point.key.0,
				point.position.x,
				point.position.y,
				point.surface,
				point.contributing_area,
				point.lake_group,
				owner.plan.closed
			)?;
		}
		for outlet in &owner.plan.candidate_outlets {
			if let Some(point) = owner.plan.points.iter().find(|p| p.key == *outlet) {
				let p = project(point.position);
				write!(graph,"<circle cx=\"{}\" cy=\"{}\" r=\"8\" fill=\"none\" stroke=\"#d85a32\" stroke-width=\"3\"/>",p.x,p.y)?;
			}
		}
	}
	graph.push_str("</g></svg>");
	std::fs::write(options.output.join("drainage-graph.svg"), graph)?;
	let summary=format!("Coarse production drainage diagnostic; excludes Jersey/pocket detail and rendered water material.\nsettings={options:#?}\nsetup_ms={setup_ms:.3}\nsample_ms={sample_ms:.3}\nns_per_sample={:.3}\nowners={}\nfeatures={}\nhydro_nodes={}\nwet_pixels={}\nsample_pitch_m={pitch}\nchecksum_fnv64={checksum:016x}\n",sample_ms*1e6/(n*n) as f64,owners.len(),owners.iter().map(|o|o.features.len()).sum::<usize>(),owners.iter().map(|o|o.hydro.hydrology.len()).sum::<usize>(),depths.iter().filter(|d|**d>0.0).count());
	std::fs::write(options.output.join("drainage-settings.txt"), &summary)?;
	println!("{summary}");
	Ok(())
}
