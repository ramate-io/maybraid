//! The two families of plan. Both reserve the launch corridor, the
//! freight spine and the supply arcade before any frontage is fitted.
use super::*;
use WorksBlock::*;

const RAMP: f32 = 42.;
const EDGE: f32 = WorksLink::CUT_HALF + WorksLink::BANK;
/// Quay roads run just outside the foot of the bridge stairs.
const QUAY: f32 = 22.;
const FRONT: f32 = 26.;

struct Core {
	f: Frame,
	level: f32,
	/// Extent of the cutting along u.
	c0: f32,
	c1: f32,
	bridges: Vec<f32>,
	/// Far end of the core terrace.
	end: f32,
	deep: f32,
	wide: f32,
}

impl Core {
	fn p(&self, u: f32, v: f32) -> Vec2 {
		self.f.p(u, v)
	}
	fn w(&self, u: f32, v: f32) -> Vec3 {
		at(self.f.p(u, v), self.level)
	}
	fn road(&self, c: &mut City, a: (f32, f32), b: (f32, f32), class: Class, zone: Zone) -> usize {
		c.flat_road(self.p(a.0, a.1), self.p(b.0, b.1), self.level, class, zone)
	}
	fn path(&self, c: &mut City, pts: &[(f32, f32)], class: Class, zone: Zone) {
		for [a, b] in pts.array_windows() {
			self.road(c, *a, *b, class, zone);
		}
	}
	/// Development fronting the line v = `v`, extending toward `side`.
	fn on(
		&self,
		c: &mut City,
		kind: QuarterKind,
		u: f32,
		v: f32,
		side: f32,
		zone: Zone,
	) -> Option<usize> {
		c.front(kind, self.p(u, v), self.f.v * side, self.level, zone)
	}
	fn terrace(&self, c: &mut City, u0: f32, u1: f32, v0: f32, v1: f32) {
		let r = self.f.rect(u0, u1, v0, v1);
		c.terraces.push(Platform {
			strip_c: r.p,
			yaw: yaw_of(self.f.v),
			half: r.half,
			level: self.level,
		});
	}
	fn apron(&self, c: &mut City, name: &'static str, u0: f32, u1: f32, v0: f32, v1: f32) {
		let r = self.f.rect(u0, u1, v0, v1);
		c.taken.push(r);
		let span = WorksSpan::Apron {
			at: at(r.p, self.level - 0.03),
			half: r.half,
			yaw: yaw_of(self.f.v),
		};
		c.work(
			name,
			vec![self.p(u0, (v0 + v1) * 0.5), self.p(u1, (v0 + v1) * 0.5)],
			r.half.y,
			vec![span],
		);
	}
	/// Pack developments edge to edge along a frontage.
	fn row(
		&self,
		c: &mut City,
		u: f32,
		limit: f32,
		v: f32,
		side: f32,
		kinds: &[(QuarterKind, Zone)],
	) -> Vec<usize> {
		let mut out = Vec::new();
		// Each kind takes the first free frontage from the start of the row.
		for &(kind, zone) in kinds {
			let w = kind.reservation().x;
			let mut x = u + w;
			while x + w <= limit {
				if let Some(i) = self.on(c, kind, x, v, side, zone) {
					out.push(i);
					break;
				}
				x += 2.;
			}
		}
		out
	}
}

pub(super) fn build(c: &mut City, attempt: u32) -> Option<()> {
	let h = SeededHash::new((c.seed ^ 0x51ab).wrapping_add(attempt * 7919));
	match c.pattern {
		Pattern::Spine => spine(c, h)?,
		Pattern::Constellation => constellation(c, h)?,
	}
	piers(c);
	Some(())
}

/// Pick one of the sitings whose core needs modest earthwork and whose
/// launch corridor does not run into high ground.
fn choose(
	c: &City,
	h: SeededHash,
	options: &[(Vec2, f32, f32)],
	ext: [f32; 4],
) -> Option<(Frame, f32)> {
	let mut found = Vec::new();
	for &(o, angle, hand) in options {
		let u = Vec2::from_angle(angle);
		let f = Frame { o: center() + o, u, v: u.perp() * hand };
		let r = f.rect(ext[0], ext[1], ext[2], ext[3]);
		let corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
			.map(|(a, b)| r.p + r.dir * r.half.x * a + r.dir.perp() * r.half.y * b);
		if corners.iter().any(|p| (*p - center()).abs().max_element() > 900.) {
			continue;
		}
		let Some((lo, mid, hi)) = c.site.relief(r) else { continue };
		let out = c.site.height(f.p(-450., 0.));
		found.push(((hi - lo) + (out - mid - 10.).max(0.), f, mid + (hi - mid) * 0.6));
	}
	let least = found.iter().map(|x| x.0).fold(f32::INFINITY, f32::min);
	found.retain(|x| x.0 <= least + 14.);
	let pick = ((h.unit(99) * found.len() as f32) as usize).min(found.len().checked_sub(1)?);
	Some((found[pick].1, found[pick].2))
}

