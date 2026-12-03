use bevy::prelude::*;

use crate::{LandingLobes, LandingMotion};

#[test]
fn defaults_match_reference_motion_across_seeds_and_ages() -> Result<(), Box<dyn std::error::Error>>
{
	// Small reference selection, not runtime animation data. Original fixtures were
	// generated from the source that PR #1663 sampled at 240 Hz.
	let cases: serde_json::Value = serde_json::from_str(include_str!("reference.json"))?;
	let motion = LandingMotion::default();
	for case in cases.as_array().ok_or("cases")? {
		let seed = case["seed"].as_u64().ok_or("seed")?;
		let time = case["time"].as_f64().ok_or("time")?;
		let table = motion.sample(seed);
		assert_eq!(
			table.iter().filter_map(|p| motion.state(p, time)).count(),
			case["active_count"].as_u64().ok_or("active_count")? as usize
		);
		for expected in case["states"].as_array().ok_or("states")? {
			let p = table
				.iter()
				.find(|p| Some(p.id as u64) == expected["id"].as_u64())
				.ok_or("puff")?;
			assert_eq!(Some(p.seed as u64), expected["seed"].as_u64());
			assert_eq!(Some(p.variant as u64), expected["variant"].as_u64());
			let state = motion.state(p, time).ok_or("missing state")?;
			for k in 0..3 {
				assert!(
					(state.transform.translation[k] as f64
						- expected["position"][k].as_f64().ok_or("position")?)
					.abs() < 1e-6
				);
				assert!(
					(state.transform.scale[k] as f64
						- expected["scale"][k].as_f64().ok_or("scale")?)
					.abs() < 1e-6
				);
			}
			let yaw = expected["yaw"].as_f64().ok_or("yaw")? as f32;
			assert!(state.transform.rotation.angle_between(Quat::from_rotation_y(-yaw)) < 1e-3);
			assert!(
				(state.threshold as f64
					- expected["dissolve_threshold"].as_f64().ok_or("threshold")?)
				.abs() < 1e-6
			);
		}
	}
	Ok(())
}

#[test]
fn parameters_change_motion_without_rebaking() -> Result<(), Box<dyn std::error::Error>> {
	let baseline = LandingMotion::default();
	let puffs = baseline.sample(13);
	let puff = puffs.iter().find(|p| p.id == 7).ok_or("puff")?;
	let reference = baseline.state(puff, 0.3).ok_or("state")?;
	let larger =
		LandingMotion { radius: 2.0, duration: baseline.duration * 2.0, ..baseline.clone() };
	let state = larger.state(puff, 0.6).ok_or("scaled state")?;
	assert!((state.transform.translation - reference.transform.translation * 2.0).length() < 1e-6);
	assert!((state.transform.scale - reference.transform.scale * 2.0).length() < 1e-6);
	assert_eq!(state.threshold, reference.threshold);
	let directional = LandingMotion { direction: Vec3::X, ..baseline.clone() };
	assert!(
		directional.state(puff, 0.3).ok_or("directional")?.transform.translation.x
			> reference.transform.translation.x
	);
	let still = LandingMotion { strength: 0.0, ..baseline.clone() };
	let still_puffs = still.sample(13);
	let still_puff = still_puffs.iter().find(|p| p.id == 7).ok_or("still puff")?;
	let a = still.state(still_puff, 0.3).ok_or("still state")?;
	let b = still.state(still_puff, 0.5).ok_or("still state")?;
	assert!(
		(a.transform.translation.xz().length() - b.transform.translation.xz().length()).abs()
			< 1e-6
	);
	assert_ne!(baseline.sample(13)[0].seed, baseline.sample((1u64 << 32) + 13)[0].seed);
	Ok(())
}

#[test]
fn counts_are_bounded_and_invalid_parameters_resolve_safely() {
	for count in [0, 1, 2, 3, 4, 5, 16, 64, u32::MAX] {
		let motion = LandingMotion { count, ..default() }.resolved();
		let puffs = motion.sample(13);
		assert_eq!(puffs.len(), count.min(64) as usize);
		assert!(puffs.iter().all(|p| p.variant < 3 && p.birth + p.lifetime <= 1.05));
	}
	let invalid = LandingMotion {
		radius: f32::NAN,
		duration: f64::INFINITY,
		direction: Vec3::NAN,
		..default()
	}
	.resolved();
	assert!(
		invalid.radius.is_finite() && invalid.duration.is_finite() && invalid.direction.is_finite()
	);
	let composition = LandingLobes { motion: LandingMotion { count: 0, ..default() }, ..default() };
	assert_eq!(composition.layers().into_iter().count(), 0);
}

#[test]
fn birth_expiry_and_analytic_clock_are_stable() {
	let motion = LandingMotion::default();
	for puff in motion.sample(13) {
		assert!(motion.state(&puff, puff.birth - 1e-6).is_none());
		assert!(motion.state(&puff, puff.birth + 1e-6).is_some());
		assert!(motion.state(&puff, puff.birth + puff.lifetime + 1e-6).is_none());
		let time = (0..600).fold(0.0, |time, _| time + 0.001);
		if let (Some(a), Some(b)) = (motion.state(&puff, 0.6), motion.state(&puff, time)) {
			assert!((a.transform.translation - b.transform.translation).length() < 1e-6);
		}
	}
}
