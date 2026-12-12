//! Shared composition of moving rest-density pieces into a single sampled field.
pub mod asset;
mod cache;
pub mod render;

use std::sync::Arc;

use crate::parts::live_density::render::{CombinedMaterial, CombinedQuality, Payload, Primitive};
use crate::{
	composition::LiveDensityPart, membership::VfxMemberOf,
	parts::live_density::asset::CombinedAsset, parts::packaged::StaticVolume, spawn::VfxLayerLife,
	VfxInstance, VfxLoadFailure, VfxSpawn,
};
use bevy::{
	asset::{LoadState, RecursiveDependencyLoadState},
	camera::visibility::NoFrustumCulling,
	prelude::*,
	render::storage::ShaderBuffer,
};

pub trait DensityMotion: Send + Sync + 'static {
	fn sample(&mut self, age: f32, asset: &CombinedAsset, output: &mut Vec<Primitive>);
}

#[derive(Clone)]
pub struct DensityProgram(
	Arc<dyn Fn(u32, &CombinedAsset, &Assets<Mesh>) -> Box<dyn DensityMotion> + Send + Sync>,
);
impl std::fmt::Debug for DensityProgram {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str("DensityProgram")
	}
}
impl DensityProgram {
	pub fn new<M: DensityMotion>(
		factory: impl Fn(u32, &CombinedAsset, &Assets<Mesh>) -> M + Send + Sync + 'static,
	) -> Self {
		Self(Arc::new(move |seed, asset, meshes| Box::new(factory(seed, asset, meshes))))
	}
}

#[derive(Component)]
struct Player {
	part: LiveDensityPart,
	asset: Option<Handle<CombinedAsset>>,
	motion: Option<Box<dyn DensityMotion>>,
	scene: Option<Scene>,
	seed: u32,
	gain: Vec3,
	intensity: f32,
	started: bool,
}
struct Scene {
	field: Handle<Image>,
	buffer: Handle<ShaderBuffer>,
	last: Option<(f32, Mat4)>,
	generation: u64,
	primitives: Vec<Primitive>,
	payload: Payload,
}

impl LiveDensityPart {
	pub(crate) fn spawn(
		&self,
		commands: &mut Commands,
		root: Entity,
		transform: Transform,
		spawn: &VfxSpawn,
	) -> Entity {
		let tint = spawn.tint_or_white().to_linear();
		commands
			.spawn((
				ChildOf(root),
				VfxMemberOf(root),
				transform,
				Visibility::Hidden,
				NoFrustumCulling,
				Player {
					part: self.clone(),
					asset: None,
					motion: None,
					scene: None,
					seed: spawn.resolved_seed() as u32,
					gain: Vec3::new(tint.red, tint.green, tint.blue),
					intensity: spawn.clamped_intensity(),
					started: false,
				},
				VfxLayerLife {
					age: 0.,
					duration: self.duration,
					playback: spawn.clamped_playback(),
					waiting_for_emitter: true,
				},
			))
			.id()
	}
}

pub struct LiveDensityPlugin;
impl Plugin for LiveDensityPlugin {
	fn build(&self, app: &mut App) {
		use bevy::asset::embedded_asset;
		embedded_asset!(app, "live_density/volume.wesl");
		cache::plugin(app);
		app.init_asset::<CombinedAsset>()
			.init_asset_loader::<crate::parts::live_density::asset::CombinedLoader>()
			.add_plugins(MaterialPlugin::<CombinedMaterial>::default())
			.add_systems(Update, prepare.before(crate::lifecycle::tick_vfx_instances))
			.add_systems(PostUpdate, compose.after(bevy::transform::TransformSystems::Propagate));
	}
}

