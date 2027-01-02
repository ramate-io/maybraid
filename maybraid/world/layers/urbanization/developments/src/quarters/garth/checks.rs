use super::*;
use crate::quarters::survey::Survey;
use anyhow::{ensure, Context};

fn spires() -> Vec<(QuarterKind, u32)> {
	let mut out = vec![];
	for (i, form) in [SpireForm::Sovereign, SpireForm::Sisters].into_iter().enumerate() {
		for (j, plot) in [SpirePlot::Corner, SpirePlot::Wedge, SpirePlot::Stepped]
			.into_iter()
			.enumerate()
		{
			let rank = [SpireRank::Principal, SpireRank::Major, SpireRank::Minor][(i + j) % 3];
			out.push((
				QuarterKind::SpireCourt(SpireSite { form: Some(form), plot: Some(plot), rank }),
				(i * 3 + j) as u32 * 17 + 4,
			));
		}
	}
	out
}

fn cloisters() -> Vec<(QuarterKind, u32)> {
	(0..6)
		.map(|s| (QuarterKind::HangingCloisters(CloisterSite::default().fitted(s as f32 * 0.6)), s))
		.collect()
}

fn precincts() -> Vec<(QuarterKind, u32)> {
	Precinct::ALL
		.into_iter()
		.enumerate()
		.flat_map(|(i, k)| {
			(0..3).map(move |s| {
				(QuarterKind::Garth(Precinct::new(k, (s + i as u32) as u8 % 4)), s * 31 + i as u32)
			})
		})
		.collect()
}

fn furnished(kind: QuarterKind, seed: u32) -> (Quarter, Survey) {
	let q = Quarter::generate(kind, seed);
	let mut parts = q.parts.clone();
	if let Some(h) = &q.hollow {
		for id in h.rooms() {
			parts.extend(h.detail(id).parts);
		}
	}
	if let Some(g) = &q.garth {
		for id in g.rooms() {
			parts.extend(g.detail(id).parts);
		}
	}
	(q, Survey::new(parts))
}

fn follow(s: &Survey, path: &[Vec3]) -> anyhow::Result<()> {
	let mut at = path[0];
	for w in path.windows(2) {
		let n = (w[0].distance(w[1]) / 0.06).ceil().max(1.) as usize;
		for i in 0..=n {
			let p = w[0].lerp(w[1], i as f32 / n as f32).with_y(at.y);
			at = s.step(p).with_context(|| {
				format!(
					"blocked at {p:?} on {:?} -> {:?}: {:?}",
					w[0],
					w[1],
					s.obstruction(p).or_else(|| s.obstruction(p + Vec3::Y * 0.18))
				)
			})?;
		}
		ensure!((at.y - w[1].y).abs() < 0.25, "reached {at:?}, expected {:?}", w[1]);
	}
	Ok(())
}

fn walk_all(cases: Vec<(QuarterKind, u32)>) -> anyhow::Result<()> {
	let mut errors = vec![];
	for (kind, seed) in cases {
		let c = kind.garth_contract(seed).context("contract")?;
		let (q, s) = furnished(kind, seed);
		for r in &c.routes {
			let mut back = r.points.clone();
			back.reverse();
			if let Err(e) = follow(&s, &r.points).and_then(|_| follow(&s, &back)) {
				errors.push(format!("{kind:?} {seed} {}: {e}", r.name));
			}
		}
		if let Some([a, b]) = q.public_walk {
			if let Err(e) = follow(&s, &[a, b]) {
				errors.push(format!("{kind:?} {seed} public walk: {e}"));
			}
		} else {
			errors.push(format!("{kind:?} {seed} has no public walk"));
		}
		for w in &q.court_walks {
			let mut l = w.to_vec();
			l.push(w[0]);
			if let Err(e) = follow(&s, &l) {
				errors.push(format!("{kind:?} {seed} residents: {e}"));
			}
		}
		if let Some(h) = &q.hollow {
			let half = kind.reservation();
			for mut climb in hollow::garth::climbs(h) {
				// Outward-facing doors open onto the neighbouring street.
				climb[0] = climb[0].clamp(
					v(-half.x + 0.1, -99., -half.y + 0.1),
					v(half.x - 0.1, 99., half.y - 0.1),
				);
				if let Err(e) = follow(&s, &climb) {
					errors.push(format!("{kind:?} {seed} home: {e}"));
					break;
				}
			}
		}
	}
	ensure!(errors.is_empty(), "{}", errors.join("\n"));
	Ok(())
}

#[test]
fn spire_court_routes_are_walkable_both_ways() -> anyhow::Result<()> {
	walk_all(spires())
}

