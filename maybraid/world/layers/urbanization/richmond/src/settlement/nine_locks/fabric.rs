//! Waterfront and inland fabric. Full developments claim frontage first,
//! starting at the bridge landings; streets grow inland from the quays.
use super::core::span_for;
use super::plan::*;
use super::*;
use CanalForm::*;

pub(super) fn rank(i: f32) -> u8 {
	match i {
		i if i > 0.78 => 3,
		i if i > 0.55 => 2,
		i if i > 0.32 => 1,
		_ => 0,
	}
}

/// Whether a block can stand at `y` on this ground.
pub(super) fn fits<S: SiteGround>(
	w: &Works,
	land: &mut Land<S>,
	s: Strip,
	y: f32,
	cut: f32,
) -> bool {
	if !w.free(grow(s, -0.05)) {
		return false;
	}
	match land.survey(s) {
		Some((lo, hi, wet)) => {
			hi - y <= cut && y - lo <= cut.min(6.) && wet.is_none_or(|l| l < y - 0.8)
		}
		None => false,
	}
}

struct Quay {
	gaps: Vec<[Vec<(f32, f32)>; 2]>,
}

pub(super) fn build<S: SiteGround>(plan: &Plan, land: &mut Land<S>, w: &mut Works) {
	let mut q = Quay { gaps: vec![Default::default(); plan.cuts.len()] };
	island(plan, w);
	// Streets leave every bridge landing before frontage is claimed.
	let mut streets = vec![];
	for c in &plan.cuts {
		for x in &c.crossings {
			for i in 0..2 {
				if let Some(st) = landing(plan, land, w, c, i, *x) {
					streets.push(st);
				}
			}
		}
	}
	// Extra side streets between landings.
	for (ci, c) in plan.cuts.iter().enumerate() {
		for i in 0..2 {
			if !matches!(c.banks[i], Use::Trade | Use::Homes | Use::Work)
				|| plan.on_island(c.bank(i, c.len() * 0.5, 20.).o)
			{
				continue;
			}
			let h = SeededHash::new(mix(plan.seed, 500 + ci as u32 * 2 + i as u32));
			let mut t = 50. + h.unit(0) * 50.;
			let mut k = 1;
			while t < c.len() - 30. {
				let near = c.crossings.iter().any(|x| (x.at - t).abs() < 70.)
					|| c.inlets[i].iter().any(|&(a, b)| t > a - 30. && t < b + 30.);
				if !near {
					if let Some(st) = side_street(plan, land, w, c, i, t) {
						streets.push(st);
					}
				}
				t += 110. + h.unit(k) * 70.;
				k += 1;
			}
		}
	}
	// Ring road extensions.
	let north = super::core::north_z(plan);
	let rings: &[(f32, f32)] = if plan.dense() {
		&[
			(plan.works, north),
			(plan.works, 0.),
			(plan.works, 90.),
			(plan.civic(), 90.),
			(plan.civic(), north),
		]
	} else {
		&[(plan.works, 90.), (plan.civic(), 90.), (plan.civic(), north)]
	};
	for &(e, z) in rings {
		let start = if e == plan.works {
			FEEDER_X + 40.
		} else if z > 0. {
			w.ways
				.iter()
				.filter(|wy| wy.kind == "street")
				.flat_map(|wy| wy.path.iter())
				.map(|p| plan.f.local(p.xz()))
				.filter(|l| (l.y - 90.).abs() < 0.5 && l.x * e > 0.)
				.map(|l| l.x.abs())
				.fold(RING_X + 6., f32::max)
		} else {
			RING_X + 6.
		};
		let y = if z < 0. { plan.head + FREEBOARD } else { plan.tail + FREEBOARD };
		let fr = plan.f.child(e * start, z, vec2(e, 0.));
		if let Some(st) =
			grow_street(plan, land, w, fr, y, 3.5, if plan.dense() { 340. } else { 220. }, 0)
		{
			streets.push(st);
		}
	}
	if let Some(&(_, back)) = w.places.iter().find(|(n, _)| *n == "market-back") {
		if let Some(&(_, front)) = w.places.iter().find(|(n, _)| *n == "market") {
			let fr = Frame { o: back.xz(), axis: (back.xz() - front.xz()).normalize() };
			if let Some(st) = grow_street(plan, land, w, fr, back.y, 3., 220., 1) {
				streets.push(st);
			}
		}
	}

	// Waterfront, busiest banks first.
	for pass in [Use::Trade, Use::Work, Use::Homes, Use::Loose] {
		for ci in 0..plan.cuts.len() {
			for i in 0..2 {
				if plan.cuts[ci].banks[i] == pass {
					frontage(plan, land, w, &mut q, ci, i);
				}
			}
		}
	}
	emit_pounds(plan, w, &q);

	streets.append(&mut w.pending);
	if !plan.dense() {
		// A back street parallels the leading bank.
		streets.extend(parallel(plan, land, w));
	}
	if plan.dense() {
		streets.extend(flanks(plan, w));
	}
	// Inland fabric along the streets, nearest the centers first.
	streets
		.sort_by(|a, b| plan.intensity(b.path[0].xz()).total_cmp(&plan.intensity(a.path[0].xz())));
	let budget = if plan.dense() { 165 } else { 105 };
	for st in &streets {
		line_street(plan, land, w, st, false, budget);
	}
	for st in &streets {
		line_street(plan, land, w, st, true, budget + 15);
	}
	w.streets = streets;
}

