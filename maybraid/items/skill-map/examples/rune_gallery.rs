//! Inspect inventory paint cameras in a strip. Press Escape or close the window to exit.
use bevy::{audio::AudioPlugin, prelude::*, window::WindowResolution};
use character_items::{SkillMapKind, SkillMapSpec};
use maybraid_skill_map::{
	spawn_skill_map_icon_view, SkillMapId, SkillMapTileAssets, SkillMapTileMaterialPlugin,
};

fn main() {
	App::new()
		.add_plugins(
			DefaultPlugins
				.set(WindowPlugin {
					primary_window: Some(Window {
						title: "Maybraid runes".into(),
						resolution: WindowResolution::new(1376, 288).with_scale_factor_override(1.),
						..default()
					}),
					..default()
				})
				.set(AssetPlugin {
					file_path: format!("{}/../../assets", env!("CARGO_MANIFEST_DIR")),
					..default()
				})
				.disable::<AudioPlugin>(),
		)
		.add_plugins(SkillMapTileMaterialPlugin)
		.insert_resource(ClearColor(Color::srgb(0.045, 0.096, 0.131)))
		.add_systems(PostStartup, setup)
		.add_systems(Update, |keys: Res<ButtonInput<KeyCode>>, mut exit: MessageWriter<AppExit>| {
			if keys.just_pressed(KeyCode::Escape) {
				exit.write(AppExit::Success);
			}
		})
		.run();
}
fn setup(
	mut commands: Commands,
	mut images: ResMut<Assets<Image>>,
	tiles: Res<SkillMapTileAssets>,
	assets: Res<AssetServer>,
) {
	commands.spawn((Camera2d, IsDefaultUiCamera));
	for (i, &kind) in SkillMapKind::VALUES.iter().enumerate() {
		let booth = commands.spawn((Transform::default(), Visibility::default())).id();
		let (image, _) = spawn_skill_map_icon_view(
			&mut commands,
			&mut images,
			&tiles,
			&assets,
			SkillMapSpec::new(kind, 11),
			SkillMapId(8 + i as u32),
			booth,
		);
		commands.spawn((
			ImageNode::new(image),
			Node {
				position_type: PositionType::Absolute,
				left: px(16. + i as f32 * 272.),
				top: px(16.),
				width: px(256.),
				height: px(256.),
				border_radius: BorderRadius::all(px(18.)),
				..default()
			},
		));
	}
}
