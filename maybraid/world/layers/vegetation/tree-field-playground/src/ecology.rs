//! Opt-in, camera-matched reviews on nine separately admitted population tiles.

use bevy::prelude::*;
use vegetation_grass_field::{GrassFieldSettings, GrassGroveCatalog, GrassHabitat, GrassPatch};
use vegetation_shaders::wesl::{LodThresholds, WindInputs};
use vegetation_tree_field::{TreeField, TreeFieldSettings, TreeGrove, TreePatch, TreeRecipe};

use crate::capture::{CaptureScene, CaptureShot};
use crate::world::WorldForest;

const TILE_M: f32 = 100.0;
const CENTER: Vec3 = Vec3::new(150.0, 0.0, 150.0);
const OVERHEAD_M: f32 = 310.0;
const DROP_M: f32 = 450.0;
const SEED: u32 = 1670;
pub const READY_FRAMES: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Study {
	Dense,
	Meadow,
	Coral,
	Tropical,
	Woodland,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
	Overview,
	Edge,
	Crossed,
	Habitat,
}

use Study::{Coral, Dense, Meadow, Tropical, Woodland};
use View::{Crossed, Edge, Habitat, Overview};

pub const SHOTS: &[CaptureShot] = &[
	shot("ecology-dense-overview-gpu", Dense, Overview),
	shot("ecology-dense-edge-gpu", Dense, Edge),
	shot("ecology-meadow-overview-gpu", Meadow, Overview),
	shot("ecology-meadow-edge-gpu", Meadow, Edge),
	shot("ecology-meadow-crossed-gpu", Meadow, Crossed),
	shot("ecology-meadow-habitat-gpu", Meadow, Habitat),
	shot("ecology-coral-overview-gpu", Coral, Overview),
	shot("ecology-coral-edge-gpu", Coral, Edge),
	shot("ecology-coral-habitat-gpu", Coral, Habitat),
	shot("ecology-tropical-overview-gpu", Tropical, Overview),
	shot("ecology-tropical-edge-gpu", Tropical, Edge),
	shot("ecology-tropical-habitat-gpu", Tropical, Habitat),
	shot("ecology-woodland-overview-gpu", Woodland, Overview),
	shot("ecology-woodland-edge-gpu", Woodland, Edge),
	shot("ecology-woodland-habitat-gpu", Woodland, Habitat),
];

const fn shot(name: &'static str, study: Study, view: View) -> CaptureShot {
	let z = match study {
		Dense | Meadow => 119.0,
		Coral => 81.0,
		Tropical | Woodland => 152.0,
	};
	let pose = match view {
		Overview => (Vec3::new(138.0, 72.0, 237.0), Vec3::new(146.0, 0.0, 175.0)),
		Edge => (Vec3::new(96.0, 1.7, z), Vec3::new(108.0, -0.75, z - 6.0)),
		Crossed => (Vec3::new(104.0, 1.7, z - 4.0), Vec3::new(116.0, -0.75, z - 10.0)),
		Habitat => (Vec3::new(150.0, OVERHEAD_M, 150.0), CENTER),
	};
	let shot = CaptureShot::gpu(name, pose, CaptureScene::Ecology(study, view));
	match view {
		Habitat => shot.with_review_lighting(),
		_ => shot.with_art_stage(),
	}
}

// A few scaled storybook trees frame the same sight line through the woodland.
const TREES: &[(Vec3, f32)] = &[
	(Vec3::new(107.0, 0.0, 136.0), 1.05),
	(Vec3::new(118.0, 0.0, 152.0), 1.30),
	(Vec3::new(144.0, 0.0, 145.0), 0.92),
	(Vec3::new(155.0, 0.0, 103.0), 1.12),
	(Vec3::new(174.0, 0.0, 119.0), 0.87),
	(Vec3::new(194.0, 0.0, 181.0), 1.16),
	(Vec3::new(84.0, 0.0, 175.0), 1.20),
	(Vec3::new(93.0, 0.0, 192.0), 0.81),
];

#[derive(Resource)]
pub struct Fixture {
	study: Study,
	debug: bool,
	slots: usize,
}

