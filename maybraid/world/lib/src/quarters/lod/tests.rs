use super::*;
use urbanization_developments::quarters::PalmSkin;
use urbanization_developments::quarters::RingStyle;

fn check_page(q: &Quarter, templates: &mut Templates) {
	let mut owners = HashMap::new();
	let mut world = World::new();
	let page = Page::new(q, templates, Transform::IDENTITY, |p| {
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
		if let Some(plan) = court.court {
			for id in plan.floors() {
				check_page(&plan.detail(id), &mut templates);
			}
		}
	}
}

#[test]
fn loom_rooms_round_trip_through_their_recipes() -> Result<(), &'static str> {
	for seed in [0, 73, 114, u32::MAX] {
		let shell = Quarter::generate(QuarterKind::LoomGate, seed);
		assert!(shell.lamps.is_empty());
		let plan = shell.court.as_deref().ok_or("missing court")?;
		let mut last = Vec::new();
		for view in &shell.views {
			last = plan.select(view.eye, &last);
			if view.name == "loom-skyline" {
				assert!(last.is_empty());
			}
			if matches!(
				view.name,
				"loom-office"
					| "loom-apartment"
					| "loom-workshop"
					| "loom-beacon" | "loom-guest"
					| "loom-fold"
			) {
				assert!(last
					.iter()
					.any(|&id| (view.eye.y - plan.position(id).y - 1.6).abs() < 0.25
						&& view.eye.distance(plan.position(id)) < 10.));
			}
		}
		for id in plan.floors() {
			let room = plan.detail(id);
			assert_eq!(room, plan.detail(id));
			assert!(room.court.is_none() && room.views.is_empty() && !room.lamps.is_empty());
		}
	}
	Ok(())
}

#[test]
fn cloth_and_frames_keep_their_silhouette_and_pump_spans_two_levels() {
	let mut templates = Templates::default();
	let court = Quarter::loom_shell(73);
	let page = Page::new(&court, &mut templates, Transform::IDENTITY, |_| Entity::PLACEHOLDER);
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
	let page = Page::new(&yard, &mut templates, Transform::IDENTITY, |_| Entity::PLACEHOLDER);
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
			let page =
				Page::new(&room, &mut templates, Transform::IDENTITY, |_| Entity::PLACEHOLDER);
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

#[test]
fn tilted_market_preserves_draw_bounds_and_local_selection() -> Result<(), &'static str> {
	let site =
		Transform::from_xyz(21618., -424., 20762.).with_rotation(Quat::from_rotation_y(0.73));
	let mut templates = Templates::default();
	let q = Quarter::generate(QuarterKind::Exchange, 73);
	check_page(&q, &mut templates);
	let page = Page::new(&q, &mut templates, site, |_| Entity::PLACEHOLDER);
	// The tower colonnades are thin enough to be classified as small trim
	// on their own. Each needs the full dome's bounds and unlimited reach.
	let mut columns = 0;
	for (p, raw) in q.parts.iter().zip(&page.parts) {
		if p.form == Form::Frustum(1000) && p.scale == Vec3::new(0.16, 2.5, 0.16) {
			let b = page.bounds[raw[7] as usize];
			assert_eq!(b[3], 0.);
			assert!(b[4] > 3. && b[6] > 3.);
			columns += 1;
		}
	}
	assert_eq!(columns, 4 * 12);
	for (p, raw) in q.parts.iter().zip(&page.parts) {
		let c = Vec3::new(f32::from_bits(raw[0]), f32::from_bits(raw[1]), f32::from_bits(raw[2]));
		let rot = Quat::from_xyzw(
			f32::from_bits(raw[8]),
			f32::from_bits(raw[9]),
			f32::from_bits(raw[10]),
			f32::from_bits(raw[11]),
		);
		assert!(c.abs_diff_eq(site.transform_point(p.center), 0.001));
		assert!(rot.abs_diff_eq(site.rotation * p.rotation, 0.00001));
		let batch = &page.batches[raw[3] as usize];
		let placed = Instance { center: c, rotation: rot, ..*p };
		for i in [raw[3], batch.coarse] {
			let b = &page.batches[i as usize];
			let (lo, hi) = b.template.bounds(&placed);
			let center: Vec3 = b.envelope.center.into();
			let half: Vec3 = b.envelope.half_extents.into();
			assert!((center - half).cmple(lo).all() && (center + half).cmpge(hi).all());
		}
	}
	let plan = q.exchange.as_deref().ok_or("missing exchange")?;
	let mut sizes = Vec::new();
	for key in plan.floors() {
		let detail = plan.detail(key);
		check_page(&detail, &mut templates);
		sizes.push(
			detail.parts.len() * size_of::<Instance>()
				+ detail.lamps.len() * size_of::<urbanization_developments::quarters::Lamp>(),
		);
	}
	sizes.sort_unstable();
	let bound = q.parts.len() * size_of::<Instance>()
		+ q.lamps.len() * size_of::<urbanization_developments::quarters::Lamp>()
		+ sizes.iter().rev().take(ExchangePlan::LIMIT).sum::<usize>();
	assert!(bound <= 256 * 1024);
	eprintln!(
		"Exchange: {} shell instances, {bound} bytes including eight largest floors and lamps",
		q.parts.len()
	);
	for view in &q.views {
		let selection = plan.select(view.eye, &[]);
		if view.name == "town" {
			assert!(selection.is_empty());
		}
		if view.name == "saffron-home" {
			assert!(!selection.is_empty());
		}
	}
	Ok(())
}

