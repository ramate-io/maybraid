//! Bounded, presentation-only contact history. Physics continues to query resting columns.

use bevy::{prelude::*, transform::TransformSystems};
use lod::hcsg::HcsgDemand;
use terrain_shaders::{
	RefractionWater, WaterDisturbanceGpu, WaterDisturbanceUniform, MAX_WATER_DISTURBANCES,
};

use crate::water::WaterSurfaceSample;
use crate::{DurhamSurface, WaterColumn, WaterMeshAssets};

pub const WATER_HISTORY_LIMIT: usize = 64;
pub const WATER_ACTOR_LIMIT: usize = 64;
pub const WATER_EMISSION_LIMIT: usize = 2;

/// Distinguishes unpublished water from a known dry column during streaming.
pub enum WaterContactQuery {
	Unpublished,
	Dry,
	Wet(WaterSurfaceSample),
}
const MAX_GAP: f32 = 0.5;
const TELEPORT_DISTANCE: f32 = 16.0;
const MASK_SIDE: usize = 16;
const MASK_SPACING: f32 = 0.5;
const LIFETIME: f32 = 2.4;
const WAVE_SPEED: f32 = 1.35;

/// Opt-in interaction hull. `offset` identifies the foot/contact point in local space.
/// Set `step_sequence` from a footfall event source when available. Moving shallow
/// contacts otherwise emit steps by distance; a still actor never emits periodic rings.
#[derive(Component, Clone, Copy, Debug)]
#[require(WaterContactState)]
pub struct WaterInteractor {
	pub offset: Vec3,
	pub height: f32,
	pub radius: f32,
	pub wake_spacing: f32,
	pub step_sequence: u64,
}

impl Default for WaterInteractor {
	fn default() -> Self {
		Self { offset: Vec3::ZERO, height: 1.8, radius: 0.3, wake_spacing: 0.7, step_sequence: 0 }
	}
}

