//! Reproducible renderer captures. Readback frames do not advance the authored camera path.
use std::{io::Write, path::PathBuf, time::Instant};

use bevy::{
	prelude::*,
	render::view::screenshot::{save_to_disk, Capturing, Screenshot},
};
use clap::Args;
use durham::{SharedTerrainStorage, TerrainCellLayout};
use terrain_shaders::{RefractionWater, TerrainShader, WaterSwell};

#[derive(Args, Clone, Debug)]
pub struct CaptureOptions {
	#[arg(long, default_value = "captures/durham")]
	pub output: PathBuf,
	#[arg(long, default_value_t = 42)]
	pub seed: u32,
	/// Camera position in world metres: --camera X Y Z.
	#[arg(long, num_args = 3, allow_hyphen_values = true, default_values = ["0", "1000", "1600"])]
	pub camera: Vec<f32>,
	#[arg(long, num_args = 3, allow_hyphen_values = true, default_values = ["0", "0", "0"])]
	pub target: Vec<f32>,
	/// Optional final camera position; linear path sampled at --fps.
	#[arg(long, num_args = 3, allow_hyphen_values = true)]
	pub camera_end: Option<Vec<f32>>,
	/// Optional scripted capsule center; real published wet surfaces drive contact events.
	#[arg(long, num_args = 3, allow_hyphen_values = true)]
	pub actor: Option<Vec<f32>>,
	#[arg(long, num_args = 3, allow_hyphen_values = true)]
	pub actor_end: Option<Vec<f32>>,
	/// Stop the actor after this many frames; remaining frames show ripple decay.
	#[arg(long)]
	pub actor_motion_frames: Option<u32>,
	#[arg(long, default_value_t = 1)]
	pub frames: u32,
	#[arg(long, default_value_t = 30)]
	pub fps: u32,
	#[arg(long, default_value_t = 0.0)]
	pub time: f32,
	#[arg(long)]
	pub no_water: bool,
	/// 0 beauty, 1 displacement, 2 normals, 3 foam, 4 flow.
	#[arg(long, default_value_t = 0)]
	pub water_debug: u32,
	#[arg(long, default_value_t = 1.0)]
	pub flow: f32,
	#[arg(long, default_value_t = 1.0)]
	pub geometry: f32,
	#[arg(long, default_value_t = 1.0)]
	pub wind: f32,
	/// Repeat up to four times: --swell DX DZ AMPLITUDE_M WAVELENGTH_M SPEED_MPS PHASE_RAD.
	#[arg(long, num_args = 6, action = clap::ArgAction::Append, allow_hyphen_values = true)]
	pub swell: Vec<f32>,
	/// Override the inherited surface current with a world XZ velocity in metres/second.
	#[arg(long, num_args = 2, allow_hyphen_values = true)]
	pub current: Option<Vec<f32>>,
	/// Current-line strength, 0..1; also applies to inherited current without --current.
	#[arg(long)]
	pub current_lines: Option<f32>,
	/// Fine terrain radius in 160 m cells. Capture mode omits the macro rings.
	#[arg(long, default_value_t = 4)]
	pub radius: i32,
	/// Shared terrain/water origin-cell edge; large values enable regional rendered views.
	#[arg(long, default_value_t = 160.0)]
	pub cell_size: f32,
	/// Shared terrain/water samples per axis are 2^res2.
	#[arg(long, default_value_t = 5)]
	pub res2: u8,
	/// Keep the playground mixed LOD bands instead of a uniform capture resolution.
	#[arg(long)]
	pub mixed_lod: bool,
	#[arg(long, default_value_t = 15.0)]
	pub warmup_seconds: f32,
	#[arg(long, default_value_t = 180.0)]
	pub timeout_seconds: f32,
	#[arg(long, default_value_t = 1280)]
	pub width: u32,
	#[arg(long, default_value_t = 720)]
	pub height: u32,
}

