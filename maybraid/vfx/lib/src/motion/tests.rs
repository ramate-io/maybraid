use crate::membership::VfxMemberOf;
use crate::motion::{apply_layer_motion, VfxLayerMotion};
use crate::spawn::{VfxLayerLife, VfxPendingLayers};
use crate::{
	EffectDefinition, EffectLayer, EffectLayerGroup, LayerMotion, LayerVariation, MeshPart,
	ScalarCurve, VfxInstance, VfxSpawn,
};
use bevy::prelude::*;

#[test]
fn scalar_phases_hold_endpoints_and_handle_invalid_windows() {
	let curve = ScalarCurve::smooth(0.2, 0.8).during(0.25, 0.75);
	assert_eq!(curve.sample(0.0), 0.2);
	assert!((curve.sample(0.5) - 0.5).abs() < 1e-6);
	assert_eq!(curve.sample(1.0), 0.8);
	let step = ScalarCurve::linear(0.0, 1.0).during(0.5, 0.5);
	assert_eq!(step.sample(0.49), 0.0);
	assert_eq!(step.sample(0.5), 1.0);
	let invalid =
		ScalarCurve { from: f32::NAN, to: f32::INFINITY, start: f32::NAN, end: -1.0, ..curve };
	assert!(invalid.sample(f32::NAN).is_finite());
}

fn two_representations() -> EffectLayerGroup {
	EffectLayerGroup::new([
		EffectLayer::mesh(MeshPart::new("fixture.glb#Mesh0/Primitive0", 1.0)),
		EffectLayer::volume_flipbook_path("fixture.volume_flipbook.json"),
	])
}

#[test]
fn radial_motion_and_group_root_scaling_apply_once_for_both_parts() {
	let group = two_representations()
		.with_motion(LayerMotion { displacement: Vec3::X * 2.0, ..default() })
		.radial(1.0)
		.scaled(2.0)
		.translated(Vec3::Z);
	let root =
		GlobalTransform::from(Transform::from_xyz(4.0, 1.0, 3.0).with_scale(Vec3::splat(3.0)));
	for (index, layer) in group.into_iter().enumerate() {
		let authored =
			Transform { scale: Vec3::new(0.2, 0.1, 0.3) * layer.scale, ..layer.transform };
		let posed = layer.motion.unwrap_or_default().transform(authored, 1.0);
		let world = root.mul_transform(posed);
		let expected_x = if index == 0 { 22.0 } else { -14.0 };
		assert!((world.translation() - Vec3::new(expected_x, 1.0, 6.0)).length() < 1e-5);
		assert!((world.affine().matrix3.x_axis.length() - 1.2).abs() < 1e-5);
	}
}

#[test]
fn repetition_is_bounded_and_stagger_preserves_existing_delay() {
	let group = two_representations().delayed(0.5).repeated(2).staggered(0.25);
	let delays: Vec<_> = group.into_iter().map(|layer| layer.delay).collect();
	assert_eq!(delays, vec![0.5, 0.75, 1.0, 1.25]);
	assert_eq!(two_representations().repeated(0).into_iter().count(), 0);
	assert_eq!(
		two_representations().repeated(u32::MAX).into_iter().count(),
		EffectLayerGroup::MAX_REPEATED_LAYERS
	);
	assert_eq!(EffectLayerGroup::default().radial(1.0).into_iter().count(), 0);
}

#[test]
fn instance_seed_is_sampled_before_delayed_scheduling_without_mutating_recipe(
) -> Result<(), Box<dyn std::error::Error>> {
	let definition = EffectDefinition::new(
		"seeded",
		two_representations().delayed(1.0).varied(LayerVariation {
			translation: Vec3::splat(0.1),
			yaw: 0.2,
			scale: 0.2,
			delay: 0.25,
		}),
	);
	let mut world = World::new();
	let a = crate::spawn_vfx(
		&mut world.commands(),
		&definition,
		VfxSpawn { seed: Some(13), ..default() },
	);
	let b = crate::spawn_vfx(
		&mut world.commands(),
		&definition,
		VfxSpawn { seed: Some(13), ..default() },
	);
	let c = crate::spawn_vfx(
		&mut world.commands(),
		&definition,
		VfxSpawn { seed: Some(14), ..default() },
	);
	world.flush();
	let a = &world.get::<VfxPendingLayers>(a).ok_or("pending a")?.layers;
	let b = &world.get::<VfxPendingLayers>(b).ok_or("pending b")?.layers;
	let c = &world.get::<VfxPendingLayers>(c).ok_or("pending c")?.layers;
	assert_eq!(a[0].1.transform, b[0].1.transform);
	assert_eq!(a[0].1.delay, b[0].1.delay);
	assert_ne!(a[0].1.transform, c[0].1.transform);
	assert_ne!(a[0].1.transform, a[1].1.transform);
	assert!((0.75..=1.25).contains(&a[0].1.delay));
	assert_eq!(definition.layers[0].transform, Transform::IDENTITY);
	assert_eq!(definition.layers[0].delay, 1.0);
	Ok(())
}

