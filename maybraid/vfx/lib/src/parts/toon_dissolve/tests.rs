use crate::{DissolveNoise, NoiseOctave, ToonDissolve, ToonDissolveMaterial, VfxSpawn};
use bevy::prelude::*;

#[test]
fn neutral_defaults_do_not_encode_an_effect_palette_or_mask_scale() {
	let material = ToonDissolveMaterial::new(&ToonDissolve::default(), 7);
	assert_eq!(material.surface.light, Vec3::Y.extend(0.0));
	assert_eq!(material.surface.mask_from_mesh, Mat4::IDENTITY);
	assert_eq!(material.surface.noise, Vec4::new(1.0, 1.0, 1.0, 0.0));
	for color in [material.surface.dark, material.surface.mid, material.surface.bright] {
		assert_eq!(color.x, color.y);
		assert_eq!(color.y, color.z);
		assert_eq!(color.w, 1.0);
	}
}

#[test]
fn authored_mask_mapping_octaves_and_palette_reach_the_material() {
	let mapping = Transform::from_xyz(0.5, -0.25, 1.0)
		.with_rotation(Quat::from_rotation_y(0.4))
		.with_scale(Vec3::splat(0.01));
	let style = ToonDissolve {
		colors: [Color::linear_rgba(0.8, 0.4, 0.2, 0.1); 3],
		noise: DissolveNoise {
			mask_from_mesh: mapping,
			octaves: [
				NoiseOctave { frequency: 3.0, weight: 2.0, offset: Vec3::X },
				NoiseOctave { frequency: 6.0, weight: 1.0, offset: Vec3::Y },
			],
			seed: 9,
		},
		..default()
	};
	let material = ToonDissolveMaterial::from_spawn(
		&style,
		7,
		&VfxSpawn {
			tint: Some(Color::linear_rgba(0.5, 0.25, 1.0, 0.0)),
			intensity: 2.0,
			..default()
		},
	);
	assert_eq!(material.surface.dark, Vec4::new(0.8, 0.2, 0.4, 1.0));
	assert_eq!(material.surface.mask_from_mesh, mapping.to_matrix());
	assert_eq!(material.surface.noise, Vec4::new(3.0, 6.0, 2.0 / 3.0, 1.0 / 3.0));
	assert_eq!(material.surface.offset0, Vec3::X.extend(0.0));
	assert_eq!(material.surface.offset1, Vec3::Y.extend(0.0));
	assert_eq!(material.surface.seed.x, 7 ^ 9);
	assert_eq!(material.alpha_mode(), AlphaMode::Mask(0.5));
	assert!(ToonDissolveMaterial::enable_prepass());
}

#[test]
fn normalized_dissolve_is_independent_per_material_and_has_exact_endpoints() {
	let a = ToonDissolveMaterial::new(&ToonDissolve::default(), 1);
	let mut b = a.clone();
	b.set_dissolve(0.4);
	assert_eq!(a.dissolve(), 0.0);
	assert_eq!(b.dissolve(), 0.4);
	b.set_dissolve(-2.0);
	assert_eq!(b.dissolve(), 0.0);
	b.set_dissolve(3.0);
	assert_eq!(b.dissolve(), 1.0);
	b.set_dissolve(f32::NAN);
	assert_eq!(b.dissolve(), 1.0);
}

#[test]
fn degenerate_mask_settings_have_finite_fallbacks_and_normalized_weights() {
	let mut style = ToonDissolve::default();
	style.noise.octaves[0].weight = f32::MAX;
	style.noise.octaves[1].weight = f32::MAX;
	assert_eq!(ToonDissolveMaterial::new(&style, 0).surface.noise.zw(), Vec2::splat(0.5));
	style.noise.octaves[0].weight = -1.0;
	style.noise.octaves[1].weight = f32::NAN;
	style.noise.mask_from_mesh.translation = Vec3::NAN;
	let material = ToonDissolveMaterial::new(&style, 0);
	assert_eq!(material.surface.noise.zw(), Vec2::X);
	assert_eq!(material.surface.mask_from_mesh, Mat4::IDENTITY);
}