/// Vault, launch corridor, forecourt and cutting.
fn anchor(c: &mut City, core: &Core) -> Option<Vec<Vec3>> {
	let f = core.f;
	let l = core.level;
	// The corridor runs from the rear of the vault to the reservation edge.
	let mut reach = 120.;
	while [-55., 55.]
		.iter()
		.all(|&v| (f.p(-reach - 20., v) - center()).abs().max_element() < 975.)
	{
		reach += 20.;
	}
	c.launch = f.rect(-reach, -96., -55., 55.);
	let vault = c.place(works(Vault), f.o, f.u, l, Zone::Industry)?;
	let plot = c.plots[vault].clone();
	let mut beacons = Vec::new();
	let mut s = 130.;
	while s < reach - 10. {
		let p = f.p(-s, 0.);
		beacons.push(at(p, c.site.height(p)));
		s += 60.;
	}
	if beacons.len() > 1 {
		let line = vec![f.p(-96., 0.), f.p(-reach, 0.)];
		c.work(
			"Launch corridor",
			line,
			55.,
			vec![WorksSpan::Beacon { path: beacons.into(), half: 50. }],
		);
	}

	// Terraces wrap the cutting so that no two levels overlap.
	core.terrace(c, -100., core.c0, -core.deep, core.wide);
	core.terrace(c, core.c0, core.c1, -core.deep, -EDGE + 2.);
	core.terrace(c, core.c0, core.c1, EDGE - 2., core.wide);
	core.terrace(c, core.c1, core.end, -core.deep, core.wide);

	let mid = (core.c0 + core.c1) * 0.5;
	let gaps: Vec<f32> = core.bridges.iter().map(|b| b - mid).collect();
	c.taken.push(f.rect(core.c0, core.c1, -EDGE, EDGE));
	c.work(
		"Freight cut",
		vec![f.p(core.c0, 0.), f.p(core.c1, 0.)],
		EDGE,
		vec![WorksSpan::Cut {
			at: core.w(mid, 0.),
			yaw: yaw_of(f.u),
			length: core.c1 - core.c0,
			ramp: [RAMP, RAMP],
			gaps: gaps.into(),
		}],
	);
	let reach_b = WorksLink::bridge_reach(WorksLink::BRIDGE_LIFT);
	for &b in &core.bridges {
		c.taken.push(f.rect(b - 3.5, b + 3.5, -reach_b - 1., reach_b + 1.));
		c.work(
			"Footbridge",
			vec![f.p(b, -reach_b), f.p(b, reach_b)],
			3.,
			vec![WorksSpan::Bridge {
				at: core.w(b, 0.),
				yaw: yaw_of(f.v),
				lift: WorksLink::BRIDGE_LIFT,
			}],
		);
		c.crossings.push(core.w(b, 0.));
	}

	// Forecourt and the incline up to the freight gate.
	let gate = plot.world(WorksBlock::VAULT_GATE);
	let g = f.local(gate.xz());
	let foot = core.w(g.x + 30., g.y);
	c.work(
		"Vault incline",
		vec![gate.xz(), foot.xz()],
		4.5,
		vec![WorksSpan::Incline { from: foot, to: gate - at(f.u * 0.5, 0.), half: 4.5 }],
	);
	core.apron(c, "Vault forecourt", 60., core.c0, -45., 45.);
	let track = [foot, core.w(core.c0 - 30., g.y), core.w(core.c0 - 8., 0.), core.w(core.c0, 0.)];
	c.work(
		"Freight approach",
		track.iter().map(|p| p.xz()).collect(),
		4.,
		vec![WorksSpan::Street {
			path: track.to_vec().into(),
			half: 4.,
			rails: true,
			kerbs: false,
		}],
	);
	let mut walk = vec![core.w(core.c1 + 12., 0.)];
	let lane = -2. * f.local(f.o + turn(yaw_of(f.u), Vec2::X)).y.signum();
	let low = |u: f32| core.w(u, lane) - Vec3::Y * WorksLink::CUT_DEPTH;
	walk.extend([core.w(core.c1 + 4., lane), core.w(core.c1, lane), low(core.c1 - RAMP)]);
	for &b in core.bridges.iter().rev() {
		walk.push(low(b));
	}
	walk.extend([low(core.c0 + RAMP), core.w(core.c0, lane)]);
	walk.extend(track.iter().rev().skip(1));
	walk.extend(plot.route());
	Some(walk)
}

fn over_bridge(core: &Core, b: f32, from: f32) -> Vec<Vec3> {
	let r = WorksLink::bridge_reach(WorksLink::BRIDGE_LIFT) + 1.;
	let d = WorksLink::CUT_HALF + 4.;
	let up = Vec3::Y * WorksLink::BRIDGE_LIFT;
	vec![
		core.w(b, from * QUAY),
		core.w(b, from * r),
		core.w(b, from * d) + up,
		core.w(b, -from * d) + up,
		core.w(b, -from * r),
		core.w(b, -from * QUAY),
	]
}

/// The assembly hall faces the bridge with its workers' door.
fn hall_at(c: &mut City, core: &Core, kind: WorksBlock, b: f32) -> Option<usize> {
	let inward = -core.f.v;
	let gate = kind.gates()[0];
	let off = turn(yaw_of(inward), vec2(gate.x, 0.));
	c.front(works(kind), core.p(b, -FRONT) - off, inward, core.level, Zone::Industry)
}

const ROW: f32 = FRONT + 2.;
const STREET: f32 = ROW + 48. + 4.;

/// Court, market, bridge and hall: the walk to the shift.
fn shift_walk(c: &mut City, core: &Core, b: f32, hall: usize) -> Option<()> {
	let market = core.on(c, works(Market), b, ROW, 1., Zone::Workers)?;
	let court = core.on(c, works(Court(4)), b, STREET + 4., 1., Zone::Workers)?;
	let cp = c.plots[court].clone();
	let mut walk = vec![
		cp.world(vec3(-11., 0., 6.)),
		cp.world(vec3(-11., 0., 0.)),
		cp.world(vec3(0., 0., 0.)),
		cp.world(vec3(0., 0., -23.)),
	];
	walk.push(core.w(b, STREET));
	let mut m = c.plots[market].route();
	m.reverse();
	walk.extend(m);
	walk.extend(over_bridge(core, b, 1.));
	let hp = c.plots[hall].clone();
	let route = hp.route();
	walk.extend(route.iter().copied());
	let exit = core.f.local(route.last()?.xz()).x;
	walk.push(core.w(exit, -QUAY));
	walk.push(core.w(b, -QUAY));
	c.walks.push(("shift", walk));
	c.views
		.push(("crossing-above", core.w(b - 60., 50.) + Vec3::Y * 50., core.w(b, -5.)));
	c.views.push((
		"crossing-below",
		core.w(b - 40., -3.) - Vec3::Y * 2.6,
		core.w(b, 0.) + Vec3::Y * 6.,
	));
	c.views
		.push(("hall-interior", hp.world(vec3(-9., 2.4, -33.)), hp.world(vec3(4., 7., 10.))));
	c.views
		.push(("hall-gallery", hp.world(vec3(-17.5, 7.4, 22.)), hp.world(vec3(2., 4., -15.))));
	c.views.push((
		"downtown",
		core.w(b - 75., STREET) + Vec3::Y * 3.,
		core.w(b + 20., STREET) + Vec3::Y * 6.,
	));
	c.views
		.push(("court", cp.world(vec3(-10., 2.4, -10.)), cp.world(vec3(10., 5., 10.))));
	Some(())
}

