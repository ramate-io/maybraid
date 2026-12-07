use std::time::Duration;

use bevy::math::Rot2;
use bevy::prelude::*;
use maybraid_audio::{
	Audio, AudioBus, AudioClip, AudioPlugin, Mixer, SpatialListener, SpatialOneShot,
};
use menu_components::{TEXT_PURPLE, TEXT_YELLOW};

use super::{SpinRevealScreen, SpinRevealSystems};

const JINGLE: &str = "sound-effects/weapons/charges/throw_jingle_001.wav";
const SPARK_COUNT: usize = 14;
const SPARK_LIFETIME: f32 = 1.1;

#[derive(Message)]
pub(super) struct StarterKitRevealed(pub Entity);

#[derive(Resource)]
struct StarterKitJingle(Handle<AudioClip>);

#[derive(Component)]
struct RevealSpark {
	started: Duration,
	velocity: Vec2,
	color: Color,
}

pub(super) fn configure(app: &mut App) {
	if !app.is_plugin_added::<AudioPlugin>() {
		app.add_plugins(AudioPlugin);
	}
	app.add_message::<StarterKitRevealed>()
		.add_systems(Startup, load_jingle)
		.add_systems(Update, (celebrate_reveal, animate_sparks).after(SpinRevealSystems::Apply));
}

fn load_jingle(mut commands: Commands, assets: Res<AssetServer>) {
	commands.insert_resource(StarterKitJingle(assets.load(JINGLE)));
}

fn celebrate_reveal(
	mut commands: Commands,
	mut reveals: MessageReader<StarterKitRevealed>,
	time: Res<Time>,
	screens: Query<(), With<SpinRevealScreen>>,
	jingle: Option<Res<StarterKitJingle>>,
	clips: Option<Res<Assets<AudioClip>>>,
	audio: Option<Res<Audio>>,
	mixer: Option<ResMut<Mixer>>,
	listeners: Query<&GlobalTransform, With<SpatialListener>>,
) {
	let Some(StarterKitRevealed(screen)) = reveals.read().last() else {
		return;
	};
	if !screens.contains(*screen) {
		return;
	}
	let screen = *screen;
	for index in 0..SPARK_COUNT {
		let angle = index as f32 * (std::f32::consts::TAU / SPARK_COUNT as f32);
		let direction = Vec2::from_angle(angle);
		let start = direction * 12.0;
		let velocity = direction * (105.0 + 24.0 * (index % 3) as f32) - Vec2::Y * 28.0;
		let size = if index % 3 == 0 { 8.0 } else { 4.0 };
		let color = if index % 3 == 1 { TEXT_PURPLE } else { TEXT_YELLOW };
		commands.spawn((
			Name::new("starter-kit-spark"),
			ChildOf(screen),
			RevealSpark { started: time.elapsed(), velocity, color },
			Node {
				position_type: PositionType::Absolute,
				left: Val::Percent(50.0),
				top: Val::Percent(42.0),
				width: Val::Px(size),
				height: Val::Px(size),
				..default()
			},
			BackgroundColor(color),
			UiTransform {
				translation: Val2::px(start.x, start.y),
				rotation: Rot2::radians(angle),
				..default()
			},
			ZIndex(1),
			Pickable::IGNORE,
		));
	}

	let (Some(jingle), Some(clips), Some(audio), Some(mut mixer)) = (jingle, clips, audio, mixer)
	else {
		return;
	};
	let Some(clip) = clips.get(&jingle.0) else {
		return;
	};
	let listener = listeners.iter().next().unwrap_or(&GlobalTransform::IDENTITY);
	audio.play_attached(
		&mut commands,
		screen,
		clip,
		SpatialOneShot::at(listener.translation())
			.gain(0.55)
			.bus(AudioBus::Ui)
			.duck(false)
			.playback_rate(1.35),
		&mut mixer,
		listener,
		"starter-kit-jingle",
	);
}

fn animate_sparks(
	mut commands: Commands,
	time: Res<Time>,
	mut sparks: Query<(Entity, &RevealSpark, &mut UiTransform, &mut BackgroundColor)>,
) {
	for (entity, spark, mut transform, mut color) in &mut sparks {
		let secs = time.elapsed().saturating_sub(spark.started).as_secs_f32();
		if secs >= SPARK_LIFETIME {
			commands.entity(entity).try_despawn();
			continue;
		}
		let remaining = 1.0 - secs / SPARK_LIFETIME;
		let offset = spark.velocity * (secs + 0.08) + Vec2::Y * (90.0 * secs * secs);
		transform.translation = Val2::px(offset.x, offset.y);
		transform.scale = Vec2::splat(0.45 + 0.55 * remaining);
		color.0 = spark.color.with_alpha(remaining);
	}
}

#[cfg(test)]
mod tests {
	use bevy::ecs::system::RunSystemOnce;

	use super::*;

	fn spark_count(world: &mut World) -> usize {
		world.query_filtered::<Entity, With<RevealSpark>>().iter(world).count()
	}

	#[test]
	fn reveal_burst_is_screen_owned_and_expires() -> anyhow::Result<()> {
		let mut world = World::new();
		world.init_resource::<Messages<StarterKitRevealed>>();
		world.init_resource::<Time>();
		let screen = world.spawn(SpinRevealScreen).id();
		world.write_message(StarterKitRevealed(screen));
		world.write_message(StarterKitRevealed(screen));
		world
			.run_system_once(celebrate_reveal)
			.map_err(|error| anyhow::anyhow!("{error}"))?;
		assert_eq!(spark_count(&mut world), SPARK_COUNT);
		assert!(world.despawn(screen));
		assert_eq!(spark_count(&mut world), 0);

		let screen = world.spawn(SpinRevealScreen).id();
		world.write_message(StarterKitRevealed(screen));
		world
			.run_system_once(celebrate_reveal)
			.map_err(|error| anyhow::anyhow!("{error}"))?;
		assert_eq!(spark_count(&mut world), SPARK_COUNT);
		world.resource_mut::<Time>().advance_by(Duration::from_secs(2));
		world
			.run_system_once(animate_sparks)
			.map_err(|error| anyhow::anyhow!("{error}"))?;
		assert_eq!(spark_count(&mut world), 0);
		Ok(())
	}
}