#[test]
fn fold_rooms_share_templates_and_leave_the_skyline_unfurnished() {
	let mut templates = Templates::default();
	for seed in [73, 17, 114] {
		let shell = Quarter::generate(QuarterKind::Fold, seed);
		check_page(&shell, &mut templates);
		let plan = shell.fold.as_ref().unwrap();
		assert!(shell.lamps.is_empty());
		let mut last = Vec::new();
		for view in &shell.views {
			last = plan.select(view.eye, &last);
			assert!(last.len() <= FoldPlan::LIMIT);
			match view.name {
				"fold" | "fold-plan" => assert!(last.is_empty()),
				"loft" | "fold-coils" | "fold-gallery" | "fold-stairs" => assert!(!last.is_empty()),
				_ => {}
			}
		}
		for id in plan.rooms() {
			let room = plan.detail(id);
			assert_eq!(room, plan.detail(id));
			check_page(&room, &mut templates);
		}
	}
}

#[test]
fn fold_shells_keep_clean_faces_at_both_resolutions() {
	let q = Quarter::generate(QuarterKind::Fold, 73);
	let skins: std::collections::HashSet<_> = q
		.parts
		.iter()
		.filter_map(|p| match p.form {
			Form::Fold(skin) => Some(skin),
			_ => None,
		})
		.collect();
	assert_eq!(skins.len(), 16);
	for skin in skins {
		for coarse in [false, true] {
			let mesh = fold_mesh(skin, coarse);
			let Some(VertexAttributeValues::Float32x3(points)) =
				mesh.attribute(Mesh::ATTRIBUTE_POSITION)
			else {
				panic!("missing positions")
			};
			let Some(VertexAttributeValues::Float32x3(normals)) =
				mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
			else {
				panic!("missing normals")
			};
			assert_eq!(points.len(), normals.len());
			assert!(normals.iter().all(|n| Vec3::from_array(*n).is_normalized()), "{skin:?}");
			let indices = mesh.indices().unwrap();
			let caps = if skin.closed() { 0 } else { 4 };
			assert_eq!(indices.len(), 3 * (8 * skin.steps(coarse) + caps));
			let positions = indices.iter().map(|i| Vec3::from_array(points[i])).collect::<Vec<_>>();
			for tri in positions.chunks_exact(3) {
				let area = (tri[1] - tri[0]).cross(tri[2] - tri[0]);
				assert!(area.is_finite() && area.length_squared() > 0., "{skin:?} {coarse}");
			}
		}
	}
}