impl CaptureOptions {
	pub fn validate(&self) -> Result<(), String> {
		if self.frames == 0
			|| self.fps == 0
			|| !(1..=24).contains(&self.radius)
			|| self.width == 0
			|| self.height == 0
			|| self.water_debug > 4
			|| !(160.0..=2560.0).contains(&self.cell_size)
			|| !(2..=6).contains(&self.res2)
		{
			return Err("frames/fps/resolution must be positive, radius 1..24, debug 0..4, cell-size 160..2560, res2 2..6".into());
		}
		if self
			.camera
			.iter()
			.chain(&self.target)
			.chain(self.camera_end.iter().flatten())
			.chain(self.actor.iter().flatten())
			.chain(self.actor_end.iter().flatten())
			.chain([
				&self.time,
				&self.flow,
				&self.geometry,
				&self.wind,
				&self.warmup_seconds,
				&self.timeout_seconds,
			])
			.any(|x| !x.is_finite())
			|| self.time < 0.0
			|| self.warmup_seconds < 0.0
			|| self.timeout_seconds <= self.warmup_seconds
		{
			return Err(
				"capture values must be finite and timeout must exceed nonnegative warmup".into()
			);
		}
		if Vec3::from_slice(&self.camera).distance_squared(Vec3::from_slice(&self.target)) < 0.001 {
			return Err("camera and target must differ".into());
		}
		if self.actor_end.is_some() && self.actor.is_none() {
			return Err("--actor-end requires --actor".into());
		}
		self.apply_water_motion(&mut RefractionWater::default())?;
		Ok(())
	}

	/// The material setters own physical limits; capture validation uses the same
	/// path as rendering so invalid tuples cannot silently become different waves.
	fn apply_water_motion(&self, material: &mut RefractionWater) -> Result<(), String> {
		if self.swell.len() % 6 != 0 || self.swell.len() > 24 {
			return Err(
				"--swell requires six values per occurrence, with at most four swells".into()
			);
		}
		if !self.wind.is_finite() || self.wind < 0.0 {
			return Err("--wind must be a finite nonnegative amplitude multiplier".into());
		}
		// Always start from authored amplitudes, including during frozen readback
		// frames. Scaling the material's previous frame would compound --wind.
		let mut swells = if self.swell.is_empty() {
			RefractionWater::default().swells()
		} else {
			self.swell
				.chunks_exact(6)
				.map(|values| WaterSwell {
					direction: Vec2::new(values[0], values[1]),
					amplitude_m: values[2],
					wavelength_m: values[3],
					speed_mps: values[4],
					phase_radians: values[5],
				})
				.collect()
		};
		material.set_swells(&swells).map_err(|error| format!("--swell: {error}"))?;
		for swell in &mut swells {
			swell.amplitude_m *= self.wind;
		}
		material
			.set_swells(&swells)
			.map_err(|error| format!("--wind scaled swell: {error}"))?;
		if let Some(current) = &self.current {
			let [x, z] = current.as_slice() else {
				return Err("--current requires exactly two velocity components".into());
			};
			material
				.set_current(Vec2::new(*x, *z), 1.0, material.current_line_strength())
				.map_err(|error| format!("--current: {error}"))?;
		}
		if let Some(strength) = self.current_lines {
			material
				.set_current_line_strength(strength)
				.map_err(|error| format!("--current-lines: {error}"))?;
		}
		Ok(())
	}

	pub fn layout(&self) -> TerrainCellLayout {
		let mut layout = TerrainCellLayout::default();
		layout.cell_size = self.cell_size;
		let center = Vec2::new(self.target[0], self.target[2]) / self.cell_size;
		layout.origin = center.floor().as_ivec2() - IVec2::splat(self.radius);
		layout.extents = UVec2::splat((self.radius * 2) as u32);
		layout.outer_rings.clear();
		layout
	}
}

#[derive(Resource)]
pub struct CaptureSession {
	pub options: CaptureOptions,
	started: Instant,
	last_mesh_count: usize,
	stable_frames: u32,
	frame: u32,
	wait_frames: u32,
	pending: bool,
	initialized: bool,
	recording: bool,
}

impl CaptureSession {
	pub fn new(options: CaptureOptions) -> Self {
		Self {
			options,
			started: Instant::now(),
			last_mesh_count: 0,
			stable_frames: 0,
			frame: 0,
			wait_frames: 0,
			pending: false,
			initialized: false,
			recording: false,
		}
	}
}

#[derive(Component)]
pub(crate) struct CaptureActor;

