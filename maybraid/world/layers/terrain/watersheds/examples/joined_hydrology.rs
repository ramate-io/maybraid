//! Deterministic field capture, sampled from production HydroNode/HydroComplex.
//! cargo run -p terrain-watersheds --example joined_hydrology -- /tmp/joined.ppm
//! Panels: original recipe + water, revised + water, revised dry bed.
use bevy_math::Vec2;
use procedural_common::Bounds2;
use std::{fs, io::Write, time::Instant};
use terrain_stamps::RegionNoise;
use terrain_watersheds::{
	Ellipse, HydroBackfill, HydroComplex, HydroElevation, HydroFootprint, HydroNode, HydroParams,
	HydroPrimitive, RadialBowl, ReachProfile, ReachSegment, ResidualBackfill, RimBackfill,
};

fn fixture(revised: bool) -> HydroComplex {
	let mut nodes = Vec::new();
	let mask = ResidualBackfill::ellipse(Vec2::new(0.0, 10.0), Vec2::new(15.0, 7.0), 1.0);
	for (i, center) in [Vec2::new(-29.0, 0.0), Vec2::new(29.0, 0.0)].into_iter().enumerate() {
		let mut params = HydroParams::default();
		params.rim.width = 8.0;
		params.apron.width = 18.0;
		// Northern cliffs, southern beaches share the same starting terrain.
		params.rim.minimum_containment = revised;
		let recipe = RimBackfill {
			noise: RegionNoise::from_seed(94 + i as u32, 0.05, 8.0),
			band: 10.0,
			add_only: true,
		};
		let mut node = HydroNode::new(
			HydroPrimitive {
				footprint: HydroFootprint::Ellipse(Ellipse {
					center,
					radii: Vec2::new(43.0, 35.0),
					rotation: 0.0,
				}),
				elevation: HydroElevation::Radial(RadialBowl { surface: 30.0, center_depth: 10.0 }),
				influence_pad: 0.0,
			},
			params,
			0.0,
		);
		node.backfill = Some(if revised {
			HydroBackfill::ExposedRim(recipe)
		} else {
			HydroBackfill::Rim(recipe)
		});
		if revised {
			node = node.with_body_key(91).with_residual(mask.clone());
		}
		nodes.push(node);
	}
	for (a, b, levels) in [
		(Vec2::new(-95.0, -38.0), Vec2::new(-40.0, 0.0), [34.0, 30.0]),
		(Vec2::new(-50.0, 0.0), Vec2::new(50.0, 0.0), [30.0, 30.0]),
		(Vec2::new(50.0, 0.0), Vec2::new(105.0, -30.0), [30.0, 27.0]),
	] {
		let mut node = HydroNode::new(
			HydroPrimitive {
				footprint: HydroFootprint::Reach(ReachSegment { a, b, half_width: 8.0 }),
				elevation: HydroElevation::Reach(ReachProfile {
					surface_a: levels[0],
					surface_b: levels[1],
					center_depth: 4.0,
				}),
				influence_pad: 0.0,
			},
			HydroParams::default(),
			0.0,
		);
		if revised {
			node = node
				.with_body_key(91)
				.with_reserved_clearance(2.5)
				.with_downstream(b - a, 20_000.0);
		}
		nodes.push(node);
	}
	HydroComplex::new(Bounds2::from_xz(-120.0, -85.0, 120.0, 85.0), 91).with_hydro(nodes)
}

fn incoming(p: Vec2) -> f32 {
	let ridge = 32.0 * (-((p.x / 16.0).powi(2) + ((p.y - 22.0) / 16.0).powi(2))).exp();
	32.0 + ridge + 0.35 * p.y.max(0.0) + 1.5 * (p.x * 0.05).sin()
}

fn main() -> anyhow::Result<()> {
	let destination = std::env::args().nth(1).unwrap_or_else(|| "/tmp/joined-hydrology.ppm".into());
	let start = Instant::now();
	let before = fixture(false);
	let after = fixture(true);
	let build_us = start.elapsed().as_micros();
	let width = 320;
	let height = 240;
	let mut image = Vec::with_capacity(width * height * 3 * 3);
	let start = Instant::now();
	let mut min_clearance = f32::INFINITY;
	for x in -45..=90 {
		let p = if x <= 50 {
			Vec2::new(x as f32, 0.0)
		} else {
			Vec2::new(x as f32, -(x - 50) as f32 * 30.0 / 55.0)
		};
		if let Some(w) = after.surface_at(p.x, p.y) {
			min_clearance = min_clearance.min(w - after.modify_elevation(incoming(p), p.x, p.y));
		}
	}
	for row in 0..height {
		for panel in 0..3 {
			let hydro = if panel == 0 { &before } else { &after };
			for col in 0..width {
				let p = Vec2::new(
					-120.0 + (col as f32 + 0.5) * 240.0 / width as f32,
					85.0 - (row as f32 + 0.5) * 170.0 / height as f32,
				);
				let h = hydro.modify_elevation(incoming(p), p.x, p.y);
				let hx = hydro.modify_elevation(incoming(p + Vec2::X), p.x + 1.0, p.y);
				let hz = hydro.modify_elevation(incoming(p + Vec2::Y), p.x, p.y + 1.0);
				let light = (0.72 - 0.12 * (hx - h) + 0.08 * (hz - h)).clamp(0.25, 1.1);
				let depth = hydro.surface_at(p.x, p.y).map(|w| w - h).unwrap_or(0.0);
				let rgb = if panel < 2 && depth > 0.0 {
					let t = (depth / 10.0).clamp(0.0, 1.0);
					[30.0 - 15.0 * t, 190.0 - 115.0 * t, 195.0 - 65.0 * t]
				} else {
					let t = ((h - 20.0) / 50.0).clamp(0.0, 1.0);
					[135.0 + 65.0 * t, 125.0 + 65.0 * t, 85.0 + 85.0 * t].map(|v| v * light)
				};
				image.extend(rgb.map(|v| v.clamp(0.0, 255.0) as u8));
			}
		}
	}
	let sample_ms = start.elapsed().as_millis();
	let mut output = fs::File::create(&destination)?;
	write!(output, "P6\n{} {}\n255\n", width * 3, height)?;
	output.write_all(&image)?;
	let metadata = format!(
		"seed=91\nworld_bounds_xz=-120,-85,120,85\nview=orthographic overhead north up\npanels=legacy wet,revised wet,revised dry\nresolution={}x{}\nnode_count={}\ncomplex_pair_build_us={}\nfield_samples={}\nsampling_ms={}\nprotected_route_min_clearance_m={}\nrender=CPU production field diagnostic, not engine material\n",
		width * 3,
		height,
		after.hydrology.len(),
		build_us,
		width * height * 9,
		sample_ms,
		min_clearance
	);
	fs::write(format!("{destination}.txt"), &metadata)?;
	println!("{}\n{}", destination, metadata);
	anyhow::ensure!(min_clearance >= 2.49, "protected route lost clearance");
	Ok(())
}