#[test]
fn orra_procession_keeps_the_gate_ornaments_together() {
	let q = Quarter::generate(QuarterKind::Raincourt, 73);
	let eye = q.views.iter().find(|v| v.name == "races").unwrap().eye;
	let page =
		Page::new(&q, &mut Templates::default(), Transform::IDENTITY, |_| Entity::PLACEHOLDER);
	let mut jewels = 0;
	let mut links = 0;
	let mut pegs = 0;
	for (p, raw) in q.parts.iter().zip(&page.parts) {
		// Identify the original geometry independently of the assigned layer.
		match p.form {
			Form::Ellipsoid if p.scale == Vec3::new(0.26, 0.26, 0.13) => jewels += 1,
			Form::Ring(_) if p.scale == Vec3::splat(0.241) => links += 1,
			Form::Block if p.scale == Vec3::new(0.23, 0.22, 1.44) => pegs += 1,
			_ => continue,
		}
		let b = page.bounds[raw[7] as usize];
		let distance = ((eye - Vec3::from_slice(&b[..3])).abs() - Vec3::from_slice(&b[4..7]))
			.max(Vec3::ZERO)
			.length();
		// Approach from outside with no visibility history. The pieces must
		// survive this view but still cull beyond the district.
		assert!(distance <= b[3] && b[3] <= 96., "{p:?} at {distance} m, reach {}", b[3]);
	}
	assert_eq!((jewels, links), (8, 23));
	assert!(pegs > 150);
}

#[test]
fn orra_pages_keep_the_roofs_and_drop_the_workshop_tools() {
	let mut templates = Templates::default();
	for seed in [73, 114, 17] {
		let q = Quarter::generate(QuarterKind::Raincourt, seed);
		check_page(&q, &mut templates);
		let plan = q.orra.as_ref().unwrap();
		for id in plan.rooms() {
			let room = plan.detail(id);
			assert_eq!(room, plan.detail(id));
			check_page(&room, &mut templates);
		}
		let mut last = Vec::new();
		for view in &q.views {
			last = plan.select(view.eye, &last);
			assert!(last.len() <= OrraPlan::LIMIT);
			match view.name {
				"orra" | "orra-map" => assert!(last.is_empty()),
				"orra-home" | "orra-gallery" | "orra-court" => assert!(!last.is_empty()),
				_ => {}
			}
		}
	}
	for skin in
		[RainSkin::Vault, RainSkin::Strap, RainSkin::Collar, RainSkin::Lining, RainSkin::Edge]
	{
		for coarse in [true, false] {
			let mesh = rain_mesh(skin, coarse);
			let Some(VertexAttributeValues::Float32x3(normals)) =
				mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
			else {
				panic!("missing normals")
			};
			assert!(normals.iter().all(|&n| Vec3::from_array(n).is_normalized()), "{skin:?}");
			assert_eq!(mesh.indices().unwrap().len(), 3 * (8 * skin.steps(coarse) + 4));
		}
	}
}

#[test]
fn vesper_horns_change_resolution_as_one_and_rooms_stream_separately() {
	let mut templates = Templates::default();
	for seed in [73, 114] {
		let q = Quarter::generate(QuarterKind::Choir, seed);
		check_page(&q, &mut templates);
		let page = Page::new(&q, &mut templates, Transform::IDENTITY, |_| Entity::PLACEHOLDER);
		let skins = q
			.parts
			.iter()
			.zip(&page.parts)
			.filter_map(|(part, raw)| {
				if !matches!(part.form, Form::Horn(_)) {
					return None;
				}
				assert_ne!(page.batches[raw[3] as usize].coarse, raw[3]);
				let bounds = page.bounds[raw[7] as usize];
				assert_eq!(bounds[3], 0.);
				assert!(bounds[7] > 0.);
				Some(bounds)
			})
			.collect::<Vec<_>>();
		assert_eq!(skins.len(), 33);
		for horn in skins.chunks_exact(3) {
			assert_eq!(horn[0], horn[1]);
			assert_eq!(horn[0], horn[2]);
		}
		let plan = q.vesper.as_ref().unwrap();
		for id in plan.rooms() {
			let room = plan.detail(id);
			assert!(!room.parts.is_empty());
			assert_eq!(room, plan.detail(id));
			check_page(&room, &mut templates);
		}
		let mut last = Vec::new();
		for view in &q.views {
			last = plan.select(view.eye, &last);
			assert!(last.len() <= VesperPlan::LIMIT);
			match view.name {
				"vesper-plan" | "vesper" => assert!(last.is_empty()),
				"vesper-loft" | "vesper-nest" | "vesper-hall" => assert!(!last.is_empty()),
				_ => {}
			}
		}
	}
	use PodSkin::*;
	for skin in [Mantle, Hem, Brow, Shade, Rim, Keel, Lace] {
		for coarse in [true, false] {
			let mesh = pod_mesh(skin, coarse);
			let Some(VertexAttributeValues::Float32x3(normals)) =
				mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
			else {
				panic!("missing normals")
			};
			assert!(normals.iter().all(|&n| Vec3::from_array(n).is_normalized()), "{skin:?}");
			let caps = if skin.closed() { 0 } else { 4 };
			assert_eq!(mesh.indices().unwrap().len(), 3 * (8 * skin.steps(coarse) + caps));
		}
	}
}