fn emit_pounds(plan: &Plan, w: &mut Works, q: &Quay) {
	for (ci, c) in plan.cuts.iter().enumerate() {
		let mut p = Pound::new(
			point(c.a, c.level),
			point(c.b, c.level),
			c.half,
			FREEBOARD,
			c.quay,
			mix(plan.seed, 900 + ci as u32),
		);
		p.fall = c.fall;
		p.caps = c.caps;
		p.mouths = c.mouths.clone();
		p.inlets = c.inlets.clone();
		p.overlap = c.overlap;
		p.gaps = q.gaps[ci].clone();
		if ci == 0 {
			p.lift = plan.lift;
		}
		for x in &c.crossings {
			let hw = span_for(c, *x, 0).half_width() + 1.;
			for i in 0..2 {
				p.clear[i].push((x.at - hw, x.at + hw));
			}
		}
		w.works(Waterworks::Pound(p));
	}
	// Join neighbouring quays across joints and around basin corners.
	let caps: Vec<Vec3> = w
		.ways
		.iter()
		.filter(|wy| wy.kind == "quay")
		.flat_map(|wy| [wy.path[0], wy.path[wy.path.len() - 1]])
		.collect();
	for (i, &a) in caps.iter().enumerate() {
		for &b in &caps[i + 1..] {
			let d = a.xz().distance(b.xz());
			if d > 0.01 && d < 9. && (a.y - b.y).abs() < 0.1 {
				let m = a.midpoint(b).xz();
				if !w.water.iter().any(|(s, _)| {
					grow(*s, -0.5).hits(Strip { p: m, dir: Vec2::X, half: Vec2::splat(0.1) })
				}) {
					w.way("quay", vec![a, b]);
				}
			}
		}
	}
}

