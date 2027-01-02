//! The fixed relationships of the core: Black Weir across the channel,
//! the raised feeder and its basin, Orra on its head races, and the
//! exchange on the commercial waterfront.
use super::plan::*;
use super::*;

pub(super) fn span_for(c: &Cut, x: Crossing, seed: u32) -> Span {
	let (lane, shops, rise) = match x.kind {
		SpanKind::Stone => (2.6, 0., 1.6),
		SpanKind::Timber => (1.4, 0., 1.08),
		SpanKind::Inhabited => (3., 9., 1.26),
	};
	let fr = c.frame();
	// Stairs rise from just inside the quay edge, leaving the quay passable.
	let reach = c.half + 1.2;
	Span {
		a: point(fr.at(-reach, x.at), c.deck()),
		b: point(fr.at(reach, x.at), c.deck()),
		rise,
		lane,
		shops,
		water: -FREEBOARD,
		kind: x.kind,
		seed,
	}
}

pub(super) fn build<S: SiteGround>(
	plan: &mut Plan,
	land: &mut Land<S>,
	w: &mut Works,
) -> Option<()> {
	let f = plan.f;
	let y = plan.weir;
	let deck = y + WeirPlan::QUAY;
	let weir = WeirPlan::generate(plan.weir_seed);

	// Black Weir.
	w.develop(QuarterKind::BlackWeir, f, y, plan.weir_seed, "Black Weir");
	w.place("weir", point(f.o, deck));
	let streets = weir.streets();
	for &x in &streets {
		w.way("weir", vec![point(f.at(x, -RING_Z), deck), point(f.at(x, RING_Z), deck)]);
	}
	// The outer alley crosses the millrace on its last footbridge.
	let z = weir.crossings()[4];
	w.way("weir", vec![point(f.at(streets[0], z), deck), point(f.at(streets[1], z), deck)]);

	// Fill the abandoned natural channel along the built reach.
	let mut t = plan.reach[0] + 10.;
	while t < plan.reach[1] - 10. {
		let (a, b) = (plan.river.at(t), plan.river.at((t + 40.).min(plan.reach[1])));
		let near = plan
			.cuts
			.iter()
			.map(|c| (c.a.midpoint(c.b).distance(a.at), c.deck()))
			.min_by(|x, y| x.0.total_cmp(&y.0))
			.map_or(deck, |n| n.1);
		if a.at.distance(b.at) > 1. {
			let mut s = Strip::between(a.at, b.at, a.half.max(b.half) + 10.);
			s.half.x += 8.;
			let fill = (near - 0.5).max(a.level + 0.8);
			w.forms.extend(
				PadPlan::graded_polyline(
					&[a.at, b.at],
					&[fill, fill],
					s.half.y,
					PadParams { berm: 2., ease: 16., round: 0. },
				)
				.forms,
			);
			land.reclaimed.push((s, fill));
		}
		t += 40.;
	}

	terraces(plan, w);
	// Reserve all engineered water and quays first.
	for c in &plan.cuts {
		let s = c.strip();
		w.water.push((s, c.level));
		w.taken.push(s);
		w.mark(Role::Water, c.name, s, c.level);
		w.clear(grow(s, 4.));
		let fr = c.frame();
		// Cut the bed under the quays so the terrain mesh stays buried.
		let (e0, e1) = (c.caps[0].min(3.).max(c.overlap), c.caps[1].min(3.).max(c.overlap));
		w.pad(
			fr.strip(0., (c.len() + e1 - e0) * 0.5, vec2(c.half + 2., (c.len() + e0 + e1) * 0.5)),
			c.level - 3.2,
			PadParams { berm: 0., ease: 2., round: 0. },
		);
		for i in 0..2 {
			let q = c.quay[i].max(1.);
			let qs =
				fr.strip(side(i) * (c.half + q * 0.5), c.len() * 0.5, vec2(q * 0.5, c.len() * 0.5));
			w.taken.push(qs);
			if c.quay[i] > 0. {
				w.mark(Role::Connectivity, "Quay", qs, c.deck());
			}
		}
		for (i, z) in [(0, -c.caps[0] * 0.5), (1, c.len() + c.caps[1] * 0.5)] {
			if c.caps[i] > 1.5 {
				let cs = fr.strip(0., z, vec2(c.half + 5., c.caps[i] * 0.5));
				w.taken.push(cs);
				w.mark(Role::Connectivity, "Quay", cs, c.deck());
				let zz = z;
				let mut edges = vec![-c.half - 2.];
				let mut mouths = c.mouths[i].clone();
				mouths.sort_by(|a, b| a.0.total_cmp(&b.0));
				for (m0, m1) in mouths {
					edges.extend([m0 - 2., m1 + 2.]);
				}
				edges.push(c.half + 2.);
				for e in edges.chunks(2) {
					if e[1] > e[0] {
						w.way(
							"quay",
							vec![
								point(fr.at(e[0], zz), c.deck()),
								point(fr.at(e[1], zz), c.deck()),
							],
						);
					}
				}
			}
		}
	}

	// Aprons joining the weir streets to the ring roads.
	let head_deck = plan.head + FREEBOARD;
	let edge = plan.width + 5.;
	for e in [-1., 1.] {
		let x0 = edge;
		let x1 = RING_X + 6.;
		let mid = e * (x0 + x1) * 0.5;
		let hw = (x1 - x0) * 0.5;
		// South apron is flush with the weir streets.
		w.apron(f.strip(mid, 90., vec2(hw, 7.)), deck, "Weir apron");
		w.way(
			"street",
			vec![point(f.at(e * (edge - 2.2), 90.), deck), point(f.at(e * RING_X, 90.), deck)],
		);
		// North apron holds the forebay level; steps drop to each weir street.
		let sx = streets[bank_of(e)];
		let rise = head_deck - deck;
		let run = Span::approach(rise);
		let depth = (14. - run).max(7.);
		let north = -83. - run - depth * 0.5;
		w.apron(f.strip(mid, north, vec2(hw, depth * 0.5)), head_deck, "Weir apron");
		w.way(
			"street",
			vec![
				point(f.at(e * (edge - 2.2), north), head_deck),
				point(f.at(e * RING_X, north), head_deck),
			],
		);
		steps(w, point(f.at(sx, -83.), deck), point(f.at(sx, -83. - run), head_deck), 3.);
		// Fill beside the steps with a retaining strip.
		for (a, b) in [(x0, sx.abs() - 3.), (sx.abs() + 3., x1)] {
			if b - a > 0.5 {
				let s =
					f.strip(e * (a + b) * 0.5, -83. - run * 0.5, vec2((b - a) * 0.5, run * 0.5));
				w.apron(s, head_deck, "Weir apron");
			}
		}
		// Flank road between the aprons.
		let top = -83. - run;
		w.road(
			vec![
				point(f.at(e * RING_X, top), head_deck),
				point(f.at(e * RING_X, top + (rise * 10.).max(20.)), deck),
				point(f.at(e * RING_X, 83.), deck),
			],
			4.,
			"Flank road",
		);
		w.way(
			"street",
			vec![
				point(f.at(e * RING_X, north), head_deck),
				point(f.at(e * RING_X, top), head_deck),
			],
		);
		w.way(
			"street",
			vec![point(f.at(e * RING_X, 83.), deck), point(f.at(e * RING_X, 90.), deck)],
		);
	}
	// Pave the weir's own margins where the streets leave the slab.
	let mut links = vec![];
	for &x in &streets {
		links.push(Waterworks::Apron {
			at: point(f.at(x, 76.5), deck),
			yaw: f.yaw(),
			half: vec2(3., 6.6),
		});
		links.push(Waterworks::Apron {
			at: point(f.at(x, -78.5), deck),
			yaw: f.yaw(),
			half: vec2(3., 4.6),
		});
	}
	// Tail race from the millrace to the weir pool, and the head race.
	links.push(Waterworks::Race {
		path: vec![
			f.world3(y, WeirPlan::TAIL),
			f.world3(y, vec3(0., WeirPlan::TAIL.y, 80.)),
			point(f.at(0., 85.), plan.tail),
		],
		half: WeirPlan::RACE - 0.4,
		lip: 0.16,
	});
	w.works(Waterworks::Group(links));
	head_race(plan, w);

	feeder(plan, w, deck, head_deck);
	orra(plan, land, w, deck);
	bridges(plan, w);
	market(plan, land, w);
	Some(())
}