pub(crate) fn tick_capture(
	mut commands: Commands,
	session: Option<ResMut<CaptureSession>>,
	mut camera: Query<&mut Transform, (With<Camera3d>, Without<CaptureActor>)>,
	mut actors: Query<&mut Transform, (With<CaptureActor>, Without<Camera3d>)>,
	mut actor_materials: ResMut<Assets<StandardMaterial>>,
	mut water: Query<&mut Visibility, (With<MeshMaterial3d<RefractionWater>>, Without<Node>)>,
	mut ui: Query<&mut Visibility, (With<Node>, Without<MeshMaterial3d<RefractionWater>>)>,
	mut materials: ResMut<Assets<RefractionWater>>,
	mut virtual_time: ResMut<Time<Virtual>>,
	mut frame_time: ResMut<Time>,
	meshes: Query<&Mesh3d>,
	terrain_meshes: Query<
		(
			&Mesh3d,
			&GlobalTransform,
			Option<&bevy::camera::primitives::Aabb>,
			Option<&ViewVisibility>,
			Option<&InheritedVisibility>,
		),
		With<MeshMaterial3d<TerrainShader>>,
	>,
	storage: Res<lod::hcsg::HcsgStorage>,
	mut mesh_assets: ResMut<Assets<Mesh>>,
	capturing: Query<Entity, With<Capturing>>,
	mut exit: MessageWriter<AppExit>,
) {
	let Some(mut session) = session else { return };
	let opts = session.options.clone();
	if !session.initialized {
		let result = std::fs::create_dir_all(&opts.output).and_then(|_| {
			std::fs::write(opts.output.join("settings.txt"), format!(
				"Durham renderer capture\n{opts:#?}\nargv={:?}\nMesh-count stability is a settling heuristic, not a proof of complete streaming.\nframe,shader_time,camera_x,camera_y,camera_z,meshes,vertices,elapsed_wall_seconds\n", std::env::args().collect::<Vec<_>>()))
		});
		if let Err(error) = result {
			error!("capture output: {error}");
			exit.write(AppExit::from_code(2));
			return;
		}
		if let Some(position) = &opts.actor {
			commands.spawn((
				CaptureActor,
				durham::WaterInteractor::capsule(0.35, 1.8),
				Transform::from_translation(Vec3::from_slice(position)),
				Mesh3d(mesh_assets.add(Capsule3d::new(0.35, 1.1))),
				MeshMaterial3d(actor_materials.add(StandardMaterial {
					base_color: Color::srgb(0.85, 0.28, 0.10),
					..default()
				})),
			));
		}
		session.initialized = true;
	}
	for mut vis in &mut ui {
		*vis = Visibility::Hidden;
	}
	for mut vis in &mut water {
		*vis = if opts.no_water { Visibility::Hidden } else { Visibility::Inherited };
	}
	let fraction = session.frame as f32 / opts.frames.saturating_sub(1).max(1) as f32;
	let start = Vec3::from_slice(&opts.camera);
	let end = opts.camera_end.as_ref().map(|p| Vec3::from_slice(p)).unwrap_or(start);
	let position = start.lerp(end, fraction);
	if let Ok(mut transform) = camera.single_mut() {
		*transform = Transform::from_translation(position)
			.looking_at(Vec3::from_slice(&opts.target), Vec3::Y);
	}
	if let Some(start) = &opts.actor {
		let start = Vec3::from_slice(start);
		let end = opts.actor_end.as_ref().map(|p| Vec3::from_slice(p)).unwrap_or(start);
		let motion_frames =
			opts.actor_motion_frames.unwrap_or(opts.frames).saturating_sub(1).max(1);
		let actor_fraction = (session.frame as f32 / motion_frames as f32).min(1.0);
		for mut transform in &mut actors {
			transform.translation = start.lerp(end, actor_fraction);
		}
	}
	let shader_time = opts.time + session.frame as f32 / opts.fps as f32;

	for (_, material) in materials.iter_mut() {
		if let Err(error) = opts.apply_water_motion(material) {
			error!("capture water motion: {error}");
			exit.write(AppExit::from_code(2));
			return;
		}
		material.debug = Vec4::new(opts.water_debug as f32, shader_time, opts.flow, opts.geometry);
	}
	let mesh_count = meshes.iter().count();
	let terrain_count = terrain_meshes.iter().count();
	if mesh_count == session.last_mesh_count && terrain_count > 0 {
		session.stable_frames += 1;
	} else {
		session.stable_frames = 0;
		session.last_mesh_count = mesh_count;
	}
	let elapsed = session.started.elapsed().as_secs_f32();
	if session.frame == 0
		&& !session.pending
		&& (elapsed < opts.warmup_seconds || session.stable_frames < 60)
	{
		if elapsed > opts.timeout_seconds {
			error!("capture failed to settle within {} seconds (terrain meshes={terrain_count}, all meshes={mesh_count})", opts.timeout_seconds);
			exit.write(AppExit::from_code(3));
		}
		return;
	}
	if !session.recording {
		// Generation and mesh fulfillment may depend on elapsed time. Only freeze
		// after real-time warmup; restart the capture clock at its authored phase.
		commands.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
			std::time::Duration::ZERO,
		));
		*virtual_time = Time::<Virtual>::default();
		session.recording = true;
	}
	let delta = (shader_time - virtual_time.elapsed_secs()).max(0.0);
	virtual_time.advance_by(std::time::Duration::from_secs_f32(delta));
	*frame_time = virtual_time.as_generic();
	if session.pending {
		session.wait_frames += 1;
		if session.wait_frames > 300 {
			error!("capture readback timed out");
			exit.write(AppExit::from_code(4));
			return;
		}
		if session.wait_frames < 3 || !capturing.is_empty() {
			return;
		}
		// Confirm the saver actually produced a file; never report an absent image as success.
		if !opts.output.join(format!("frame-{:05}.png", session.frame)).is_file() {
			return;
		}
		session.pending = false;
		session.frame += 1;
		if session.frame >= opts.frames {
			exit.write(AppExit::Success);
		}
		return;
	}
	if session.frame >= opts.frames {
		return;
	}
	let vertices: usize = meshes
		.iter()
		.filter_map(|m| mesh_assets.get(&m.0))
		.map(Mesh::count_vertices)
		.sum();
	let row = format!(
		"{},{shader_time},{},{},{},{mesh_count},{vertices},{elapsed}\n",
		session.frame, position.x, position.y, position.z
	);
	if let Err(error) = std::fs::OpenOptions::new()
		.append(true)
		.open(opts.output.join("settings.txt"))
		.and_then(|mut f| f.write_all(row.as_bytes()))
	{
		error!("capture manifest: {error}");
		exit.write(AppExit::from_code(2));
		return;
	}
	if session.frame == 0 {
		let layout = opts.layout();
		let target_height = storage.try_composed_height_at(&layout, opts.target[0], opts.target[2]);
		let camera_height = storage.try_composed_height_at(&layout, position.x, position.z);
		let transform = Transform::from_translation(position)
			.looking_at(Vec3::from_slice(&opts.target), Vec3::Y);
		let mut diagnostic = format!("target_ground={target_height:?}\ncamera_ground={camera_height:?}\ncamera_pose={transform:?}\nterrain_meshes={terrain_count}\n");
		for (handle, pose, bounds, view, inherited) in &terrain_meshes {
			diagnostic.push_str(&format!("mesh={:?} pose={pose:?} local_bounds={bounds:?} view_visible={view:?} inherited_visible={inherited:?}\n",handle.0.id()));
		}
		if let Err(error) = std::fs::write(opts.output.join("scene-diagnostics.txt"), diagnostic) {
			error!("capture diagnostics: {error}");
			exit.write(AppExit::from_code(2));
			return;
		}
	}
	let path = opts.output.join(format!("frame-{:05}.png", session.frame));
	if path.exists() {
		if let Err(error) = std::fs::remove_file(&path) {
			error!("cannot replace capture: {error}");
			exit.write(AppExit::from_code(2));
			return;
		}
	}
	commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
	session.pending = true;
	session.wait_frames = 0;
}

