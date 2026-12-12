//! Non-contact herd emission driven by world snapshots from the caller.
mod emission;
mod group;
mod terrain;

pub use crate::effects::herd_dust::{
	emission::{EmitterInput, Ground},
	group::BodyExtent,
	terrain::{GroundSample, Heightfield},
};

use crate::{
	composition::LiveDensityPart,
	effects::{
		cartoon_dust::CartoonDust,
		herd_dust::{
			emission::{Birth, DistanceEmitter},
			group::{Formation, Group},
		},
		runtime_dust::{combined::DUST_DENSITIES, wave::smooth, MotionPreset, PresetDust},
	},
	parts::live_density::{
		asset::CombinedAsset,
		render::{CombinedQuality, Primitive},
		DensityMotion, DensityProgram,
	},
	spawn::spawn_vfx,
	EffectDefinition, EffectLayer, LayerMotion, MeshPart, ScalarCurve, VfxInstance, VfxSpawn,
};
use bevy::{math::DVec3, prelude::*};
use std::{
	collections::HashMap,
	sync::{Arc, RwLock},
};

const MAX_PUFFS: usize = 32;
const MAX_ACTORS: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
	Trail,
	Cloud,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
	Cartoon,
	Combined,
}

/// Controller configuration. Spacing is measured in world metres.
#[derive(Clone, Copy, Debug)]
pub struct HerdSettings {
	pub mode: Mode,
	pub style: Style,
	pub spacing: f64,
	pub coverage: f64,
}

impl HerdSettings {
	pub fn with_preset(self, preset: MotionPreset) -> PresetDust<Self> {
		PresetDust { settings: self, preset }
	}

	fn trail_timing(
		self,
		preset: MotionPreset,
		actors: &[(EmitterInput, BodyExtent)],
	) -> (f64, f64) {
		let spacing = self.spacing.clamp(0.15, 2.);
		let (spacing, life) = match preset {
			MotionPreset::A => return (spacing, 1.15),
			MotionPreset::B => (spacing * 2.95, 0.76),
			MotionPreset::C => (spacing * 0.82, 1.29),
		};
		let combined_speed: f64 = actors
			.iter()
			.filter(|(actor, _)| actor.ground.grounded && !actor.discontinuous)
			.map(|(actor, _)| actor.velocity.xz().length().min(8.))
			.sum();
		// Leave five slots for stagger and turns. 0.85 is the shortest seeded
		// spacing multiplier, so steady emitters do not fight over the last slots.
		(spacing.max(combined_speed * life / ((MAX_PUFFS - 5) as f64 * 0.85)), life)
	}

	pub fn name(self) -> &'static str {
		match (self.style, self.mode) {
			(Style::Cartoon, Mode::Trail) => "cartoon-herd-trail",
			(Style::Combined, Mode::Trail) => "combined-herd-trail",
			(Style::Cartoon, Mode::Cloud) => "cartoon-herd-cloud",
			(Style::Combined, Mode::Cloud) => "combined-herd-cloud",
		}
	}
}

#[derive(Clone, Debug, Component, Default)]
pub struct HerdInput {
	/// World ground-contact samples and measured world support extents, one entry per stable ID.
	pub actors: Vec<(EmitterInput, BodyExtent)>,
	/// Terrain snapshot must also cover the dust already released.
	pub terrain: Option<Arc<Heightfield>>,
	pub emitting: bool,
	/// Signal the end of this emitter. Existing dust drains and then the effect ends.
	pub finished: bool,
}

impl Formation {
	fn trail(mut birth: Birth, extent: BodyExtent, life: f64, preset: MotionPreset) -> Self {
		let mut size = (extent.height * 0.23).clamp(0.13, 0.33);
		if preset != MotionPreset::A {
			let heading = (birth.velocity * DVec3::new(1., 0., 1.)).normalize_or(DVec3::X);
			let footprint = extent.footprint.min(extent.height * 0.5);
			let rear = if preset == MotionPreset::B {
				0.25 + 0.72 * footprint
			} else {
				0.32 + 0.85 * footprint
			};
			birth.position -= heading * rear;
			if preset == MotionPreset::B {
				let side = if birth.seed & 1 == 0 { 1. } else { -1. };
				birth.position += DVec3::Y.cross(heading) * (side * footprint * 0.65);
			}
			size *= (footprint / 0.18).sqrt().clamp(0.80, 1.40);
		}
		Self { birth, size, life }
	}
}