/// The island between the two cuts: a spine joining both basin quays,
/// cross lanes from every landing and two rows of deep blocks.
fn island(plan: &Plan, w: &mut Works) {
	let Some((isle, z1, z2)) = plan.island else { return };
	let f = plan.f;
	let y = plan.tail + FREEBOARD;
	let (a, b) = (z1 + 6., z2 - 6.);
	let spine = 3.5;
	w.apron(f.strip(0., (a + b) * 0.5, vec2(spine, (b - a) * 0.5)), y, "Island spine");
	w.way("street", vec![point(f.at(0., z1 + 3.), y), point(f.at(0., z2 - 3.), y)]);
	let edge = isle - ISLE_QUAY;
	for (ci, c) in plan.cuts.iter().enumerate() {
		if !matches!(c.name, "Freight cut" | "Mercers' cut") {
			continue;
		}
		let e = f.local(c.a).x.signum();
		let i = bank_of(-e);
		let h = SeededHash::new(mix(plan.seed, 700 + ci as u32));
		let mut cuts: Vec<(f32, f32)> = vec![];
		for x in &c.crossings {
			let z = a + x.at;
			let mut inner = edge;
			if x.kind == SpanKind::Inhabited {
				let g = CanalBlock::new(Bridgehead, 3);
				let fr = c.bank(i, x.at, c.quay[i] + g.half().y);
				let seed = w.next();
				let id = w.block(g, fr, y, seed);
				w.waterfront.push((id, ci, i));
				w.place("bridgehead", point(fr.o, y));
				cuts.push((z - g.half().x, z + g.half().x));
				inner -= 2. * g.half().y;
				// A second, shallower pair closes the gap to the spine.
				let rest = inner - spine;
				if rest >= 16. {
					for s in [-1., 1.] {
						let nb = CanalBlock::new(Frontage, 3).with_span(rest * 0.5);
						let fr = f.child(e * (spine + rest * 0.5), z + s * (3. + 7.), vec2(0., s));
						let seed = w.next();
						w.block(nb, fr, y, seed);
					}
				}
			} else {
				cuts.push((z - 3., z + 3.));
			}
			let lane = f.strip(e * (spine + inner) * 0.5, z, vec2((inner - spine) * 0.5, 3.));
			w.apron(lane, y, "Cross lane");
			w.way("street", vec![point(f.at(e * (edge + 2.), z), y), point(f.at(0., z), y)]);
		}
		cuts.sort_by(|p, q| p.0.total_cmp(&q.0));
		cuts.push((b, b));
		let mut z = a;
		let mut k = 0;
		for (c0, c1) in cuts {
			let mut room = c0 - z;
			while room >= 44. {
				k += 1;
				let roll = h.unit(k);
				let form = if roll < 0.75 || e == plan.civic() { Court } else { Warehouse };
				let nb = CanalBlock::new(form, 3);
				let half = nb.half();
				let fr = c.bank(i, z - a + half.x, c.quay[i] + half.y);
				let seed = w.next();
				let id = w.block(nb, fr, y, seed);
				w.waterfront.push((id, ci, i));
				let en = nb.entrance(seed);
				w.way(
					"street",
					vec![
						fr.world3(y, vec3(en.x, 0., en.y - 2.)),
						fr.world3(y, vec3(en.x, 0., en.y)),
					],
				);
				let gap = edge - spine - 2. * half.y;
				if gap < 16. {
					if let Some(r) = nb.routes(seed).first() {
						let back = fr.world3(y, r[r.len() - 1]);
						w.way("street", vec![back, point(f.at(0., f.local(back.xz()).y), y)]);
					}
				}
				if gap > 0.1 && gap < 16. {
					w.apron(
						fr.strip(0., half.y + gap * 0.5, vec2(half.x, gap * 0.5)),
						y,
						"Back lane",
					);
				} else if gap >= 16. {
					w.apron(fr.strip(0., half.y + 2., vec2(half.x, 2.)), y, "Back lane");
					let fb = CanalBlock::new(Frontage, 3).with_span(half.x);
					let ff = Frame { o: f.at(e * (spine + 7.), z + half.x), axis: f.right() * e };
					let seed = w.next();
					w.block(fb, ff, y, seed);
				}
				z += 2. * half.x;
				room -= 2. * half.x;
			}
			if room >= 16. {
				// Turn a frontage across the remaining strip.
				let fb = CanalBlock::new(Frontage, 3).with_span(room * 0.5);
				let half = fb.half();
				let fr = c.bank(i, z - a + half.x, c.quay[i] + half.y);
				let seed = w.next();
				let id = w.block(fb, fr, y, seed);
				w.waterfront.push((id, ci, i));
				let en = fb.entrance(seed);
				w.way(
					"street",
					vec![
						fr.world3(y, vec3(en.x, 0., en.y - 2.)),
						fr.world3(y, vec3(en.x, 0., en.y)),
					],
				);
				w.apron(fr.strip(0., half.y + 2., vec2(half.x, 2.)), y, "Back lane");
				let ff = Frame { o: f.at(e * (spine + 7.), z + half.x), axis: f.right() * e };
				let seed = w.next();
				w.block(fb, ff, y, seed);
				let left = edge - spine - 32.;
				w.apron(
					f.strip(e * (spine + 14. + left * 0.5), z + half.x, vec2(left * 0.5, half.x)),
					y,
					"Back lane",
				);
				z += 2. * half.x;
				room -= 2. * half.x;
			}
			if room > 0.3 {
				let fr = f.child(e * (spine + edge) * 0.5, z + room * 0.5, vec2(-e, 0.));
				let s = fr.strip(0., 0., vec2(room * 0.5, (edge - spine) * 0.5));
				w.taken.push(s);
				w.pending_fill.push((fr, y, s.half));
			}
			z = c1;
		}
	}
}

/// The fixed roads of the core also carry frontage.
fn flanks(plan: &Plan, w: &Works) -> Vec<Street> {
	let f = plan.f;
	let deck = plan.tail + FREEBOARD;
	let head = plan.head + FREEBOARD;
	let at = |x: f32, z: f32, y: f32| point(f.at(x, z), y);
	let x = plan.feeder_x;
	let north = super::core::north_z(plan);
	let mut out = vec![];
	for (a, b, y) in [
		(-FEEDER_UP, north - 4., head),
		(north + 4., -60., head),
		(-60., -4., deck),
		(4., 86., deck),
	] {
		out.push(Street { path: vec![at(x, a, y), at(x, b, y)], half: 11. });
	}
	let c = plan.civic();
	out.push(Street {
		path: vec![at(c * RING_X, -30., deck), at(c * RING_X, 76., deck)],
		half: 4.,
	});
	for wy in &w.ways {
		let (a, b) = (f.local(wy.path[0].xz()), f.local(wy.path[wy.path.len() - 1].xz()));
		if wy.kind == "street"
			&& (a.y - 90.).abs() < 0.1
			&& (b.y - 90.).abs() < 0.1
			&& (a.x - c * RING_X).abs() < 0.1
			&& b.x * c > 150.
		{
			out.push(Street {
				path: vec![at(c * (RING_X + 8.), 90., deck), wy.path[wy.path.len() - 1]],
				half: 5.,
			});
		}
	}
	out
}

