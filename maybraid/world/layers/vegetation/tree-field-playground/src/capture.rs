//! Env-gated playground captures (`MAYBRAID_CAPTURE_DIR`).
//!
//! Standard stills are 960×540; opt-in patch reviews are 1600×900.

use std::path::PathBuf;
use std::sync::{
	atomic::{AtomicUsize, Ordering},
	Arc,
};

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Capturing, Screenshot};
use vegetation_bush_field::BushGroveCatalog;
use vegetation_grass_field::GrassGroveCatalog;
use vegetation_shaders::wesl::WindInputs;
use vegetation_tree_field::{
	LeafCloseStyle, TreeFieldSettings, TreeGpuDiagnostics, TreeGpuSnapshot, TreeGroveCatalog,
};

use crate::camera::{yaw_pitch, CameraController};
use crate::ecology;
use crate::kit;
use crate::scene;
use crate::world;

pub const CAPTURE_DIR_ENV: &str = "MAYBRAID_CAPTURE_DIR";
pub const CAPTURE_WIDTH: u32 = 960;
pub const CAPTURE_HEIGHT: u32 = 540;
const PATCH_WIDTH: u32 = 1600;
const PATCH_HEIGHT: u32 = 900;
const PATCH_WARMUP_FRAMES: u32 = 24;
const PATCH_READY_FRAMES: u32 = 8;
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
	Ecology(ecology::Study, ecology::View),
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
	pub review_lighting: bool,
	pub wind_time_s: Option<f32>,
	pub shadows: bool,
	pub art_stage: bool,
}