#[test]
fn cloister_routes_are_walkable_both_ways() -> anyhow::Result<()> {
	walk_all(cloisters())
}

#[test]
fn precinct_routes_are_walkable_both_ways() -> anyhow::Result<()> {
	walk_all(precincts())
}

fn extent(p: &Instance) -> Option<(Vec3, Vec3)> {
	let r = match p.form {
		Form::Block => p.scale * 0.5,
		Form::Frustum(_) => p.scale * v(1., 0.5, 1.),
		_ => return None,
	};
	let half = (p.rotation * Vec3::X).abs() * r.x
		+ (p.rotation * Vec3::Y).abs() * r.y
		+ (p.rotation * Vec3::Z).abs() * r.z;
	Some((p.center - half, p.center + half))
}

#[test]
fn layouts_are_deterministic_bounded_and_keep_their_silhouette() -> anyhow::Result<()> {
	for (kind, seed) in spires().into_iter().chain(cloisters()).chain(precincts()) {
		let q = Quarter::generate(kind, seed);
		assert_eq!(q, Quarter::generate(kind, seed));
		let far = kind.skyline(seed).context("skyline")?;
		ensure!(far.parts.len() < q.parts.len(), "{kind:?}");
		ensure!(far.hollow.is_none() && far.garth.is_none() && far.landings.is_empty());
		ensure!(q.parts.len() < 16000, "{kind:?} has {} parts", q.parts.len());
		ensure!(far.parts.len() < 2500, "{kind:?} far has {} parts", far.parts.len());
		let half = kind.reservation();
		for p in q.parts.iter().chain(&far.parts) {
			ensure!(
				p.center.is_finite() && p.rotation.is_normalized() && p.scale.min_element() > 0.,
				"{kind:?} {p:?}"
			);
			if let Form::Arc { degrees, inner } = p.form {
				ensure!((1..360).contains(&degrees) && (1..100).contains(&inner));
			}
			if let Some((lo, hi)) = extent(p) {
				if lo.y < 2.5 && hi.y > 0.3 {
					let edge = lo.xz().abs().max(hi.xz().abs());
					ensure!(edge.cmple(half + 0.6).all(), "{kind:?} {seed} leaves its plot: {p:?}");
				}
			}
		}
		let top = |q: &Quarter| q.parts.iter().filter_map(extent).map(|e| e.1.y).fold(0., f32::max);
		// Distant tree proxies stand in for Chico trees on low precincts.
		let slack = if matches!(kind, QuarterKind::Garth(_)) { 9. } else { 4. };
		ensure!((top(&q) - top(&far)).abs() < slack, "{kind:?} near {} far {}", top(&q), top(&far));
		ensure!(q.views.len() >= 2);
	}
	Ok(())
}

#[test]
fn thresholds_sit_on_the_boundary_at_walkable_levels() -> anyhow::Result<()> {
	for (kind, seed) in spires().into_iter().chain(cloisters()).chain(precincts()) {
		let c = kind.garth_contract(seed).context("contract")?;
		let half = kind.reservation();
		let s = Survey::new(Quarter::generate(kind, seed).parts);
		for g in &c.gates {
			let edge = (g.at.xz().abs() - half).abs();
			ensure!(edge.min_element() < 0.01, "{kind:?} {g:?} is off the boundary");
			let inside = g.at - v(g.out.x, 0., g.out.y) * 0.8;
			ensure!(
				s.step(inside).is_some(),
				"{kind:?} {seed} {g:?} blocked: {:?}",
				s.obstruction(inside)
			);
		}
		if !matches!(kind, QuarterKind::Garth(_)) {
			for role in [GateRole::Public, GateRole::Side, GateRole::Service, GateRole::Upper] {
				ensure!(c.find(role).is_some(), "{kind:?} lacks {role:?}");
			}
			ensure!(!c.closed.is_empty() && !c.clearances.is_empty());
			ensure!(c.find(GateRole::Upper).is_some_and(|g| g.at.y == SpireSite::UPPER));
		}
	}
	Ok(())
}

#[test]
fn spire_forms_differ_and_outrank_the_catalog() -> anyhow::Result<()> {
	let a = QuarterKind::SpireCourt(SpireSite::default());
	assert_ne!(SpireSite::default().form(0), SpireSite::default().form(1));
	let (ca, cb) = (a.garth_contract(0).context("a")?, a.garth_contract(1).context("b")?);
	ensure!(ca.path("sister gallery").is_none() && cb.path("sister gallery").is_some());
	let top = ca.path("climb").and_then(|p| p.last()).context("climb")?;
	ensure!(top.y >= 20.);
	for seed in 0..12 {
		let k =
			QuarterKind::SpireCourt(SpireSite { rank: SpireRank::Principal, ..Default::default() });
		// Meridian, the tallest existing quarter, stands near 110 m.
		ensure!(k.garth_contract(seed).context("c")?.crown > 150.);
	}
	Ok(())
}

