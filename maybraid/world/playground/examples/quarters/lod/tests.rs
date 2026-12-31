use super::*;
use urbanization_developments::quarters::PalmSkin;

fn check_page(q: &Quarter, templates: &mut Templates) {
	let mut owners = HashMap::new();
	let mut world = World::new();
	let page = Page::new(q, templates, Vec3::ZERO, |p| {
		*owners.entry((p.finish, upright(p))).or_insert_with(|| world.spawn_empty().id())
	});
	assert_eq!(page.parts.len(), q.parts.len());
	let mut capacity = vec![0; page.batches.len()];
	for (p, raw) in q.parts.iter().zip(&page.parts) {
		let index = raw[3] as usize;
		let batch = &page.batches[index];
		assert_eq!(batch.form, (p.form, false));
		assert_eq!(batch.owner, owners[&(p.finish, upright(p))]);
		let bounds = page.bounds[raw[7] as usize];
		assert!(bounds.iter().all(|v| v.is_finite()));
		let c = Vec3::from_slice(&bounds[..3]);
		let h = Vec3::from_slice(&bounds[4..7]);
		let (lo, hi) = batch.template.bounds(p);
		assert!((c - h - lo).max_element() < 0.001 && (hi - c - h).max_element() < 0.001);
		capacity[index] += 1;
		if batch.coarse != index as u32 {
			let low = &page.batches[batch.coarse as usize];
			assert!(low.template.indices.len() < batch.template.indices.len());
			assert_eq!(low.owner, batch.owner);
			assert_eq!(low.form, (p.form, true));
			capacity[batch.coarse as usize] += 1;
		}
	}
	let mut end = 0;
	for (b, n) in page.batches.iter().zip(capacity) {
		assert_eq!(b.first, end);
		assert_eq!(b.capacity, n);
		end += n;
	}
}

#[test]
fn page_ranges_are_disjoint_and_cover_each_possible_choice() {
	let mut templates = Templates::default();
	for seed in [0, 73, 114] {
		let q = Quarter::generate(QuarterKind::BlackWeir, seed);
		check_page(&q, &mut templates);
		let plan = WeirPlan::generate(seed);
		for id in plan.floors() {
			check_page(&plan.detail(id), &mut templates);
		}
		let court = Quarter::loom_shell(seed);
		check_page(&court, &mut templates);
		for room in court.court.into_iter().flatten() {
			check_page(&room.detail(), &mut templates);
		}
	}
}

#[test]
fn loom_rooms_round_trip_through_their_recipes() -> Result<(), &'static str> {
	for seed in [0, 73, 114, u32::MAX] {
		let full = Quarter::generate(QuarterKind::LoomGate, seed);
		let mut shell = Quarter::loom_shell(seed);
		assert_eq!(shell.views, full.views);
		assert!(shell.lamps.is_empty());
		let rooms = shell.court.take().ok_or("missing rooms")?;
		assert_eq!(rooms.len(), 4);
		for view in &shell.views {
			if matches!(view.name, "loom-office" | "loom-apartment" | "loom-workshop") {
				assert!(rooms.iter().any(|r| r.distance(view.eye) < 0.01));
			}
			if view.name == "loom-skyline" {
				assert!(rooms.iter().all(|r| r.distance(view.eye) > 28.));
			}
		}
		let mut expected = full.parts;
		for room in rooms {
			let detail = room.detail();
			assert_eq!(detail, room.detail());
			shell.lamps.extend(detail.lamps);
			let start = expected
				.windows(detail.parts.len())
				.position(|w| w == detail.parts)
				.ok_or("room changed when streamed")?;
			expected.drain(start..start + detail.parts.len());
		}
		assert_eq!(shell.parts, expected);
		assert_eq!(shell.lamps, full.lamps);
	}
	Ok(())
}

#[test]
fn cloth_and_frames_keep_their_silhouette_and_pump_spans_two_levels() {
	let mut templates = Templates::default();
	let court = Quarter::loom_shell(73);
	let page = Page::new(&court, &mut templates, Vec3::ZERO, |_| Entity::PLACEHOLDER);
	for (p, part) in court.parts.iter().zip(page.parts) {
		if matches!(
			p.form,
			Form::Palm(
				PalmSkin::Mantle(_) | PalmSkin::Border(_) | PalmSkin::Port | PalmSkin::Lancet
			)
		) {
			assert_eq!(page.bounds[part[7] as usize][3], 0.);
		}
	}
	let yard = Quarter::loom_shell(114);
	let page = Page::new(&yard, &mut templates, Vec3::ZERO, |_| Entity::PLACEHOLDER);
	let supports: Vec<_> = yard.details.iter().filter(|g| g.layer == Detail::Structure).collect();
	assert_eq!(supports.len(), 6);
	for g in supports {
		for i in g.parts.clone() {
			assert_eq!(page.bounds[page.parts[i][7] as usize][3], 0.);
		}
	}
	let plan = WeirPlan::generate(73);
	let mut halls = 0;
	for id in plan.floors() {
		let room = plan.detail(id);
		if let Some(hall) = room.details.iter().find(|r| r.layer == Detail::Hall) {
			halls += 1;
			let page = Page::new(&room, &mut templates, Vec3::ZERO, |_| Entity::PLACEHOLDER);
			// The raked uprights run from the quay to just below the second ceiling.
			let bounds = page.bounds[page.parts[hall.parts.start][7] as usize];
			let landing = 0.24 + 3.6;
			assert_eq!(bounds[3], 24.);
			assert!(bounds[1] - bounds[5] < landing - 3.);
			assert!(bounds[1] + bounds[5] > landing + 3.);
			assert!(page.bounds.iter().any(|b| b[3] == 8.));
		}
	}
	assert_eq!(halls, 1);
}
