//! Mesh-lobe primitive: sampled variation, age-driven transforms, and spawn.

mod material;

pub use material::{LobeMaterial, LobeMaterialPlugin};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::composition::{LobeKind, LobeSpec, MeshMotion, MeshPart, MeshSurface};
use crate::compositions::landing_lobes::motion::Puff;
use crate::membership::VfxMemberOf;
use crate::seed::{self, signed_salted, stream};
use crate::spawn::{VfxInstance, VfxLayerLife, VfxSpawn};
use crate::{LandingMotion, ToonDissolveMaterial};

/// Low-poly icosphere with vertex colors holding object-space positions.
pub fn rounded_lobe_mesh() -> Mesh {
	let mut mesh = Sphere::new(0.5).mesh().ico(2).expect("lobe icosphere");
	let Some(positions) = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3())
	else {
		return mesh;
	};
	let colors: Vec<[f32; 4]> = positions.iter().map(|p| [p[0], p[1], p[2], 1.0]).collect();
	mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
	mesh
}

impl MeshPart {
	pub(crate) fn spawn(
		&self,
		commands: &mut Commands,
		parent: Entity,
		transform: Transform,
		spawn: &VfxSpawn,
	) -> Entity {
		let cluster = commands
			.spawn((
				Name::new(format!("vfx-layer-{}", self.name)),
				ChildOf(parent),
				VfxMemberOf(parent),
				transform,
				Visibility::Inherited,
				NotShadowCaster,
			))
			.id();
		commands.entity(cluster).insert((
			VfxPendingMesh {
				part: self.clone(),
				spawn: spawn.clone(),
				handle: None,
				dependencies: Vec::new(),
			},
			VfxLayerLife {
				age: 0.0,
				duration: self.duration,
				playback: spawn.clamped_playback(),
				waiting_for_emitter: true,
			},
		));
		cluster
	}
}

/// Waiting layer host; descendants are allocated only after geometry is available.
#[derive(Component)]
pub struct VfxPendingMesh {
	pub part: MeshPart,
	spawn: VfxSpawn,
	handle: Option<Handle<Mesh>>,
	dependencies: Vec<(crate::MeshRef, Handle<Mesh>)>,
}

impl MeshPart {
	fn spawn_lobes(
		&self,
		commands: &mut Commands,
		cluster: Entity,
		parent: Entity,
		mesh: &Handle<Mesh>,
		spawn: &VfxSpawn,
	) {
		match &self.motion {
			MeshMotion::Lobes => {
				let layer_id = seed_layer(self.kind);
				for (index, spec) in self.lobes.iter().copied().enumerate() {
					let spec = vary_lobe(spec, spawn.resolved_seed(), layer_id, index as u32);
					let seed = seed::stream(spawn.resolved_seed(), layer_id, index as u32);
					self.spawn_body(
						commands,
						cluster,
						parent,
						mesh,
						spawn,
						LobeAnimation::Expansion(spec),
						seed as u32,
						spec.duration,
						index as u32,
						seed::unit(seed),
					);
				}
			}
			MeshMotion::Landing { config, variant, .. } => {
				let config = config.resolved();
				for puff in config
					.sample(spawn.resolved_seed())
					.into_iter()
					.filter(|p| p.variant == *variant)
				{
					let duration = config.lifetime(&puff);
					let seed = puff.seed;
					let id = puff.id;
					self.spawn_body(
						commands,
						cluster,
						parent,
						mesh,
						spawn,
						LobeAnimation::Landing { puff, config: config.clone() },
						seed,
						duration,
						id,
						seed as f32 / u32::MAX as f32,
					);
				}
			}
		}
	}

