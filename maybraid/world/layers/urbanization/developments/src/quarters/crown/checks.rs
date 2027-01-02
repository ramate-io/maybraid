use super::*;
use crate::quarters::hollow::crown as homes_kit;
use crate::quarters::survey::Survey;
use anyhow::{anyhow, ensure, Result};

fn cases() -> Vec<(CrownBlock, u32)> {
	let mut out = Vec::new();
	for form in CrownForm::ALL {
		let (lo, hi, step) = form.climbs();
		let mut climb = lo;
		while climb <= hi {
			for (i, style) in [CrownStyle::Ceremonial, CrownStyle::Palm, CrownStyle::Loom]
				.into_iter()
				.enumerate()
			{
				if i > 0
					&& !matches!(
						form,
						CrownForm::Summit | CrownForm::TowerHill | CrownForm::Through
					) {
					continue;
				}
				let seed = 42 + u32::from(climb) * 7 + i as u32;
				out.push((
					CrownBlock { form, style, climb, rank: (seed % 4) as u8, flip: seed % 2 == 1 },
					seed,
				));
			}
			climb += if step == 1 { 2.max(step) } else { step };
			if climb > hi && climb - 2 < hi && step == 1 {
				climb = hi;
			}
		}
	}
	out
}

/// Expand every streamed room so routes meet the furnished geometry.
fn furnished(mut q: Quarter) -> Vec<Instance> {
	let mut parts = std::mem::take(&mut q.parts);
	if let Some(p) = q.hollow.take() {
		for r in p.rooms() {
			parts.extend(p.detail(r).parts);
		}
	}
	if let Some(p) = q.court.take() {
		for r in p.floors() {
			parts.extend(p.detail(r).parts);
		}
	}
	if let Some(p) = q.exchange.take() {
		for r in p.floors() {
			parts.extend(p.detail(r).parts);
		}
	}
	parts
}

pub(crate) fn walk(map: &Survey, path: &[Vec3]) -> Result<()> {
	walk_with(map, path, false)
}

/// `shared` skips flights owned by the common hall kit, which has its own checks.
fn walk_with(map: &Survey, path: &[Vec3], shared: bool) -> Result<()> {
	for [a, b] in path.array_windows().copied() {
		if shared && (a.y - b.y).abs() > 0.5 {
			continue;
		}
		for (a, b) in [(a, b), (b, a)] {
			let n = (a.distance(b) / 0.08).ceil().max(1.) as usize;
			let mut at = a;
			for i in 0..=n {
				let p = a.lerp(b, i as f32 / n as f32).with_y(at.y);
				at = map.step(p).ok_or_else(|| anyhow!("blocked from {a} to {b} at {p}"))?;
			}
			ensure!((at.y - b.y).abs() < 0.25, "reached {at} instead of {b}");
		}
	}
	Ok(())
}

#[test]
fn every_route_and_door_is_walkable_both_ways() -> Result<()> {
	let mut failures = Vec::new();
	for (block, seed) in cases() {
		let plan = block.plan(seed);
		let q = block.build(seed, false);
		let walks = q.court_walks.clone();
		let homes = q.hollow.as_ref().map(homes_kit::routes).unwrap_or_default();
		let gardens = q.hollow.as_ref().map(homes_kit::gardens).unwrap_or_default();
		let map = Survey::new(furnished(q));
		let mut check = |what: &str, path: &[Vec3]| {
			if let Err(e) = walk(&map, path) {
				failures.push(format!("{block:?} seed {seed} {what}: {e}"));
			}
		};
		ensure!(!plan.routes.is_empty());
		for r in plan.routes.iter().filter(|r| !r.indoor) {
			check(r.name, &r.points);
		}
		for d in &plan.doors {
			check("door", d);
		}
		for w in walks {
			let mut path = w.to_vec();
			path.push(w[0]);
			check("residents", &path);
		}
		for h in homes.iter().chain(&gardens) {
			check("home", h);
		}
		for r in plan.routes.iter().filter(|r| r.indoor) {
			if let Err(e) = walk_with(&map, &r.points, true) {
				failures.push(format!("{block:?} seed {seed} {}: {e}", r.name));
			}
		}
		let main = &plan.routes[0].points;
		ensure!(main[0].distance(block.front(seed)) < 0.01, "{block:?} front");
		ensure!(main[main.len() - 1].distance(block.rear(seed)) < 0.01, "{block:?} rear");
	}
	ensure!(failures.is_empty(), "{} failures\n{}", failures.len(), failures.join("\n"));
	Ok(())
}