/// Reservoir on high ground and an arcade to the quench house. The
/// channel crosses the cutting diagonally above bridge `b`, then leaves
/// the core through a reserved gap in the frontage at `gap`.
fn supply(c: &mut City, core: &Core, h: SeededHash, b: f32, hall: usize) -> Option<()> {
	// Stand the quench house on the short side of the hall so that one
	// straight span from the frontage gap crosses above the bridge.
	let hl = core.f.local(c.plots[hall].center).x;
	let side = if hl > b { -1. } else { 1. };
	let intake = hl + side * (Assembly.half().x + Cistern.half().x);
	let gap = b - (intake - b) * QUAY / (FRONT - 3.);
	let cistern = core.on(c, works(Cistern), intake, -FRONT, -1., Zone::Industry)?;
	let tank = c.plots[cistern].world(vec3(0., WorksLink::INTAKE, 6.));
	let k1 = core.p(gap, QUAY);
	let k2 = core.p(gap, core.wide + 20.);
	let wet: Vec<Vec2> = c.site.wet_points().step_by(11).collect();
	let mut best: Option<(f32, Vec2)> = None;
	for i in -9..=9 {
		for j in -9..=9 {
			let p = center() + vec2(i as f32, j as f32) * 80.;
			let l = core.f.local(p);
			let dist = p.distance(k2);
			if l.y < core.wide + 180. || !(250. ..1000.).contains(&dist) {
				continue;
			}
			if c.pattern == Pattern::Constellation
				&& (core.p(300., 410.).distance(p) < 330.
					|| Strip::between(k2, p, 10.).hits(Strip {
						p: core.p(300., 410.),
						dir: Vec2::X,
						half: Vec2::splat(150.),
					})) {
				continue;
			}
			let s = Strip { p, dir: Vec2::X, half: Vec2::splat(50.) };
			if !c.free(s) || c.launch.hits(Strip::between(p, k2, 6.)) {
				continue;
			}
			let Some((lo, mid, hi)) = c.site.relief(s) else { continue };
			if hi - lo > 36. {
				continue;
			}
			let near = wet.iter().map(|w| w.distance(p)).fold(500., f32::min);
			let score = (mid - core.level).clamp(-40., 50.) * 1.5 - near * 0.08
				+ dist.min(450.) * 0.04
				+ h.unit((i * 37 + j + 900) as u32) * 10.;
			if best.is_none_or(|x| score > x.0) {
				best = Some((score, p));
			}
		}
	}
	let res = best?.1;
	let dir = (k2 - res).normalize();
	let outlet = res + dir * (WorksLink::RESERVOIR + 6.);
	let base = c.site.height(res);
	let run = outlet.distance(k2);
	let mut top = (tank.y + run * 0.01).max(base + 5.);
	for i in 0..=50 {
		let s = i as f32 / 50.;
		let p = outlet.lerp(k2, s);
		let y = top + (tank.y - top) * s;
		let need = c.ground(p) + 8.;
		if need > y && s < 0.9 {
			top += (need - y) / (1. - s);
		}
	}
	// One straight span from the gap to the tank passes over the bridge.
	let t = core.f.local(tank.xz());
	let path = [
		at(outlet, top),
		at(k2, tank.y),
		at(k1, tank.y),
		at(core.p(t.x, -FRONT + 3.), tank.y),
		tank,
	];
	c.taken.push(Strip { p: res, dir: Vec2::X, half: Vec2::splat(46.) });
	c.work(
		"Reservoir",
		vec![res - dir * 34., res + dir * 34.],
		34.,
		vec![WorksSpan::Reservoir { at: at(res, base), yaw: yaw_of(-dir), level: top - base }],
	);
	c.supply = path.to_vec();
	for [a, e] in path.array_windows().copied() {
		c.aloft.push(Strip::between(a.xz(), e.xz(), 5.));
	}
	Some(())
}

/// Fit arcade piers once every street is known, clear of carriageways.
fn piers(c: &mut City) {
	let path = c.supply.clone();
	let Some(&tank) = path.last() else { return };
	for (leg, [a, e]) in path.array_windows().copied().enumerate() {
		let d = a.xz().distance(e.xz());
		let n = (d / 16.).round().max(1.) as usize;
		let pieces = (d / 140.).ceil().max(1.) as usize;
		for k in 0..pieces {
			let (s0, s1) = (k as f32 / pieces as f32, (k + 1) as f32 / pieces as f32);
			let mut piers = Vec::new();
			for i in 0..n {
				let s = i as f32 / n as f32;
				if s < s0 || s >= s1 || (leg == 0 && i == 0) {
					continue;
				}
				for nudge in [0., 4., -4., 7., -7.] {
					let t = s + nudge / d;
					if !(0. ..1.).contains(&t) {
						continue;
					}
					let p = a.lerp(e, t);
					let foot = Strip { p: p.xz(), dir: Vec2::X, half: Vec2::splat(3.) };
					let blocked = c.taken.iter().any(|o| o.hits(foot))
						|| c.crossings.iter().any(|x| x.xz().distance(p.xz()) < 26.)
						|| p.xz().distance(tank.xz()) < 22.;
					if !blocked {
						piers.push((p, c.ground(p.xz())));
						break;
					}
				}
			}
			let (p0, p1) = (a.lerp(e, s0), a.lerp(e, s1));
			let line = if k + 1 == pieces && leg + 2 < path.len() {
				vec![p0, p1, p1 + (path[leg + 2] - p1).normalize() * 0.5]
			} else {
				vec![p0, p1]
			};
			c.work(
				"Supply arcade",
				vec![p0.xz(), p1.xz()],
				3.,
				vec![WorksSpan::Arcade { path: line.into(), piers: piers.into() }],
			);
		}
	}
}

