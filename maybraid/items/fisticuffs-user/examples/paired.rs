//! Deterministic orientation study using the routed controller and Kin renderer.
//! cargo run -p fisticuffs-user --example paired -- /path/to/frames
//! Append --pair tidebreakers, --pair red-court or --pair night-orchard.
//! Use --rack to capture all six new blades at the same scale.
//! Append --steps for the footwork study on a marked practice floor.
use avian3d::prelude::LinearVelocity;
use bevy::{
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot, ScreenshotCaptured},
};
use character_items::{MeleePair, Relic};
use characters::{
	kin::{Assemble, Cut, KinAnimated, KinPreviewPlugin, KinRecipe},
	spawn_fixed_character_assembly, with_clothed_concept_recipe, CharacterHostsPlugin,
	ConceptSpecies, ConceptSpeciesConfig, StandaloneCharacterMaterialRefPlugin,
};
use fisticuffs_user::{FisticuffsUser, FisticuffsUserPlugin};
use maybraid_character_controller::{
	register_character_controller, ActorIntentEvent, CharacterIntent, PairedSticks,
};
use maybraid_controllers_core::{ActorTarget, InputRouter, InputSource};
use maybraid_equipment::EquippedItemHandler;
use maybraid_virtual_pad_controller::{
	PadDevices, VirtualPad, VirtualPadController, VirtualPadEvent,
};
use player::{Player, PlayerVisual};
use std::{path::PathBuf, time::Duration};

const FACING: f32 = -0.55;
const STEP: Duration = Duration::from_nanos(41_666_667);

#[derive(Resource)]
struct Study {
	source: Entity,
	steps: bool,
	count: u32,
	folder: PathBuf,
	frame: u32,
	saved: u32,
}

