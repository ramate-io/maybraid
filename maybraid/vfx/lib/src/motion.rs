//! Small, representation-independent layer composition and normalized transform motion.
//!
//! Authoring describes values; the runtime samples variation once from the instance
//! seed and evaluates motion using each realized part's existing readiness-gated clock.
use bevy::prelude::*;

use crate::membership::VfxMemberOf;
use crate::spawn::VfxLayerLife;
use crate::{EffectLayer, EffectLayerGroup, VfxInstance};

// Runtime guardrails, not an effect's art direction. These generous local-space
// limits keep malformed finite values from overflowing interpolation/transforms;
// normal visual tuning belongs in recipes. Repetition has its own allocation cap.
const MAX_SCALAR_MAGNITUDE: f32 = 10_000.0;
const MAX_LOCAL_DISTANCE: f32 = 10_000.0;
const MAX_SCALE_MULTIPLIER: f32 = 1_000.0;
const MAX_DELAY_SECONDS: f32 = 3_600.0;
const MAX_STAGGER_SECONDS: f32 = 60.0;
// Keep sampled geometry scale strictly positive; an intentional zero uses a curve.
const MAX_SCALE_JITTER: f32 = 0.95;

/// Interpolation formula; all inputs and outputs use a normalized [0, 1] phase.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Easing {
	#[default]
	Linear,
	Smooth,
	EaseOut,
}
impl Easing {
	fn sample(self, t: f32) -> f32 {
		match self {
			Self::Linear => t,
			Self::Smooth => t * t * (3.0 - 2.0 * t),
			Self::EaseOut => 1.0 - (1.0 - t).powi(3),
		}
	}
}

/// One scalar transition during a normalized interval of the actual layer lifetime.
/// Values hold at `from` before `start`, and at `to` after `end`. Zero-width
/// intervals are steps. This is shared by transforms and supported appearance controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScalarCurve {
	pub from: f32,
	pub to: f32,
	pub start: f32,
	pub end: f32,
	pub easing: Easing,
}
impl ScalarCurve {
	pub const fn constant(value: f32) -> Self {
		Self::linear(value, value)
	}
	pub const fn linear(from: f32, to: f32) -> Self {
		Self { from, to, start: 0.0, end: 1.0, easing: Easing::Linear }
	}
	pub const fn smooth(from: f32, to: f32) -> Self {
		Self { easing: Easing::Smooth, ..Self::linear(from, to) }
	}
	pub const fn ease_out(from: f32, to: f32) -> Self {
		Self { easing: Easing::EaseOut, ..Self::linear(from, to) }
	}
	pub const fn during(mut self, start: f32, end: f32) -> Self {
		self.start = start;
		self.end = end;
		self
	}
	pub fn sample(self, normalized_age: f32) -> f32 {
		let from = Self::finite(self.from, 0.0, -MAX_SCALAR_MAGNITUDE, MAX_SCALAR_MAGNITUDE);
		let to = Self::finite(self.to, from, -MAX_SCALAR_MAGNITUDE, MAX_SCALAR_MAGNITUDE);
		let start = Self::finite(self.start, 0.0, 0.0, 1.0);
		let end = Self::finite(self.end, 1.0, start, 1.0);
		let age = Self::finite(normalized_age, 0.0, 0.0, 1.0);
		let t = if end > start {
			((age - start) / (end - start)).clamp(0.0, 1.0)
		} else if age >= end {
			1.0
		} else {
			0.0
		};
		from + (to - from) * self.easing.sample(t)
	}
	pub(crate) fn normalized_age(age: f32, duration: f32) -> f32 {
		if duration.is_finite() && duration > 0.0 {
			(age / duration).clamp(0.0, 1.0)
		} else {
			0.0
		}
	}
	fn finite(value: f32, fallback: f32, min: f32, max: f32) -> f32 {
		if value.is_finite() {
			value.clamp(min, max)
		} else {
			fallback
		}
	}
}

