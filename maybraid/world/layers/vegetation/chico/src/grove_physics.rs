//! #1669. Physics consumes generated grove values directly. A visual lease
//! neither admits a rigid body nor owns its lifetime.
mod motion;
mod ray;
mod stream;
#[cfg(test)]
mod tests;

use crate::{ForestGround, GroveGpuVisuals};
use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::shape::Aabb3d;
use lod::{gen::Id, hcsg::HcsgSessionRestarted};
use lod_avian::{DistantGeometry, PhysicsInteractionLayer};
pub use motion::TreeAction;
use ray::RayIndex;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use vegetation_components::WoodBranch;
use vegetation_groves::{AuthoredGrovePlant, MIN_STICK_COLLIDER_RADIUS_M};
use vegetation_tree_field::{collect_catalog_ops, TreePose};

/// Mark gameplay bodies, including NPCs that have no camera.
#[derive(Component)]
pub struct GroveActor;

#[derive(Component, Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct TreeKey {
	pub grove: Id,
	pub plant: u32,
}

/// Use for interactions which must outlive the ordinary distance lease.
#[derive(Component)]
pub struct PinTree;

#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct GrovePhysicsStats {
	pub sources: usize,
	pub bodies: usize,
	pub capsules: usize,
	pub queued: usize,
	pub admitted: usize,
	pub retired: usize,
	pub waiting_actors: usize,
}

struct Body {
	entity: Entity,
	root: Vec3,
	shapes: usize,
}
type Plants = Arc<[AuthoredGrovePlant]>;
#[derive(Resource)]
struct ForestPhysics {
	rays: Arc<RayIndex>,
	sources: HashMap<Id, Plants>,
	bodies: HashMap<TreeKey, Body>,
	// Sparse authoritative state, independent of both layers. Session reset
	// discards changes. A host or source eviction deliberately does not.
	changes: HashMap<TreeKey, TreePose>,
	coverage: Vec<Aabb3d>,
}
impl ForestPhysics {
	fn new(sentinel: Entity) -> Self {
		Self {
			rays: Arc::new(RayIndex::new(sentinel)),
			sources: default(),
			bodies: default(),
			changes: default(),
			coverage: default(),
		}
	}
	fn register(&mut self, id: Id, plants: &Plants) {
		if self.sources.contains_key(&id) {
			return;
		}
		let _span = bevy::log::info_span!("grove index skeletons").entered();
		self.rays.insert(id, plants.clone());
		self.sources.insert(id, plants.clone());
		for (&key, pose) in &self.changes {
			if key.grove == id && !pose.destroyed {
				self.rays.set_pose(key, pose.translation, pose.rotation);
			}
		}
	}
	fn retain_sources(&mut self, keep: &HashSet<Id>) {
		self.sources.retain(|id, _| {
			if keep.contains(id) {
				true
			} else {
				self.rays.remove(*id);
				false
			}
		});
	}
	fn clear(&mut self, commands: &mut Commands) {
		for (_, body) in self.bodies.drain() {
			commands.entity(body.entity).try_despawn();
		}
		self.sources.clear();
		self.changes.clear();
		self.coverage.clear();
		self.rays.clear();
	}
}

pub(crate) fn install<G: ForestGround>(app: &mut App) {
	if app.world().contains_resource::<ForestPhysics>() {
		return;
	}
	let sentinel = app.world_mut().spawn(Name::new("Distant grove wood")).id();
	let forest = ForestPhysics::new(sentinel);
	app.insert_resource(forest)
		.init_resource::<GrovePhysicsStats>()
		.add_message::<TreeAction>()
		.add_systems(
			Update,
			(stream::stream::<G>, motion::actions, admit, motion::publish)
				.chain()
				.after(crate::tree_field::residency::update_residency)
				.after(HcsgSessionRestarted)
				.before(collect_catalog_ops),
		)
		.add_systems(
			FixedPostUpdate,
			guard_unready
				.before(PhysicsSystems::StepSimulation)
				.after(PhysicsSystems::Prepare),
		);
}

// The same capsule definition is used by distant queries and Avian compounds.
fn capsule(edge: WoodBranch) -> (Vec3, Vec3, f32) {
	let radius = edge.start_radius.max(MIN_STICK_COLLIDER_RADIUS_M);
	let delta = edge.end - edge.start;
	let half = delta.normalize_or_zero() * (delta.length() * 0.5 - radius).max(0.01);
	let center = (edge.start + edge.end) * 0.5;
	(center - half, center + half, radius)
}

