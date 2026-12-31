//! Slim world-playground commands. Forest + terrain extents are baked in.

use bevy::prelude::*;
use world_player::commands::{RequestMeshStats, RequestModeCharacter, RequestModeFree};

use crate::screenshot::RequestGameplayScreenshot;
use world_player::{CharacterSpecies, RequestFpsToggle, RequestSetCharacter};

use clap::{Parser, Subcommand};
use game_commands::command::{CommandConsoleOutput, CommandScript, GameCommand};

use maybraid_sky::{
	SkyClock, SkyCommand, SKY_PHASE_DAWN, SKY_PHASE_DUSK, SKY_PHASE_GOLDEN, SKY_PHASE_MORNING,
	SKY_PHASE_NIGHT, SKY_PHASE_NOON,
};

use mob_scenes::MobKind;

use crate::mob_spawn::RequestSpawnMobs;
use crate::{RequestForceOffscreen, RequestRenderScale, RequestVsyncToggle};

#[cfg(feature = "debug-commands")]
use std::path::PathBuf;

pub const PLAYGROUND_CLI_NAME: &str = "maybraid-world";
pub type Script = CommandScript<PlaygroundCommand>;

#[derive(Clone, Parser, Component)]
#[command(
	name = "maybraid-world",
	version,
	about = "World model: Durham terrain, streamed forest, sky dome, character. --start-at X,Z (or MAYBRAID_START_AT) places the player on that XZ.",
	rename_all = "kebab-case",
	disable_help_subcommand = true
)]
pub enum PlaygroundCommand {
	Help,
	Script(Script),
	/// Switch between free-look fly camera and third-person character control.
	#[command(subcommand)]
	Mode(Mode),
	/// Replace the capsule with a character (default preview recipe).
	SetCharacter {
		species: CharacterSpecies,
	},
	#[command(subcommand)]
	Stats(Stats),
	/// Inspect or drive the Discovery sky clock.
	#[command(subcommand)]
	Sky(Sky),
	/// Internal 3D shading scale (`scale ×` window physical size).
	#[command(subcommand)]
	Render(Render),
	/// Debug mob placement (Tracy actor-density flights).
	#[command(subcommand)]
	Mobs(Mobs),
	/// Debug boss encounter generation and placement.
	#[cfg(feature = "debug-commands")]
	#[command(subcommand)]
	Boss(Boss),
	/// Capture the primary window to a PNG via GPU readback.
	Screenshot {
		path: std::path::PathBuf,
	},
	/// Capture the final window composition, including HUD and menus.
	#[cfg(feature = "debug-commands")]
	ScreenshotWindow {
		path: PathBuf,
	},
	/// Debug commands for testing (debug builds only).
	#[cfg(feature = "debug-commands")]
	#[command(subcommand)]
	Debug(DebugCommand),
	/// Auto-capture screenshots via script (debug builds only).
	#[cfg(feature = "debug-commands")]
	AutoCapture {
		/// Path to script file with wait/debug/screenshot/exit commands
		#[arg(long)]
		script: PathBuf,
	},
	/// Script control commands (wait, wait-for-world-ready).
	#[cfg(feature = "debug-commands")]
	#[command(subcommand, hide = true)]
	ScriptCtrl(ScriptCommand),
}

#[derive(Clone, Subcommand)]
#[command(rename_all = "kebab-case")]
pub enum Mobs {
	/// Place `count` hosts of one family on a square grid. Rosters are fixed by `--seed`.
	Spawn {
		kind: MobKindArg,
		count: u32,
		/// Grid center `X,Z`; defaults to the player.
		#[arg(long, value_parser = parse_xz, allow_hyphen_values = true)]
		at: Option<Vec2>,
		#[arg(long, default_value_t = 24.0)]
		spacing: f32,
		#[arg(long, default_value_t = 1)]
		seed: u32,
		/// Use the Discovery encounter roster. The Brenal benchmark always stays pure.
		#[arg(long)]
		world: bool,
	},
	/// Inspect mob materialization state: host count, pending groups, body/NPC counts.
	Inspect,
	/// Show homeostatic mob status: current cell, flagged neighbors, active mobs.
	#[cfg(feature = "debug-commands")]
	Homeostatic,
}