/// Level the ground around every pound just below its quay. Tiles on a
/// common grid leave no gaps at bends and junctions. A tile that touches
/// a bed drops to that bed, since overlapping terraces have no priority.
fn terraces(plan: &Plan, w: &mut Works) {
	const TILE: f32 = 8.;
	let f = plan.f;
	let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
	for c in &plan.cuts {
		for p in [c.a, c.b] {
			let l = f.local(p);
			lo = lo.min(l - c.half - 40.);
			hi = hi.max(l + c.half + 40.);
		}
	}
	let beds: Vec<(Strip, f32, f32, f32)> = plan
		.cuts
		.iter()
		.map(|c| {
			let reach = 10. + c.terrace[0].max(c.terrace[1]).clamp(6., 16.);
			(grow(c.strip(), 2.), c.level, c.deck(), reach)
		})
		.collect();
	let weir = f.strip(0., 0., Vec2::splat(84.));
	let n = ((hi - lo) / TILE).ceil();
	for j in 0..n.y as i32 {
		let mut run: Option<(i32, i32, f32)> = None;
		let z = lo.y + (j as f32 + 0.5) * TILE;
		let flush = |w: &mut Works, run: Option<(i32, i32, f32)>| {
			if let Some((a, b, y)) = run {
				let x0 = lo.x + a as f32 * TILE;
				let x1 = lo.x + (b + 1) as f32 * TILE;
				let s = f.strip((x0 + x1) * 0.5, z, vec2((x1 - x0) * 0.5, TILE * 0.5));
				w.terraces.push((s, y));
				w.pad(s, y, PadParams { berm: 0., ease: 12., round: 0. });
			}
		};
		for i in 0..n.x as i32 {
			let x = lo.x + (i as f32 + 0.5) * TILE;
			let tile = f.strip(x, z, Vec2::splat(TILE * 0.5));
			let mut y = None;
			if !weir.hits(tile) {
				let mut best = f32::MAX;
				for &(s, _, deck, reach) in &beds {
					let g = gap(s, tile.p);
					if g < reach && g < best {
						best = g;
						y = Some(deck - 0.8);
					}
				}
				for &(s, level, _, _) in &beds {
					if s.hits(tile) {
						y = Some(y.map_or(level - 1.2, |y: f32| y.min(level - 1.2)));
					}
				}
			}
			match (run, y) {
				(Some((a, _, r)), Some(y)) if (r - y).abs() < 0.01 => run = Some((a, i, r)),
				_ => {
					flush(w, run);
					run = y.map(|y| (i, i, y));
				}
			}
		}
		flush(w, run);
	}
}