	fn spawn_body(
		&self,
		commands: &mut Commands,
		cluster: Entity,
		parent: Entity,
		mesh: &Handle<Mesh>,
		spawn: &VfxSpawn,
		motion: LobeAnimation,
		seed: u32,
		duration: f32,
		index: u32,
		lobe_seed: f32,
	) {
		let transform = motion.state(0.0).map(|s| s.0).unwrap_or_default();
		let mut entity = commands.spawn((
			Name::new(format!("vfx-lobe-{}-{index}", self.name)),
			ChildOf(cluster),
			VfxMemberOf(parent),
			Mesh3d(mesh.clone()),
			transform,
			Visibility::Hidden,
			VfxLobe { age: 0.0, motion, playback: spawn.clamped_playback() },
			VfxLayerLife {
				age: 0.0,
				duration,
				playback: spawn.clamped_playback(),
				waiting_for_emitter: false,
			},
			NotShadowCaster,
		));
		match &self.surface {
			MeshSurface::Explosion => {
				entity.insert(LobeMaterialSlot(LobeMaterial::new(
					self.kind,
					duration,
					lobe_seed,
					&spawn.palette(),
					spawn.tint_or_white(),
					spawn.clamped_intensity(),
				)));
			}
			MeshSurface::Toon(style) => {
				entity
					.insert(ToonMaterialSlot(ToonDissolveMaterial::from_spawn(style, seed, spawn)));
			}
		}
	}
}

pub(crate) fn resolve_meshes(
	mut commands: Commands,
	server: Res<AssetServer>,
	meshes: Res<Assets<Mesh>>,
	instances: Query<&VfxInstance>,
	mut failures: MessageWriter<crate::VfxLoadFailure>,
	mut pending: Query<(Entity, &mut VfxPendingMesh, &VfxMemberOf, Option<&crate::VfxLayerInfo>)>,
) {
	let mut failed_roots = std::collections::HashSet::new();
	for (entity, mut pending, member, info) in &mut pending {
		if pending.handle.is_none() {
			pending.handle = Some(pending.part.mesh.load(&server));
			if let MeshMotion::Landing { meshes, .. } = &pending.part.motion {
				pending.dependencies = meshes
					.iter()
					.filter(|reference| *reference != &pending.part.mesh)
					.map(|reference| (reference.clone(), reference.load(&server)))
					.collect();
			}
		}
		let Some(handle) = pending.handle.as_ref() else { continue };
		let mut ready = true;
		let mut error = None;
		for (reference, dependency) in std::iter::once((&pending.part.mesh, handle))
			.chain(pending.dependencies.iter().map(|(reference, handle)| (reference, handle)))
		{
			let failure = match server.get_load_states(dependency.id()) {
				Some((bevy::asset::LoadState::Failed(error), _, _)) => Some(error.to_string()),
				Some((_, _, bevy::asset::RecursiveDependencyLoadState::Failed(error))) => {
					Some(error.to_string())
				}
				_ => None,
			};
			if let Some(failure) = failure {
				error = Some((reference.label(), failure));
				break;
			}
			ready &= meshes.contains(dependency.id());
		}
		if let Some((path, error)) = error {
			failures.write(crate::VfxLoadFailure {
				root: member.root(),
				effect: instances.get(member.root()).map(|i| i.name.clone()).unwrap_or_default(),
				layer: info
					.map(|i| format!("{} ({})", i.index, i.label))
					.unwrap_or_else(|| pending.part.name.clone()),
				path,
				error,
			});
			failed_roots.insert(member.root());
			continue;
		}
		if !ready {
			continue;
		}
		pending
			.part
			.spawn_lobes(&mut commands, entity, member.root(), handle, &pending.spawn);
		commands.entity(entity).remove::<(VfxPendingMesh, VfxLayerLife)>();
	}
	// All sibling creation commands must precede root cancellation.
	for root in failed_roots {
		commands.entity(root).try_despawn();
	}
}

fn seed_layer(kind: LobeKind) -> u32 {
	match kind {
		LobeKind::Fire => seed::LAYER_FIRE,
		LobeKind::Smoke => seed::LAYER_SMOKE,
		LobeKind::Flash => seed::LAYER_FLASH,
	}
}

/// Fast initial swell, slower later motion. Shared so lobes read as one blast.
pub fn expand_amount(age: f32, duration: f32) -> f32 {
	let t = if duration > 1e-4 { (age / duration).clamp(0.0, 1.0) } else { 1.0 };
	1.0 - (1.0 - t).powf(2.35)
}