#[derive(Clone, Copy)]
struct Puff {
	position: DVec3,
	velocity: DVec3,
	ground: f64,
	normal: DVec3,
	born: f64,
	life: f64,
	size: f32,
	seed: u32,
	visual: Option<Entity>,
	heading: Vec3,
}
impl Puff {
	fn pose(self, age: f64, mode: Mode, preset: MotionPreset) -> Transform {
		let t = ((age - self.born) / self.life).clamp(0., 1.) as f32;
		let mut position = self.position.as_vec3();
		position.y = position.y.max(self.ground as f32) + 0.08 * smooth(t / 0.38);
		let scale =
			self.size * (0.23 + 0.77 * smooth(t / 0.28)) * (1. - 0.35 * smooth((t - 0.7) / 0.3));
		let ground_rotation = Quat::from_rotation_arc(Vec3::Y, self.normal.as_vec3());
		let yaw = self.seed as f32 * 1e-5 + 0.26 * t;
		let mut pose = Transform::from_translation(position)
			.with_rotation(ground_rotation * Quat::from_rotation_y(yaw))
			.with_scale(Vec3::new(scale, scale * 0.66, scale));
		match (mode, preset) {
			(_, MotionPreset::A) => {}
			(Mode::Trail, MotionPreset::B) => pose.scale *= Vec3::new(1.13, 0.88, 1.13),
			(Mode::Trail, MotionPreset::C) => {
				let heading = self.heading.z.atan2(self.heading.x);
				pose.rotation =
					ground_rotation * Quat::from_rotation_y(-heading + 0.15 * yaw.sin());
				pose.scale *= Vec3::new(2.12, 0.90, 1.21);
			}
			(Mode::Cloud, MotionPreset::B) => {
				pose.scale *= Vec3::new(1.28, 0.49, 1.28);
				pose.translation.y -= 0.036 * smooth(t / 0.38);
			}
			(Mode::Cloud, MotionPreset::C) => {
				let lift = smooth(t / 0.30) * (1. - smooth((t - 0.57) / 0.43));
				let axis = self.heading.cross(Vec3::Y).normalize_or(Vec3::Z);
				pose.translation += self.normal.as_vec3() * self.size * 0.22 * lift;
				pose.rotation = Quat::from_axis_angle(axis, 0.49 * lift) * pose.rotation;
				pose.scale *= Vec3::new(1.08, 1. + 0.54 * lift, 1.10);
			}
		}
		pose
	}
}

#[derive(Component)]
pub struct HerdDust {
	settings: HerdSettings,
	preset: MotionPreset,
	seed: u32,
	spawn: VfxSpawn,
	last: f64,
	emitters: HashMap<u32, DistanceEmitter>,
	formation: Group,
	puffs: Vec<Puff>,
	density: Arc<RwLock<Vec<Primitive>>>,
}
// Dust has ownership without inheriting a moving herd's transform.
#[derive(Component)]
#[relationship(relationship_target = ReleasedPuffs)]
struct ReleasedBy(Entity);

#[derive(Component)]
#[relationship_target(relationship = ReleasedBy, linked_spawn)]
struct ReleasedPuffs(Vec<Entity>);

struct HerdField(Arc<RwLock<Vec<Primitive>>>);
impl DensityMotion for HerdField {
	fn sample(&mut self, _: f32, _: &CombinedAsset, output: &mut Vec<Primitive>) {
		if let Ok(snapshot) = self.0.read() {
			output.extend_from_slice(&snapshot);
		}
	}
}

impl HerdDust {
	const HOST_LIFETIME: f32 = 1_000_000.;

