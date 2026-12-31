//! [`VirtualPad`] → [`CharacterIntent`].

use bevy::prelude::*;
use maybraid_controllers_core::ActorPadEvent;
use maybraid_virtual_pad_controller::{PadButton, VirtualPad};

use crate::intent::{CharacterIntent, InventoryCyclingCategory};
use crate::{
	ActorControlEvent, ActorControlSample, ActorIntentEvent, CharacterIntentFrame,
	OrdinaryLocomotion, RoutedActorControl,
};

const ANALOG_EPS: f32 = 1e-6;
const STANCE_HOLD_SECS: f32 = 0.35;

/// Interpret one already-addressed rich pad frame. All descendants retain its binding.
pub fn produce_character_intents(
	event: On<ActorPadEvent>,
	actors: Query<&OrdinaryLocomotion>,
	mut paired: Query<&mut crate::PairedSticks>,
	mut commands: Commands,
) {
	let snapshot = event.input.payload();
	let ordinary = actors.get(event.entity).ok().is_none_or(|flag| flag.0);
	let mut intents = collect(
		&snapshot.frame.pad,
		snapshot.trigger_press_threshold,
		snapshot.frame.delta.as_secs_f32(),
		!snapshot.owns_back,
		ordinary,
		snapshot.captured,
	);
	// Shell capture/suspension retires gameplay descendants before they can start holds.
	for intent in intents.iter().copied().filter(|intent| intent.is_shell()) {
		ActorIntentEvent::queue(event.input.clone().map(|_| intent), &mut commands);
	}
	if !snapshot.captured {
		let mut control =
			ActorControlSample::from_frame(&snapshot.frame, snapshot.trigger_press_threshold);
		// Decide once, before publishing either the semantic frame or its individual edges.
		let pad = &snapshot.frame.pad;
		if let Ok(mut state) = paired.get_mut(event.entity) {
			if ordinary
				&& !control.bumper_chord()
				&& pad.attack_buttons.pressed(PadButton::TriggerFocus)
			{
				let sticks = [
					control.move_stick().clamp_length_max(1.),
					control.look_throw().clamp_length_max(1.),
				];
				control.paired = Some(sticks);
				let movement = state.step(
					event.input.binding(),
					control.sequence(),
					control.delta().as_secs_f32(),
					sticks,
				);
				intents.retain(|action| {
					!matches!(
						action,
						CharacterIntent::Move(_)
							| CharacterIntent::Look(_)
							| CharacterIntent::Focus(_)
							| CharacterIntent::Ads(_)
							| CharacterIntent::UseItem(_)
							| CharacterIntent::AttackLeft
							| CharacterIntent::AttackRight
							| CharacterIntent::PowerUseItem
							| CharacterIntent::StartSprint
							| CharacterIntent::StopSprint
							| CharacterIntent::Jump
							| CharacterIntent::ChangeProne
							| CharacterIntent::ChangeSquat
					)
				});
				intents.push(CharacterIntent::StopSprint);
				if movement != Vec2::ZERO {
					intents.push(CharacterIntent::Move(movement));
				}
			} else {
				*state = default();
			}
		}
		event.input.clone().map(|_| control).queue(&mut commands, |world, input| {
			let Some(entity) = input.target().actor_entity() else {
				return;
			};
			if let Ok(mut actor) = world.get_entity_mut(entity) {
				actor.insert(RoutedActorControl(Some(input)));
			}
			world.trigger(ActorControlEvent { entity, input });
		});
		let frame = intents.clone();
		event.input.clone().map(|_| frame).queue(&mut commands, |world, input| {
			if let Some(entity) = input.target().actor_entity() {
				if let Ok(mut actor) = world.get_entity_mut(entity) {
					actor.insert(CharacterIntentFrame(Some(input)));
				}
			}
		});
	}
	for intent in intents.into_iter().filter(|intent| !intent.is_shell()) {
		ActorIntentEvent::queue(event.input.clone().map(|_| intent), &mut commands);
	}
}