/// Local Z of the road along the north apron.
pub(super) fn north_z(plan: &Plan) -> f32 {
	let run = Span::approach(plan.head - plan.tail);
	-83. - run - (14. - run).max(7.) * 0.5
}

/// A straight flight between two landings.
pub(super) fn steps(w: &mut Works, low: Vec3, high: Vec3, half: f32) {
	w.way("steps", vec![low, high]);
	w.works(Waterworks::Steps { low, high, half });
}

/// The forebay feeds a wheel house; its raised race enters the headworks
/// at the lip of the highest spillway.
fn head_race(plan: &Plan, w: &mut Works) {
	let f = plan.f;
	let lip = f.world3(plan.weir, WeirPlan::HEAD);
	let start = point(f.at(0., -80.), lip.y + 0.3);
	w.works(Waterworks::HeadRace { from: start, to: lip, ground: plan.weir, source: plan.head });
	w.mark(Role::Connectivity, "Head race", Strip::between(start.xz(), lip.xz(), 3.), lip.y);
}

fn feeder(plan: &Plan, w: &mut Works, deck: f32, head_deck: f32) {
	let f = plan.f;
	let x = plan.feeder_x;
	let [z0, z1] = plan.feeder_z;
	let s = plan.works;
	let top = (head_deck + 6.6).max(deck + 7.4);
	let len = z1 - z0;
	let level = |z: f32| top - 1.0 * (z - z0) / len;
	// The corridor steps down beside the weir's north corner.
	let joint = -60.;
	let north = f.strip(x, (z0 - 12. + joint) * 0.5, vec2(11., (joint - z0 + 12.) * 0.5));
	let south = f.strip(x, (joint + z1 + 3.) * 0.5, vec2(11., (z1 + 3. - joint) * 0.5));
	for (st, y) in [(north, head_deck), (south, deck)] {
		w.apron(st, y, "Feeder walk");
	}
	let tow = -s;
	let walk_x = x + tow * 9.;
	let run = Span::approach(head_deck - deck);
	steps(w, point(f.at(walk_x, joint + run), deck), point(f.at(walk_x, joint), head_deck), 1.8);

	let feeder = Feeder {
		path: vec![point(f.at(x, z0), level(z0)), point(f.at(x, z1), level(z1))],
		ground: vec![head_deck, deck],
		terrace: Some(joint - z0),
		side: tow,
		seed: plan.seed,
		outlet: plan.tail,
		inlet: plan.head,
		crossings: vec![north_z(plan) - z0, -z0, 90. - z0],
	};
	// Intake race from the forebay, under the quay, to the lifting wheel.
	let wheel_x = x + s * 4.8;
	let iz = z0 - 9.;
	let race = vec![
		point(f.at(s * (plan.width + 5.), iz), plan.head),
		point(f.at(wheel_x, iz), plan.head),
		point(f.at(wheel_x, z0 + 3.), plan.head),
	];
	let rs = Strip::between(race[0].xz(), race[1].xz(), 2.5);
	w.mark(Role::Water, "Feeder intake", rs, plan.head);
	w.taken.push(rs);
	w.pad(grow(rs, 1.), plan.head - 2., TIGHT);
	w.works(Waterworks::Race { path: race, half: 1.6, lip: FREEBOARD });
	// A slab carries the towpath over the intake.
	let over = s * (plan.width + 8.);
	w.works(Waterworks::Apron {
		at: point(f.at(over, iz), head_deck + 0.05),
		yaw: f.yaw(),
		half: vec2(3., 3.),
	});
	w.taken.push(f.strip(over, iz, vec2(3., 3.)));
	w.way(
		"street",
		vec![
			point(f.at(s * (plan.width + 2.8), iz - 6.), head_deck),
			point(f.at(over, iz - 6.), head_deck),
			point(f.at(over, iz + 6.), head_deck),
			point(f.at(s * (plan.width + 2.8), iz + 6.), head_deck),
		],
	);

	// Cross roads pass beneath the arches.
	for (z, lvl) in [(north_z(plan), head_deck), (0., deck), (90., deck)] {
		let inner = RING_X + if z == 0. { 4. } else { 6. };
		for (a, b) in [(inner, FEEDER_X - 11.), (FEEDER_X + 11., FEEDER_X + 40.)] {
			w.apron(Strip::between(f.at(s * a, z), f.at(s * b, z), 4.), lvl, "Cross road");
		}
		w.way(
			"street",
			vec![point(f.at(s * RING_X, z), lvl), point(f.at(s * (FEEDER_X + 40.), z), lvl)],
		);
		if z == 90. {
			w.place("under-feeder", point(f.at(x, z), lvl));
			w.place("over-feeder", point(f.at(x + tow * 3., z), level(z) + 0.3));
		}
	}
	let [(f0, _), (f1, _)] = feeder.stairs();
	let (n0, n1) = (f.local(f0.xz()).y + 1.5, f.local(f1.xz()).y - 1.5);
	w.way(
		"street",
		vec![point(f.at(walk_x, n0), head_deck), point(f.at(walk_x, joint), head_deck)],
	);
	w.way("street", vec![point(f.at(walk_x, joint + run), deck), point(f.at(walk_x, n1), deck)]);
	w.way("street", vec![f0 + point(f.axis * 1.5, 0.), point(f.at(walk_x, n0), head_deck)]);
	w.way("street", vec![f1 - point(f.axis * 1.5, 0.), point(f.at(walk_x, n1), deck)]);
	w.place("feeder-stair-north", f0);
	w.place("feeder-stair-south", f1);
	w.place("feeder-inlet", point(f.at(x, z0), top));
	w.place("feeder-outlet", point(f.at(x, z1), level(z1)));
	w.mark(Role::Connectivity, "Raised feeder", Strip::between(f.at(x, z0), f.at(x, z1), 4.), top);
	w.works(Waterworks::Feeder(feeder));
}