fn wall(c: &mut City, core: &Core, u0: f32, u1: f32) {
	let v = -core.deep + 3.;
	let mut u = u0;
	while u < u1 - 1. {
		let e = (u + 160.).min(u1);
		let n = ((e - u) / 20.).ceil() as usize;
		let path: Vec<Vec3> =
			(0..=n).map(|i| core.w(u + (e - u) * i as f32 / n as f32, v)).collect();
		c.work(
			"Boundary wall",
			vec![core.p(u, v), core.p(e, v)],
			2.,
			vec![WorksSpan::Wall { path: path.into(), height: 5. }],
		);
		u = e;
	}
	c.taken.push(core.f.rect(u0, u1, v - 3., v + 3.));
}

fn quays(c: &mut City, core: &Core) {
	for s in [-1., 1.] {
		let i = core.road(
			c,
			(100., s * QUAY),
			(core.c1 + 12., s * QUAY),
			Class::Street,
			if s < 0. { Zone::Industry } else { Zone::Workers },
		);
		c.roads[i].frontage = false;
	}
}

/// The Fold closes the freight line. Returns the lead-in of the freight walk.
fn fold_end(c: &mut City, core: &Core, freight: Vec<Vec3>) -> Option<()> {
	let u0 = core.c1 + 24.;
	let fold =
		c.place(QuarterKind::Fold, core.p(u0 + 71., 0.), core.f.u, core.level, Zone::Industry)?;
	let fp = c.plots[fold].clone();
	let top = fp.world(vec3(46., 1.12, -65.8));
	let l = core.f.local(top.xz());
	let foot = core.w(l.x - 14., l.y);
	core.apron(c, "Transfer apron", core.c1, u0, -60., 60.);
	c.work(
		"Fold ramp",
		vec![foot.xz(), top.xz()],
		3.,
		vec![WorksSpan::Incline { from: foot, to: top, half: 3. }],
	);
	let mut lead = vec![
		fp.world(vec3(46., 1.12, -30.)),
		top,
		foot,
		core.w(core.c1 + 8., l.y),
		core.w(core.c1 + 8., 0.),
	];
	lead.extend(freight.into_iter().skip(1));
	c.walks.push(("freight", lead));
	Some(())
}

/// An older street that forks around a foundry. Returns the rejoin point.
fn fork(c: &mut City, core: &Core, a: (f32, f32), b: (f32, f32)) -> Option<usize> {
	let (pa, pb) = (vec2(a.0, a.1), vec2(b.0, b.1));
	let d = (pb - pa).normalize();
	let n = d.perp();
	let m = pa.midpoint(pb);
	let w = |s: f32, t: f32| {
		let p = m + d * t + n * s * 18.;
		(p.x, p.y)
	};
	for s in [-1., 1.] {
		core.path(c, &[a, w(s, -16.), w(s, 16.), b], Class::Street, Zone::Old);
	}
	c.views.push((
		"junction",
		core.w(a.0 - d.x * 2., a.1 - d.y * 2.) + Vec3::Y * 22.,
		core.w(m.x, m.y),
	));
	c.place(works(Foundry), core.p(m.x, m.y), core.f.d(d.x, d.y), core.level, Zone::Old)
}

fn ind(k: WorksBlock) -> (QuarterKind, Zone) {
	(works(k), Zone::Industry)
}
fn wk(k: WorksBlock) -> (QuarterKind, Zone) {
	(works(k), Zone::Workers)
}
fn cv(k: WorksBlock) -> (QuarterKind, Zone) {
	(works(k), Zone::Civic)
}

fn options(
	h: SeededHash,
	ext: [f32; 4],
	turns: &[(f32, f32)],
	around: Vec2,
) -> Vec<(Vec2, f32, f32)> {
	let mid = vec2((ext[0] + ext[1]) * 0.5, (ext[2] + ext[3]) * 0.5);
	turns
		.iter()
		.enumerate()
		.map(|(k, &(ang, hand))| {
			let u = Vec2::from_angle(ang);
			let jitter = vec2(h.unit(10 + k as u32) - 0.5, h.unit(30 + k as u32) - 0.5) * 80.;
			(around + jitter - u * mid.x - u.perp() * hand * mid.y, ang, hand)
		})
		.collect()
}

