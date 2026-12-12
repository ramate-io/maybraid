//! Optional recipe registration and controls local to the playground.
use bevy::prelude::*;
use bevy::scene::prelude::bsn;
use maybraid_vfx::{
	effects::runtime_dust::{DustRecipe, MotionPreset},
	Effect, EffectDefinition, EffectRecipe, Vfx, VfxSpawn,
};
use std::collections::{BTreeMap, BTreeSet};

use crate::commands::VfxShowRequest;
use crate::inspector::{LayerRow, PreviewInspector};

type SpawnPreview = Box<dyn FnOnce(&mut Commands, EffectDefinition, Transform, VfxSpawn) -> Entity>;

pub(crate) struct PreviewEffect {
	pub definition: EffectDefinition,
	pub motion_preset: Option<MotionPreset>,
	origin: Vec3,
	spawn: SpawnPreview,
}

impl PreviewEffect {
	pub fn typed<T: EffectRecipe + Component + Clone>(recipe: T) -> Self {
		Self {
			definition: recipe.effect_definition(),
			motion_preset: None,
			origin: crate::show::SHOW_ORIGIN,
			spawn: Box::new(move |commands, definition, transform, spawn| {
				commands
					.spawn_scene(bsn! {
						~{transform}
						@{Effect::new(recipe).with_spawn(spawn).with_definition(definition)}
					})
					.id()
			}),
		}
	}

	pub(crate) fn controller(
		name: &str,
		motion_preset: MotionPreset,
		spawn: impl FnOnce(&mut Commands, VfxSpawn) -> Entity + 'static,
	) -> Self {
		Self {
			definition: EffectDefinition::new(name, []),
			motion_preset: Some(motion_preset),
			origin: Vec3::ZERO,
			spawn: Box::new(move |commands, _, _, settings| spawn(commands, settings)),
		}
	}

	pub fn definition(definition: EffectDefinition) -> Self {
		Self {
			origin: if definition.name == maybraid_vfx::DUST {
				Vec3::ZERO
			} else {
				crate::show::SHOW_ORIGIN
			},
			definition,
			motion_preset: None,
			spawn: Box::new(|commands, definition, transform, spawn| {
				commands.spawn_scene(bsn! { ~{transform} @{Vfx { definition, spawn }} }).id()
			}),
		}
	}

	pub fn spawn(
		mut self,
		commands: &mut Commands,
		request: &VfxShowRequest,
		selection: &PreviewSelection,
		inspector: &mut PreviewInspector,
	) -> (Entity, VfxSpawn) {
		let origin = self.origin;
		let spawn = VfxSpawn {
			intensity: request.intensity,
			seed: request.seed,
			playback: request.playback,
			..default()
		}
		.resolved();
		let transform = Transform::from_translation(origin + Vec3::Z * request.distance)
			.with_scale(Vec3::splat(request.scale));
		let mut active = Vec::new();
		let mut rows = Vec::new();
		for (index, layer) in self.definition.layers.drain(..).enumerate() {
			let enabled = selection.includes(index);
			rows.push(LayerRow::new(&layer, enabled.then_some(active.len())));
			if enabled {
				active.push(layer);
			}
		}
		self.definition.layers = active;
		let root = (self.spawn)(commands, self.definition, transform, spawn.clone());
		*inspector = PreviewInspector { root: Some(root), layers: rows, failure: None };
		(root, spawn)
	}
}

/// Preview factories are evaluated on every show/rebuild; runtime spawning needs no registry.
#[derive(Resource, Default)]
pub struct PreviewRecipes(
	BTreeMap<String, Box<dyn Fn(MotionPreset) -> PreviewEffect + Send + Sync>>,
);

impl PreviewRecipes {
	pub(crate) fn build(&self, name: &str, preset: MotionPreset) -> Option<PreviewEffect> {
		self.0.get(name).map(|factory| factory(preset))
	}

	pub(crate) fn register(
		&mut self,
		name: impl Into<String>,
		factory: impl Fn(MotionPreset) -> PreviewEffect + Send + Sync + 'static,
	) {
		self.0.insert(name.into(), Box::new(factory));
	}

	pub(crate) fn register_dust<T: DustRecipe + Default>(&mut self) {
		self.register(T::NAME, |preset| {
			let mut preview = PreviewEffect::typed(T::default().with_preset(preset));
			preview.origin = Vec3::ZERO;
			preview.motion_preset = Some(preset);
			preview
		});
	}

	pub fn names(&self) -> impl Iterator<Item = &str> {
		self.0.keys().map(String::as_str)
	}
}

/// Register a typed preview with no command parser edits or per-recipe systems.
pub trait VfxPreviewAppExt {
	/// Place a preview explicitly, without adding per-effect cases to the host.
	fn register_vfx_preview_at<T, F>(
		&mut self,
		name: impl Into<String>,
		origin: Vec3,
		factory: F,
	) -> &mut Self
	where
		T: EffectRecipe + Component + Clone,
		F: Fn() -> T + Send + Sync + 'static;

	fn register_vfx_preview<T, F>(&mut self, name: impl Into<String>, factory: F) -> &mut Self
	where
		T: EffectRecipe + Component + Clone,
		F: Fn() -> T + Send + Sync + 'static;
}

impl VfxPreviewAppExt for App {
	fn register_vfx_preview_at<T, F>(
		&mut self,
		name: impl Into<String>,
		origin: Vec3,
		factory: F,
	) -> &mut Self
	where
		T: EffectRecipe + Component + Clone,
		F: Fn() -> T + Send + Sync + 'static,
	{
		self.init_resource::<PreviewRecipes>();
		self.world_mut().resource_mut::<PreviewRecipes>().register(name, move |_| {
			let mut preview = PreviewEffect::typed(factory());
			preview.origin = origin;
			preview
		});
		self
	}

	fn register_vfx_preview<T, F>(&mut self, name: impl Into<String>, factory: F) -> &mut Self
	where
		T: EffectRecipe + Component + Clone,
		F: Fn() -> T + Send + Sync + 'static,
	{
		self.register_vfx_preview_at(name, crate::show::SHOW_ORIGIN, factory)
	}
}

#[derive(Resource, Default)]
pub(crate) struct PreviewSelection {
	pub solo: Option<usize>,
	pub muted: BTreeSet<usize>,
}

impl PreviewSelection {
	fn includes(&self, index: usize) -> bool {
		self.solo.is_none_or(|solo| solo == index) && !self.muted.contains(&index)
	}
}

/// One explicit simulation step, in seconds, while the preview remains paused.
#[derive(Resource, Default)]
pub(crate) struct PreviewStep(pub Option<std::time::Duration>);

pub(crate) fn step_preview(
	mut step: ResMut<PreviewStep>,
	mut virtual_time: ResMut<Time<Virtual>>,
	mut time: ResMut<Time>,
) {
	if let Some(delta) = step.0.take() {
		virtual_time.pause();
		virtual_time.advance_by(delta);
		*time = virtual_time.as_generic();
	}
}

#[cfg(test)]
mod tests;