fn prepare(
	mut commands: Commands,
	time: Res<Time>,
	server: Res<AssetServer>,
	assets: Res<Assets<CombinedAsset>>,
	volumes: Res<Assets<StaticVolume>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<CombinedMaterial>>,
	mut buffers: ResMut<Assets<ShaderBuffer>>,
	mut images: ResMut<Assets<Image>>,
	instances: Query<&VfxInstance>,
	mut failures: MessageWriter<VfxLoadFailure>,
	mut layers: Query<(Entity, &VfxMemberOf, &mut Player, &mut VfxLayerLife, &mut Visibility)>,
) {
	for (entity, member, mut player, mut life, mut visibility) in &mut layers {
		if !player.started && player.asset.is_none() {
			player.asset = Some(server.load(player.part.path.clone()));
		}
		let Some(handle) = &player.asset else { continue };
		if let Some(error) = match server.get_load_states(handle.id()) {
			Some((LoadState::Failed(error), _, _))
			| Some((_, _, RecursiveDependencyLoadState::Failed(error))) => Some(error.to_string()),
			_ => None,
		} {
			failures.write(VfxLoadFailure {
				root: member.root(),
				effect: "live density".into(),
				layer: "body and fine dust".into(),
				path: player.part.path.clone(),
				error,
			});
			commands.entity(member.root()).try_despawn();
			continue;
		}
		if player.scene.is_none() {
			let Some(asset) = assets.get(handle) else { continue };
			if !server.is_loaded_with_dependencies(handle.id()) {
				continue;
			}
			let Some(v) = asset
				.bodies
				.iter()
				.chain(&asset.clouds)
				.map(|h| volumes.get(h))
				.collect::<Option<Vec<_>>>()
			else {
				continue;
			};
			let field = images.add(cache::image());
			let mut buffer = ShaderBuffer::from(vec![Vec4::ZERO; 22]);
			buffer.resize_buffer(render::MAX_PAYLOAD_BYTES);
			let buffer = buffers.add(buffer);
			let material = materials.add(CombinedMaterial {
				shoulder: v[0].image.clone(),
				column: v[1].image.clone(),
				swept: v[2].image.clone(),
				billow: v[3].image.clone(),
				curl: v[4].image.clone(),
				trail: v[5].image.clone(),
				cluster: v[6].image.clone(),
				payload: buffer.clone(),
				field: field.clone(),
			});
			commands
				.entity(entity)
				.insert((Mesh3d(meshes.add(Rectangle::new(1., 1.))), MeshMaterial3d(material)));
			player.motion = Some((player.part.program.0)(player.seed, asset, &meshes));
			player.scene = Some(Scene {
				field,
				buffer,
				last: None,
				generation: 0,
				primitives: Vec::new(),
				payload: Payload::default(),
			});
			life.waiting_for_emitter = false;
		}
		if !member.instance_armed(&instances) {
			continue;
		}
		if player.started {
			life.age = (life.age + time.delta_secs() * life.playback).min(life.duration);
		}
		player.started = true;
		if life.age >= life.duration {
			*visibility = Visibility::Hidden;
		}
	}
}

fn compose(
	assets: Res<Assets<CombinedAsset>>,
	volumes: Res<Assets<StaticVolume>>,
	mut buffers: ResMut<Assets<ShaderBuffer>>,
	mut cache: ResMut<cache::CacheInput>,
	mut layers: Query<(&GlobalTransform, &VfxLayerLife, &mut Player, &mut Visibility)>,
) {
	cache.0.clear();
	for (transform, life, mut player, mut visibility) in &mut layers {
		if !player.started || life.age >= life.duration {
			continue;
		}
		let Some(asset) = player.asset.as_ref().and_then(|h| assets.get(h)) else { continue };
		let Some(volumes) = asset
			.bodies
			.iter()
			.chain(&asset.clouds)
			.map(|h| volumes.get(h))
			.collect::<Option<Vec<_>>>()
		else {
			continue;
		};
		let Ok(v): Result<[&StaticVolume; 7], _> = volumes.try_into() else { continue };
		let quality = player.part.quality;
		let mut style = asset.style.clone();
		style.color_linear_rgb =
			(Vec3::from_array(style.color_linear_rgb) * player.gain).to_array();
		style.extinction_per_m *= player.intensity;
		let player = &mut *player;
		let (Some(scene), Some(motion)) = (&mut player.scene, &mut player.motion) else { continue };
		let placement = transform.to_matrix();
		if !placement.inverse().is_finite() {
			*visibility = Visibility::Hidden;
			continue;
		}
		if scene.last != Some((life.age, placement)) {
			scene.primitives.clear();
			motion.sample(life.age, asset, &mut scene.primitives);
			if scene.primitives.len() > render::MAX_PRIMITIVES {
				warn!("Live density extent exceeded the primitive budget");
				scene.primitives.clear();
			}
			for p in &mut scene.primitives {
				*p = p.placed(placement);
			}
			scene.payload.build(&scene.primitives, v, &style, quality);
			if let Some(mut data) = buffers.get_mut(&scene.buffer) {
				data.clear();
				data.extend_from_slice(&scene.payload.values);
				data.resize_buffer(render::MAX_PAYLOAD_BYTES);
			}
			scene.generation = scene.generation.wrapping_add(1);
			scene.last = Some((life.age, placement));
		}
		*visibility =
			if scene.primitives.is_empty() { Visibility::Hidden } else { Visibility::Inherited };
		if scene.primitives.is_empty() {
			continue;
		}
		cache.0.push(cache::Input {
			textures: v.map(|volume| volume.image.clone()),
			field: scene.field.clone(),
			payload: scene.buffer.clone(),
			generation: scene.generation,
			dimensions: match quality {
				CombinedQuality::Default => cache::MAX_SIZE,
				CombinedQuality::Low => cache::LOW_SIZE,
			},
		});
	}
}