fn main() -> AppExit {
	if std::env::args().any(|arg| arg == "--profiles") {
		// Output projected triangle lists for the shared HUD mask baker.
		for blade in Relic::ALL {
			let mesh = blade.mesh();
			let vertices = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
			let turn = Quat::from_rotation_z(-1.19);
			let points: Vec<_> = vertices
				.iter()
				.map(|&xyz| {
					let p = turn * Vec3::from(xyz);
					[p.x, -p.y]
				})
				.collect();
			println!("{} {points:?}", blade.label());
		}
		return AppExit::Success;
	}
	let mut app = App::new();
	app.add_plugins(
		DefaultPlugins
			.set(AssetPlugin {
				file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into(),
				..default()
			})
			.set(WindowPlugin {
				primary_window: Some(Window { resolution: (980, 840).into(), ..default() }),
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
	if std::env::args().any(|arg| arg == "--rack") {
		return app.add_systems(Startup, rack).add_systems(Update, capture_rack).run();
	}
	register_character_controller(&mut app);
	if std::env::args().any(|arg| arg == "--steps") {
		app.add_observer(move_on_floor).add_systems(
			Update,
			(advance, player::drive_player_locomotion)
				.chain()
				.after(maybraid_character_controller::CharacterControlSystems),
		);
	}
	app.add_systems(Startup, setup).add_systems(PreUpdate, animate).run()
}

fn rack(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut paints: ResMut<Assets<StandardMaterial>>,
) {
	let paint = paints.add(StandardMaterial { unlit: true, cull_mode: None, ..default() });
	for (i, pair) in MeleePair::ALL.into_iter().enumerate() {
		for (relic, side) in pair.blades().into_iter().zip([-1., 1.]) {
			commands.spawn((
				Mesh3d(meshes.add(relic.mesh())),
				MeshMaterial3d(paint.clone()),
				Transform::from_xyz((i as f32 - 1.) * 1.08 + side * 0.236, 0., 0.),
			));
		}
	}
	commands.spawn((
		Camera3d::default(),
		bevy::core_pipeline::tonemapping::Tonemapping::Linear,
		Projection::Orthographic(OrthographicProjection {
			scaling_mode: bevy::camera::ScalingMode::FixedHorizontal { viewport_width: 3.22 },
			..OrthographicProjection::default_3d()
		}),
		Transform::from_xyz(0., 0.44, 5.),
	));
}

fn capture_rack(mut frame: Local<u8>, mut commands: Commands) {
	*frame += 1;
	if *frame == 10 {
		let folder = PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
		std::fs::create_dir_all(&folder).unwrap();
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(folder.join("rack.png")))
			.observe(|_: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
				exit.write(AppExit::Success);
			});
	}
}

// This flat stage takes the controller's resolved move intents, without
// a physics world. Use the player locomotion driver to pick the base clip.
fn move_on_floor(event: On<ActorIntentEvent>, mut actors: Query<&mut player::MoveWish>) {
	if let CharacterIntent::Move(wish) = *event.input.payload() {
		if let Ok(mut m) = actors.get_mut(event.entity) {
			m.0 = Quat::from_rotation_y(FACING) * Vec3::new(-wish.x, 0., wish.y);
		}
	}
}

fn advance(
	mut actors: Query<(&mut Transform, &mut LinearVelocity, &mut player::MoveWish), With<Player>>,
	mut camera: Query<&mut Transform, (With<Camera3d>, Without<Player>)>,
) {
	for (mut actor, mut velocity, mut wish) in &mut actors {
		velocity.0 = velocity.0.move_towards(6. * wish.0, 40. * STEP.as_secs_f32());
		actor.translation += velocity.0 * STEP.as_secs_f32();
		wish.0 = Vec3::ZERO;
		for mut tf in &mut camera {
			tf.translation.x = actor.translation.x * 0.96;
			tf.translation.z = 22. + actor.translation.z;
		}
	}
}

fn setup(
	mut commands: Commands,
	mut router: ResMut<InputRouter>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<StandardMaterial>>,
) {
	let folder = PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
	std::fs::create_dir_all(&folder).expect("create output directory");
	let handler = if let Some(i) = std::env::args().position(|arg| arg == "--pair") {
		let label = std::env::args().nth(i + 1).expect("pair name");
		let pair = MeleePair::ALL.into_iter().find(|p| p.label() == label).expect("unknown pair");
		EquippedItemHandler::Melee(pair.blades().map(Some))
	} else if let Some(i) = std::env::args().position(|arg| arg == "--hands") {
		let blades = std::array::from_fn(|j| {
			let name = std::env::args().nth(i + 1 + j).expect("left and right blade, or -");
			(name != "-")
				.then(|| Relic::ALL.into_iter().find(|b| b.label() == name).expect("unknown blade"))
		});
		EquippedItemHandler::Melee(blades)
	} else {
		EquippedItemHandler::Melee(Relic::ORIGINAL.map(Some))
	};
	let actor = commands
		.spawn((
			Player,
			Transform::IDENTITY,
			Visibility::Inherited,
			PairedSticks::default(),
			FisticuffsUser::default(),
			handler,
		))
		.id();
	let source = commands.spawn(VirtualPadController::new(PadDevices::default())).id();
	router.assign_actor(InputSource::virtual_pad(source), ActorTarget::new(actor));
	let steps = std::env::args().any(|arg| arg == "--steps");
	if steps {
		commands.entity(actor).insert((
			player::CharacterController,
			player::Grounded,
			player::MoveWish::default(),
			LinearVelocity::default(),
		));
		commands.spawn((
			ChildOf(actor),
			Mesh3d(meshes.add(Ellipse::new(0.51, 0.28))),
			MeshMaterial3d(materials.add(StandardMaterial {
				base_color: Color::srgb_u8(24, 41, 47),
				unlit: true,
				..default()
			})),
			Transform::from_xyz(0., 0.004, 0.).with_rotation(
				Quat::from_rotation_y(FACING) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
			),
		));
		let tile = meshes.add(Cuboid::new(0.492, 0.03, 0.492));
		let paint = [0x253d45u32, 0x2c474c].map(|rgb| {
			materials.add(StandardMaterial {
				base_color: Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8),
				unlit: true,
				..default()
			})
		});
		for x in -13i32..=5 {
			for z in -5i32..=9 {
				commands.spawn((
					Mesh3d(tile.clone()),
					MeshMaterial3d(paint[(x + z).rem_euclid(2) as usize].clone()),
					Transform::from_xyz(x as f32 * 0.5, -0.015, z as f32 * 0.5),
				));
			}
		}
	}
	commands.insert_resource(Study {
		source,
		folder,
		steps,
		count: if steps { 168 } else { 96 },
		frame: 0,
		saved: 0,
	});
	let config = ConceptSpeciesConfig::default_for(ConceptSpecies::Braidman);
	let hull = config.locomotion_capsule();
	let height = hull.half_height() + hull.preview_aabb().max.y;
	let pose = Transform::from_xyz(0., hull.half_height(), 0.)
		.with_rotation(Quat::from_rotation_y(if steps { FACING } else { -0.32 }));
	let root = with_clothed_concept_recipe!(&config, recipe => spawn_fixed_character_assembly(&mut commands,&recipe,pose));
	commands.entity(root).insert((ChildOf(actor), PlayerVisual));
	let mut recipe = KinRecipe::example(0);
	recipe.shape.upper = Cut::Thorn;
	recipe.shape.lower = Cut::Barley;
	if steps {
		recipe.shape.upper = Cut::Kestrel;
		recipe.shape.lower = Cut::Kestrel;
	}
	commands.entity(root).insert(Assemble { recipe, hull });
	commands.spawn((
		Camera3d::default(),
		bevy::core_pipeline::tonemapping::Tonemapping::Linear,
		Projection::Orthographic(OrthographicProjection {
			scaling_mode: bevy::camera::ScalingMode::FixedVertical {
				viewport_height: (height * 1.50).max(3.30),
			},
			..OrthographicProjection::default_3d()
		}),
		if steps {
			Transform::from_xyz(0., height * 0.54 + 22. * 0.16, 22.)
				.looking_at(Vec3::Y * (height * 0.54), Vec3::Y)
		} else {
			Transform::from_xyz(0., height * 0.55, 22.)
		},
	));
}

