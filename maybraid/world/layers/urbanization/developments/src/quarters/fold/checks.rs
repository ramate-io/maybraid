use super::*;
use crate::quarters::walk::{parts_with_bounds, walk, Bounds};

fn geometry(q: &Quarter) -> Vec<Bounds> {
	let mut all = Vec::new();
	for (p, b) in parts_with_bounds(q) {
		// Split the semicircular sill and handrail into the same five
		// degree sectors as the mesh. One box would seal the apartment.
		if let Form::Arc { degrees: 180, inner: inner @ (93 | 96) } = p.form {
			if (p.rotation * Vec3::Z).y > 0.99 {
				let point = |i: f32, r: f32| {
					let a = (i - 18.) * PI / 36.;
					p.center + p.rotation * (v(a.sin(), a.cos(), 0.) * p.scale * r)
				};
				for j in 0..36 {
					let mut lo = b.hi;
					let mut hi = b.lo;
					for i in [j as f32, j as f32 + 1.] {
						for r in [1., inner as f32 * 0.01] {
							let a = point(i, r);
							lo = lo.min(a);
							hi = hi.max(a);
						}
					}
					lo.y = b.lo.y;
					hi.y = b.hi.y;
					all.push(Bounds { lo, hi, floor: false });
				}
				continue;
			}
		}
		all.push(b);
	}
	all
}

fn check(seed: u32) -> (usize, usize) {
	let mut q = Quarter::generate(QuarterKind::Fold, seed);
	let plan = q.fold.take().unwrap();
	let shell = q.parts.len();
	let mut costs = vec![];
	for id in plan.rooms() {
		let detail = plan.detail(id);
		let (at, yaw) = pose(id.tower);
		let eye = at + Vec3::Y * (plan.offset(id) + 1.65);
		let selected = plan.select(eye, &[]);
		assert!(selected.contains(&id) && selected.len() <= FoldPlan::LIMIT);
		assert_eq!(plan.select(eye, &selected), selected);
		if id.tower < 10 && id.level > 0 {
			let stair = eye + Quat::from_rotation_y(yaw) * v(5.89, 0., -0.8);
			assert!(plan.select(stair, &[]).contains(&FoldRoom { level: id.level - 1, ..id }));
		}
		assert!((1..=2).contains(&detail.lamps.len()));
		costs.push(detail.parts.len());
		q.parts.extend(detail.parts);
	}
	let all = geometry(&q);
	let y = ROAD + plan.height();
	for x in [-46., 46.] {
		for h in [ROAD, y] {
			walk(&all, &[v(x, h, -54.), v(x, h, 54.)]);
		}
		// Ground routes from the trench to the outer lanes.
		for i in 0..4 {
			let z = crossing(i);
			walk(&all, &[v(8. * x.signum(), ROAD, z), v(x, ROAD, z)]);
		}
	}
	for i in plan.spans {
		let z = crossing(i);
		walk(&all, &[v(-46., y, z), v(46., y, z)]);
	}
	for t in 0..28 {
		let (at, yaw) = pose(t);
		let nearby: Vec<_> = all
			.iter()
			.copied()
			.filter(|b| {
				b.lo.x <= at.x + 15.
					&& b.hi.x >= at.x - 15.
					&& b.lo.z <= at.z + 13.
					&& b.hi.z >= at.z - 13.
			})
			.collect();
		for id in plan.rooms().filter(|id| id.tower == t) {
			let base = at + Vec3::Y * plan.offset(id);
			let parts: Vec<_> = nearby
				.iter()
				.copied()
				.filter(|b| b.lo.y < base.y + 6. && b.hi.y > base.y - 0.1)
				.collect();
			let p = |x, z| base + Quat::from_rotation_y(yaw) * v(x, 0., z);
			if t >= 10 {
				walk(&parts, &[p(-10., 0.), p(0., 0.), p(1., 0.)]);
				for s in [-1., 1.] {
					let end = if freight::linked(&plan, t, s) { 13. } else { 4. };
					walk(&parts, &[p(0., 0.), p(0., end * s)]);
				}
				continue;
			}
			if id.level == 0 || id.level == plan.deck {
				walk(&parts, &[p(14., 0.), p(4.9, 0.)]);
			}
			walk(&parts, &[p(5.89, 0.), p(-1.3, 0.), p(-4., 0.)]);
			for s in [-1., 1.] {
				walk(&parts, &[p(-1.3, 0.), p(-1.3, s * 7.)]);
			}
			if id.level + 1 == plan.heights[t as usize] {
				continue;
			}
			walk(&parts, &[p(3.91, 0.), p(3.91, -0.94)]);
			let halfway = Vec3::Y * (PITCH * 0.5);
			walk(
				&parts,
				&[
					p(3.91, -4.35) + halfway,
					p(3.91, -5.) + halfway,
					p(5.89, -5.) + halfway,
					p(5.89, -4.35) + halfway,
				],
			);
			for j in 0..11 {
				let d = 0.3 * (j as f32 + 0.5);
				for (x, z, k) in [(3.91, -1. - d, j + 1), (5.89, -4.3 + d, j + 12)] {
					let step = p(x, z) + Vec3::Y * (k as f32 * PITCH / 22.);
					walk(&parts, &[step, step]);
				}
			}
			let top = Vec3::Y * PITCH;
			walk(&parts, &[p(5.89, -0.95) + top, p(5.89, 0.) + top]);
		}
	}
	costs.sort_unstable();
	let resident = shell + costs.iter().rev().take(FoldPlan::LIMIT).sum::<usize>();
	let payload = resident * size_of::<Instance>() + 2 * FoldPlan::LIMIT * size_of::<Lamp>();
	assert!(payload <= 256 * 1024, "seed {seed} uses {payload} bytes");
	if matches!(seed, 0 | 17 | 73 | 114) {
		eprintln!(
			"Fold {seed} {plan:?}, {} rooms, {} shell, {} expanded, {resident} resident, {payload} logical bytes, {} plan bytes",
			costs.len(),
			shell,
			q.parts.len(),
			size_of::<FoldPlan>()
		);
	}
	(costs.len(), resident)
}
#[test]
fn from_trench_to_both_galleries_and_every_room() {
	assert_eq!(size_of::<FoldRoom>(), 2);
	assert!(size_of::<FoldPlan>() <= 24);
	for seed in [73, 0, 17, 114, u32::MAX] {
		check(seed);
	}
}
#[test]
#[ignore = "all Fold approaches, stairs, workshops and occupied spans"]
fn fold_corpus() {
	let mut rooms = 0;
	let mut peak = 0;
	let mut layouts = std::collections::BTreeSet::new();
	for seed in 0..512 {
		let (n, b) = check(seed);
		rooms += n;
		peak = peak.max(b);
		let p = FoldPlan::new(seed);
		layouts.insert((p.deck, p.spans, p.links));
	}
	eprintln!("Fold sweep {rooms} rooms, peak {peak}, {} arrangements", layouts.len());
	assert!(layouts.len() > 250);
}

