//! [`GodBeamVfxCue`] and [`SonicWaveVfxCue`] consumers.
//!
//! Bray rings use [`maybraid_vfx::SoundwaveMaterial`] in the existing VFX crate.
//! God Beam follows the warning footprint and the live damage column.

use std::collections::HashMap;

use attacks::{
	AttackInstanceId, AttackPresentationBinding, AttackPresentationBindingKind,
	AttackPresentationEvent, AttackPresentationKind, HazardShape, PresentationPhase,
	WavefrontPresentation,
};
use bevy::prelude::*;
use maybraid_vfx::{
	attach_soundwave_trail, fade_trail, soundwave_torus_mesh, soundwave_trail_transform,
	soundwave_transform, soundwave_wake_mesh, soundwave_wake_transform, EffectProperties,
	GodBeamAssets, SoundwaveMaterial, SoundwaveMaterialPlugin, VfxLibrary,
};

use crate::consumers::BikanwardaPresentationSystems;
use crate::parade::ParadeGround;
use crate::{
	canonical_attack_id, BikanwardaAttackParams, GodBeamVfxCue, SonicWaveVfxCue, SonicWaveVfxKind,
	GOD_BEAM, PARADE,
};

#[derive(Resource, Default)]
struct SoundwaveAssets {
	ring: Option<Handle<Mesh>>,
	wake: Option<Handle<Mesh>>,
}

struct SoundwaveRing {
	ring: Entity,
	wake: Entity,
	trail: Entity,
	wisps: Entity,
	streaks: Entity,
}

struct ParadeWarning {
	last_pose: attacks::HazardPose,
	markers: Vec<Entity>,
}

#[derive(Resource, Default)]
struct DrivenBindings {
	beam: HashMap<AttackInstanceId, Entity>,
	beam_warning: HashMap<AttackInstanceId, Entity>,
	parade_warning: HashMap<AttackInstanceId, ParadeWarning>,
	sonic_root: HashMap<AttackInstanceId, Entity>,
	rings: HashMap<(AttackInstanceId, u8), SoundwaveRing>,
}

pub fn plugin(app: &mut App, god_beam: bool) {
	if !app.is_plugin_added::<SoundwaveMaterialPlugin>() {
		app.add_plugins(SoundwaveMaterialPlugin);
	}
	app.init_resource::<SoundwaveAssets>()
		.init_resource::<DrivenBindings>()
		.add_systems(Startup, seed_soundwave_assets)
		.add_systems(Update, consume_sonic_wave.in_set(BikanwardaPresentationSystems::Consume));
	if god_beam {
		GodBeamAssets::install(app);
		app.add_systems(
			Update,
			(consume_god_beam, consume_god_beam_warning, consume_parade_warning)
				.in_set(BikanwardaPresentationSystems::Consume),
		);
	}
}

fn seed_soundwave_assets(mut assets: ResMut<SoundwaveAssets>, mut meshes: ResMut<Assets<Mesh>>) {
	assets.ring = Some(meshes.add(soundwave_torus_mesh()));
	assets.wake = Some(meshes.add(soundwave_wake_mesh()));
}

fn consume_god_beam(
	mut cues: MessageReader<GodBeamVfxCue>,
	assets: Res<GodBeamAssets>,
	mut bindings: ResMut<DrivenBindings>,
	mut transforms: Query<&mut Transform>,
	mut commands: Commands,
) {
	for cue in cues.read() {
		match cue.phase {
			PresentationPhase::Spawned | PresentationPhase::Updated => {
				if let Some(entity) = bindings.beam.get(&cue.instance) {
					if let Ok(mut transform) = transforms.get_mut(*entity) {
						*transform = GodBeamAssets::column_transform(
							cue.ground,
							cue.diameter,
							cue.gameplay_height,
						);
					}
				} else {
					let entity = assets.spawn_column(
						&mut commands,
						cue.ground,
						cue.diameter,
						cue.gameplay_height,
					);
					commands.entity(entity).insert(AttackPresentationBinding {
						instance: cue.instance,
						kind: AttackPresentationBindingKind::Hazard {
							index: cue.hazard_index,
							wave: 0,
						},
					});
					bindings.beam.insert(cue.instance, entity);
				}
			}
			PresentationPhase::Despawned => {
				if let Some(entity) = bindings.beam.remove(&cue.instance) {
					commands.entity(entity).try_despawn();
				}
			}
		}
	}
}

