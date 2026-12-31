//! Deterministic orientation study using the routed controller and Kin renderer.
//! cargo run -p fisticuffs-user --example paired -- /path/to/frames
use bevy::{
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot, ScreenshotCaptured},
};
use characters::{
	kin::{Assemble, Cut, KinAnimated, KinPreviewPlugin, KinRecipe},
	spawn_fixed_character_assembly, with_clothed_concept_recipe, CharacterHostsPlugin,
	ConceptSpecies, ConceptSpeciesConfig, StandaloneCharacterMaterialRefPlugin,
};
use fisticuffs_user::{FisticuffsUser, FisticuffsUserPlugin};
use maybraid_character_controller::{register_character_controller, PairedSticks};
use maybraid_controllers_core::{ActorTarget, InputRouter, InputSource};
use maybraid_equipment::EquippedItemHandler;
use maybraid_virtual_pad_controller::{
	PadDevices, VirtualPad, VirtualPadController, VirtualPadEvent,
};
use player::{Player, PlayerVisual};
use std::{path::PathBuf, time::Duration};

const N: u32 = 96;
const STEP: Duration = Duration::from_nanos(41_666_667);

#[derive(Resource)]
struct Study {
	source: Entity,
	folder: PathBuf,
	frame: u32,
	saved: u32,
}

fn main() -> AppExit {
	let mut app = App::new();
	app.add_plugins(
		DefaultPlugins
			.set(AssetPlugin {
				file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into(),
				..default()
			})
			.set(WindowPlugin {
				primary_window: Some(Window { resolution: (896, 720).into(), ..default() }),
				..default()
			})
			.set(bevy::render::RenderPlugin {
				synchronous_pipeline_compilation: true,
				..default()
			}),
	)
	.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(STEP))
	.add_plugins((
		StandaloneCharacterMaterialRefPlugin,
		CharacterHostsPlugin,
		KinPreviewPlugin,
		FisticuffsUserPlugin,
	))
	.insert_resource(characters::DrawTerrainPitchProbes(false))
	.insert_resource(ClearColor(Color::srgb(0.095, 0.156, 0.184)));
	register_character_controller(&mut app);
	app.add_systems(Startup, setup).add_systems(PreUpdate, animate).run()
}

fn setup(mut commands: Commands, mut router: ResMut<InputRouter>) {
	let folder = PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
	std::fs::create_dir_all(&folder).expect("create output directory");
	let actor = commands
		.spawn((
			Player,
			Transform::IDENTITY,
			Visibility::Inherited,
			PairedSticks::default(),
			FisticuffsUser::default(),
			EquippedItemHandler::Fisticuffs,
		))
		.id();
	let source = commands.spawn(VirtualPadController::new(PadDevices::default())).id();
	router.assign_actor(InputSource::virtual_pad(source), ActorTarget::new(actor));
	commands.insert_resource(Study { source, folder, frame: 0, saved: 0 });
	let config = ConceptSpeciesConfig::default_for(ConceptSpecies::Braidman);
	let hull = config.locomotion_capsule();
	let height = hull.half_height() + hull.preview_aabb().max.y;
	let pose =
		Transform::from_xyz(0., hull.half_height(), 0.).with_rotation(Quat::from_rotation_y(-0.32));
	let root = with_clothed_concept_recipe!(&config, recipe => spawn_fixed_character_assembly(&mut commands,&recipe,pose));
	commands.entity(root).insert((ChildOf(actor), PlayerVisual));
	let mut recipe = KinRecipe::example(0);
	recipe.shape.upper = Cut::Thorn;
	recipe.shape.lower = Cut::Barley;
	commands.entity(root).insert(Assemble { recipe, hull });
	commands.spawn((
		Camera3d::default(),
		bevy::core_pipeline::tonemapping::Tonemapping::Linear,
		Projection::Orthographic(OrthographicProjection {
			scaling_mode: bevy::camera::ScalingMode::FixedVertical {
				viewport_height: (height * 1.28).max(2.83),
			},
			..OrthographicProjection::default_3d()
		}),
		Transform::from_xyz(0., height * 0.55, 22.),
	));
}

fn animate(
	mut commands: Commands,
	mut frame: ResMut<Study>,
	mut pad: MessageWriter<VirtualPadEvent>,
	ready: Query<(), With<KinAnimated>>,
	mut settle: Local<u32>,
) {
	if ready.is_empty() || frame.frame == N {
		return;
	}
	let t = frame.frame as f32;
	let keys = [
		(0., -38., 38., 1.),
		(13., -38., 38., 1.),
		(24., 56., -51., 1.),
		(34., 56., -51., 1.),
		(43., -91., -51., 1.),
		(53., -91., -51., 0.),
		(62., -64., 84., 1.),
		(72., -32., 155., 1.),
		(85., -38., 38., 1.),
		(96., -38., 38., 1.),
	];
	let [a, b] = keys.windows(2).find(|w| t < w[1].0).unwrap() else { unreachable!() };
	let f = (t - a.0) / (b.0 - a.0);
	let mix = |x: f32, y: f32| x + (y - x) * f * f * (3. - 2. * f);
	let stick = |angle: f32| Vec2::from_angle(std::f32::consts::FRAC_PI_2 - angle.to_radians());
	let mut p = VirtualPad::default();
	p.begin_frame();
	p.add_move(stick(mix(a.1, b.1)));
	p.add_look_throw(stick(mix(a.2, b.2)) * mix(a.3, b.3));
	p.max_triggers(1., 0.);
	p.apply_trigger_digital(0.5);
	p.finish_digital();
	*settle += 1;
	pad.write(VirtualPadEvent {
		source: frame.source,
		sequence: *settle as u64,
		delta: STEP,
		pad: p,
	});
	if *settle < 14 {
		return;
	}
	commands
		.spawn(Screenshot::primary_window())
		.observe(save_to_disk(frame.folder.join(format!("{:03}.png", frame.frame))))
		.observe(
			|_: On<ScreenshotCaptured>,
			 mut reel: ResMut<Study>,
			 mut exit: MessageWriter<AppExit>| {
				reel.saved += 1;
				if reel.saved == N {
					exit.write(AppExit::Success);
				}
			},
		);
	frame.frame += 1;
}
