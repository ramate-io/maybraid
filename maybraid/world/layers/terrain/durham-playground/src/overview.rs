//! CPU diagnostic images sampled from the production regional evaluator.
//! No Bevy app, renderer, terrain cells, meshes, or HCSG fine-grid requests.
use bevy::{prelude::*, shape::Aabb3d};
use clap::Args;
use durham::{terrain::regional::RegionalTerrain, TerrainConfig, TerrainStampConfigs};
use std::{io::Write, path::PathBuf, time::Instant};

#[derive(Args, Clone, Debug)]
pub struct OverviewOptions {
	#[arg(long, default_value = "captures/overview")]
	pub output: PathBuf,
	#[arg(long, default_value_t = 42)]
	pub seed: u32,
	/// Map center X Z in metres; image top is negative Z.
	#[arg(long, num_args = 2, allow_hyphen_values = true, default_values = ["20480", "20480"])]
	pub center: Vec<f32>,
	#[arg(long, default_value_t = 40960.0)]
	pub extent: f32,
	#[arg(long, default_value_t = 768)]
	pub pixels: usize,
	/// Export the previous base-noise field, NOT the previous complete Jersey world.
	#[arg(long)]
	pub legacy_base: bool,
	/// Also sample production basin realization, wet/dry maps and drainage graph.
	#[arg(long)]
	pub drainage: bool,
}

impl OverviewOptions {
	pub fn run(&self) -> Result<(), Box<dyn std::error::Error>> {
		if !(16..=2048).contains(&self.pixels)
			|| !self.extent.is_finite()
			|| self.extent <= 0.0
			|| self.center.iter().any(|x| !x.is_finite())
		{
			return Err("invalid overview extent/center/pixel count".into());
		}
		std::fs::create_dir_all(&self.output)?;
		let start = Instant::now();
		let center = Vec3::new(self.center[0], 0.0, self.center[1]);
		let bounds = Aabb3d::new(center, Vec3::new(self.extent * 0.5, 10000.0, self.extent * 0.5));
		let config = TerrainConfig::new(self.seed);
		let mut stamps = TerrainStampConfigs::from_world_seed(self.seed);
		stamps.character.enabled = !self.legacy_base;
		let regional = RegionalTerrain::from_config(&config, &stamps, bounds);
		let setup_ms = start.elapsed().as_secs_f64() * 1000.0;
		let sample_start = Instant::now();
		let n = self.pixels;
		let step = self.extent / (n - 1) as f32;
		let min = Vec2::new(self.center[0], self.center[1]) - Vec2::splat(self.extent * 0.5);
		let mut heights = Vec::with_capacity(n * n);
		let mut checksum = 0xcbf29ce484222325_u64;
		for z in 0..n {
			for x in 0..n {
				let p = min + Vec2::new(x as f32, z as f32) * step;
				let height = regional.height_at(p.x, p.y);
				if !height.is_finite() {
					return Err(format!("nonfinite sample at {p:?}").into());
				}
				checksum = (checksum ^ u64::from(height.to_bits())).wrapping_mul(0x100000001b3);
				heights.push(height);
			}
		}
		let sample_ms = sample_start.elapsed().as_secs_f64() * 1000.0;
		let mut slopes = Vec::with_capacity(n * n);
		let mut rgb = Vec::with_capacity(n * n * 3);
		let sun = Vec3::new(-0.5, 0.8, -0.3).normalize();
		for z in 0..n {
			for x in 0..n {
				let left = x.saturating_sub(1);
				let right = (x + 1).min(n - 1);
				let up = z.saturating_sub(1);
				let down = (z + 1).min(n - 1);
				let dx = (heights[z * n + right] - heights[z * n + left])
					/ ((right - left) as f32 * step);
				let dz =
					(heights[down * n + x] - heights[up * n + x]) / ((down - up) as f32 * step);
				let slope = Vec2::new(dx, dz).length();
				slopes.push(slope);
				let normal = Vec3::new(-dx, 1.0, -dz).normalize();
				let light = 0.38 + 0.62 * normal.dot(sun).max(0.0);
				let h = heights[z * n + x];
				let low = Vec3::new(0.26, 0.42, 0.28);
				let high = Vec3::new(0.69, 0.66, 0.52);
				let color = low.lerp(high, ((h + 200.0) / 1700.0).clamp(0.0, 1.0));
				let rock = Vec3::splat(0.57);
				let color = color.lerp(rock, (slope * 0.7).clamp(0.0, 0.75)) * light;
				rgb.extend(color.to_array().map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8));
			}
		}
		let mut image = std::fs::File::create(self.output.join("regional.ppm"))?;
		write!(image, "P6\n{n} {n}\n255\n")?;
		image.write_all(&rgb)?;
		let mut samples = std::fs::File::create(self.output.join("transect.csv"))?;
		writeln!(samples, "x,z,height,slope,relief,roughness,stamp_density,stamp_strength")?;
		for x in 0..n {
			let p = min + Vec2::new(x as f32, (n / 2) as f32) * step;
			let c = regional.character_at(p.x, p.y);
			writeln!(
				samples,
				"{},{},{},{},{},{},{},{}",
				p.x,
				p.y,
				heights[n / 2 * n + x],
				slopes[n / 2 * n + x],
				c.relief,
				c.roughness,
				c.stamp_density,
				c.stamp_strength
			)?;
		}
		heights.sort_by(f32::total_cmp);
		slopes.sort_by(f32::total_cmp);
		let summary = format!(
			"Durham coarse regional evaluator diagnostic (not a gameplay render)\n{self:#?}\nNo Jersey leaves, pocket water, final terrain cells or water shaders were generated.\nLegacy base is only the original base-noise field; it is not an exact pre-change full-world capture.\nTop=-Z; right=+X. Fixed height color range -200..1500m; slope hillshade.\nsetup_ms={setup_ms:.3}\nsample_ms={sample_ms:.3}\nns_per_sample={:.3}\nregional_authors={}\nsample_count={}\nsample_pitch_m={step}\nheight_min={}\nheight_median={}\nheight_max={}\nslope_p50={}\nslope_p95={}\nheight_checksum_fnv64={checksum:016x}\n",
			sample_ms * 1e6 / (n * n) as f64,
			regional.regions.len(),
			n * n,
			heights[0],
			heights[n * n / 2],
			heights[n * n - 1],
			slopes[n * n / 2],
			slopes[n * n * 95 / 100]
		);
		std::fs::write(self.output.join("settings.txt"), &summary)?;
		println!("{summary}");
		if self.drainage {
			crate::overview_hydrology::export(self, &regional)?;
		}
		Ok(())
	}
}