#[derive(Clone, Subcommand)]
#[command(rename_all = "kebab-case")]
pub enum Boss {
	/// Generate and present the Bikanwarda chained encounter.
	Spawn {
		/// Boss center position `X,Z`; defaults to player position.
		#[arg(long, value_parser = parse_xz, allow_hyphen_values = true)]
		at: Option<Vec2>,
	},
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum MobKindArg {
	/// Pack with a Brenal-only roster for repeatable crowd runs.
	Brenal,
	Herd,
	Pack,
	Raider,
	Guard,
	Pleb,
	Rambles,
	Brawler,
}

impl From<MobKindArg> for MobKind {
	fn from(kind: MobKindArg) -> Self {
		match kind {
			MobKindArg::Herd => Self::Herd,
			MobKindArg::Pack | MobKindArg::Brenal => Self::Pack,
			MobKindArg::Raider => Self::Raider,
			MobKindArg::Guard => Self::Guard,
			MobKindArg::Pleb => Self::Pleb,
			MobKindArg::Rambles => Self::Rambles,
			MobKindArg::Brawler => Self::Brawler,
		}
	}
}

fn parse_xz(raw: &str) -> Result<Vec2, String> {
	let (x, z) = raw.split_once(',').ok_or_else(|| format!("expected X,Z, got {raw:?}"))?;
	let x = x.trim().parse::<f32>().map_err(|error| format!("x: {error}"))?;
	let z = z.trim().parse::<f32>().map_err(|error| format!("z: {error}"))?;
	Ok(Vec2::new(x, z))
}

impl Mobs {
	fn react(self, commands: &mut Commands, console: &mut String) {
		match self {
			Mobs::Spawn { kind, count, at, spacing, seed, world } => {
				commands.spawn(RequestSpawnMobs {
					kind: kind.into(),
					brenals: kind == MobKindArg::Brenal,
					world,
					count,
					at,
					spacing: spacing.max(1.0),
					seed,
				});
				*console = format!("mobs spawn {kind:?} x{count}: pending");
			}
			Mobs::Inspect => {
				commands.spawn(crate::mob_spawn::RequestMobInspect);
				*console = "mobs inspect: pending".into();
			}
			#[cfg(feature = "debug-commands")]
			Mobs::Homeostatic => {
				commands.spawn(RequestHomeostaticStatus);
				*console = "mobs homeostatic: pending".into();
			}
		}
	}
}

#[cfg(feature = "debug-commands")]
impl Boss {
	fn react(self, commands: &mut Commands, console: &mut String) {
		match self {
			Boss::Spawn { at } => {
				commands.spawn(crate::boss_spawn::RequestSpawnBoss { at });
				*console = "boss spawn: generating Bikanwarda encounter".to_string();
			}
		}
	}
}

#[cfg(feature = "debug-commands")]
#[derive(Component, Clone, Copy, Debug)]
pub struct RequestHomeostaticStatus;

#[derive(Clone, Subcommand)]
#[command(rename_all = "kebab-case")]
pub enum Mode {
	/// Free-look fly camera (WASD + mouse, Space/Shift vertical).
	Free,
	/// Capsule or character with third-person camera (WASD move, Space jump).
	Character,
}

#[derive(Clone, Subcommand)]
#[command(rename_all = "kebab-case")]
pub enum Sky {
	/// Print phase, nearest preset, paused, and cycle length.
	Status,
	Dawn,
	Morning,
	Noon,
	Golden,
	Dusk,
	Night,
	/// Set phase in `0..1` (wraps). `0` midnight, `0.5` noon, `0.62` golden.
	At {
		phase: f32,
	},
	Pause,
	Play,
	/// Seconds per full day-night cycle.
	Rate {
		seconds: f32,
	},
}

#[derive(Clone, Subcommand)]
#[command(rename_all = "kebab-case")]
pub enum Render {
	/// Shade the 3D world at `factor ×` window physical size (`0.5`–`1.0`).
	Scale { factor: f32 },
	/// Keep the offscreen blit even at native resolution (`MAYBRAID_FORCE_OFFSCREEN`).
	Offscreen {
		#[arg(value_parser = parse_on_off, action = clap::ArgAction::Set)]
		enabled: bool,
	},
}

fn parse_on_off(raw: &str) -> Result<bool, String> {
	match raw.trim().to_ascii_lowercase().as_str() {
		"1" | "true" | "on" | "yes" => Ok(true),
		"0" | "false" | "off" | "no" => Ok(false),
		other => Err(format!("expected on/off, got {other:?}")),
	}
}

#[derive(Clone, Subcommand)]
#[command(rename_all = "kebab-case")]
pub enum Stats {
	/// Mesh triangle counts plus foliage / stick / structural LOD probe hosts.
	Mesh,
	/// Toggle the `[timing]` FPS log (and HUD when debug chrome is on).
	Fps,
	/// Toggle vsync (`AutoVsync` ↔ `Immediate`). Also `F8` / `MAYBRAID_VSYNC=off`.
	Vsync,
}

#[cfg(feature = "debug-commands")]
#[derive(Clone, Subcommand)]
#[command(rename_all = "kebab-case")]
pub enum DebugCommand {
	/// In-world chain review fixture (requires chain-review).
	#[cfg(feature = "chain-review")]
	#[command(subcommand)]
	Chain(crate::chain_review::ChainReviewCommand),
	/// Grant Lubikan charge points (goes through LubikanChargeRequest).
	GrantPoints { amount: f32 },
	/// Apply damage to the player.
	TakeDamage { amount: f32 },
	/// Spawn an NPC at player position.
	SpawnNpc,
	/// Activate the equipped Lubikan (writes LubikanActivationRequest).
	Activate,
	/// Toggle peaceful mode (disables hostile AI damage to player).
	Peaceful,
	/// Force third-person camera view (close map).
	Camera {
		#[arg(value_enum)]
		mode: CameraMode,
	},
	/// Teleport the player to the specified XYZ world position.
	Teleport { x: f32, y: f32, z: f32 },
	/// In the world playground, fire a laser, save noon and dusk views and exit.
	LaserTrails {
		dir: PathBuf,
		#[arg(long, value_enum, default_value = "braid")]
		family: firearms::LaserFamily,
		#[arg(long, value_enum, default_value = "multicolor")]
		palette: firearms::LaserPalette,
		/// Rendered frames to allow for streaming after the beam reaches full length.
		#[arg(long, default_value_t = 30)]
		settle: u32,
	},
	/// Capture a timed sequence of screenshots.
	Capture {
		/// Output directory for frames
		dir: std::path::PathBuf,
		/// Seconds between frames
		#[arg(long, default_value = "2.0")]
		every: f32,
		/// Number of frames to capture
		#[arg(long, default_value = "10")]
		count: u32,
	},
}

/// Script-only commands for delays and readiness gates.
#[cfg(feature = "debug-commands")]
#[derive(Clone, Debug, Parser)]
#[command(rename_all = "kebab-case")]
pub enum ScriptCommand {
	/// Wait for a duration before executing the next command.
	Wait { seconds: f32 },
	/// Wait until the world is ready (player spawned, camera active, terrain loaded).
	WaitForWorldReady,
}

#[cfg(feature = "debug-commands")]
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum CameraMode {
	ThirdPerson,
}

impl PlaygroundCommand {
	pub fn long_help_string() -> String {
		<Self as GameCommand>::long_help_string()
	}