fn compound(plant: &AuthoredGrovePlant) -> Option<(Collider, usize)> {
	let _span = bevy::log::info_span!("grove build compound").entered();
	let root = plant.placement.translation;
	let shapes: Vec<_> = plant
		.collision_edges()
		.map(|edge| {
			let (a, b, r) = capsule(edge);
			(Vec3::ZERO, Quat::IDENTITY, Collider::capsule_endpoints(r, a - root, b - root))
		})
		.collect();
	let count = shapes.len();
	(count > 0).then(|| (Collider::compound(shapes), count))
}

const ADMIT_M: f32 = 24.;
const RELEASE_M: f32 = 40.;
const URGENT_M: f32 = 5.;
const SHAPE_BUDGET: usize = 768;
const BODY_BUDGET: usize = 12;

#[derive(Default)]
struct Candidates {
	near: HashMap<TreeKey, (f32, usize)>,
	queue: Vec<(f32, TreeKey, usize)>,
}

fn admit(
	mut commands: Commands,
	mut forest: ResMut<ForestPhysics>,
	actors: Query<(&Transform, Option<&LinearVelocity>), With<GroveActor>>,
	pinned: Query<(), Or<(With<PinTree>, With<motion::Falling>)>>,
	mut work: Local<Candidates>,
	mut stats: ResMut<GrovePhysicsStats>,
) {
	let work = &mut *work;
	work.near.clear();
	work.queue.clear();
	let f = &mut *forest;
	for (at, vel) in &actors {
		let p = at.translation;
		let predicted = p + vel.map_or(Vec3::ZERO, |v| (v.0 * 0.75).clamp_length_max(80.));
		f.rays.nearby(
			p.min(predicted) - RELEASE_M,
			p.max(predicted) + RELEASE_M,
			|key, index, min, max| {
				if f.changes.get(&key).is_some_and(|p| p.destroyed) {
					return;
				}
				let gap =
					(min - p.max(predicted)).max(p.min(predicted) - max).max(Vec3::ZERO).length();
				if gap <= RELEASE_M {
					let entry = work.near.entry(key).or_insert((gap, index));
					entry.0 = entry.0.min(gap);
				}
			},
		);
	}
	stats.retired = 0;
	f.bodies.retain(|&key, b| {
		if work.near.contains_key(&key) || pinned.contains(b.entity) {
			return true;
		}
		f.rays.exclude(key, false);
		commands.entity(b.entity).try_despawn();
		stats.retired += 1;
		false
	});
	for (&key, &(d, i)) in &work.near {
		if d <= ADMIT_M && !f.bodies.contains_key(&key) {
			work.queue.push((d, key, i));
		}
	}
	work.queue.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
	let mut prepared = 0;
	stats.admitted = 0;
	for &(gap, key, i) in &work.queue {
		// An imminent collision can never wait behind decorative stream work.
		if gap > URGENT_M && (prepared >= SHAPE_BUDGET || stats.admitted >= BODY_BUDGET) {
			break;
		}
		let plant = &f.sources[&key.grove][i];
		let Some((collider, shapes)) = compound(plant) else { continue };
		let root = plant.placement.translation;
		let pose = f.changes.get(&key).copied().unwrap_or_default();
		let entity = commands
			.spawn((
				key,
				RigidBody::Static,
				collider,
				PhysicsInteractionLayer::fixed_layers(),
				Transform::from_translation(root + pose.translation).with_rotation(pose.rotation),
			))
			.id();
		f.bodies.insert(key, Body { entity, root, shapes });
		f.rays.exclude(key, true);
		prepared += shapes;
		stats.admitted += 1;
	}
	stats.sources = f.sources.len();
	stats.bodies = f.bodies.len();
	stats.capsules = f.bodies.values().map(|b| b.shapes).sum();
	stats.queued = work.queue.len().saturating_sub(stats.admitted);
}

// During a teleport or cold load hold horizontal motion until the current
// region is certified. Keep terrain support and gravity independent.
fn guard_unready(
	forest: Res<ForestPhysics>,
	mut actors: Query<(&Position, &mut LinearVelocity), With<GroveActor>>,
	mut stats: ResMut<GrovePhysicsStats>,
) {
	stats.waiting_actors = 0;
	if !GroveGpuVisuals::admitted() {
		return;
	}
	for (position, mut velocity) in &mut actors {
		let p = position.0.xz();
		if !forest
			.coverage
			.iter()
			.any(|bounds| p.cmpge(bounds.min.xz()).all() && p.cmple(bounds.max.xz()).all())
		{
			velocity.0.x = 0.;
			velocity.0.z = 0.;
			stats.waiting_actors += 1;
		}
	}
}
