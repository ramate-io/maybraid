//! Env-gated playground captures (`MAYBRAID_CAPTURE_DIR`).
//!
//! Still size is 960×540.

use std::path::PathBuf;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Capturing, Screenshot, save_to_disk};
use vegetation_bush_field::BushGroveCatalog;
use vegetation_grass_field::GrassGroveCatalog;
use vegetation_shaders::wesl::WindInputs;
use vegetation_tree_field::{
	LeafCloseStyle, TreeFieldSettings, TreeGpuDiagnostics, TreeGpuSnapshot, TreeGroveCatalog,
};

use crate::camera::{CameraController, yaw_pitch};
use crate::kit;
use crate::scene;
use crate::world;

pub const CAPTURE_DIR_ENV: &str = "MAYBRAID_CAPTURE_DIR";
pub const CAPTURE_WIDTH: u32 = 960;
pub const CAPTURE_HEIGHT: u32 = 540;
const WARMUP_FRAMES: u32 = 160;
const SETTLE_FRAMES: u32 = 48;
const SETTLE_SKIP_FRAMES: u32 = 12;
const SAVE_FRAMES: u32 = 28;

const ORBIT: (Vec3, Vec3) = (Vec3::new(16.5, 8.2, 18.0), Vec3::new(0.0, 7.0, 0.0));
const OVERHEAD: (Vec3, Vec3) = (Vec3::new(1.4, 28.0, 1.1), Vec3::new(0.0, 0.0, 0.0));
const UNDERSIDE: (Vec3, Vec3) = (Vec3::new(3.2, 1.55, 4.6), Vec3::new(0.2, 10.4, 0.0));
const CLOSE: (Vec3, Vec3) = (Vec3::new(8.2, 9.4, 7.4), Vec3::new(0.4, 8.6, 0.2));
const LEAF_CLOSE: (Vec3, Vec3) = (Vec3::new(4.9, 8.85, 4.5), Vec3::new(3.3, 8.45, 2.9));
const LEAFLESS: (Vec3, Vec3) = (Vec3::new(22.5, 9.0, -1.5), Vec3::new(16.0, 7.2, -8.0));
const GROVE: (Vec3, Vec3) = (Vec3::new(2.0, 9.5, 48.0), Vec3::new(22.0, 8.0, 22.0));
const GROVE_FULL: (Vec3, Vec3) = (Vec3::new(20.0, 11.0, 46.0), Vec3::new(22.0, 8.0, 22.0));
const SLOPE: (Vec3, Vec3) = (Vec3::new(8.0, 8.5, 22.0), Vec3::new(32.0, 7.0, 6.0));
const LOD: (Vec3, Vec3) = (Vec3::new(-10.0, 14.0, 40.0), Vec3::new(44.0, 10.0, 10.0));
const GUST: (Vec3, Vec3) = (Vec3::new(15.8, 8.0, 17.2), Vec3::new(0.0, 7.0, 0.0));
const WILLOW_FULL: (Vec3, Vec3) = (Vec3::new(17.2, 6.0, 15.8), Vec3::new(0.0, 5.4, 0.0));
const WILLOW_DRAPE: (Vec3, Vec3) = (Vec3::new(4.7, 5.15, 4.1), Vec3::new(2.1, 4.55, 1.7));

#[derive(Component)]
pub struct KeySun;

#[derive(Component)]
pub struct FillSky;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureMode {
	Gpu,
	Kit,
	Leafless,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureScene {
	#[allow(dead_code)]
	Default,
	Close,
	Grove,
	Slope,
	Lod,
	Willow,
	WorldForest,
	WorldWalk,
	WorldFar,
	Pilot(crate::pilot::PilotGrove),
}

#[derive(Clone, Copy, Debug)]
pub struct CaptureShot {
	pub name: &'static str,
	pub camera: Vec3,
	pub look_at: Vec3,
	pub mode: CaptureMode,
	pub scene: CaptureScene,
	pub gust: bool,
	pub leaf_style: Option<LeafCloseStyle>,
}

impl CaptureShot {
	pub const fn gpu(name: &'static str, pose: (Vec3, Vec3), scene: CaptureScene) -> Self {
		Self {
			name,
			camera: pose.0,
			look_at: pose.1,
			mode: CaptureMode::Gpu,
			scene,
			gust: false,
			leaf_style: None,
		}
	}

	pub const fn kit(name: &'static str, pose: (Vec3, Vec3)) -> Self {
		Self {
			name,
			camera: pose.0,
			look_at: pose.1,
			mode: CaptureMode::Kit,
			scene: CaptureScene::Close,
			gust: false,
			leaf_style: None,
		}
	}

	pub const fn leafless(name: &'static str, pose: (Vec3, Vec3)) -> Self {
		Self {
			name,
			camera: pose.0,
			look_at: pose.1,
			mode: CaptureMode::Leafless,
			scene: CaptureScene::Close,
			gust: false,
			leaf_style: None,
		}
	}

	pub const fn with_gust(mut self) -> Self {
		self.gust = true;
		self
	}

	pub const fn with_leaves(mut self, style: LeafCloseStyle) -> Self {
		self.leaf_style = Some(style);
		self
	}

	pub const fn with_scene(mut self, scene: CaptureScene) -> Self {
		self.scene = scene;
		self
	}

