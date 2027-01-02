//! Persistent Kin draw pages. Avian owns the root, visibility only changes draws.
//! Each member keeps the heading the player hit-volume systems consume.
mod ground;
mod mesh;

use std::{collections::HashMap, sync::Arc};

use crate::{attack::PackAttack, CharacterSceneRecipe, CharacterSpecies};
use bevy::{
	asset::AssetEventSystems,
	camera::{primitives::Aabb, visibility::VisibilitySystems},
	mesh::MeshTag,
	prelude::*,
	render::storage::ShaderBuffer,
};
use characters::{member::PackedBody, CharacterHeading, CharacterRoot, LocomotionCapsule};
use damage::{Downed, Health};
use firearm_user::PackedFirearmPose;
use mesh::{Coat, Layout, Look, Templates};
use mob_intelligence::{MemberOf, MobId, MobSlot};
use player::{Grounded, PlayerYawOwner, WalkableGround};

const CAP: usize = 12;
const WORDS: usize = 5;
type Record = [Vec4; WORDS];

/// Adaptive in renderer-equipped worlds. A mode change never replaces the body.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrenalMode {
	Individual,
	Packed,
	Adaptive,
}

impl BrenalMode {
	pub(crate) fn configured() -> Self {
		match std::env::var("MAYBRAID_CROWD")
			.or_else(|_| std::env::var("MAYBRAID_BRENAL"))
			.as_deref()
		{
			Ok("individual") => Self::Individual,
			Ok("packed") => Self::Packed,
			_ => Self::Adaptive,
		}
	}
}

#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct PatchStats {
	pub members: usize,
	pub armed: usize,
	pub species: [usize; CharacterSpecies::VALUES.len()],
	pub packs: usize,
	/// Renderable ECS entities, before view culling and render batching.
	pub draws: usize,
	/// CPU payload submitted to ShaderBuffer, excluding mesh data.
	pub uploaded_bytes: usize,
	pub transitions: usize,
	pub coarse: usize,
}

#[derive(Resource, Default)]
pub struct PatchClock(pub u64);

/// Spatial feedback only. Producers use the current fixed tick and world metres.
#[derive(Message, Clone, Copy)]
pub struct PackImpulse {
	pub tick: u64,
	pub center: Vec3,
	pub radius: f32,
	pub strength: f32,
}

impl PackImpulse {
	fn response(self, now: u64, born: u64, root: Vec3) -> f32 {
		if self.tick <= born
			|| self.tick > now
			|| now - self.tick > 2
			|| !(self.radius > 0.
				&& self.strength.is_finite()
				&& self.radius.is_finite()
				&& self.center.is_finite())
		{
			return 0.;
		}
		(1. - root.distance(self.center) / self.radius).clamp(0., 1.) * self.strength.clamp(0., 1.)
	}
}

/// An optional visual allocation for a roster sharing a page with other
/// hosts. It never changes MobId, MobSlot, allegiance or AI ownership.
#[derive(Component, Clone, Copy)]
pub struct CrowdPatch {
	owner: Entity,
	first: usize,
}

impl CrowdPatch {
	pub fn new(owner: Entity, first: usize) -> Self {
		assert!(first < CAP);
		Self { owner, first }
	}

	pub fn lane(&self, slot: u16) -> usize {
		let lane = self.first + usize::from(slot);
		assert!(lane < CAP, "crowd roster exceeded its page");
		lane
	}
}

// Independent actors have no roster slot. Using the full entity key also
// keeps a replacement from inheriting the previous actor's draw state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum PageKey {
	Roster(MobId, u16),
	Shared(Entity),
	Independent(Entity),
}

/// Heading is a direct child. The parent entity generation is the incarnation.
/// Slot, tick and animation memory all die with that incarnation.
#[derive(Component)]
pub struct CrowdMember {
	page: PageKey,
	slot: usize,
	look: Look,
	born: u64,
	tick: u64,
	seed: f32,
	height: f32,
	half: f32,
	radius: f32,
	travel: f32,
	gait_velocity: Vec2,
	last: Vec3,
	health: f32,
	hit: f32,
	support: ground::VisualSupport,
}

