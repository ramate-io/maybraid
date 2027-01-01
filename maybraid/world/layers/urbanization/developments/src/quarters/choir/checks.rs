use super::*;

// A box around a curved stair fills in its entire well. Instead, test
// against the angle and inner/outer radius of the actual tread.
fn probe(parts: &[Instance], pos: Vec3) {
	let mut floor = false;
	for p in parts {
		let d = pos - p.center;
		let s = p.scale;
		match p.form {
			Form::Arc { degrees, inner } => {
				let top = s.z * 0.5 - d.y;
				if top < -0.01 || top - s.z > 1.8 {
					continue;
				}
				let local = p.rotation.inverse() * d;
				let r = local.truncate().length();
				let edge = (r - s.x).max(s.x * inner as f32 / 100. - r);
				if edge > 0.35 {
					continue;
				}
				let angle = local.x.atan2(local.y).abs() - (degrees as f32).to_radians() * 0.5;
				if angle <= 0.001 && edge <= 0.001 && top.abs() < 0.005 {
					floor = true;
				}
				if top > 0.201 {
					assert!(angle * r > 0.35, "{pos:?} obstructed by {p:?}");
				}
			}
			Form::Block | Form::Batter(_) | Form::Palm(PalmSkin::Cushion) => {
				let half = s * 0.5;
				if d.length_squared() > (half.length() + 1.9).powi(2) {
					continue;
				}
				// Clip the vertical probe against the widened local faces.
				let delta = p.rotation.inverse() * d;
				let up = p.rotation.inverse() * Vec3::Y;
				let (mut low, mut high) = (0.201_f32, 1.8_f32);
				for k in 0..3 {
					let extent = half[k] + 0.35 * (1. - up[k] * up[k]).max(0.).sqrt();
					if up[k].abs() < 0.0001 {
						if delta[k].abs() > extent {
							high = 0.;
							break;
						}
					} else {
						let mid = -delta[k] / up[k];
						let spread = extent / up[k].abs();
						low = low.max(mid - spread);
						high = high.min(mid + spread);
					}
				}
				assert!(low > high, "{pos:?} hits {p:?}");
			}
			Form::Frustum(t) => {
				if d.y + 1.8 > -s.y * 0.5 && d.y + 0.2 < s.y * 0.5 {
					assert!(
						d.with_y(0.).length() > s.x * (t as f32 / 1000.).max(1.) + 0.35,
						"{pos:?} hits {p:?}"
					);
				}
			}
			_ => {}
		}
	}
	assert!(floor, "no deck or stair below {pos:?}");
}