	pub fn parse_startup_command() -> Result<Option<Self>, String> {
		<Self as GameCommand>::parse_startup_command()
	}

	pub fn parse_startup_from_argv_tail(
		tail: Vec<std::ffi::OsString>,
	) -> Result<Option<Self>, String> {
		<Self as GameCommand>::parse_startup_from_argv_tail(tail)
	}

	pub fn react(self, commands: &mut Commands, console: &mut String) {
		match self {
			PlaygroundCommand::Help => *console = Self::long_help_string(),
			PlaygroundCommand::Script(s) => {
				#[cfg(feature = "debug-commands")]
				{
					// Scripts use the queue system if world_debug is active
					*console = format!("script {}: use startup or queued mode", s.path.display());
				}
				#[cfg(not(feature = "debug-commands"))]
				{
					s.run(commands, console);
				}
			}
			PlaygroundCommand::Mode(mode) => mode.react(commands, console),
			PlaygroundCommand::SetCharacter { species } => {
				commands.spawn(RequestSetCharacter { species });
				*console = format!("set-character {}: pending", species.label());
			}
			PlaygroundCommand::Stats(stats) => stats.react(commands, console),
			PlaygroundCommand::Sky(sky) => sky.react(commands, console),
			PlaygroundCommand::Render(render) => render.react(commands, console),
			PlaygroundCommand::Mobs(mobs) => mobs.react(commands, console),
			#[cfg(feature = "debug-commands")]
			PlaygroundCommand::Boss(boss) => boss.react(commands, console),
			PlaygroundCommand::Screenshot { path } => {
				commands.spawn(RequestGameplayScreenshot { path: path.clone(), command_id: None });
				*console = format!("screenshot {}: pending", path.display());
			}
			#[cfg(feature = "debug-commands")]
			PlaygroundCommand::ScreenshotWindow { path } => {
				use bevy::render::view::screenshot::{save_to_disk, Screenshot};
				commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
				*console =
					format!("screenshot-window {}: final composition queued", path.display());
			}
			#[cfg(feature = "debug-commands")]
			PlaygroundCommand::Debug(debug) => debug.react(commands, console),
			#[cfg(feature = "debug-commands")]
			PlaygroundCommand::AutoCapture { script: _ } => {
				*console = "Auto-capture removed: use Bevy Screenshot API instead".to_string();
			}
			#[cfg(feature = "debug-commands")]
			PlaygroundCommand::ScriptCtrl(script_cmd) => {
				// ScriptCtrl commands handled specially in script runner
				*console = format!("script control: {:?}", script_cmd);
			}
		}
	}

