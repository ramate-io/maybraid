use super::*;
use survey::Survey;

fn furnished(kind: WorksBlock, seed: u32) -> Quarter {
	let mut q = kind.build(seed, false);
	if let Some(plan) = q.hollow.take() {
		for id in plan.rooms() {
			q.parts.extend(plan.detail(id).parts);
		}
	}
	q
}

fn walk(map: &Survey, path: &[Vec3], what: &str) -> anyhow::Result<()> {
	let mut at = path[0];
	for pair in path.windows(2) {
		let (a, b) = (pair[0], pair[1]);
		let n = (a.distance(b) / 0.08).ceil().max(1.) as usize;
		for i in 0..=n {
			let p = a.lerp(b, i as f32 / n as f32).with_y(at.y);
			at = map
				.step(p)
				.ok_or_else(|| anyhow::anyhow!("{what}: blocked at {p:?} on {a:?} -> {b:?}"))?;
		}
		anyhow::ensure!((at.y - b.y).abs() < 0.1, "{what}: reached {at:?}, expected {b:?}");
	}
	Ok(())
}

fn both(map: &Survey, path: &[Vec3], what: &str) -> anyhow::Result<()> {
	walk(map, path, what)?;
	let back: Vec<_> = path.iter().rev().copied().collect();
	walk(map, &back, what)
}

#[test]
fn every_works_route_is_walkable_both_ways() -> anyhow::Result<()> {
	for kind in WorksBlock::ALL {
		for seed in [0, 42, u32::MAX] {
			let q = furnished(kind, seed);
			let walks = q.court_walks.clone();
			let map = Survey::new(q.parts);
			let what = format!("{kind:?} {seed}");
			both(&map, &kind.route(seed), &what)?;
			for w in walks {
				let mut ring = w.to_vec();
				ring.push(w[0]);
				walk(&map, &ring, &format!("{what} residents"))?;
			}
		}
	}
	Ok(())
}

#[test]
fn halls_have_independent_gates_and_a_gallery() -> anyhow::Result<()> {
	for kind in [WorksBlock::Assembly, WorksBlock::Repair] {
		let gates = kind.gates();
		assert_eq!(gates.len(), 3);
		let route = kind.route(0);
		assert!(route.iter().any(|p| p.y > 5.));
		let (first, last) = (route[0].xz(), route[route.len() - 1].xz());
		assert!(first.distance(gates[0]) < 1. && last.distance(first) > 20.);
		assert!(route.iter().any(|p| (p.z - gates[1].y).abs() < 0.1 && p.x > gates[1].x - 6.));
		let map = Survey::new(furnished(kind, 3).parts);
		let inside = v(0., 0., gates[1].y);
		let lane = -gates[0].x;
		let rear = gates[2].y - 13.5;
		both(
			&map,
			&[
				inside,
				v(lane, 0., inside.z),
				v(lane, 0., rear),
				v(0., 0., rear),
				v(0., 0., gates[2].y - 0.5),
			],
			"loading door",
		)?;
		both(&map, &[inside, v(gates[1].x - 0.5, 0., gates[1].y)], "side gate")?;
	}
	Ok(())
}

#[test]
fn attached_homes_have_lofts_and_rear_doors() -> anyhow::Result<()> {
	for kind in [
		WorksBlock::Terrace(3),
		WorksBlock::Terrace(1),
		WorksBlock::Court(4),
		WorksBlock::Suburb,
		WorksBlock::Row(2),
	] {
		for seed in [1, 42, 77] {
			let lots = homes::lots(kind, seed);
			let q = kind.build(seed, false);
			let plan = q.hollow.as_ref().ok_or_else(|| anyhow::anyhow!("no homes"))?;
			assert_eq!(plan.storeys()[0], 0);
			assert_eq!(plan.rooms().count(), lots.len());
			// Upper bound of the player-scale bipeds.
			let map = Survey::for_body(furnished(kind, seed).parts, 0.5, 2.1);
			for (i, lot) in lots.iter().enumerate() {
				let through = lot.through();
				let through = if lot.rear { &through[..] } else { &through[..3] };
				both(&map, through, &format!("{kind:?} {seed} door {i}"))?;
				both(&map, &lot.climb(), &format!("{kind:?} {seed} stair {i}"))?;
			}
		}
	}
	Ok(())
}

