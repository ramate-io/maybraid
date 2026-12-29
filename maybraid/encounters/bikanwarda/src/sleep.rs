//! Present and enforce the host's recovery phase on its shared mob body.

use attacks::AttackSuspended;
use bevy::prelude::*;
use characters::{ActorBodyRig, AnimClip, AnimRef, AnimRefRoot};
use encounters::{
	EncounterInstance, EncounterPhase, EncounterProgressStore, EncounterSystems,
	EncounterTimeEnabled,
};
use player::{MotorIntent, MotorRequestStage, MotorSuppressionToken};

use crate::outcomes::{begin_departures, BossEscape};
use crate::presentation::{BossActor, BossEncounterRoot};

/// A body remains held through the wake clip after the host returns to Combat.
#[derive(Component)]
pub(crate) struct BossRest(Option<f32>);

pub(crate) fn configure(app: &mut App) {
	app.add_systems(PostUpdate, sync_rest.after(EncounterSystems::Phase).after(begin_departures))
		.add_systems(Update, hold_motor.in_set(MotorRequestStage::WorldFilter));
}

fn sync_rest(
	time: Res<Time>,
	enabled: Res<EncounterTimeEnabled>,
	progress: Res<EncounterProgressStore>,
	hosts: Query<(Entity, &EncounterInstance, &BossActor), With<BossEncounterRoot>>,
	mut actors: Query<(Option<&ActorBodyRig>, Option<&mut BossRest>, Has<BossEscape>)>,
	mut clips: Query<&mut AnimRefRoot>,
	mut commands: Commands,
) {
	for (host, instance, actor) in &hosts {
		let Ok((rig, mut rest, escaping)) = actors.get_mut(actor.0) else { continue };
		let phase = progress
			.get(instance.id)
			.filter(|record| record.instance == Some(host) && !record.is_finished())
			.map(|record| record.phase);
		let clip = match phase {
			Some(EncounterPhase::Sleep(sleep)) => {
				if let Some(rest) = rest.as_deref_mut() {
					rest.0 = None;
				}
				let enter = AnimRef::new(AnimClip::epiphant_sleep_enter());
				if sleep.elapsed_secs < enter.speed.recip() {
					Some(enter)
				} else {
					Some(AnimRef::new(AnimClip::epiphant_sleep_hold()))
				}
			}
			Some(EncounterPhase::Waking) => {
				let wake = AnimRef::new(AnimClip::epiphant_wake());
				commands
					.entity(actor.0)
					.try_insert((BossRest(Some(wake.speed.recip())), AttackSuspended));
				Some(wake)
			}
			_ if (escaping || phase == Some(EncounterPhase::Combat)) && rest.is_some() => {
				let wake = AnimRef::new(AnimClip::epiphant_wake());
				rest.as_deref_mut().and_then(|rest| {
					if let Some(remaining) = rest.0.as_mut() {
						if enabled.0 {
							*remaining -= time.delta_secs();
						}
						(*remaining > 0.0).then_some(wake)
					} else if escaping {
						rest.0 = Some(wake.speed.recip());
						Some(wake)
					} else {
						None
					}
				})
			}
			_ => None,
		};
		if matches!(phase, Some(EncounterPhase::Sleep(_))) && rest.is_none() {
			commands.entity(actor.0).try_insert((BossRest(None), AttackSuspended));
		} else if clip.is_none() && rest.is_some() {
			commands.entity(actor.0).try_remove::<(BossRest, AttackSuspended)>();
		}
		let desired = clip.or_else(|| rest.is_some().then(AnimRef::still));
		if let (Some(binding), Some(desired)) = (rig, desired) {
			if let Ok(mut root) = clips.get_mut(binding.rig) {
				root.set_if_neq(AnimRefRoot(desired));
			}
		}
	}
}

fn hold_motor(mut motors: Query<&mut MotorIntent, With<BossRest>>) {
	const REST: MotorSuppressionToken = MotorSuppressionToken::from_raw(3);
	for mut motor in &mut motors {
		motor.suppress(REST);
	}
}