/// Seat a landmark on the first candidate that fits.
fn landmark<S: SiteGround>(
	w: &mut Works,
	land: &mut Land<S>,
	kind: QuarterKind,
	spots: &[Frame],
	y: f32,
	seed: u32,
	label: &str,
) -> Option<Frame> {
	for &fr in spots {
		let s = fr.strip(0., 0., kind.reservation());
		if !w.free(grow(s, -0.05)) {
			continue;
		}
		let Some((lo, hi, wet)) = land.survey(s) else { continue };
		if hi - y > 18. || y - lo > 18. || wet.is_some_and(|l| l > y - 0.5) {
			continue;
		}
		w.develop(kind, fr, y, seed, label);
		return Some(fr);
	}
	None
}

fn orra<S: SiteGround>(plan: &Plan, land: &mut Land<S>, w: &mut Works, deck: f32) {
	let f = plan.f;
	let c = plan.civic();
	let seed = mix(plan.seed, 0x100_0091);
	// Orra's front (local -Z) faces downstream onto the south cross road.
	let mut spots = vec![];
	for (dx, dz) in [(0., 0.), (20., 0.), (0., -30.), (40., -20.), (60., 0.)] {
		spots.push(f.child(c * (RING_X + 14. + 52. + dx), 84. - 51. - 12. + dz, vec2(0., -1.)));
	}
	let Some(fr) = landmark(w, land, QuarterKind::Raincourt, &spots, deck, seed, "Orra") else {
		return;
	};
	w.pad(grow(fr.strip(0., 0., QuarterKind::Raincourt.reservation()), 4.), deck - 0.05, TIGHT);
	w.place("orra", fr.world3(deck, vec3(0., 0., -30.)));
	// Forecourt between Orra and the cross road.
	let gate = fr.at(0., -47.);
	let road = f.at(f.local(gate).x, 90.);
	let court = fr.strip(
		0.,
		-47. - (gate.distance(road) + 5.) * 0.5 + 0.5,
		vec2(48., (gate.distance(road) + 5.) * 0.5),
	);
	w.apron(court, deck, "Orra forecourt");
	// Head races continue from Orra's four channels to a collector that
	// runs beside the cross road back to the weir pool.
	let races = OrraPlan::races(seed);
	let lvl = deck - 0.25;
	let mut group = vec![];
	let cz = -47. - 3.;
	for x in races {
		group.push(Waterworks::Race {
			path: vec![fr.world3(lvl, vec3(x, 0., -46.)), fr.world3(lvl, vec3(x, 0., cz))],
			half: 0.55,
			lip: 0.3,
		});
	}
	let toward = if fr.local(f.o).x > 0. { 1. } else { -1. };
	let a = fr.world3(lvl, vec3(-toward * 27., 0., cz));
	let b = fr.world3(lvl, vec3(toward * 50., 0., cz));
	let out = f.local(b.xz());
	// Run along the edge of the weir slab into the tail race.
	let rz = 80.;
	let mouth = point(f.at(c * (WeirPlan::RACE - 0.5), rz), plan.weir + WeirPlan::TAIL.y);
	group.push(Waterworks::Race { path: vec![a, b], half: 0.7, lip: 0.3 });
	group.push(Waterworks::Race {
		path: vec![
			b,
			point(f.at(out.x, rz), lvl),
			point(f.at(c * (WeirPlan::RACE + 4.), rz), lvl - 0.1),
			mouth,
		],
		half: 0.7,
		lip: 0.3,
	});
	w.taken.push(Strip::between(b.xz(), f.at(c * 84., rz), 1.5));
	// Slab crossings keep the collector passable.
	group.push(Waterworks::Apron {
		at: fr.world3(deck + 0.08, vec3(0., 0., cz)),
		yaw: fr.yaw(),
		half: vec2(4., 1.6),
	});
	let street = WeirPlan::generate(plan.weir_seed).streets()[bank_of(c)];
	for (x, hw) in [(c * RING_X, 4.2), (street, 3.2)] {
		group.push(Waterworks::Apron {
			at: point(f.at(x, rz), deck + 0.08),
			yaw: f.yaw(),
			half: vec2(hw, 1.6),
		});
	}
	w.mark(Role::Water, "Orra head race", Strip::between(a.xz(), mouth.xz(), 1.5), lvl);
	w.works(Waterworks::Group(group));
	w.way(
		"street",
		vec![fr.world3(deck, vec3(0., 0., -20.)), point(gate, deck), point(road, deck)],
	);
	// Cross road from the flank to Orra and beyond.
	let far = f.local(fr.o).x + c * 70.;
	let st = Strip::between(f.at(c * (RING_X + 6.), 90.), f.at(far, 90.), 5.);
	w.apron(st, deck, "Orra road");
	w.way("street", vec![point(f.at(c * RING_X, 90.), deck), point(f.at(far, 90.), deck)]);
}