/// Sample after contact generation/upload, once for each requested capture frame.
pub(crate) fn record_interaction_stats(
	session: Option<Res<CaptureSession>>,
	time: Res<Time>,
	stats: Res<durham::WaterInteractionStats>,
	history: Res<durham::WaterInteractionHistory>,
	surface: Option<durham::DurhamSurface>,
	actors: Query<(&GlobalTransform, &durham::WaterInteractor), With<CaptureActor>>,
	assets: Res<durham::WaterMeshAssets>,
	materials: Res<Assets<RefractionWater>>,
	mut exit: MessageWriter<AppExit>,
) {
	let Some(session) = session else { return };
	if !session.recording || !session.pending || session.wait_frames != 0 {
		return;
	}
	let contacts: Vec<_> = actors
		.iter()
		.map(|(pose, actor)| {
			let point = pose.transform_point(actor.offset);
			(point, surface.as_ref().map(|s| s.water_surface_at(point.xz())))
		})
		.collect();
	let first = history.records().first().map(|e| (e.kind, e.origin, e.birth, e.body_key));
	let uniform = materials.get(&assets.material).map(|m| m.disturbances.meta);
	let row = format!("frame={} time={} emitted={} dropped={} active={} queries={} cpu_micros={} upload_bytes={} history={} surface_available={} uniform={uniform:?} first={first:?} contacts={contacts:?}\n",
		session.frame, time.elapsed_secs(), stats.emitted, stats.dropped, stats.active,
		stats.queries_this_frame, stats.cpu_micros, stats.upload_bytes, history.records().len(), surface.is_some());
	let path = session.options.output.join("interaction-stats.txt");
	let result = if session.frame == 0 {
		std::fs::write(path, row)
	} else {
		std::fs::OpenOptions::new()
			.append(true)
			.create(true)
			.open(path)
			.and_then(|mut f| f.write_all(row.as_bytes()))
	};
	if let Err(error) = result {
		error!("capture interaction telemetry: {error}");
		exit.write(AppExit::from_code(2));
	}
}