fn consume_god_beam_warning(
	mut events: MessageReader<AttackPresentationEvent>,
	assets: Res<GodBeamAssets>,
	mut bindings: ResMut<DrivenBindings>,
	mut commands: Commands,
) {
	for event in events.read().filter(|event| canonical_attack_id(event.definition) == GOD_BEAM) {
		match event.kind {
			AttackPresentationKind::Telegraph {
				phase: PresentationPhase::Spawned,
				pose,
				shape: HazardShape::Sphere { radius },
			} => {
				let entity = assets.spawn_warning(&mut commands, pose.origin, 2.0 * radius);
				commands.entity(entity).insert(AttackPresentationBinding {
					instance: event.instance,
					kind: AttackPresentationBindingKind::Telegraph,
				});
				bindings.beam_warning.insert(event.instance, entity);
			}
			AttackPresentationKind::Telegraph { phase: PresentationPhase::Despawned, .. }
			| AttackPresentationKind::Ended { .. } => {
				if let Some(entity) = bindings.beam_warning.remove(&event.instance) {
					commands.entity(entity).try_despawn();
				}
			}
			_ => {}
		}
	}
}

fn consume_parade_warning(
	mut events: MessageReader<AttackPresentationEvent>,
	assets: Res<GodBeamAssets>,
	params: Res<BikanwardaAttackParams>,
	ground: ParadeGround,
	mut bindings: ResMut<DrivenBindings>,
	mut transforms: Query<&mut Transform>,
	mut commands: Commands,
) {
	for event in events.read().filter(|event| canonical_attack_id(event.definition) == PARADE) {
		let parade = params.for_attack(event.definition).parade;
		let diameter = 2.0 * parade.blast_radius;
		match event.kind {
			AttackPresentationKind::Telegraph {
				phase: PresentationPhase::Spawned | PresentationPhase::Updated,
				pose,
				..
			} => {
				let warning = bindings
					.parade_warning
					.entry(event.instance)
					.or_insert_with(|| ParadeWarning { last_pose: pose, markers: Vec::new() });
				if !warning.markers.is_empty() && warn_pose_unchanged(warning.last_pose, pose) {
					continue;
				}
				warning.last_pose = pose;
				for index in 0..parade.blast_count {
					let position = ground.blast_position(
						parade,
						pose.origin,
						pose.rotation * Vec3::Z,
						index,
						event.owner,
					) - Vec3::Y * parade.blast_height;
					if let Some(marker) = warning.markers.get(usize::from(index)) {
						if let Ok(mut transform) = transforms.get_mut(*marker) {
							*transform = GodBeamAssets::warning_transform(position, diameter);
						}
					} else {
						let marker = assets.spawn_warning(&mut commands, position, diameter);
						commands.entity(marker).insert((
							Name::new("vfx-parade-warning"),
							AttackPresentationBinding {
								instance: event.instance,
								kind: AttackPresentationBindingKind::Telegraph,
							},
						));
						warning.markers.push(marker);
					}
				}
			}
			AttackPresentationKind::Telegraph { phase: PresentationPhase::Despawned, .. }
			| AttackPresentationKind::Ended { .. } => {
				if let Some(warning) = bindings.parade_warning.remove(&event.instance) {
					for marker in warning.markers {
						commands.entity(marker).try_despawn();
					}
				}
			}
			_ => {}
		}
	}
}

fn warn_pose_unchanged(last: attacks::HazardPose, current: attacks::HazardPose) -> bool {
	last.origin.distance_squared(current.origin) < 0.0025
		&& last.rotation.dot(current.rotation).abs() > 0.9999
}

fn consume_sonic_wave(
	mut cues: MessageReader<SonicWaveVfxCue>,
	assets: Res<SoundwaveAssets>,
	library: Option<Res<VfxLibrary>>,
	mut bindings: ResMut<DrivenBindings>,
	mut transforms: Query<&mut Transform>,
	mut materials: ResMut<Assets<SoundwaveMaterial>>,
	handles: Query<&MeshMaterial3d<SoundwaveMaterial>>,
	mut properties: Query<&mut EffectProperties>,
	mut commands: Commands,
) {
	let (Some(mesh), Some(wake)) = (assets.ring.as_ref(), assets.wake.as_ref()) else {
		return;
	};
	for cue in cues.read() {
		match (&cue.kind, cue.phase) {
			(
				SonicWaveVfxKind::Follow(wave),
				PresentationPhase::Spawned | PresentationPhase::Updated,
			) => {
				follow_wave(
					&mut commands,
					&mut bindings,
					&mut transforms,
					&mut materials,
					&handles,
					&mut properties,
					library.as_deref(),
					mesh,
					wake,
					cue.instance,
					cue.hazard_index,
					*wave,
				);
			}
			(SonicWaveVfxKind::Despawn, _) | (_, PresentationPhase::Despawned) => {
				bindings.rings.retain(|(instance, _), ring| {
					if *instance == cue.instance {
						commands.entity(ring.ring).try_despawn();
						commands.entity(ring.wake).try_despawn();
						commands.entity(ring.trail).try_despawn();
						false
					} else {
						true
					}
				});
				if let Some(root) = bindings.sonic_root.remove(&cue.instance) {
					commands.entity(root).try_despawn();
				}
			}
			_ => {}
		}
	}
}