/// Modest per-instance offsets. Call once at spawn and store the result.
pub fn vary_lobe(spec: LobeSpec, seed: u64, layer: u32, index: u32) -> LobeSpec {
	let s = stream(seed, layer, index);
	LobeSpec {
		offset: spec.offset
			+ Vec3::new(signed_salted(s, 1), signed_salted(s, 2), signed_salted(s, 3)) * 0.04,
		scale: spec.scale * (1.0 + signed_salted(s, 4) * 0.12),
		euler: spec.euler
			+ Vec3::new(signed_salted(s, 5), signed_salted(s, 6), signed_salted(s, 7)) * 0.22,
		expand: spec.expand * (1.0 + signed_salted(s, 8) * 0.08),
		rise: spec.rise * (1.0 + signed_salted(s, 9) * 0.12),
		roll: spec.roll * (1.0 + signed_salted(s, 10) * 0.15),
		duration: (spec.duration * (1.0 + signed_salted(s, 11) * 0.05)).max(0.05),
	}
}

pub fn lobe_transform(spec: &LobeSpec, age: f32) -> Transform {
	let expand = expand_amount(age, spec.duration);
	let rest = Quat::from_euler(EulerRot::YXZ, spec.euler.y, spec.euler.x, spec.euler.z);
	let spin = Quat::from_axis_angle(rest * Vec3::X, spec.roll * expand);
	let stretch = Vec3::new(1.0, 1.0 + expand * 0.18, 1.0);
	Transform {
		translation: spec.offset * (1.0 + expand * 0.38) + Vec3::Y * spec.rise * expand,
		rotation: spin * rest,
		scale: spec.scale * stretch * (1.0 + spec.expand * expand),
	}
}

/// Sampled motion belongs to each body; assets and authored configuration remain immutable.
#[derive(Debug)]
enum LobeAnimation {
	Expansion(LobeSpec),
	Landing { puff: Puff, config: LandingMotion },
}
impl LobeAnimation {
	fn state(&self, age: f64) -> Option<(Transform, Option<f32>)> {
		match self {
			Self::Expansion(spec) => Some((lobe_transform(spec, age as f32), None)),
			Self::Landing { puff, config } => {
				config.state(puff, age).map(|state| (state.transform, Some(state.threshold)))
			}
		}
	}
}

/// One animated mesh body. Its clock only starts after the shared readiness gate.
#[derive(Component, Debug)]
pub struct VfxLobe {
	pub age: f64,
	motion: LobeAnimation,
	pub playback: f32,
}

#[derive(Component)]
pub struct ToonMaterialSlot(pub ToonDissolveMaterial);

/// Temporary holder so [`stamp_lobe_materials`] can add the asset after spawn.
#[derive(Component)]
pub struct LobeMaterialSlot(pub LobeMaterial);

pub fn stamp_lobe_materials(
	mut commands: Commands,
	mut materials: ResMut<Assets<LobeMaterial>>,
	mut toon_materials: ResMut<Assets<ToonDissolveMaterial>>,
	toon_pending: Query<(Entity, &ToonMaterialSlot)>,
	pending: Query<(Entity, &LobeMaterialSlot)>,
) {
	for (entity, slot) in &pending {
		let handle = materials.add(slot.0.clone());
		commands
			.entity(entity)
			.insert(MeshMaterial3d(handle))
			.remove::<LobeMaterialSlot>();
	}
	for (entity, slot) in &toon_pending {
		let handle = toon_materials.add(slot.0.clone());
		commands
			.entity(entity)
			.insert(MeshMaterial3d(handle))
			.remove::<ToonMaterialSlot>();
	}
}