impl CaptureShot {
	pub fn is_fringe(self) -> bool {
		matches!(self.name, "art-sope-fringe-gpu" | "art-sope-fringe-sunward-gpu")
	}
	pub fn isolated_species(self) -> Option<&'static str> {
		match self.name {
			"art-oak-close-gpu"
			| "art-oak-underside-gpu"
			| "art-oak-canopy-detail-gpu"
			| "integrate-oak-bark-gpu" => Some("oak"),
			"art-sope-underside-gpu"
			| "art-sope-fringe-gpu"
			| "art-sope-fringe-sunward-gpu"
			| "integrate-sope-bark-gpu"
			| "study-sope-skeleton-close-gpu" => Some("sope"),
			"art-honu-close-gpu" => Some("honu"),
			_ => None,
		}
	}
	pub const fn is_patch(self) -> bool {
		matches!(self.scene, CaptureScene::Pilot(kind) if kind.is_patch())
	}

	pub const fn visual_review(self) -> bool {
		self.is_patch() || self.art_stage || self.is_ecology()
	}

	pub const fn is_ecology(self) -> bool {
		matches!(self.scene, CaptureScene::Ecology(..))
	}

	pub const fn with_art_stage(mut self) -> Self {
		self.art_stage = true;
		self.review_lighting = true;
		self
	}

	pub const fn resolution(self) -> (u32, u32) {
		if self.visual_review() && !self.is_ecology() {
			(PATCH_WIDTH, PATCH_HEIGHT)
		} else {
			(CAPTURE_WIDTH, CAPTURE_HEIGHT)
		}
	}

	pub const fn gpu(name: &'static str, pose: (Vec3, Vec3), scene: CaptureScene) -> Self {
		Self {
			name,
			camera: pose.0,
			look_at: pose.1,
			mode: CaptureMode::Gpu,
			scene,
			gust: false,
			leaf_style: None,
			review_lighting: false,
			wind_time_s: None,
			shadows: false,
			art_stage: false,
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
			review_lighting: false,
			wind_time_s: None,
			shadows: false,
			art_stage: false,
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
			review_lighting: false,
			wind_time_s: None,
			shadows: false,
			art_stage: false,
		}
	}

	pub const fn with_shadows(mut self) -> Self {
		self.shadows = true;
		self
	}

	pub const fn with_review_lighting(mut self) -> Self {
		self.review_lighting = true;
		self
	}

	pub const fn at_wind_time(mut self, time_s: f32) -> Self {
		self.review_lighting = true;
		self.wind_time_s = Some(time_s);
		self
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
		if self.is_fringe() {
			if let Err(error) = crate::pilot::FringeView::for_shot(&self) {
				error!("capture cancelled: {error}");
				world.write_message(AppExit::from_code(2));
				return;
			}
		}
		if !self.art_stage {
			crate::art::clear(world);
		}
		world.remove_resource::<vegetation_tree_field::TreeGroveLodOverride>();
		let retained_patch = matches!(self.scene, CaptureScene::Pilot(kind)
			if kind.is_patch() && world.get_resource::<crate::pilot::PatchFixture>().is_some_and(|fixture| fixture.kind == kind));
		if !retained_patch {
			kit::clear_kit(world);
		}
		let (width, height) = self.resolution();
		for mut window in world
			.query_filtered::<&mut Window, With<bevy::window::PrimaryWindow>>()
			.iter_mut(world)
		{
			window.resolution.set(width as f32, height as f32);
		}
		crate::pilot::apply_shadows(world, self.shadows);
		if let CaptureScene::Pilot(kind) = self.scene {
			if self.name.contains("-retired-") {
				crate::scene::clear_patches(world);
			} else {
				let retained = self.wind_time_s.is_some()
					&& world
						.get_resource::<RetainedWindFixture>()
						.is_some_and(|fixture| fixture.0 == kind);
				if !retained && !retained_patch {
					crate::pilot::spawn(
						world,
						kind,
						self.mode == CaptureMode::Gpu,
						self.isolated_species(),
						self.name.contains("-bark-") || self.name.contains("-skeleton-"),
					);
					if self.is_fringe() {
						if let Ok(view) = crate::pilot::FringeView::for_shot(&self) {
							if let Some(mut inventory) =
								world.get_resource_mut::<crate::pilot::PilotInventory>()
							{
								inventory.0.push_str(&format!("fringe_focus: geometry=6 leaf_id={} camera={:?} target={:?} fov_deg={} camera_outside_selected_crown=true\n", view.leaf_id, view.camera, view.target, view.fov.to_degrees()));
							}
						}
					}
				}
			}
			if self.wind_time_s.is_some() {
				world.insert_resource(RetainedWindFixture(kind));
			} else {
				world.remove_resource::<RetainedWindFixture>();
			}
			crate::pilot::apply_review_lighting(world, self.review_lighting);
			let time_s = self.wind_time_s.unwrap_or(0.0);
			{
				let mut clock = world.resource_mut::<Time<Virtual>>();
				*clock = Time::<Virtual>::default();
				clock.advance_by(std::time::Duration::from_secs_f32(time_s));
				clock.pause();
			}
			let mut settings = world.resource_mut::<TreeFieldSettings>();
			settings.wind = WindInputs {
				strength_m: if self.wind_time_s.is_some() { 0.6 } else { 0.0 },
				..WindInputs::gentle_botw(time_s)
			};
			settings.max_per_lod = 262_144;
			settings.lod = vegetation_shaders::wesl::LodThresholds::grove_tree();
			settings.freeze_time_s = Some(time_s);
			settings.diagnostics = true;
			if kind.is_patch() {
				// Bounds only exist after this shot's source has been spawned. Never
				// frame a patch using the previous scene or regrow it for the camera.
				let fixture = world.get_resource::<crate::pilot::PatchFixture>().copied();
				if let Some(fixture) = fixture {
					let drop_distance = fixture.drop_distance();
					let mut settings = world.resource_mut::<TreeFieldSettings>();
					settings.lod.near_m = 400.0;
					settings.lod.mid_m = 1200.0;
					settings.lod.card_m = drop_distance;
					let preview_lod = settings.lod;
					world.insert_resource(vegetation_tree_field::TreeGroveLodOverride(preview_lod));
					let (camera, look_at) = if self.art_stage {
						fixture.art_pose(self.name.contains("-edge-"))
					} else {
						fixture.pose(self.name.contains("-edge-"))
					};
					for (mut transform, mut controller, mut projection) in world
						.query_filtered::<(&mut Transform, &mut CameraController, &mut Projection), With<Camera3d>>(
						)
						.iter_mut(world)
					{
						*transform =
							Transform::from_translation(camera).looking_at(look_at, Vec3::Y);
						let (yaw, pitch) = yaw_pitch(transform.rotation);
						controller.yaw = yaw;
						controller.pitch = pitch;
						if let Projection::Perspective(perspective) = projection.as_mut() {
							perspective.far = drop_distance;
							perspective.fov = 55.0_f32.to_radians();
						}
					}
				} else {
					error!("patch source had no admitted bounds; capture cannot be framed");
				}
			} else {
				world.remove_resource::<crate::pilot::PatchFixture>();
			}
			if self.art_stage {
				crate::art::apply(world, &self);
			}
			return;
		}
		world.remove_resource::<crate::pilot::PatchFixture>();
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
				CaptureScene::Ecology(study, view) => {
					study.apply(world, view, &self);
					return;
				}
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

/// Optional visual-upgrade review; selected only through MAYBRAID_CAPTURE_FILTER.
pub const REVIEW_CAPTURE_SHOTS: &[CaptureShot] = &[
	CaptureShot::kit("shadow-palm-edge-off-legacy", (Vec3::ZERO, Vec3::Y))
		.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Palm))
		.with_review_lighting(),
	CaptureShot::gpu(
		"shadow-palm-edge-off-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	)
	.with_review_lighting(),
	CaptureShot::kit("shadow-palm-edge-on-legacy", (Vec3::ZERO, Vec3::Y))
		.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Palm))
		.with_review_lighting()
		.with_shadows(),
	CaptureShot::gpu(
		"shadow-palm-edge-on-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	)
	.with_review_lighting()
	.with_shadows(),
	CaptureShot::kit("upgrade-waialea-close-legacy", (Vec3::ZERO, Vec3::Y))
		.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Palm))
		.with_review_lighting(),
	CaptureShot::gpu(
		"upgrade-waialea-close-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	)
	.with_review_lighting(),
	CaptureShot::kit("upgrade-date-close-legacy", (Vec3::ZERO, Vec3::Y))
		.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Palm))
		.with_review_lighting(),
	CaptureShot::gpu(
		"upgrade-date-close-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	)
	.with_review_lighting(),
	CaptureShot::kit("upgrade-jungle-close-legacy", (Vec3::ZERO, Vec3::Y))
		.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle))
		.with_review_lighting(),
	CaptureShot::gpu(
		"upgrade-jungle-close-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.with_review_lighting(),
	CaptureShot::kit("upgrade-jungle-structure-legacy", (Vec3::ZERO, Vec3::Y))
		.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle))
		.with_review_lighting(),
	CaptureShot::gpu(
		"upgrade-jungle-structure-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.with_review_lighting(),
	CaptureShot::kit("upgrade-jungle-canopy-detail-legacy", (Vec3::ZERO, Vec3::Y))
		.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle))
		.with_review_lighting(),
	CaptureShot::gpu(
		"upgrade-jungle-canopy-detail-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.with_review_lighting(),
	CaptureShot::kit(
		"upgrade-mixed-scene-legacy",
		(Vec3::new(-85.0, 55.0, -90.0), Vec3::new(100.0, 15.0, 100.0)),
	)
	.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Mixed))
	.with_review_lighting(),
	CaptureShot::gpu(
		"upgrade-mixed-scene-gpu",
		(Vec3::new(-85.0, 55.0, -90.0), Vec3::new(100.0, 15.0, 100.0)),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Mixed),
	)
	.with_review_lighting(),
	CaptureShot::kit("upgrade-palm-mid-legacy", (Vec3::ZERO, Vec3::Y))
		.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Palm))
		.with_review_lighting(),
	CaptureShot::gpu(
		"upgrade-palm-mid-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	)
	.with_review_lighting(),
	CaptureShot::kit("upgrade-palm-far-legacy", (Vec3::ZERO, Vec3::Y))
		.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Palm))
		.with_review_lighting(),
	CaptureShot::gpu(
		"upgrade-palm-far-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	)
	.with_review_lighting(),
	CaptureShot::kit("upgrade-jungle-mid-legacy", (Vec3::ZERO, Vec3::Y))
		.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle))
		.with_review_lighting(),
	CaptureShot::gpu(
		"upgrade-jungle-mid-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.with_review_lighting(),
	CaptureShot::kit("upgrade-jungle-far-legacy", (Vec3::ZERO, Vec3::Y))
		.with_scene(CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle))
		.with_review_lighting(),
	CaptureShot::gpu(
		"upgrade-jungle-far-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.with_review_lighting(),
	CaptureShot::gpu(
		"wind-waialea-close-00",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	)
	.at_wind_time(0.0),
	CaptureShot::gpu(
		"wind-waialea-close-01",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	)
	.at_wind_time(0.75),
	CaptureShot::gpu(
		"wind-waialea-close-02",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	)
	.at_wind_time(1.5),
	CaptureShot::gpu(
		"wind-waialea-close-03",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	)
	.at_wind_time(2.25),
	CaptureShot::gpu(
		"wind-jungle-canopy-detail-00",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.at_wind_time(0.0),
	CaptureShot::gpu(
		"wind-jungle-canopy-detail-01",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.at_wind_time(0.75),
	CaptureShot::gpu(
		"wind-jungle-canopy-detail-02",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.at_wind_time(1.5),
	CaptureShot::gpu(
		"wind-jungle-canopy-detail-03",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.at_wind_time(2.25),
];

/// Larger visual-review fixtures are opt-in and never run in the original set.
pub const PATCH_CAPTURE_SHOTS: &[CaptureShot] = &[
	CaptureShot::gpu(
		"patch-palm-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchPalm),
	)
	.with_review_lighting(),
	CaptureShot::gpu(
		"patch-palm-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchPalm),
	)
	.with_review_lighting(),
	CaptureShot::gpu(
		"patch-temperate-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchTemperate),
	)
	.with_review_lighting(),
	CaptureShot::gpu(
		"patch-temperate-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchTemperate),
	)
	.with_review_lighting(),
	CaptureShot::gpu(
		"patch-jungle-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchJungle),
	)
	.with_review_lighting(),
	CaptureShot::gpu(
		"patch-jungle-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchJungle),
	)
	.with_review_lighting(),
	CaptureShot::gpu(
		"patch-mixed-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchMixed),
	)
	.with_review_lighting(),
	CaptureShot::gpu(
		"patch-mixed-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchMixed),
	)
	.with_review_lighting(),
];

/// Art overviews keep matching patch camera poses; edges frame foreground crowns.
pub const ART_CAPTURE_SHOTS: &[CaptureShot] = &[
	CaptureShot::gpu(
		"art-oak-canopy-detail-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Temperate),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"art-sope-fringe-sunward-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"art-sope-fringe-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"art-oak-close-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Temperate),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"art-oak-underside-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Temperate),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"art-sope-underside-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"art-honu-close-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"art-palm-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchPalm),
	)
	.with_art_stage(),
	CaptureShot::gpu(
		"art-palm-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchPalm),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"art-temperate-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchTemperate),
	)
	.with_art_stage(),
	CaptureShot::gpu(
		"art-temperate-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchTemperate),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"art-jungle-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchJungle),
	)
	.with_art_stage(),
	CaptureShot::gpu(
		"art-jungle-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchJungle),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"art-mixed-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchMixed),
	)
	.with_art_stage(),
	CaptureShot::gpu(
		"art-mixed-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchMixed),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"art-waialea-close-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"art-date-close-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Palm),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"art-sope-close-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.with_art_stage()
	.with_shadows(),
];