	pub fn parse_line(line: &str) -> Result<Self, String> {
		<Self as GameCommand>::parse_line(line)
	}
}

impl Mode {
	fn react(self, commands: &mut Commands, console: &mut String) {
		match self {
			Mode::Free => {
				commands.spawn(RequestModeFree);
				*console = "mode free: pending".into();
			}
			Mode::Character => {
				commands.spawn(RequestModeCharacter);
				*console = "mode character: pending".into();
			}
		}
	}
}

impl Sky {
	fn react(self, commands: &mut Commands, console: &mut String) {
		let request = match self {
			Self::Status => SkyCommand::Status,
			Self::Dawn => SkyCommand::SetPhase(SKY_PHASE_DAWN),
			Self::Morning => SkyCommand::SetPhase(SKY_PHASE_MORNING),
			Self::Noon => SkyCommand::SetPhase(SKY_PHASE_NOON),
			Self::Golden => SkyCommand::SetPhase(SKY_PHASE_GOLDEN),
			Self::Dusk => SkyCommand::SetPhase(SKY_PHASE_DUSK),
			Self::Night => SkyCommand::SetPhase(SKY_PHASE_NIGHT),
			Self::At { phase } => SkyCommand::SetPhase(SkyClock::wrap_phase(phase)),
			Self::Pause => SkyCommand::SetPaused(true),
			Self::Play => SkyCommand::SetPaused(false),
			Self::Rate { seconds } => SkyCommand::SetPeriod(seconds.max(1.0)),
		};
		*console = match &request {
			SkyCommand::Status => "sky status: pending".into(),
			SkyCommand::SetPhase(phase) => format!("sky phase={phase:.3}"),
			SkyCommand::SetPaused(true) => "sky pause".into(),
			SkyCommand::SetPaused(false) => "sky play".into(),
			SkyCommand::SetPeriod(seconds) => format!("sky rate {seconds:.0}s"),
		};
		commands.spawn(request);
	}
}

impl Render {
	fn react(self, commands: &mut Commands, console: &mut String) {
		match self {
			Self::Scale { factor } => {
				let factor = crate::render_scale::RenderScale::clamp(factor);
				commands.spawn(RequestRenderScale(factor));
				*console = format!("render scale {factor:.3}: pending");
			}
			Self::Offscreen { enabled } => {
				commands.spawn(RequestForceOffscreen(enabled));
				*console =
					format!("render offscreen {}: pending", if enabled { "on" } else { "off" });
			}
		}
	}
}

impl Stats {
	fn react(self, commands: &mut Commands, console: &mut String) {
		match self {
			Stats::Mesh => {
				commands.spawn(RequestMeshStats);
				*console = "stats mesh: pending".into();
			}
			Stats::Fps => {
				commands.spawn(RequestFpsToggle);
				*console = "stats fps: toggling".into();
			}
			Stats::Vsync => {
				commands.spawn(RequestVsyncToggle);
				*console = "stats vsync: toggling".into();
			}
		}
	}
}

pub(crate) fn apply_sky_commands(
	requests: Query<(Entity, &SkyCommand)>,
	mut clock: ResMut<SkyClock>,
	mut commands: Commands,
	mut console: Option<ResMut<CommandConsoleOutput>>,
) {
	for (entity, request) in &requests {
		match *request {
			SkyCommand::Status => {}
			SkyCommand::SetPhase(phase) => clock.phase = SkyClock::wrap_phase(phase),
			SkyCommand::SetPaused(paused) => clock.paused = paused,
			SkyCommand::SetPeriod(seconds) => clock.period_secs = seconds.max(1.0),
		}
		if let Some(console) = console.as_mut() {
			console.0 = clock.status_line();
		}
		commands.entity(entity).despawn();
	}
}

#[cfg(feature = "debug-commands")]
#[derive(Component, Clone, Copy, Debug)]
pub struct RequestGrantPoints {
	pub amount: f32,
}

#[cfg(feature = "debug-commands")]
#[derive(Component, Clone, Copy, Debug)]
pub struct RequestTakeDamage {
	pub amount: f32,
}

#[cfg(feature = "debug-commands")]
#[derive(Component, Clone, Copy, Debug)]
pub struct RequestSpawnNpc;

#[cfg(feature = "debug-commands")]
#[derive(Component, Clone, Debug)]
pub struct RequestCapture {
	pub dir: std::path::PathBuf,
	pub interval_secs: f32,
	pub count: u32,
}

#[cfg(feature = "debug-commands")]
#[derive(Component, Clone, Copy, Debug)]
pub struct RequestActivate;

#[cfg(feature = "debug-commands")]
#[derive(Component, Clone, Copy, Debug)]
pub struct RequestPeaceful;

#[cfg(feature = "debug-commands")]
#[derive(Component, Clone, Copy, Debug)]
pub struct RequestCamera {
	pub mode: CameraMode,
}

#[cfg(feature = "debug-commands")]
#[derive(Component, Clone, Copy, Debug)]
pub struct RequestTeleport {
	pub position: Vec3,
}

#[cfg(feature = "debug-commands")]
impl DebugCommand {
	fn react(self, commands: &mut Commands, console: &mut String) {
		match self {
			#[cfg(feature = "chain-review")]
			DebugCommand::Chain(action) => {
				commands.spawn(crate::chain_review::RequestChainReview(action));
				*console = "debug chain: pending (see [chain-review] log)".into();
			}
			DebugCommand::GrantPoints { amount } => {
				commands.spawn(RequestGrantPoints { amount });
				*console = format!("debug grant-points {amount}: pending");
			}
			DebugCommand::TakeDamage { amount } => {
				commands.spawn(RequestTakeDamage { amount });
				*console = format!("debug take-damage {amount}: pending");
			}
			DebugCommand::SpawnNpc => {
				commands.spawn(RequestSpawnNpc);
				*console = "debug spawn-npc: pending".into();
			}
			DebugCommand::Activate => {
				commands.spawn(RequestActivate);
				*console = "debug activate: pending".into();
			}
			DebugCommand::Peaceful => {
				commands.spawn(RequestPeaceful);
				*console = "debug peaceful: pending".into();
			}
			DebugCommand::Camera { mode } => {
				commands.spawn(RequestCamera { mode });
				*console = format!("debug camera {:?}: pending", mode);
			}
			DebugCommand::Teleport { x, y, z } => {
				commands.spawn(RequestTeleport { position: Vec3::new(x, y, z) });
				*console = format!("debug teleport ({}, {}, {}): pending", x, y, z);
			}
			DebugCommand::LaserTrails { dir, family, palette, settle } => {
				*console = format!("laser trails {family:?} → {}", dir.display());
				commands.insert_resource(crate::laser_capture::LaserCapture::new(
					dir,
					firearms::LaserStyle::preset(family).with_palette(palette),
					settle,
				));
			}
			DebugCommand::Capture { dir, every, count } => {
				commands.spawn(RequestCapture { dir, interval_secs: every, count });
				*console = format!("debug capture: {} frames every {:.1}s", count, every);
			}
		}
	}
}

#[cfg(feature = "debug-commands")]
impl ScriptCommand {
	pub fn react(
		self,
		queue: &mut crate::script_queue::ScriptQueue,
		time: &Time,
		console: &mut String,
	) {
		match self {
			ScriptCommand::Wait { seconds } => {
				let wait_until = time.elapsed() + std::time::Duration::from_secs_f32(seconds);
				queue.wait_until = Some(wait_until);
				*console = format!("script: waiting {:.1}s", seconds);
			}
			ScriptCommand::WaitForWorldReady => {
				queue.wait_for_world_ready = true;
				*console = "script: waiting for world ready".into();
			}
		}
	}
}

impl PlaygroundCommand {
	#[cfg(feature = "debug-commands")]
	pub fn run_script_with_queue(
		path: &std::path::Path,
		queue: &mut crate::script_queue::ScriptQueue,
		_time: &Time,
		console: &mut String,
	) {
		let lines = match game_commands::command::read_script_lines(path) {
			Ok(l) => l,
			Err(e) => {
				*console = e;
				return;
			}
		};
		for (idx, line) in lines.iter().enumerate() {
			match Self::parse_line(line) {
				Ok(cmd) => {
					// All commands get enqueued - ScriptCtrl will be handled by queue processor
					queue.enqueue(cmd);
				}
				Err(e) => {
					*console = format!("{} line {}: {e}", path.display(), idx + 1);
				}
			}
		}
	}
}

impl GameCommand for PlaygroundCommand {
	const CLI_NAME: &'static str = PLAYGROUND_CLI_NAME;