pub fn collect(
	pad: &VirtualPad,
	trigger_threshold: f32,
	dt: f32,
	stance_enabled: bool,
	ordinary_locomotion: bool,
	actor_captured: bool,
) -> Vec<CharacterIntent> {
	let mut out = Vec::new();
	let ordinary_locomotion = ordinary_locomotion && !actor_captured;
	let stance_enabled = stance_enabled && !actor_captured;
	if ordinary_locomotion && pad.move_stick.length_squared() > ANALOG_EPS {
		out.push(CharacterIntent::Move(pad.move_stick));
	}
	if !actor_captured && pad.look_stick.length_squared() > ANALOG_EPS {
		out.push(CharacterIntent::Look(pad.look_stick));
	}
	if !actor_captured && pad.trigger_focus > ANALOG_EPS {
		out.push(CharacterIntent::Focus(pad.trigger_focus));
	}
	if !actor_captured && pad.pressed(PadButton::BumperFocus) && !pad.bumper_chord_held() {
		out.push(CharacterIntent::Ads(1.0));
	}
	if !actor_captured && pad.pressed(PadButton::TriggerFire) {
		out.push(CharacterIntent::UseItem(pad.trigger_fire.max(trigger_threshold)));
	}
	if !actor_captured && pad.attack_buttons.just_pressed(PadButton::TriggerFocus) {
		out.push(CharacterIntent::AttackLeft);
	}
	if !actor_captured && pad.attack_buttons.just_pressed(PadButton::TriggerFire) {
		out.push(CharacterIntent::AttackRight);
	}

	if ordinary_locomotion && pad.pressed(PadButton::StickClickMove) {
		out.push(CharacterIntent::StartSprint);
	}
	if ordinary_locomotion && pad.just_released(PadButton::StickClickMove) {
		out.push(CharacterIntent::StopSprint);
	}
	if !actor_captured && pad.just_pressed(PadButton::StickClickLook) {
		out.push(CharacterIntent::SwapPov);
	}
	if ordinary_locomotion && pad.just_pressed(PadButton::A) {
		out.push(CharacterIntent::Jump);
	}
	if ordinary_locomotion && stance_enabled {
		if pad.just_released(PadButton::B) && pad.hold_secs(PadButton::B) < STANCE_HOLD_SECS {
			out.push(CharacterIntent::ChangeSquat);
		}
		if pad.pressed(PadButton::B)
			&& pad.hold_secs(PadButton::B) >= STANCE_HOLD_SECS
			&& pad.hold_secs(PadButton::B) - dt < STANCE_HOLD_SECS
		{
			out.push(CharacterIntent::ChangeProne);
		}
	}
	if !actor_captured && pad.just_pressed(PadButton::X) {
		if pad.pressed(PadButton::TriggerFire) {
			out.push(CharacterIntent::PowerUseItem);
		} else {
			out.push(CharacterIntent::StartInteraction);
		}
	}
	if !actor_captured && pad.just_pressed(PadButton::Y) {
		out.push(CharacterIntent::SwapActive);
	}
	// D-Pad selects the equipped queue **Y** cycles. Arrow keys mirror D-Pad for menus/walk only.
	if !actor_captured
		&& pad.just_pressed(PadButton::DpadLeft)
		&& !pad.keys.just_pressed(KeyCode::ArrowLeft)
	{
		out.push(CharacterIntent::SelectInventoryCyclingCategory(
			InventoryCyclingCategory::Lubikans,
		));
	}
	if !actor_captured
		&& pad.just_pressed(PadButton::DpadRight)
		&& !pad.keys.just_pressed(KeyCode::ArrowRight)
	{
		out.push(CharacterIntent::SelectInventoryCyclingCategory(
			InventoryCyclingCategory::Weapons,
		));
	}
	if !actor_captured
		&& pad.just_pressed(PadButton::DpadDown)
		&& !pad.keys.just_pressed(KeyCode::ArrowDown)
	{
		out.push(CharacterIntent::SelectInventoryCyclingCategory(
			InventoryCyclingCategory::SkillMaps,
		));
	}
	if !actor_captured && pad.keys.just_pressed(KeyCode::BracketLeft) {
		out.push(CharacterIntent::CycleEquippedQueue(-1));
	}
	if !actor_captured && pad.keys.just_pressed(KeyCode::BracketRight) {
		out.push(CharacterIntent::CycleEquippedQueue(1));
	}
	if pad.just_pressed(PadButton::Start) {
		out.push(CharacterIntent::InGameMenu);
	}
	// Tab also holds Select. Keep inventory on the key; Xbox View (pad Select) is the map.
	if pad.keys.just_pressed(KeyCode::Tab) {
		out.push(CharacterIntent::Inventory);
	}
	if pad.just_pressed(PadButton::Select) && !pad.keys.just_pressed(KeyCode::Tab) {
		out.push(CharacterIntent::ToggleMap);
	}
	if pad.keys.just_pressed(KeyCode::KeyM) {
		out.push(CharacterIntent::ToggleMap);
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	use maybraid_virtual_pad_controller::VirtualPad;

	fn finish(pad: &mut VirtualPad) {
		pad.finish_digital();
	}

	fn intents(pad: &VirtualPad) -> Vec<CharacterIntent> {
		collect(pad, 0.5, 0.0, true, true, false)
	}

	#[test]
	fn move_and_look_are_analog() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.add_move(Vec2::new(1.0, 0.0));
		pad.add_look(Vec2::new(0.0, -0.5));
		finish(&mut pad);
		let intents = intents(&pad);
		assert_eq!(intents[0], CharacterIntent::Move(Vec2::new(1.0, 0.0)));
		assert_eq!(intents[1], CharacterIntent::Look(Vec2::new(0.0, -0.5)));
		Ok(())
	}

	#[test]
	fn l3_hold_is_sprint_edges() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.hold_digital(PadButton::StickClickMove);
		finish(&mut pad);
		assert_eq!(intents(&pad), vec![CharacterIntent::StartSprint]);

		pad.begin_frame();
		pad.hold_digital(PadButton::StickClickMove);
		finish(&mut pad);
		assert_eq!(intents(&pad), vec![CharacterIntent::StartSprint]);

		pad.begin_frame();
		finish(&mut pad);
		assert_eq!(intents(&pad), vec![CharacterIntent::StopSprint]);
		Ok(())
	}

	#[test]
	fn r3_click_swaps_pov() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.hold_digital(PadButton::StickClickLook);
		finish(&mut pad);
		assert_eq!(intents(&pad), vec![CharacterIntent::SwapPov]);
		Ok(())
	}

	#[test]
	fn face_and_menu_buttons() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.hold_digital(PadButton::A);
		pad.hold_digital(PadButton::B);
		pad.hold_digital(PadButton::Y);
		pad.hold_digital(PadButton::Start);
		pad.hold_digital(PadButton::Select);
		finish(&mut pad);
		assert_eq!(
			intents(&pad),
			vec![
				CharacterIntent::Jump,
				CharacterIntent::SwapActive,
				CharacterIntent::InGameMenu,
				CharacterIntent::ToggleMap,
			]
		);
		Ok(())
	}

	#[test]
	fn b_tap_is_change_squat_not_exit() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.hold_digital(PadButton::B);
		finish(&mut pad);
		pad.tick_holds(0.1);
		assert!(!intents(&pad).contains(&CharacterIntent::ChangeSquat));
		assert!(!intents(&pad).contains(&CharacterIntent::ExitInteraction));

		pad.begin_frame();
		finish(&mut pad);
		let collected = intents(&pad);
		assert!(collected.contains(&CharacterIntent::ChangeSquat));
		assert!(!collected.contains(&CharacterIntent::ChangeProne));
		assert!(!collected.contains(&CharacterIntent::ExitInteraction));
		Ok(())
	}

	#[test]
	fn b_hold_is_change_prone_once() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.hold_digital(PadButton::B);
		finish(&mut pad);
		pad.tick_holds(0.0);

		pad.begin_frame();
		pad.hold_digital(PadButton::B);
		finish(&mut pad);
		pad.tick_holds(0.2);
		assert!(!collect(&pad, 0.5, 0.2, true, true, false).contains(&CharacterIntent::ChangeProne));

		pad.begin_frame();
		pad.hold_digital(PadButton::B);
		finish(&mut pad);
		pad.tick_holds(0.2);
		let crossing = collect(&pad, 0.5, 0.2, true, true, false);
		assert!(crossing.contains(&CharacterIntent::ChangeProne));
		assert!(!crossing.contains(&CharacterIntent::ChangeSquat));

		pad.begin_frame();
		pad.hold_digital(PadButton::B);
		finish(&mut pad);
		pad.tick_holds(0.16);
		assert!(
			!collect(&pad, 0.5, 0.16, true, true, false).contains(&CharacterIntent::ChangeProne)
		);

		pad.begin_frame();
		finish(&mut pad);
		let release = collect(&pad, 0.5, 0.16, true, true, false);
		assert!(!release.contains(&CharacterIntent::ChangeSquat));
		assert!(!release.contains(&CharacterIntent::ChangeProne));
		Ok(())
	}

	#[test]
	fn menu_or_disabled_pad_skips_stance() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.hold_digital(PadButton::B);
		finish(&mut pad);
		pad.tick_holds(0.1);
		pad.begin_frame();
		finish(&mut pad);
		assert!(collect(&pad, 0.5, 0.1, false, true, false).is_empty());
		Ok(())
	}

	#[test]
	fn x_without_rt_starts_interaction() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.hold_digital(PadButton::X);
		finish(&mut pad);
		assert_eq!(intents(&pad), vec![CharacterIntent::StartInteraction]);
		Ok(())
	}

	#[test]
	fn rest_analog_does_not_use_item() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.max_triggers(0.0, 0.02);
		pad.apply_trigger_digital(0.5);
		finish(&mut pad);
		assert!(!intents(&pad).iter().any(|intent| matches!(intent, CharacterIntent::UseItem(_))));
		Ok(())
	}

	#[test]
	fn analog_without_digital_conversion_does_not_use_or_attack() {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.max_triggers(0.9, 0.9);
		pad.hold_digital(PadButton::X);
		finish(&mut pad);
		let events = intents(&pad);
		assert!(!events.iter().any(|event| matches!(
			event,
			CharacterIntent::UseItem(_)
				| CharacterIntent::PowerUseItem
				| CharacterIntent::AttackLeft
				| CharacterIntent::AttackRight
		)));
		assert!(events.contains(&CharacterIntent::StartInteraction));
	}

	#[test]
	fn controller_respects_the_pad_trigger_threshold() {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.max_triggers(0.0, 0.7);
		pad.apply_trigger_digital(0.8);
		finish(&mut pad);
		// The controller helper uses 0.5, but the pad has already decided
		// whether this frame is a press using the configured hardware threshold.
		assert!(!intents(&pad).iter().any(|event| matches!(event, CharacterIntent::UseItem(_))));
		assert!(!intents(&pad).contains(&CharacterIntent::AttackRight));
	}

	#[test]
	fn squeezed_trigger_uses_item() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.max_triggers(0.0, 0.9);
		pad.apply_trigger_digital(0.5);
		finish(&mut pad);
		let collected = intents(&pad);
		assert!(collected.contains(&CharacterIntent::UseItem(0.9)));
		assert!(collected.contains(&CharacterIntent::AttackRight));
		Ok(())
	}

	#[test]
	fn rt_plus_x_is_power_use_not_interact() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.max_triggers(0.0, 0.9);
		pad.apply_trigger_digital(0.5);
		pad.hold_digital(PadButton::X);
		finish(&mut pad);
		let intents = intents(&pad);
		assert!(intents.contains(&CharacterIntent::UseItem(0.9)));
		assert!(intents.contains(&CharacterIntent::AttackRight));
		assert!(intents.contains(&CharacterIntent::PowerUseItem));
		assert!(!intents.contains(&CharacterIntent::StartInteraction));
		Ok(())
	}

	#[test]
	fn left_trigger_is_focus() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.max_triggers(0.4, 0.0);
		finish(&mut pad);
		assert_eq!(intents(&pad), vec![CharacterIntent::Focus(0.4)]);
		Ok(())
	}

	#[test]
	fn left_trigger_press_is_attack_left() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.max_triggers(0.9, 0.0);
		pad.apply_trigger_digital(0.5);
		finish(&mut pad);
		let collected = intents(&pad);
		assert!(collected.contains(&CharacterIntent::AttackLeft));
		assert!(!collected.contains(&CharacterIntent::AttackRight));
		assert!(collected.contains(&CharacterIntent::Focus(0.9)));
		Ok(())
	}

	#[test]
	fn right_trigger_press_is_attack_right() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.max_triggers(0.0, 0.9);
		pad.apply_trigger_digital(0.5);
		finish(&mut pad);
		let collected = intents(&pad);
		assert!(collected.contains(&CharacterIntent::AttackRight));
		assert!(!collected.contains(&CharacterIntent::AttackLeft));
		Ok(())
	}

	#[test]
	fn right_mouse_focus_does_not_emit_attack_left() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.max_mouse_triggers(1.0, 0.0);
		pad.apply_trigger_digital(0.5);
		finish(&mut pad);
		let collected = collect(&pad, 0.5, 0.0, true, true, false);
		assert!(collected.contains(&CharacterIntent::Focus(1.0)));
		assert!(
			!collected.contains(&CharacterIntent::AttackLeft),
			"RMB is focus/aim, not a left jab: {collected:?}"
		);
		Ok(())
	}

	#[test]
	fn left_mouse_use_does_not_emit_attack_right() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.max_mouse_triggers(0.0, 1.0);
		pad.apply_trigger_digital(0.5);
		finish(&mut pad);
		let collected = collect(&pad, 0.5, 0.0, true, true, false);
		assert!(collected.iter().any(|intent| matches!(intent, CharacterIntent::UseItem(_))));
		assert!(!collected.contains(&CharacterIntent::AttackRight));
		Ok(())
	}

	#[test]
	fn held_mouse_preserves_independent_keyboard_and_gamepad_jab_edges() {
		use maybraid_virtual_pad_controller::produce::{keyboard::KeyboardPad, mouse::MousePad};
		use maybraid_virtual_pad_controller::PadInputPolicy;
		for (mouse_button, key, focus, fire, attack) in [
			(MouseButton::Right, KeyCode::KeyF, 0.9, 0.0, CharacterIntent::AttackLeft),
			(MouseButton::Left, KeyCode::KeyG, 0.0, 0.9, CharacterIntent::AttackRight),
		] {
			let mut pad = VirtualPad::default();
			let mut mouse = ButtonInput::default();
			mouse.press(mouse_button);
			let mut keys = ButtonInput::default();
			pad.begin_frame();
			MousePad::apply(&keys, &mouse, Vec2::ZERO, &mut pad);
			pad.apply_trigger_digital(0.5);
			finish(&mut pad);
			assert!(!intents(&pad).contains(&attack));
			for keyboard in [true, false] {
				pad.begin_frame();
				if keyboard {
					keys.press(key);
					KeyboardPad::apply(&keys, PadInputPolicy::gameplay(), &mut pad);
				} else {
					pad.max_triggers(focus, fire);
				}
				MousePad::apply(&keys, &mouse, Vec2::ZERO, &mut pad);
				pad.apply_trigger_digital(0.5);
				finish(&mut pad);
				assert!(intents(&pad).contains(&attack), "new non-mouse press while mouse held");
				pad.begin_frame();
				if keyboard {
					KeyboardPad::apply(&keys, PadInputPolicy::gameplay(), &mut pad);
				} else {
					pad.max_triggers(focus, fire);
				}
				MousePad::apply(&keys, &mouse, Vec2::ZERO, &mut pad);
				pad.apply_trigger_digital(0.5);
				finish(&mut pad);
				assert!(!intents(&pad).contains(&attack), "held trigger must not repeat");
				keys.release(key);
				pad.begin_frame();
				MousePad::apply(&keys, &mouse, Vec2::ZERO, &mut pad);
				pad.apply_trigger_digital(0.5);
				finish(&mut pad);
				assert!(!intents(&pad).contains(&attack), "release must not punch");
			}
		}
	}

	#[test]
	fn held_triggers_do_not_repeat_attack() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.max_triggers(0.9, 0.9);
		pad.apply_trigger_digital(0.5);
		finish(&mut pad);
		assert!(intents(&pad).contains(&CharacterIntent::AttackLeft));
		assert!(intents(&pad).contains(&CharacterIntent::AttackRight));

		pad.begin_frame();
		pad.max_triggers(0.9, 0.9);
		pad.apply_trigger_digital(0.5);
		finish(&mut pad);
		let held = intents(&pad);
		assert!(!held.contains(&CharacterIntent::AttackLeft));
		assert!(!held.contains(&CharacterIntent::AttackRight));
		Ok(())
	}

	#[test]
	fn left_bumper_is_iron_ads() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.hold_digital(PadButton::BumperFocus);
		finish(&mut pad);
		assert_eq!(intents(&pad), vec![CharacterIntent::Ads(1.0)]);
		Ok(())
	}

	#[test]
	fn both_bumpers_do_not_open_the_skill_map() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.hold_digital(PadButton::BumperFocus);
		pad.hold_digital(PadButton::BumperFire);
		finish(&mut pad);
		assert!(intents(&pad).is_empty());
		Ok(())
	}

	#[test]
	fn tanzer_skips_move_jump_and_stance_but_keeps_look() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.add_move(Vec2::Y);
		pad.add_look(Vec2::X);
		pad.hold_digital(PadButton::A);
		finish(&mut pad);
		let collected = collect(&pad, 0.5, 0.0, true, false, false);
		assert!(!collected.iter().any(|intent| matches!(intent, CharacterIntent::Move(_))));
		assert!(!collected.contains(&CharacterIntent::Jump));
		assert_eq!(
			collected
				.iter()
				.find(|intent| matches!(intent, CharacterIntent::Look(_)))
				.copied(),
			Some(CharacterIntent::Look(Vec2::X))
		);
		Ok(())
	}

	#[test]
	fn dpad_selects_inventory_cycling_categories() -> anyhow::Result<()> {
		use crate::intent::InventoryCyclingCategory;

		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.hold_digital(PadButton::DpadRight);
		finish(&mut pad);
		assert_eq!(
			intents(&pad),
			vec![CharacterIntent::SelectInventoryCyclingCategory(
				InventoryCyclingCategory::Weapons
			)]
		);

		pad.begin_frame();
		pad.hold_digital(PadButton::DpadLeft);
		finish(&mut pad);
		assert_eq!(
			intents(&pad),
			vec![CharacterIntent::SelectInventoryCyclingCategory(
				InventoryCyclingCategory::Lubikans
			)]
		);

		pad.begin_frame();
		pad.hold_digital(PadButton::DpadDown);
		finish(&mut pad);
		assert_eq!(
			intents(&pad),
			vec![CharacterIntent::SelectInventoryCyclingCategory(
				InventoryCyclingCategory::SkillMaps
			)]
		);
		Ok(())
	}

	#[test]
	fn arrow_keys_do_not_select_inventory_categories() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		let mut keys = bevy::input::ButtonInput::<KeyCode>::default();
		keys.press(KeyCode::ArrowLeft);
		pad.keys = keys;
		pad.begin_frame();
		pad.hold_digital(PadButton::DpadLeft);
		finish(&mut pad);
		assert!(!intents(&pad)
			.iter()
			.any(|intent| matches!(intent, CharacterIntent::SelectInventoryCyclingCategory(_))));
		Ok(())
	}

	#[test]
	fn brackets_cycle_the_equipped_queue() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		let mut keys = bevy::input::ButtonInput::<KeyCode>::default();
		keys.press(KeyCode::BracketRight);
		pad.keys = keys;
		pad.begin_frame();
		finish(&mut pad);
		assert_eq!(intents(&pad), vec![CharacterIntent::CycleEquippedQueue(1)]);
		Ok(())
	}

	#[test]
	fn m_toggles_the_world_map() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		let mut keys = bevy::input::ButtonInput::<KeyCode>::default();
		keys.press(KeyCode::KeyM);
		pad.keys = keys;
		pad.begin_frame();
		finish(&mut pad);
		assert!(intents(&pad).contains(&CharacterIntent::ToggleMap));
		Ok(())
	}

	#[test]
	fn select_toggles_the_world_map() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.hold_digital(PadButton::Select);
		finish(&mut pad);
		assert_eq!(intents(&pad), vec![CharacterIntent::ToggleMap]);
		Ok(())
	}

	#[test]
	fn dpad_up_does_not_toggle_the_world_map() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.hold_digital(PadButton::DpadUp);
		finish(&mut pad);
		assert!(!intents(&pad).contains(&CharacterIntent::ToggleMap));
		Ok(())
	}

	#[test]
	fn tab_still_opens_inventory() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		let mut keys = bevy::input::ButtonInput::<KeyCode>::default();
		keys.press(KeyCode::Tab);
		pad.keys = keys;
		pad.begin_frame();
		pad.hold_digital(PadButton::Select);
		finish(&mut pad);
		assert!(intents(&pad).contains(&CharacterIntent::Inventory));
		assert!(!intents(&pad).contains(&CharacterIntent::ToggleMap));
		Ok(())
	}

	#[test]
	fn capture_skips_realization_but_keeps_start_and_map() -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.add_move(Vec2::Y);
		pad.add_look(Vec2::X);
		pad.hold_digital(PadButton::A);
		pad.hold_digital(PadButton::Start);
		pad.hold_digital(PadButton::Select);
		pad.max_triggers(0.0, 0.9);
		pad.apply_trigger_digital(0.5);
		finish(&mut pad);
		let collected = collect(&pad, 0.5, 0.0, true, true, true);
		assert!(!collected.iter().any(|intent| matches!(intent, CharacterIntent::Move(_))));
		assert!(!collected.iter().any(|intent| matches!(intent, CharacterIntent::Look(_))));
		assert!(!collected.iter().any(|intent| matches!(intent, CharacterIntent::UseItem(_))));
		assert!(!collected.contains(&CharacterIntent::Jump));
		assert!(!collected.contains(&CharacterIntent::AttackRight));
		assert!(collected.contains(&CharacterIntent::InGameMenu));
		assert!(collected.contains(&CharacterIntent::ToggleMap));
		Ok(())
	}
}