	pub fn apply_world(self, world: &mut World) {
		kit::clear_kit(world);
		if let CaptureScene::Pilot(kind) = self.scene {
			if self.name.contains("-retired-") {
				crate::scene::clear_patches(world);
			} else {
				crate::pilot::spawn(world, kind, self.mode == CaptureMode::Gpu);
			}
			{
				let mut clock = world.resource_mut::<Time<Virtual>>();
				*clock = Time::<Virtual>::default();
				clock.pause();
			}
			let mut settings = world.resource_mut::<TreeFieldSettings>();
			settings.wind = WindInputs { strength_m: 0.0, ..WindInputs::gentle_botw(0.0) };
			settings.max_per_lod = 262_144;
			settings.lod = vegetation_shaders::wesl::LodThresholds::grove_tree();
			settings.freeze_time_s = Some(0.0);
			settings.diagnostics = true;
			return;
		}
		match self.mode {
			CaptureMode::Gpu => match self.scene {
				CaptureScene::Close => scene::spawn_close_only(world),
				CaptureScene::Grove => {
					scene::clear_patches(world);
					scene::spawn_kind(world, scene::PatchKind::Grove);
				}
				CaptureScene::Slope => {
					scene::clear_patches(world);
					scene::spawn_kind(world, scene::PatchKind::Slope);
				}
				CaptureScene::Lod => {
					scene::clear_patches(world);
					scene::spawn_kind(world, scene::PatchKind::Lod);
				}
				CaptureScene::Willow => scene::spawn_willow_only(world),
				CaptureScene::WorldForest => {
					scene::clear_patches(world);
					world::spawn_world_forest(world, true);
				}
				CaptureScene::WorldWalk => {
					scene::clear_patches(world);
					world::spawn_world_walk(world, true);
				}
				CaptureScene::WorldFar => {
					scene::clear_patches(world);
					world::spawn_world_far(world, true);
				}
				CaptureScene::Pilot(_) => unreachable!("pilot handled above"),
				CaptureScene::Default => {
					scene::clear_patches(world);
					scene::spawn_default_scene_in_world(world);
				}
			},
			CaptureMode::Kit => match self.scene {
				CaptureScene::Grove => {
					scene::clear_patches(world);
					scene::spawn_kind(world, scene::PatchKind::Grove);
					kit::spawn_kit_from_patches(world);
					scene::clear_patches(world);
				}
				CaptureScene::WorldForest => {
					scene::clear_patches(world);
					world::spawn_world_forest(world, false);
				}
				CaptureScene::WorldWalk => {
					scene::clear_patches(world);
					world::spawn_world_walk(world, false);
				}
				CaptureScene::WorldFar => {
					scene::clear_patches(world);
					world::spawn_world_far(world, false);
				}
				_ => {
					scene::spawn_close_only(world);
					kit::spawn_kit_from_patches(world);
					scene::clear_patches(world);
				}
			},
			CaptureMode::Leafless => {
				scene::spawn_leafless_only(world);
			}
		}
		let mut settings = world.resource_mut::<TreeFieldSettings>();
		settings.wind =
			if self.gust { WindInputs::botw_gust(1.85) } else { WindInputs::gentle_botw(0.85) };
		settings.freeze_time_s = Some(if self.gust { 1.85 } else { 0.85 });
		settings.leaf_close_style = self.leaf_style;
		settings.diagnostics = true;
	}
}

pub const TREE_CAPTURE_SHOTS: &[CaptureShot] = &[
	CaptureShot::kit("pilot-jungle-structure-legacy", (Vec3::ZERO, Vec3::Y))
		.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle)),
	CaptureShot::gpu(
		"pilot-jungle-structure-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	),
	CaptureShot::kit(
		"pilot-palm-mid-legacy",
		(Vec3::new(50.0, 40.0, -460.0), Vec3::new(50.0, 15.0, 50.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Palm)),
	CaptureShot::gpu(
		"pilot-palm-mid-gpu",
		(Vec3::new(50.0, 40.0, -460.0), Vec3::new(50.0, 15.0, 50.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	),
	CaptureShot::kit(
		"pilot-jungle-mid-legacy",
		(Vec3::new(50.0, 40.0, -460.0), Vec3::new(50.0, 15.0, 50.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle)),
	CaptureShot::gpu(
		"pilot-jungle-mid-gpu",
		(Vec3::new(50.0, 40.0, -460.0), Vec3::new(50.0, 15.0, 50.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	),
	CaptureShot::kit(
		"pilot-temperate-mid-legacy",
		(Vec3::new(50.0, 40.0, -460.0), Vec3::new(50.0, 15.0, 50.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Temperate)),
	CaptureShot::gpu(
		"pilot-temperate-mid-gpu",
		(Vec3::new(50.0, 40.0, -460.0), Vec3::new(50.0, 15.0, 50.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Temperate),
	),
	CaptureShot::kit(
		"pilot-route-admitted-legacy",
		(Vec3::new(50.0, 12.0, -35.0), Vec3::new(50.0, 10.0, 50.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Palm)),
	CaptureShot::kit(
		"pilot-route-retired-legacy",
		(Vec3::new(50.0, 12.0, -35.0), Vec3::new(50.0, 10.0, 50.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Palm)),
	CaptureShot::kit(
		"pilot-route-reentry-legacy",
		(Vec3::new(50.0, 12.0, -35.0), Vec3::new(50.0, 10.0, 50.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Palm)),
	CaptureShot::gpu(
		"pilot-route-admitted-gpu",
		(Vec3::new(50.0, 12.0, -35.0), Vec3::new(50.0, 10.0, 50.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	),
	CaptureShot::gpu(
		"pilot-route-retired-gpu",
		(Vec3::new(50.0, 12.0, -35.0), Vec3::new(50.0, 10.0, 50.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	),
	CaptureShot::gpu(
		"pilot-route-reentry-gpu",
		(Vec3::new(50.0, 12.0, -35.0), Vec3::new(50.0, 10.0, 50.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	),
	CaptureShot::kit(
		"pilot-palm-close-legacy",
		(Vec3::new(50.0, 18.0, -30.0), Vec3::new(50.0, 12.0, 50.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Palm)),
	CaptureShot::gpu(
		"pilot-palm-close-gpu",
		(Vec3::new(50.0, 18.0, -30.0), Vec3::new(50.0, 12.0, 50.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	),
	CaptureShot::kit(
		"pilot-palm-edge-legacy",
		(Vec3::new(50.0, 12.0, -35.0), Vec3::new(50.0, 10.0, 50.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Palm)),
	CaptureShot::gpu(
		"pilot-palm-edge-gpu",
		(Vec3::new(50.0, 12.0, -35.0), Vec3::new(50.0, 10.0, 50.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	),
	CaptureShot::kit(
		"pilot-palm-interior-legacy",
		(Vec3::new(50.0, 2.0, 40.0), Vec3::new(65.0, 10.0, 80.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Palm)),
	CaptureShot::gpu(
		"pilot-palm-interior-gpu",
		(Vec3::new(50.0, 2.0, 40.0), Vec3::new(65.0, 10.0, 80.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	),
	CaptureShot::kit(
		"pilot-palm-far-legacy",
		(Vec3::new(50.0, 40.0, -650.0), Vec3::new(50.0, 15.0, 50.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Palm)),
	CaptureShot::gpu(
		"pilot-palm-far-gpu",
		(Vec3::new(50.0, 40.0, -650.0), Vec3::new(50.0, 15.0, 50.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	),
	CaptureShot::kit(
		"pilot-jungle-close-legacy",
		(Vec3::new(50.0, 18.0, -30.0), Vec3::new(50.0, 12.0, 50.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle)),
	CaptureShot::gpu(
		"pilot-jungle-close-gpu",
		(Vec3::new(50.0, 18.0, -30.0), Vec3::new(50.0, 12.0, 50.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	),
	CaptureShot::kit(
		"pilot-jungle-edge-legacy",
		(Vec3::new(50.0, 12.0, -35.0), Vec3::new(50.0, 10.0, 50.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle)),
	CaptureShot::gpu(
		"pilot-jungle-edge-gpu",
		(Vec3::new(50.0, 12.0, -35.0), Vec3::new(50.0, 10.0, 50.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	),
	CaptureShot::kit(
		"pilot-jungle-interior-legacy",
		(Vec3::new(50.0, 2.0, 40.0), Vec3::new(65.0, 10.0, 80.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle)),
	CaptureShot::gpu(
		"pilot-jungle-interior-gpu",
		(Vec3::new(50.0, 2.0, 40.0), Vec3::new(65.0, 10.0, 80.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	),
	CaptureShot::kit(
		"pilot-jungle-far-legacy",
		(Vec3::new(50.0, 40.0, -650.0), Vec3::new(50.0, 15.0, 50.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle)),
	CaptureShot::gpu(
		"pilot-jungle-far-gpu",
		(Vec3::new(50.0, 40.0, -650.0), Vec3::new(50.0, 15.0, 50.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	),
	CaptureShot::kit(
		"pilot-temperate-close-legacy",
		(Vec3::new(50.0, 18.0, -30.0), Vec3::new(50.0, 12.0, 50.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Temperate)),
	CaptureShot::gpu(
		"pilot-temperate-close-gpu",
		(Vec3::new(50.0, 18.0, -30.0), Vec3::new(50.0, 12.0, 50.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Temperate),
	),
	CaptureShot::kit(
		"pilot-temperate-edge-legacy",
		(Vec3::new(50.0, 12.0, -35.0), Vec3::new(50.0, 10.0, 50.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Temperate)),
	CaptureShot::gpu(
		"pilot-temperate-edge-gpu",
		(Vec3::new(50.0, 12.0, -35.0), Vec3::new(50.0, 10.0, 50.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Temperate),
	),
	CaptureShot::kit(
		"pilot-temperate-interior-legacy",
		(Vec3::new(50.0, 2.0, 40.0), Vec3::new(65.0, 10.0, 80.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Temperate)),
	CaptureShot::gpu(
		"pilot-temperate-interior-gpu",
		(Vec3::new(50.0, 2.0, 40.0), Vec3::new(65.0, 10.0, 80.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Temperate),
	),
	CaptureShot::kit(
		"pilot-temperate-far-legacy",
		(Vec3::new(50.0, 40.0, -650.0), Vec3::new(50.0, 15.0, 50.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Temperate)),
	CaptureShot::gpu(
		"pilot-temperate-far-gpu",
		(Vec3::new(50.0, 40.0, -650.0), Vec3::new(50.0, 15.0, 50.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Temperate),
	),
	CaptureShot::kit(
		"pilot-mixed-legacy",
		(Vec3::new(-85.0, 55.0, -90.0), Vec3::new(100.0, 15.0, 100.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Mixed)),
	CaptureShot::gpu(
		"pilot-mixed-gpu",
		(Vec3::new(-85.0, 55.0, -90.0), Vec3::new(100.0, 15.0, 100.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Mixed),
	),
	CaptureShot::gpu("canopy-orbit", ORBIT, CaptureScene::Close),
	CaptureShot::kit("kit-orbit", ORBIT),
	CaptureShot::gpu("canopy-overhead", OVERHEAD, CaptureScene::Close),
	CaptureShot::gpu("canopy-underside", UNDERSIDE, CaptureScene::Close),
	CaptureShot::leafless("wood-leafless", LEAFLESS),
	CaptureShot::gpu("canopy-close", CLOSE, CaptureScene::Close),
	CaptureShot::kit("kit-close", CLOSE),
	CaptureShot::gpu("canopy-leaf-close", LEAF_CLOSE, CaptureScene::Close),
	CaptureShot::gpu("canopy-leaf-close-dither", LEAF_CLOSE, CaptureScene::Close)
		.with_leaves(LeafCloseStyle::Dither),
	CaptureShot::gpu("canopy-leaf-close-smooth", LEAF_CLOSE, CaptureScene::Close)
		.with_leaves(LeafCloseStyle::Smooth),
	CaptureShot::gpu("canopy-leaf-close-crisp", LEAF_CLOSE, CaptureScene::Close)
		.with_leaves(LeafCloseStyle::Crisp),
	CaptureShot::gpu("grove-edge", GROVE, CaptureScene::Grove),
	CaptureShot::kit("grove-edge-legacy", GROVE).with_scene(CaptureScene::Grove),
	CaptureShot::gpu("grove-edge-gpu", GROVE, CaptureScene::Grove),
	CaptureShot::gpu("grove", GROVE_FULL, CaptureScene::Grove),
	CaptureShot::kit("grove-legacy", GROVE_FULL).with_scene(CaptureScene::Grove),
	CaptureShot::gpu("grove-gpu", GROVE_FULL, CaptureScene::Grove),
	CaptureShot::gpu("slope-rake", SLOPE, CaptureScene::Slope),
	CaptureShot::gpu("lod-transition", LOD, CaptureScene::Lod),
	CaptureShot::gpu("wind-gust", GUST, CaptureScene::Close).with_gust(),
	CaptureShot::gpu("willow-full", WILLOW_FULL, CaptureScene::Willow),
	CaptureShot::gpu("willow-drape-close", WILLOW_DRAPE, CaptureScene::Willow),
	CaptureShot::gpu("willow-drape-close-dither", WILLOW_DRAPE, CaptureScene::Willow)
		.with_leaves(LeafCloseStyle::Dither),
	CaptureShot::gpu("willow-drape-close-crisp", WILLOW_DRAPE, CaptureScene::Willow)
		.with_leaves(LeafCloseStyle::Crisp),
	CaptureShot::gpu("willow-wind", WILLOW_FULL, CaptureScene::Willow).with_gust(),
	CaptureShot::kit("forest-vista-legacy", world::VISTA).with_scene(CaptureScene::WorldForest),
	CaptureShot::gpu("forest-vista-gpu", world::VISTA, CaptureScene::WorldForest),
	CaptureShot::kit("forest-edge-legacy", world::EDGE).with_scene(CaptureScene::WorldForest),
	CaptureShot::gpu("forest-edge-gpu", world::EDGE, CaptureScene::WorldForest),
	CaptureShot::kit("forest-floor-legacy", world::FLOOR).with_scene(CaptureScene::WorldForest),
	CaptureShot::gpu("forest-floor-gpu", world::FLOOR, CaptureScene::WorldForest),
	CaptureShot::kit("forest-far-legacy", world::FAR).with_scene(CaptureScene::WorldFar),
	CaptureShot::gpu("forest-far-gpu", world::FAR, CaptureScene::WorldFar),
	CaptureShot::kit("walk-start-legacy", world::WALK_START).with_scene(CaptureScene::WorldWalk),
	CaptureShot::gpu("walk-start-gpu", world::WALK_START, CaptureScene::WorldWalk),
	CaptureShot::kit("walk-mid-legacy", world::WALK_MID).with_scene(CaptureScene::WorldWalk),
	CaptureShot::gpu("walk-mid-gpu", world::WALK_MID, CaptureScene::WorldWalk),
	CaptureShot::kit("walk-end-legacy", world::WALK_END).with_scene(CaptureScene::WorldWalk),
	CaptureShot::gpu("walk-end-gpu", world::WALK_END, CaptureScene::WorldWalk),
];

#[derive(Resource, Debug)]
pub struct CaptureSession {
	pub dir: PathBuf,
	shots: Vec<CaptureShot>,
	phase: CapturePhase,
	dt_ms: Vec<f32>,
	loading_frames: u32,
	metric_baseline: CaptureMetricBaseline,
}

impl CaptureSession {
	fn record_frame(&mut self, dt_secs: f32) {
		self.dt_ms.push(dt_secs * 1000.0);
	}

	fn reset_frames(&mut self) {
		self.dt_ms.clear();
		self.loading_frames = 0;
	}

	fn frame_summary(&self) -> (u32, f32, f32, f32, f32, f32) {
		if self.dt_ms.is_empty() {
			return (0, 0.0, 0.0, 0.0, 0.0, 0.0);
		}
		let mut sorted = self.dt_ms.clone();
		sorted.sort_by(|a, b| a.total_cmp(b));
		let n = sorted.len();
		let mean = sorted.iter().sum::<f32>() / n as f32;
		let p50 = sorted[((n as f32 - 1.0) * 0.50).round() as usize];
		let p95 = sorted[((n as f32 - 1.0) * 0.95).round() as usize];
		let p99 = sorted[((n as f32 - 1.0) * 0.99).round() as usize];
		(n as u32, mean, p50, p95, p99, sorted[n - 1])
	}
}

#[derive(Debug, Default)]
struct CaptureMetricBaseline {
	gpu: TreeGpuSnapshot,
	admission_cpu_ms: f64,
	admission_batches: u64,
}

#[derive(Clone, Copy, Debug)]
enum CapturePhase {
	Warmup { frames: u32 },
	Settle { index: usize, frames: u32 },
	Snap { index: usize },
	WaitSave { index: usize, frames: u32 },
}

impl CaptureSession {
	pub fn from_env() -> Option<Self> {
		let dir = std::env::var_os(CAPTURE_DIR_ENV)?;
		if dir.is_empty() {
			return None;
		}
		let shots = selected_shots();
		if shots.is_empty() {
			return None;
		}
		Some(Self {
			dir: PathBuf::from(dir),
			shots,
			phase: CapturePhase::Warmup { frames: 0 },
			dt_ms: Vec::new(),
			loading_frames: 0,
			metric_baseline: CaptureMetricBaseline::default(),
		})
	}

	pub fn window_resolution() -> (u32, u32) {
		(CAPTURE_WIDTH, CAPTURE_HEIGHT)
	}
}

#[derive(SystemParam)]
pub(crate) struct CaptureView<'w, 's> {
	cameras: Query<
		'w,
		's,
		(&'static mut Transform, &'static mut CameraController, &'static mut Projection),
		With<Camera3d>,
	>,
}

#[derive(SystemParam)]
pub(crate) struct CaptureReadiness<'w, 's> {
	diagnostics: Option<Res<'w, TreeGpuDiagnostics>>,
	pending: Query<
		'w,
		's,
		Entity,
		(
			Or<(With<scene_ref::SceneRefRoot>, With<scene_ref::MultiSceneMergeRoot>)>,
			Without<bevy::world_serialization::WorldAssetRoot>,
		),
	>,
	colliders: Query<'w, 's, Entity, With<avian3d::prelude::Collider>>,
	bodies: Query<'w, 's, Entity, With<avian3d::prelude::RigidBody>>,
}

pub(crate) fn tick_capture(
	mut commands: Commands,
	mut session: ResMut<CaptureSession>,
	mut view: CaptureView,
	readiness: CaptureReadiness,
	capturing: Query<Entity, With<Capturing>>,
	entities: Query<Entity>,
	kits: Query<Entity, With<kit::KitPreview>>,
	meshes: Query<Entity, With<Mesh3d>>,
	trees: Res<TreeGroveCatalog>,
	bushes: Res<BushGroveCatalog>,
	grass: Res<GrassGroveCatalog>,
	time: Res<Time<Real>>,
	pilot_inventory: Option<Res<crate::pilot::PilotInventory>>,
	mut exit: MessageWriter<AppExit>,
) {
	match session.phase {
		CapturePhase::Warmup { frames } => {
			if frames == 0 {
				view.apply_camera(&session.shots[0]);
				let shot = session.shots[0];
				commands.queue(move |world: &mut World| shot.apply_world(world));
			}
			if frames + 1 >= WARMUP_FRAMES {
				session.phase = CapturePhase::Settle { index: 0, frames: 0 };
			} else {
				session.phase = CapturePhase::Warmup { frames: frames + 1 };
			}
		}
		CapturePhase::Settle { index, frames } => {
			if frames == 0 {
				session.reset_frames();
				session.metric_baseline = CaptureMetricBaseline {
					gpu: readiness
						.diagnostics
						.as_ref()
						.and_then(|d| d.snapshot())
						.unwrap_or_default(),
					admission_cpu_ms: trees.admission_cpu_ms_total,
					admission_batches: trees.admission_batches_total,
				};
				if let Some(shot) = session.shots.get(index).copied() {
					view.apply_camera(&shot);
					commands.queue(move |world: &mut World| shot.apply_world(world));
				}
			} else if readiness.pending.iter().next().is_some() || trees.last_write_bytes > 0 {
				session.dt_ms.clear();
				session.loading_frames += 1;
				if session.loading_frames > 600 {
					error!("capture did not finish loading its authored assets/catalog");
					exit.write(AppExit::from_code(2));
				}
				session.phase = CapturePhase::Settle { index, frames: SETTLE_SKIP_FRAMES - 1 };
				return;
			} else if frames >= SETTLE_SKIP_FRAMES {
				session.record_frame(time.delta_secs());
			}
			if frames + 1 >= SETTLE_FRAMES {
				session.phase = CapturePhase::Snap { index };
			} else {
				session.phase = CapturePhase::Settle { index, frames: frames + 1 };
			}
		}
		CapturePhase::Snap { index } => {
			let Some(shot) = session.shots.get(index).copied() else {
				exit.write(AppExit::Success);
				return;
			};
			if let Err(error) = std::fs::create_dir_all(&session.dir) {
				error!("tree capture: cannot create {}: {error}", session.dir.display());
				exit.write(AppExit::from_code(2));
				return;
			}
			let (samples, mean, p50, p95, p99, max) = session.frame_summary();
			let entities = entities.iter().count();
			let colliders = readiness.colliders.iter().count();
			let bodies = readiness.bodies.iter().count();
			let kits = kits.iter().count();
			let meshes = meshes.iter().count();
			let plants = trees.resident_plants();
			let branches = trees.resident_branches();
			let leaves = trees.resident_leaves();
			let source_span = trees.upload_bytes();
			let mut stats = format!(
				"shot={} mode={:?} samples={} dt_ms_mean={mean:.3} dt_ms_p50={p50:.3} dt_ms_p95={p95:.3} dt_ms_p99={p99:.3} dt_ms_max={max:.3} entities={entities} colliders={colliders} bodies={bodies} kit_meshes={kits} mesh3d={meshes} plants={plants} branches={branches} leaves={leaves} bushes={} grass={} descriptor_address_span_B={source_span}\n",
				shot.name,
				shot.mode,
				samples,
				bushes.resident_plants(),
				grass.resident_blades(),
			);
			stats.push_str(&readiness.memory_receipt(&trees, &session.metric_baseline));
			if let Err(error) =
				std::fs::write(session.dir.join(format!("{}.stats.txt", shot.name)), &stats)
			{
				error!("tree capture: cannot write stats: {error}");
			}
			if let Some(inventory) = &pilot_inventory {
				if matches!(shot.scene, CaptureScene::Pilot(_)) {
					if let Err(error) = std::fs::write(
						session.dir.join(format!("{}.inventory.txt", shot.name)),
						&inventory.0,
					) {
						error!("tree capture: cannot write inventory: {error}");
					}
				}
			}
			let path = session.dir.join(format!("{}.png", shot.name));
			info!("tree capture: {}", path.display());
			commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
			session.phase = CapturePhase::WaitSave { index, frames: 0 };
		}
		CapturePhase::WaitSave { index, frames } => {
			if (capturing.iter().next().is_none() && frames >= 2) || frames + 1 >= SAVE_FRAMES {
				let next = index + 1;
				if next >= session.shots.len() {
					exit.write(AppExit::Success);
				} else {
					session.phase = CapturePhase::Settle { index: next, frames: 0 };
				}
			} else {
				session.phase = CapturePhase::WaitSave { index, frames: frames + 1 };
			}
		}
	}
}

impl CaptureReadiness<'_, '_> {
	fn memory_receipt(&self, trees: &TreeGroveCatalog, baseline: &CaptureMetricBaseline) -> String {
		use std::fmt::Write;
		let cpu = trees.resident_descriptor_memory();
		let mut receipt = format!(
			"tree_descriptor_source_B={} tree_cpu_descriptor_len_B={} tree_cpu_descriptor_capacity_B={} tree_admission_cpu_ms={:.3} tree_admission_batches={} tree_admission_cpu_ms_max_process={:.3}\n",
			cpu.encoded_source_bytes,
			cpu.cpu_len_bytes,
			cpu.cpu_capacity_bytes,
			(trees.admission_cpu_ms_total - baseline.admission_cpu_ms).max(0.0),
			trees.admission_batches_total.saturating_sub(baseline.admission_batches),
			trees.admission_cpu_ms_max,
		);
		if let Some(gpu) = self.diagnostics.as_ref().and_then(|diagnostics| diagnostics.snapshot())
		{
			let _ = writeln!(
				receipt,
				"tree_gpu_generation={} tree_gpu_plants_allocated_B={} tree_gpu_branches_allocated_B={} tree_gpu_leaves_allocated_B={} tree_gpu_descriptors_allocated_B={} tree_gpu_views_allocated_B={} tree_gpu_named_buffers_allocated_B={} tree_gpu_views={} tree_descriptor_upload_staged_B={} tree_descriptor_upload_batches={} tree_descriptor_upload_cpu_ms={:.3} tree_descriptor_upload_cpu_ms_max_process={:.3}",
				gpu.generation,
				gpu.plants_bytes,
				gpu.branches_bytes,
				gpu.leaves_bytes,
				gpu.descriptor_allocated_bytes(),
				gpu.view_allocated_bytes(),
				gpu.descriptor_allocated_bytes() + gpu.view_allocated_bytes(),
				gpu.views.len(),
				gpu.descriptor_upload_bytes_total
					.saturating_sub(baseline.gpu.descriptor_upload_bytes_total),
				gpu.descriptor_upload_batches_total
					.saturating_sub(baseline.gpu.descriptor_upload_batches_total),
				(gpu.descriptor_upload_cpu_ms_total - baseline.gpu.descriptor_upload_cpu_ms_total)
					.max(0.0),
				gpu.descriptor_upload_cpu_ms_max,
			);
			for (index, view) in gpu.views.iter().enumerate() {
				let _ = writeln!(
					receipt,
					"tree_gpu_view_{index}={:?} wood_lists_allocated_B={} foliage_lists_allocated_B={} visible_spans_allocated_B={} counters_allocated_B={} indirect_allocated_B={} uniforms_allocated_B={}",
					view.view,
					view.wood_lists_bytes,
					view.foliage_lists_bytes,
					view.visible_spans_bytes,
					view.counters_bytes,
					view.indirect_bytes,
					view.uniforms_bytes,
				);
				let _ = writeln!(
					receipt,
					"tree_gpu_view_{index}_subview={} visible_groves_by_lod={:?} branch_candidates_by_lod={:?} leaf_candidates_by_lod={:?} lod_scope=retained_CPU_visible_spans_sent_to_GPU_before_compaction",
					view.subview_index,
					view.grove_count_by_lod,
					view.branch_candidates_by_lod,
					view.leaf_candidates_by_lod,
				);
			}
		} else {
			receipt.push_str("tree_gpu_named_buffers_allocated_B=unavailable\n");
		}
		if let Some(rss) = Self::process_rss_bytes() {
			let _ = writeln!(receipt, "process_rss_B={rss}");
		}
		receipt.push_str("memory_scope=tree_descriptor_and_per_view_buffers_only; excludes_templates_textures_staging_grow_copies_driver_overhead_other_vegetation_and_legacy_meshes; CPU_descriptor_capacity_excludes_IR_and_other_owners; RSS_is_process_residency_not_heap_allocation_and_includes_cache_history\n");
		receipt.push_str("timing_scope=since_shot_setup; admission_is_main_world_collection_and_catalog_apply_excluding_upstream_grove_generation; upload_is_CPU_encoding_and_staging_not_GPU_execution; max_process_is_since_diagnostics_enabled\n");
		receipt
	}

	fn process_rss_bytes() -> Option<u64> {
		let status = std::fs::read_to_string("/proc/self/status").ok()?;
		let rss = status.lines().find(|line| line.starts_with("VmRSS:"))?;
		rss.split_whitespace().nth(1)?.parse::<u64>().ok()?.checked_mul(1024)
	}
}

fn selected_shots() -> Vec<CaptureShot> {
	let all = TREE_CAPTURE_SHOTS;
	let Ok(filter) = std::env::var("MAYBRAID_CAPTURE_FILTER") else {
		return all.to_vec();
	};
	let names: Vec<_> = filter.split(',').map(str::trim).filter(|name| !name.is_empty()).collect();
	if names.is_empty() {
		return all.to_vec();
	}
	all.iter()
		.copied()
		.filter(|shot| {
			names.iter().any(|name| {
				shot.name == *name
					|| name.strip_suffix('*').is_some_and(|prefix| shot.name.starts_with(prefix))
			})
		})
		.collect()
}

impl CaptureView<'_, '_> {
	fn apply_camera(&mut self, shot: &CaptureShot) {
		if let Ok((mut transform, mut controller, mut projection)) = self.cameras.single_mut() {
			let (camera, look_at) = crate::pilot::pose(shot);
			*transform = Transform::from_translation(camera).looking_at(look_at, Vec3::Y);
			let (yaw, pitch) = yaw_pitch(transform.rotation);
			controller.yaw = yaw;
			controller.pitch = pitch;
			if let Projection::Perspective(perspective) = projection.as_mut() {
				perspective.far =
					if matches!(shot.scene, CaptureScene::WorldFar | CaptureScene::Pilot(_)) {
						world::FAR_CLIP_M
					} else {
						600.0
					};
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn capture_set_covers_required_views() -> anyhow::Result<()> {
		assert_eq!(CAPTURE_WIDTH, 960);
		assert_eq!(CAPTURE_HEIGHT, 540);
		for name in [
			"canopy-orbit",
			"canopy-overhead",
			"canopy-underside",
			"wood-leafless",
			"canopy-close",
			"canopy-leaf-close",
			"canopy-leaf-close-dither",
			"canopy-leaf-close-smooth",
			"canopy-leaf-close-crisp",
			"grove-edge",
			"grove-edge-legacy",
			"grove-edge-gpu",
			"grove",
			"grove-legacy",
			"grove-gpu",
			"slope-rake",
			"lod-transition",
			"wind-gust",
			"kit-orbit",
			"kit-close",
			"willow-full",
			"willow-drape-close",
			"willow-drape-close-dither",
			"willow-drape-close-crisp",
			"willow-wind",
			"forest-vista-legacy",
			"forest-vista-gpu",
			"forest-edge-legacy",
			"forest-edge-gpu",
			"forest-floor-legacy",
			"forest-floor-gpu",
			"forest-far-legacy",
			"forest-far-gpu",
		] {
			assert!(TREE_CAPTURE_SHOTS.iter().any(|shot| shot.name == name), "missing {name}");
		}
		let gpu = TREE_CAPTURE_SHOTS.iter().find(|shot| shot.name == "canopy-close");
		let kit = TREE_CAPTURE_SHOTS.iter().find(|shot| shot.name == "kit-close");
		let gpu = gpu.ok_or_else(|| anyhow::anyhow!("missing gpu close"))?;
		let kit = kit.ok_or_else(|| anyhow::anyhow!("missing kit close"))?;
		assert_eq!(gpu.camera, kit.camera);
		assert_eq!(gpu.look_at, kit.look_at);
		let grove_gpu = TREE_CAPTURE_SHOTS
			.iter()
			.find(|shot| shot.name == "grove-gpu")
			.ok_or_else(|| anyhow::anyhow!("missing grove gpu"))?;
		let grove_legacy = TREE_CAPTURE_SHOTS
			.iter()
			.find(|shot| shot.name == "grove-legacy")
			.ok_or_else(|| anyhow::anyhow!("missing grove legacy"))?;
		assert_eq!(grove_gpu.camera, grove_legacy.camera);
		assert_eq!(grove_gpu.look_at, grove_legacy.look_at);
		let grove_edge_gpu = TREE_CAPTURE_SHOTS
			.iter()
			.find(|shot| shot.name == "grove-edge-gpu")
			.ok_or_else(|| anyhow::anyhow!("missing grove edge gpu"))?;
		let grove_edge_legacy = TREE_CAPTURE_SHOTS
			.iter()
			.find(|shot| shot.name == "grove-edge-legacy")
			.ok_or_else(|| anyhow::anyhow!("missing grove edge legacy"))?;
		assert_eq!(grove_edge_gpu.camera, grove_edge_legacy.camera);
		assert_eq!(grove_edge_gpu.look_at, grove_edge_legacy.look_at);
		for (gpu_name, legacy_name) in [
			("forest-vista-gpu", "forest-vista-legacy"),
			("forest-edge-gpu", "forest-edge-legacy"),
			("forest-floor-gpu", "forest-floor-legacy"),
			("forest-far-gpu", "forest-far-legacy"),
			("walk-start-gpu", "walk-start-legacy"),
			("walk-mid-gpu", "walk-mid-legacy"),
			("walk-end-gpu", "walk-end-legacy"),
		] {
			let gpu = TREE_CAPTURE_SHOTS
				.iter()
				.find(|shot| shot.name == gpu_name)
				.ok_or_else(|| anyhow::anyhow!("missing {gpu_name}"))?;
			let legacy = TREE_CAPTURE_SHOTS
				.iter()
				.find(|shot| shot.name == legacy_name)
				.ok_or_else(|| anyhow::anyhow!("missing {legacy_name}"))?;
			assert_eq!(gpu.camera, legacy.camera, "{gpu_name}");
			assert_eq!(gpu.look_at, legacy.look_at, "{gpu_name}");
			let scene = if gpu_name.starts_with("walk-") {
				CaptureScene::WorldWalk
			} else if gpu_name.contains("-far-") {
				CaptureScene::WorldFar
			} else {
				CaptureScene::WorldForest
			};
			assert_eq!(gpu.scene, scene, "{gpu_name}");
			assert_eq!(legacy.scene, scene, "{legacy_name}");
		}
		let drape = TREE_CAPTURE_SHOTS
			.iter()
			.find(|shot| shot.name == "willow-drape-close")
			.ok_or_else(|| anyhow::anyhow!("missing willow drape close"))?;
		for name in ["willow-drape-close-dither", "willow-drape-close-crisp"] {
			let shot = TREE_CAPTURE_SHOTS
				.iter()
				.find(|shot| shot.name == name)
				.ok_or_else(|| anyhow::anyhow!("missing {name}"))?;
			assert_eq!(shot.camera, drape.camera);
			assert_eq!(shot.look_at, drape.look_at);
		}
		assert!(TREE_CAPTURE_SHOTS.iter().any(|shot| shot.gust));
		Ok(())
	}

	#[test]
	fn pilot_captures_pair_identical_scene_camera_and_settings() -> anyhow::Result<()> {
		let pilot: Vec<_> = TREE_CAPTURE_SHOTS
			.iter()
			.filter(|shot| matches!(shot.scene, CaptureScene::Pilot(_)))
			.collect();
		assert_eq!(pilot.len(), 40);
		for gpu in pilot.iter().filter(|shot| shot.mode == CaptureMode::Gpu) {
			let legacy_name = gpu.name.replace("-gpu", "-legacy");
			let legacy = pilot
				.iter()
				.find(|shot| shot.name == legacy_name)
				.ok_or_else(|| anyhow::anyhow!("missing paired capture {legacy_name}"))?;
			assert_eq!(gpu.scene, legacy.scene);
			assert_eq!(gpu.camera, legacy.camera);
			assert_eq!(gpu.look_at, legacy.look_at);
			assert_eq!(gpu.gust, legacy.gust);
			assert_eq!(gpu.leaf_style, legacy.leaf_style);
		}
		Ok(())
	}

	#[test]
	fn frame_summary_reports_mean_p95_and_max() {
		let mut session = CaptureSession {
			dir: PathBuf::from("."),
			shots: Vec::new(),
			phase: CapturePhase::Warmup { frames: 0 },
			dt_ms: Vec::new(),
			loading_frames: 0,
			metric_baseline: CaptureMetricBaseline::default(),
		};
		assert_eq!(session.frame_summary(), (0, 0.0, 0.0, 0.0, 0.0, 0.0));
		for dt in [0.010, 0.012, 0.011, 0.020] {
			session.record_frame(dt);
		}
		let (n, mean, p50, p95, p99, max) = session.frame_summary();
		assert_eq!(n, 4);
		assert!((mean - 13.25).abs() < 1e-3);
		assert!((p50 - 12.0).abs() < 1e-3);
		assert!((p95 - 20.0).abs() < 1e-3);
		assert!((p99 - 20.0).abs() < 1e-3);
		assert!((max - 20.0).abs() < 1e-3);
		session.reset_frames();
		assert_eq!(session.frame_summary(), (0, 0.0, 0.0, 0.0, 0.0, 0.0));
	}
}