/// Expanded real-source recipes and layered GPU ground-cover review.
pub const INTEGRATION_CAPTURE_SHOTS: &[CaptureShot] = &[
	CaptureShot::gpu(
		"integrate-groundcover-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchGroundCover),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"integrate-conifer-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchConifer),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"integrate-conifer-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchConifer),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"integrate-orchard-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchOrchard),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"integrate-orchard-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchOrchard),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"integrate-riparian-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchRiparian),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"integrate-riparian-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchRiparian),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"integrate-mixed-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchIntegrated),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"integrate-mixed-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::PatchIntegrated),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"integrate-oak-bark-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Temperate),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"integrate-sope-bark-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.with_art_stage()
	.with_shadows(),
];

/// Compact real-recipe visual studies; deliberately no frame-time benchmark.
pub const STUDY_CAPTURE_SHOTS: &[CaptureShot] = &[
	CaptureShot::gpu(
		"study-ancient-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::StudyAncient),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"study-ancient-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::StudyAncient),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"study-conifer-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::StudyConifer),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"study-conifer-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::StudyConifer),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"study-meadow-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::StudyMeadow),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"study-meadow-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::StudyMeadow),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"study-wilderness-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::StudyWilderness),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"study-wilderness-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::StudyWilderness),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"study-spiritual-overall-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::StudySpiritual),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"study-spiritual-edge-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::StudySpiritual),
	)
	.with_art_stage()
	.with_shadows(),
	CaptureShot::gpu(
		"study-sope-skeleton-close-gpu",
		(Vec3::ZERO, Vec3::Y),
		CaptureScene::Pilot(crate::pilot::PilotGrove::Jungle),
	)
	.with_art_stage()
	.with_shadows(),
];