/// A street following the leading bank behind the waterfront.
fn parallel<S: SiteGround>(plan: &Plan, land: &mut Land<S>, w: &mut Works) -> Vec<Street> {
	let mut out = vec![];
	let i = bank_of(plan.civic());
	for c in &plan.cuts {
		if !matches!(c.banks[i], Use::Homes | Use::Work) || c.caps[1] > 0. {
			continue;
		}
		let off = 62. + plan.h.unit(800) * 20.;
		let mut fr = c.bank(i, 4., off);
		fr.axis = c.frame().axis;
		let Some(g) = land.height(fr.o) else { continue };
		if let Some(st) = grow_street(plan, land, w, fr, g.max(c.deck()) + 0.4, 2.6, c.len(), 1) {
			out.push(st);
		}
	}
	out
}

#[derive(Clone, Debug)]
pub(super) struct Street {
	pub path: Vec<Vec3>,
	pub half: f32,
}

/// Bridge landing: a gatehouse pair on busy banks, then a street inland.
fn landing<S: SiteGround>(
	plan: &Plan,
	land: &mut Land<S>,
	w: &mut Works,
	c: &Cut,
	i: usize,
	x: Crossing,
) -> Option<Street> {
	let y = c.deck();
	let mut off = c.quay[i];
	let seed = w.next();
	let here = c.bank(i, x.at, off).o;
	if plan.on_island(c.bank(i, x.at, 20.).o) {
		return None;
	}
	let r = rank(plan.intensity(here));
	if x.kind != SpanKind::Timber
		&& matches!(c.banks[i], Use::Trade | Use::Homes | Use::Work)
		&& (x.kind == SpanKind::Inhabited || (r >= 2 && c.banks[i] != Use::Work))
	{
		let b = CanalBlock::new(Bridgehead, r.max(2));
		let fr = c.bank(i, x.at, off + b.half().y);
		if fits(w, land, fr.strip(0., 0., b.half()), y, 12.) {
			w.block(b, fr, y, seed);
			w.way("street", vec![point(c.bank(i, x.at, off * 0.5).o, y), point(here, y)]);
			if x.kind == SpanKind::Inhabited {
				w.place("bridgehead", point(fr.o, y));
			}
			off += 2. * b.half().y;
		}
	}
	let fr = c.bank(i, x.at, off);
	let reach = if x.kind == SpanKind::Inhabited {
		340.
	} else if x.kind == SpanKind::Stone {
		240.
	} else {
		110.
	};
	let reach = if plan.dense() { reach } else { reach * 0.6 };
	let half = if x.kind == SpanKind::Timber { 1.8 } else { 3. };
	let st = grow_street(plan, land, w, fr, y, half, reach, 0);
	if st.is_some() {
		w.way(
			"street",
			vec![point(c.bank(i, x.at, off.min(c.quay[i]) * 0.5).o, y), point(here, y)],
		);
	}
	st
}

fn side_street<S: SiteGround>(
	plan: &Plan,
	land: &mut Land<S>,
	w: &mut Works,
	c: &Cut,
	i: usize,
	t: f32,
) -> Option<Street> {
	let h = SeededHash::new(w.next());
	let skew = (h.unit(1) - 0.5) * if c.banks[i] == Use::Trade { 0. } else { 0.5 };
	let mut fr = c.bank(i, t, c.quay[i]);
	let y = c.deck();
	if !w.free(grow(Strip::between(fr.o, fr.at(0., 30.), 2.4), -0.1)) {
		return None;
	}
	w.way("street", vec![point(c.bank(i, t, c.quay[i] * 0.5).o, y), point(fr.o, y)]);
	if skew != 0. {
		// Leave the quay square before bending.
		let lead = fr.at(0., 16.);
		let s = Strip::between(fr.o, lead, 2.4);
		if !w.free(grow(s, -0.1)) {
			return None;
		}
		w.road(vec![point(fr.o, y), point(lead, y)], 2.4, "Lane");
		fr = Frame { o: lead, axis: Vec2::from_angle(skew).rotate(fr.axis) };
	}
	grow_street(plan, land, w, fr, y, 2.4, if plan.dense() { 200. } else { 120. }, 1)
}