/// Analytic local pose evaluated on the shared layer clock.
#[derive(Clone)]
pub struct PoseCurve {
	sample: std::sync::Arc<dyn Fn(f32) -> Transform + Send + Sync>,
	pub(crate) deformation: Option<std::sync::Arc<dyn Fn(f32) -> Vec4 + Send + Sync>>,
}
impl std::fmt::Debug for PoseCurve {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str("PoseCurve")
	}
}
impl PoseCurve {
	/// Drive the shared local stretch and bend channels of a toon surface.
	pub fn with_deformation(
		mut self,
		sample: impl Fn(f32) -> Vec4 + Send + Sync + 'static,
	) -> Self {
		self.deformation = Some(std::sync::Arc::new(sample));
		self
	}
	pub fn new(sample: impl Fn(f32) -> Transform + Send + Sync + 'static) -> Self {
		Self { sample: std::sync::Arc::new(sample), deformation: None }
	}
}

/// Transform-only motion supported by mesh, flipbook, and volume layers alike.
/// Displacement follows the authored rotation in parent-local length units;
/// geometry scale does not change travel distance. Root placement applies afterward.
#[derive(Clone, Debug)]
pub struct LayerMotion {
	pub displacement: Vec3,
	pub travel: ScalarCurve,
	/// Uniform multiplier on authored geometry scale (clamped nonnegative).
	pub scale: ScalarCurve,
	/// Rotation about local Y, in radians, relative to the authored rotation.
	pub yaw: ScalarCurve,
	pub pose: Option<PoseCurve>,
	pub pose_travel_scale: f32,
}
impl Default for LayerMotion {
	fn default() -> Self {
		Self {
			displacement: Vec3::ZERO,
			travel: ScalarCurve::linear(0.0, 1.0),
			scale: ScalarCurve::constant(1.0),
			yaw: ScalarCurve::constant(0.0),
			pose: None,
			pose_travel_scale: 1.,
		}
	}
}
impl LayerMotion {
	pub fn transform(&self, authored: Transform, normalized_age: f32) -> Transform {
		if let Some(pose) = &self.pose {
			let sample = (pose.sample)(normalized_age);
			return Transform {
				translation: authored.translation
					+ authored.rotation * (sample.translation * self.pose_travel_scale),
				rotation: authored.rotation * sample.rotation,
				scale: authored.scale * sample.scale,
			};
		}
		let displacement = if self.displacement.is_finite() {
			self.displacement.clamp_length_max(MAX_LOCAL_DISTANCE)
		} else {
			Vec3::ZERO
		};
		Transform {
			translation: authored.translation
				+ authored.rotation * (displacement * self.travel.sample(normalized_age)),
			rotation: authored.rotation * Quat::from_rotation_y(self.yaw.sample(normalized_age)),
			scale: authored.scale
				* self.scale.sample(normalized_age).clamp(0.0, MAX_SCALE_MULTIPLIER),
		}
	}
}

/// Independent symmetric jitter sampled once from the instance seed and layer index.
/// Translation uses rotated layer axes but is independent of geometry scale.
/// Delay jitter is added before scheduling and clamped to zero; negative/invalid
/// extents become zero. Scale is a relative amplitude, bounded below one.
#[derive(Clone, Copy, Debug, Default)]
pub struct LayerVariation {
	pub translation: Vec3,
	pub yaw: f32,
	pub scale: f32,
	pub delay: f32,
}
impl LayerVariation {
	pub(crate) fn apply(self, layer: &mut EffectLayer, instance_seed: u64, index: usize) {
		// A dedicated stream separates layer placement from particle/lobe sampling.
		let seed = crate::seed::stream(instance_seed, 0x4c415945, index as u32);
		let random = |salt| crate::seed::signed_salted(seed, salt);
		let extent = if self.translation.is_finite() {
			self.translation.clamp(Vec3::ZERO, Vec3::splat(MAX_LOCAL_DISTANCE))
		} else {
			Vec3::ZERO
		};
		layer.transform.translation +=
			layer.transform.rotation * (extent * Vec3::new(random(0), random(1), random(2)));
		layer.transform.rotation *= Quat::from_rotation_y(
			random(3) * ScalarCurve::finite(self.yaw, 0.0, 0.0, std::f32::consts::TAU),
		);
		layer.scale *=
			1.0 + random(4) * ScalarCurve::finite(self.scale, 0.0, 0.0, MAX_SCALE_JITTER);
		layer.delay = (ScalarCurve::finite(layer.delay, 0.0, 0.0, MAX_DELAY_SECONDS)
			+ random(5) * ScalarCurve::finite(self.delay, 0.0, 0.0, MAX_DELAY_SECONDS))
		.max(0.0);
	}
}