	fn react(self, commands: &mut Commands, console: &mut String) {
		Self::react(self, commands, console);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[cfg(feature = "debug-commands")]
	#[test]
	fn parse_laser_capture() -> Result<(), String> {
		let command = PlaygroundCommand::parse_line("debug laser-trails stills --family spectral")?;
		assert!(matches!(
			command,
			PlaygroundCommand::Debug(DebugCommand::LaserTrails {
				family: firearms::LaserFamily::Spectral,
				settle: 30,
				..
			})
		));
		Ok(())
	}

	#[cfg(feature = "debug-commands")]
	#[test]
	fn parse_final_window_screenshot() -> Result<(), String> {
		let command = PlaygroundCommand::parse_line("screenshot-window /tmp/final-window.png")?;
		let PlaygroundCommand::ScreenshotWindow { path } = command else {
			return Err("expected final window capture".into());
		};
		assert_eq!(path, PathBuf::from("/tmp/final-window.png"));
		Ok(())
	}

	#[test]
	fn parse_stats_mesh() {
		let cmd = PlaygroundCommand::parse_line("stats mesh").unwrap();
		assert!(matches!(cmd, PlaygroundCommand::Stats(Stats::Mesh)));
	}

	#[test]
	fn parse_stats_vsync() {
		let cmd = PlaygroundCommand::parse_line("stats vsync").unwrap();
		assert!(matches!(cmd, PlaygroundCommand::Stats(Stats::Vsync)));
	}

	#[test]
	fn parse_render_scale() -> anyhow::Result<()> {
		let cmd = PlaygroundCommand::parse_line("render scale 0.75")
			.map_err(|error| anyhow::anyhow!("{error}"))?;
		match cmd {
			PlaygroundCommand::Render(Render::Scale { factor }) => {
				anyhow::ensure!((factor - 0.75).abs() < 1e-4, "factor {factor}");
			}
			_ => anyhow::bail!("expected render scale 0.75"),
		}
		Ok(())
	}

	#[test]
	fn parse_render_offscreen() -> anyhow::Result<()> {
		let on = PlaygroundCommand::parse_line("render offscreen on")
			.map_err(|error| anyhow::anyhow!("{error}"))?;
		assert!(matches!(on, PlaygroundCommand::Render(Render::Offscreen { enabled: true })));
		let off = PlaygroundCommand::parse_line("render offscreen off")
			.map_err(|error| anyhow::anyhow!("{error}"))?;
		assert!(matches!(off, PlaygroundCommand::Render(Render::Offscreen { enabled: false })));
		Ok(())
	}

	#[test]
	fn parse_sky_presets() {
		let noon = PlaygroundCommand::parse_line("sky noon").unwrap();
		assert!(matches!(noon, PlaygroundCommand::Sky(Sky::Noon)));
		let at = PlaygroundCommand::parse_line("sky at 0.35").unwrap();
		assert!(
			matches!(at, PlaygroundCommand::Sky(Sky::At { phase }) if (phase - 0.35).abs() < 1e-4)
		);
		let rate = PlaygroundCommand::parse_line("sky rate 1200").unwrap();
		assert!(
			matches!(rate, PlaygroundCommand::Sky(Sky::Rate { seconds }) if (seconds - 1200.0).abs() < 1e-3)
		);
	}

	#[test]
	fn parse_mobs_spawn() {
		assert!(matches!(
			PlaygroundCommand::parse_line("mobs spawn brenal 4 --seed 7").unwrap(),
			PlaygroundCommand::Mobs(Mobs::Spawn {
				kind: MobKindArg::Brenal,
				count: 4,
				seed: 7,
				..
			})
		));
		let cmd = PlaygroundCommand::parse_line("mobs spawn pleb 6 --at 40,-12.5 --seed 3 --world")
			.unwrap();
		let PlaygroundCommand::Mobs(Mobs::Spawn { kind, count, at, spacing, seed, world }) = cmd
		else {
			panic!("expected mobs spawn");
		};
		assert!(world);
		assert_eq!(kind, MobKindArg::Pleb);
		assert_eq!(count, 6);
		assert_eq!(at, Some(Vec2::new(40.0, -12.5)));
		assert_eq!(spacing, 24.0);
		assert_eq!(seed, 3);
		let west = PlaygroundCommand::parse_line("mobs spawn herd 1 --at -40,8").unwrap();
		assert!(matches!(
			west,
			PlaygroundCommand::Mobs(Mobs::Spawn { at: Some(at), .. }) if at == Vec2::new(-40.0, 8.0)
		));
		assert!(PlaygroundCommand::parse_line("mobs spawn pleb 2 --at 4").is_err());
	}

	#[test]
	fn player_down_is_not_a_playground_command() {
		assert!(
			PlaygroundCommand::parse_line("player down").is_err(),
			"lethal down stays agent-only; do not register it on the production `/` console"
		);
	}

	#[test]
	fn parse_mode_and_set_character() {
		let cmd = PlaygroundCommand::parse_line("mode character").unwrap();
		assert!(matches!(cmd, PlaygroundCommand::Mode(Mode::Character)));
		let set = PlaygroundCommand::parse_line("set-character braidman").unwrap();
		assert!(matches!(
			set,
			PlaygroundCommand::SetCharacter { species: CharacterSpecies::Braidman }
		));
	}

	#[test]
	fn parse_screenshot_path() {
		let cmd = PlaygroundCommand::parse_line("screenshot /tmp/canopy-noon.png").unwrap();
		let PlaygroundCommand::Screenshot { path } = cmd else {
			panic!("expected screenshot");
		};
		assert_eq!(path, std::path::PathBuf::from("/tmp/canopy-noon.png"));
	}
}