#[test]
fn meridian_hulls_keep_outward_normals_and_reduce_at_distance() {
	use urbanization_developments::quarters::Hull::*;
	for kind in [Spine, Cabin, Foil, Engine, Hold] {
		for coarse in [false, true] {
			let (n, m) = if coarse { (12, 8) } else { (24, 16) };
			let mesh = port::hull(kind, coarse);
			let Some(VertexAttributeValues::Float32x3(normals)) =
				mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
			else {
				panic!("hull normals")
			};
			assert!(normals.iter().all(|&n| Vec3::from(n).is_normalized()), "{kind:?}");
			for ring in 0..=m {
				assert!(normals[ring * n][0] > 0., "inward skin {kind:?}");
				assert!(normals[ring * n + n / 4][1] < 0.);
			}
			assert!(normals[(m + 1) * n][2] < -0.99);
			assert!(normals[(m + 1) * n + n + 1][2] > 0.99);
			assert_eq!(mesh.indices().unwrap().len(), 6 * n * (m + 1));
		}
	}
}
#[test]
fn meridian_pages_follow_the_room_and_leave_the_flight_corridor_clear() {
	let mut templates = Templates::default();
	for seed in [0, 73, 114] {
		let q = Quarter::generate(QuarterKind::Meridian, seed);
		check_page(&q, &mut templates);
		let plan = q.ports.as_deref().unwrap();
		assert_eq!(plan.canopies().count(), 6);
		for room in plan.rooms() {
			let page = plan.detail(room);
			assert_eq!(page, plan.detail(room));
			check_page(&page, &mut templates);
		}
		let mut prior = Vec::new();
		for view in &q.views {
			prior = plan.select(view.eye, &prior);
			assert!(prior.len() <= MeridianPlan::LIMIT);
			match view.name {
				"span" | "port" | "meridian-map" => assert!(prior.is_empty()),
				"meridian-gallery" | "meridian-shop" | "meridian-customs" => {
					assert!(!prior.is_empty())
				}
				_ => {}
			}
		}
	}
}

#[test]
fn eclipse_shell_has_two_faces_and_an_open_crown() {
	use bevy::mesh::VertexAttributeValues;
	let mut templates = Templates::default();
	for seed in [73, 114] {
		let q = Quarter::generate(QuarterKind::Eclipse, seed);
		check_page(&q, &mut templates);
		let page = Page::new(&q, &mut templates, Transform::IDENTITY, |_| Entity::PLACEHOLDER);
		let mut tile_count = 0;
		for g in q.details.iter().filter(|g| g.layer == Detail::Structure) {
			let tiles = &page.parts[g.parts.clone()];
			let id = tiles[0][7];
			assert_eq!(tiles.len(), 8);
			assert!(tiles.iter().all(|t| t[7] == id));
			assert_eq!(page.bounds[id as usize][3], 0., "mosaic disappears at distance");
			tile_count += tiles.len();
		}
		assert!(tile_count > 2000);
	}
	let mesh = super::super::earth::firmament();
	let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
	else {
		panic!("missing positions");
	};
	let mut faces = [0, 0];
	let positions: Vec<_> =
		mesh.indices().unwrap().iter().map(|i| Vec3::from_array(points[i])).collect();
	for tri in positions.chunks_exact(3) {
		let area = (tri[1] - tri[0]).cross(tri[2] - tri[0]);
		assert!(area.is_finite() && area.length_squared() > 0.);
		let center = (tri[0] + tri[1] + tri[2]) / 3.;
		assert!(center.x.hypot(center.z) > 0.20);
		let facing = area.normalize().dot(center);
		if facing.abs() > 0.9 {
			faces[usize::from(facing > 0.)] += 1;
			assert_eq!(facing > 0., center.length() > 0.99);
		}
	}
	assert!(faces[0] > 0 && faces[0] == faces[1]);
}