fn routes(seed: u32) {
	let q = Quarter::generate(QuarterKind::Choir, seed);
	let plan = q.vesper.as_ref().unwrap();
	let layout = plan.layout();
	for &root in &q.trees {
		assert!(root.x.abs().max(root.z.abs()) < 64.);
		for p in layout.pods {
			assert!(root.distance(p.at.with_y(0.)) >= p.r + 6.19);
		}
	}
	let mut sizes = Vec::new();
	for room in plan.rooms() {
		let p = layout.pods[room.pod as usize];
		let y = -(room.level as f32) * RISE;
		let eye = p.at + Vec3::Y * (y + 1.65);
		let selected = plan.select(eye, &[]);
		assert!(selected.contains(&room) && selected.len() <= VesperPlan::LIMIT);
		assert_eq!(selected, plan.select(eye, &selected));
		let mut page = plan.detail(room);
		sizes.push(page.parts.len());
		let mut local = Quarter::default();
		stair::build(&mut local, p);
		home::shell(&mut local, p);
		if room.level == 0 {
			bridge::parapet(&mut page, &layout, p.id);
		}
		let turn = Quat::from_rotation_y(p.yaw);
		local.parts.extend(page.parts.into_iter().map(|mut part| {
			part.center = turn.inverse() * (part.center - p.at);
			part.rotation = turn.inverse() * part.rotation;
			part
		}));
		let lane = if room.level > 0 {
			3.56
		} else if p.id == HALL {
			7.3
		} else {
			4.71
		};
		for j in 0..72 {
			probe(&local.parts, ray(TAU * j as f32 / 72.) * lane + Vec3::Y * y);
		}
		for j in 0..=24 {
			probe(&local.parts, v(0., y, 2.08 + (lane - 2.08) * j as f32 / 24.));
		}
		if room.level == 0 {
			// Follow each mouth from the ring to the outer edge. Keep
			// the probe in pod space even when the deck faces the hall.
			let exit = |dir: Vec3| {
				let axis = turn.inverse() * dir.with_y(0.).normalize();
				for j in 0..=18 {
					probe(&local.parts, axis * (lane + (p.r - 0.06 - lane) * j as f32 / 18.));
				}
			};
			if p.id == 0 {
				exit(Vec3::NEG_Z);
			}
			for (a, b) in layout.edges() {
				if a == p.id || b == p.id {
					exit(layout.pods[if a == p.id { b } else { a }].at - p.at);
				}
			}
		}
		if room.level < p.levels {
			for j in 0..=stair::COUNT {
				let (a, h) = stair::tread(j);
				probe(&local.parts, ray(a) * 2.08 + Vec3::Y * (y + h));
			}
		}
	}
	sizes.sort_unstable();
	let bound = q.parts.len() + sizes.iter().rev().take(VesperPlan::LIMIT).sum::<usize>();
	assert!(
		bound * size_of::<Instance>() + (q.lamps.len() + VesperPlan::LIMIT) * size_of::<Lamp>()
			<= 352 * 1024
	);
	for (i, j) in layout.edges() {
		let (a, b) = (layout.pods[i], layout.pods[j]);
		let (start, end) = bridge::ends(a, b);
		let line = (end - start).with_y(0.);
		assert!((end.y - start.y).abs() <= 0.226 * line.length());
		let distance = |p: Vec3| {
			let off = (p - start).with_y(0.);
			(off - line * (off.dot(line) / line.length_squared()).clamp(0., 1.)).length()
		};
		for &tree in &q.trees {
			assert!(distance(tree) > 7.69);
		}
		for other in layout.pods {
			if other.id != i && other.id != j {
				assert!(distance(other.at) > other.r + 1.6);
			}
		}
		let mut span = Quarter::default();
		bridge::span(&mut span, a, b);
		let deck = &span.parts[0];
		for (side, p) in [(-1., a), (1., b)] {
			let at = deck.center + deck.rotation * v(0., 0.16, side * deck.scale.z * 0.5);
			assert!((at.y - p.at.y).abs() < 0.001);
			for x in [-1.5, 1.5] {
				assert!((at + deck.rotation * Vec3::X * x).distance(p.at) < p.r);
			}
		}
	}
}

#[test]
fn vesper_routes_and_pages() {
	assert_eq!(size_of::<VesperPlan>(), 4);
	assert_eq!(size_of::<VesperRoom>(), 2);
	for seed in [0, 17, 73, 114, u32::MAX] {
		routes(seed);
	}
}

#[test]
#[ignore = "full Vesper layout, page and spiral stair survey"]
fn vesper_corpus() {
	let mut layouts = std::collections::BTreeSet::new();
	let mut levels = 0;
	for seed in 0..512 {
		let plan = VesperPlan::new(seed);
		layouts.insert(plan.layout().pods.map(|p| (p.spoke, p.levels)));
		levels += plan.rooms().count();
		routes(seed);
	}
	eprintln!("Vesper 512 seeds, {} layouts, {levels} levels", layouts.len());
	assert!(layouts.len() > 300);
}

#[test]
fn vesper_bank_lands_on_the_walk_and_rooms_hold_between_thresholds() {
	for seed in [0, 17, 73, 114, u32::MAX] {
		let plan = VesperPlan::new(seed);
		let p = plan.layout().pods[0];
		let mut bank = Quarter::default();
		bridge::approach(&mut bank, p);
		let treads: Vec<_> = bank
			.parts
			.iter()
			.filter(|part| part.form == Form::Block && part.scale.x > 3.)
			.collect();
		assert_eq!(treads.len(), 66);
		let first = treads[0];
		let top = first.center + Vec3::Y * (first.scale.y * 0.5);
		assert!((top.y - p.at.y).abs() < 0.001);
		for side in [-1., 1.] {
			assert!((top + Vec3::X * (side * first.scale.x * 0.5)).distance(p.at) < p.r);
		}
		for pair in treads.windows(2) {
			let delta = pair[0].center - pair[1].center;
			assert!((delta.y - 0.17).abs() < 0.001 && delta.z <= pair[0].scale.z);
		}
		let room = VesperRoom { pod: 0, level: 0 };
		let eye = |distance| p.at + v(0., 1.6, -p.r - distance);
		let near = plan.select(eye(14.99), &[]);
		assert!(near.contains(&room));
		assert!(!plan.select(eye(15.01), &[]).contains(&room));
		assert!(plan.select(eye(18.99), &near).contains(&room));
		assert!(!plan.select(eye(19.01), &near).contains(&room));
	}
}
