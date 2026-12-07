//! [`BrayAnimationCue`] → [`character_motion::AnimClip::epiphant_bray`].
//!
//! Cues name the gameplay actor. The clip host is the typed body rig bound by
//! [`character_motion::ActorBodyRig`] — not the actor itself after an
//! actor/visual split.

use std::collections::HashMap;

use attacks::{AttackCatalog, AttackInstance, AttackInstanceId};
use bevy::prelude::*;
use character_motion::{ActorBodyRig, AnimClip, AnimId, AnimRef, AnimRefRoot, SONIC_EMIT_NORM};

use crate::consumers::BikanwardaPresentationSystems;
use crate::{BrayAnimationCue, BrayAnimationPhase};

#[derive(Clone, Debug)]
struct BrayClipOverride {
	instance: AttackInstanceId,
	restore: AnimRef,
}

pub fn plugin(app: &mut App) {
	app.add_systems(
		Update,
		consume_bray_animation_cues.in_set(BikanwardaPresentationSystems::Consume),
	);
}

fn consume_bray_animation_cues(
	mut cues: MessageReader<BrayAnimationCue>,
	bindings: Query<&ActorBodyRig>,
	instances: Query<&AttackInstance>,
	catalog: Option<Res<AttackCatalog>>,
	mut clips: Query<&mut AnimRefRoot>,
	mut overrides: Local<HashMap<Entity, BrayClipOverride>>,
) {
	for cue in cues.read() {
		let Ok(binding) = bindings.get(cue.owner) else {
			continue;
		};
		let rig = binding.rig;
		match cue.phase {
			BrayAnimationPhase::Windup | BrayAnimationPhase::Execute => {
				if overrides.contains_key(&rig) {
					continue;
				}
				let Ok(mut anim) = clips.get_mut(rig) else {
					continue;
				};
				if matches!(
					anim.0.clip.id(),
					AnimId::EpiphantSleepEnter | AnimId::EpiphantSleepHold | AnimId::EpiphantWake
				) {
					continue;
				}
				let mut playback = AnimRef::new(AnimClip::epiphant_bray());
				if let Some(definition) = instances
					.iter()
					.find(|instance| instance.id == cue.instance)
					.and_then(|instance| catalog.as_ref()?.get(instance.definition))
				{
					playback.speed = SONIC_EMIT_NORM / definition.timing.windup.max(0.05);
				}
				overrides.insert(rig, BrayClipOverride { instance: cue.instance, restore: anim.0 });
				anim.0 = playback;
			}
			BrayAnimationPhase::Recover | BrayAnimationPhase::Cancelled => {
				let Some(override_) = overrides.get(&rig) else {
					continue;
				};
				if override_.instance != cue.instance {
					continue;
				}
				let restore = override_.restore;
				if let Ok(mut anim) = clips.get_mut(rig) {
					if anim.0.clip.id() == AnimId::EpiphantBray {
						anim.0 = restore;
					}
				}
				overrides.remove(&rig);
			}
		}
	}
}
