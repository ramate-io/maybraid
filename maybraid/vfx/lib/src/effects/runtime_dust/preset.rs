//! Authored dust motion selection, independent of appearance and spawn settings.
use bevy::prelude::*;

use crate::{EffectDefinition, EffectLayerGroup, EffectRecipe};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MotionPreset {
	#[default]
	A,
	B,
	C,
}

impl MotionPreset {
	pub const fn label(self) -> &'static str {
		match self {
			Self::A => "a",
			Self::B => "b",
			Self::C => "c",
		}
	}
}

/// Selects motion while retaining the original recipe or controller settings.
#[derive(Component, Clone, Debug)]
pub struct PresetDust<T> {
	pub settings: T,
	pub preset: MotionPreset,
}

impl<T> From<T> for PresetDust<T> {
	fn from(settings: T) -> Self {
		Self { settings, preset: MotionPreset::A }
	}
}

pub trait DustRecipe: EffectRecipe + Component + Clone {
	const NAME: &'static str;

	fn motion_layers(&self, preset: MotionPreset) -> EffectLayerGroup;

	fn with_preset(self, preset: MotionPreset) -> PresetDust<Self> {
		PresetDust { settings: self, preset }
	}
}

impl<T: DustRecipe> EffectRecipe for PresetDust<T> {
	fn effect_definition(&self) -> EffectDefinition {
		EffectDefinition::new(T::NAME, self.settings.motion_layers(self.preset))
	}

	fn insert_root_components(&self, root: &mut EntityWorldMut<'_>) {
		self.settings.insert_root_components(root);
		root.insert(self.settings.clone());
	}
}

#[cfg(test)]
mod tests {
	use crate::{
		effects::runtime_dust::{
			combined::{CombinedLanding, CombinedWave},
			explosion::{CartoonExplosion, CombinedExplosion},
			landing::Puff,
			CartoonLanding, CartoonWave, DustRecipe, MotionPreset,
		},
		lifecycle::{gate_vfx_instances, tick_vfx_instances},
		membership::VfxMemberOf,
		motion::VfxLayerMotion,
		parts::live_density::render::CombinedQuality,
		spawn::{VfxLayerLife, VfxPendingLayers},
		Effect, EffectDefinition, EffectRecipe, VfxInstance, VfxLayerInfo,
	};
	use bevy::{
		prelude::*,
		scene::{prelude::bsn, ScenePlugin},
		time::TimeUpdateStrategy,
	};
	use std::time::Duration;

	#[test]
	fn explicit_a_has_the_default_recipe_names_layers_and_timing() {
		fn check<T: DustRecipe + Clone>(recipe: T) {
			let default = recipe.effect_definition();
			let explicit = recipe.with_preset(MotionPreset::A).effect_definition();
			assert_eq!(default.name, explicit.name);
			assert_eq!(default.duration(), explicit.duration());
			assert_eq!(default.layers.len(), explicit.layers.len());
			for (base, selected) in default.layers.iter().zip(explicit.layers.iter()) {
				assert_eq!(base.delay, selected.delay);
				assert_eq!(base.duration(), selected.duration());
				assert_eq!(base.transform, selected.transform);
			}
		}
		check(CartoonLanding::default());
		check(CartoonWave);
		check(CartoonExplosion::default());
		check(CombinedLanding::default());
		check(CombinedWave::default());
		check(CombinedExplosion::default());
		assert_eq!(MotionPreset::default(), MotionPreset::A);
	}

	#[test]
	fn typed_scene_keeps_all_six_recipe_identities() -> Result<(), Box<dyn std::error::Error>> {
		check_scenes(CartoonLanding { arrangement_seed: 37 }, |r| r.arrangement_seed)?;
		check_scenes(CombinedLanding { quality: CombinedQuality::Low }, |r| r.quality)?;
		check_scenes(CartoonWave, |_| ())?;
		check_scenes(CombinedWave::default(), |r| r.quality)?;
		check_scenes(CartoonExplosion { duration: 6., radius: 1.7, heading: 0.25 }, |r| {
			(r.duration, r.radius, r.heading)
		})?;
		check_scenes(CombinedExplosion::default(), |r| {
			(r.duration, r.radius, r.heading, r.quality)
		})?;
		Ok(())
	}