fn follow_wave(
	commands: &mut Commands,
	bindings: &mut DrivenBindings,
	transforms: &mut Query<&mut Transform>,
	materials: &mut Assets<SoundwaveMaterial>,
	handles: &Query<&MeshMaterial3d<SoundwaveMaterial>>,
	properties: &mut Query<&mut EffectProperties>,
	library: Option<&VfxLibrary>,
	mesh: &Handle<Mesh>,
	wake_mesh: &Handle<Mesh>,
	instance: AttackInstanceId,
	hazard_index: usize,
	wave: WavefrontPresentation,
) {
	let key = (instance, wave.wave_index);
	let transform = soundwave_transform(wave.position, wave.direction, wave.radius, wave.thickness);
	let wake_transform =
		soundwave_wake_transform(wave.position, wave.direction, wave.radius, wave.thickness);
	let trail_transform = soundwave_trail_transform(wave.position, wave.direction, wave.radius);
	if let Some(ring) = bindings.rings.get(&key) {
		if let Ok(mut tf) = transforms.get_mut(ring.ring) {
			*tf = transform;
		}
		if let Ok(mut tf) = transforms.get_mut(ring.wake) {
			*tf = wake_transform;
		}
		if let Ok(mut tf) = transforms.get_mut(ring.trail) {
			*tf = trail_transform;
		}
		if let Ok(handle) = handles.get(ring.ring) {
			if let Some(mut material) = materials.get_mut(&handle.0) {
				follow_soundwave_material(&mut material, wave);
			}
		}
		fade_trail_entity(properties, ring.wisps, wave.trailing_fade());
		fade_trail_entity(properties, ring.streaks, wave.trailing_fade().max(0.32));
		return;
	}
	let mut material = SoundwaveMaterial::new(
		wave.position,
		wave.direction,
		wave.radius,
		wave.thickness,
		Color::srgb(0.72, 0.88, 1.0),
		1.2,
	);
	follow_soundwave_material(&mut material, wave);
	let material = materials.add(material);
	let binding = AttackPresentationBinding {
		instance,
		kind: AttackPresentationBindingKind::Hazard { index: hazard_index, wave: wave.wave_index },
	};
	let ring = commands
		.spawn((
			Name::new("vfx-soundwave-bray"),
			Mesh3d(mesh.clone()),
			MeshMaterial3d(material.clone()),
			transform,
			// Torus and ribbon meshes read as filled ovals from the player.
			// Keep the entities for live uniforms / heading tests; draw particles.
			Visibility::Hidden,
			binding,
		))
		.id();
	let wake = commands
		.spawn((
			Name::new("vfx-soundwave-bray-wake"),
			Mesh3d(wake_mesh.clone()),
			MeshMaterial3d(material),
			wake_transform,
			Visibility::Hidden,
			binding,
		))
		.id();
	let trail = commands
		.spawn((
			Name::new("vfx-soundwave-bray-trail"),
			trail_transform,
			Visibility::Inherited,
			binding,
		))
		.id();
	let (wisps, streaks) = attach_soundwave_trail(
		commands,
		trail,
		library.and_then(|lib| lib.soundwave.wisps.as_ref()),
		library.and_then(|lib| lib.soundwave.streaks.as_ref()),
	);
	bindings.rings.insert(key, SoundwaveRing { ring, wake, trail, wisps, streaks });
}

fn fade_trail_entity(properties: &mut Query<&mut EffectProperties>, entity: Entity, fade: f32) {
	if let Ok(mut props) = properties.get_mut(entity) {
		fade_trail(&mut props, fade);
	}
}

fn follow_soundwave_material(material: &mut SoundwaveMaterial, wave: WavefrontPresentation) {
	material.follow(wave.position, wave.direction, wave.radius, wave.thickness);
	material.set_age(wave.travel_age());
	material.set_fade(wave.trailing_fade());
}