fn spine(c: &mut City, h: SeededHash) -> Option<()> {
	let c0 = 140.;
	let c1 = c0 + 370. + (h.unit(1) * 3.).floor() * 10.;
	let end = c1 + 24. + 142. + 6.;
	let (deep, wide) = (124., 236.);
	let ext = [-100., end, -deep, wide];
	let mut opts =
		options(h, ext, &[(0., 1.), (0.15, 1.), (-0.15, 1.), (0.3, 1.)], vec2(-120., -170.));
	opts.extend(options(
		h,
		ext,
		&[(std::f32::consts::PI, -1.), (std::f32::consts::PI - 0.15, -1.)],
		vec2(0., -150.),
	));
	let (f, level) = choose(c, h, &opts, ext)?;
	let b1 = c0 + RAMP + 124. + (h.unit(2) * 2.).floor() * 6.;
	let b2 = c1 - RAMP - 16.;
	let core = Core { f, level, c0, c1, bridges: vec![b1, b2], end, deep, wide };
	c.edge = Some((f, -deep - 4., end + 150.));
	let freight = anchor(c, &core)?;
	wall(c, &core, -100., end);
	quays(c, &core);
	fold_end(c, &core, freight)?;

	let hall = hall_at(c, &core, Assembly, b1)?;
	supply(c, &core, h, b1, hall)?;

	// Streets of the downtown grid.
	let s0 = 104.;
	let s1 = b1 + 44. + 30.;
	let back = STREET + 4. + 78. + 6.;
	let civic = b1 - 110. + (h.unit(6) * 3.).floor() * 20.;
	core.road(c, (s0, STREET), (s1, STREET), Class::Street, Zone::Workers);
	core.road(c, (s0, QUAY), (s0, wide), Class::Avenue, Zone::Civic);
	core.road(c, (s0, back), (s1 + 20., back), Class::Avenue, Zone::Civic);
	core.road(c, (civic, back), (civic, wide), Class::Avenue, Zone::Civic);
	core.road(c, (-100., 100.), (s0, 100.), Class::Street, Zone::Civic);
	core.road(c, (s0, back), (-100., back + 10.), Class::Street, Zone::Workers);

	// The old district pulls the grid off line.
	let lift = 34. + h.unit(3) * 22.;
	let fa = (s1 + 46., STREET + lift);
	let ang = 0.15 + h.unit(4) * 0.35;
	let fb = (fa.0 + 96. * ang.cos(), (fa.1 + 96. * ang.sin()).min(wide - 50.));
	core.path(c, &[(s1, STREET), fa], Class::Street, Zone::Old);
	fork(c, &core, fa, fb)?;
	core.path(c, &[fa, (b2 + 6., QUAY + 26.), (b2, QUAY)], Class::Street, Zone::Old);
	core.path(c, &[(s1 + 20., back), (fb.0 - 30., back + 14.), fb], Class::Street, Zone::Old);
	let tail = (end, (fb.1 + 20. - h.unit(7) * 50.).clamp(110., wide - 30.));
	core.path(c, &[fb, ((fb.0 + end) * 0.5, fb.1 - 10.), tail], Class::Street, Zone::Old);
	let down = (fb.0 + 20., wide);
	core.path(c, &[fb, down], Class::Street, Zone::Old);
	let west = -20.;
	core.road(c, (west, back + 6.), (west, wide), Class::Street, Zone::Workers);
	let east = (fb.0 + end) * 0.5;
	core.road(c, (east, fb.1 - 10.), (east + 20., wide), Class::Street, Zone::Old);
	// Lanes subdivide the old district.
	core.path(
		c,
		&[(b2 + 6., QUAY + 26.), (c1 + 12., QUAY + 26.), (c1 + 12., QUAY)],
		Class::Lane,
		Zone::Old,
	);
	core.path(
		c,
		&[(c1 + 12., QUAY + 26.), (c1 + 12., 100.), (end - 8., 100.)],
		Class::Lane,
		Zone::Old,
	);
	let east = east + 20.;

	shift_walk(c, &core, b1, hall)?;

	// Industry.
	let service = -FRONT - 80. - 7.;
	core.road(c, (104., service), (c1 + 12., service), Class::Freight, Zone::Industry);
	core.road(c, (c1 + 12., service), (c1 + 12., -60.), Class::Freight, Zone::Industry);
	core.road(c, (104., service), (104., -QUAY), Class::Freight, Zone::Industry);
	let first =
		if h.unit(8) < 0.5 { [Interchange, Repair, Yard] } else { [Repair, Yard, Interchange] };
	let mut kinds: Vec<_> = first.into_iter().map(ind).collect();
	kinds.extend(
		[Repair, Yard, Assembly, Repair, Yard, Yard, Workshops, Workshops, Workshops].map(ind),
	);
	core.row(c, 110., c1 + 6., -FRONT, -1., &kinds);

	// Tight frontage.
	// Both rows face the workers' street.
	core.row(
		c,
		s0 + 5.,
		s1,
		STREET - 4.,
		-1.,
		&[
			wk(Terrace(4)),
			wk(Court(3)),
			wk(Terrace(4)),
			wk(Terrace(3)),
			wk(Court(4)),
			wk(Terrace(4)),
		],
	);
	let iron = (QuarterKind::IronHall, Zone::Civic);
	let bourse = (QuarterKind::Bourse, Zone::Civic);
	let order = if h.unit(5) < 0.5 {
		[iron, bourse, wk(Terrace(4)), wk(Court(3)), wk(Row(4))]
	} else {
		[bourse, iron, wk(Terrace(4)), wk(Court(3)), wk(Row(4))]
	};
	core.row(c, s0 + 5., s1 + 20., STREET + 4., 1., &order);
	core.row(
		c,
		s0 + 5.,
		s1 + 20.,
		back + 5.,
		1.,
		&[cv(Offices(10)), cv(Offices(13)), cv(Offices(9)), wk(Terrace(3)), wk(Court(3))],
	);
	core.row(c, -96., s0 - 5., 103.5, 1., &[ind(Interchange), cv(Offices(11)), wk(Terrace(3))]);
	core.row(c, -96., s0 - 5., back + 12., 1., &[wk(Court(3)), wk(Terrace(2)), wk(Terrace(3))]);

	c.poles.push((core.p(civic, back), 1.2, Zone::Civic));
	c.poles.push((core.p(b1, STREET), 1.1, Zone::Workers));
	c.poles.push((core.p(fa.0 + 40., fa.1), 1.0, Zone::Old));

	let exits = [
		(core.w(s0, wide), f.v),
		(core.w(civic, wide), f.v),
		(core.w(down.0, wide), f.v),
		(core.w(end, tail.1), f.u),
		(core.w(-100., 100.), -f.u),
		(core.w(-100., back + 10.), -f.u),
		(core.w(west, wide), f.v),
		(core.w(east, wide), f.v),
	];
	outskirts(c, h, &exits);
	overview(c, &core);
	Some(())
}

