//! Gross oriented shapes shared by actor residency and longer-range sweeps.
use super::*;
use crate::stream::Ground;
use avian3d::{
	parry::{
		query::{Ray, RayCast},
		shape::Cuboid,
	},
	prelude::{Collider, RigidBody},
};
use bevy::tasks::{block_on, poll_once, AsyncComputeTaskPool, Task};
use durham::{TerrainCellLayout, TerrainConfig};
use lod::hcsg::{HcsgDemand, HcsgStorage};
use lod_avian::{DistantDetail, DistantHit, DistantQuery, PhysicsInteractionLayer};
use std::{
	collections::{BTreeMap, BTreeSet},
	sync::{Arc, PoisonError, RwLock},
};

#[derive(Component)]
pub struct RockActor;

/// One static compound per occupied owner. Child order follows the retained IDs.
#[derive(Component)]
pub struct RockBody(pub Arc<Patch>);

impl Block {
	fn solid_half(self) -> Vec3 {
		let width = if matches!(self.id.recipe, Recipe::Stone | Recipe::Shore | Recipe::Tor) {
			0.67
		} else {
			0.78
		};
		self.half * Vec3::new(width, 0.90, width)
	}
	fn hit(&self, origin: Vec3, dir: Vec3, distance: f32, radius: f32) -> Option<(f32, Vec3)> {
		let rot = self.rotation();
		let inverse = rot.inverse();
		let ray = Ray::new(inverse * (origin - self.center), inverse * dir);
		let shape = Cuboid::new(self.solid_half() + radius);
		let h = shape.cast_local_ray_and_get_normal(&ray, distance, true)?;
		Some((h.time_of_impact, (rot * h.normal).normalize_or(-dir)))
	}
}

type Patches = BTreeMap<Owner, Arc<Patch>>;
#[derive(Clone)]
struct Region {
	patch: Arc<Patch>,
	entity: Entity,
	resident: bool,
}

#[derive(Default)]
pub struct RockQuery {
	regions: RwLock<BTreeMap<Owner, Region>>,
}
impl RockQuery {
	/// Includes resident shapes. Caller can use the stable ID across eviction.
	pub fn first_hit(&self, ray: Ray3d, distance: f32) -> Option<(FeatureId, f32)> {
		self.trace(ray.origin, ray.direction, distance, 0., false)
			.map(|(id, hit)| (id, hit.distance()))
	}
	fn trace(
		&self,
		origin: Vec3,
		direction: Dir3,
		distance: f32,
		radius: f32,
		skip_resident: bool,
	) -> Option<(FeatureId, DistantHit)> {
		let mut limit = distance;
		let mut best = None;
		let ray = Ray::new(origin, *direction);
		let regions = self.regions.read().unwrap_or_else(PoisonError::into_inner);
		for region in regions.values() {
			if skip_resident && region.resident {
				continue;
			}
			let p = crate::origin(region.patch.owner) + SIDE * 0.5;
			let bounds = Cuboid::new(Vec3::new(
				SIDE * 0.5 + 12. + radius,
				100000.,
				SIDE * 0.5 + 12. + radius,
			));
			let local = Ray::new(ray.origin - Vec3::new(p.x, 0., p.y), ray.dir);
			if bounds.cast_local_ray(&local, limit, true).is_none() {
				continue;
			}
			for b in &region.patch.blocks {
				if let Some((distance, normal)) = b.hit(origin, *direction, limit, radius) {
					limit = distance;
					best =
						Some((b.id, DistantHit::Solid { distance, normal, entity: region.entity }));
				}
			}
		}
		best
	}
}
impl DistantQuery for RockQuery {
	fn cast(&self, o: Vec3, d: Dir3, length: f32, r: f32) -> Option<DistantHit> {
		self.trace(o, d, length, r, true).map(|(_, hit)| hit)
	}
}

#[derive(Resource)]
pub struct RockIndex(pub Arc<RockQuery>);

