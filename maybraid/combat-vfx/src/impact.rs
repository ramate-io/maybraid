//! [`DamageApplied`] → oriented ooze burst at the hit point.

use bevy::prelude::*;
use damage::{DamageApplied, Health};
use maybraid_session::WorldGameplayEnabled;

use crate::CombatEffect;
use maybraid_vfx::{EffectRecipe, ExplosionPalette, SpawnVfxExt, VfxLibrary, VfxSpawn};
use player::{Npc, Player};

/// Stylized fluid color for impact splatter. Attach to [`Player`] / [`Npc`] bodies to override.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct CombatOozeTint(pub Color);

pub const DEFAULT_OOZE_TINT: Color = Color::srgb(0.78, 0.07, 0.12);

impl Default for CombatOozeTint {
	fn default() -> Self {
		Self(DEFAULT_OOZE_TINT)
	}
}

const MAX_ACTIVE_IMPACTS: usize = 16;

pub(crate) fn spawn_ooze_on_damage(
	mut applied: MessageReader<DamageApplied>,
	gameplay: Option<Res<WorldGameplayEnabled>>,
	library: Option<Res<VfxLibrary>>,
	targets: Query<
		Option<&CombatOozeTint>,
		(With<Health>, Or<(With<Player>, With<Npc>, With<CombatOozeTint>)>),
	>,
	transforms: Query<&GlobalTransform>,
	effects: Query<&CombatEffect>,
	mut commands: Commands,
) {
	let Some(library) = library else {
		applied.clear();
		return;
	};
	if gameplay.is_some_and(|gameplay| !gameplay.0) {
		applied.clear();
		return;
	}
	let mut remaining = MAX_ACTIVE_IMPACTS
		.saturating_sub(effects.iter().filter(|kind| matches!(kind, CombatEffect::Impact)).count());
	for hit in applied.read() {
		if remaining == 0 || hit.is_zero_effect() || !hit.point.is_finite() {
			continue;
		}
		let Ok(tint) = targets.get(hit.target) else { continue };
		let direction = impact_direction(hit, &transforms);
		let strength = (hit.applied / 12.0).clamp(0.35, 2.0);
		let palette = ExplosionPalette::combat_ooze(tint.copied().unwrap_or_default().0);
		let transform = Transform::from_translation(hit.point)
			.with_rotation(Quat::from_rotation_arc(Vec3::Z, direction))
			.with_scale(Vec3::splat(strength.sqrt().clamp(0.7, 1.35)));
		let effect = commands.spawn_vfx(
			&library.ooze_burst.effect_definition(),
			VfxSpawn {
				intensity: strength.clamp(0.55, 1.4) * crate::ooze_intensity(),
				palette: Some(palette),
				seed: Some(
					hit.target.to_bits()
						^ (hit.point.x.to_bits() as u64).rotate_left(7)
						^ (hit.point.z.to_bits() as u64),
				),
				..default()
			},
		);
		commands.entity(effect).try_insert((CombatEffect::Impact, transform));
		remaining -= 1;
		debug!(target = ?hit.target, ?effect, "spawned combat impact droplets");
	}
}

fn impact_direction(hit: &DamageApplied, transforms: &Query<&GlobalTransform>) -> Vec3 {
	if let Some(source) = hit.source {
		if let Ok(source_transform) = transforms.get(source) {
			let incoming = hit.point - source_transform.translation();
			if incoming.is_finite() && incoming.length_squared() > 1e-4 {
				return incoming.normalize();
			}
		}
	}
	Vec3::Z
}

#[cfg(test)]
pub(crate) mod tests {
	use super::*;
	use maybraid_vfx::{
		Dust, EffectDefinition, FieryExplosion, MeshPart, OozeBurst, ParticlePart, ParticleShade,
		SpiritDissolve, SpiritSpawn, VfxFlipbooks, VfxInstance, VfxLibrary,
	};

	pub(crate) fn stub_library() -> VfxLibrary {
		let particle = ParticlePart {
			name: "stub".into(),
			effect: Default::default(),
			images: Vec::new(),
			count: 1.0,
			capacity: 1,
			max_lifetime: 0.5,
			shade: ParticleShade::Ooze,
		};
		let blank_mesh = MeshPart::new(Handle::<Mesh>::default(), 0.0);
		VfxLibrary {
			dust: Dust::default(),
			flipbooks: VfxFlipbooks {
				fire: maybraid_vfx::FlipbookAsset {
					image: Handle::default(),
					grid: UVec2::ONE,
					frame_count: 1,
					playback: 1.0,
				},
				smoke: maybraid_vfx::FlipbookAsset {
					image: Handle::default(),
					grid: UVec2::ONE,
					frame_count: 1,
					playback: 1.0,
				},
				spark: Handle::default(),
				ooze: Handle::default(),
				energy: Handle::default(),
			},
			flash: EffectDefinition::new("flash", []),
			fireball: EffectDefinition::new("fireball", []),
			smoke: EffectDefinition::new("smoke", []),
			sparks: EffectDefinition::new("sparks", []),
			soundwave: maybraid_vfx::Soundwave::from_mesh(Handle::default()),
			ooze_burst: OozeBurst::new(particle.clone(), particle.clone(), particle.clone()),
			spirit_dissolve: SpiritDissolve::new(
				particle.clone(),
				particle.clone(),
				particle.clone(),
				particle.clone(),
			),
			spirit_spawn: SpiritSpawn::new(
				particle.clone(),
				particle.clone(),
				particle.clone(),
				particle.clone(),
				particle.clone(),
				particle.clone(),
			),
			fiery_explosion: FieryExplosion::new(
				blank_mesh.clone(),
				blank_mesh.clone(),
				particle.clone(),
				blank_mesh,
				particle.clone(),
				particle,
			),
		}
	}

