//! Settlement-owned infrastructure of the temple city: paved ways, the
//! elevated aqueduct, shared footbridges and ground rills. All points are
//! in the owning cell's frame.
use super::kit::*;
use super::*;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreetStyle {
	/// Broad processional paving with inlaid bands.
	Processional,
	Street,
	Lane,
	/// A lane beside a ground rill.
	Canal,
}

/// What terminates an aqueduct reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WorksEnd {
	/// Continues into the next reach.
	Join,
	/// A spring house on high ground. The value is the ground level.
	Source(f32),
	/// A cistern tower with a stair from the given ground level.
	Cistern(f32),
	/// Hands water to a development's inlet.
	Handoff,
	/// Drops into a lower basin at the given ground level.
	Basin(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum GarthWorks {
	Street {
		path: Arc<[Vec3]>,
		half_width: f32,
		style: StreetStyle,
	},
	/// A paved rectangle, `half` in the frame turned by `yaw`.
	Plaza {
		at: Vec3,
		half: Vec2,
		yaw: f32,
	},
	/// `path` follows the water surface; `ground` gives the level under
	/// each point. `open` marks spans that must stay clear of piers.
	Aqueduct {
		path: Arc<[Vec3]>,
		ground: Arc<[f32]>,
		from: WorksEnd,
		to: WorksEnd,
		seed: u32,
	},
	/// A level deck across a lane joining two offset thresholds. `path`
	/// runs from one threshold to the other; `yaw` turns local +X across.
	Crossing {
		path: Arc<[Vec3]>,
		yaw: f32,
		ground: f32,
	},
	Rill {
		path: Arc<[Vec3]>,
		basin: bool,
	},
}

impl GarthWorks {
	/// Half width of the aqueduct deck.
	pub const DECK: f32 = 2.6;
	/// Offset of the walking line from the aqueduct axis, to the left of travel.
	pub const WALK: f32 = 1.1;
	/// The walking surface lies this far below the water surface.
	pub const SILL: f32 = 0.5;

	pub fn path(&self) -> &[Vec3] {
		match self {
			Self::Street { path, .. }
			| Self::Aqueduct { path, .. }
			| Self::Crossing { path, .. }
			| Self::Rill { path, .. } => path,
			Self::Plaza { at, .. } => std::slice::from_ref(at),
		}
	}

	/// Walking line beside the upper channel.
	pub fn aqueduct_walk(path: &[Vec3]) -> Vec<Vec3> {
		(0..path.len())
			.map(|i| {
				let a = path[i.saturating_sub(1)];
				let b = path[(i + 1).min(path.len() - 1)];
				let d = (b - a).with_y(0.).normalize_or_zero();
				path[i] + left(d) * Self::WALK - Vec3::Y * Self::SILL
			})
			.collect()
	}

	/// Route up a cistern stair at `at` (water level) for travel `dir`.
	pub fn cistern_climb(at: Vec3, dir: Vec3, ground: f32) -> Vec<Vec3> {
		let d = dir.with_y(0.).normalize_or_zero();
		let r = Quat::from_rotation_y(yaw_of(d));
		cistern_path(at.y - Self::SILL - ground)
			.into_iter()
			.map(|q| at.with_y(ground) + r * q)
			.collect()
	}

	pub fn horizon(&self) -> f32 {
		match self {
			Self::Aqueduct { .. } => 1600.,
			Self::Crossing { .. } => 900.,
			_ => 700.,
		}
	}

	pub fn build(&self, q: &mut Quarter) {
		let seed = match self {
			Self::Aqueduct { seed, .. } => *seed,
			_ => 7,
		};
		let mut m = Mason::new(seed, false);
		m.q = std::mem::take(q);
		let low = self.path().iter().map(|p| p.y).fold(0., f32::min);
		m.q.lowest_floor = m.q.lowest_floor.min(low - 1.);
		match self {
			Self::Street { path, half_width, style } => street(&mut m, path, *half_width, *style),
			Self::Plaza { at, half, yaw } => m.within(*at, *yaw, |m| {
				let n = (*half * 2. / 40.).ceil().max(Vec2::ONE);
				let s = *half * 2. / n;
				for i in 0..n.x as i32 {
					for j in 0..n.y as i32 {
						let c = -*half + s * vec2(i as f32, j as f32);
						m.deck([c.x, c.x + s.x], [c.y, c.y + s.y], 0., 1.6, FLAGS);
					}
				}
			}),
			Self::Aqueduct { path, ground, from, to, seed } => {
				let low = ground.iter().copied().fold(low, f32::min);
				m.q.lowest_floor = m.q.lowest_floor.min(low - 1.);
				aqueduct(&mut m, path, ground, *from, *to, Era::of(1 + seed % 2));
			}
			Self::Crossing { path, yaw, ground } => {
				let era = Era::of(1);
				m.q.lowest_floor = m.q.lowest_floor.min(ground - 1.);
				let (a, b) = (path[0], path[path.len() - 1]);
				let inv = Quat::from_rotation_y(-yaw);
				let d = inv * (b - a);
				let (x0, x1) = (d.x.min(0.), d.x.max(0.));
				let (z0, z1) = (d.z.min(0.) - 1.6, d.z.max(0.) + 1.6);
				let g = ground - a.y;
				m.within(a, *yaw, |m| {
					m.deck([x0, x1], [z0, z1], 0., 0.5, era.wall);
					m.deck([x0, x1], [z0 + 0.3, z1 - 0.3], 0.01, 0.02, PALE);
					for z in [z0 + 0.15, z1 - 0.15] {
						m.parapet(v(x0, 0., z), v(x1, 0., z), era);
						m.q.arc(
							v((x0 + x1) / 2., -3.3, z),
							v((x1 - x0) / 2., 2.9, 0.5),
							Quat::IDENTITY,
							180,
							88,
							era.trim,
						);
						for x in [x0 + 0.3, x1 - 0.3] {
							m.slab([x - 0.3, x + 0.3], [g, -0.5], [z - 0.3, z + 0.3], era.base);
						}
					}
					// Close the flanks except at the two thresholds.
					for (x, door) in [(0., 0.), (d.x, d.z)] {
						let x = if x == x0 { x + 0.15 } else { x - 0.15 };
						m.parapet(v(x, 0., z0), v(x, 0., door - 1.5), era);
						m.parapet(v(x, 0., door + 1.5), v(x, 0., z1), era);
					}
					m.slab([x0, x1], [-0.45, -0.2], [z0 - 0.05, z0], era.accent);
					m.slab([x0, x1], [-0.45, -0.2], [z1, z1 + 0.05], era.accent);
				});
			}
			Self::Rill { path, basin } => {
				let era = Era::of(1);
				for w in path.windows(2) {
					m.rill(w[0], w[1], 0.9, era);
				}
				if let (true, Some(&end)) = (*basin, path.last()) {
					m.q.cylinder(end - Vec3::Y * 0.7, 5., 2.6, era.trim);
					m.q.cylinder(end + Vec3::Y * 0.62, 4.5, 0.06, WATER);
					m.q.cylinder(end + Vec3::Y * 1.2, 0.5, 1.4, era.wall);
					m.q.cone(end + Vec3::Y * 2.1, 0.5, 1.6, 0.5, era.glaze);
				}
			}
		}
		*q = m.q;
	}
}

/// Left of travel, matching local +X of a frame whose +Z is `d`.
fn left(d: Vec3) -> Vec3 {
	v(d.z, 0., -d.x)
}

fn pitch(d: Vec3) -> Quat {
	Quat::from_rotation_y(yaw_of(d)) * Quat::from_rotation_x(-d.y.atan2(d.xz().length()))
}

fn street(m: &mut Mason, path: &[Vec3], hw: f32, style: StreetStyle) {
	let surface = match style {
		StreetStyle::Processional => Finish::MarketFlags.tint(0xdcc4a0),
		StreetStyle::Street | StreetStyle::Canal => Finish::StreetFlags.tint(0xc8a882),
		StreetStyle::Lane => Finish::StreetFlags.tint(0xb89878),
	};
	for w in path.windows(2) {
		let d = w[1] - w[0];
		if d.xz().length_squared() < 0.01 {
			continue;
		}
		let r = pitch(d);
		let mid = w[0].midpoint(w[1]);
		let len = d.length() + 0.4;
		m.q.rot(mid - r * Vec3::Y * 0.7, v(2. * hw, 1.4, len), r, surface);
		match style {
			StreetStyle::Processional => {
				for s in [-1., 1.] {
					m.q.rot(
						mid + r * v(s * (hw - 0.5), 0.005, 0.),
						v(0.4, 0.04, len),
						r,
						tessera(0x2f6f68),
					);
				}
				m.q.rot(mid + r * v(0., 0.005, 0.), v(1.2, 0.03, len), r, flagstone(0xead8b8));
			}
			StreetStyle::Canal => {
				m.q.rot(mid + r * v(hw - 0.7, 0.01, 0.), v(0.8, 0.04, len), r, WATER);
				m.q.rot(mid + r * v(hw - 1.2, 0.015, 0.), v(0.15, 0.04, len), r, tessera(0x2f6f68));
			}
			_ => {
				for s in [-1., 1.] {
					m.q.rot(
						mid + r * v(s * (hw - 0.18), 0., 0.),
						v(0.3, 0.04, len),
						r,
						flagstone(0x9a7a5c),
					);
				}
			}
		}
	}
	// Round joints close the wedge at bends.
	for p in path {
		m.q.cylinder(*p - Vec3::Y * 0.71, hw, 1.4, surface);
	}
}

/// Cistern stair in a frame whose +Z is the direction of travel.
/// Two flights climb beside the deck on its +X side.
fn cistern_path(h: f32) -> Vec<Vec3> {
	let run = (h * 0.5 / 0.5).max(4.);
	let x1 = GarthWorks::DECK + 1.6;
	let x2 = x1 + 3.;
	vec![
		v(x2, 0., -1.5),
		v(x2, 0., 0.),
		v(x2, h * 0.5, run),
		v(x2, h * 0.5, run + 1.5),
		v(x1, h * 0.5, run + 1.5),
		v(x1, h * 0.5, run),
		v(x1, h, 0.),
		v(x1, h, -1.5),
		v(GarthWorks::WALK, h, -1.5),
	]
}

fn aqueduct(m: &mut Mason, path: &[Vec3], ground: &[f32], from: WorksEnd, to: WorksEnd, era: Era) {
	let hw = GarthWorks::DECK;
	let n = path.len();
	if n < 2 {
		return;
	}
	for i in 0..n - 1 {
		let (a, b) =
			(path[i] - Vec3::Y * GarthWorks::SILL, path[i + 1] - Vec3::Y * GarthWorks::SILL);
		let d = b - a;
		let run = d.xz().length();
		if run < 0.1 {
			continue;
		}
		let r = pitch(d);
		let mid = a.midpoint(b);
		let len = d.length() + 0.3;
		let mut part = |x: f32, y: f32, w: f32, h: f32, c: u32| {
			m.q.rot(mid + r * v(x, y, 0.), v(w, h, len), r, c)
		};
		part(0., -0.6, hw * 2., 1.2, era.wall);
		part(0., -1.3, hw * 2. + 0.4, 0.3, era.trim);
		// Channel on the right, walk on the left.
		part(-1.2, 0.25, 1.6, 0.5, WATER);
		part(-2.3, 0.4, 0.6, 0.8, era.trim);
		part(-0.2, 0.35, 0.4, 0.7, era.trim);
		part(-2.62, -0.5, 0.06, 0.4, era.accent);
		part(2.62, -0.5, 0.06, 0.4, era.accent);
		let gap_a = i == 0 && matches!(from, WorksEnd::Cistern(_) | WorksEnd::Source(_));
		let gap_b = i + 2 == n && matches!(to, WorksEnd::Cistern(_));
		let cut = |g: bool| if g { (3.5 / run).min(0.5) } else { 0. };
		let side = left(d.with_y(0.).normalize()) * (hw - 0.15);
		m.rail(
			a.lerp(b, cut(gap_a)) + side,
			a.lerp(b, 1. - cut(gap_b)) + side,
			1.,
			0.3,
			era.wall,
			era.trim,
		);

		// Arcade beneath.
		let (ga, gb) = (ground[i], ground[i + 1]);
		let clear = (a.y.min(b.y) - 1.4) - ga.max(gb);
		let yaw = yaw_of(d);
		if clear > 2.5 {
			let rise = (run * 0.5).min(clear - 0.5).min(6.);
			let spring = a.y.min(b.y) - 1.4 - rise;
			let c = mid.with_y(spring);
			let turn = Quat::from_rotation_y(yaw + FRAC_PI_2);
			m.q.arc(c, v(run * 0.5, rise, 3.6), turn, 180, 82, era.wall);
			m.q.arc(c, v(run * 0.5 + 0.05, rise + 0.05, 3.8), turn, 180, 95, era.trim);
			// Spandrels.
			for s in [-1., 1.] {
				let at = mid + d.with_y(0.).normalize() * s * run * 0.36;
				m.q.rot(
					at.with_y(spring + rise * 0.72),
					v(3.4, rise * 0.56, run * 0.28),
					Quat::from_rotation_y(yaw),
					era.wall,
				);
			}
		} else {
			let low = ga.min(gb) - 2.;
			let top = a.y.min(b.y) - 1.2;
			if top > low {
				m.q.rot(
					mid.with_y((low + top) / 2.),
					v(3.6, top - low, run),
					Quat::from_rotation_y(yaw),
					era.base,
				);
			}
		}
	}
	for i in 0..n {
		let top = path[i].y - GarthWorks::SILL - 1.2;
		let g = ground[i] - 2.;
		if top - g < 0.5 {
			continue;
		}
		let d = path[(i + 1).min(n - 1)] - path[i.saturating_sub(1)];
		m.within(path[i].with_y(g), yaw_of(d), |m| {
			let h = top - g;
			m.slab([-2., 2.], [0., h], [-1.1, 1.1], era.wall);
			m.slab([-2.4, 2.4], [0., 3.], [-1.5, 1.5], era.base);
			if h > 16. {
				m.slab([-2.2, 2.2], [h * 0.5, h * 0.5 + 0.6], [-1.3, 1.3], era.trim);
			}
			if i % 3 == 1 {
				m.q.ball(v(2.7, h + 0.6, 0.), v(0.5, 1.6, 1.0), matte(LEAVES[i % 3]));
			}
		});
	}
	// Close joints on bends.
	for p in &path[1..n - 1] {
		m.q.cylinder(*p - Vec3::Y * (GarthWorks::SILL + 0.62), hw, 1.2, era.wall);
	}
	let d0 = (path[1] - path[0]).with_y(0.).normalize_or_zero();
	let d1 = (path[n - 1] - path[n - 2]).with_y(0.).normalize_or_zero();
	end(m, from, path[0], d0, era, true);
	end(m, to, path[n - 1], d1, era, false);
}

fn end(m: &mut Mason, kind: WorksEnd, at: Vec3, d: Vec3, era: Era, first: bool) {
	let deck = at.y - GarthWorks::SILL;
	match kind {
		WorksEnd::Join | WorksEnd::Handoff => {}
		WorksEnd::Source(g) | WorksEnd::Cistern(g) => {
			let h = deck - g;
			let source = matches!(kind, WorksEnd::Source(_));
			// The stair frame always runs along the aqueduct from this end.
			let dir = if first { d } else { -d };
			let flip = if first { 1. } else { -1. };
			m.within(at.with_y(g), yaw_of(dir), |m| {
				// Tower body behind the end.
				let zc = -5.;
				m.q.cylinder(v(0., h * 0.5 - 1., zc), 5.5, h + 2., era.wall);
				m.q.cylinder(v(0., h - 0.25, zc), 5.8, 0.5, era.trim);
				m.deck([-2.6, 2.6], [-3., 0.5], h, 0.6, era.trim);
				m.q.cylinder(v(-1.5 * flip, h + 0.3, zc - 1.), 3., 0.6, era.accent);
				m.q.cylinder(v(-1.5 * flip, h + 0.62, zc - 1.), 2.6, 0.06, WATER);
				for k in 0..8 {
					let a = k as f32 * TAU / 8. + 0.39;
					let c = v(a.cos() * 5., h, zc + a.sin() * 5.);
					if c.z > zc + 3.5 {
						continue;
					}
					m.column(c, 0.35, 5., era);
				}
				m.within(v(0., h + 5., zc), 0., |m| {
					m.course(0., 0.6, 5.8, 5.8, era.trim);
					m.crown(super::crown::Crown::Dome, 5., if source { 14. } else { 10. }, era);
				});
				if source {
					for k in 0..7 {
						let a = PI + k as f32 * 0.5;
						let c = v(a.cos() * 7., 0., zc + a.sin() * 6.);
						m.q.rock(
							c,
							v(3.5, 3. + (k % 3) as f32, 3.),
							Quat::from_rotation_y(a),
							Finish::Outcrop.tint(0x7d6e62),
						);
					}
					m.fall(v(0., h, zc - 5.7), 0., 2., 0.);
				}
				if flip > 0. && h > 2. {
					let path = cistern_path(h);
					m.flight(path[1], path[2], 2.8, Some(-1.), era.trim);
					m.patrolled();
					let run = path[2].z;
					m.slab(
						[path[5].x - 1.4, path[2].x + 1.4],
						[-1., h * 0.5],
						[run, run + 3.],
						era.wall,
					);
					m.flight(path[5], path[6], 2.8, Some(-1.), era.trim);
					m.slab(
						[GarthWorks::DECK - 0.2, path[6].x + 1.4],
						[h - 0.6, h],
						[-3., 0.],
						era.trim,
					);
					m.slab([path[6].x - 1.4, path[6].x + 1.4], [-1., h - 0.6], [-3., 0.], era.wall);
					m.parapet(v(path[6].x + 1.3, h, -3.), v(path[6].x + 1.3, h, 0.), era);
					m.parapet(v(GarthWorks::DECK, h, -2.9), v(path[6].x + 1.4, h, -2.9), era);
					m.parapet(
						v(path[5].x - 1.3, h * 0.5, run + 2.9),
						v(path[2].x + 1.3, h * 0.5, run + 2.9),
						era,
					);
					for (x, s) in [(path[2].x, 1.), (path[5].x, -1.)] {
						let o = v(s * 1.5, 0., 0.);
						let (lo, hi) = if s > 0. { (path[1], path[2]) } else { (path[5], path[6]) };
						let _ = x;
						m.rail(lo + o, hi + o, 0.9, 0.2, era.wall, era.trim);
					}
				}
			});
		}
		WorksEnd::Basin(g) => {
			m.within(at.with_y(g), yaw_of(d), |m| {
				let h = deck - g;
				m.slab([-2.6, 2.6], [h, h + 1.], [-0.3, 0.], era.wall);
				m.fall(v(-1.2, h + 0.5, 0.6), 0.6, 1.6, 0.);
				m.q.cylinder(v(0., -0.6, 7.), 8., 2.6, era.trim);
				m.q.cylinder(v(0., 0.72, 7.), 7.4, 0.06, WATER);
				for k in 0..6 {
					let a = 0.3 + k as f32 * 0.5;
					m.cypress(v(a.cos() * 10., 0., 7. + a.sin() * 10.), 7.);
				}
			});
		}
	}
}