#[test]
fn eclipse_pages_round_trip_across_all_halls() {
	assert!(size_of::<EclipsePlan>() <= 8);
	assert_eq!(size_of::<EclipseRoom>(), 1);
	let mut templates = Templates::default();
	let mut halls = Vec::new();
	for seed in [73, 0, 114, 4, 6] {
		let q = Quarter::generate(QuarterKind::Eclipse, seed);
		let recipe = q.eclipse.unwrap();
		assert!(!halls.contains(&recipe.hall));
		halls.push(recipe.hall);
		let mut active = Vec::new();
		for id in recipe.rooms() {
			let page = recipe.detail(id);
			assert_eq!(page, recipe.detail(id));
			check_page(&page, &mut templates);
			active = recipe.select(recipe.position(id), &active);
			assert!(active.contains(&id) && active.len() <= EclipsePlan::LIMIT);
		}
		for view in &q.views {
			active = recipe.select(view.eye, &active);
			assert!(active.len() <= EclipsePlan::LIMIT);
			if view.name == "eclipse" {
				assert!(active.is_empty());
			}
		}
	}
}

#[test]
fn ring_hall_rebuilds_stalls_with_bounded_residency() {
	// The style tag fits in the previous optional recipe allocation.
	assert_eq!(size_of::<Option<RingPlan>>(), 8);
	assert_eq!(size_of::<RingRoom>(), 1);
	let mut templates = Templates::default();
	for (seed, style) in [73, 114, 0]
		.into_iter()
		.flat_map(|n| [RingStyle::Arcade, RingStyle::Suspended].map(|s| (n, s)))
	{
		let q = Quarter::ring(RingPlan::with_style(seed, style));
		let plan = q.ring.unwrap();
		check_page(&q, &mut templates);
		let mut selected = vec![];
		for id in plan.rooms() {
			let page = plan.detail(id);
			check_page(&page, &mut templates);
			assert_eq!(page, plan.detail(id));
			selected = plan.select(plan.position(id), &selected);
			assert!(selected.contains(&id) && selected.len() <= RingPlan::LIMIT);
		}
		for view in &q.views {
			selected = plan.select(view.eye, &selected);
			assert!(selected.len() <= RingPlan::LIMIT);
			if view.name == "ring" {
				assert!(selected.is_empty());
			}
			if matches!(view.name, "ring-auction" | "ring-store" | "ring-loom") {
				assert!(
					!selected.is_empty() && plan.position(selected[0]).distance(view.eye) < 2.5
				);
			}
		}
	}
}

#[test]
fn overhang_stays_loaded_to_the_tip_of_each_office() {
	assert_eq!(size_of::<OverhangPlan>(), 4);
	assert_eq!(size_of::<Wing>(), 1);
	let mut templates = Templates::default();
	for seed in [0, 73, 114] {
		let q = Quarter::generate(QuarterKind::Bourse, seed);
		let plan = q.overhang.unwrap();
		check_page(&q, &mut templates);
		let mut selected = Vec::new();
		for w in plan.rooms() {
			let page = plan.detail(w);
			check_page(&page, &mut templates);
			assert_eq!(page, plan.detail(w));
			selected = plan.select(plan.position(w), &selected);
			assert!(selected.contains(&w) && selected.len() <= OverhangPlan::LIMIT);
		}
		for view in &q.views {
			selected = plan.select(view.eye, &selected);
			assert!(selected.len() <= OverhangPlan::LIMIT);
			if view.name == "hall" {
				assert!(selected.is_empty());
			}
			if matches!(view.name, "overhang-office" | "overhang-bow" | "overhang-press") {
				assert!(!selected.is_empty());
			}
		}
	}
}

#[test]
fn weathered_finishes_keep_legacy_relief_on_mapped_pages() {
	use building_shaders::UrbanSurfaceKind;
	let field = Some(Handle::default());
	let sample = |kind: Finish, map| {
		let part = Instance {
			form: Form::Frustum(1000),
			center: Vec3::ZERO,
			scale: vec3(0.125, 2.64, 0.125),
			rotation: Quat::IDENTITY,
			finish: ((kind as u32) << 24) | 0x3c7c75,
		};
		surface_material(&part, false, Transform::IDENTITY, map)
	};
	let old = sample(Finish::Alloy, &None);
	let banded = sample(Finish::BandedAlloy, &field);
	assert_eq!(banded.params.kind, UrbanSurfaceKind::Iron.as_u32());
	assert_eq!(banded.params.colors, old.params.colors);
	assert_eq!(banded.params.scalars, old.params.scalars);
	assert_eq!(banded.params.site, Vec4::ZERO);
	assert!(banded.district.is_none());
	let worn = sample(Finish::WornLime, &field);
	assert_eq!(worn.params.kind, UrbanSurfaceKind::Stucco.as_u32());
	assert!(worn.params.scalars[0].z > 0.);
	assert!(worn.district.is_none());
	let street = sample(Finish::StreetFlags, &field);
	let flags = sample(Finish::Flagstone, &None);
	assert_eq!(street.params.kind, UrbanSurfaceKind::Stone.as_u32());
	assert_eq!(street.params.scalars, flags.params.scalars);
	assert!(street.district.is_none());
	for kind in [Finish::Alloy, Finish::Stucco, Finish::Flagstone] {
		let standard = sample(kind, &field);
		assert!(standard.params.site.w > 0.);
		assert!(standard.district.is_some());
	}
}