impl Study {
	// X runs across each row, Z down the overhead image. Clamp the outer
	// neighbourhood to the nearest source tile at the edge of the fixture.
	fn habitat(self, x: i32, z: i32) -> GrassHabitat {
		use GrassHabitat::{Coral, Dry, Fern, Meadow, Monster, Scrub, Tall, Tropical};
		let rows = match self {
			Self::Dense => [[Meadow; 3]; 3],
			Self::Meadow => [[Dry, Tall, Monster], [Meadow, Tall, Monster], [Meadow, Meadow, Tall]],
			Self::Coral => [[Tall, Coral, Meadow], [Meadow, Coral, Coral], [Dry, Meadow, Coral]],
			Self::Tropical => {
				[[Tropical, Fern, Fern], [Fern, Tropical, Fern], [Meadow, Fern, Tropical]]
			}
			Self::Woodland => [[Scrub, Tall, Scrub], [Meadow, Tall, Meadow], [Scrub, Meadow, Tall]],
		};
		rows[z.clamp(0, 2) as usize][x.clamp(0, 2) as usize]
	}

	fn neighbourhood(self, x: i32, z: i32) -> [GrassHabitat; 9] {
		std::array::from_fn(|i| self.habitat(x + i as i32 % 3 - 1, z + i as i32 / 3 - 1))
	}

	pub fn apply(self, world: &mut World, view: View, shot: &CaptureShot) {
		let debug = view == Habitat;
		let retained = world
			.get_resource::<Fixture>()
			.is_some_and(|f| f.study == self && f.debug == debug);
		if !retained {
			crate::scene::clear_patches(world);
			let side = if debug { 3.0 * TILE_M } else { 1400.0 };
			crate::world::prepare_pilot_ground_sized(world, CENTER, Vec2::splat(side));
			let mut slots = 0;
			for z in 0..3 {
				for x in 0..3 {
					let origin = Vec2::new(x as f32, z as f32) * TILE_M;
					let patch = GrassPatch::population(
						origin,
						TILE_M,
						SEED,
						self.neighbourhood(x, z),
						|_| Some(0.0),
					);
					let patch = if debug { patch.with_population_debug() } else { patch };
					slots += patch.slot_count();
					world.spawn((WorldForest, Name::new(format!("ecology-{x}-{z}")), patch));
				}
			}
			if debug {
				spawn_grid(world);
			} else if self == Woodland {
				// The selection receipt is published before dispatch. Retained
				// grove spans settle after submission, unlike standalone patches
				// whose view-dependent selection is invalidated every frame.
				let patch = TreePatch::from_grove_placements(SEED, TREES, TreeRecipe::storybook());
				let field = TreeField::rebuild([&patch], world.resource::<TreeFieldSettings>());
				world.spawn((WorldForest, TreeGrove(std::sync::Arc::new(field))));
			}
			world.insert_resource(Fixture { study: self, debug, slots });
		}
		let wind = WindInputs { strength_m: 0.0, ..WindInputs::gentle_botw(0.0) };
		let mut trees = world.resource_mut::<TreeFieldSettings>();
		trees.lod = LodThresholds::grove_tree();
		trees.freeze_time_s = Some(0.0);
		trees.wind = wind;
		trees.diagnostics = true;
		let mut grass = world.resource_mut::<GrassFieldSettings>();
		grass.freeze_time_s = Some(0.0);
		grass.wind = wind;
		// Hold geometry and density constant across the elevated views so
		// changes in LOD cannot be mistaken for habitat boundaries.
		let mut lod = LodThresholds::grove_grass();
		lod.card_m = DROP_M;
		if matches!(view, Overview | Habitat) {
			lod.near_m = 0.0;
			lod.mid_m = if debug { 0.0 } else { DROP_M };
			lod.mid_density = 1.0;
			lod.card_density = 1.0;
		}
		grass.grove_lod_override = Some(lod);
		crate::pilot::apply_review_lighting(world, true);
		if debug {
			world.insert_resource(ClearColor(Color::srgb(0.08, 0.10, 0.12)));
		} else {
			crate::art::apply(world, shot);
		}
	}
}