fn bridges(plan: &mut Plan, w: &mut Works) {
	for ci in 0..plan.cuts.len() {
		let c = plan.cuts[ci].clone();
		let mut kept = vec![];
		for x in c.crossings.iter().copied() {
			let seed = w.next();
			let span = span_for(&c, x, seed);
			let fr = c.frame();
			let hw = span.half_width();
			// Both landings need ground behind the quay.
			let ok = (0..2).all(|i| {
				let p = c.bank(i, x.at, c.quay[i] + 4.).o;
				!w.water
					.iter()
					.any(|(s, _)| s.hits(Strip { p, dir: Vec2::X, half: Vec2::splat(2.) }))
			});
			if !ok || c.quay.contains(&0.) {
				continue;
			}
			let s = fr.strip(0., x.at, vec2(c.half + 5., hw));
			w.mark(
				Role::Connectivity,
				match x.kind {
					SpanKind::Inhabited => "Inhabited bridge",
					SpanKind::Stone => "Stone bridge",
					SpanKind::Timber => "Footbridge",
				},
				s,
				c.deck(),
			);
			if x.kind == SpanKind::Inhabited {
				let deck_half = (c.half + 1.2 - Span::approach(span.rise) - 0.8).floor();
				let b = CanalBlock::new(CanalForm::BridgeShops, 3).with_span(deck_half);
				for e in [-1., 1.] {
					// Shops face the through lane.
					let sf = fr.child(0., x.at + e * (span.lane + Span::KERB + 4.5), vec2(0., e));
					let sd = w.next();
					w.block(b, sf, c.deck() + span.rise, sd);
				}
				w.place("inhabited-bridge", point(fr.at(0., x.at), c.deck() + span.rise));
			}
			for i in 0..2 {
				let land_at = c.bank(i, x.at, c.quay[i] * 0.5).o;
				let end = if i == 0 { span.a } else { span.b };
				w.way("street", vec![end, point(land_at, c.deck())]);
			}
			w.works(Waterworks::Span(span));
			if x.kind == SpanKind::Inhabited {
				if let Some(last) = w.ways.last_mut() {
					last.kind = "high-bridge";
				}
			}
			kept.push(x);
		}
		plan.cuts[ci].crossings = kept;
	}
}