/// Several works around an older trade center. The vault and a short
/// cutting form one of them; the Fold and two smaller works stand apart.
fn constellation(c: &mut City, h: SeededHash) -> Option<()> {
	use std::f32::consts::{FRAC_PI_2, PI};
	let c0 = 140.;
	let c1 = c0 + 230.;
	let end = c1 + 30.;
	let (deep, wide) = (124., 150.);
	let ext = [-100., end, -deep, wide];
	let mut opts = Vec::new();
	for (ang, hand, around) in [
		(FRAC_PI_2, 1., vec2(200., -330.)),
		(FRAC_PI_2, -1., vec2(-380., -300.)),
		(FRAC_PI_2 + 0.3, 1., vec2(150., -330.)),
		(FRAC_PI_2 - 0.3, -1., vec2(-380., -250.)),
		(PI, -1., vec2(150., -330.)),
		(PI - 0.15, 1., vec2(150., 330.)),
		(0.6, 1., vec2(-300., -300.)),
		(-0.5, -1., vec2(-300., 300.)),
	] {
		opts.extend(options(h, ext, &[(ang, hand)], around));
	}
	// Prefer a siting that leaves room for the trade center beyond the core.
	opts.retain(|&(o, ang, hand)| {
		let u = Vec2::from_angle(ang);
		let f = Frame { o: center() + o, u, v: u.perp() * hand };
		let hub = f.p(300., 380.);
		(hub - center()).abs().max_element() < 380.
			&& c.site
				.relief(Strip { p: hub, dir: Vec2::X, half: Vec2::splat(150.) })
				.is_some_and(|(lo, _, hi)| hi - lo < 22.)
	});
	let (f, level) = choose(c, h, &opts, ext)?;
	let b1 = c0 + RAMP + 70.;
	let b2 = c1 - RAMP - 14.;
	let core = Core { f, level, c0, c1, bridges: vec![b1, b2], end, deep, wide };
	c.edge = Some((f, -deep - 4., end + 100.));
	let freight = anchor(c, &core)?;
	wall(c, &core, -100., end);
	quays(c, &core);
	core.apron(c, "Transfer apron", c1, end, -30., 30.);
	c.walks.push(("freight", freight));

	let hall = hall_at(c, &core, Assembly, b1)?;
	supply(c, &core, h, b1, hall)?;

	let s0 = 104.;
	core.road(c, (s0, STREET), (c1, STREET), Class::Street, Zone::Workers);
	core.road(c, (s0, QUAY), (s0, wide), Class::Avenue, Zone::Workers);
	core.road(c, (c1, QUAY), (c1, wide), Class::Avenue, Zone::Workers);
	core.road(c, (c1, STREET), (end, STREET), Class::Street, Zone::Workers);
	core.road(c, (-100., 100.), (s0, 100.), Class::Street, Zone::Workers);
	core.path(c, &[(b2, QUAY), (b2 - 20., STREET)], Class::Street, Zone::Workers);
	shift_walk(c, &core, b1, hall)?;
	let service = -FRONT - 80. - 7.;
	core.road(c, (104., service), (c1 + 12., service), Class::Freight, Zone::Industry);
	core.road(c, (c1 + 12., service), (c1 + 12., -30.), Class::Freight, Zone::Industry);
	core.road(c, (104., service), (104., -QUAY), Class::Freight, Zone::Industry);
	core.row(
		c,
		110.,
		c1 + 6.,
		-FRONT,
		-1.,
		&[
			ind(Yard),
			ind(Interchange),
			ind(Repair),
			ind(Repair),
			ind(Yard),
			ind(Workshops),
			ind(Workshops),
		],
	);
	core.row(
		c,
		s0 + 5.,
		c1,
		STREET - 4.,
		-1.,
		&[wk(Terrace(3)), wk(Court(3)), wk(Terrace(3)), wk(Terrace(2))],
	);
	core.row(
		c,
		s0 + 5.,
		c1,
		STREET + 4.,
		1.,
		&[wk(Terrace(3)), wk(Court(2)), wk(Terrace(2)), wk(Terrace(3))],
	);
	c.poles.push((core.p(b1, STREET), 0.85, Zone::Workers));

	// The old trade center on its own terrace.
	let hub_l = vec2(300. + (h.unit(40) - 0.5) * 80., 390. + h.unit(41) * 40.);
	let spin = (h.unit(42) - 0.5) * 0.7;
	let hu = Vec2::from_angle(spin).rotate(f.u);
	let hf = Frame { o: f.p(hub_l.x, hub_l.y), u: hu, v: hu.perp() * f.u.perp_dot(f.v).signum() };
	let r = 150.;
	let (_, mid, hi) = c.site.relief(hf.rect(-r, r, -r, r))?;
	let hub = Core {
		f: hf,
		level: mid + (hi - mid) * 0.6,
		c0: 0.,
		c1: 0.,
		bridges: vec![],
		end: r,
		deep: r,
		wide: r,
	};
	hub.terrace(c, -r, r, -r, r);
	// Clear the arcade's claim inside the hub only for streets; plots avoid it.
	let k = |i: u32| (h.unit(50 + i) - 0.5) * 24.;
	let (fa, fb) = ((-50., -10. + k(0)), (50., 10. + k(1)));
	fork(c, &hub, fa, fb)?;
	let gates = [
		(-r, -30. + k(2)),
		(r, 30. + k(3)),
		(-20. + k(4), -r),
		(30. + k(5), r),
		(r, -110.),
		(-r, 110.),
	];
	hub.path(c, &[fa, (-100., -40. + k(6)), gates[0]], Class::Street, Zone::Old);
	hub.path(c, &[fb, (100., 50. + k(7)), gates[1]], Class::Street, Zone::Old);
	hub.path(c, &[fa, (-50. + k(8), -90.), gates[2]], Class::Street, Zone::Old);
	hub.path(c, &[fb, (50. + k(9), 90.), gates[3]], Class::Street, Zone::Old);
	hub.path(c, &[fb, (90., -70. + k(10)), gates[4]], Class::Street, Zone::Old);
	hub.path(c, &[fa, (-90., 70. + k(11)), gates[5]], Class::Street, Zone::Old);
	hub.path(
		c,
		&[(-50. + k(8), -90.), (20., -110. + k(12)), (90., -70. + k(10))],
		Class::Lane,
		Zone::Old,
	);
	hub.path(
		c,
		&[(50. + k(9), 90.), (-20., 115. + k(13) * 0.5), (-90., 70. + k(11))],
		Class::Lane,
		Zone::Old,
	);
	c.poles.push((hf.o, 1.15, Zone::Old));
	// Landmarks of the trade center, searched outward from the fork.
	for (kind, zone) in [
		(QuarterKind::Bourse, Zone::Civic),
		(QuarterKind::IronHall, Zone::Civic),
		(works(Offices(11)), Zone::Civic),
		(works(Market), Zone::Old),
		(works(Offices(8)), Zone::Civic),
	] {
		seek(c, &hub, kind, zone);
	}

	// Link core and hub.
	let gate = |i: usize| hub.w(gates[i].0, gates[i].1);
	let starts = [core.w(s0, wide), core.w(c1, wide), core.w(end, STREET), core.w(-100., 100.)];
	let mut used = [false; 6];
	let mut exits: Vec<(Vec3, Vec2)> = Vec::new();
	for (i, s) in starts.iter().enumerate() {
		let mut order: Vec<usize> = (0..6).collect();
		order.sort_by(|&a, &b| gate(a).distance(*s).total_cmp(&gate(b).distance(*s)));
		let mut linked = false;
		if i < 2 {
			for g in order {
				if !used[g] && connect(c, *s, gate(g), Class::Avenue, Zone::Middle) {
					used[g] = true;
					linked = true;
					break;
				}
			}
		}
		if !linked {
			let out = [f.v, f.v, f.u, -f.u][i];
			exits.push((*s, out));
		}
	}

	// Satellite works on the remaining gates.
	let mut satellites =
		vec![QuarterKind::Fold, works(Assembly), works(Repair), works(Interchange)];
	for g in 0..6 {
		if used[g] {
			continue;
		}
		let p = gate(g);
		let out = (p.xz() - hf.o).normalize();
		let mut placed = false;
		if !satellites.is_empty() {
			'search: for idx in 0..satellites.len() {
				let kind = satellites[idx];
				for dist in [200., 150., 260., 320.] {
					for sw in [0., 0.35, -0.35, 0.7, -0.7] {
						let d = Vec2::from_angle(sw).rotate(out);
						if satellite(c, p, d, dist, kind) {
							satellites.remove(idx);
							placed = true;
							break 'search;
						}
					}
				}
			}
		}
		if !placed {
			exits.push((p, out));
		}
	}
	outskirts(c, h, &exits);
	overview(c, &core);
	c.views
		.push(("trade-center", at(hf.p(-120., -120.), hub.level + 70.), at(hf.o, hub.level)));
	Some(())
}