pub fn install(app: &mut App) {
	let index = Arc::new(RockQuery::default());
	if app.world().resource::<RockSettings>().enabled {
		app.insert_resource(DistantDetail(index.clone()));
	}
	app.insert_resource(RockIndex(index))
		.add_systems(Update, maintain.after(RockSystems));
}

#[derive(Default)]
struct Physics {
	epoch: Option<(u64, u32)>,
	held: Patches,
	bodies: BTreeMap<Owner, Entity>,
	pending: BTreeMap<Owner, Task<Result<Patch, Pending>>>,
	sentinel: Option<Entity>,
	revision: Option<u64>,
}

fn required(at: Vec2, keys: &mut BTreeSet<Owner>) {
	let (x, z) = owner(at);
	for i in x - 1..=x + 1 {
		for j in z - 1..=z + 1 {
			let delta = (at - crate::origin((i, j)) - SIDE * 0.5).abs() - SIDE * 0.5;
			if delta.max(Vec2::ZERO).length_squared() <= 48. * 48. {
				keys.insert((i, j));
			}
		}
	}
}

fn compound(patch: &Patch) -> Option<(Vec3, Collider)> {
	let root = patch.blocks.first()?.center;
	let shapes = patch
		.blocks
		.iter()
		.map(|b| {
			let extent = b.solid_half() * 2.;
			(b.center - root, b.rotation(), Collider::cuboid(extent.x, extent.y, extent.z))
		})
		.collect();
	Some((root, Collider::compound(shapes)))
}

