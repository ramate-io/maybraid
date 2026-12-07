//! Analytic landing motion adapted from 070e97 (the reference sampled by PR #1663).
use bevy::prelude::*;

use crate::compositions::landing_lobes::tuning::{
	AgeEnvelope, CentralPuff, RingPuff, TrailingPuff,
};

// Structural limits and stable sampling identities, separate from art tuning.
const MAX_PUFFS: u32 = 64;
const CENTRAL_PUFFS: u32 = 2;
const TRAILING_PUFFS: u32 = 2;
// Two center bodies, two followers, and at least one ring body to follow.
const MIN_COUNT_WITH_TRAIL: u32 = 5;
const MESH_VARIANTS: u32 = 3;
// The ring advances through the three meshes, then chooses that mesh or its neighbor.
const RING_VARIANT_CHOICES: f64 = 2.0;
// Virtual sample IDs outside the bounded puff IDs keep these whole-ring choices separate.
const RING_ROTATION_SAMPLE_ID: u32 = 91;
const TRAIL_SELECTION_SAMPLE_ID: u32 = 80;
// Hash salts keep body-noise seeds separate from arrangement random samples.
const BODY_SEED_SALT: u32 = 0x27d4eb2d;
const PUFF_ID_SALT: u32 = 0x9e3779b9;
const CHANNEL_SALT: u32 = 0x85ebca6b;

#[derive(Clone, Debug)]
pub(crate) struct Puff {
	// Birth/lifetime are reference seconds. The remaining sampled fields describe
	// local radii, angles in radians, dimensionless scale, and normalized dissolve.
	pub id: u32,
	pub seed: u32,
	pub variant: usize,
	pub birth: f64,
	pub lifetime: f64,
	angle: f64,
	yaw: f64,
	yaw_change: f64,
	angle_change: f64,
	start_radius: f64,
	end_radius: f64,
	scale: [f64; 3],
	dissolve_start: f64,
	curl_height: f64,
	central: bool,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct State {
	pub transform: Transform,
	pub age: f64,
	pub threshold: f32,
}
impl Puff {
	pub fn configure(&mut self, strength: f32, dissolve_offset: f32) {
		self.end_radius =
			self.start_radius + (self.end_radius - self.start_radius) * strength as f64;
		self.dissolve_start = (self.dissolve_start + dissolve_offset as f64)
			.clamp(0.0, AgeEnvelope::REFERENCE.latest_dissolve_start);
	}
	// Cubic smoothstep: these coefficients are the interpolation polynomial,
	// not artistic settings. It has zero slope at both normalized endpoints.
	fn smooth(v: f64) -> f64 {
		let v = v.clamp(0., 1.);
		v * v * (3. - 2. * v)
	}
	// Fixed 32-bit avalanche mixer from the reference. These multiply/shift
	// constants define seed compatibility, not distribution or visual tuning.
	fn mix32(mut x: u32) -> u32 {
		x ^= x >> 16;
		x = x.wrapping_mul(0x7feb352d);
		x ^= x >> 15;
		x = x.wrapping_mul(0x846ca68b);
		x ^= x >> 16;
		x
	}
	// Divide by 2^32 for [0, 1); the evaluator uses 2*r - 1 for symmetric jitter.
	fn random(seed: u32, id: u32, channel: u32) -> f64 {
		Self::mix32(
			seed ^ (id + 1).wrapping_mul(PUFF_ID_SALT) ^ (channel + 1).wrapping_mul(CHANNEL_SALT),
		) as f64 / (u32::MAX as f64 + 1.0)
	}