fn animate(
	mut commands: Commands,
	mut frame: ResMut<Study>,
	mut pad: MessageWriter<VirtualPadEvent>,
	ready: Query<(), With<KinAnimated>>,
	mut settle: Local<u32>,
) {
	if ready.is_empty() || frame.frame == frame.count {
		return;
	}
	let t = frame.frame as f32;
	let keys = &[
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
	let steps = &[
		(0., -42., 40., 1.),
		(17., -42., 40., 1.),
		(28., -105., 40., 0.0),
		(35., -105., 40., 0.0),
		(44., -20., 120., 1.),
		(53., 80., 100., 1.),
		(70., 80., 100., 1.),
		(78., -42., 40., 1.),
		(91., -42., 40., 1.),
		(99., -11., 12., 1.),
		(114., -11., 12., 1.),
		(123., -62., -50., 0.0),
		(130., -62., -50., 0.0),
		(141., -20., 150., 1.),
		(151., -42., 40., 1.),
		(168., -42., 40., 1.),
	];
	let keys = if frame.steps { &steps[..] } else { &keys[..] };
	let [a, b] = keys.windows(2).find(|w| t < w[1].0).unwrap() else { unreachable!() };
	let f = (t - a.0) / (b.0 - a.0);
	let mix = |x: f32, y: f32| x + (y - x) * f * f * (3. - 2. * f);
	let stick = |angle: f32| Vec2::from_angle(std::f32::consts::FRAC_PI_2 - angle.to_radians());
	let mut p = VirtualPad::default();
	p.begin_frame();
	if !frame.steps || (5.0..155.).contains(&t) {
		p.add_move(stick(mix(a.1, b.1)));
		p.add_look_throw(stick(mix(a.2, b.2)) * mix(a.3, b.3));
		p.max_triggers(1., 0.);
	}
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
				if reel.saved == reel.count {
					exit.write(AppExit::Success);
				}
			},
		);
	frame.frame += 1;
}