impl Fixture {
	pub fn tree_count(&self) -> usize {
		if self.study == Woodland && !self.debug {
			TREES.len()
		} else {
			0
		}
	}

	pub fn ready(&self, grass: &GrassGroveCatalog) -> bool {
		grass.last_writes == 0
			&& grass.live_grove_count() == 9
			&& self.slots > 0
			&& grass.resident_blades() == self.slots
	}

	pub fn receipt(&self, grass: &GrassGroveCatalog) -> String {
		format!(
			"ecology={:?} footprint_m=300 tile_m={TILE_M} seed={SEED} tiles={} habitat_debug={} source_grid_x_fast={:?} grass_resident_slots={} grass_active_sites=not_read_back preview_drop_m={DROP_M}\n",
			self.study, grass.live_grove_count(), self.debug, self.study.neighbourhood(1, 1), grass.resident_blades()
		)
	}
}

fn spawn_grid(world: &mut World) {
	// Lift the grid clear of the blades. Project it onto the exact tile
	// boundaries at ground level, including perspective at the outer edges.
	let y = 8.0;
	let scale = (OVERHEAD_M - y) / OVERHEAD_M;
	let mesh = world
		.resource_mut::<Assets<Mesh>>()
		.add(Plane3d::default().mesh().size(3.0 * TILE_M * scale, 1.65));
	let material = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
		unlit: true,
		base_color: Color::srgb(0.085, 0.12, 0.14),
		..default()
	});
	for i in 0..=3 {
		let offset = (i as f32 - 1.5) * TILE_M * scale;
		for (axis, angle) in [(Vec3::Z, 0.0), (Vec3::X, std::f32::consts::FRAC_PI_2)] {
			world.spawn((
				WorldForest,
				Mesh3d(mesh.clone()),
				MeshMaterial3d(material.clone()),
				Transform::from_translation(CENTER + Vec3::Y * y + axis * offset)
					.with_rotation(Quat::from_rotation_y(angle)),
			));
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn dense_control_covers_every_source_and_neighbour() {
		for z in 0..3 {
			for x in 0..3 {
				assert_eq!(Dense.neighbourhood(x, z), [GrassHabitat::Meadow; 9]);
			}
		}
		for view in [Edge, Overview] {
			assert!(SHOTS.iter().any(|s| s.scene == CaptureScene::Ecology(Dense, view)));
		}
	}

	#[test]
	fn adjacent_tiles_agree_about_every_shared_neighbour() {
		for study in [Dense, Meadow, Coral, Tropical, Woodland] {
			for z in 0..3 {
				for x in 0..3 {
					let tile = study.neighbourhood(x, z);
					if x < 2 {
						let east = study.neighbourhood(x + 1, z);
						for row in [0, 3, 6] {
							assert_eq!(tile[row + 1..row + 3], east[row..row + 2]);
						}
					}
					if z < 2 {
						assert_eq!(tile[3..], study.neighbourhood(x, z + 1)[..6]);
					}
				}
			}
		}
	}

	#[test]
	fn cameras_cover_the_grid_and_cross_a_real_transition() {
		for study in [Meadow, Coral, Tropical, Woodland] {
			assert_ne!(study.habitat(0, 1), study.habitat(1, 1));
			for view in [Overview, Habitat, Edge] {
				let scene = CaptureScene::Ecology(study, view);
				assert!(SHOTS.iter().any(|s| s.scene == scene && s.visual_review()));
			}
		}
		let before = shot("", Meadow, Edge);
		let after = shot("", Meadow, Crossed);
		assert!(before.camera.x < TILE_M && after.camera.x > TILE_M);
		assert_eq!(before.look_at - before.camera, after.look_at - after.camera);
		let extent = OVERHEAD_M * (55.0_f32.to_radians() * 0.5).tan();
		assert!(extent > 1.5 * TILE_M);
		assert!(Vec3::new(150.0, OVERHEAD_M, 150.0).length() < DROP_M);
	}
}
