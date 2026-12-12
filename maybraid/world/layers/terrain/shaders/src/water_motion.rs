//! Programmable visual water motion; gameplay columns and currents are separate.

use bevy::{prelude::*, render::render_resource::ShaderType};

pub const MAX_WATER_SWELLS: usize = 4;

/// A world-anchored traveling swell, evaluated in both vertex and fragment stages.
///
/// Amplitude is nominal world metres before shoaling and the shared 1.95 m height
/// budget. Direction is normalized on upload. Wavelength must be at least 1 m;
/// components too short for a mesh's actual pitch fade out instead of aliasing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterSwell {
	pub direction: Vec2,
	pub amplitude_m: f32,
	pub wavelength_m: f32,
	pub speed_mps: f32,
	pub phase_radians: f32,
}

impl Default for WaterSwell {
	fn default() -> Self {
		Self {
			direction: Vec2::X,
			amplitude_m: 0.0,
			wavelength_m: 64.0,
			speed_mps: 0.0,
			phase_radians: 0.0,
		}
	}
}

/// Shoaling increases amplitude near the bank without changing world phase.
///
/// Gain is in 1..=2, reaches its maximum at `peak_depth`, returns to 1 at
/// `offshore_depth`, and is multiplied by an exact dry-to-wet fade. The fade
/// depth must be positive and no greater than the peak depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterShoaling {
	pub gain: f32,
	pub peak_depth: f32,
	pub offshore_depth: f32,
	pub dry_fade_depth: f32,
}

impl Default for WaterShoaling {
	fn default() -> Self {
		Self { gain: 1.35, peak_depth: 2.0, offshore_depth: 12.0, dry_fade_depth: 2.0 }
	}
}

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub(crate) struct WaterSwellGpu {
	/// Unit XZ direction, nominal amplitude, unused.
	pub direction_amplitude: Vec4,
	/// Wavelength, signed phase speed, phase, unused.
	pub wave: Vec4,
}

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct WaterMotionUniform {
	pub(crate) swells: [WaterSwellGpu; MAX_WATER_SWELLS],
	/// Gain, peak depth, offshore depth, dry fade depth.
	pub(crate) shoaling: Vec4,
	/// Override XZ velocity, blend (0 inherited / 1 override), independent line gain.
	pub(crate) current: Vec4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterMotionError {
	TooManySwells,
	InvalidSwell(usize),
	InvalidShoaling,
	InvalidCurrent,
}

impl std::fmt::Display for WaterMotionError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			Self::TooManySwells => write!(f, "at most {MAX_WATER_SWELLS} water swells are supported"),
			Self::InvalidSwell(index) => write!(f, "invalid water swell {index}: require finite values, amplitude 0..=2 m, wavelength >=1 m, speed -100..=100 m/s and nonzero active direction"),
			Self::InvalidShoaling => write!(f, "invalid shoaling: require finite gain 1..=2, 0 < fade depth <= peak depth < offshore depth"),
			Self::InvalidCurrent => write!(f, "invalid visual current: require finite speed <=64 m/s, blend and line strength 0..=1"),
		}
	}
}

impl std::error::Error for WaterMotionError {}

impl Default for WaterMotionUniform {
	fn default() -> Self {
		let direction = Vec2::new(1.0, 0.35).normalize();
		let crossing =
			Vec2::new(direction.x * 0.8 - direction.y * 0.6, direction.x * 0.6 + direction.y * 0.8);
		let shore = WaterShoaling::default();
		Self {
			swells: [
				WaterSwellGpu {
					direction_amplitude: direction.extend(0.65).extend(0.0),
					wave: Vec4::new(360.0, 7.0, 0.0, 0.0),
				},
				WaterSwellGpu {
					direction_amplitude: crossing.extend(0.273).extend(0.0),
					wave: Vec4::new(622.8, 5.39, 1.7, 0.0),
				},
				WaterSwellGpu {
					direction_amplitude: direction.extend(0.55).extend(0.0),
					wave: Vec4::new(64.0, 6.0, 0.8, 0.0),
				},
				WaterSwellGpu::default(),
			],
			shoaling: Vec4::new(
				shore.gain,
				shore.peak_depth,
				shore.offshore_depth,
				shore.dry_fade_depth,
			),
			current: Vec4::new(0.0, 0.0, 0.0, 0.18),
		}
	}
}

impl WaterMotionUniform {
	/// Replace the bounded set atomically. An empty slice disables swells.
	pub fn set_swells(&mut self, swells: &[WaterSwell]) -> Result<(), WaterMotionError> {
		if swells.len() > MAX_WATER_SWELLS {
			return Err(WaterMotionError::TooManySwells);
		}
		let mut packed = [WaterSwellGpu::default(); MAX_WATER_SWELLS];
		for (index, swell) in swells.iter().enumerate() {
			if !swell.direction.is_finite()
				|| !swell.amplitude_m.is_finite()
				|| !(0.0..=2.0).contains(&swell.amplitude_m)
				|| !swell.wavelength_m.is_finite()
				|| swell.wavelength_m < 1.0
				|| !swell.speed_mps.is_finite()
				|| swell.speed_mps.abs() > 100.0
				|| !swell.phase_radians.is_finite()
			{
				return Err(WaterMotionError::InvalidSwell(index));
			}
			let direction = swell.direction.try_normalize();
			if direction.is_none() && swell.amplitude_m > 0.0 {
				return Err(WaterMotionError::InvalidSwell(index));
			}
			packed[index] = WaterSwellGpu {
				direction_amplitude: direction
					.unwrap_or(Vec2::X)
					.extend(swell.amplitude_m)
					.extend(0.0),
				wave: Vec4::new(
					swell.wavelength_m,
					swell.speed_mps,
					swell.phase_radians.rem_euclid(std::f32::consts::TAU),
					0.0,
				),
			};
		}
		self.swells = packed;
		Ok(())
	}

