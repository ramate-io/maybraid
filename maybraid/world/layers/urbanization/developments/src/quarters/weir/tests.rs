//! Conservative route check on the actual quarter instances. The probe
//! needs a solid horizontal deck underfoot, not just an empty doorway.
use super::*;

struct Bounds {
	lo: Vec3,
	hi: Vec3,
	floor: bool,
}

fn spans(q: &Quarter) -> Vec<Bounds> {
	q.parts
		.iter()
		.filter_map(|p| {
			let radius = match p.form {
				Form::Block | Form::Shard => p.scale * 0.5,
				Form::Batter(_) => p.scale * 0.52,
				Form::Frustum(top) => p.scale * vec3(1., 0.5, 1.) * (top as f32 / 1000.).max(1.),
				Form::Ring(tube) => {
					let tube = tube as f32 / 1000.;
					p.scale * vec3(1. + tube, tube, 1. + tube)
				}
				Form::Ellipsoid | Form::Crown => p.scale * 1.15,
				// Runners hang between the deck and the open water.
				Form::Sail(_) => return None,
				_ => panic!("unbounded form {:?}", p.form),
			};
			let half = (p.rotation * Vec3::X).abs() * radius.x
				+ (p.rotation * Vec3::Y).abs() * radius.y
				+ (p.rotation * Vec3::Z).abs() * radius.z;
			Some(Bounds {
				lo: p.center - half,
				hi: p.center + half,
				floor: p.form == Form::Block && (p.rotation * Vec3::Y).y > 0.999,
			})
		})
		.collect()
}

// A 70 cm wide, 1.8 m tall walker. Sample flat runs every 15 cm,
// allowing for hairline plank seams and one riser at the next tread.
fn walk(parts: &[Bounds], path: &[Vec3]) {
	for segment in path.windows(2) {
		let (a, b) = (segment[0], segment[1]);
		let steps = (a.distance(b) / 0.15).ceil().max(1.) as usize;
		let mut supported = vec![false; steps + 1];
		let low = a.min(b) - vec3(0.35, 0.01, 0.35);
		let high = a.max(b) + vec3(0.35, 1.8, 0.35);
		for part in parts {
			if part.lo.cmpgt(high).any() || part.hi.cmplt(low).any() {
				continue;
			}
			for (j, ok) in supported.iter_mut().enumerate() {
				let p = a.lerp(b, j as f32 / steps as f32);
				let d = (part.lo - p).max(p - part.hi);
				let edge = d.x.max(d.z);
				if part.floor && edge <= 0.005 && (part.hi.y - p.y).abs() < 0.005 {
					*ok = true;
				}
				assert!(
					edge >= 0.35 - 1e-4 || part.hi.y <= p.y + 0.19 || part.lo.y >= p.y + 1.8,
					"blocked at {p:?} by {:?}..{:?}",
					part.lo,
					part.hi
				);
			}
		}
		assert!(supported.iter().all(|s| *s), "missing floor from {a:?} to {b:?}");
	}
}