pub(crate) fn tick_lobes(
	time: Res<Time>,
	instances: Query<&VfxInstance>,
	mut materials: ResMut<Assets<LobeMaterial>>,
	mut toon_materials: ResMut<Assets<ToonDissolveMaterial>>,
	mut lobes: Query<(
		Entity,
		&VfxMemberOf,
		&mut VfxLobe,
		&mut Transform,
		&mut Visibility,
		Option<&MeshMaterial3d<LobeMaterial>>,
		Option<&MeshMaterial3d<ToonDissolveMaterial>>,
		Option<&mut VfxLayerLife>,
	)>,
) {
	let dt = time.delta_secs();
	for (_entity, member, mut lobe, mut transform, mut visibility, material, toon_material, life) in
		&mut lobes
	{
		if !member.instance_armed(&instances) {
			*visibility = Visibility::Hidden;
			continue;
		}
		lobe.age += (dt * lobe.playback) as f64;
		if let Some(mut life) = life {
			life.age = lobe.age as f32;
		}
		let Some((pose, cutoff)) = lobe.motion.state(lobe.age) else {
			*visibility = Visibility::Hidden;
			continue;
		};
		*visibility = Visibility::Inherited;
		*transform = pose;
		if let (Some(handle), Some(cutoff)) = (toon_material, cutoff) {
			if let Some(mut material) = toon_materials.get_mut(&handle.0) {
				material.set_cutoff(cutoff);
			}
		}
		if let Some(handle) = material {
			if let Some(mut material) = materials.get_mut(&handle.0) {
				material.set_age(lobe.age as f32);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn expansion_is_fast_then_slow() {
		assert!(expand_amount(0.1, 1.0) > 0.2);
		assert!(expand_amount(0.1, 1.0) < expand_amount(0.5, 1.0));
		assert!((expand_amount(1.0, 1.0) - 1.0).abs() < 1e-4);
	}

	#[test]
	fn variation_is_stored_and_seed_stable() {
		let authored = LobeSpec::new(Vec3::ZERO, Vec3::new(0.7, 0.4, 0.5))
			.with_euler(Vec3::new(0.2, 0.4, -0.1))
			.with_expand(0.8)
			.with_rise(0.2)
			.with_roll(1.4)
			.with_duration(1.0);
		let a = vary_lobe(authored, 11, crate::seed::LAYER_FIRE, 0);
		let b = vary_lobe(authored, 11, crate::seed::LAYER_FIRE, 0);
		let c = vary_lobe(authored, 12, crate::seed::LAYER_FIRE, 0);
		assert_eq!(a.offset, b.offset);
		assert!(a.offset.distance(c.offset) > 1e-5);
		assert!((a.duration - authored.duration).abs() < 0.08);
	}

	#[test]
	fn lobes_rotate_as_they_expand() {
		let spec = LobeSpec::new(Vec3::ZERO, Vec3::new(0.7, 0.4, 0.5))
			.with_euler(Vec3::new(0.2, 0.4, -0.1))
			.with_expand(0.8)
			.with_rise(0.2)
			.with_roll(1.4)
			.with_duration(1.0);
		let early = lobe_transform(&spec, 0.05);
		let late = lobe_transform(&spec, 0.8);
		assert!(early.rotation.angle_between(late.rotation) > 0.2);
		assert!((early.scale.x - early.scale.y).abs() > 0.05);
	}
}

#[cfg(test)]
mod deferred_tests {
	use crate::parts::lobe::{VfxLobe, VfxPendingMesh, resolve_meshes};
	use crate::{
		EffectDefinition, EffectLayer, LobeKind, LobeSpec, MeshPart, MeshRef, VfxInstance,
		VfxLoadFailure, VfxSpawn,
	};
	use bevy::prelude::*;

	fn app() -> App {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, AssetPlugin::default()))
			.init_asset::<Mesh>()
			.add_message::<VfxLoadFailure>()
			.add_systems(Update, resolve_meshes)
			.add_systems(PostUpdate, crate::lifecycle::gate_vfx_instances);
		app
	}

	#[test]
	fn waits_for_geometry_before_arming_and_shares_loaded_handle()
	-> Result<(), Box<dyn std::error::Error>> {
		let mut app = app();
		let handle = app.world_mut().resource_mut::<Assets<Mesh>>().reserve_handle();
		let mesh = MeshPart::duration_from_lobes(
			"deferred",
			handle.clone(),
			LobeKind::Smoke,
			vec![LobeSpec::new(Vec3::ZERO, Vec3::ONE)],
		);
		let definition = EffectDefinition::new("deferred", [EffectLayer::mesh(mesh)]);
		let root =
			crate::spawn_vfx(&mut app.world_mut().commands(), &definition, VfxSpawn::default());
		app.world_mut().flush();
		app.update();
		assert!(!app.world().get::<VfxInstance>(root).ok_or("root missing")?.armed);
		assert_eq!(app.world_mut().query::<&VfxLobe>().iter(app.world()).count(), 0);
		app.world_mut()
			.resource_mut::<Assets<Mesh>>()
			.insert(handle.id(), Sphere::new(0.5).mesh().uv(8, 8))?;
		app.update();
		assert!(app.world().get::<VfxInstance>(root).ok_or("root missing")?.armed);
		let mesh =
			app.world_mut().query_filtered::<&Mesh3d, With<VfxLobe>>().single(app.world())?;
		assert_eq!(mesh.0, handle);
		Ok(())
	}

	#[derive(bevy::reflect::TypePath)]
	struct FailingMeshLoader;
	impl bevy::asset::AssetLoader for FailingMeshLoader {
		type Asset = Mesh;
		type Settings = ();
		type Error = std::io::Error;
		async fn load(
			&self,
			_: &mut dyn bevy::asset::io::Reader,
			_: &(),
			_: &mut bevy::asset::LoadContext<'_>,
		) -> Result<Mesh, std::io::Error> {
			Err(std::io::Error::other("invalid test geometry"))
		}
		fn extensions(&self) -> &[&str] {
			&["testmesh"]
		}
	}

	#[test]
	fn failed_mesh_cancels_ready_siblings_without_deferred_command_errors()
	-> Result<(), Box<dyn std::error::Error>> {
		for invalid_first in [true, false] {
			let mut app = app();
			app.register_asset_loader(FailingMeshLoader);
			app.finish();
			app.cleanup();
			let failed: Handle<Mesh> =
				app.world().resource::<AssetServer>().load("missing.testmesh");
			let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
			while std::time::Instant::now() < deadline {
				app.update();
				if matches!(
					app.world().resource::<AssetServer>().get_load_state(failed.id()),
					Some(bevy::asset::LoadState::Failed(_))
				) {
					break;
				}
				std::thread::sleep(std::time::Duration::from_millis(1));
			}
			assert!(matches!(
				app.world().resource::<AssetServer>().get_load_state(failed.id()),
				Some(bevy::asset::LoadState::Failed(_))
			));
			let ready = app
				.world_mut()
				.resource_mut::<Assets<Mesh>>()
				.add(Sphere::new(0.5).mesh().uv(8, 8));
			let part = |handle| {
				EffectLayer::mesh(MeshPart::duration_from_lobes(
					"mesh",
					handle,
					LobeKind::Smoke,
					vec![LobeSpec::new(Vec3::ZERO, Vec3::ONE)],
				))
			};
			let layers = if invalid_first {
				[part(failed), part(ready)]
			} else {
				[part(ready), part(failed)]
			};
			let root = crate::spawn_vfx(
				&mut app.world_mut().commands(),
				&EffectDefinition::new("mixed", layers),
				VfxSpawn::default(),
			);
			app.world_mut().flush();
			app.update();
			assert!(app.world().get_entity(root).is_err());
			assert_eq!(app.world_mut().query::<&VfxLobe>().iter(app.world()).count(), 0);
		}
		Ok(())
	}

	#[test]
	fn cancelled_waiting_mesh_never_creates_descendants() {
		let mut app = app();
		let definition = EffectDefinition::new(
			"cancel",
			[EffectLayer::mesh(MeshPart::path(
				"missing.glb#Mesh0/Primitive0",
				LobeKind::Smoke,
				vec![LobeSpec::new(Vec3::ZERO, Vec3::ONE)],
			))],
		);
		let root =
			crate::spawn_vfx(&mut app.world_mut().commands(), &definition, VfxSpawn::default());
		app.world_mut().flush();
		app.world_mut().entity_mut(root).despawn();
		app.update();
		assert_eq!(app.world_mut().query::<&VfxPendingMesh>().iter(app.world()).count(), 0);
		assert_eq!(app.world_mut().query::<&VfxLobe>().iter(app.world()).count(), 0);
		assert!(matches!(MeshRef::path("geometry.glb#Mesh0/Primitive0"), MeshRef::Path(_)));
	}
}

#[cfg(test)]
mod landing_tests;
