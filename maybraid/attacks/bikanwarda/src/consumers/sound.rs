//! Spatial cues driven by attack edges, with playback owned by the live cast.

use attacks::{
	AttackInstance, AttackPresentationEvent, AttackPresentationKind, AttackStage, PresentationPhase,
};
use bevy::{audio::SpatialListener, prelude::*};
use maybraid_audio::{Audio, AudioBus, AudioClip, Mixer, SpatialOneShot};

use crate::{
	canonical_attack_id, BikanwardaPresentationSystems, ImpactCue, BRAY, GOD_BEAM, PARADE,
	PARADE_BLAST,
};

#[derive(Resource)]
struct AttackClips {
	bray: Handle<AudioClip>,
	charge: Handle<AudioClip>,
	beam: Handle<AudioClip>,
	crack: Handle<AudioClip>,
	parade: Handle<AudioClip>,
	blast: Handle<AudioClip>,
}

#[derive(Clone, Copy)]
enum AttackSound {
	Bray,
	Landing,
	BeamCharge,
	Beam,
	BeamCrack,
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
			Self::Bray => (&clips.bray, 45.0, 1.95, 0.73, AudioBus::Voices, "bikanwarda-bray"),
			Self::Landing => {
				(&clips.blast, 34.0, 0.44, 0.57, AudioBus::Impacts, "bikanwarda-bray-stomp")
			}
			Self::BeamCharge => {
				(&clips.charge, 35.0, 1.9, 0.66, AudioBus::Weapons, "bikanwarda-beam-charge")
			}
			Self::Beam => {
				(&clips.beam, 44.0, 0.88, 0.60, AudioBus::Impacts, "bikanwarda-beam-strike")
			}
			Self::BeamCrack => {
				(&clips.crack, 38.0, 0.22, 0.78, AudioBus::Impacts, "bikanwarda-beam-crack")
			}
			Self::Parade => {
				(&clips.parade, 39.0, 1.48, 0.94, AudioBus::Weapons, "bikanwarda-parade-warning")
			}
			Self::Blast => {
				(&clips.blast, 38.0, 0.80, 0.84, AudioBus::Impacts, "bikanwarda-parade-blast")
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
		crack: server.load("sound-effects/weapons/firearms/hammer__lazer_001.wav"),
		parade: server.load("sound-effects/environment/explosions/spread_001.wav"),
		blast: server.load("sound-effects/environment/explosions/impact_001.wav"),
	});
}

#[allow(clippy::too_many_arguments)]
fn play_attack_sounds(
	mut events: MessageReader<AttackPresentationEvent>,
	mut impacts: MessageReader<ImpactCue>,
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
		impacts.clear();
		return;
	};
	let attack_cues = events.read().filter_map(|event| {
		let (sound, position) = AttackSound::from_event(event)?;
		Some((sound, position, event.instance, event.owner))
	});
	let landing_cues = impacts
		.read()
		.map(|impact| (AttackSound::Landing, impact.origin, impact.instance, impact.owner));
	for (sound, position, id, owner) in attack_cues.chain(landing_cues) {
		// Blast clips outlive their short damage pulses, but share the parent Parade's lifetime.
		let lifetime = instances.iter().find(|(_, instance)| match sound {
			AttackSound::Blast => {
				instance.owner == owner && canonical_attack_id(instance.definition) == PARADE
			}
			_ => instance.id == id,
		});
		let Some((lifetime, _)) = lifetime else {
			continue;
		};
		if matches!(sound, AttackSound::Bray | AttackSound::Beam | AttackSound::Parade)
			&& position.distance_squared(listener.translation()) < 36.0_f32.powi(2)
		{
			mixer.duck(AudioBus::Ambience, -5.0, 0.48);
		}
		let transient = matches!(sound, AttackSound::Beam).then_some(AttackSound::BeamCrack);
		for layer in std::iter::once(sound).chain(transient) {
			let (handle, spec, name) = layer.playback(&handles, position);
			if let Some(clip) = clips.get(handle) {
				audio.play_attached(&mut commands, lifetime, clip, spec, mixer, listener, name);
			}
		}
	}
}
