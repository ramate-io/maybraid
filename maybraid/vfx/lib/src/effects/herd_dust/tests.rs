use crate::{
	effects::herd_dust::{
		BodyExtent, EmitterInput, Ground, Heightfield, HerdDust, HerdDustPlugin, HerdInput,
		HerdSettings, Mode, Style,
	},
	effects::runtime_dust::MotionPreset,
	lifecycle::{gate_vfx_instances, tick_vfx_instances},
	spawn::VfxLayerLife,
	VfxInstance, VfxSpawn,
};
use bevy::{
	math::{DVec2, DVec3},
	prelude::*,
};
use std::{sync::Arc, time::Duration};

fn fixture(style: Style) -> Result<(App, Entity), String> {
	fixture_for(
		HerdSettings { mode: Mode::Trail, style, spacing: 0.15, coverage: 1. },
		MotionPreset::A,
	)
}

fn fixture_for(settings: HerdSettings, preset: MotionPreset) -> Result<(App, Entity), String> {
	let mut app = App::new();
	app.init_resource::<Time>()
		.add_plugins(HerdDustPlugin)
		.add_systems(Update, tick_vfx_instances)
		.add_systems(PostUpdate, gate_vfx_instances);
	let herd = HerdDust::spawn(
		&mut app.world_mut().commands(),
		settings.with_preset(preset),
		VfxSpawn { seed: Some(13), ..default() },
	);
	app.world_mut().flush();
	let terrain = Heightfield::new(DVec2::splat(-10.), 20., [2, 2], 1, vec![0.; 4], vec![true; 4])?;
	let input = HerdInput {
		actors: vec![(
			EmitterInput {
				id: 1,
				position: DVec3::ZERO,
				velocity: DVec3::X * 4.,
				ground: Ground::default(),
				discontinuous: false,
			},
			BodyExtent { height: 1., footprint: 0.2 },
		)],
		terrain: Some(Arc::new(terrain)),
		emitting: true,
		..default()
	};
	app.world_mut().entity_mut(herd).insert(input);
	app.update();
	Ok((app, herd))
}

fn advance(app: &mut App, herd: Entity, x: f64, dt: f64) -> Result<(), String> {
	app.world_mut().get_mut::<HerdInput>(herd).ok_or("herd input")?.actors[0]
		.0
		.position
		.x = x;
	app.world_mut().resource_mut::<Time>().advance_by(Duration::from_secs_f64(dt));
	app.update();
	Ok(())
}

#[test]
fn combined_field_gates_emission_and_is_owned_by_the_controller() -> Result<(), String> {
	let (mut app, herd) = fixture(Style::Combined)?;
	let field = app.world().get::<Children>(herd).ok_or("density child")?[0];
	for frame in 1..=5 {
		advance(&mut app, herd, f64::from(frame) * 0.2, 0.05)?;
	}
	assert_eq!(app.world().get::<VfxInstance>(herd).ok_or("host clock")?.age, 0.);
	let controller = app.world().get::<HerdDust>(herd).ok_or("controller")?;
	assert!(controller.emitters.is_empty() && controller.puffs.is_empty());

	// Model the shared LiveDensityPart releasing its real readiness flag.
	app.world_mut()
		.get_mut::<VfxLayerLife>(field)
		.ok_or("field clock")?
		.waiting_for_emitter = false;
	app.update();
	advance(&mut app, herd, 1.2, 0.05)?;
	assert!(app.world().get::<HerdDust>(herd).ok_or("controller")?.puffs.is_empty());
	advance(&mut app, herd, 1.4, 0.05)?;
	let controller = app.world().get::<HerdDust>(herd).ok_or("controller")?;
	assert!(!controller.puffs.is_empty());
	assert!(controller.density.read().map_err(|error| error.to_string())?.len() >= 2);
	app.world_mut().despawn(herd);
	assert!(app.world().get_entity(field).is_err());
	Ok(())
}

#[test]
fn cartoon_pause_drain_and_cancel_preserve_world_space_ownership() -> Result<(), String> {
	let (mut app, herd) = fixture(Style::Cartoon)?;
	advance(&mut app, herd, 0.2, 0.05)?;
	advance(&mut app, herd, 0.4, 0.05)?;
	let controller = app.world().get::<HerdDust>(herd).ok_or("controller")?;
	let puff = controller.puffs.first().and_then(|puff| puff.visual).ok_or("mesh root")?;
	let pose = *app.world().get::<Transform>(puff).ok_or("mesh pose")?;
	assert!(app.world().get::<ChildOf>(puff).is_none());

	// Pause, then move the actor snapshot and controller. The puff keeps its world pose.
	app.world_mut().entity_mut(herd).insert(Transform::from_xyz(20., 4., 10.));
	advance(&mut app, herd, 9., 0.)?;
	assert_eq!(*app.world().get::<Transform>(puff).ok_or("paused mesh pose")?, pose);
	app.world_mut().get_mut::<HerdInput>(herd).ok_or("input")?.emitting = false;
	advance(&mut app, herd, 9., 0.05)?;
	assert!(app.world().get_entity(puff).is_ok());
	app.world_mut().get_mut::<HerdInput>(herd).ok_or("input")?.finished = true;
	advance(&mut app, herd, 9., 1.25)?;
	assert!(app.world().get_entity(herd).is_err());
	assert!(app.world().get_entity(puff).is_err());

	let (mut app, herd) = fixture(Style::Cartoon)?;
	advance(&mut app, herd, 0.2, 0.05)?;
	advance(&mut app, herd, 0.4, 0.05)?;
	let controller = app.world().get::<HerdDust>(herd).ok_or("controller")?;
	let puff = controller.puffs.first().and_then(|puff| puff.visual).ok_or("mesh root")?;
	app.world_mut().despawn(herd);
	assert!(app.world().get_entity(puff).is_err());
	Ok(())
}

#[test]
fn alternate_herd_presets_leave_room_under_the_puff_cap() -> Result<(), String> {
	for mode in [Mode::Trail, Mode::Cloud] {
		for preset in [MotionPreset::B, MotionPreset::C] {
			let settings =
				HerdSettings { mode, style: Style::Cartoon, spacing: 0.58, coverage: 1. };
			let (mut app, herd) = fixture_for(settings, preset)?;
			let mut low = usize::MAX;
			let mut high = 0;
			for frame in 1..=160 {
				let t = f64::from(frame) * 0.05;
				let mut input = app.world_mut().get_mut::<HerdInput>(herd).ok_or("herd input")?;
				input.actors = (0..20)
					.map(|id| {
						let speed = 1.35 + f64::from(id % 3) * 0.09;
						(
							EmitterInput {
								id,
								position: DVec3::new(
									-6. + speed * t + f64::from(id % 5) * 0.5,
									0.,
									f64::from(id / 5) * 0.65,
								),
								velocity: DVec3::X * speed,
								ground: Ground::default(),
								discontinuous: false,
							},
							BodyExtent { height: 0.72 + f64::from(id % 5) * 0.18, footprint: 0.18 },
						)
					})
					.collect();
				let first_x = input.actors[0].0.position.x;
				advance(&mut app, herd, first_x, 0.05)?;
				if t >= 2.5 {
					let count = app.world().get::<HerdDust>(herd).ok_or("controller")?.puffs.len();
					low = low.min(count);
					high = high.max(count);
				}
			}
			let minimum = if mode == Mode::Trail && preset == MotionPreset::B { 5 } else { 8 };
			assert!(
				low >= minimum && high < 32,
				"{mode:?}/{preset:?} steady live range {low}–{high}",
			);
		}
	}
	Ok(())
}