/// Grow a bending street inland over the terrain, branching as it goes.
#[allow(clippy::too_many_arguments)]
fn grow_street<S: SiteGround>(
	plan: &Plan,
	land: &mut Land<S>,
	w: &mut Works,
	fr: Frame,
	y: f32,
	half: f32,
	reach: f32,
	depth: u8,
) -> Option<Street> {
	let h = SeededHash::new(w.next());
	let mut path = vec![point(fr.o, y)];
	let mut dir = fr.axis;
	let mut at = fr.o;
	let mut lvl = y;
	let mut gone = 0.;
	let mut k = 0;
	while gone < reach {
		let mut next = None;
		let wobble = (h.unit(k) - 0.5) * 0.7;
		let long = 50. + h.unit(k + 50) * 40.;
		'search: for seg in [long, 30., 16.] {
			for turn in [wobble, 0., 0.4, -0.4, 0.8, -0.8] {
				let turn = if k == 0 { 0. } else { turn };
				let d = Vec2::from_angle(turn).rotate(dir);
				let p = at + d * seg;
				let Some(g) = land.height(p) else { continue };
				// Hold the quay level near the water, then follow the ground.
				let floor = plan
					.cuts
					.iter()
					.filter(|c| {
						grow(c.strip(), 60.).hits(Strip { p, dir: Vec2::X, half: Vec2::ONE })
					})
					.map(|c| c.deck())
					.fold(f32::MIN, f32::max);
				let target = if gone < 30. && depth == 0 { lvl } else { (g + 0.6).max(floor) };
				let ny = lvl + (target - lvl).clamp(-seg * 0.06, seg * 0.1);
				let s = Strip::between(at + d * (half + 0.5), p, half);
				if !w.free(s) {
					// Join an existing street if that is what blocks the way.
					if let Some(j) = w.junction(p, at, ny) {
						next = Some((j, true));
						break 'search;
					}
					if k == 0 {
						break;
					}
					continue;
				}
				let m = at.midpoint(p);
				let gm = land.height(m).unwrap_or(g);
				if g - ny > 7.
					|| ny - g > 5. || ((ny + lvl) * 0.5 - gm).abs() > 7.
					|| land.wet(p).is_some()
					|| land.wet(m).is_some()
				{
					if k == 0 {
						break;
					}
					continue;
				}
				next = Some((point(p, ny), false));
				break 'search;
			}
		}
		let Some((n, j)) = next else { break };
		dir = (n.xz() - at).normalize_or(dir);
		gone += n.xz().distance(at);
		at = n.xz();
		lvl = n.y;
		path.push(n);
		k += 1;
		if j {
			break;
		}
		if gone > 60. && !plan.inside(at) {
			break;
		}
	}
	if path.len() < 2 {
		return None;
	}
	// Sample long legs so the grading follows them.
	w.road(path.clone(), half, if half < 2.6 { "Lane" } else { "Street" });
	let st = Street { path, half };
	if depth < 2 {
		let n = st.path.len();
		for m in 1..n.saturating_sub(1) {
			if h.unit(100 + m as u32) > if depth == 0 { 0.5 } else { 0.2 } {
				continue;
			}
			let a = st.path[m];
			let d = (st.path[m + 1].xz() - st.path[m - 1].xz()).normalize_or(Vec2::X);
			let e = if h.unit(200 + m as u32) < 0.5 { 1. } else { -1. };
			let ang = e * (1.2 + h.unit(300 + m as u32) * 0.7);
			let out = Vec2::from_angle(ang).rotate(d);
			let o = a.xz() + out * (half + 0.6);
			if plan.intensity(o) < 0.25 {
				continue;
			}
			if let Some(b) =
				grow_street(plan, land, w, Frame { o, axis: out }, a.y, 2.2, 150., depth + 1)
			{
				w.road(vec![a, b.path[0]], 2.2, "Lane");
				w.pending.push(b);
			}
		}
	}
	Some(st)
}

impl Works {
	/// A point on another street near `p` that a new street can join.
	fn junction(&self, p: Vec2, from: Vec2, y: f32) -> Option<Vec3> {
		let mut best: Option<(f32, Vec3)> = None;
		for wy in &self.ways {
			if wy.kind != "street" {
				continue;
			}
			for &q in &wy.path {
				let d = q.xz().distance(p);
				let l = q.xz().distance(from);
				if d < 22.
					&& l > 8. && (q.y - y).abs() < l * 0.12
					&& best.is_none_or(|(b, _)| d < b)
				{
					let d2 = (q.xz() - from) / l;
					let s = Strip::between(from + d2 * 1.5, q.xz() - d2 * 1.5, 1.);
					if l > 10.
						&& !self.solid.iter().any(|t| t.hits(s))
						&& !self.water.iter().any(|(t, _)| grow(*t, 5.).hits(s))
					{
						best = Some((d, q));
					}
				}
			}
		}
		best.map(|b| b.1)
	}
}