/// Shared render/main-world readiness signal: zero means no render observation yet,
/// otherwise it is one plus the number of pending or failed pipelines.
#[derive(Resource, Clone, Default)]
pub struct CapturePipelineReadiness(Arc<AtomicUsize>);

impl CapturePipelineReadiness {
	fn ready(&self) -> bool {
		self.0.load(Ordering::Acquire) == 1
	}
}

pub fn install_pipeline_readiness(app: &mut App) {
	use bevy::render::{Render, RenderApp, RenderSystems};
	let bridge = CapturePipelineReadiness::default();
	app.insert_resource(bridge.clone());
	app.sub_app_mut(RenderApp).insert_resource(bridge).add_systems(
		Render,
		(|cache: Res<bevy::render::render_resource::PipelineCache>,
		  bridge: Res<CapturePipelineReadiness>| {
			let non_ready = cache
				.pipelines()
				.filter(|pipeline| {
					!matches!(
						pipeline.state,
						bevy::render::render_resource::CachedPipelineState::Ok(_)
					)
				})
				.count();
			let observed = cache.pipelines().next().is_some();
			bridge.0.store(if observed { non_ready + 1 } else { 0 }, Ordering::Release);
		})
		.in_set(RenderSystems::Cleanup),
	);
}

#[derive(Resource)]
struct RetainedWindFixture(crate::pilot::PilotGrove);