#[test]
fn motion_uses_actual_ready_clock_and_never_accumulates_or_resurrects(
) -> Result<(), Box<dyn std::error::Error>> {
	let mut app = App::new();
	app.add_plugins(MinimalPlugins).add_systems(Update, apply_layer_motion);
	let root = app
		.world_mut()
		.spawn(VfxInstance {
			name: "shared".into(),
			age: 50.0,
			duration: 1.0,
			playback: 1.0,
			seed: 13,
			armed: true,
		})
		.id();
	let mut hosts = Vec::new();
	for layer in
		two_representations().with_motion(LayerMotion { displacement: Vec3::X * 4.0, ..default() })
	{
		hosts.push(
			app.world_mut()
				.spawn((
					ChildOf(root),
					VfxMemberOf(root),
					Transform::IDENTITY,
					VfxLayerMotion {
						authored: Transform::IDENTITY,
						motion: layer.motion.unwrap_or_default(),
						aggregate_duration: None,
					},
					VfxLayerLife {
						age: 0.0,
						duration: 0.0,
						playback: 1.0,
						waiting_for_emitter: true,
					},
				))
				.id(),
		);
	}
	app.update();
	for host in &hosts {
		assert_eq!(
			app.world().get::<Transform>(*host).ok_or("waiting transform")?.translation,
			Vec3::ZERO
		);
		let mut life = app.world_mut().get_mut::<VfxLayerLife>(*host).ok_or("life")?;
		life.duration = 2.0;
		life.waiting_for_emitter = false;
	}
	app.update();
	for host in &hosts {
		assert_eq!(
			app.world().get::<Transform>(*host).ok_or("ready transform")?.translation,
			Vec3::ZERO
		);
		app.world_mut().get_mut::<VfxLayerLife>(*host).ok_or("life")?.age = 1.0;
	}
	app.update();
	for host in &hosts {
		assert_eq!(
			app.world().get::<Transform>(*host).ok_or("stepped transform")?.translation,
			Vec3::X * 2.0
		);
	}
	app.update(); // Paused clock: evaluating again must not accumulate displacement.
	for host in &hosts {
		assert_eq!(
			app.world().get::<Transform>(*host).ok_or("paused transform")?.translation,
			Vec3::X * 2.0
		);
		app.world_mut().get_mut::<VfxLayerLife>(*host).ok_or("life")?.age = 0.0;
	}
	app.update();
	for host in &hosts {
		assert_eq!(
			app.world().get::<Transform>(*host).ok_or("reset transform")?.translation,
			Vec3::ZERO
		);
	}
	app.world_mut().entity_mut(root).despawn();
	app.update();
	assert_eq!(app.world_mut().query::<&VfxLayerMotion>().iter(app.world()).count(), 0);
	Ok(())
}

#[test]
fn opted_in_legacy_cluster_keeps_normalization_when_short_body_is_removed(
) -> Result<(), Box<dyn std::error::Error>> {
	let mut app = App::new();
	app.add_plugins(MinimalPlugins).add_systems(Update, apply_layer_motion);
	let root = app
		.world_mut()
		.spawn(VfxInstance {
			name: "legacy".into(),
			age: 1.0,
			duration: 2.0,
			playback: 1.0,
			seed: 13,
			armed: true,
		})
		.id();
	let host = app
		.world_mut()
		.spawn((
			ChildOf(root),
			VfxMemberOf(root),
			Transform::IDENTITY,
			VfxLayerMotion {
				authored: Transform::IDENTITY,
				motion: LayerMotion { displacement: Vec3::X * 4.0, ..default() },
				aggregate_duration: None,
			},
		))
		.id();
	let short = app
		.world_mut()
		.spawn((
			ChildOf(host),
			VfxLayerLife { age: 0.5, duration: 0.5, playback: 1.0, waiting_for_emitter: false },
		))
		.id();
	let long = app
		.world_mut()
		.spawn((
			ChildOf(host),
			VfxLayerLife { age: 1.0, duration: 2.0, playback: 1.0, waiting_for_emitter: false },
		))
		.id();
	app.update();
	assert_eq!(app.world().get::<Transform>(host).ok_or("host")?.translation, Vec3::X * 2.0);
	app.world_mut().entity_mut(short).despawn();
	app.update();
	assert_eq!(app.world().get::<Transform>(host).ok_or("host")?.translation, Vec3::X * 2.0);
	app.world_mut().get_mut::<VfxLayerLife>(long).ok_or("long clock")?.age = 1.5;
	app.update();
	assert_eq!(app.world().get::<Transform>(host).ok_or("host")?.translation, Vec3::X * 3.0);
	Ok(())
}

#[test]
fn analytic_motion_keeps_layer_placement_and_group_scale() -> Result<(), String> {
	use crate::{motion::PoseCurve, EffectLayerGroup};
	let effect =
		EffectLayerGroup::new([EffectLayer::mesh(MeshPart::new("body.glb#Mesh0/Primitive0", 1.))
			.with_motion(LayerMotion {
				pose: Some(PoseCurve::new(|t| {
					Transform::from_xyz(t, 0., 0.).with_scale(Vec3::splat(1. + t))
				})),
				..default()
			})])
		.scaled(2.)
		.rotated(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
	let layer = effect.into_iter().next().ok_or("layer")?;
	let motion = layer.motion.ok_or("motion")?;
	let authored = layer.transform.with_scale(layer.transform.scale * layer.scale);
	let pose = motion.transform(authored, 0.5);
	assert!((pose.translation - Vec3::NEG_Z).length() < 1e-5);
	assert!((pose.scale - Vec3::splat(3.)).length() < 1e-5);
	assert_eq!(motion.transform(authored, 0.).translation, Vec3::ZERO);
	Ok(())
}
