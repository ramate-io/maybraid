use super::*;
use crate::quarters::walk::{check_hall, spans, walk};

fn inspect(seed: u32, verbose: bool, palm: bool) -> Result<(usize, usize), &'static str> {
	let q = if palm {
		Quarter::generate(QuarterKind::PalmCourt, seed)
	} else {
		Quarter::loom_shell(seed)
	};
	let c = q.court.as_deref().ok_or("no floor catalog")?;
	let floors = c.floors().count();
	assert_eq!(size_of::<CourtRoom>(), 2);
	let bytes = size_of::<CourtPlan>() + c.towers.capacity() * size_of::<Tower>();
	assert!(bytes <= 768);
	assert_eq!(
		c.towers.len(),
		if palm {
			20
		} else {
			22 - usize::from(plan::Plan::new(&SeededHash::new(seed)).yard.is_some())
		}
	);
	assert_eq!(
		q.parts
			.iter()
			.filter(|p| matches!(p.form, Form::Palm(PalmSkin::Deck(_))))
			.count() + c.towers.len(),
		floors
	);
	let mut all = Vec::new();
	let mut total = q.parts.len();
	let mut lamps = 0;
	let mut roles = std::collections::HashSet::new();
	for (index, &t) in c.towers.iter().enumerate() {
		let mut model = Quarter::default();
		let rot = Quat::from_rotation_y(t.yaw);
		let mut add = |p: &Instance| {
			let at = rot.inverse() * (p.center - t.at);
			let turn = rot.inverse() * p.rotation;
			match p.form {
				Form::Palm(PalmSkin::Deck(deck)) => {
					for [a, b, c, d] in deck.panels() {
						model.rot(
							at + turn * vec3((a + b) * 0.5, -0.12, (c + d) * 0.5),
							vec3(b - a, 0.24, d - c),
							turn,
							p.finish,
						);
					}
				}
				Form::Palm(PalmSkin::Cushion) => model.rot(at, p.scale, turn, p.finish),
				Form::Palm(_) => {}
				_ => model.instance(p.form, at, p.scale, turn, p.finish),
			}
		};
		// Select the actual shell in world space and rotate into the tower's
		// axes. Keep the exterior approach, including neighbouring footings.
		for p in &q.parts {
			if p.center.distance_squared(t.at) < (t.levels as f32 * STOREY + 21.).powi(2)
				|| p.scale.max_element() > 80.
			{
				let local = rot.inverse() * (p.center - t.at);
				let (w, d) = t.deck().half();
				if local.x.abs() <= w + 2.5 && local.z.abs() <= d + 2.5 || p.scale.x > 100. {
					add(p);
				}
			}
		}
		let mut uses = Vec::new();
		for level in 0..t.levels {
			let id = CourtRoom { tower: index as u8, level };
			let detail = c.detail(id);
			let role = rooms::purpose(t, level);
			roles.insert(role as u8);
			uses.push(format!("{role:?}"));
			total += detail.parts.len();
			lamps += detail.lamps.len();
			assert!(!detail.lamps.is_empty());
			all.push(
				detail.parts.len() * size_of::<Instance>() + detail.lamps.len() * size_of::<Lamp>(),
			);
			for p in &detail.parts {
				add(p);
			}
			let (w, d) = t.deck().half();
			for point in [
				vec3(0., 1.6, 0.),
				vec3(0., 1.6, d - 0.5),
				vec3(w - 0.5, 1.6, 0.),
				vec3(t.deck().stair(), 3.43, -2.86),
			] {
				let near = c.select(c.position(id) + rot * point, &[]);
				assert!(near.len() <= CourtPlan::LIMIT && near.contains(&id));
				if level + 1 < t.levels {
					assert!(near.contains(&CourtRoom { level: level + 1, ..id }));
				}
				if level > 0 {
					assert!(near.contains(&CourtRoom { level: level - 1, ..id }));
				}
			}
		}
		if verbose {
			eprintln!(
				"SITE {seed} {index} {:?} {:.3} {:.3} {:.5} {} {}",
				t.kind,
				t.at.x,
				t.at.z,
				t.yaw,
				t.levels,
				uses.join(",")
			);
		}
		let parts = spans(&model);
		let deck = t.deck();
		let (w, d) = deck.half();
		let pylon = deck == CourtDeck::Pylon;
		let door = if pylon { Vec3::X * w } else { Vec3::Z * d };
		let out = door.normalize();
		walk(&parts, &[door + out * 1.34 - Vec3::Y * 0.02, door + out * 0.06 - Vec3::Y * 0.02]);
		walk(&parts, &[door - out * 0.02, Vec3::ZERO]);
		if deck == CourtDeck::Return {
			// Rotate local +Z to +X for the shared switchback probe.
			for p in &mut model.parts {
				let r = Quat::from_rotation_y(FRAC_PI_2);
				p.center = r * p.center;
				p.rotation = r * p.rotation;
			}
			check_hall(&spans(&model), Vec3::ZERO, 1., 1., t.levels - 1, STOREY, 11);
			continue;
		}
		let x = deck.stair();
		let lane = if pylon { 0.65 } else { x + 1.86 };
		for level in 0..t.levels {
			let p = |x, z| vec3(x, level as f32 * STOREY, z);
			walk(&parts, &[p(x, -4.03), p(lane, -4.03), p(lane, 4.21), p(x, 4.21)]);
			if pylon {
				walk(&parts, &[p(lane, -5.), p(lane, 5.)]);
			} else if deck == CourtDeck::Fan {
				walk(&parts, &[p(lane, 4.21), p(2., 4.21), p(2., 2.25)]);
			} else {
				walk(&parts, &[p(lane, 4.21), p(0., 4.21), p(6.2, 4.21), p(6.2, 2.41)]);
			}
			if level + 1 == t.levels {
				continue;
			}
			walk(&parts, &[p(x, 4.21), p(x, 3.28)]);
			for k in 0..21 {
				let foot = p(x, 3. - 0.3 * k as f32) + Vec3::Y * (STOREY * (k + 1) as f32 / 21.);
				walk(&parts, &[foot, foot]);
			}
			walk(&parts, &[p(x, -3.17) + Vec3::Y * STOREY, p(x, -4.03) + Vec3::Y * STOREY]);
		}
	}
	all.sort_unstable();
	let bound = q.parts.len() * size_of::<Instance>()
		+ all.iter().rev().take(CourtPlan::LIMIT).sum::<usize>();
	if verbose {
		eprintln!("TOTAL seed={seed} towers={} levels={floors} roles={} shell={} expanded={total} lamps={lamps} plan={bytes} bound={bound}",c.towers.len(),roles.len(),q.parts.len());
	}
	Ok((floors, bound))
}