impl EffectLayerGroup {
	/// Maximum output of `repeated`; prevents an accidental recipe multiplier explosion.
	pub const MAX_REPEATED_LAYERS: usize = 256;
	/// Produce `copies` copies of the entire group in order, capped at 256 total layers.
	/// Zero copies yields an empty group. This does not assign timings or placement.
	pub fn repeated(self, copies: u32) -> Self {
		let source: Vec<_> = self.into_iter().collect();
		Self::new(
			(0..copies.min(Self::MAX_REPEATED_LAYERS as u32))
				.flat_map(|_| source.iter().cloned())
				.take(Self::MAX_REPEATED_LAYERS),
		)
	}
	/// Add index × seconds to each flattened layer's existing delay.
	pub fn staggered(self, seconds: f32) -> Self {
		let seconds = ScalarCurve::finite(seconds, 0.0, 0.0, MAX_STAGGER_SECONDS);
		Self::new(self.into_iter().enumerate().map(|(i, layer)| {
			let delay = layer.delay + i as f32 * seconds;
			layer.with_delay(delay)
		}))
	}
	/// Place layers evenly around local Y; +X points outward. Existing offsets and
	/// rotations join the rotation. Apply `translated` afterward to move the ring center.
	pub fn radial(self, radius: f32) -> Self {
		let layers: Vec<_> = self.into_iter().collect();
		let count = layers.len();
		let radius = ScalarCurve::finite(radius, 0.0, 0.0, MAX_LOCAL_DISTANCE);
		Self::new(layers.into_iter().enumerate().map(|(i, mut layer)| {
			let angle = std::f32::consts::TAU * i as f32 / count as f32;
			let rotation = Quat::from_rotation_y(-angle);
			layer.transform.translation =
				rotation * (layer.transform.translation + Vec3::X * radius);
			layer.transform.rotation = rotation * layer.transform.rotation;
			layer
		}))
	}
	/// Assign placement variation to all layers. Sampling waits until instance spawn.
	pub fn varied(self, variation: LayerVariation) -> Self {
		Self::new(self.into_iter().map(|layer| layer.with_variation(variation)))
	}
	pub fn with_motion(self, motion: LayerMotion) -> Self {
		Self::new(self.into_iter().map(|layer| layer.with_motion(motion.clone())))
	}
}

#[derive(Component)]
pub(crate) struct VfxLayerMotion {
	pub authored: Transform,
	pub motion: LayerMotion,
	pub aggregate_duration: Option<f32>,
}

/// Runs after part clocks, never integrates delta time or modifies the authored pose.
/// Realization installs phase zero; waiting layers retain it until their clock starts.
pub(crate) fn apply_layer_motion(
	instances: Query<&VfxInstance>,
	clocks: Query<&VfxLayerLife>,
	mut layers: Query<(
		&mut VfxLayerMotion,
		Option<&VfxLayerLife>,
		&VfxMemberOf,
		Option<&Children>,
		&mut Transform,
	)>,
) {
	for (mut motion, life, member, children, mut transform) in &mut layers {
		if !member.instance_armed(&instances) {
			continue;
		}
		let (age, duration) = if let Some(life) = life {
			if life.waiting_for_emitter {
				continue;
			}
			(life.age, life.duration)
		} else {
			// Opted-in legacy mesh clusters keep clocks on their existing bodies.
			// Read them without introducing another ticking clock. Freeze the maximum
			// lifetime once ready so removing a body cannot change normalization.
			let Some(children) = children else { continue };
			let mut found = false;
			let mut waiting = false;
			let mut age: f32 = 0.0;
			let mut duration: f32 = 0.0;
			for life in children.iter().filter_map(|child| clocks.get(child).ok()) {
				found = true;
				waiting |= life.waiting_for_emitter;
				age = age.max(life.age);
				duration = duration.max(life.duration);
			}
			if !found || waiting {
				continue;
			}
			(age, *motion.aggregate_duration.get_or_insert(duration))
		};
		*transform = motion
			.motion
			.transform(motion.authored, ScalarCurve::normalized_age(age, duration));
	}
}

#[cfg(test)]
mod tests;