#[test]
fn works_geometry_is_stable_and_bounded() {
	for kind in WorksBlock::ALL {
		let near = kind.build(9, false);
		let far = kind.build(9, true);
		assert_eq!(near, kind.build(9, false));
		assert!(far.parts.len() < near.parts.len(), "{kind:?}");
		assert!(far.hollow.is_none() && far.court.is_none() && far.lamps.is_empty());
		assert!(near.parts.len() < 9000, "{kind:?} has {} parts", near.parts.len());
		let h = kind.half();
		for q in [&near, &far] {
			for p in &q.parts {
				assert!(
					p.center.is_finite()
						&& p.rotation.is_normalized()
						&& p.scale.min_element() > 0.,
					"{kind:?} {p:?}"
				);
				if p.form == Form::Block && p.center.y < 3. {
					let e = (p.rotation * Vec3::X).abs() * p.scale.x * 0.5
						+ (p.rotation * Vec3::Y).abs() * p.scale.y * 0.5
						+ (p.rotation * Vec3::Z).abs() * p.scale.z * 0.5;
					let edge = (p.center.abs() + e).xz();
					assert!(edge.cmple(h + 0.6).all(), "{kind:?} spills to {edge:?}: {p:?}");
				}
			}
		}
	}
}

#[test]
fn bridge_and_cutting_cross_without_conflict() -> anyhow::Result<()> {
	for lift in [WorksLink::BRIDGE_LIFT, 3.6] {
		let mut q = Quarter::default();
		WorksLink::new(vec![
			WorksSpan::Cut {
				at: Vec3::ZERO,
				yaw: 0.,
				length: 90.,
				ramp: [0., 0.],
				gaps: vec![0.].into(),
			},
			WorksSpan::Bridge { at: Vec3::ZERO, yaw: FRAC_PI_2, lift },
		])
		.build(&mut q);
		let map = Survey::new(q.parts);
		let y = -WorksLink::CUT_DEPTH;
		both(&map, &[v(-2., y, -40.), v(-2., y, 40.)], "cutting")?;
		let r = WorksLink::bridge_reach(lift);
		let deck = WorksLink::CUT_HALF + 1.5 + if lift > 0. { 3. } else { 0. };
		both(
			&map,
			&[v(-r - 0.5, 0., 0.), v(-deck, lift, 0.), v(deck, lift, 0.), v(r + 0.5, 0., 0.)],
			"bridge",
		)?;
		// Clearance under the deck for rolling stock.
		assert!(lift - 0.7 + WorksLink::CUT_DEPTH > 6.);
	}
	Ok(())
}

#[test]
fn liminal_lots_build() -> anyhow::Result<()> {
	use WorksUse::*;
	for kind in [Rest, Kiosk, Service, Park, Allotment, Cottage, Shed] {
		let mut q = Quarter::default();
		let half = if matches!(kind, Cottage | Shed) { vec2(10., 11.) } else { vec2(14., 14.) };
		WorksLot { at: Vec3::ZERO, yaw: 0., half, seed: 5, kind }.build(&mut q);
		assert!(!q.parts.is_empty());
		if kind == Cottage {
			let map = Survey::new(q.parts.clone());
			walk(&map, &[v(0., 0., -10.5), v(0., 0., -6.)], "cottage door")?;
		}
		for p in &q.parts {
			assert!(p.scale.min_element() > 0. && p.center.is_finite(), "{kind:?} {p:?}");
		}
		let walks = q.court_walks.clone();
		let map = Survey::new(q.parts);
		for w in walks {
			walk(&map, &w, "lot residents")?;
		}
	}
	Ok(())
}
