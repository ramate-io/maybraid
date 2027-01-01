//! Cached structural profiles shared by actor residency and longer-range sweeps.
use super::*;
use crate::stream::Ground;
use avian3d::{
	parry::{
		math::Pose,
		query::{cast_shapes, Ray, RayCast, ShapeCastOptions},
		shape::{Ball, Cuboid, SharedShape, TriMeshFlags},
	},
	prelude::{Collider, RigidBody},
};
use bevy::tasks::{block_on, poll_once, AsyncComputeTaskPool, Task};
use durham::{TerrainCellLayout, TerrainConfig};
use lod::hcsg::{HcsgDemand, HcsgStorage};
use lod_avian::{DistantDetail, DistantHit, DistantQuery, PhysicsInteractionLayer};
use std::{
	collections::{BTreeMap, BTreeSet},
	sync::{Arc, OnceLock, PoisonError, RwLock},
};

#[derive(Component)]
pub struct RockActor;

/// One static compound per occupied owner. Child order follows the retained IDs.
#[derive(Component)]
pub struct RockBody(pub Arc<Patch>);

#[derive(Clone)]
struct Region {
	patch: Arc<Patch>,
	shapes: Arc<[OnceLock<SharedShape>]>,
	entity: Entity,
	resident: bool,
	sand: Arc<OnceLock<Option<SharedShape>>>,
	sand_body: Option<Entity>,
}

impl Region {
	fn new(patch: Arc<Patch>, sentinel: Entity, previous: Option<&Self>) -> Self {
		let previous = previous.filter(|r| Arc::ptr_eq(&patch, &r.patch));
		let shapes = previous
			.map(|r| r.shapes.clone())
			.unwrap_or_else(|| (0..patch.blocks.len()).map(|_| OnceLock::new()).collect());
		let sand = previous.map(|r| r.sand.clone()).unwrap_or_default();
		Self { patch, shapes, entity: sentinel, resident: false, sand, sand_body: None }
	}

	fn sand_shape(&self) -> Option<&SharedShape> {
		let dunes = self.patch.dunes.as_ref()?;
		self.sand
			.get_or_init(|| {
				SharedShape::trimesh_with_flags(
					dunes.vertices.clone(),
					dunes.triangles.clone(),
					TriMeshFlags::FIX_INTERNAL_EDGES,
				)
				.ok()
			})
			.as_ref()
	}

	fn retire(&self, commands: &mut Commands) {
		if self.resident {
			commands.entity(self.entity).try_despawn();
		}
		if let Some(body) = self.sand_body {
			commands.entity(body).try_despawn();
		}
	}

	fn shape(&self, i: usize) -> &SharedShape {
		self.shapes[i].get_or_init(|| self.patch.blocks[i].solid())
	}

	fn hit(&self, i: usize, ray: &Ray, limit: f32, radius: f32) -> Option<(f32, Vec3)> {
		let b = self.patch.blocks[i];
		let rot = b.rotation();
		let inv = rot.inverse();
		let local = Ray::new(inv * (ray.origin - b.center), inv * ray.dir);
		// Avoid constructing any hull for distant blocks missed by the ray.
		let bounds = Cuboid::new(b.half * 1.5 + radius);
		bounds.cast_local_ray(&local, limit, true)?;
		Self::cast_shape(self.shape(i), local, rot, limit, radius)
	}

	fn cast_shape(
		shape: &SharedShape,
		local: Ray,
		rot: Quat,
		limit: f32,
		radius: f32,
	) -> Option<(f32, Vec3)> {
		let (time, normal) = if radius > 0. {
			let hit = cast_shapes(
				&Pose::IDENTITY,
				Vec3::ZERO,
				shape.as_ref(),
				&Pose::from_translation(local.origin),
				local.dir,
				&Ball::new(radius),
				ShapeCastOptions::with_max_time_of_impact(limit),
			)
			.ok()??;
			(hit.time_of_impact, hit.normal1)
		} else {
			let hit = shape.cast_local_ray_and_get_normal(&local, limit, true)?;
			(hit.time_of_impact, hit.normal)
		};
		Some((time, (rot * normal).normalize_or(-(rot * local.dir))))
	}

