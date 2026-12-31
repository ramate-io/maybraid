use super::super::survey::Survey;
use super::*;

fn routes(seed: u32) -> usize {
	let q = Quarter::generate(QuarterKind::Eclipse, seed);
	let plan = Plan::new(seed);
	let count = q.parts.len();
	assert!(count * size_of::<Instance>() < 256 * 1024);
	// Check conservative boxes around the split spires and their
	// plinths against the shell, including the raised mosaic seams.
	let shell = q.parts.iter().find(|p| p.form == Form::Firmament).unwrap();
	for p in &q.parts {
		if matches!(p.form, Form::Shard | Form::Batter(_))
			&& p.scale.y > 8.
			&& p.center.x.abs() > 9.
		{
			let local = p.rotation.inverse() * (shell.center - p.center);
			let distance = (local.abs() - p.scale * 0.5).max(Vec3::ZERO).length();
			assert!(
				distance > shell.scale.x + 0.38,
				"spire touches mosaic in seed {seed}: {p:?} {distance}"
			);
		}
	}
	let survey = Survey::new(q.parts);
	let at = |x, z| ORIGIN + v(x, 0., z);
	survey.line(at(0., 68.), at(0., -1.25));
	for i in 0..30 {
		survey.probe(ORIGIN + v(0., -0.18 * i as f32, 68.175 + 0.35 * i as f32));
	}
	for wing in plan.wings {
		let side = if wing.west { -1. } else { 1. };
		let p = |x, z| at(x * side, z);
		// Move around the paired supports and under the climbing stair.
		survey.line(p(0., 3.1), p(9., 3.1));
		survey.line(p(9., 3.1), p(9., 0.));
		survey.line(p(9., 0.), p(35.85, 0.));
		let rear = if wing.kiln { -24.44 } else { -24.55 };
		survey.line(p(35.85, 0.), p(35.85, rear));
		survey.line(p(35.85, rear), p(wing.x + if wing.kiln { 1.5 } else { 0. }, rear));
		survey.line(p(wing.x, wing.courts[0]), p(wing.x, wing.courts[1]));
		survey.line(p(35.85, wing.courts[0]), p(35.85, wing.courts[1]));
		for z in wing.courts {
			survey.line(p(wing.x - 3., z), p(35.85, z));
		}
		let step = |deg: f32, y| ORIGIN + polar(deg * side, 12.5, y);
		survey.line(p(0., 12.5), step(26., 0.));
		for k in 0..court::STEPS {
			survey.probe(step(28. + k as f32 * 2., court::RISE * (k + 1) as f32));
		}
		survey.line(step(136., ABOVE), step(152., ABOVE));
		survey.line(step(152., ABOVE), ORIGIN + polar(152. * side, 9.4, ABOVE));
		for i in 0..=90 {
			survey.probe(ORIGIN + polar(2. * i as f32 * side, 9.4, ABOVE));
		}
	}
	count
}

#[test]
fn eclipse_routes() {
	for seed in [0, 1, 17, 73, 114, u32::MAX] {
		routes(seed);
	}
}

#[test]
#[ignore = "Eclipse galleries, stairs and gardens across 512 sites"]
fn eclipse_corpus() {
	let mut bounds = (usize::MAX, 0);
	for seed in 0..512 {
		let n = routes(seed);
		bounds = (bounds.0.min(n), bounds.1.max(n));
	}
	eprintln!("512 seeds, {}..{} instances", bounds.0, bounds.1);
}
