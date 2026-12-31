use std::path::{Path, PathBuf};

use bevy::prelude::*;
use durham_playground::{PendingStartupCommand, PlaygroundCommand, TerrainModelsPlaygroundPlugin};

fn assets_root() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../assets")
}

fn main() -> AppExit {
	let startup = PlaygroundCommand::parse_startup_command().unwrap_or_else(|e| {
		eprintln!("{e}");
		std::process::exit(2);
	});

	let (startup, capture) = match startup {
		Some(PlaygroundCommand::Overview(options)) => {
			if let Err(error) = options.run() {
				eprintln!("{error}");
				std::process::exit(2);
			}
			return AppExit::Success;
		}
		Some(PlaygroundCommand::Capture(options)) => {
			if let Err(error) = options.validate() {
				eprintln!("{error}");
				std::process::exit(2);
			}
			(None, Some(options))
		}
		other => (other, None),
	};
	let resolution = capture.as_ref().map_or((1280, 720), |c| (c.width, c.height));
	let assets_path = assets_root();
	let mut app = App::new();
	if let Some(options) = capture {
		app.insert_resource(durham_playground::capture::CaptureSession::new(options));
	}
	app.add_plugins(
		DefaultPlugins
			.set(WindowPlugin {
				primary_window: Some(Window {
					title: "Durham Terrain Models Playground".into(),
					resolution: resolution.into(),
					..default()
				}),
				..default()
			})
			.set(AssetPlugin { file_path: assets_path.to_string_lossy().into(), ..default() }),
	)
	.insert_resource(PendingStartupCommand(startup))
	.add_plugins(TerrainModelsPlaygroundPlugin)
	.run()
}
