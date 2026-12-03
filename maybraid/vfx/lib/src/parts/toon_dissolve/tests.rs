use bevy::prelude::*;

use crate::{DissolveEnvelope, ToonDissolve, ToonDissolveMaterial, VfxSpawn};

#[test]
fn appearance_is_linear_tinted_and_depth_writing() {
	let style = ToonDissolve { colors: [Color::linear_rgba(0.8, 0.4, 0.2, 0.1); 3], ..default() };
	let spawn = VfxSpawn {
		tint: Some(Color::linear_rgba(0.5, 0.25, 1.0, 0.0)),
		intensity: 2.0,
		..default()
	};
	let material = ToonDissolveMaterial::from_spawn(&style, 13, &spawn);
	assert_eq!(material.dark, Vec4::new(0.8, 0.2, 0.4, 1.0));
	assert_eq!(material.seed.x, 13);
	assert_eq!(material.alpha_mode(), AlphaMode::Mask(0.5));
	assert!(ToonDissolveMaterial::enable_prepass());
	assert!(!ToonDissolveMaterial::enable_shadows());
}

#[test]
fn independent_envelope_tracks_lifetime_and_disappears_at_end() {
	let envelope = DissolveEnvelope { start: 0.5, end: 0.9 };
	assert_eq!(envelope.cutoff(0.0, 2.0), -0.02);
	assert_eq!(envelope.cutoff(1.0, 2.0), -0.02);
	assert!((envelope.cutoff(1.4, 2.0) - 0.5).abs() < 1e-5);
	assert!((envelope.cutoff(1.8, 2.0) - 1.02).abs() < 1e-5);
	assert_eq!(envelope.cutoff(2.0, 0.0), 1.02);
	let step = DissolveEnvelope { start: 0.5, end: 0.2 };
	assert_eq!(step.cutoff(0.4, 1.0), -0.02);
	assert_eq!(step.cutoff(0.5, 1.0), 1.02);
}

#[test]
fn material_updates_do_not_change_other_instances() {
	let a = ToonDissolveMaterial::new(&ToonDissolve::default(), 13);
	let mut b = a.clone();
	b.set_cutoff(0.6);
	assert_eq!(a.cutoff(), -0.02);
	assert_eq!(b.cutoff(), 0.6);
	b.set_cutoff(f32::NAN);
	assert_eq!(b.cutoff(), 1.02);
}

#[test]
fn invalid_light_and_thresholds_have_finite_defaults() {
	let style =
		ToonDissolve { light_direction: Vec3::ZERO, thresholds: Vec2::new(0.9, -0.2), ..default() };
	let material = ToonDissolveMaterial::new(&style, 0);
	assert_eq!(material.light, Vec3::Y.extend(0.0));
	assert_eq!(material.thresholds.truncate().truncate(), Vec2::new(-0.2, 0.9));
}