	/// Reference effect duration in seconds; LandingMotion scales this clock.
	pub const DURATION: f64 = 1.05;
	/// Fraction of a puff's lifetime when radial and directional travel finish.
	pub const TRAVEL_END: f64 = AgeEnvelope::REFERENCE.travel_end;
	pub fn table(seed: u32, count: u32) -> Vec<Self> {
		let count = count.min(MAX_PUFFS);
		let central_count = count.min(CENTRAL_PUFFS);
		let trailing_count = if count >= MIN_COUNT_WITH_TRAIL { TRAILING_PUFFS } else { 0 };
		let ring_count = count - central_count - trailing_count;
		// Channel numbers are stable slots in each family's reference sampler.
		// Keep their assignments unchanged when rearranging fields or tuning values.
		let r = |i, channel| Self::random(seed, i, channel);
		let central = CentralPuff::REFERENCE;
		let ring = RingPuff::REFERENCE;
		let trail = TrailingPuff::REFERENCE;
		let d = Self::DURATION;
		let tau = std::f64::consts::TAU;
		let pi = std::f64::consts::PI;
		let mut out = Vec::with_capacity(count as usize);
		for i in 0..central_count {
			out.push(Self {
				id: i,
				seed: Self::mix32(seed ^ (i + 1).wrapping_mul(BODY_SEED_SALT)),
				variant: ((i + (MESH_VARIANTS as f64 * r(i, 2)) as u32) % MESH_VARIANTS) as usize,
				birth: i as f64 * central.birth_stagger * d,
				lifetime: d * central.lifetime.sample(r(i, 3)),
				angle: tau * r(i, 4),
				yaw: tau * r(i, 5),
				yaw_change: 0.,
				angle_change: central.angular_drift * (2. * r(i, 6) - 1.),
				start_radius: central.start_radius * r(i, 7),
				end_radius: central.end_radius.sample(r(i, 8)),
				scale: central.scale,
				dissolve_start: central.dissolve_start.sample(r(i, 9)),
				curl_height: 0.,
				central: true,
			});
		}
		let weights: Vec<_> = (0..ring_count).map(|i| ring.sector_weight.sample(r(i, 0))).collect();
		let sum: f64 = weights.iter().sum();
		let mut angle = tau * r(RING_ROTATION_SAMPLE_ID, 1);
		for j in 0..ring_count {
			let i = j + CENTRAL_PUFFS;
			let birth = d * ring.birth.sample(r(i, 1));
			let size = 1. + ring.size_variation * (2. * r(i, 3) - 1.);
			out.push(Self {
				id: i,
				seed: Self::mix32(seed ^ (i + 1).wrapping_mul(BODY_SEED_SALT)),
				variant: ((j + (RING_VARIANT_CHOICES * r(i, 4)) as u32) % MESH_VARIANTS) as usize,
				birth,
				lifetime: (d * ring.lifetime.sample(r(i, 2))).min(d - birth),
				angle,
				yaw: angle + pi * ring.yaw_offset_pi.sample(r(i, 5)),
				yaw_change: ring.yaw_drift * (2. * r(i, 6) - 1.),
				angle_change: ring.angular_drift * (2. * r(i, 7) - 1.),
				start_radius: ring.start_radius.sample(r(i, 8)),
				end_radius: ring.travel_multiplier * ring.end_radius.sample(r(i, 9)),
				scale: [
					ring.scale[0] * size,
					ring.scale[1] * ring.height_multiplier.sample(r(i, 10)),
					ring.scale[2] * size,
				],
				dissolve_start: ring.dissolve_start.sample(r(i, 11)),
				curl_height: ring.curl_height.sample(r(i, 12)),
				central: false,
			});
			angle += tau * weights[j as usize] / sum;
		}
		if trailing_count > 0 {
			let first = (r(TRAIL_SELECTION_SAMPLE_ID, 0) * ring_count as f64) as usize;
			for (k, j) in [
				first,
				(first
					+ (ring_count as usize * trail.partner_offset.0 / trail.partner_offset.1)
						.max(1)) % ring_count as usize,
			]
			.into_iter()
			.enumerate()
			{
				let p = &out[j + CENTRAL_PUFFS as usize];
				let i = central_count + ring_count + k as u32;
				out.push(Self {
					id: i,
					seed: Self::mix32(seed ^ (i + 1).wrapping_mul(BODY_SEED_SALT)),
					variant: (p.variant + 1) % MESH_VARIANTS as usize,
					birth: d * trail.birth.sample(r(i, 1)),
					lifetime: d * trail.lifetime.sample(r(i, 2)),
					angle: p.angle + trail.angle_jitter * (2. * r(i, 3) - 1.),
					yaw: p.yaw + trail.yaw_offset,
					yaw_change: trail.yaw_drift * (2. * r(i, 4) - 1.),
					angle_change: trail.angular_drift * (2. * r(i, 5) - 1.),
					start_radius: trail.start_radius.sample(r(i, 6)),
					end_radius: p.end_radius + trail.end_radius_offset,
					scale: p.scale.map(|v| v * trail.scale_multiplier),
					dissolve_start: trail.dissolve_start.sample(r(i, 7)),
					curl_height: trail.curl_height.sample(r(i, 8)),
					central: false,
				});
			}
		}
		out.sort_by(|a, b| a.birth.total_cmp(&b.birth).then(a.id.cmp(&b.id)));
		out
	}
	pub fn state(&self, time: f64) -> Option<State> {
		let age = time - self.birth;
		if age < 0. || age >= self.lifetime {
			return None;
		}
		let envelope = AgeEnvelope::REFERENCE;
		let a = age / self.lifetime;
		let u = (a / Self::TRAVEL_END).clamp(0., 1.);
		// Cubic ease-out reaches the end radius with zero velocity.
		let radius =
			self.start_radius + (self.end_radius - self.start_radius) * (1. - (1. - u).powi(3));
		let theta = self.angle + self.angle_change * Self::smooth(a / envelope.angular_drift_end);
		let growth = envelope.growth.sample(Self::smooth(
			a / if self.central { envelope.central_growth_end } else { envelope.ring_growth_end },
		));
		let mut scale = self.scale.map(|v| v * growth);
		scale[1] *= envelope
			.height
			.sample(Self::smooth((a - envelope.stretch_start) / envelope.stretch_duration))
			* (1.
				+ self.curl_height
					* Self::smooth((a - envelope.curl_start) / envelope.curl_duration)
					/ envelope.curl_reference_height);
		let yaw = self.yaw + self.yaw_change * Self::smooth(a / envelope.yaw_drift_end);
		Some(State {
			transform: Transform {
				translation: Vec3::new(
					(theta.cos() * radius) as f32,
					envelope.ground_clearance,
					(theta.sin() * radius) as f32,
				),
				rotation: Quat::from_rotation_y(-yaw as f32),
				scale: Vec3::from_array(scale.map(|v| v as f32)),
			},
			age,
			threshold: envelope.dissolve_threshold.sample(Self::smooth(
				(a - self.dissolve_start) / (envelope.dissolve_end - self.dissolve_start),
			)) as f32,
		})
	}
}
