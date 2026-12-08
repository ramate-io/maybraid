//! Emitter readiness, instance clocks, animation, and cleanup.

use bevy::prelude::*;
use bevy_hanabi::prelude::{
	CompiledParticleEffect, EffectSpawner, EffectSystems, ParticleEffect, SpawnerSettings,
};

use crate::membership::{VfxInstanceMembers, VfxMemberOf};
use crate::parts::flipbook_card::{resolve_flipbooks, tick_dust};
use crate::parts::lobe::{stamp_lobe_materials, tick_lobes};
use crate::parts::particle::sync_particle_scale;
use crate::parts::soundwave::{
	stamp_soundwave_materials, sync_soundwave_placement, tick_soundwaves,
};
use crate::spawn::{
	VfxEmitter, VfxEmitterArmed, VfxEmitterBurst, VfxFlash, VfxInstance, VfxLayerLife,
	VfxPendingLayers, realize_layer,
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
	mut particle_effects: Query<&mut ParticleEffect, With<VfxEmitter>>,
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
		burst_instance_emitters(
			members,
			&emitters,
			&mut spawners,
			&mut particle_effects,
			&mut commands,
		);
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
			.before(EffectSystems::TickSpawners)
			.before(EffectSystems::CompileEffects),
	)
	.add_systems(
		Update,
		(
			crate::parts::lobe::resolve_meshes,
			stamp_lobe_materials,
			stamp_soundwave_materials,
			resolve_flipbooks,
			crate::parts::particle::burst::resolve_bursts,
			tick_dust,
			crate::parts::volume_flipbook::resolve_volumes,
			crate::parts::volume_flipbook::tick_volumes,
			crate::parts::lobe::tick_static_meshes,
			crate::parts::lobe::sync_mesh_dissolve,
			tick_vfx_instances,
			tick_vfx_flashes,
			tick_lobes,
			tick_soundwaves,
			tick_vfx_layer_lives,
			crate::motion::apply_layer_motion,
		)
			.chain(),
	);
}

fn burst_instance_emitters(
	members: &VfxInstanceMembers,
	emitters: &Query<(&VfxEmitter, Has<VfxEmitterArmed>, Has<VfxEmitterBurst>)>,
	spawners: &mut Query<Option<&mut EffectSpawner>, With<VfxEmitter>>,
	particle_effects: &mut Query<&mut ParticleEffect, With<VfxEmitter>>,
	commands: &mut Commands,
) {
	for member in members.iter() {
		let Ok((emitter, armed, burst)) = emitters.get(member) else {
			continue;
		};
		if !armed || burst {
			continue;
		}
		// Hanabi advances its private compiled PRNG every frame, even while other
		// layers hold this instance at the readiness gate. Its supported change
		// path reloads the configured seed; do this once, before CompileEffects,
		// on the same frame the burst is released. Cached shader handles are reused.
		if let Ok(mut effect) = particle_effects.get_mut(member) {
			if effect.prng_seed.is_some() {
				effect.set_changed();
			}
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

	#[derive(Resource, Default)]
	struct SeedResets(Vec<u32>);

	fn observe_compile_changes(
		effects: Query<Ref<ParticleEffect>, With<VfxEmitterBurst>>,
		mut resets: ResMut<SeedResets>,
	) {
		for effect in &effects {
			if effect.is_changed() {
				if let Some(seed) = effect.prng_seed {
					resets.0.push(seed);
				}
			}
		}
	}

	#[test]
	fn seeded_emitter_restarts_at_actual_burst_after_variable_readiness_wait() -> Result<(), String>
	{
		for wait_frames in [1, 5, 50] {
			let mut app = App::new();
			app.add_plugins(MinimalPlugins)
				.init_resource::<SeedResets>()
				.add_systems(PostUpdate, gate_vfx_instances.before(EffectSystems::CompileEffects))
				.add_systems(
					PostUpdate,
					observe_compile_changes.in_set(EffectSystems::CompileEffects),
				);
			let root = spawn_instance(app.world_mut());
			let blocker = app
				.world_mut()
				.spawn((
					ChildOf(root),
					VfxMemberOf(root),
					VfxLayerLife { age: 0., duration: 1., playback: 1., waiting_for_emitter: true },
				))
				.id();
			app.world_mut().spawn((
				ChildOf(root),
				VfxMemberOf(root),
				VfxEmitter { count: 4. },
				VfxEmitterArmed,
				ParticleEffect { prng_seed: Some(12345), ..default() },
			));
			for _ in 0..wait_frames {
				app.update();
			}
			assert!(app.world().resource::<SeedResets>().0.is_empty());
			app.world_mut()
				.get_mut::<VfxLayerLife>(blocker)
				.ok_or("missing blocker")?
				.waiting_for_emitter = false;
			app.update();
			// A changed ParticleEffect is Hanabi's public route to reset the private
			// compiled PRNG, and must be visible to CompileEffects on burst frame.
			assert_eq!(app.world().resource::<SeedResets>().0, vec![12345]);
			app.update();
			app.update();
			assert_eq!(app.world().resource::<SeedResets>().0, vec![12345]);
		}
		Ok(())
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