#[cfg(test)]
mod tests {
	use crate::capture::CaptureOptions;
	use crate::PlaygroundCommand;

	fn capture_options(arguments: &str) -> Result<CaptureOptions, String> {
		let PlaygroundCommand::Capture(options) = PlaygroundCommand::parse_line(arguments)? else {
			return Err("capture variant".into());
		};
		Ok(options)
	}

	#[test]
	fn capture_negative_coordinates_seed_and_bounded_layout() -> Result<(), String> {
		let command = PlaygroundCommand::parse_line("capture --seed 71 --camera -420 80 -900 --target -161 0 -321 --radius 2 --no-water --frames 12")?;
		let PlaygroundCommand::Capture(options) = command else {
			return Err("capture variant".into());
		};
		options.validate()?;
		assert_eq!(options.seed, 71);
		assert!(options.no_water);
		assert_eq!(options.frames, 12);
		let layout = options.layout();
		assert_eq!(layout.origin, bevy::math::IVec2::new(-4, -5));
		assert_eq!(layout.extents, bevy::math::UVec2::splat(4));
		assert!(layout.outer_rings.is_empty());
		Ok(())
	}

	#[test]
	fn capture_rejects_nonfinite_and_zero_frame_settings() -> Result<(), String> {
		for arguments in [
			"capture --frames 0",
			"capture --fps 0",
			"capture --camera NaN 5 6",
			"capture --warmup-seconds 10 --timeout-seconds 5",
		] {
			let command = PlaygroundCommand::parse_line(arguments)?;
			let PlaygroundCommand::Capture(options) = command else {
				return Err("capture variant".into());
			};
			assert!(options.validate().is_err());
		}
		Ok(())
	}

	#[test]
	fn capture_rejects_incomplete_motion_groups() {
		for arguments in [
			"capture --swell 1 0 0.4 64 3",
			"capture --swell 1 0 0.4 64 3 0 2",
			"capture --current 2",
			"capture --current 2 0 1",
		] {
			assert!(capture_options(arguments).is_err(), "accepted incomplete tuple: {arguments}");
		}
	}

	#[test]
	fn capture_validates_motion_bounds_before_starting_renderer() -> Result<(), String> {
		for arguments in [
			"capture --swell 0 0 0.4 64 3 0",
			"capture --swell 1 0 -0.1 64 3 0",
			"capture --swell 1 0 3 64 3 0",
			"capture --swell 1 0 0.4 0 3 0",
			"capture --swell 1 0 0.4 64 101 0",
			"capture --swell 1 0 0.4 64 3 NaN",
			"capture --swell 1 0 1.5 64 3 0 --wind 2",
			"capture --current 65 0",
			"capture --current NaN 0",
			"capture --current-lines 1.1",
			"capture --current-lines NaN",
		] {
			assert!(
				capture_options(arguments)?.validate().is_err(),
				"accepted invalid motion: {arguments}"
			);
		}
		Ok(())
	}

	#[test]
	fn capture_limits_repeated_swells_without_rejecting_signed_vectors() -> Result<(), String> {
		let four = "capture --swell -1 0 0.4 64 -3 0 --swell 0 -1 0.2 120 4 1 --swell 1 1 0.1 32 2 2 --swell 1 -1 0.1 360 7 -2 --current -2 1 --current-lines 0.4";
		capture_options(four)?.validate()?;
		assert!(capture_options(&format!("{four} --swell 1 0 0.1 64 2 0"))?.validate().is_err());
		Ok(())
	}

	#[test]
	fn frozen_capture_frames_do_not_compound_wind_scaling() -> Result<(), String> {
		let options = capture_options("capture --swell 1 0 1.5 64 3 0 --wind 0.5")?;
		let mut material = terrain_shaders::RefractionWater::default();
		options.apply_water_motion(&mut material)?;
		let first =
			material.swells().into_iter().map(|swell| swell.amplitude_m).collect::<Vec<_>>();
		for _ in 0..10 {
			options.apply_water_motion(&mut material)?;
		}
		assert_eq!(
			first,
			material.swells().into_iter().map(|swell| swell.amplitude_m).collect::<Vec<_>>()
		);
		Ok(())
	}
}
