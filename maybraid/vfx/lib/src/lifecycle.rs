//! Emitter readiness, instance clocks, animation, and cleanup.

use bevy::prelude::*;
use bevy_hanabi::prelude::{CompiledParticleEffect, EffectSpawner, EffectSystems, SpawnerSettings};

use crate::membership::{VfxInstanceMembers, VfxMemberOf};
use crate::parts::flipbook_card::{resolve_flipbooks, tick_dust};
use crate::parts::lobe::{stamp_lobe_materials, tick_lobes};
use crate::parts::particle::sync_particle_scale;
use crate::parts::soundwave::{
	stamp_soundwave_materials, sync_soundwave_placement, tick_soundwaves,
};
use crate::spawn::{
	realize_layer, VfxEmitter, VfxEmitterArmed, VfxEmitterBurst, VfxFlash, VfxInstance,
	VfxLayerLife, VfxPendingLayers,
};

/// Mark GPU-ready emitters. Burst is deferred to [`gate_vfx_instances`].
pub fn arm_vfx_emitters(
	mut commands: Commands,
	emitters: Query<
		(Entity, &CompiledParticleEffect),
		(With<VfxEmitter>, Without<VfxEmitterArmed>),
	>,
) {
	for (entity, compiled) in &emitters {
		if compiled.is_ready() {
			commands.entity(entity).insert(VfxEmitterArmed);
		}
	}
}

/// Common start: once every immediate emitter is ready, burst and release the clocks.
/// Already-armed instances also burst late layers as they become ready.
pub fn gate_vfx_instances(
	mut commands: Commands,
	emitters: Query<(&VfxEmitter, Has<VfxEmitterArmed>, Has<VfxEmitterBurst>)>,
	mut spawners: Query<Option<&mut EffectSpawner>, With<VfxEmitter>>,
	mut instances: Query<(Entity, &mut VfxInstance, &VfxInstanceMembers)>,
	asset_layers: Query<&VfxLayerLife>,
) {
	for (_entity, mut instance, members) in &mut instances {
		if !instance.armed {
			if !members.emitters_ready(&emitters)
				|| members.iter().any(|entity| {
					asset_layers.get(entity).is_ok_and(|life| life.waiting_for_emitter)
				}) {
				continue;
			}
			instance.armed = true;
			instance.age = 0.0;
		}
		burst_instance_emitters(members, &emitters, &mut spawners, &mut commands);
	}
}

pub fn tick_vfx_instances(
	mut commands: Commands,
	time: Res<Time>,
	lives: Query<&VfxLayerLife>,
	mut instances: Query<(Entity, &mut VfxInstance, &mut VfxPendingLayers, &VfxInstanceMembers)>,
) {
	let dt = time.delta_secs();
	for (entity, mut instance, mut pending, members) in &mut instances {
		if !instance.armed {
			continue;
		}
		instance.age += dt * instance.playback;
		let spawn = pending.spawn.clone();
		let mut remain = Vec::new();
		let mut realized = false;
		for (index, layer) in pending.layers.drain(..) {
			if instance.age + 1e-4 >= layer.delay {
				realized = true;
				let actual_start = instance.age;
				instance.duration = instance.duration.max(actual_start + layer.part_lifetime());
				realize_layer(&mut commands, entity, index, &layer, &spawn);
			} else {
				remain.push((index, layer));
			}
		}
		pending.layers = remain;
		if !realized && pending.layers.is_empty() && members.layers_finished(&lives) {
			if instance.age >= instance.duration {
				commands.entity(entity).try_despawn();
			}
		}
	}
}

pub fn tick_vfx_flashes(
	mut commands: Commands,
	time: Res<Time>,
	instances: Query<&VfxInstance>,
	mut flashes: Query<(
		Entity,
		&VfxMemberOf,
		&mut VfxFlash,
		&mut PointLight,
		Option<&mut VfxLayerLife>,
	)>,
) {
	let dt = time.delta_secs();
	for (entity, member, mut flash, mut light, life) in &mut flashes {
		if !member.instance_armed(&instances) {
			light.intensity = 0.0;
			continue;
		}
		flash.age += dt * flash.playback;
		if let Some(mut life) = life {
			life.age = flash.age;
		}
		let t = if flash.fade > 1e-4 { (flash.age / flash.fade).clamp(0.0, 1.0) } else { 1.0 };
		light.intensity = flash.peak * (1.0 - t);
		if t >= 1.0 {
			commands.entity(entity).try_despawn();
		}
	}
}

pub fn tick_vfx_layer_lives(
	time: Res<Time>,
	armed: Query<Has<VfxEmitterArmed>, With<VfxEmitter>>,
	mut lives: Query<(Entity, &mut VfxLayerLife), With<VfxEmitter>>,
) {
	let dt = time.delta_secs();
	for (entity, mut life) in &mut lives {
		if life.waiting_for_emitter {
			if armed.get(entity).ok() != Some(true) {
				continue;
			}
			life.waiting_for_emitter = false;
			life.age = 0.0;
		}
		life.age += dt * life.playback;
	}
}

/// Point-light range is world-space; Bevy does not scale it with the entity.
pub fn sync_flash_range(mut flashes: Query<(&GlobalTransform, &VfxFlash, &mut PointLight)>) {
	for (transform, flash, mut light) in &mut flashes {
		light.range = flash.range * crate::spawn::visual_scale(transform);
	}
}