fn firearm_anchor(species: CharacterSpecies, hull: LocomotionCapsule) -> PackedFirearmPose {
	use CharacterSpecies::*;
	let (height, reach) = match species {
		Braidman => (0.55, 0.16),
		Brodler => (0.53, 0.16),
		Lero => (0.54, 0.20),
		Spibmom => (0.35, 0.28),
		Tuberwaber => (0.48, 0.16),
		Wumbus => (0.52, 0.39),
		Mygr => (0.51, 0.26),
		_ => return PackedFirearmPose::new(hull),
	};
	PackedFirearmPose::at(hull, Vec3::new(-0.014, height, reach))
}

pub(crate) fn fit_hits(
	commands: &mut Commands,
	body: Entity,
	species: CharacterSpecies,
	variant: usize,
	hull: LocomotionCapsule,
) {
	if species.is_quadruped() && hull.hit_capsule().is_some() {
		let half = hull.half_height();
		commands.entity(body).insert(mesh::hit_shape(
			Look(species, variant),
			half + hull.preview_aabb().max.y,
			half,
		));
	}
}

pub(crate) fn spawn(
	commands: &mut Commands,
	body: Entity,
	recipe: &CharacterSceneRecipe,
	roster: Option<(MobId, MobSlot)>,
	origin: Vec3,
	tick: u64,
	hull: LocomotionCapsule,
) {
	commands.entity(body).insert(ground::CrowdCast::default());
	let facing = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
	let half = hull.half_height();
	let (page, slot) = match roster {
		Some((id, MobSlot(slot))) => {
			(PageKey::Roster(id, slot / CAP as u16), usize::from(slot) % CAP)
		}
		None => (PageKey::Independent(body), 0),
	};
	let variant = if recipe.species == CharacterSpecies::Brenal && roster.is_some() {
		slot % 3
	} else {
		crate::number::index(recipe.num, 0x4b49_4e00, 3)
	};
	fit_hits(commands, body, recipe.species, variant, hull);
	let mut heading = commands.spawn((
		Name::new("Kin crowd heading"),
		ChildOf(body),
		CharacterRoot,
		PackedBody::default(),
		CharacterHeading::from_rotation(facing),
		Transform::from_rotation(facing),
		PlayerYawOwner::Wish,
		CrowdMember {
			page,
			slot,
			look: Look(recipe.species, variant),
			born: tick,
			tick,
			seed: crate::number::index(recipe.num, 0x4252454e, 65536) as f32 / 65536.,
			half,
			radius: hull.radius,
			height: half + hull.preview_aabb().max.y,
			travel: 0.,
			gait_velocity: Vec2::ZERO,
			last: origin,
			health: f32::from(recipe.sheet().health),
			hit: 0.,
			support: default(),
		},
	));
	if recipe.armed() {
		heading.insert(firearm_anchor(recipe.species, hull));
	}
}

fn advance(mut clock: ResMut<PatchClock>) {
	clock.0 += 1;
}