	/// Active nominal swells, before pitch filtering, shoaling or budget saturation.
	pub fn swells(&self) -> Vec<WaterSwell> {
		self.swells
			.iter()
			.filter(|s| s.direction_amplitude.z > 0.0)
			.map(|s| WaterSwell {
				direction: s.direction_amplitude.xy(),
				amplitude_m: s.direction_amplitude.z,
				wavelength_m: s.wave.x,
				speed_mps: s.wave.y,
				phase_radians: s.wave.z,
			})
			.collect()
	}

	pub fn set_shoaling(&mut self, shore: WaterShoaling) -> Result<(), WaterMotionError> {
		let packed =
			Vec4::new(shore.gain, shore.peak_depth, shore.offshore_depth, shore.dry_fade_depth);
		if !packed.is_finite()
			|| !(1.0..=2.0).contains(&shore.gain)
			|| shore.dry_fade_depth <= 0.0
			|| shore.peak_depth < shore.dry_fade_depth
			|| shore.offshore_depth <= shore.peak_depth
		{
			return Err(WaterMotionError::InvalidShoaling);
		}
		self.shoaling = packed;
		Ok(())
	}

	/// Blend cached flow with a material velocity; this does not change gameplay.
	/// Lines respond independently of foam or slope. Blend 0 inherits, 1 overrides.
	pub fn set_current(
		&mut self,
		velocity: Vec2,
		blend: f32,
		line_strength: f32,
	) -> Result<(), WaterMotionError> {
		if !velocity.is_finite()
			|| velocity.length() > 64.0
			|| !blend.is_finite()
			|| !(0.0..=1.0).contains(&blend)
			|| !line_strength.is_finite()
			|| !(0.0..=1.0).contains(&line_strength)
		{
			return Err(WaterMotionError::InvalidCurrent);
		}
		self.current = velocity.extend(blend).extend(line_strength);
		Ok(())
	}

	pub fn set_current_line_strength(&mut self, strength: f32) -> Result<(), WaterMotionError> {
		self.set_current(self.current.xy(), self.current.z, strength)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn motion_upload_matches_wesl_uniform_layout() {
		assert_eq!(WaterSwellGpu::min_size().get(), 32);
		assert_eq!(WaterMotionUniform::min_size().get(), 160);
	}

	#[test]
	fn invalid_swell_replacement_preserves_active_set() {
		let mut motion = WaterMotionUniform::default();
		let before = motion.swells();
		let mut invalid = before.clone();
		invalid[1].direction = Vec2::ZERO;
		assert_eq!(motion.set_swells(&invalid), Err(WaterMotionError::InvalidSwell(1)));
		assert_eq!(motion.swells(), before);
		assert_eq!(motion.set_swells(&[before[0]; 5]), Err(WaterMotionError::TooManySwells));
		assert_eq!(motion.swells(), before);
		assert!(motion.set_swells(&[]).is_ok());
		assert!(motion.swells().is_empty());
	}

	#[test]
	fn swell_upload_normalizes_direction_without_scaling_nominal_metres() {
		let mut motion = WaterMotionUniform::default();
		let swell = WaterSwell {
			direction: Vec2::new(3.0, 4.0),
			amplitude_m: 1.2,
			wavelength_m: 64.0,
			speed_mps: -6.0,
			phase_radians: -1.0,
		};
		assert!(motion.set_swells(&[swell]).is_ok());
		let uploaded = motion.swells()[0];
		assert!((uploaded.direction.length() - 1.0).abs() < 1e-6);
		assert_eq!(uploaded.amplitude_m, swell.amplitude_m);
		assert_eq!(uploaded.speed_mps, swell.speed_mps);
		assert!((0.0..std::f32::consts::TAU).contains(&uploaded.phase_radians));
	}

	#[test]
	fn current_line_control_preserves_override_and_rejects_nonfinite_values() {
		let mut motion = WaterMotionUniform::default();
		assert_eq!(motion.current.z, 0.0);
		assert!(motion.set_current(Vec2::new(2.0, -3.0), 1.0, 0.4).is_ok());
		assert!(motion.set_current_line_strength(0.7).is_ok());
		assert_eq!(motion.current, Vec4::new(2.0, -3.0, 1.0, 0.7));
		assert_eq!(
			motion.set_current(Vec2::splat(f32::NAN), 1.0, 0.5),
			Err(WaterMotionError::InvalidCurrent)
		);
		assert_eq!(motion.current, Vec4::new(2.0, -3.0, 1.0, 0.7));
		assert_eq!(
			motion.set_shoaling(WaterShoaling { gain: 3.0, ..default() }),
			Err(WaterMotionError::InvalidShoaling)
		);
	}
}