/// The exchange abuts the commercial waterfront beside a bridge landing.
fn market<S: SiteGround>(plan: &Plan, land: &mut Land<S>, w: &mut Works) {
	let seed = mix(plan.seed, 0x100_0092);
	let Some((ci, at)) = plan.market_at else { return };
	let c = &plan.cuts[ci];
	let i = bank_of(plan.civic());
	let other = if plan.market == QuarterKind::Bourse {
		QuarterKind::Exchange
	} else {
		QuarterKind::Bourse
	};
	for kind in [plan.market, other] {
		let half = kind.reservation();
		let gate = kind.street_entrance(false).map_or(half.y, |g| -g.y);
		for shift in [0., 8., -8., 16., -16., 30., -30.] {
			let t = at + shift;
			if c.crossings.iter().any(|x| (x.at - t).abs() < half.x + 8.) {
				continue;
			}
			let fr = c.bank(i, t, c.quay[i] + half.y);
			let label = if kind == QuarterKind::Bourse { "Bourse" } else { "Saffron Exchange" };
			let y = c.deck();
			if landmark(w, land, kind, &[fr], y, seed, label).is_none() {
				continue;
			}
			// Pave the threshold between quay and gate.
			let gap = half.y - gate + 1.;
			let mut group = vec![
				Waterworks::Apron {
					at: fr.world3(y - 0.02, vec3(0., 0., -half.y + gap * 0.5)),
					yaw: fr.yaw(),
					half: vec2(3.2, gap * 0.5 + 0.2),
				},
				Waterworks::Apron {
					at: fr.world3(y - 0.02, vec3(0., 0., half.y - gap * 0.5 + 3.)),
					yaw: fr.yaw(),
					half: vec2(3.2, gap * 0.5 + 3.),
				},
			];
			if kind == QuarterKind::Exchange {
				// Fill the open ground either side of the causeways.
				for e in [-1., 1.] {
					for k in [-1., 1.] {
						group.push(Waterworks::Apron {
							at: fr.world3(y - 0.05, vec3(k * 27.6, 0., e * 46.)),
							yaw: fr.yaw(),
							half: vec2(24.4, 6.),
						});
					}
					group.push(Waterworks::Apron {
						at: fr.world3(y - 0.05, vec3(e * 48.5, 0., 0.)),
						yaw: fr.yaw(),
						half: vec2(3.5, 40.),
					});
				}
			}
			w.works(Waterworks::Group(group));
			w.way(
				"street",
				vec![
					fr.world3(y, vec3(0., 0., -half.y - 2.)),
					fr.world3(y, vec3(0., 0., -gate + 4.)),
				],
			);
			w.way(
				"street",
				vec![
					fr.world3(y, vec3(0., 0., gate - 4.)),
					fr.world3(y, vec3(0., 0., half.y + 6.)),
				],
			);
			w.taken.push(fr.strip(0., half.y + 3., vec2(3.2, 3.)));
			w.place("market", fr.world3(y, vec3(0., 0., -half.y - 2.)));
			w.place("market-gate", fr.world3(y, vec3(0., 0., -gate + 4.)));
			w.place("market-back", fr.world3(y, vec3(0., 0., half.y + 6.)));
			return;
		}
	}
}