fn maintain(
	mut commands: Commands,
	mut local: Local<Physics>,
	settings: Res<RockSettings>,
	field: Res<RockField>,
	index: Res<RockIndex>,
	actors: Query<&Transform, With<RockActor>>,
	demand: Option<Res<HcsgDemand>>,
	config: Option<Res<TerrainConfig>>,
	layout: Option<Res<TerrainCellLayout>>,
	storage: Option<Res<HcsgStorage>>,
	exclusions: Option<Res<RockExclusions>>,
) {
	let s = &mut *local;
	if !settings.enabled || !settings.active {
		if s.epoch.is_some() {
			for &entity in s.bodies.values() {
				commands.entity(entity).try_despawn();
			}
			if let Some(e) = s.sentinel {
				commands.entity(e).try_despawn();
			}
			*s = Physics::default();
			index.0.regions.write().unwrap_or_else(PoisonError::into_inner).clear();
		}
		return;
	}
	let (Some(demand), Some(config), Some(layout), Some(storage)) =
		(demand, config, layout, storage)
	else {
		return;
	};
	let Ok(epoch) = demand.try_epoch() else { return };
	let world = config.seed;
	if s.epoch != Some((epoch, world)) {
		for &entity in s.bodies.values() {
			commands.entity(entity).try_despawn();
		}
		*s = Physics { epoch: Some((epoch, world)), sentinel: s.sentinel, ..default() };
	}
	let sentinel = *s
		.sentinel
		.get_or_insert_with(|| commands.spawn(Name::new("Distant rocks")).id());
	let mut keys = BTreeSet::new();
	for actor in &actors {
		required(actor.translation.xz(), &mut keys);
	}
	let mut dirty = s.revision != Some(field.revision);
	s.held.retain(|k, _| keys.contains(k));
	s.bodies.retain(|k, e| {
		if keys.contains(k) {
			return true;
		}
		commands.entity(*e).try_despawn();
		dirty = true;
		false
	});
	s.pending.retain(|k, _| keys.contains(k));
	for k in keys {
		if s.held.contains_key(&k) {
			continue;
		}
		let patch = if let Some(p) = field.patches.get(&k) {
			s.pending.remove(&k);
			p.clone()
		} else if let Some(job) = s.pending.get_mut(&k) {
			let Some(result) = block_on(poll_once(job)) else { continue };
			s.pending.remove(&k);
			let Ok(p) = result else { continue };
			Arc::new(p)
		} else {
			if s.pending.len() >= 4 {
				continue;
			}
			let Ok(ground) = Ground::gather(&storage, &layout, k, exclusions.as_deref()) else {
				continue;
			};
			s.pending.insert(
				k,
				AsyncComputeTaskPool::get().spawn(async move { ground.generate(world, k) }),
			);
			continue;
		};
		if let Some((root, collider)) = compound(&patch) {
			let entity = commands
				.spawn((
					RockBody(patch.clone()),
					RigidBody::Static,
					PhysicsInteractionLayer::fixed_layers(),
					collider,
					Transform::from_translation(root),
				))
				.id();
			s.bodies.insert(k, entity);
		}
		dirty = true;
		s.held.insert(k, patch);
	}
	if dirty {
		let regions = field
			.patches
			.iter()
			.chain(s.held.iter())
			.filter(|(_, p)| !p.blocks.is_empty())
			.map(|(&k, p)| {
				let body = s.bodies.get(&k).copied();
				(
					k,
					Region {
						patch: p.clone(),
						entity: body.unwrap_or(sentinel),
						resident: body.is_some(),
					},
				)
			})
			.collect();
		*index.0.regions.write().unwrap_or_else(PoisonError::into_inner) = regions;
		s.revision = Some(field.revision);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use lod::LodViewer;

	#[test]
	fn actor_keeps_compound_when_viewer_leaves_and_queries_use_same_id() -> anyhow::Result<()> {
		let mut app = App::new();
		app.add_plugins(MinimalPlugins)
			.insert_resource(RockSettings { enabled: true, ..default() })
			.init_resource::<RockField>()
			.init_resource::<HcsgDemand>()
			.init_resource::<HcsgStorage>()
			.init_resource::<TerrainCellLayout>()
			.insert_resource(TerrainConfig::new(42));
		install(&mut app);
		let key = (0, 0);
		let id = FeatureId { world: 42, owner: key, recipe: Recipe::Crag, candidate: 9 };
		let center = Vec3::new(42., 0., 42.);
		let block = Block {
			id,
			center,
			half: Vec3::new(1., 2., 3.),
			yaw: 0.6,
			dip: 0.1,
			tone: 0.,
			wet: 0.,
			support: 0.,
		};
		let patch = Arc::new(Patch { owner: key, blocks: vec![block], overflow: 0 });
		app.world_mut().resource_mut::<RockField>().patches.insert(key, patch.clone());
		let viewer = app.world_mut().spawn((LodViewer, Transform::from_translation(center))).id();
		let actor = app.world_mut().spawn((RockActor, Transform::from_translation(center))).id();
		app.update();
		app.world_mut()
			.entity_mut(viewer)
			.insert(Transform::from_xyz(1400., 5., 12.).with_rotation(Quat::from_rotation_y(3.)));
		{
			let mut f = app.world_mut().resource_mut::<RockField>();
			f.patches.clear();
			f.revision += 1;
		}
		app.update();
		let ray = Ray3d::new(center + Vec3::Y * 10., Dir3::NEG_Y);
		let near = {
			let world = app.world_mut();
			let (body, collider, t) =
				world.query::<(&RockBody, &Collider, &Transform)>().single(world)?;
			assert_eq!(body.0.blocks[0].id, id);
			collider
				.cast_ray(t.translation, t.rotation, ray.origin, *ray.direction, 20., true)
				.ok_or_else(|| anyhow::anyhow!("no hit"))?
				.0
		};
		app.world_mut().despawn(actor);
		{
			let mut f = app.world_mut().resource_mut::<RockField>();
			f.patches.insert(key, patch);
			f.revision += 1;
		}
		app.update();
		let (key, far) = app
			.world()
			.resource::<RockIndex>()
			.0
			.first_hit(ray, 20.)
			.ok_or_else(|| anyhow::anyhow!("no distant hit"))?;
		assert_eq!(key, id);
		assert!((near - far).abs() < 0.001);
		assert!(app.world_mut().query::<&RockBody>().iter(app.world()).next().is_none());
		Ok(())
	}
}