fn choose(u: Use, r: u8, h: SeededHash, k: u32, room: f32, dense: bool, nth: u32) -> CanalBlock {
	let t = h.unit(k);
	let form = match u {
		Use::Trade => {
			if nth == 0 || t < 0.35 {
				Court
			} else if t < 0.5 {
				Mews
			} else if t < 0.56 {
				Warehouse
			} else {
				Frontage
			}
		}
		Use::Work => match (nth + (h.unit(1) * 4.) as u32) % 4 {
			0 => DyeWorks,
			2 if t < 0.5 => DyeWorks,
			3 if t < 0.3 => Frontage,
			_ => Warehouse,
		},
		Use::Homes => {
			if t < 0.15 && r >= 2 {
				Court
			} else if t < 0.35 && r >= 1 {
				Mews
			} else if (t < 0.7 && nth % 3 != 1) || (dense && r >= 2 && nth % 3 != 1) {
				Frontage
			} else {
				Homes
			}
		}
		_ => {
			if nth % 3 == (h.unit(1) * 2.) as u32 {
				DyeWorks
			} else {
				Homes
			}
		}
	};
	let mut b = CanalBlock::new(form, r);
	let need = |b: CanalBlock| 2. * b.half().x + if b.form == DyeWorks { 12. } else { 0. };
	if need(b) > room && form == DyeWorks && u == Use::Work {
		b = CanalBlock::new(Warehouse, r);
	}
	if need(b) > room {
		b = CanalBlock::new(Frontage, r);
	}
	if b.form == Frontage {
		let want = 12. + (h.unit(k + 7) * 12.).floor();
		// Absorb a short remainder into this frontage.
		let half = if room - 2. * want < 16. { (room * 0.5).min(30.) } else { want };
		let half = if room - 2. * half < 16. && room > 60. { room * 0.25 } else { half };
		b = b.with_span(half);
	}
	b
}

/// Free intervals along one bank of a cut.
fn openings(c: &Cut, i: usize) -> Vec<(f32, f32)> {
	let mut holes: Vec<(f32, f32)> = c.inlets[i].iter().map(|&(a, b)| (a - 5.5, b + 5.5)).collect();
	holes.sort_by(|a, b| a.0.total_cmp(&b.0));
	let end = c.len() - Pound::descent(c.fall) - 1.;
	let mut out = vec![];
	let mut t = 1.;
	for (a, b) in holes {
		if a > t {
			out.push((t, a.min(end)));
		}
		t = t.max(b);
	}
	if end > t {
		out.push((t, end));
	}
	out
}

