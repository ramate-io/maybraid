use bevy::prelude::*;

use crate::{effects::cartoon_dust::CartoonDust, EffectPart, EffectRecipe, MeshLayout};

#[test]
fn preset_uses_bounded_immediate_mesh_layers_and_shared_curves() -> Result<(), String> {
	for count in [0, 1, 2, 3, 5, 16, 64, u32::MAX] {
		let definition = CartoonDust { count, ..default() }.effect_definition();
		assert_eq!(definition.name, "cartoon-dust");
		assert_eq!(definition.layers.len(), count.min(64) as usize);
		for layer in definition.layers {
			assert_eq!(layer.delay, 0.0, "all geometry must participate in initial readiness");
			let EffectPart::Mesh(part) = layer.part else {
				return Err("non-mesh body".into());
			};
			assert!(matches!(part.layout, MeshLayout::Single));
			assert!(part.lobes.is_empty());
			let dissolve = part.dissolve_curve.ok_or("missing dissolve curve")?;
			assert_eq!(dissolve.sample(0.0), 0.0);
			assert_eq!(dissolve.sample(1.0), 1.0);
			let motion = layer.motion.as_ref().ok_or("missing shared motion")?;
			assert_eq!(motion.scale.sample(0.0), 0.0);
			assert!(layer.variation.is_some());
		}
	}
	Ok(())
}

#[test]
fn placement_controls_scale_travel_once_and_preserve_common_direction() -> Result<(), String> {
	let baseline = CartoonDust::default().effect_definition();
	let direction = Vec3::new(0.4, 0.1, -0.2);
	let changed =
		CartoonDust { radius: 2.0, direction, duration: 2.1, ..default() }.effect_definition();
	for (a, b) in baseline.layers.iter().zip(&changed.layers) {
		let pose_a = a.motion.as_ref().ok_or("baseline motion")?.transform(a.transform, 1.0);
		let pose_b = b.motion.as_ref().ok_or("changed motion")?.transform(b.transform, 1.0);
		assert!((pose_b.translation - 2.0 * (pose_a.translation + direction)).length() < 1e-5);
		assert!((b.part_lifetime() - a.part_lifetime() * 2.0).abs() < 1e-5);
	}
	for layer in (CartoonDust { strength: 0.0, direction, ..default() }).layers() {
		assert_eq!(layer.motion.as_ref().ok_or("stationary motion")?.displacement, Vec3::ZERO);
	}
	Ok(())
}

#[test]
fn invalid_controls_have_finite_bounded_defaults() {
	let recipe = CartoonDust {
		count: u32::MAX,
		radius: f32::NAN,
		strength: f32::INFINITY,
		direction: Vec3::NAN,
		duration: f32::NEG_INFINITY,
	};
	let resolved = recipe.resolved();
	assert_eq!(resolved.count, 64);
	assert_eq!(resolved.radius, 1.0);
	assert_eq!(resolved.strength, 1.0);
	assert_eq!(resolved.direction, Vec3::ZERO);
	assert_eq!(resolved.duration, 1.05);
}