#[test]
fn all_tower_routes() -> Result<(), &'static str> {
	for seed in [73, 114, 0, 17, u32::MAX] {
		inspect(seed, true, false)?;
	}
	Ok(())
}
#[test]
#[ignore = "all 512 courts and their resident floor budgets"]
fn walk_court_corpus() -> Result<(), &'static str> {
	let mut range = usize::MAX..0;
	let mut peak = 0;
	for seed in 0..512 {
		let (n, b) = inspect(seed, false, false)?;
		range.start = range.start.min(n);
		range.end = range.end.max(n);
		peak = peak.max(b);
	}
	eprintln!("512 courts {} through {} floors, {peak} bytes", range.start, range.end);
	assert!(peak <= 256 * 1024);
	Ok(())
}

#[test]
fn boulevard_routes() -> Result<(), &'static str> {
	for seed in [73, 17, 7, 0, u32::MAX] {
		inspect(seed, true, true)?;
	}
	Ok(())
}
#[test]
#[ignore = "all Palm Court addresses"]
fn boulevard_corpus() -> Result<(), &'static str> {
	let (mut low, mut high, mut peak, mut total) = (usize::MAX, 0, 0, 0);
	for seed in 0..512 {
		let (n, b) = inspect(seed, false, true)?;
		low = low.min(n);
		high = high.max(n);
		peak = peak.max(b);
		total += n;
	}
	eprintln!("Palm Court {total} floors, {low}–{high}, peak {peak} bytes");
	assert!(peak <= 256 * 1024);
	Ok(())
}