// Track actual displacement, including stops against walls. Never integrate a second root.
fn step(
	clock: Res<PatchClock>,
	time: Res<Time<Fixed>>,
	mut members: Query<(&ChildOf, &mut CrowdMember)>,
	bodies: Query<&Transform, Without<CrowdMember>>,
) {
	for (parent, mut h) in &mut members {
		let Ok(body) = bodies.get(parent.parent()) else { continue };
		// Use the same displacement for stride and gait. Raw post-solver
		// velocity can jump on a ramp even when the capsule barely moves.
		let delta = body.translation.xz() - h.last.xz();
		let distance = delta.length();
		let dt = time.delta_secs();
		let velocity = if dt > 0. && distance < 2. * h.height && distance > 0.08 * dt {
			h.travel = (h.travel + distance / (h.height * 1.16)).fract();
			delta / dt
		} else {
			Vec2::ZERO
		};
		h.gait_velocity = h.gait_velocity.lerp(velocity, 1. - (-dt * 15.).exp());
		h.last = body.translation;
		h.tick = clock.0;
		h.hit = (h.hit - time.delta_secs() * 3.2).max(0.);
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tier {
	Single,
	Near,
	Far,
}
fn tier(mode: BrenalMode, previous: Option<Tier>, distance: f32) -> Tier {
	match mode {
		BrenalMode::Individual => Tier::Single,
		BrenalMode::Packed => Tier::Near,
		BrenalMode::Adaptive => {
			let close = if previous == Some(Tier::Single) { 15. } else { 11. };
			let far = if previous == Some(Tier::Far) { 48. } else { 56. };
			if distance < close {
				Tier::Single
			} else if distance > far {
				Tier::Far
			} else {
				Tier::Near
			}
		}
	}
}

struct Page {
	buffer: Handle<ShaderBuffer>,
	coat: Handle<Coat>,
	records: [Record; CAP],
	grips: [[Vec4; 2]; CAP],
	armed: bool,
	layout: Layout,
	packed: [Option<Arc<Handle<Mesh>>>; 2],
	mask: u16,
	previous: u16,
	tier: Option<Tier>,
	draws: Vec<Entity>,
}

impl Page {
	fn new(buffers: &mut Assets<ShaderBuffer>, coats: &mut Assets<Coat>) -> Self {
		let buffer = buffers.add(ShaderBuffer::from(vec![Vec4::ZERO; WORDS * CAP]));
		let coat = coats.add(Coat { slots: buffer.clone() });
		Self {
			buffer,
			coat,
			records: [[Vec4::ZERO; WORDS]; CAP],
			grips: [[Vec4::ZERO; 2]; CAP],
			armed: false,
			layout: [None; CAP],
			packed: default(),
			mask: 0,
			previous: 0,
			tier: None,
			draws: Vec::new(),
		}
	}

	fn retire(&mut self, commands: &mut Commands) {
		for entity in self.draws.drain(..) {
			commands.entity(entity).try_despawn();
		}
	}

	fn draw(&mut self, commands: &mut Commands, mesh: Handle<Mesh>, offset: usize) {
		self.draws.push(
			commands
				.spawn((
					Name::new("Kin crowd draw"),
					Mesh3d(mesh),
					MeshMaterial3d(self.coat.clone()),
					MeshTag::new(offset as u32),
					Transform::IDENTITY,
				))
				.id(),
		);
	}

	fn bounds(&self, mask: u16) -> Aabb {
		let mut lo = Vec3::splat(f32::INFINITY);
		let mut hi = -lo;
		for i in 0..CAP {
			if mask & (1 << i) == 0 {
				continue;
			}
			let feet = self.records[i][0];
			// Include the sweeping tail/flukes even when the feet leave the frustum.
			let extent = match self.layout[i].expect("live slot").0 {
				CharacterSpecies::Croconot => 2.65,
				CharacterSpecies::Claber | CharacterSpecies::Thumplus => 2.1,
				_ => 1.65,
			};
			let pad = Vec3::splat(extent * feet.w);
			lo = lo.min(feet.truncate() - pad);
			hi = hi.max(feet.truncate() + pad);
		}
		Aabb::from_min_max(lo, hi)
	}

	fn submit(
		&mut self,
		commands: &mut Commands,
		geometry: &mut Templates,
		meshes: &mut Assets<Mesh>,
		next: Tier,
		stats: &mut PatchStats,
	) {
		if self.tier != Some(next) || (next == Tier::Single && self.previous != self.mask) {
			if self.tier.is_some_and(|old| old != next) {
				stats.transitions += 1;
			}
			self.retire(commands);
			match next {
				Tier::Single => {
					for i in 0..CAP {
						if self.mask & (1 << i) != 0 {
							let mesh = geometry.single(meshes, self.layout[i].expect("live slot"));
							self.draw(commands, mesh, i);
						}
					}
				}
				Tier::Near | Tier::Far => {
					let far = next == Tier::Far;
					let mesh = self.packed[usize::from(far)]
						.get_or_insert_with(|| geometry.packed(meshes, self.layout, far))
						.as_ref()
						.clone();
					self.draw(commands, mesh, 0);
				}
			}
			self.tier = Some(next);
		}
		let mut bits = self.mask;
		for &entity in &self.draws {
			let selection = if next == Tier::Single { 1 << bits.trailing_zeros() } else { bits };
			bits &= !selection;
			// The shader writes world positions. Explicit world bounds on identity draws.
			commands.entity(entity).insert(self.bounds(selection));
		}
		stats.draws += self.draws.len();
		stats.coarse += usize::from(next == Tier::Far);
		self.previous = self.mask;
	}
}

#[derive(Resource, Default)]
pub struct Pages {
	geometry: Option<Templates>,
	active: HashMap<PageKey, Page>,
}

impl Pages {
	/// Published slots and render entities before view culling or batching.
	pub fn patch(&self, owner: Entity) -> Option<(u16, &[Entity])> {
		let page = self.active.get(&PageKey::Shared(owner))?;
		Some((page.mask, &page.draws))
	}
}

fn publish(
	mut commands: Commands,
	mode: Res<BrenalMode>,
	clock: Res<PatchClock>,
	time: Res<Time<Fixed>>,
	frame: Res<Time>,
	mut pages: ResMut<Pages>,
	mut stats: ResMut<PatchStats>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut coats: ResMut<Assets<Coat>>,
	mut buffers: ResMut<Assets<ShaderBuffer>>,
	cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
	mut members: Query<(
		&ChildOf,
		&CharacterHeading,
		&mut CrowdMember,
		&PackedBody,
		Option<&PackedFirearmPose>,
		Option<&Visibility>,
	)>,
	bodies: Query<(
		&Transform,
		&WalkableGround,
		Has<Grounded>,
		&Health,
		Option<&Visibility>,
		Option<&PackAttack>,
		Option<&Downed>,
		Option<&MemberOf>,
	)>,
	mut impulses: MessageReader<PackImpulse>,
	patches: Query<&CrowdPatch>,
) {
	let Pages { geometry, active } = &mut *pages;
	*stats = PatchStats::default();
	let events: Vec<_> = impulses.read().copied().collect();
	for page in active.values_mut() {
		page.mask = 0;
		page.armed = false;
	}
	for (parent, heading, mut h, appearance, weapon, visual) in &mut members {
		let Ok((root, ground, grounded, hp, visibility, attack, downed, member)) =
			bodies.get(parent.parent())
		else {
			continue;
		};
		// Publication can run between zero HP and the deferred Downed insert.
		// Keep the lane until the visual itself is hidden or retired.
		if visibility == Some(&Visibility::Hidden) || visual == Some(&Visibility::Hidden) {
			continue;
		}

		if hp.current < h.health {
			h.hit = 1.;
		}
		h.health = hp.current;
		for event in &events {
			h.hit = h.hit.max(event.response(clock.0, h.born, root.translation));
		}
		let (key, lane) = member
			.and_then(|member| {
				patches
					.get(member.mob)
					.ok()
					.map(|patch| (PageKey::Shared(patch.owner), patch.lane(member.slot)))
			})
			.unwrap_or((h.page, h.slot));
		let page = active.entry(key).or_insert_with(|| Page::new(&mut buffers, &mut coats));
		// Keep empty lanes after a death. Their records are zeroed below.
		// Only a different look or a newly occupied lane changes geometry.
		if page.layout[lane] != Some(h.look) {
			page.layout[lane] = Some(h.look);
			page.packed = default();
			page.tier = None;
		}
		page.mask |= 1 << lane;
		stats.species[h.look.0 as usize] += 1;
		let (normal, contact) = h.support.follow(ground.normal, grounded, frame.delta_secs());
		// Contact on the lower hemisphere, including on ramps and on bridges.
		let feet = root.translation - Vec3::Y * (h.half - h.radius) - normal * h.radius;
		// Unarmed pages keep the pilot's 960 byte payload. Armed pages
		// append two normalized socket positions per lane. A negative
		// tick encodes a valid grip pair, including at tick zero.
		let mut tick = (h.tick & 0xffffff) as f32;
		if let Some(hands) = weapon.filter(|_| downed.is_none()).and_then(PackedFirearmPose::hands)
		{
			let right = normal.cross(heading.0).normalize_or_zero();
			let forward = right.cross(normal);
			page.grips[lane] = hands.map(|hand| {
				let d = (hand - feet) / h.height;
				Vec4::new(d.dot(right), d.dot(normal), d.dot(forward), 0.)
			});
			tick = -1. - tick;
			page.armed = true;
			stats.armed += 1;
		} else {
			page.grips[lane] = [Vec4::ZERO; 2];
		}
		// Reuse the strike channel. A downed body has no strike left and
		// its visual is owned by the existing corpse/dissolve lifetime.
		let phase = match downed {
			Some(death) => -((frame.elapsed_secs() - death.at) / 0.73).clamp(0.001, 1.),
			None => attack.map_or(0., PackAttack::phase),
		};
		// A dissolving lane no longer needs HP. Keep the five-word stride.
		let paint =
			if appearance.dissolve > 0. { -appearance.dissolve } else { hp.current / hp.max };
		page.records[lane] = [
			feet.extend(h.height),
			heading.0.extend(h.travel),
			Vec4::new(h.gait_velocity.x, phase, h.gait_velocity.y, h.seed),
			normal.extend(h.hit),
			Vec4::new(time.elapsed_secs_wrapped(), contact, tick, paint),
		];
		stats.members += 1;
	}
	active.retain(|key, page| {
		if page.mask == 0 {
			page.retire(&mut commands);
			return false;
		}
		stats.packs += 1;
		let templates = geometry.get_or_insert_with(Templates::default);
		let mut distance = f32::INFINITY;
		for i in 0..CAP {
			if page.mask & (1 << i) == 0 {
				page.records[i] = [Vec4::ZERO; WORDS];
				page.grips[i] = [Vec4::ZERO; 2];
				continue;
			}
			if *mode == BrenalMode::Adaptive {
				for (view, camera) in &cameras {
					if camera.is_active {
						distance = distance
							.min(view.translation().distance(page.records[i][0].truncate()));
					}
				}
			}
		}
		// Shared street patches stay packed at close range. Retain the
		// adaptive far mesh and the explicit individual comparison mode.
		let next = match (key, *mode, tier(*mode, page.tier, distance)) {
			(PageKey::Shared(_), BrenalMode::Adaptive, Tier::Single) => Tier::Near,
			(_, _, tier) => tier,
		};
		page.submit(&mut commands, templates, &mut meshes, next, &mut stats);
		let rows = page.records.as_flattened();
		let grips = if page.armed { page.grips.as_flattened() } else { &[] };
		if !buffers
			.get(&page.buffer)
			.and_then(|b| b.cast_slice::<Vec4>())
			.is_some_and(|old| {
				old.len() == rows.len() + grips.len()
					&& old.starts_with(rows)
					&& old.ends_with(grips)
			}) {
			let mut buf = buffers.get_mut(&page.buffer).expect("live page owns buffer");
			buf.clear();
			buf.extend_from_slice(rows);
			buf.extend_from_slice(grips);
			stats.uploaded_bytes += std::mem::size_of_val(rows) + std::mem::size_of_val(grips);
		}
		true
	});
	if let Some(geometry) = geometry {
		geometry.prune();
	}
}

pub struct BrenalPlugin(pub BrenalMode);
impl Plugin for BrenalPlugin {
	fn build(&self, app: &mut App) {
		ground::install(app);
		bevy::asset::embedded_asset!(app, "brenal/coat.wesl");
		app.insert_resource(self.0)
			.init_resource::<Pages>()
			.init_resource::<PatchStats>()
			.init_resource::<PatchClock>()
			.add_message::<PackImpulse>()
			.add_plugins(MaterialPlugin::<Coat>::default())
			.add_systems(FixedLast, (advance, step).chain())
			.add_systems(
				PostUpdate,
				publish
					.before(AssetEventSystems)
					.before(VisibilitySystems::CalculateBounds)
					.before(bevy::transform::TransformSystems::Propagate),
			);
	}
}

#[cfg(test)]
mod tests;