	#[test]
	fn damage_spawns_one_oriented_ooze_instance_with_scale_applied_once() -> anyhow::Result<()> {
		let mut app = App::new();
		app.add_plugins((
			MinimalPlugins,
			AssetPlugin::default(),
			bevy::scene::ScenePlugin,
			TransformPlugin,
		))
		.add_message::<DamageApplied>()
		.insert_resource(stub_library())
		.add_systems(PostUpdate, spawn_ooze_on_damage);
		let target = app.world_mut().spawn((Npc, Health::from_max(20.0))).id();
		let source = app.world_mut().spawn(GlobalTransform::from_xyz(-2.0, 1.0, -4.0)).id();
		app.world_mut().write_message(DamageApplied {
			target,
			source: Some(source),
			amount: 20.0,
			applied: 15.0,
			remaining: 5.0,
			point: Vec3::new(1.0, 1.0, 0.0),
		});
		app.update();
		// A second update propagates the effect and emitter transforms installed by commands.
		app.update();
		let (pose, global) = app
			.world_mut()
			.query_filtered::<(&Transform, &GlobalTransform), With<VfxInstance>>()
			.single(app.world())?;
		assert_eq!(pose.translation, Vec3::new(1.0, 1.0, 0.0));
		assert!((pose.rotation * Vec3::Z - Vec3::new(0.6, 0.0, 0.8)).length() < 1e-5);
		assert!((pose.scale - Vec3::splat(1.25_f32.sqrt())).length() < 1e-5);
		assert_eq!(global.translation(), pose.translation);
		let root = *pose;
		let mut emitters = app
			.world_mut()
			.query_filtered::<(&Transform, &GlobalTransform), With<maybraid_vfx::spawn::VfxEmitter>>(
			);
		assert!(emitters.iter(app.world()).next().is_some());
		for (local, global) in emitters.iter(app.world()) {
			let expected = GlobalTransform::from(root).mul_transform(*local);
			assert!((global.translation() - expected.translation()).length() < 1e-5);
			assert!(
				(global.affine().matrix3.x_axis.length()
					- expected.affine().matrix3.x_axis.length())
				.abs() < 1e-5
			);
		}
		Ok(())
	}

	#[test]
	fn props_stay_silent_and_explicit_encounter_targets_get_ooze() {
		let mut app = App::new();
		app.add_plugins((
			MinimalPlugins,
			AssetPlugin::default(),
			bevy::scene::ScenePlugin,
			TransformPlugin,
		))
		.add_message::<DamageApplied>()
		.insert_resource(stub_library())
		.add_systems(PostUpdate, spawn_ooze_on_damage);
		let prop = app.world_mut().spawn(Health::from_max(20.0)).id();
		let host = app.world_mut().spawn((Health::from_max(20.0), CombatOozeTint::default())).id();
		for target in [prop, host] {
			app.world_mut().write_message(DamageApplied {
				target,
				source: None,
				amount: 5.0,
				applied: 5.0,
				remaining: 15.0,
				point: Vec3::Y,
			});
		}
		app.update();
		assert_eq!(app.world_mut().query::<&VfxInstance>().iter(app.world()).count(), 1);
	}

	#[test]
	fn zero_effect_hits_stay_silent() {
		let mut app = App::new();
		app.add_plugins((
			MinimalPlugins,
			AssetPlugin::default(),
			bevy::scene::ScenePlugin,
			TransformPlugin,
		))
		.add_message::<DamageApplied>()
		.insert_resource(stub_library())
		.add_systems(PostUpdate, spawn_ooze_on_damage);
		app.world_mut().write_message(DamageApplied {
			target: Entity::PLACEHOLDER,
			source: None,
			amount: 0.0,
			applied: 0.0,
			remaining: 100.0,
			point: Vec3::ZERO,
		});
		app.update();
		assert_eq!(app.world_mut().query::<&VfxInstance>().iter(app.world()).count(), 0);
	}
}