/// Find frontage for a landmark on the streets of a terrace.
fn seek(c: &mut City, core: &Core, kind: QuarterKind, zone: Zone) -> Option<usize> {
	let half = kind.reservation();
	let mut best: Option<(f32, Vec2, Vec2)> = None;
	for r in c.roads.iter().filter(|r| r.level && r.frontage) {
		if r.a().xz().distance(core.f.o) > core.wide * 1.5 {
			continue;
		}
		let len = r.length();
		let mut s = 0.;
		while s <= len {
			for side in [-1., 1.] {
				let n = r.dir().perp() * side;
				let door = r.sample(s).xz() + n * (r.class.half() + 0.5);
				let ctr = door + n * half.y;
				let l = core.f.local(ctr);
				let m = half.length() * 0.8;
				if l.x.abs() > core.end - m || l.y.abs() > core.wide - m {
					continue;
				}
				let strip = Strip { p: ctr, dir: r.dir(), half };
				let d = ctr.distance(core.f.o);
				if best.is_none_or(|b| d < b.0) && c.free(strip) {
					best = Some((d, door, n));
				}
			}
			s += 6.;
		}
	}
	let (_, door, n) = best?;
	c.front(kind, door, n, core.level, zone)
}

fn connect(c: &mut City, a: Vec3, b: Vec3, class: Class, zone: Zone) -> bool {
	connect_held(c, a, b, class, zone, 0.)
}

fn connect_held(c: &mut City, a: Vec3, b: Vec3, class: Class, zone: Zone, hold: f32) -> bool {
	let s = Strip::between(a.xz(), b.xz(), class.half());
	let inner = Strip { half: vec2((s.half.x - 8.).max(1.), s.half.y), ..s };
	if c.launch.hits(s) || c.plots.iter().any(|p| p.strip().hits(inner)) {
		return false;
	}
	if c.works
		.iter()
		.any(|w| w.name == "Reservoir" && Strip::between(w.outline[0], w.outline[1], 40.).hits(s))
	{
		return false;
	}
	c.graded(a, b, class, zone, hold).is_some()
}

/// An outlying works on its own level yard, with housing beside it.
fn satellite(c: &mut City, from: Vec3, d: Vec2, dist: f32, kind: QuarterKind) -> bool {
	let gate = from.xz() + d * dist;
	let f = Frame { o: gate, u: d, v: d.perp() };
	let half = kind.reservation();
	let depth = half.y * 2. + 20.;
	let width = half.x + 70.;
	let r = f.rect(0., depth, -width, width);
	for (a, b) in [(0., -width), (0., width), (depth, -width), (depth, width)] {
		if !c.inside(f.p(a, b), 60.) {
			return false;
		}
	}
	let clear = Strip { half: r.half + 30., ..r };
	if !c.free(clear) || c.terraces.iter().any(|t| t.strip().hits(clear)) {
		return false;
	}
	let Some((lo, mid, hi)) = c.site.relief(r) else { return false };
	if hi - lo > 20. {
		return false;
	}
	let level = (mid + (hi - mid) * 0.5).clamp(from.y - dist * 0.1, from.y + dist * 0.1);
	if (level - mid).abs() > 8. {
		return false;
	}
	if !connect(c, from, at(gate, level), Class::Street, Zone::Middle) {
		return false;
	}
	let core =
		Core { f, level, c0: 0., c1: 0., bridges: vec![], end: depth, deep: width, wide: width };
	core.terrace(c, 0., depth, -width, width);
	core.road(c, (0., 0.), (8., 0.), Class::Street, Zone::Industry);
	core.road(c, (8., -width + 6.), (8., width - 6.), Class::Street, Zone::Industry);
	if kind == QuarterKind::Fold {
		if let Some(i) = c.place(kind, f.p(12. + half.y, 0.), f.u, level, Zone::Industry) {
			let top = c.plots[i].world(vec3(46., 1.12, -65.8));
			let l = f.local(top.xz());
			let foot = core.w(l.x - 12., l.y);
			c.work(
				"Fold ramp",
				vec![foot.xz(), top.xz()],
				3.,
				vec![WorksSpan::Incline { from: foot, to: top, half: 3. }],
			);
		}
	} else {
		let door = f.p(12., 0.);
		c.front(kind, door, f.u, level, Zone::Industry);
	}
	for s in [-1., 1.] {
		let x = s * (half.x + 4. + 24.);
		let k = if s < 0. {
			if kind == QuarterKind::Fold {
				Yard
			} else {
				Workshops
			}
		} else {
			Terrace(2)
		};
		c.front(
			works(k),
			f.p(12., x),
			f.u,
			level,
			if s < 0. { Zone::Industry } else { Zone::Workers },
		);
		if depth > 120. {
			core.road(
				c,
				(8., s * (width - 4.)),
				(depth - 4., s * (width - 4.)),
				Class::Lane,
				Zone::Workers,
			);
		}
	}
	c.poles.push((f.p(depth * 0.5, 0.), 0.75, Zone::Workers));
	true
}