	/// Create a controller at world identity. Update the returned entity's
	/// `HerdInput` with world-space samples, or despawn it to cancel immediately.
	/// Requires `HerdDustPlugin` alongside `VfxPlugin`.
	pub fn spawn(
		commands: &mut Commands,
		settings: impl Into<PresetDust<HerdSettings>>,
		spawn: VfxSpawn,
	) -> Entity {
		let PresetDust { settings, preset } = settings.into();
		let spawn = spawn.resolved();
		let density = Arc::new(RwLock::new(Vec::with_capacity(MAX_PUFFS * 3)));
		let layers = (settings.style == Style::Combined).then(|| {
			let snapshot = density.clone();
			EffectLayer::live_density(LiveDensityPart {
				path: DUST_DENSITIES.into(),
				duration: Self::HOST_LIFETIME,
				quality: CombinedQuality::Default,
				program: DensityProgram::new(move |_, _, _| HerdField(snapshot.clone())),
			})
		});
		let definition = EffectDefinition::new(settings.name(), layers);
		let root = spawn_vfx(commands, &definition, spawn.clone());
		commands.entity(root).insert((
			HerdInput::default(),
			Self {
				settings,
				preset,
				seed: spawn.resolved_seed() as u32,
				spawn,
				last: 0.,
				emitters: HashMap::new(),
				formation: Group::default(),
				puffs: Vec::with_capacity(MAX_PUFFS),
				density,
			},
		));
		// Cartoon has no persistent layer. Keep its shared clock alive until the
		// controller finishes, as with the Combined field.
		if settings.style == Style::Cartoon {
			commands.entity(root).queue(|mut entity: EntityWorldMut| {
				if let Some(mut instance) = entity.get_mut::<VfxInstance>() {
					instance.duration = Self::HOST_LIFETIME;
				}
			});
		}
		root
	}
}

/// Opt-in world-space herd controller. Install with the shared `VfxPlugin`.
pub struct HerdDustPlugin;

impl Plugin for HerdDustPlugin {
	fn build(&self, app: &mut App) {
		app.add_systems(Update, tick.after(crate::lifecycle::tick_vfx_instances));
	}
}