#[derive(Resource, Debug)]
pub struct CaptureSession {
	pub dir: PathBuf,
	shots: Vec<CaptureShot>,
	phase: CapturePhase,
	dt_ms: Vec<f32>,
	loading_frames: u32,
	metric_baseline: CaptureMetricBaseline,
	screenshot_requested_at: Option<std::time::SystemTime>,
}

impl CaptureSession {
	fn selection_ready(snapshot: &TreeGpuSnapshot) -> bool {
		snapshot.views.iter().any(|view| {
			view.subview_index == 0
				&& !view.is_shadow
				&& !view.selection_pending
				&& view.selection_submissions > 0
		})
	}

	pub fn has_visual_review_shots(&self) -> bool {
		self.shots.iter().any(|shot| shot.visual_review())
	}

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
			screenshot_requested_at: None,
		})
	}

	pub fn window_resolution() -> (u32, u32) {
		selected_shots()
			.first()
			.map_or((CAPTURE_WIDTH, CAPTURE_HEIGHT), |shot| shot.resolution())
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
	pipelines: Option<Res<'w, CapturePipelineReadiness>>,
	patch: Option<Res<'w, crate::pilot::PatchFixture>>,
	ecology: Option<Res<'w, ecology::Fixture>>,
	grass_backend: Res<'w, vegetation_grass_field::GrassGpuReadiness>,
	stage: Query<
		'w,
		's,
		(&'static Mesh3d, &'static MeshMaterial3d<StandardMaterial>, &'static ViewVisibility),
		With<crate::art::ArtStageMesh>,
	>,
	stage_meshes: Res<'w, Assets<Mesh>>,
	stage_materials: Res<'w, Assets<StandardMaterial>>,
	camera_transforms: Query<'w, 's, &'static GlobalTransform, With<Camera3d>>,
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
			if frames + 1
				>= if session.shots[0].visual_review() {
					if session.shots[0].is_ecology() || session.shots[0].name.starts_with("study-")
					{
						4
					} else {
						PATCH_WARMUP_FRAMES
					}
				} else {
					WARMUP_FRAMES
				} {
				session.phase = CapturePhase::Settle { index: 0, frames: 0 };
			} else {
				session.phase = CapturePhase::Warmup { frames: frames + 1 };
			}
		}
		CapturePhase::Settle { index, frames } => {
			let shot = session.shots[index];
			let review = shot.visual_review();
			let skip = if review { 1 } else { SETTLE_SKIP_FRAMES };
			let settle = if shot.is_ecology() {
				ecology::READY_FRAMES + 1
			} else if review {
				PATCH_READY_FRAMES + 1
			} else {
				SETTLE_FRAMES
			};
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
			} else if readiness.pending.iter().next().is_some()
				|| trees.last_write_bytes > 0
				|| !grass.pending.is_empty()
				|| (review && !readiness.review_ready(shot, &trees, &grass))
			{
				session.dt_ms.clear();
				session.loading_frames += 1;
				if session.loading_frames > 600 {
					error!("capture did not finish loading its authored assets/catalog");
					exit.write(AppExit::from_code(2));
				}
				session.phase = CapturePhase::Settle { index, frames: skip.max(2) - 1 };
				return;
			} else if !review && frames >= skip {
				session.record_frame(time.delta_secs());
			}
			if frames + 1 >= settle {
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
			stats.push_str(&format!(
				"review_lighting={} wind_time_s={:?} wind_strength_m={} wind_catalog_reuse_enabled={} directional_shadow_maps={} canopy_shadow_mode={}\n",
				shot.review_lighting,
				shot.wind_time_s,
				if shot.wind_time_s.is_some() { 0.6 } else { 0.0 },
                shot.wind_time_s.is_some(),
                shot.shadows,
                if shot.shadows { "full" } else { "off" },
            ));
			if shot.is_ecology() {
				if let Some(fixture) = &readiness.ecology {
					stats.push_str(&fixture.receipt(&grass));
				}
			}
			if shot.art_stage || shot.is_ecology() {
				let (width, height) = shot.resolution();
				let ready =
					if shot.is_ecology() { ecology::READY_FRAMES } else { PATCH_READY_FRAMES };
				stats.push_str(&format!("art_stage={} capture_purpose=visual_review non_benchmark=true resolution={width}x{height} sample_frames=0 ready_frames={ready}", shot.art_stage));
				if shot.art_stage {
					stats.push_str(" atmosphere=native_distance_fog sky=vertex_gradient ground=procedural_meadow_albedo");
				}
				stats.push('\n');
			}
			if shot.is_patch() {
				if let Some(fixture) = &readiness.patch {
					let (camera, target) = if shot.art_stage {
						fixture.art_pose(shot.name.contains("-edge-"))
					} else {
						fixture.pose(shot.name.contains("-edge-"))
					};
					stats.push_str(&format!("capture_purpose=visual_review non_benchmark=true resolution=1600x900 sample_frames=0 pipeline_queue_ready={} ready_frames=8 camera={camera:?} target={target:?} bounds={:?} footprint_m={} tiles={} preview_lod_near_m=400 preview_lod_mid_m=1200 preview_drop_m={} expected_gpu_plants={} expected_gpu_catalogs={} resident_gpu_catalogs={}\n", readiness.pipelines.as_ref().is_some_and(|p| p.ready()), fixture.bounds, fixture.kind.footprint_m(), fixture.kind.tiles().len(), fixture.drop_distance(), fixture.expected_gpu_plants, fixture.expected_gpu_catalogs, trees.live_grove_count()));
				}
			}
			if shot.visual_review() {
				if let Ok(actual) = readiness.camera_transforms.single() {
					stats.push_str(&format!(
						"camera_actual_world={:?} camera_actual_forward={:?}\n",
						actual.translation(),
						actual.forward()
					));
					stats.push_str(&format!("camera_actual_up={:?}\n", actual.up()));
				}
				if let Ok((_, _, projection)) = view.cameras.single_mut() {
					if let Projection::Perspective(perspective) = &*projection {
						stats.push_str(&format!(
							"camera_actual_fov_deg={} camera_actual_far_m={}\n",
							perspective.fov.to_degrees(),
							perspective.far
						));
					}
				}
			}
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
						format!(
							"{}render_settings: directional_shadow_maps={} canopy_shadow_mode={} review_lighting={} wind_time_s={:?}\n",
							inventory.0,
							shot.shadows,
							if shot.shadows { "full" } else { "off" },
							shot.review_lighting,
							shot.wind_time_s
						),
					) {
						error!("tree capture: cannot write inventory: {error}");
					}
				}
			}
			let path = session.dir.join(format!("{}.png", shot.name));
			info!("tree capture: {}", path.display());
			session.screenshot_requested_at = Some(std::time::SystemTime::now());
			commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
			session.phase = CapturePhase::WaitSave { index, frames: 0 };
		}
		CapturePhase::WaitSave { index, frames } => {
			let shot = session.shots[index];
			let done = if shot.visual_review() {
				// Do not exit a large software-rendered readback on a frame budget.
				capturing.iter().next().is_none()
					&& frames >= 2 && session
					.dir
					.join(format!("{}.png", shot.name))
					.metadata()
					.ok()
					.and_then(|metadata| metadata.modified().ok())
					.zip(session.screenshot_requested_at)
					.is_some_and(|(modified, requested)| modified >= requested)
			} else {
				(capturing.iter().next().is_none() && frames >= 2) || frames + 1 >= SAVE_FRAMES
			};
			if done {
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
	fn review_ready(
		&self,
		shot: CaptureShot,
		trees: &TreeGroveCatalog,
		grass: &GrassGroveCatalog,
	) -> bool {
		if !self.pipelines.as_ref().is_some_and(|p| p.ready()) {
			return false;
		}
		if shot.art_stage
			&& (self.stage.iter().count() < 2
				|| self.stage.iter().any(|(mesh, material, visible)| {
					!visible.get()
						|| self.stage_meshes.get(&mesh.0).is_none()
						|| self.stage_materials.get(&material.0).is_none()
				})) {
			return false;
		}
		if shot.is_ecology() {
			let Some(fixture) = &self.ecology else { return false };
			if !self.grass_backend.supports_population()
				|| !fixture.ready(grass)
				|| trees.resident_plants() != fixture.tree_count()
			{
				return false;
			}
			if fixture.tree_count() == 0 {
				return true;
			}
		}
		if shot.is_patch() {
			let Some(fixture) = &self.patch else { return false };
			if trees.resident_plants() != fixture.expected_gpu_plants
				|| trees.live_grove_count() != fixture.expected_gpu_catalogs
				|| grass.live_grove_count() != fixture.expected_grass_catalogs
			{
				return false;
			}
			if fixture.expected_gpu_plants == 0 {
				return true;
			}
		}
		self.diagnostics
			.as_ref()
			.and_then(|d| d.snapshot())
			.is_some_and(|gpu| CaptureSession::selection_ready(&gpu))
	}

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
				"tree_gpu_generation={} tree_gpu_grove_residency={} tree_gpu_plants_allocated_B={} tree_gpu_branches_allocated_B={} tree_gpu_leaves_allocated_B={} tree_gpu_descriptors_allocated_B={} tree_gpu_views_allocated_B={} tree_gpu_named_buffers_allocated_B={} tree_gpu_views={} tree_descriptor_upload_staged_B={} tree_descriptor_upload_batches={} tree_descriptor_upload_cpu_ms={:.3} tree_descriptor_upload_cpu_ms_max_process={:.3}",
				gpu.generation,
				gpu.grove_residency,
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
					"tree_gpu_view_{index}_subview={} is_shadow={} selection_pending={} selection_submissions={} visible_groves_by_lod={:?} branch_candidates_by_lod={:?} leaf_candidates_by_lod={:?} lod_scope=retained_CPU_visible_spans_sent_to_GPU_before_compaction",
					view.subview_index,
					view.is_shadow,
					view.selection_pending,
					view.selection_submissions,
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
		.chain(REVIEW_CAPTURE_SHOTS)
		.chain(PATCH_CAPTURE_SHOTS)
		.chain(ART_CAPTURE_SHOTS)
		.chain(INTEGRATION_CAPTURE_SHOTS)
		.chain(STUDY_CAPTURE_SHOTS)
		.chain(ecology::SHOTS)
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
		if shot.is_patch() {
			return;
		} // Deferred apply_world frames cached bounds after spawn.
		let fringe = if shot.is_fringe() {
			match crate::pilot::FringeView::for_shot(shot) {
				Ok(view) => Some(view),
				Err(error) => {
					error!("capture camera unavailable: {error}");
					return;
				}
			}
		} else {
			None
		};
		if let Ok((mut transform, mut controller, mut projection)) = self.cameras.single_mut() {
			let (camera, look_at) =
				fringe.map_or_else(|| crate::pilot::pose(shot), |view| (view.camera, view.target));
			let up = if matches!(shot.scene, CaptureScene::Ecology(_, ecology::View::Habitat)) {
				Vec3::NEG_Z
			} else {
				Vec3::Y
			};
			*transform = Transform::from_translation(camera).looking_at(look_at, up);
			let (yaw, pitch) = yaw_pitch(transform.rotation);
			controller.yaw = yaw;
			controller.pitch = pitch;
			if let Projection::Perspective(perspective) = projection.as_mut() {
				perspective.fov = fringe.map_or(
					if shot.name == "art-oak-canopy-detail-gpu" {
						20.0_f32.to_radians()
					} else {
						55.0_f32.to_radians()
					},
					|view| view.fov,
				);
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
	#[test]
	fn compact_studies_include_five_player_views_and_an_explicit_skeleton() {
		assert_eq!(STUDY_CAPTURE_SHOTS.len(), 11);
		assert_eq!(
			STUDY_CAPTURE_SHOTS.iter().filter(|shot| shot.name.contains("-edge-")).count(),
			5
		);
		assert!(STUDY_CAPTURE_SHOTS
			.iter()
			.all(|shot| shot.visual_review() && shot.art_stage && shot.shadows));
		let skeleton = &STUDY_CAPTURE_SHOTS[10];
		assert_eq!(skeleton.isolated_species(), Some("sope"));
		assert!(skeleton.name.contains("-skeleton-"));
	}

	#[test]
	fn art_reviews_keep_overviews_comparable_and_enable_quick_heroes() -> anyhow::Result<()> {
		assert_eq!(ART_CAPTURE_SHOTS.len(), 18);
		for art in ART_CAPTURE_SHOTS {
			assert!(art.visual_review() && art.art_stage);
			assert_eq!(art.resolution(), (1600, 900));
			if art.is_patch() {
				let paired_name = art.name.replacen("art-", "patch-", 1);
				let original = PATCH_CAPTURE_SHOTS
					.iter()
					.find(|shot| shot.name == paired_name)
					.ok_or_else(|| anyhow::anyhow!("missing stage comparison {paired_name}"))?;
				assert_eq!(art.scene, original.scene);
				assert_eq!(art.camera, original.camera);
				assert_eq!(art.look_at, original.look_at);
				assert_eq!(art.shadows, art.name.contains("-edge-"));
			} else {
				assert!(
					art.shadows
						&& (art.name.contains("-close-")
							|| art.name.contains("-underside-")
							|| art.name.contains("-fringe-")
							|| art.name.contains("-canopy-detail-"))
				);
			}
		}
		assert!(TREE_CAPTURE_SHOTS
			.iter()
			.chain(REVIEW_CAPTURE_SHOTS)
			.chain(PATCH_CAPTURE_SHOTS)
			.all(|shot| !shot.art_stage));
		Ok(())
	}
	#[test]
	fn patch_capture_waits_for_completed_main_view_selection() {
		let mut snapshot = TreeGpuSnapshot::default();
		assert!(!CaptureSession::selection_ready(&snapshot));
		snapshot.views.push(vegetation_tree_field::TreeViewBufferStats::default());
		assert!(!CaptureSession::selection_ready(&snapshot));
		snapshot.views[0].selection_submissions = 1;
		snapshot.views[0].selection_pending = true;
		assert!(!CaptureSession::selection_ready(&snapshot));
		snapshot.views[0].selection_pending = false;
		snapshot.views[0].is_shadow = true;
		assert!(!CaptureSession::selection_ready(&snapshot));
		snapshot.views[0].is_shadow = false;
		snapshot.views[0].subview_index = 1;
		assert!(!CaptureSession::selection_ready(&snapshot));
		snapshot.views[0].subview_index = 0;
		assert!(CaptureSession::selection_ready(&snapshot));
	}

	#[test]
	fn patch_review_is_opt_in_high_resolution_without_changing_existing_shots() {
		assert_eq!(PATCH_CAPTURE_SHOTS.len(), 8);
		assert!(PATCH_CAPTURE_SHOTS
			.iter()
			.all(|shot| shot.is_patch() && shot.resolution() == (1600, 900)));
		assert!(TREE_CAPTURE_SHOTS
			.iter()
			.chain(REVIEW_CAPTURE_SHOTS)
			.all(|shot| !shot.is_patch() && shot.resolution() == (960, 540)));
	}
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
	fn visual_upgrade_pairs_keep_matching_composition_and_lighting() -> anyhow::Result<()> {
		let upgrades: Vec<_> = REVIEW_CAPTURE_SHOTS
			.iter()
			.filter(|shot| shot.name.starts_with("upgrade-"))
			.collect();
		assert_eq!(upgrades.len(), 20);
		for gpu in upgrades.iter().filter(|shot| shot.mode == CaptureMode::Gpu) {
			let name = gpu.name.replace("-gpu", "-legacy");
			let legacy = upgrades
				.iter()
				.find(|shot| shot.name == name)
				.ok_or_else(|| anyhow::anyhow!("missing composition comparison {name}"))?;
			assert_eq!(gpu.scene, legacy.scene);
			assert_eq!(gpu.camera, legacy.camera);
			assert_eq!(gpu.look_at, legacy.look_at);
			assert!(gpu.review_lighting && legacy.review_lighting);
			assert_eq!(gpu.wind_time_s, None);
			assert_eq!(legacy.wind_time_s, None);
		}
		assert!(TREE_CAPTURE_SHOTS
			.iter()
			.all(|shot| !shot.review_lighting && shot.wind_time_s.is_none()));
		Ok(())
	}

	#[test]
	fn wind_series_keeps_its_camera_scene_and_amplitude_at_four_fixed_times() {
		for prefix in ["wind-waialea-close-", "wind-jungle-canopy-detail-"] {
			let shots: Vec<_> = REVIEW_CAPTURE_SHOTS
				.iter()
				.filter(|shot| shot.name.starts_with(prefix))
				.collect();
			assert_eq!(shots.len(), 4);
			for (shot, expected_time) in shots.iter().zip([0.0, 0.75, 1.5, 2.25]) {
				assert_eq!(shot.wind_time_s, Some(expected_time));
				assert_eq!(shot.scene, shots[0].scene);
				assert_eq!(shot.camera, shots[0].camera);
				assert_eq!(shot.look_at, shots[0].look_at);
				assert_eq!(shot.mode, CaptureMode::Gpu);
				assert!(shot.review_lighting);
			}
		}
	}

	#[test]
	fn shadow_proof_changes_only_casting_for_each_arm() -> anyhow::Result<()> {
		let shadows: Vec<_> = REVIEW_CAPTURE_SHOTS
			.iter()
			.filter(|shot| shot.name.starts_with("shadow-"))
			.collect();
		assert_eq!(shadows.len(), 4);
		for on in shadows.iter().filter(|shot| shot.shadows) {
			let off_name = on.name.replace("-on-", "-off-");
			let off = shadows
				.iter()
				.find(|shot| shot.name == off_name)
				.ok_or_else(|| anyhow::anyhow!("missing shadow-off control {off_name}"))?;
			assert!(!off.shadows);
			assert_eq!(on.scene, off.scene);
			assert_eq!(on.mode, off.mode);
			assert_eq!(on.camera, off.camera);
			assert_eq!(on.look_at, off.look_at);
			assert_eq!(on.review_lighting, off.review_lighting);
			assert_eq!(on.wind_time_s, off.wind_time_s);
		}
		assert!(TREE_CAPTURE_SHOTS.iter().all(|shot| !shot.shadows));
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
			screenshot_requested_at: None,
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
