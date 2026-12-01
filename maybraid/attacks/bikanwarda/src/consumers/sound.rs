//! Spatial cues driven by attack edges, with playback owned by the live cast.

use attacks::{
	AttackInstance, AttackPresentationEvent, AttackPresentationKind, AttackStage, PresentationPhase,
};
use bevy::{audio::SpatialListener, prelude::*};
use maybraid_audio::{Audio, AudioBus, AudioClip, Mixer, SpatialOneShot};

use crate::{
	canonical_attack_id, BikanwardaPresentationSystems, BRAY, GOD_BEAM, PARADE, PARADE_BLAST,
};

#[derive(Resource)]
struct AttackClips {
	bray: Handle<AudioClip>,
	charge: Handle<AudioClip>,
	beam: Handle<AudioClip>,
	parade: Handle<AudioClip>,
	blast: Handle<AudioClip>,
}

#[derive(Clone, Copy)]
enum AttackSound {
	Bray,
	BeamCharge,
	Beam,
	Parade,
	Blast,
}

impl AttackSound {
	fn from_event(event: &AttackPresentationEvent) -> Option<(Self, Vec3)> {
		match (&event.kind, canonical_attack_id(event.definition)) {
			(AttackPresentationKind::Stage { to: AttackStage::Windup, snapshot, .. }, GOD_BEAM) => {
				Some((Self::BeamCharge, snapshot.origin))
			}
			(AttackPresentationKind::Stage { to: AttackStage::Windup, snapshot, .. }, PARADE) => {
				Some((Self::Parade, snapshot.origin))
			}
			(
				AttackPresentationKind::Hazard { phase: PresentationPhase::Spawned, pose, .. },
				GOD_BEAM,
			) => Some((Self::Beam, pose.origin)),
			(
				AttackPresentationKind::Hazard { phase: PresentationPhase::Spawned, pose, .. },
				PARADE_BLAST,
			) => Some((Self::Blast, pose.origin)),
			(
				AttackPresentationKind::Hazard {
					phase: PresentationPhase::Spawned,
					wave: Some(wave),
					..
				},
				BRAY,
			) if wave.wave_index == 0 => Some((Self::Bray, wave.origin)),
			_ => None,
		}
	}

	fn playback(
		self,
		clips: &AttackClips,
		position: Vec3,
	) -> (&Handle<AudioClip>, SpatialOneShot, &'static str) {
		let (clip, radius, gain, rate, bus, name) = match self {
			Self::Bray => (&clips.bray, 27.0, 1.2, 0.78, AudioBus::Voices, "bikanwarda-bray"),
			Self::BeamCharge => {
				(&clips.charge, 18.0, 0.8, 0.70, AudioBus::Weapons, "bikanwarda-beam-charge")
			}
			Self::Beam => {
				(&clips.beam, 24.0, 1.0, 0.69, AudioBus::Impacts, "bikanwarda-beam-strike")
			}
			Self::Parade => {
				(&clips.parade, 20.0, 0.75, 1.1, AudioBus::Weapons, "bikanwarda-parade-warning")
			}
			Self::Blast => {
				(&clips.blast, 19.0, 0.86, 0.74, AudioBus::Impacts, "bikanwarda-parade-blast")
			}
		};
		(
			clip,
			SpatialOneShot::at(position)
				.radius(radius)
				.gain(gain)
				.playback_rate(rate)
				.bus(bus),
			name,
		)
	}
}

pub fn plugin(app: &mut App) {
	app.add_systems(Startup, load_clips)
		.add_systems(Update, play_attack_sounds.in_set(BikanwardaPresentationSystems::Consume));
}

fn load_clips(
	mut commands: Commands,
	server: Option<Res<AssetServer>>,
	audio_clips: Option<Res<Assets<AudioClip>>>,
) {
	let (Some(server), Some(_)) = (server, audio_clips) else {
		return;
	};
	commands.insert_resource(AttackClips {
		bray: server.load("sound-effects/character/ambient/herd_wail_001.wav"),
		charge: server.load("sound-effects/weapons/firearms/fizz__lazer_001.wav"),
		beam: server.load("sound-effects/environment/explosions/rumble_001.wav"),
		parade: server.load("sound-effects/environment/explosions/spread_001.wav"),
		blast: server.load("sound-effects/environment/explosions/impact_001.wav"),
	});
}

#[allow(clippy::too_many_arguments)]
fn play_attack_sounds(
	mut events: MessageReader<AttackPresentationEvent>,
	audio: Option<Res<Audio>>,
	clips: Option<Res<Assets<AudioClip>>>,
	handles: Option<Res<AttackClips>>,
	mut mixer: Option<ResMut<Mixer>>,
	listeners: Query<&GlobalTransform, With<SpatialListener>>,
	instances: Query<(Entity, &AttackInstance)>,
	mut commands: Commands,
) {
	let (Some(audio), Some(clips), Some(handles), Some(mixer), Ok(listener)) =
		(audio, clips, handles, mixer.as_deref_mut(), listeners.single())
	else {
		events.clear();
		return;
	};
	for event in events.read() {
		let Some((sound, position)) = AttackSound::from_event(event) else {
			continue;
		};
		let (handle, spec, name) = sound.playback(&handles, position);
		let Some(clip) = clips.get(handle) else {
			continue;
		};
		// Blast clips outlive their short damage pulses, but share the parent Parade's lifetime.
		let lifetime = instances.iter().find(|(_, instance)| match sound {
			AttackSound::Blast => {
				instance.owner == event.owner && canonical_attack_id(instance.definition) == PARADE
			}
			_ => instance.id == event.instance,
		});
		if let Some((lifetime, _)) = lifetime {
			audio.play_attached(&mut commands, lifetime, clip, spec, mixer, listener, name);
		}
	}
}