fn frontage<S: SiteGround>(
	plan: &Plan,
	land: &mut Land<S>,
	w: &mut Works,
	q: &mut Quay,
	ci: usize,
	i: usize,
) {
	let c = &plan.cuts[ci];
	let u = c.banks[i];
	let y = c.deck();
	let h = SeededHash::new(mix(plan.seed, 2000 + ci as u32 * 2 + i as u32));
	if plan.on_island(c.bank(i, c.len() * 0.5, 20.).o) {
		return;
	}
	let tight = u == Use::Trade || (plan.dense() && u != Use::Loose);
	let mut k = 0;
	let mut nth = 0;
	for (t0, t1) in openings(c, i) {
		let mut t = t0;
		let mut gap_start = t0;
		while t < t1 - 8. {
			k += 1;
			let probe = c.bank(i, t + 8., c.quay[i] + 7.);
			if !w.free(probe.strip(0., 0., vec2(7.9, 6.9))) {
				fill(w, c, i, gap_start, t, tight);
				t += 1.;
				gap_start = t;
				continue;
			}
			// Measure the clear run ahead.
			let mut room = 16.;
			while room < 80.
				&& t + room + 2. <= t1
				&& w.free(c.bank(i, t + room + 1., c.quay[i] + 7.).strip(0., 0., vec2(0.95, 6.9)))
			{
				room += 2.;
			}
			if t + room > t1 {
				break;
			}
			let r = rank(plan.intensity(probe.o) + if u == Use::Trade { 0.3 } else { 0. });
			let mut b = choose(u, r, h, k * 13, room, plan.dense(), nth);
			// Each working bank and the outer reaches keep at least one mill.
			let mills = w
				.places
				.iter()
				.filter(|(n, p)| *n == "mill" && p.xz().distance(probe.o) < 260.)
				.count();
			if mills == 0 && room >= 52. && (u == Use::Work || u == Use::Loose) {
				b = CanalBlock::new(DyeWorks, r);
			} else if mills >= 2 && b.form == DyeWorks && u == Use::Work {
				b = CanalBlock::new(Warehouse, r);
			}
			if u == Use::Loose && (b.form == Frontage || (nth > 0 && h.unit(k * 13 + 5) < 0.4)) {
				t += 20. + h.unit(k) * 30.;
				gap_start = t;
				continue;
			}
			let seed = w.next();
			let mut placed = None;
			for attempt in 0..3 {
				if attempt > 0 {
					if u == Use::Loose || b.form == Frontage {
						break;
					}
					b = if b.form == DyeWorks && attempt == 1 && room >= 28. {
						CanalBlock::new(Warehouse, r)
					} else {
						CanalBlock::new(Frontage, r).with_span((room * 0.5).min(16.))
					};
				}
				let half = b.half();
				// Dye works stand on the water itself.
				let off = if b.form == DyeWorks { 0. } else { c.quay[i] };
				let mid = t + half.x + if b.form == DyeWorks { 5.5 } else { 0. };
				let fr = c.bank(i, mid, off + half.y);
				let s = fr.strip(0., 0., half);
				let ok = if b.form == DyeWorks {
					let behind = fr.strip(
						0.,
						c.quay[i] * 0.5 + 0.1,
						vec2(half.x + 5., half.y - c.quay[i] * 0.5 - 0.1),
					);
					let clear = !c.crossings.iter().any(|x| (x.at - mid).abs() < half.x + 8.);
					clear && mid + half.x < t1 - 6. && fits(w, land, behind, y, 10.)
				} else {
					fits(w, land, s, y, 10.)
				};
				if ok {
					placed = Some((fr, mid));
					break;
				}
			}
			let Some((fr, mid)) = placed else {
				t += 6.;
				continue;
			};
			fill(w, c, i, gap_start, t, tight);
			let half = b.half();
			let id = w.block(b, fr, y, seed);
			w.waterfront.push((id, ci, i));
			nth += 1;
			if b.form == DyeWorks {
				q.gaps[ci][i].push((mid - half.x, mid + half.x));
				// The towpath detours behind the mill through its yard.
				let walk = CanalBlock::MILL_WALK;
				let qz = -half.y + c.quay[i] * 0.5 + 0.3;
				for e in [-1., 1.] {
					let link = fr.strip(
						e * (half.x + 2.5),
						(-half.y + c.quay[i] + walk + 2.5) * 0.5,
						vec2(2.5, (walk + 2.5 + half.y - c.quay[i]) * 0.5),
					);
					w.apron(link, y, "Mill path");
					w.way(
						"street",
						vec![
							fr.world3(y, vec3(e * (half.x + 2.5), 0., qz)),
							fr.world3(y, vec3(e * (half.x + 2.5), 0., walk)),
							fr.world3(y, vec3(e * half.x, 0., walk)),
						],
					);
				}
				w.place("mill", fr.world3(y, vec3(0., 0., walk)));
			} else {
				let e = b.entrance(seed);
				w.way(
					"street",
					vec![
						fr.world3(y, vec3(e.x, 0., e.y - c.quay[i] * 0.5)),
						fr.world3(y, vec3(e.x, 0., e.y)),
					],
				);
			}
			if matches!(b.form, Frontage | Court | Mews | Warehouse) && c.terrace[i] > 0. {
				back_lane(plan, land, w, c, i, mid, half, b, h, k);
			}
			t = mid + half.x + if b.form == DyeWorks { 5. } else { 0. };
			if !tight {
				t += if u == Use::Loose {
					14. + h.unit(k + 3) * 30.
				} else {
					(h.unit(k + 3) * 10. - 3.).max(0.)
				};
			}
			gap_start = t;
		}
		fill(w, c, i, gap_start, t1, tight);
	}
}

/// Pave short residual gaps in a continuous frontage.
fn fill(w: &mut Works, c: &Cut, i: usize, a: f32, b: f32, tight: bool) {
	let len = b - a;
	if !tight || !(0.8..40.).contains(&len) {
		return;
	}
	let fr = c.bank(i, (a + b) * 0.5, c.quay[i] + 7.);
	let s = fr.strip(0., 0., vec2(len * 0.5, 7.));
	if w.free(grow(s, -0.05)) {
		w.pending_fill.push((fr, c.deck(), s.half));
		w.taken.push(s);
	}
}

/// Lane behind a waterfront block and, where there is room, a second row.
#[allow(clippy::too_many_arguments)]
fn back_lane<S: SiteGround>(
	plan: &Plan,
	land: &mut Land<S>,
	w: &mut Works,
	c: &Cut,
	i: usize,
	mid: f32,
	half: Vec2,
	b: CanalBlock,
	h: SeededHash,
	k: u32,
) {
	let y = c.deck();
	let back = c.quay[i] + 2. * half.y;
	let lane = c.bank(i, mid, back + 2.);
	let s = lane.strip(0., 0., vec2(half.x, 2.));
	if !fits(w, land, s, y, 10.) {
		return;
	}
	w.apron(s, y, "Back lane");
	w.way(
		"street",
		vec![lane.world3(y, vec3(-half.x, 0., 0.)), lane.world3(y, vec3(half.x, 0., 0.))],
	);
	if b.form != Frontage || c.terrace[i] < 50. || (!plan.dense() && h.unit(k + 800) < 0.5) {
		return;
	}
	let r = rank(plan.intensity(lane.o));
	let form = if half.x >= 22. && h.unit(k + 900) < 0.5 { Court } else { Frontage };
	let nb = CanalBlock::new(form, r).with_span(half.x);
	let nh = nb.half();
	let fr = c.bank(i, mid, back + 4. + nh.y);
	if fits(w, land, fr.strip(0., 0., nh), y, 10.) {
		let seed = w.next();
		w.block(nb, fr, y, seed);
		let e = nb.entrance(seed);
		w.way(
			"street",
			vec![fr.world3(y, vec3(e.x, 0., e.y - 2.)), fr.world3(y, vec3(e.x, 0., e.y))],
		);
	}
}