impl WaterInteractor {
	pub fn capsule(radius: f32, height: f32) -> Self {
		Self { offset: Vec3::NEG_Y * height * 0.5, height, radius, ..Self::default() }
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterDisturbanceKind {
	Step,
	Impact,
	Wake,
}

impl WaterDisturbanceKind {
	fn shader_value(self) -> f32 {
		match self {
			Self::Step => 0.0,
			Self::Impact => 1.0,
			Self::Wake => 2.0,
		}
	}
	fn priority(self) -> u8 {
		match self {
			Self::Impact => 0,
			Self::Step => 1,
			Self::Wake => 2,
		}
	}
}

#[derive(Clone, Copy, Debug)]
struct ContactFrame {
	point: Vec3,
	time: f32,
	touching: bool,
	body: u32,
}

/// Per-actor state is removed with its owner; no unbounded entity-history map.
#[derive(Component, Default, Debug)]
pub struct WaterContactState {
	previous: Option<ContactFrame>,
	travel: f32,
	step_sequence: u64,
}

#[derive(Clone, Copy, Debug)]
struct ContactEmission {
	origin: Vec3,
	velocity: Vec2,
	drift: Vec2,
	body: u32,
	radius: f32,
	strength: f32,
	kind: WaterDisturbanceKind,
}

impl WaterContactState {
	fn reset(&mut self) {
		*self = Self::default();
	}

	/// A failed query does not advance the last valid pose, preventing false re-entry.
	fn advance(
		&mut self,
		point: Vec3,
		actor: WaterInteractor,
		now: f32,
		mut sample: impl FnMut(Vec2) -> Result<Option<WaterSurfaceSample>, ()>,
	) -> Vec<ContactEmission> {
		if !point.is_finite() || !now.is_finite() {
			self.reset();
			return Vec::new();
		}
		if self.previous.is_some_and(|last| {
			now < last.time
				|| now - last.time > MAX_GAP
				|| point.distance(last.point) > TELEPORT_DISTANCE
		}) {
			self.reset();
		}
		let previous = self.previous;
		let from = previous.map(|last| last.point).unwrap_or(point);
		let dt = previous.map(|last| now - last.time).unwrap_or(0.0).max(0.001);
		let velocity = (point - from) / dt;
		let count = ((point.xz().distance(from.xz()) / 0.5).ceil() as usize).clamp(1, 32);
		// Query the complete bounded sweep before changing state. A busy intermediate
		// tile defers the entire contact instead of creating a discontinuous trail.
		let mut samples = Vec::with_capacity(count);
		for i in 1..=count {
			let p = from.lerp(point, i as f32 / count as f32);
			match sample(p.xz()) {
				Ok(water) => samples.push((p, water)),
				Err(()) => return Vec::new(),
			}
		}
		let mut touching = previous.is_some_and(|last| last.touching);
		let mut body = previous.map(|last| last.body).unwrap_or(0);
		let mut last_point = from;
		let mut emissions = Vec::with_capacity(4);
		let explicit_step = previous.is_some() && actor.step_sequence != self.step_sequence;
		for (p, water) in samples {
			let Some(water) = water.filter(|w| w.clearance > 0.0 && w.surface.is_finite()) else {
				touching = false;
				self.travel = 0.0;
				last_point = p;
				continue;
			};
			let compatible = body == 0 || water.body_key == 0 || body == water.body_key;
			let margin = if touching && compatible { 0.08 } else { 0.025 };
			let intersects = p.y <= water.surface + margin
				&& p.y + actor.height.max(0.0) >= water.surface - margin;
			let crossed = (!touching || !compatible)
				&& last_point.y > water.surface + 0.025
				&& p.y <= water.surface;
			let entered = (!touching || !compatible) && intersects;
			let segment = p.xz().distance(last_point.xz());
			let traveled_before = self.travel;
			if intersects && touching && compatible {
				self.travel += segment;
			}
			let spaced = self.travel >= actor.wake_spacing.max(0.25);
			let kind = if previous.is_some() && crossed {
				Some(WaterDisturbanceKind::Impact)
			} else if previous.is_some() && entered {
				Some(WaterDisturbanceKind::Step)
			} else if intersects && ((explicit_step && emissions.is_empty()) || spaced) {
				Some(if water.clearance <= 0.6 || explicit_step {
					WaterDisturbanceKind::Step
				} else {
					WaterDisturbanceKind::Wake
				})
			} else {
				None
			};
			if let Some(kind) = kind.filter(|_| emissions.len() < 4) {
				let impact = kind == WaterDisturbanceKind::Impact;
				let t = if impact {
					((last_point.y - water.surface) / (last_point.y - p.y).max(0.001))
						.clamp(0.0, 1.0)
				} else if spaced && !entered {
					((actor.wake_spacing.max(0.25) - traveled_before) / segment.max(0.001))
						.clamp(0.0, 1.0)
				} else {
					1.0
				};
				let xz = last_point.xz().lerp(p.xz(), t);
				emissions.push(ContactEmission {
					origin: Vec3::new(xz.x, water.surface, xz.y),
					velocity: velocity.xz(),
					drift: water.velocity.clamp_length_max(0.5),
					body: water.body_key,
					radius: actor.radius.clamp(0.05, 0.65),
					kind,
					strength: if impact {
						(0.18 + velocity.y.abs() * 0.025).min(0.65)
					} else {
						0.16
					},
				});
				self.travel = if spaced { self.travel % actor.wake_spacing.max(0.25) } else { 0.0 };
			}
			touching = intersects;
			body = water.body_key;
			if !touching {
				self.travel = 0.0;
			}
			last_point = p;
		}
		self.step_sequence = actor.step_sequence;
		self.previous = Some(ContactFrame { point, time: now, touching, body });
		emissions
	}
}

/// A fixed 8 m square around an event, never a global spatial index. A texel is
/// admitted only if its corners and center are wet at the resting event level.
/// Supercover rays discard texels hidden behind dry land, including peninsulas.
/// Features thinner than the 0.5 m sample spacing remain a documented limitation.
#[derive(Clone, Copy, Debug)]
struct WetVisibility {
	min: Vec2,
	bits: [u32; 8],
}

impl WetVisibility {
	fn build(origin: Vec3, mut column: impl FnMut(Vec2) -> Option<WaterColumn>) -> Self {
		let min = origin.xz() - Vec2::splat(MASK_SIDE as f32 * MASK_SPACING * 0.5);
		let mut vertices = [[false; MASK_SIDE + 1]; MASK_SIDE + 1];
		let mut wet = [[false; MASK_SIDE]; MASK_SIDE];
		let agrees = |c: Option<WaterColumn>| {
			c.is_some_and(|c| c.depth() > 0.02 && (c.surface - origin.y).abs() < 0.35)
		};
		for (z, row) in vertices.iter_mut().enumerate() {
			for (x, v) in row.iter_mut().enumerate() {
				*v = agrees(column(min + Vec2::new(x as f32, z as f32) * MASK_SPACING));
			}
		}
		for (z, row) in wet.iter_mut().enumerate() {
			for (x, v) in row.iter_mut().enumerate() {
				*v = vertices[z][x]
					&& vertices[z][x + 1]
					&& vertices[z + 1][x]
					&& vertices[z + 1][x + 1]
					&& agrees(column(
						min + (Vec2::new(x as f32, z as f32) + Vec2::splat(0.5)) * MASK_SPACING,
					));
			}
		}
		let mut result = Self { min, bits: [0; 8] };
		for z in 0..MASK_SIDE {
			for x in 0..MASK_SIDE {
				if Self::visible(&wet, IVec2::new(x as i32, z as i32)) {
					let bit = z * MASK_SIDE + x;
					result.bits[bit / 32] |= 1 << (bit % 32);
				}
			}
		}
		result
	}

	fn visible(wet: &[[bool; MASK_SIDE]; MASK_SIDE], target: IVec2) -> bool {
		// The event lies exactly on the central vertex. Offset very slightly toward
		// the destination so all four source quadrants can contribute at a bank.
		let center = Vec2::splat(8.0);
		let delta = target.as_vec2() + Vec2::splat(0.5) - center;
		let start = center + delta * 0.0001;
		let mut tile = start.floor().as_ivec2();
		let step =
			IVec2::new(if delta.x > 0.0 { 1 } else { -1 }, if delta.y > 0.0 { 1 } else { -1 });
		let stride = delta.abs().recip();
		let boundary = tile.as_vec2()
			+ Vec2::new(if step.x > 0 { 1.0 } else { 0.0 }, if step.y > 0 { 1.0 } else { 0.0 });
		let mut next = (boundary - start) / delta;
		let is_wet = |p: IVec2| {
			p.x >= 0 && p.y >= 0 && p.x < 16 && p.y < 16 && wet[p.y as usize][p.x as usize]
		};
		for _ in 0..32 {
			if !is_wet(tile) {
				return false;
			}
			if tile == target {
				return true;
			}
			if (next.x - next.y).abs() < 0.00001 {
				if !is_wet(tile + IVec2::new(step.x, 0)) || !is_wet(tile + IVec2::new(0, step.y)) {
					return false;
				}
				tile += step;
				next += stride;
			} else if next.x < next.y {
				tile.x += step.x;
				next.x += stride.x;
			} else {
				tile.y += step.y;
				next.y += stride.y;
			}
		}
		false
	}

	fn contains(&self, point: Vec2) -> bool {
		let tile = ((point - self.min) / MASK_SPACING).floor().as_ivec2();
		if tile.x < 0 || tile.y < 0 || tile.x >= 16 || tile.y >= 16 {
			return false;
		}
		let index = (tile.y * 16 + tile.x) as usize;
		self.bits[index / 32] & (1 << (index % 32)) != 0
	}
}

#[derive(Clone, Debug)]
pub struct WaterDisturbance {
	pub origin: Vec3,
	pub birth: f32,
	pub radius: f32,
	pub strength: f32,
	pub kind: WaterDisturbanceKind,
	pub velocity: Vec2,
	pub drift: Vec2,
	pub body_key: u32,
	serial: u64,
	mask: WetVisibility,
}

impl WaterDisturbance {
	pub fn expanding_radius(&self, now: f32) -> f32 {
		self.radius + (now - self.birth).clamp(0.0, LIFETIME) * WAVE_SPEED + 0.4
	}
	fn gpu(&self) -> WaterDisturbanceGpu {
		let heading = self.velocity.normalize_or_zero();
		WaterDisturbanceGpu {
			origin_birth: self.origin.extend(self.birth),
			motion: Vec4::new(self.drift.x, self.drift.y, heading.x, heading.y),
			shape: Vec4::new(self.radius, self.strength, self.kind.shader_value(), LIFETIME),
			domain: Vec4::new(self.mask.min.x, self.mask.min.y, MASK_SPACING, self.body_key as f32),
			wet_bits: [
				UVec4::from_array(self.mask.bits[..4].try_into().unwrap_or([0; 4])),
				UVec4::from_array(self.mask.bits[4..].try_into().unwrap_or([0; 4])),
			],
		}
	}
}

/// At most 64 retained events, of which at most 16 are uploaded. Expires even
/// without actors, during storage contention, and when water cells disappear.
#[derive(Resource, Default, Debug)]
pub struct WaterInteractionHistory {
	records: Vec<WaterDisturbance>,
	epoch: Option<u64>,
	serial: u64,
}

impl WaterInteractionHistory {
	fn sync_epoch(&mut self, epoch: Option<u64>) -> bool {
		if self.epoch == epoch {
			return false;
		}
		self.records.clear();
		self.epoch = epoch;
		true
	}

	pub fn records(&self) -> &[WaterDisturbance] {
		&self.records
	}

	pub fn expire(&mut self, now: f32) {
		self.records.retain(|event| now >= event.birth && now - event.birth < LIFETIME);
	}
	fn push(&mut self, emission: ContactEmission, now: f32, mask: WetVisibility) {
		if self.records.len() >= WATER_HISTORY_LIMIT {
			self.records.remove(0);
		}
		self.serial = self.serial.wrapping_add(1);
		self.records.push(WaterDisturbance {
			origin: emission.origin,
			birth: now,
			radius: emission.radius,
			strength: emission.strength,
			kind: emission.kind,
			velocity: emission.velocity,
			drift: emission.drift,
			body_key: emission.body,
			serial: self.serial,
			mask,
		});
	}
	fn select(
		&self,
		now: f32,
		eye: Vec3,
		visible: impl Fn(Vec3, f32) -> bool,
	) -> WaterDisturbanceUniform {
		let mut selected: Vec<_> = self
			.records
			.iter()
			.filter(|event| {
				let center = event.origin
					+ Vec3::new(event.drift.x, 0.0, event.drift.y) * (now - event.birth);
				visible(center, event.expanding_radius(now))
			})
			.collect();
		selected.sort_by(|a, b| {
			a.kind
				.priority()
				.cmp(&b.kind.priority())
				.then_with(|| {
					a.origin.distance_squared(eye).total_cmp(&b.origin.distance_squared(eye))
				})
				.then_with(|| a.serial.cmp(&b.serial))
		});
		let mut uniform = WaterDisturbanceUniform::default();
		uniform.meta = Vec4::new(selected.len().min(MAX_WATER_DISTURBANCES) as f32, now, 0.0, 0.0);
		for (dst, event) in uniform.events.iter_mut().zip(selected) {
			*dst = event.gpu();
		}
		uniform
	}
}

/// Diagnostics are cumulative; memory/query budgets do not grow with saturation.
#[derive(Resource, Default, Debug)]
pub struct WaterInteractionStats {
	pub emitted: u64,
	pub dropped: u64,
	pub active: usize,
	pub upload_bytes: usize,
	pub queries_this_frame: usize,
	pub cpu_micros: u64,
}

pub struct WaterInteractionPlugin;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WaterInteractionSystems;

impl Plugin for WaterInteractionPlugin {
	fn build(&self, app: &mut App) {
		app.init_resource::<WaterInteractionHistory>()
			.init_resource::<WaterInteractionStats>()
			.add_systems(
				PostUpdate,
				update_water_interactions
					.in_set(WaterInteractionSystems)
					.after(TransformSystems::Propagate),
			);
	}
}

fn update_water_interactions(
	time: Res<Time>,
	surface: Option<DurhamSurface>,
	demand: Option<Res<HcsgDemand>>,
	mut history: ResMut<WaterInteractionHistory>,
	mut stats: ResMut<WaterInteractionStats>,
	mut actors: Query<(Entity, &GlobalTransform, &WaterInteractor, &mut WaterContactState)>,
	cameras: Query<(&Camera, &Projection, &GlobalTransform), With<Camera3d>>,
	assets: Option<Res<WaterMeshAssets>>,
	materials: Option<ResMut<Assets<RefractionWater>>>,
) {
	let started = std::time::Instant::now();
	let mut query_count = 0;
	let now = time.elapsed_secs();
	history.expire(now);
	let epoch = demand.as_ref().map(|d| d.try_epoch().ok().or(history.epoch)).unwrap_or(None);
	if history.sync_epoch(epoch) {
		for (_, _, _, mut state) in &mut actors {
			state.reset();
		}
	}
	// Bounded deterministic admission: retain the lowest entity ids even if
	// archetypes move. Every other actor's stale state expires before re-admission.
	let mut admitted = Vec::with_capacity(WATER_ACTOR_LIMIT + 1);
	for (entity, _, _, _) in &actors {
		let slot = admitted
			.binary_search_by_key(&entity.to_bits(), |e: &Entity| e.to_bits())
			.unwrap_or_else(|i| i);
		if slot < WATER_ACTOR_LIMIT {
			admitted.insert(slot, entity);
			admitted.truncate(WATER_ACTOR_LIMIT);
		}
	}
	let mut budget = WATER_EMISSION_LIMIT;
	if let Some(surface) = surface {
		for entity in admitted {
			let Ok((_, transform, actor, mut state)) = actors.get_mut(entity) else {
				continue;
			};
			let point = transform.transform_point(actor.offset);
			let emissions = state.advance(point, *actor, now, |xz| {
				query_count += 1;
				match surface.water_contact_at(xz) {
					Ok(WaterContactQuery::Wet(sample)) => Ok(Some(sample)),
					Ok(WaterContactQuery::Dry) => Ok(None),
					_ => Err(()),
				}
			});
			for emission in emissions {
				if budget == 0 {
					stats.dropped += 1;
					continue;
				}
				budget -= 1;
				let mask = WetVisibility::build(emission.origin, |xz| {
					query_count += 1;
					surface.water_column_at(xz).ok().flatten()
				});
				if mask.bits.iter().all(|word| *word == 0) {
					stats.dropped += 1;
					continue;
				}
				history.push(emission, now, mask);
				stats.emitted += 1;
			}
		}
	}
	let active_camera = cameras.iter().find(|(camera, _, _)| camera.is_active);
	let uniform = if let Some((_, projection, transform)) = active_camera {
		let matrix = projection.get_clip_from_view() * transform.to_matrix().inverse();
		let rows = matrix.transpose();
		let planes = [
			rows.w_axis + rows.x_axis,
			rows.w_axis - rows.x_axis,
			rows.w_axis + rows.y_axis,
			rows.w_axis - rows.y_axis,
			rows.z_axis,
			rows.w_axis - rows.z_axis,
		];
		history.select(now, transform.translation(), |center, radius| {
			planes
				.iter()
				.all(|plane| plane.dot(center.extend(1.0)) >= -radius * plane.truncate().length())
		})
	} else {
		WaterDisturbanceUniform { meta: Vec4::new(0.0, now, 0.0, 0.0), ..default() }
	};
	stats.active = uniform.meta.x as usize;
	stats.upload_bytes = std::mem::size_of::<WaterDisturbanceUniform>();
	stats.queries_this_frame = query_count;
	if let (Some(assets), Some(mut materials)) = (assets, materials) {
		if let Some(mut material) = materials.get_mut(&assets.material) {
			material.disturbances = uniform;
		}
	}
	stats.cpu_micros = started.elapsed().as_micros() as u64;
}

#[cfg(test)]
mod tests;