fn tick(
	mut commands: Commands,
	mut controllers: Query<(Entity, &VfxInstance, &HerdInput, &GlobalTransform, &mut HerdDust)>,
	mut transforms: Query<&mut Transform, With<ReleasedBy>>,
) {
	for (entity, root, input, transform, mut state) in &mut controllers {
		if input.finished && state.puffs.is_empty() {
			commands.entity(entity).try_despawn();
			continue;
		}
		if !root.armed {
			continue;
		}
		let now = f64::from(root.age);
		let dt = now - state.last;
		if dt <= 0. {
			continue;
		}
		state.last = now;
		let terrain = input.terrain.as_deref();
		state.puffs.retain(|puff| {
			let live = now < puff.born + puff.life;
			if !live {
				if let Some(visual) = puff.visual {
					commands.entity(visual).try_despawn();
				}
			}
			live
		});
		if input.finished && state.puffs.is_empty() {
			commands.entity(entity).try_despawn();
			continue;
		}
		let actors = input
			.actors
			.iter()
			.copied()
			.filter(|(e, b)| {
				e.position.is_finite()
					&& e.velocity.is_finite()
					&& e.ground.normal.is_finite()
					&& b.height.is_finite()
					&& b.height > 0.
					&& b.footprint.is_finite()
					&& b.footprint > 0.
			})
			.take(MAX_ACTORS)
			.collect::<Vec<_>>();
		let enabled = input.emitting && !input.finished;
		let state = &mut *state;
		let formations = match state.settings.mode {
			Mode::Cloud => state.formation.sample(
				now,
				dt,
				&actors,
				state.seed,
				enabled,
				state.settings.coverage,
				state.preset,
			),
			Mode::Trail => {
				let (spacing, life) = state.settings.trail_timing(state.preset, &actors);
				state.emitters.retain(|id, _| actors.iter().any(|(e, _)| e.id == *id));
				let mut out = Vec::new();
				for (mut actor, extent) in actors {
					actor.discontinuous |= !enabled;
					let mut births = Vec::<Birth>::new();
					state
						.emitters
						.entry(actor.id)
						.or_insert_with(|| DistanceEmitter::new(state.seed, actor.id))
						.sample(now, actor, spacing, &mut births);
					out.extend(
						births
							.into_iter()
							.map(|birth| Formation::trail(birth, extent, life, state.preset)),
					);
				}
				out
			}
		};
		for Formation { birth, size, life } in
			formations.into_iter().take(MAX_PUFFS - state.puffs.len())
		{
			let Some(ground) = terrain.and_then(|t| t.sample(birth.position)) else {
				continue;
			};
			let mut puff = Puff {
				position: ground.point,
				normal: ground.normal,
				ground: ground.point.y,
				velocity: birth.velocity * 0.21,
				born: birth.time,
				life,
				size: size as f32,
				seed: birth.seed,
				visual: None,
				heading: birth.velocity.as_vec3().with_y(0.).normalize_or(Vec3::X),
			};
			if state.settings.style == Style::Cartoon {
				let asset = crate::effects::runtime_dust::MESHES[puff.seed as usize % 3];
				let def = EffectDefinition::new(
					"herd-puff",
					[EffectLayer::mesh(
						MeshPart::new(asset, life as f32)
							.with_surface(CartoonDust::surface())
							.with_dissolve_curve(ScalarCurve::smooth(0., 1.).during(0.58, 0.98)),
					)
					.with_motion(LayerMotion::default())],
				);
				let mut spawn = state.spawn.clone();
				spawn.seed = Some(u64::from(puff.seed));
				let child = spawn_vfx(&mut commands, &def, spawn);
				commands.entity(child).insert((
					ReleasedBy(entity),
					puff.pose(now, state.settings.mode, state.preset),
				));
				puff.visual = Some(child);
			}
			state.puffs.push(puff);
		}
		let state = &mut *state;
		let Ok(mut optical) = state.density.write() else { continue };
		optical.clear();
		let world_to_owner = transform.to_matrix().inverse();
		for puff in &mut state.puffs {
			let step = dt.min(0.05);
			puff.velocity *= (-1.7 * step).exp();
			puff.position += puff.velocity * step;
			if let Some(sample) = terrain.and_then(|t| t.sample(puff.position)) {
				puff.normal =
					puff.normal.lerp(sample.normal, 1. - (-4. * step).exp()).normalize_or(DVec3::Y);
				puff.ground = sample.point.y;
			}
			puff.position.y = (puff.position.y - 0.12 * step).max(puff.ground);
			let pose = puff.pose(now, state.settings.mode, state.preset);
			if let Some(visual) = puff.visual {
				if let Ok(mut current) = transforms.get_mut(visual) {
					*current = pose;
				}
				continue;
			}
			if !world_to_owner.is_finite() {
				continue;
			}
			let age = ((now - puff.born) / puff.life) as f32;
			let make = |pose: Transform, slot: f32, gain: f32, kind: f32| {
				let model = world_to_owner * pose.to_matrix();
				let (min, max) = Primitive::transformed_bounds(
					model,
					Vec3::new(-1.6, -0.4, -1.5),
					Vec3::new(1.6, 2.6, 1.5),
				);
				Primitive {
					inverse: model.inverse(),
					min,
					max,
					masked: false,
					coefficients: Vec4::ZERO,
					parameters: Vec4::new(slot, age * 3., gain, kind),
				}
			};
			optical.push(make(
				pose,
				(puff.seed % 3) as f32,
				0.85 * smooth(age / 0.13) * (1. - smooth((age - 0.55) / 0.45)),
				0.,
			));
			let cloud = pose
				.with_translation(
					pose.translation + Vec3::Y * (0.16 + 0.34 * age)
						- puff.velocity.as_vec3() * 0.12,
				)
				.with_scale(pose.scale * 1.65);
			optical.push(make(
				cloud,
				3.,
				0.42 * smooth(age / 0.22) * (1. - smooth((age - 0.65) / 0.35)),
				1.,
			));
			// Sparse dust-carried grains remain separately depth-occluded.
			if puff.seed % 3 == 0 && (0.12..0.63).contains(&age) {
				let offset = Vec3::new(
					(puff.seed as f32 * 0.00032).sin(),
					0.4 + age,
					(puff.seed as f32 * 0.00032).cos(),
				) * puff.size;
				let radius = 0.009 * (1. - 0.62 * age);
				let model = world_to_owner
					* Mat4::from_scale_rotation_translation(
						Vec3::splat(radius),
						Quat::IDENTITY,
						pose.translation + offset,
					);
				let (min, max) = Primitive::transformed_bounds(model, -Vec3::ONE, Vec3::ONE);
				optical.push(Primitive {
					inverse: model.inverse(),
					coefficients: Vec4::ZERO,
					masked: false,
					parameters: Vec4::new(0.32, 0.21, 0.12, 2.),
					min,
					max,
				});
			}
		}
	}
}

#[cfg(test)]
mod tests;