fn line_street<S: SiteGround>(
	plan: &Plan,
	land: &mut Land<S>,
	w: &mut Works,
	st: &Street,
	infill: bool,
	budget: usize,
) {
	for pair in st.path.windows(2) {
		let (a, b) = (pair[0], pair[1]);
		let len = a.xz().distance(b.xz());
		if len < 18. {
			continue;
		}
		let dir = (b.xz() - a.xz()) / len;
		let grade = (b.y - a.y) / len;
		for e in [-1., 1.] {
			let inward = dir.perp() * e;
			let mut t = 2.;
			while t < len - 14. && w.sites.len() < budget {
				let seed = w.next();
				let h = SeededHash::new(seed);
				let here = a.xz() + dir * (t + 10.);
				let inten = plan.intensity(here);
				if inten < 0.22 || !plan.inside(here) || (infill && inten < 0.55) {
					break;
				}
				let r = rank(inten);
				let roll = h.unit(1);
				let works = plan.dense() && plan.f.local(here).x * plan.works > 0.;
				let kind = if infill {
					QuarterKind::Housing(Housing::Canal(
						CanalBlock::new(Frontage, r).with_span(8. + (h.unit(2) * 6.).floor()),
					))
				} else {
					let form = match r {
						2 | 3 if works && roll < 0.3 => Warehouse,
						3 if roll < 0.55 => Mews,
						3 | 2 if roll < 0.7 => Court,
						2 if roll < 0.88 => Mews,
						1 if works && roll < 0.2 => Warehouse,
						1 if roll < 0.3 => Mews,
						1 if roll < 0.55 => Frontage,
						_ => Homes,
					};
					if r <= 1 && h.unit(3) < 0.2 {
						QuarterKind::Housing(if h.unit(4) < 0.5 {
							Housing::RentalCourt
						} else {
							Housing::Alley(0)
						})
					} else {
						QuarterKind::Housing(Housing::Canal(
							CanalBlock::new(form, r).with_span(12. + (h.unit(2) * 10.).floor()),
						))
					}
				};
				if !infill && h.unit(5) > inten * 1.8 - 0.2 {
					t += 24.;
					continue;
				}
				let half = kind.reservation();
				let legacy = !matches!(kind, QuarterKind::Housing(Housing::Canal(_)));
				let setback = if legacy {
					2.75
				} else if r >= 2 {
					0.3
				} else {
					1.5 + h.unit(6) * 3.
				};
				let mid = t + half.x;
				if mid > len + half.x * 0.3 {
					break;
				}
				let door = a.lerp(b, (mid / len).min(1.));
				let fr =
					Frame { o: door.xz() + inward * (st.half + setback + half.y), axis: inward };
				let s = fr.strip(0., 0., half);
				let margin = if r >= 2 && !legacy { 0. } else { 1.5 };
				// Meet the street at the height of the actual entrance.
				let (en, on) = match kind {
					QuarterKind::Housing(Housing::Canal(cb)) => {
						let en = cb.entrance(seed);
						let along = (mid + en.x * fr.right().dot(dir)).clamp(0., len);
						(en, a.lerp(b, along / len))
					}
					_ => (vec2(0., -half.y), door),
				};
				let y = on.y;
				let low = w.water.iter().any(|(c, l)| y < l + 0.8 && grow(*c, 32.).hits(s));
				if low
					|| (grade.abs() > 0.07 && r >= 2 && half.x > 14.)
					|| !w.free(grow(s, margin))
					|| !fits(w, land, s, y, 6.)
				{
					t += 8.;
					continue;
				}
				let mouth = fr.world3(y, vec3(en.x, 0., en.y));
				match kind {
					QuarterKind::Housing(Housing::Canal(cb)) => {
						w.block(cb, fr, y, seed);
						if setback > 0.5 {
							let edge = on + point(inward * (st.half - 0.2), 0.);
							w.road(vec![edge, mouth], 1.6, "Path");
						}
						w.way("street", vec![on, mouth]);
					}
					_ => {
						w.develop(kind, fr, y, seed, "Housing court");
						w.way("street", vec![door, fr.world3(y, vec3(0., 0., half.y))]);
					}
				}
				t = mid + half.x + if r >= 2 { 0. } else { 4. + h.unit(8) * 20. * (1. - inten) };
			}
		}
	}
}