#[test]
fn routes_between_quays_stairs_workrooms_and_galleries() {
	for seed in [73, 114] {
		let mut district = Quarter::generate(QuarterKind::BlackWeir, seed);
		for id in WeirFloor::all() {
			district.parts.extend(id.detail().parts);
		}
		let parts = spans(&district);
		let cross = |z, y| walk(&parts, &[vec3(-CENTRE, y, z), vec3(CENTRE, y, z)]);
		for z in CROSSINGS {
			walk(&parts, &[vec3(-5.3, QUAY, z), vec3(5.3, QUAY, z)]);
		}
		for side in [-1., 1.] {
			walk(&parts, &[vec3(side * 5.3, QUAY, -25.), vec3(side * 5.3, QUAY, 67.)]);
			let (start, end) = if side < 0. { (-8., 19.) } else { (19., 48.) };
			let at = |x, z| vec3(side * x, QUAY + FLOOR * 2., z);
			walk(&parts, &[at(CENTRE, start), at(11.9, start), at(11.9, end), at(CENTRE, end)]);
		}
		for c in PAIRS {
			cross(c.z, c.deck());
			cross(c.z, QUAY);
		}
		for side in [-1., 1.] {
			let at = |x: f32, z| vec3(side * x, QUAY, z);
			walk(&parts, &[at(39., -64.), at(39., 67.)]);
			let y = ROWS[0].deck();
			walk(
				&parts,
				&[vec3(side * ROWS[0].x, y, ROWS[0].z), vec3(side * ROWS[5].x, y, ROWS[5].z)],
			);
			for z in [-22., 33.5, 67.] {
				walk(&parts, &[at(5.3, z), at(39., z)]);
			}
		}
		for c in ROWS {
			for side in [-1., 1.] {
				let start = if c.front == Front::Canal { 5.3 } else { 39. };
				walk(&parts, &[vec3(side * start, QUAY, c.z), vec3(side * c.x, QUAY, c.z)]);
				for level in 0..=c.storeys {
					let y = QUAY + level as f32 * FLOOR;
					let p = |x: f32, z: f32| {
						vec3(side * c.x + c.facing(side) * z, y, c.z - c.facing(side) * x)
					};
					walk(&parts, &[p(0., 0.), p(-4.7, 0.), p(-4.7, -2.4)]);
					walk(&parts, &[p(0., 0.), p(0., 4.), p(6., 4.), p(6., 2.4)]);
					walk(&parts, &[p(0., 0.), p(2.37, 0.), p(2.37, -3.56), p(5.4, -3.56)]);
					if level == c.storeys {
						continue;
					}
					walk(&parts, &[p(-4.7, -2.4), p(-3.55, -2.4)]);
					let half = |x, z| p(x, z) + Vec3::Y * 1.8;
					walk(
						&parts,
						&[half(-0.35, -2.4), half(0.65, -2.4), half(0.65, -4.6), half(-0.35, -4.6)],
					);
					for j in 0..10 {
						let d = j as f32 * 0.3 + 0.15;
						for (x, z, h) in [(-3.4 + d, -2.4, 0.), (-0.4 - d, -4.6, 1.8)] {
							let foot = p(x, z) + Vec3::Y * (h + (j + 1) as f32 * 0.18);
							walk(&parts, &[foot, foot]);
						}
					}
					let up = |x, z| p(x, z) + Vec3::Y * FLOOR;
					walk(&parts, &[up(-3.45, -4.6), up(-4.7, -4.6), up(-4.7, -2.4)]);
				}
			}
		}
	}
}

#[test]
fn detail_is_bounded_and_reaches_every_stair() {
	assert_eq!(size_of::<WeirFloor>(), 2);
	let keys: Vec<_> = WeirFloor::all().collect();
	assert_eq!(keys.len(), 112);
	assert_eq!(keys.iter().filter(|f| f.level == 0).count(), 20);
	assert_eq!(keys.iter().collect::<std::collections::HashSet<_>>().len(), keys.len());
	let district = Quarter::generate(QuarterKind::BlackWeir, 73);
	assert!(district.lamps.is_empty());
	assert!(WeirFloor::select(Vec3::Y * 93., &keys).is_empty());
	for id in keys.iter().copied() {
		let d = id.detail();
		assert_eq!(d, id.detail());
		assert_eq!(d.lamps.len(), 2);
		assert!(d.views.is_empty());
		assert!(d.parts.iter().all(|p| p.center.is_finite()
			&& p.rotation.is_normalized()
			&& p.scale.min_element() > 0.));
		// Sweep a one-metre grid over each room and its threshold.
		// Offer the selector every possible retention candidate so that
		// competing floors can fill the cap even on a cold test run.
		let yaw = Quat::from_rotation_y(id.row().facing(id.side()) * FRAC_PI_2);
		for x in -9..=9 {
			for z in -5..=9 {
				let eye = id.position() + yaw * vec3(x as f32, 1.75, z as f32);
				let selection = WeirFloor::select(eye, &keys);
				assert!(selection.len() <= WeirFloor::LIMIT && selection.contains(&id));
				if id.level > 0 {
					assert!(selection.contains(&WeirFloor { level: id.level - 1, ..id }));
				}
				if id.level < id.row().storeys {
					assert!(selection.contains(&WeirFloor { level: id.level + 1, ..id }));
				}
			}
		}
	}
	for pair in PAIRS {
		let visible = WeirFloor::select(vec3(0., pair.deck() + 1.65, pair.z), &[]);
		for id in keys.iter().filter(|i| i.row().z == pair.z && i.level == pair.storeys) {
			assert!(visible.contains(id));
		}
	}
	let id = keys[0];
	let at = |d| id.position() + Vec3::X * (FACE + d);
	assert!(!WeirFloor::select(at(17.), &[]).contains(&id));
	assert!(WeirFloor::select(at(17.), &[id]).contains(&id));
	assert!(!WeirFloor::select(at(20.1), &[id]).contains(&id));
}