#[test]
fn each_home_has_a_sleeping_bay_and_an_open_view() {
	let q = Quarter::generate(QuarterKind::Fold, 73);
	let plan = q.fold.as_ref().unwrap();
	for id in plan.rooms().filter(|id| id.tower < 10) {
		let (at, _) = pose(id.tower);
		let floor = at + Vec3::Y * plan.offset(id);
		let arc = |inner| {
			q.parts
				.iter()
				.find(|p| {
					p.form == Form::Arc { degrees: 180, inner }
						&& p.center.x == floor.x
						&& p.center.z == floor.z
						&& (0.0..PITCH).contains(&(p.center.y - floor.y))
				})
				.unwrap()
		};
		let head = arc(94);
		let sill = arc(96);
		assert!(head.center.y - sill.center.y - (head.scale.z + sill.scale.z) * 0.5 > 2.25);
		let room = plan.detail(id);
		let beds = room.parts.iter().filter(|p| p.form == Form::Palm(PalmSkin::Cushion)).count();
		assert!((1..=2).contains(&beds));
	}
}

#[test]
fn flight_line_clears_every_bridge_and_its_supports() {
	// Five metres either side of the centre line. The highest ship is
	// at 12 m with a 3.2 m dorsal fin. Reserve up to 16 m for overflight.
	for deck in 4..=6 {
		let mut plan = FoldPlan::new(73);
		plan.deck = deck;
		for spans in [[0, 2], [0, 3], [1, 2], [1, 3]] {
			plan.spans = spans;
			let mut q = Quarter::default();
			for i in 0..4 {
				crossings::coil(&mut q, &plan, i);
			}
			for (_, b) in parts_with_bounds(&q) {
				assert!(b.hi.x <= -5. || b.lo.x >= 5. || b.lo.y >= 16.);
			}
		}
	}
}

#[test]
fn flared_terraces_clear_the_field_blades() {
	// In plan, a diagonal separates the outer edge of every blade from
	// the widest tier next door. Check the half-resolution mesh too.
	// The home centre is 32 m from the rail and 13 m from the crossing.
	use FoldSkin::*;
	let plan = FoldPlan::new(73);
	let mut q = Quarter::default();
	crossings::coil(&mut q, &plan, 0);
	let mut homes = Quarter::default();
	for levels in 5..=13 {
		let mut variant = FoldPlan::new(73);
		variant.heights[0] = levels;
		homes::stack(&mut homes, &variant, 0);
	}
	for coarse in [false, true] {
		for (parts, blade) in [(&q.parts, true), (&homes.parts, false)] {
			for p in parts {
				let Form::Fold(skin) = p.form else { continue };
				if !matches!(skin, Vane | Edge | Return | Conductor | Fin | Flank | Deck | Eave) {
					continue;
				}
				let n = skin.steps(coarse);
				for i in 0..=n {
					for local in skin.section(i as f32 / n as f32) {
						let v = p.center + p.rotation * (p.scale * local);
						if blade {
							assert!(
								v.x.abs() + 2. * (v.z - crossing(0)).abs() < 25.2,
								"{skin:?} {v}"
							);
						} else {
							assert!(32. + v.x + 2. * (13. - v.z.abs()) > 26., "{skin:?} {v}");
						}
					}
				}
			}
		}
	}
}