#[test]
fn silhouettes_match_and_geometry_is_sound() -> Result<()> {
	for (block, seed) in cases() {
		let near = block.build(seed, false);
		let far = block.build(seed, true);
		ensure!(far.parts.len() < near.parts.len(), "{block:?}");
		ensure!(near.parts.len() < 20000, "{block:?} has {} parts", near.parts.len());
		ensure!(far.hollow.is_none() && far.court.is_none() && far.exchange.is_none());
		ensure!(far.landings.is_empty() && far.court_walks.is_empty());
		let inhabited = near.hollow.is_some()
			|| near.court.is_some()
			|| near.exchange.is_some()
			|| !near.landings.is_empty();
		ensure!(inhabited, "{block:?} has no interiors");
		let half = block.half();
		for p in near.parts.iter().chain(&far.parts) {
			ensure!(
				p.center.is_finite()
					&& p.rotation.is_normalized()
					&& p.scale.is_finite()
					&& p.scale.min_element() > 0.,
				"{block:?} {p:?}"
			);
		}
		let top =
			|q: &Quarter| q.parts.iter().map(|p| p.center.y + p.scale.y * 0.5).fold(0., f32::max);
		ensure!(
			(top(&near) - top(&far)).abs() < 8.,
			"{block:?} skyline {} vs {}",
			top(&near),
			top(&far)
		);
		for t in block.plan(seed).terraces {
			ensure!(
				t.min.cmpge(-half - 0.01).all() && t.max.cmple(half + 0.01).all(),
				"{block:?} {t:?}"
			);
		}
		ensure!(near == block.build(seed, false));
	}
	Ok(())
}

#[test]
fn through_hall_has_occupied_floors_between_its_doors() {
	let block = CrownBlock::new(CrownForm::Through, CrownStyle::Ceremonial, 11.4, 3, false);
	let q = block.build(7, false);
	assert!(q.landings.len() >= 4);
	let plan = block.plan(7);
	assert!(plan.routes.iter().any(|r| r.indoor));
	assert!(plan
		.routes
		.iter()
		.any(|r| !r.indoor && (r.points[r.points.len() - 1].y - block.rise()).abs() < 0.01));
}

#[test]
fn layered_crossing_keeps_its_routes_clear() -> Result<()> {
	for side in [-1., 1.] {
		let span = CrownSpan {
			half_length: 70.,
			deck: 20.,
			profile: (0..=28)
				.map(|i| {
					let x = -70. + 5. * i as f32;
					(x.abs() / 70.).powi(2) * 19.
				})
				.collect(),
			under: vec2(5., 1.),
			side,
		};
		assert!(span.clearance() > 3.);
		assert!(span.piers().iter().all(|x| (x - span.under.x).abs() > 4.));
		let mut q = Quarter::default();
		CrownWorks { span: Some(span.clone()), ..Default::default() }.build(&mut q);
		let walks = q.court_walks.clone();
		// The lower route belongs to another cell.
		q.block(v(5., 0.5, 0.), v(6., 1., 40.), 0);
		let map = Survey::new(q.parts);
		walk(&map, &span.crossing())?;
		walk(&map, &span.stair())?;
		walk(&map, &[v(5., 1., -15.), v(5., 1., 15.)])?;
		for w in walks {
			walk(&map, &w)?;
		}
	}
	Ok(())
}
