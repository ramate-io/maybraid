//! Open the body editor first. The host grants gear when the new character saves.

use bevy::prelude::*;
use character_persist::CharacterId;

use crate::{
	request_show_gallery,
	spin_reveal::{
		cancel_spin_reveal, SpinRevealFinished, SpinRevealScreenPlugin, SpinRevealSystems,
	},
};

#[derive(Component, Debug, Clone, Copy)]
pub struct RequestShowCreateCharacter {
	pub id: CharacterId,
}

/// Open a fresh editor without pre-rolling a species-dependent inventory.
#[derive(Message, Clone, Copy, Debug)]
pub struct CreateCharacterReady {
	pub id: CharacterId,
}

pub fn request_show_create_character(commands: &mut Commands) {
	request_show_create_character_id(commands, CharacterId::new());
}

pub fn request_show_create_character_id(commands: &mut Commands, id: CharacterId) {
	commands.spawn(RequestShowCreateCharacter { id });
}

/// Back from the read-only grant leaves the saved character intact.
pub fn cancel_pending_create(commands: &mut Commands) {
	cancel_spin_reveal(commands);
}

pub struct CreateCharacterPlugin;

impl Plugin for CreateCharacterPlugin {
	fn build(&self, app: &mut App) {
		if !app.is_plugin_added::<SpinRevealScreenPlugin>() {
			app.add_plugins(SpinRevealScreenPlugin);
		}
		app.add_message::<CreateCharacterReady>().add_systems(
			Update,
			(start_create_character, finish_create_character.after(SpinRevealSystems::Apply)),
		);
	}
}

fn start_create_character(
	mut commands: Commands,
	requests: Query<(Entity, &RequestShowCreateCharacter)>,
	mut ready: MessageWriter<CreateCharacterReady>,
) {
	let mut id = None;
	for (entity, request) in &requests {
		id = Some(request.id);
		commands.entity(entity).try_despawn();
	}
	if let Some(id) = id {
		ready.write(CreateCharacterReady { id });
	}
}

fn finish_create_character(
	mut finished: MessageReader<SpinRevealFinished>,
	mut commands: Commands,
) {
	if finished.read().last().is_some() {
		request_show_gallery(&mut commands);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{RequestShowGallery, RequestShowSpinReveal, SpinRevealItems};

	#[test]
	fn editor_precedes_grant_and_continue_returns_to_gallery() {
		let mut app = App::new();
		app.add_message::<CreateCharacterReady>()
			.add_message::<SpinRevealFinished>()
			.add_systems(Update, (start_create_character, finish_create_character));
		let id = CharacterId(2);
		let request = app.world_mut().spawn(RequestShowCreateCharacter { id }).id();
		app.update();
		let world = app.world_mut();
		assert!(world.get_entity(request).is_err());
		assert_eq!(
			world
				.resource_mut::<Messages<CreateCharacterReady>>()
				.drain()
				.next()
				.unwrap()
				.id,
			id
		);
		assert!(!world.contains_resource::<SpinRevealItems>());
		assert_eq!(world.query::<&RequestShowSpinReveal>().iter(world).count(), 0);
		world.write_message(SpinRevealFinished { items: vec![] });
		app.update();
		let world = app.world_mut();
		assert_eq!(world.query::<&RequestShowGallery>().iter(world).count(), 1);
		assert_eq!(world.resource_mut::<Messages<CreateCharacterReady>>().drain().count(), 0);
	}
}