	fn compound(&self) -> Option<(Vec3, Collider)> {
		let root = self.patch.blocks.first()?.center;
		let shapes = self
			.patch
			.blocks
			.iter()
			.enumerate()
			.map(|(i, b)| (b.center - root, b.rotation(), Collider::from(self.shape(i).clone())))
			.collect();
		Some((root, Collider::compound(shapes)))
	}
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
			if skip_resident && (region.resident || region.sand_body.is_some()) {
				continue;
			}
			let p = crate::origin(region.patch.owner) + SIDE * 0.5;
			let apron = if region.patch.dunes.is_some() { crate::dune::RIDGE_APRON } else { 12. };
			let bounds = Cuboid::new(Vec3::new(
				SIDE * 0.5 + apron + radius,
				100000.,
				SIDE * 0.5 + apron + radius,
			));
			let local = Ray::new(ray.origin - Vec3::new(p.x, 0., p.y), ray.dir);
			if bounds.cast_local_ray(&local, limit, true).is_none() {
				continue;
			}
			if let Some(dunes) = &region.patch.dunes {
				let local = Ray::new(ray.origin - dunes.root, ray.dir);
				if let Some((distance, normal)) = region.sand_shape().and_then(|shape| {
					Region::cast_shape(shape, local, Quat::IDENTITY, limit, radius)
				}) {
					limit = distance;
					let entity = region.sand_body.unwrap_or(region.entity);
					best = Some((dunes.id, DistantHit::Solid { distance, normal, entity }));
				}
			}
			for (i, b) in region.patch.blocks.iter().enumerate() {
				if let Some((distance, normal)) = region.hit(i, &ray, limit, radius) {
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
	held: BTreeMap<Owner, Region>,
	pending: BTreeMap<Owner, Task<Result<Patch, Pending>>>,
	sentinel: Option<Entity>,
	revision: Option<u64>,
}

fn required(world: u32, at: Vec2, keys: &mut BTreeSet<Owner>) {
	let (x, z) = owner(at);
	for i in x - 1..=x + 1 {
		for j in z - 1..=z + 1 {
			let delta = (at - crate::origin((i, j)) - SIDE * 0.5).abs() - SIDE * 0.5;
			let distance = delta.max(Vec2::ZERO).length_squared();
			if distance <= 48. * 48.
				|| (distance <= (crate::dune::RIDGE_APRON + 32.).powi(2)
					&& crate::dune::ridge_site(world, (i, j)))
			{
				keys.insert((i, j));
			}
		}
	}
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
	sand: Option<Res<SandCover>>,
) {
	let s = &mut *local;
	if !settings.enabled || !settings.active {
		if s.epoch.is_some() {
			for region in s.held.values() {
				region.retire(&mut commands);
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
		for region in s.held.values() {
			region.retire(&mut commands);
		}
		*s = Physics { epoch: Some((epoch, world)), sentinel: s.sentinel, ..default() };
	}
	let sentinel = *s
		.sentinel
		.get_or_insert_with(|| commands.spawn(Name::new("Distant rocks")).id());
	let mut keys = BTreeSet::new();
	for actor in &actors {
		required(world, actor.translation.xz(), &mut keys);
	}
	let mut dirty = s.revision != Some(field.revision);
	s.held.retain(|k, region| {
		if keys.contains(k) {
			return true;
		}
		region.retire(&mut commands);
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
			let Ok(ground) =
				Ground::gather(&storage, &layout, world, k, exclusions.as_deref(), sand.as_deref())
			else {
				continue;
			};
			s.pending.insert(
				k,
				AsyncComputeTaskPool::get().spawn(async move { ground.generate(world, k) }),
			);
			continue;
		};
		let mut region = {
			let old = index.0.regions.read().unwrap_or_else(PoisonError::into_inner);
			Region::new(patch.clone(), sentinel, old.get(&k))
		};
		if let Some((root, collider)) = region.compound() {
			let entity = commands
				.spawn((
					RockBody(patch.clone()),
					RigidBody::Static,
					PhysicsInteractionLayer::fixed_layers(),
					collider,
					Transform::from_translation(root),
				))
				.id();
			region.entity = entity;
			region.resident = true;
		}
		// Avian compounds take convex parts. The concave sand sheet needs
		// its own static trimesh so the hollow between horns remains open.
		if let (Some(dunes), Some(shape)) = (&patch.dunes, region.sand_shape()) {
			region.sand_body = Some(
				commands
					.spawn((
						RigidBody::Static,
						PhysicsInteractionLayer::fixed_layers(),
						Collider::from(shape.clone()),
						Transform::from_translation(dunes.root),
					))
					.id(),
			);
		}
		dirty = true;
		s.held.insert(k, region);
	}
	if dirty {
		let mut regions = index.0.regions.write().unwrap_or_else(PoisonError::into_inner);
		let mut next = s.held.clone();
		for (&k, patch) in &field.patches {
			if !patch.blocks.is_empty() || patch.dunes.is_some() {
				next.entry(k)
					.or_insert_with(|| Region::new(patch.clone(), sentinel, regions.get(&k)));
			}
		}
		*regions = next;
		s.revision = Some(field.revision);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use lod::LodViewer;

	#[test]
	fn sand_uses_the_same_crest_for_fixed_and_distant_support() -> anyhow::Result<()> {
		check_crest(false)?;
		check_crest(true)
	}

	fn check_crest(broad: bool) -> anyhow::Result<()> {
		let key = if broad {
			(-32..32)
				.map(|x| (x, 32))
				.find(|&k| crate::dune::ridge_site(42, k))
				.ok_or_else(|| anyhow::anyhow!("no ridge site"))?
		} else {
			(-12, 32)
		};
		let dunes =
			Dunes::generate(42, key, 1., broad, |_| Ok(Surface { bed: 600., water: None }), &[])
				.map_err(|e| anyhow::anyhow!("{e:?}"))?
				.ok_or_else(|| anyhow::anyhow!("missing dunes"))?;
		let crest = if broad {
			// Probe a shoulder beyond the ordinary owner's query bounds.
			let p = dunes.root + dunes.vertices[23 * 11 + 6];
			assert!(
				(p.xz() - crate::origin(key) - SIDE * 0.5).abs().max_element() > SIDE * 0.5 + 12.
			);
			p
		} else {
			dunes.root
				+ dunes
					.vertices
					.iter()
					.copied()
					.max_by(|a, b| a.y.total_cmp(&b.y))
					.ok_or_else(|| anyhow::anyhow!("no crest"))?
		};
		assert!(crest.y > 601.);
		let ray = Ray3d::new(crest + Vec3::Y * 6., Dir3::NEG_Y);
		let id = dunes.id;
		let patch = Arc::new(Patch { owner: key, blocks: vec![], dunes: Some(dunes), overflow: 0 });
		let mut app = App::new();
		app.add_plugins(MinimalPlugins)
			.insert_resource(RockSettings { enabled: true, ..default() })
			.init_resource::<RockField>()
			.init_resource::<HcsgDemand>()
			.init_resource::<HcsgStorage>()
			.init_resource::<TerrainCellLayout>()
			.insert_resource(TerrainConfig::new(42));
		install(&mut app);
		app.world_mut().resource_mut::<RockField>().patches.insert(key, patch);
		let index = app.world().resource::<RockIndex>().0.clone();
		app.update();
		let (hit, distance) =
			index.first_hit(ray, 12.).ok_or_else(|| anyhow::anyhow!("no surface"))?;
		assert_eq!(hit, id);
		assert!((distance - 6.).abs() < 0.001);
		let swept = index
			.cast(ray.origin, ray.direction, 12., 0.25)
			.ok_or_else(|| anyhow::anyhow!("no sweep"))?;
		assert!(swept.distance() < distance);
		let actor = app.world_mut().spawn((RockActor, Transform::from_translation(crest))).id();
		app.update();
		let world = app.world_mut();
		let (collider, t) = world.query::<(&Collider, &Transform)>().single(world)?;
		let (near, _) = collider
			.cast_ray(t.translation, t.rotation, ray.origin, *ray.direction, 12., true)
			.ok_or_else(|| anyhow::anyhow!("no fixed contact"))?;
		assert!((near - distance).abs() < 0.001);
		assert!(index.cast(ray.origin, ray.direction, 12., 0.).is_none());
		world.despawn(actor);
		app.update();
		assert_eq!(app.world_mut().query::<&Collider>().iter(app.world()).count(), 0);
		assert_eq!(index.first_hit(ray, 12.), Some((hit, distance)));
		Ok(())
	}

	#[test]
	fn tapered_edges_and_sweeps_share_one_lazy_hull() {
		let patch = Arc::new(
			Patch::generate(43, (0, 0), |_| Ok(Surface { bed: 0., water: None })).expect("flat"),
		);
		let region = Region::new(patch.clone(), Entity::PLACEHOLDER, None);
		let b = patch.blocks[0];
		let rotation = b.rotation();
		let dir = rotation * Vec3::NEG_X;
		let cast = |h: f32, radius: f32| {
			let origin = b.center + rotation * (b.half * Vec3::new(2., h, 0.));
			region.hit(0, &Ray::new(origin, dir), 100., radius)
		};
		assert!(cast(3., 0.).is_none());
		assert!(region.shapes[0].get().is_none());
		let (mid, normal) = cast(0., 0.).expect("midpoint");
		let (top, _) = cast(0.85, 0.).expect("table");
		assert!(top > mid + 0.1 && normal.dot(dir) < 0.);
		let (swept, normal) = cast(0., 0.2).expect("swept ball");
		assert!(swept < mid && normal.dot(dir) < 0.);
		let promoted = Region::new(patch, Entity::PLACEHOLDER, Some(&region));
		assert!(std::ptr::eq(region.shape(0), promoted.shape(0)));
		assert!(region.shapes[1].get().is_none());
	}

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
			water_level: None,
			support: 0.,
		};
		let patch = Arc::new(Patch { owner: key, blocks: vec![block], dunes: None, overflow: 0 });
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