/// Radial streets leave the core and thin out toward the countryside.
fn outskirts(c: &mut City, h: SeededHash, exits: &[(Vec3, Vec2)]) {
	let mut tips: Vec<Vec<Vec3>> = Vec::new();
	for (i, &(start, out)) in exits.iter().enumerate() {
		let key = 200 + i as u32 * 20;
		let mut chain = vec![start];
		let mut dir = out;
		let mut p = start;
		let legs = 5 + (h.unit(key) * 2.5) as usize;
		for leg in 0..legs {
			let class = match leg {
				0..=2 => Class::Street,
				_ => Class::Lane,
			};
			let zone = if leg < 3 { Zone::Middle } else { Zone::Fringe };
			let len = if leg == 0 { 75. } else { 115. + h.unit(key + leg as u32) * 40. };
			let bend = if leg == 0 { 0. } else { (h.unit(key + 8 + leg as u32) - 0.5) * 0.5 };
			let mut next = None;
			// Leaving a terrace, try to hold the first block level with it.
			let shapes: &[(f32, f32)] =
				if leg == 0 { &[(1.9, 60.), (1., 0.), (1.7, 0.)] } else { &[(1., 0.)] };
			let tries = shapes.iter().flat_map(|&(k, hold)| {
				[0., 0.3, -0.3, 0.6, -0.6, 0.9, -0.9].map(|sw| (k, hold, sw))
			});
			for (k, hold, sw) in tries {
				if hold > 0. && sw != 0. {
					continue;
				}
				let d = Vec2::from_angle(bend + sw).rotate(dir);
				if d.dot(out) < 0.2 {
					continue;
				}
				let q = p.xz() + d * len * k;
				if !c.inside(q, 70.) || c.site.slope(q) > 0.16 || c.terrace_at(q).is_some() {
					continue;
				}
				if c.terraces.iter().any(|t| {
					t.contains(q)
						|| Strip { half: t.half + 30., ..t.strip() }.hits(Strip {
							p: q,
							dir: d,
							half: Vec2::ONE,
						})
				}) {
					continue;
				}
				let probe = Strip::between(p.xz() + d * 30., q, 20.);
				if c.roads.iter().any(|r| Strip::between(r.a().xz(), r.b().xz(), 10.).hits(probe)) {
					continue;
				}
				let n = c.node(q);
				if connect_held(c, p, n, class, zone, hold) {
					next = Some((n, d));
					break;
				}
			}
			let Some((n, d)) = next else { break };
			chain.push(n);
			p = n;
			dir = d;
		}
		tips.push(chain);
	}
	// Cross links between neighbouring radials close a few blocks.
	for i in 0..tips.len() {
		for j in i + 1..tips.len() {
			for leg in 1..4 {
				let (Some(&a), Some(&b)) = (tips[i].get(leg), tips[j].get(leg)) else { continue };
				let d = a.distance(b);
				if !(70. ..280.).contains(&d) {
					continue;
				}
				let dir = (b - a).xz().normalize();
				let probe = Strip::between(a.xz() + dir * 25., b.xz() - dir * 25., 12.);
				if c.roads.iter().any(|r| Strip::between(r.a().xz(), r.b().xz(), 6.).hits(probe))
					|| c.terraces.iter().any(|t| t.strip().hits(probe))
				{
					continue;
				}
				connect(
					c,
					a,
					b,
					if leg == 1 { Class::Street } else { Class::Lane },
					if leg == 1 { Zone::Middle } else { Zone::Fringe },
				);
			}
		}
	}
	// Side lanes off the longer radials.
	for (i, chain) in tips.iter().enumerate() {
		for leg in 1..chain.len().saturating_sub(1) {
			let p = chain[leg];
			let d = (chain[leg + 1] - chain[leg - 1]).xz().normalize_or_zero();
			for s in [-1., 1.] {
				let key = 600 + (i * 10 + leg * 2) as u32 + u32::from(s > 0.);
				if h.unit(key) < 0.2 {
					continue;
				}
				let o = Vec2::from_angle((h.unit(key + 300) - 0.5) * 0.6).rotate(d.perp() * s);
				let q = p.xz() + o * (110. + h.unit(key + 500) * 50.);
				if !c.inside(q, 70.) || c.site.slope(q) > 0.16 {
					continue;
				}
				let probe = Strip::between(p.xz() + o * 30., q + o * 30., 40.);
				if c.roads.iter().any(|r| Strip::between(r.a().xz(), r.b().xz(), 6.).hits(probe))
					|| c.terraces.iter().any(|t| t.strip().hits(probe))
				{
					continue;
				}
				let n = c.node(q);
				connect(c, p, n, Class::Lane, if leg == 1 { Zone::Middle } else { Zone::Fringe });
			}
		}
	}
	if let Some(chain) = tips.iter().max_by_key(|t| t.len()).filter(|t| t.len() > 2) {
		let (a, b) = (chain[chain.len() - 1], chain[chain.len() - 3]);
		let d = (b - a).xz().normalize();
		let eye = a.xz() - d * 60. + d.perp() * 50.;
		c.views.push(("outskirts", at(eye, c.site.height(eye).max(a.y) + 45.), b));
		let mut walk = Vec::new();
		for [p, q] in chain.array_windows() {
			if let Some(r) = c.roads.iter().find(|r| r.a() == *p && r.b() == *q) {
				walk.extend(r.path.iter().step_by(3).copied());
			}
		}
		walk.push(a);
		walk.reverse();
		c.walks.push(("outskirts", walk));
	}
}

fn overview(c: &mut City, core: &Core) {
	let mid = core.w(core.end * 0.4, 60.);
	c.views
		.push(("aerial", core.w(core.end + 150., core.wide + 330.) + Vec3::Y * 330., mid));
	let eye = core.p(core.end * 0.5, core.wide + 480.);
	c.views.push((
		"skyline",
		at(eye, c.site.height(eye).max(core.level) + 40.),
		core.w(150., 0.) + Vec3::Y * 40.,
	));
}