pub fn vfx_lifecycle_plugin(app: &mut App) {
	app.add_systems(
		PostUpdate,
		(
			sync_particle_scale.after(EffectSystems::UpdatePropertiesFromAsset),
			sync_flash_range
				.before(bevy::light::SimulationLightSystems::UpdateBounds)
				.before(bevy::light::SimulationLightSystems::AssignLightsToClusters),
			sync_soundwave_placement,
		)
			.after(bevy::transform::TransformSystems::Propagate),
	);
	app.add_systems(
		PostUpdate,
		(arm_vfx_emitters, gate_vfx_instances)
			.chain()
			.before(EffectSystems::TickSpawners),
	)
	.add_systems(
		Update,
		(
			stamp_lobe_materials,
			stamp_soundwave_materials,
			resolve_flipbooks,
			crate::parts::lobe::resolve_meshes,
			crate::parts::particle::burst::resolve_bursts,
			tick_dust,
			crate::parts::volume_flipbook::resolve_volumes,
			crate::parts::volume_flipbook::tick_volumes,
			tick_vfx_instances,
			tick_vfx_flashes,
			tick_lobes,
			tick_soundwaves,
			tick_vfx_layer_lives,
		)
			.chain(),
	);
}

fn burst_instance_emitters(
	members: &VfxInstanceMembers,
	emitters: &Query<(&VfxEmitter, Has<VfxEmitterArmed>, Has<VfxEmitterBurst>)>,
	spawners: &mut Query<Option<&mut EffectSpawner>, With<VfxEmitter>>,
	commands: &mut Commands,
) {
	for member in members.iter() {
		let Ok((emitter, armed, burst)) = emitters.get(member) else {
			continue;
		};
		if !armed || burst {
			continue;
		}
		let settings = SpawnerSettings::once(emitter.count.into());
		if let Ok(Some(mut spawner)) = spawners.get_mut(member) {
			spawner.settings = settings;
			spawner.reset();
			spawner.active = true;
		} else {
			commands.entity(member).insert(EffectSpawner::new(&settings));
		}
		commands.entity(member).insert(VfxEmitterBurst);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::membership::{VfxInstanceMembers, VfxMemberOf};

	fn spawn_instance(world: &mut World) -> Entity {
		world
			.spawn((
				VfxInstance {
					name: "test".into(),
					age: 0.0,
					duration: 1.0,
					playback: 1.0,
					seed: 0,
					armed: false,
				},
				VfxPendingLayers { layers: Vec::new(), spawn: Default::default() },
			))
			.id()
	}

	#[test]
	fn deep_member_respects_instance_armed() -> Result<(), String> {
		let mut world = World::new();
		let root = spawn_instance(&mut world);
		let mid = world.spawn(ChildOf(root)).id();
		world.spawn((ChildOf(mid), VfxMemberOf(root)));
		world.flush();

		let deep = world
			.query_filtered::<Entity, With<VfxMemberOf>>()
			.single(&world)
			.map_err(|_| "missing deep member")?;
		let member = world.get::<VfxMemberOf>(deep).ok_or("missing VfxMemberOf")?;
		assert!(
			!member.instance_armed_in_world(&world),
			"disarmed instance should gate deep member"
		);

		world.entity_mut(root).get_mut::<VfxInstance>().ok_or("missing instance")?.armed = true;
		let member = world.get::<VfxMemberOf>(deep).ok_or("missing VfxMemberOf")?;
		assert!(
			member.instance_armed_in_world(&world),
			"armed instance should release deep member"
		);
		Ok(())
	}

	#[test]
	fn membership_emitters_ready_ignores_depth() -> Result<(), String> {
		let mut world = World::new();
		let root = spawn_instance(&mut world);
		let mid = world.spawn(ChildOf(root)).id();
		world.spawn((ChildOf(mid), VfxMemberOf(root), VfxEmitter { count: 1.0 }));
		world.flush();

		let members =
			world.get::<VfxInstanceMembers>(root).ok_or("root missing VfxInstanceMembers")?;
		assert!(!members.emitters_ready_in_world(&world), "unarmed emitter should block readiness");

		let emitter = members.iter().next().ok_or("missing nested emitter")?;
		world.entity_mut(emitter).insert(VfxEmitterArmed);
		let members =
			world.get::<VfxInstanceMembers>(root).ok_or("root missing VfxInstanceMembers")?;
		assert!(
			members.emitters_ready_in_world(&world),
			"armed nested emitter should satisfy readiness"
		);
		Ok(())
	}

	#[test]
	fn membership_layers_finished_ignores_depth() -> Result<(), String> {
		let mut world = World::new();
		let root = spawn_instance(&mut world);
		let cluster = world.spawn((ChildOf(root), VfxMemberOf(root))).id();
		world.spawn((
			ChildOf(cluster),
			VfxMemberOf(root),
			VfxLayerLife { age: 0.5, duration: 0.5, playback: 1.0, waiting_for_emitter: false },
		));
		world.spawn((
			ChildOf(cluster),
			VfxMemberOf(root),
			VfxLayerLife { age: 0.2, duration: 0.5, playback: 1.0, waiting_for_emitter: false },
		));
		world.flush();

		let members =
			world.get::<VfxInstanceMembers>(root).ok_or("root missing VfxInstanceMembers")?;
		assert!(
			!members.layers_finished_in_world(&world),
			"unfinished deep lobe should block cleanup"
		);

		for member in members.iter().collect::<Vec<_>>() {
			let Some(life) = world.get::<VfxLayerLife>(member).cloned() else {
				continue;
			};
			world.entity_mut(member).insert(VfxLayerLife { age: life.duration, ..life });
		}
		let members =
			world.get::<VfxInstanceMembers>(root).ok_or("root missing VfxInstanceMembers")?;
		assert!(
			members.layers_finished_in_world(&world),
			"finished deep lobes should allow cleanup"
		);
		Ok(())
	}
}