#[test]
fn independent_district_pages_share_one_world_camera() {
	let mut scene = Scene::default();
	let mut world = World::new();
	let mut templates = Templates::default();
	let a = world.spawn_empty().id();
	let b = world.spawn_empty().id();
	for (entity, x) in [(a, 100.), (b, -200.)] {
		let q = Quarter::generate(QuarterKind::IronHall, 73);
		let site = Transform::from_xyz(x, 12., 25.).with_rotation(Quat::from_rotation_y(0.85));
		let mut page = Page::new(&q, &mut templates, site, |_| entity);
		let local = page.bounds.clone();
		page.to_world_bounds(site);
		for (old, new) in local.iter().zip(&page.bounds) {
			let center = Vec3::from_slice(&old[..3]);
			let half = Vec3::from_slice(&old[4..7]);
			let expected = Vec3::from_slice(&new[..3]);
			let extent = Vec3::from_slice(&new[4..7]);
			for sign in [Vec3::ONE, Vec3::new(-1., 1., 1.)] {
				let corner = site.transform_point(center + half * sign);
				assert!((corner - expected).abs().cmple(extent + Vec3::splat(0.001)).all());
			}
		}
		scene.pages.insert(entity, Arc::new(page));
	}
	scene.remove(a);
	assert_eq!(scene.pages.len(), 1);
	assert!(scene.pages.contains_key(&b));
}

#[test]
fn material_bounds_cover_rotated_blocks_and_later_rooms() {
	let mut world = World::new();
	let owner = world.spawn_empty().id();
	let mut bounds = HashMap::new();
	let site =
		Transform::from_xyz(-9720., 1138., 18680.).with_rotation(Quat::from_rotation_y(0.65));
	let points = [Vec3::new(-9721., 1140., 18684.), Vec3::new(-9750., 1164., 18680.)];
	for point in points {
		let next = local_envelope(Aabb::from_min_max(point - Vec3::ONE, point + Vec3::ONE), site);
		assert!(extend_owner(&mut bounds, owner, next));
	}
	let envelope = bounds[&owner];
	for point in points {
		for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
			for sign in [-1., 1.] {
				let local = site.compute_affine().inverse().transform_point3(point + axis * sign);
				assert!((local - Vec3::from(envelope.center))
					.abs()
					.cmple(envelope.half_extents.into())
					.all());
			}
		}
	}
}

#[test]
fn draw_ranges_cover_group_bounds_and_retained_shadow_casters() {
	let q = Quarter::generate(QuarterKind::Bourse, 42);
	let site =
		Transform::from_xyz(-9750., 1100., 18400.).with_rotation(Quat::from_rotation_y(0.73));
	let mut page = Page::new(&q, &mut Templates::default(), site, |_| Entity::PLACEHOLDER);
	page.to_world_bounds(site);
	let far = site.translation + Vec3::X * 2000.;
	let mut culled = 0;
	for part in &page.parts {
		let b = page.bounds[part[7] as usize];
		let center = Vec3::from_slice(&b[..3]);
		let extent = Vec3::from_slice(&b[4..7]);
		let batch = &page.batches[part[3] as usize];
		for draw in [batch, &page.batches[batch.coarse as usize]] {
			if b[3] == 0. {
				assert!(draw.in_range(far));
			} else {
				let radius = extent + Vec3::splat(1.25 * b[3]);
				assert!(draw.in_range(center - radius) && draw.in_range(center + radius));
				culled += usize::from(!draw.in_range(far));
			}
		}
	}
	assert!(culled > 0);
}