	fn check_scenes<T: DustRecipe, S: std::fmt::Debug + PartialEq>(
		recipe: T,
		settings: impl Fn(&T) -> S,
	) -> Result<(), Box<dyn std::error::Error>> {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, AssetPlugin::default(), ScenePlugin))
			.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(50)))
			.add_systems(Update, (tick_vfx_instances, advance_ready_layers).chain())
			.add_systems(PostUpdate, gate_vfx_instances);

		for preset in [None, Some(MotionPreset::A), Some(MotionPreset::B), Some(MotionPreset::C)] {
			let expected =
				EffectDefinition::new(T::NAME, recipe.motion_layers(preset.unwrap_or_default()));
			let mut commands = app.world_mut().commands();
			let root = match preset {
				None => commands.spawn_scene(bsn! { @{Effect::new(recipe.clone())} }).id(),
				Some(preset) => {
					let selected = recipe.clone().with_preset(preset);
					commands.spawn_scene(bsn! { @{Effect::new(selected)} }).id()
				}
			};
			app.world_mut().flush();
			let mut query = app.world_mut().query_filtered::<Entity, With<T>>();
			assert_eq!(query.get(app.world(), root)?, root);
			assert_eq!(
				settings(app.world().get::<T>(root).ok_or("original recipe")?),
				settings(&recipe)
			);
			assert_eq!(app.world_mut().query::<&VfxInstance>().iter(app.world()).count(), 1);

			let selected = app.world().get::<crate::effects::runtime_dust::PresetDust<T>>(root);
			assert_eq!(selected.map(|recipe| recipe.preset), preset);
			let pending = app.world().get::<VfxPendingLayers>(root).ok_or("pending layers")?;
			for (index, pending) in &pending.layers {
				assert_eq!(pending.delay, expected.layers[*index].delay);
			}
			let mut seen = vec![None; expected.layers.len()];
			let mut has_advanced = false;
			for _ in 0..400 {
				if app.world().get_entity(root).is_err() {
					break;
				}
				let mut layers = app.world_mut().query::<(
					Entity,
					&VfxMemberOf,
					&VfxLayerInfo,
					&VfxLayerLife,
					Option<&VfxLayerMotion>,
				)>();
				for (entity, member, info, life, motion) in layers.iter(app.world()) {
					assert_eq!(member.root(), root);
					let layer = &expected.layers[info.index];
					assert_eq!(life.duration, layer.part_lifetime());
					assert_eq!(info.label, layer.label());
					assert_eq!(motion.is_some(), layer.motion.is_some());
					if let (Some(realized), Some(authored)) = (motion, &layer.motion) {
						assert_eq!(
							realized.motion.transform(realized.authored, 0.4),
							authored.transform(realized.authored, 0.4),
						);
					}
					assert_eq!(*seen[info.index].get_or_insert(entity), entity);
				}
				has_advanced |=
					app.world().get::<VfxInstance>(root).ok_or("instance clock")?.age > 0.;
				assert_eq!(app.world_mut().query::<&VfxInstance>().iter(app.world()).count(), 1);
				app.update();
			}
			assert!(has_advanced && seen.iter().all(Option::is_some));
			assert!(app.world().get_entity(root).is_err());
			assert_eq!(app.world_mut().query::<&VfxMemberOf>().iter(app.world()).count(), 0);
		}
		Ok(())
	}

	// Model the part-specific GPU readiness and clocks. The real host system
	// still realizes delayed layers and despawns each root once they finish.
	fn advance_ready_layers(time: Res<Time>, mut layers: Query<&mut VfxLayerLife>) {
		for mut layer in &mut layers {
			layer.waiting_for_emitter = false;
			layer.age += time.delta_secs() * layer.playback;
		}
	}

	#[test]
	fn landing_alternates_have_distinct_spread_and_kick() -> Result<(), &'static str> {
		let a = Puff::table_for(13, MotionPreset::A);
		let b = Puff::table_for(13, MotionPreset::B);
		let c = Puff::table_for(13, MotionPreset::C);
		let a_ring = a[2].state(0.32).ok_or("A ring")?.transform;
		let b_ring = b[2].state(0.32).ok_or("B ring")?.transform;
		let kick = c[0].state(0.17).ok_or("C impact")?.transform;
		assert!(b_ring.translation.length() > a_ring.translation.length() * 1.42);
		assert!(b_ring.scale.y < a_ring.scale.y);
		assert!(kick.translation.x > 0.15 && kick.translation.y > 0.5);
		assert!(c[2].state(0.17).is_none());
		Ok(())
	}
}