#[test]
fn cloister_water_runs_downhill_over_an_open_street() -> anyhow::Result<()> {
	for (kind, seed) in cloisters() {
		let c = kind.garth_contract(seed).context("contract")?;
		ensure!(c.water.windows(2).all(|w| w[1].y <= w[0].y), "{seed}");
		let (i, o) = (c.inlet().context("inlet")?, c.outlet().context("outlet")?);
		ensure!(i.y > SpireSite::UPPER && o.y < 1.);
		ensure!(!c.piers.is_empty());
		// The climb passes beneath a channel and later stands above that spot.
		let climb = c.path("climb").context("climb")?;
		let street = c.path("street").context("street")?;
		let above = *climb.last().context("end")?;
		ensure!(above.y == CloisterSite::UPPER);
		let s = Survey::new(Quarter::generate(kind, seed).parts);
		ensure!(s.step(above.with_y(0.)).is_some(), "{seed}: no street under {above:?}");
		ensure!(street.iter().any(|p| p.y == 0.));
		ensure!(c.water.iter().any(|w| w.y > above.y));
	}
	Ok(())
}

#[test]
fn rooms_load_near_the_viewer_and_unload_after() -> anyhow::Result<()> {
	for (kind, seed) in spires().into_iter().chain(cloisters()) {
		let q = Quarter::generate(kind, seed);
		let homes = q.hollow.as_ref().context("homes")?;
		ensure!(homes.rooms().count() >= 4, "{kind:?}");
		let door = hollow::garth::climbs(homes)[0][1];
		let near = homes.select(door, &[]);
		ensure!(!near.is_empty() && near.len() <= HollowPlan::LIMIT);
		ensure!(homes.select(door + Vec3::X * 300., &near).is_empty());
		assert_eq!(near, homes.select(door, &[]));
		let rooms = q.garth.as_ref().context("rooms")?;
		for id in rooms.rooms() {
			let at = rooms.center(id) + Vec3::Y;
			let near = rooms.select(at, &[]);
			ensure!(near.contains(&id), "{kind:?} {}", rooms.name(id));
			ensure!(rooms.select(at + Vec3::X * 300., &near).is_empty());
			assert_eq!(rooms.detail(id), rooms.detail(id));
		}
	}
	Ok(())
}

#[test]
fn cistern_stair_reaches_the_aqueduct_walk() -> anyhow::Result<()> {
	let path: Vec<Vec3> = (0..6).map(|i| v(0., 12. - i as f32 * 0.05, i as f32 * 12.)).collect();
	let works = GarthWorks::Aqueduct {
		path: path.clone().into(),
		ground: vec![0.; 6].into(),
		from: WorksEnd::Cistern(0.),
		to: WorksEnd::Join,
		seed: 1,
	};
	let mut q = Quarter::default();
	works.build(&mut q);
	// The reach arriving from upstream must leave the landing open.
	GarthWorks::Aqueduct {
		path: vec![v(0., 12.05, -12.), path[0]].into(),
		ground: vec![0.; 2].into(),
		from: WorksEnd::Join,
		to: WorksEnd::Cistern(0.),
		seed: 1,
	}
	.build(&mut q);
	q.parts.push(Instance {
		form: Form::Block,
		center: v(0., -0.5, 0.),
		scale: v(100., 1., 100.),
		rotation: Quat::IDENTITY,
		finish: 0,
	});
	let s = Survey::new(q.parts);
	let climb = GarthWorks::cistern_climb(path[0], Vec3::Z, 0.);
	follow(&s, &climb)?;
	// The street beneath stays open between piers.
	follow(&s, &[v(-8., 0., 42.), v(8., 0., 42.)])?;
	Ok(())
}

#[test]
fn liminal_plots_build() {
	use GarthPlotKind::*;
	for kind in [
		Square, Pocket, Infill, Stalls, Shrine, Orchard, Cottage, Grove, Terrace, Copse, Tree, Gate,
	] {
		for seed in 0..6 {
			let mut q = Quarter::default();
			GarthPlot { kind, at: v(3., -2., 5.), yaw: 0.7, half: kind.half(), seed }.build(&mut q);
			assert!(!q.parts.is_empty() || !q.trees.is_empty());
			assert!(
				q.parts.iter().all(|p| p.scale.min_element() > 0. && p.center.is_finite()),
				"{kind:?}"
			);
		}
	}
}
