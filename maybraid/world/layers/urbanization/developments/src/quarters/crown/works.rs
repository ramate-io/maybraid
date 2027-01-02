//! Public works owned by the settlement: contour streets, public stairs,
//! elevated galleries, the high crossing and the contour aqueduct.
//! Coordinates are local to the owning cell.
use super::*;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WayKind {
	/// Broad contour street on an embankment.
	Boulevard,
	Street,
	Lane,
	/// Public stair, stepped wherever it climbs.
	Stair,
	/// Elevated street carried on piers.
	Gallery,
	/// Paved square. `half_width` is its radius around the first point.
	Square,
}

/// One walkable way. `ground[i]` is the terrain height under `path[i]`.
#[derive(Debug, Clone, PartialEq)]
pub struct CrownWay {
	pub kind: WayKind,
	pub path: Vec<Vec3>,
	pub ground: Vec<f32>,
	pub half_width: f32,
	/// Parapets on the left and right of the direction of travel.
	pub rails: [bool; 2],
}

/// The layered crossing of a cut: a high footway, an aqueduct beside it,
/// a public stair beneath and a lower route along the floor of the cut.
/// Local X runs across the cut; the deck is at `deck`.
#[derive(Debug, Clone, PartialEq)]
pub struct CrownSpan {
	pub half_length: f32,
	pub deck: f32,
	/// Terrain under the crossing, sampled evenly from -half_length to +half_length.
	pub profile: Vec<f32>,
	/// Where the lower route passes beneath, and its height.
	pub under: Vec2,
	/// Side of the aqueduct, +1 or -1 in local Z.
	pub side: f32,
}

/// Everything one Connectivity cell carries.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CrownWorks {
	pub ways: Vec<CrownWay>,
	pub span: Option<CrownSpan>,
	/// Channel continuing from a span to its cistern, with ground below.
	pub channel: Vec<(Vec3, f32)>,
}

impl CrownWorks {
	pub fn shared(self) -> Arc<Self> {
		Arc::new(self)
	}

	pub fn build(&self, q: &mut Quarter) {
		for way in &self.ways {
			way.build(q);
		}
		if let Some(span) = &self.span {
			span.build(q);
		}
		for [(a, ga), (b, _)] in self.channel.array_windows().copied() {
			channel(q, a, b);
			let drop = a.y - ga;
			if drop > 1.5 {
				q.block(v(a.x, (a.y - 1.2 + ga - 2.) * 0.5, a.z), v(1.8, drop + 0.8, 1.8), IVORY);
			}
		}
	}

	/// Distance in plan from `p` to the nearest carried way.
	pub fn distance(&self, p: Vec2) -> f32 {
		let mut best = f32::INFINITY;
		for way in &self.ways {
			if let [only] = way.path.as_slice() {
				best = best.min((p.distance(only.xz()) - way.half_width).max(0.));
			}
			for [a, b] in way.path.array_windows() {
				best = best.min(segment_distance(p, a.xz(), b.xz()));
			}
		}
		if let Some(span) = &self.span {
			best = best.min(segment_distance(
				p,
				vec2(-span.half_length, 0.),
				vec2(span.half_length, 0.),
			));
		}
		best
	}
}

pub fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
	let d = b - a;
	let t = ((p - a).dot(d) / d.length_squared().max(1e-4)).clamp(0., 1.);
	p.distance(a + d * t)
}

impl CrownWay {
	/// Steepest grade along the way.
	pub fn grade(&self) -> f32 {
		self.path
			.array_windows()
			.map(|[a, b]| (b.y - a.y).abs() / a.xz().distance(b.xz()).max(0.01))
			.fold(0., f32::max)
	}

	fn build(&self, q: &mut Quarter) {
		let w = self.half_width;
		let low = self.path.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
		if !low.is_finite() {
			return;
		}
		q.lowest_floor = q.lowest_floor.min(low - 1.);
		if self.kind == WayKind::Square {
			let c = self.path[0];
			let depth = (c.y - self.ground[0]).max(0.) + 3.;
			q.cylinder(c - Vec3::Y * (depth * 0.5 + 0.3), w, depth, WALL);
			q.cylinder(c - Vec3::Y * 0.15, w, 0.3, PAVE);
			q.cylinder(c + Vec3::Y * 0.01, w * 0.55, 0.02, tessera(0x2c5a6a));
			q.cylinder(c + Vec3::Y * 0.02, w * 0.52, 0.02, PAVE);
			return;
		}
		let top = match self.kind {
			WayKind::Boulevard => PAVE,
			_ => FLAGS,
		};
		for (i, [a, b]) in self.path.array_windows().copied().enumerate() {
			let d = b - a;
			let run = d.xz().length();
			if run < 0.05 {
				continue;
			}
			let dir = d.with_y(0.) / run;
			let side = v(dir.z, 0., -dir.x);
			let (ga, gb) = (self.ground[i], self.ground[i + 1]);
			let fill = (a.y - ga).max(b.y - gb).max(0.);
			let grade = d.y.abs() / run;
			match self.kind {
				WayKind::Gallery => {
					incline(q, a - dir * 0.2, b + dir * 0.2, 2. * w, 0.6, COPE);
					for s in [-1., 1.] {
						parapet(q, a + side * s * (w - 0.16), b + side * s * (w - 0.16), false);
					}
					let n = (run / 10.).ceil().max(1.) as usize;
					for j in 0..n {
						let t = (j as f32 + 0.5) / n as f32;
						let p = a.lerp(b, t);
						let g = ga + (gb - ga) * t - 2.;
						let h = p.y - 0.6 - g;
						if h > 1. {
							q.section(p.with_y(g), dir.x.atan2(dir.z), |q| {
								q.block(Vec3::Y * h * 0.5, v(w * 1.3, h, 1.6), IVORY);
							});
						}
						if j + 1 < n && h > 5. {
							let bay = run / n as f32;
							let m = a.lerp(b, t + 0.5 / n as f32);
							let r = bay * 0.5 - 0.6;
							let rise = r.min(h - 1.);
							q.arc(
								m - Vec3::Y * (0.6 + rise),
								v(r + 0.4, rise, w * 1.1),
								Quat::from_rotation_y(dir.x.atan2(dir.z) + FRAC_PI_2),
								180,
								82,
								IVORY,
							);
						}
					}
					continue;
				}
				WayKind::Stair if grade > 0.12 => {
					flight(q, a, b, 2. * w, None, false);
					incline(
						q,
						a - Vec3::Y * 0.3,
						b - Vec3::Y * 0.3,
						2. * w - 0.06,
						fill + 2.,
						WALL,
					);
				}
				_ => {
					let ext = dir * (0.25 + w * 0.15);
					incline(q, a - ext, b + ext, 2. * w, 0.5, top);
					incline(
						q,
						a - ext - Vec3::Y * 0.45,
						b + ext - Vec3::Y * 0.45,
						2. * w - 0.08,
						fill + 2.5,
						WALL,
					);
				}
			}
			if self.kind == WayKind::Boulevard {
				for s in [-1., 1.] {
					let o = side * s * (w - 0.5) + Vec3::Y * 0.015;
					incline(q, a + o, b + o, 0.3, 0.03, tile(0x3a5a6a));
				}
			}
			for (j, s) in [1., -1.].into_iter().enumerate() {
				if self.rails[j] && fill > 1.2 {
					let o = side * s * (w - 0.16);
					parapet(q, a + o, b + o, false);
				}
			}
			// Round off bends.
			if i > 0 {
				let prev = (a - self.path[i - 1]).with_y(0.).normalize_or_zero();
				let rise = (a.y - self.path[i - 1].y).abs().max(d.y.abs());
				if prev.dot(dir) < 0.97 {
					let depth = fill + 3.;
					if rise > 0.2 {
						// On a climb, bridge the bend with a short pitched slab.
						let back = (a - self.path[i - 1]).normalize_or_zero() * w * 0.6;
						let on = d.normalize_or_zero() * w * 0.6;
						incline(
							q,
							a - back - Vec3::Y * 0.03,
							a + on - Vec3::Y * 0.03,
							2. * w,
							depth,
							top,
						);
					} else {
						q.cylinder(a - Vec3::Y * (depth * 0.5 + 0.01), w, depth, top);
					}
				}
			}
		}
		// Residents stroll the long level streets of the terraced quarters.
		let (a, b) = (self.path[0], self.path[self.path.len() - 1]);
		let len = a.distance(b);
		if w == 2.5 && len > 40. && self.grade() < 0.001 && q.court_walks.len() < 2 {
			let dir = (b - a) / len;
			q.court_walks.push(circuit(a + dir * 8., b - dir * 8., 1.));
		}
	}
}

fn channel(q: &mut Quarter, a: Vec3, b: Vec3) {
	let d = b - a;
	let run = d.xz().length();
	if run < 0.05 {
		return;
	}
	let side = v(d.z, 0., -d.x) / run;
	incline(q, a, b, 3.2, 1.2, IVORY);
	incline(q, a + Vec3::Y * 0.25, b + Vec3::Y * 0.25, 2., 0.25, WATER);
	for s in [-1., 1.] {
		let o = side * s * 1.3 + Vec3::Y * 0.7;
		incline(q, a + o, b + o, 0.6, 0.75, COPE);
		incline(
			q,
			a + side * s * 1.62 - Vec3::Y * 0.3,
			b + side * s * 1.62 - Vec3::Y * 0.3,
			0.08,
			0.3,
			TEAL,
		);
	}
}

impl CrownSpan {
	pub const WALK: f32 = 2.6;
	pub const OFFSET: f32 = 5.2;
	pub const LIFT: f32 = CrownBlock::CHANNEL;
	pub const BAY: f32 = 12.;
	pub const PIER: f32 = 1.1;
	pub const SOFFIT: f32 = 1.0;

	pub fn ground(&self, x: f32) -> f32 {
		let n = self.profile.len();
		if n < 2 {
			return self.profile.first().copied().unwrap_or(0.);
		}
		let u = ((x + self.half_length) / (2. * self.half_length)).clamp(0., 1.) * (n - 1) as f32;
		let i = (u as usize).min(n - 2);
		self.profile[i] + (self.profile[i + 1] - self.profile[i]) * (u - i as f32)
	}

	/// Pier stations. Bays are phased so the lower route passes mid-arch.
	pub fn piers(&self) -> Vec<f32> {
		let mut out = Vec::new();
		let first = ((-self.half_length - self.under.x) / Self::BAY).floor() as i32;
		let last = ((self.half_length - self.under.x) / Self::BAY).ceil() as i32;
		for i in first..=last {
			let x = self.under.x + (i as f32 + 0.5) * Self::BAY;
			if x.abs() < self.half_length - 2. && self.deck - self.ground(x) > 2.5 {
				out.push(x);
			}
		}
		out
	}

	/// Clear height above the lower route.
	pub fn clearance(&self) -> f32 {
		self.deck - Self::SOFFIT - self.under.y
	}

	/// The public stair. It leaves the lower route on the aqueduct side,
	/// passes beneath the deck in the next bay and climbs to the -X abutment.
	pub fn stair(&self) -> Vec<Vec3> {
		let near = self.side * (Self::OFFSET + 4.5);
		let far = -self.side * (Self::WALK + 3.4);
		let x = self.under.x - Self::BAY;
		let y0 = self.under.y;
		let y1 = y0 + ((self.deck - y0) * 0.3).min(4.);
		let foot = v(x - 1.5, y1, far);
		let avail = (foot.x + self.half_length - 6.).max(8.);
		let run = run_for(self.deck - y1).min(avail);
		vec![
			v(self.under.x, y0, near),
			v(x + 2., y0, near),
			v(x, y0, near),
			v(x, y0, near - self.side * 1.5),
			v(x, y1, far + self.side * 1.5),
			v(x, y1, far),
			foot,
			v(foot.x - run, self.deck, far),
			v(-self.half_length + 2.5, self.deck, far),
			v(-self.half_length + 2.5, self.deck, 0.),
		]
	}

	pub fn crossing(&self) -> [Vec3; 2] {
		[v(-self.half_length, self.deck, 0.), v(self.half_length, self.deck, 0.)]
	}

	fn build(&self, q: &mut Quarter) {
		let (l, y, w) = (self.half_length, self.deck, Self::WALK);
		let low = self.profile.iter().copied().fold(self.under.y, f32::min);
		q.lowest_floor = q.lowest_floor.min(low - 1.);
		let cz = self.side * Self::OFFSET;
		let cy = y + Self::LIFT;
		// Footway.
		cuboid(q, v(-l, y - 0.3, -w), v(l, y, w), PAVE);
		cuboid(q, v(-l, y - Self::SOFFIT, -w + 0.2), v(l, y - 0.3, w - 0.2), IVORY);
		let stair = self.stair();
		for s in [-1., 1.] {
			let z = s * (w - 0.16);
			let start = if s == -self.side { -l + 5. } else { -l };
			parapet(q, v(start, y, z), v(l, y, z), false);
		}
		// Aqueduct.
		channel(q, v(-l, cy, cz), v(l, cy, cz));
		let piers = self.piers();
		for (i, &x) in piers.iter().enumerate() {
			let g = self.ground(x).min(self.ground(x - 1.)).min(self.ground(x + 1.)) - 3.;
			cuboid(
				q,
				v(x - Self::PIER, g, -w + 0.3),
				v(x + Self::PIER, y - Self::SOFFIT, w - 0.3),
				IVORY,
			);
			cuboid(q, v(x - Self::PIER, g, cz - 1.5), v(x + Self::PIER, cy - 1.2, cz + 1.5), IVORY);
			cuboid(
				q,
				v(x - 1.4, y - Self::SOFFIT - 0.6, -w),
				v(x + 1.4, y - Self::SOFFIT, w),
				COPE,
			);
			// Tie between the two arcades.
			if y - g > 12. {
				cuboid(q, v(x - 0.6, y - 3., 0.), v(x + 0.6, y - 2., cz), IVORY);
			}
			q.section(v(x, y, self.side * (w - 0.16)), 0., |q| {
				q.block(Vec3::Y * 1.8, v(0.3, 3.6, 0.3), IRON);
				q.ball(Vec3::Y * 3.8, Vec3::splat(0.3), LAMP);
			});
			let Some(&nx) = piers.get(i + 1) else { continue };
			if (nx - x - Self::BAY).abs() > 0.1 {
				continue;
			}
			let m = (x + nx) * 0.5;
			let r = Self::BAY * 0.5 - Self::PIER + 0.5;
			let mut floor = self.ground(m);
			if (m - self.under.x).abs() < 1. {
				floor = floor.max(self.under.y);
			} else if (m - stair[3].x).abs() < 1. {
				floor = floor.max(stair[4].y);
			}
			for (top, z, depth) in [(y - Self::SOFFIT, 0., 2. * w - 0.6), (cy - 1.2, cz, 3.)] {
				let room = top - floor - 3.2;
				if room < 1.5 {
					continue;
				}
				let rise = r.min(room);
				q.arc(v(m, top - rise, z), v(r, rise, depth), Quat::IDENTITY, 180, 84, IVORY);
				for s in [-1., 1.] {
					q.arc(
						v(m, top - rise, z + s * depth * 0.5),
						v(r, rise, 0.12),
						Quat::IDENTITY,
						180,
						95,
						TEAL,
					);
					// Spandrels.
					cuboid(
						q,
						v(m + s * r * 0.62, top - rise * 0.45, z - depth * 0.45),
						v(m + s * (r + 0.4), top, z + depth * 0.45),
						IVORY,
					);
				}
				// A second tier in the deepest bays.
				if top - floor > 22. && z != 0. {
					let t2 = top - 13.;
					cuboid(q, v(x, t2, z - 1.4), v(nx, t2 + 1., z + 1.4), IVORY);
					q.arc(v(m, t2 - r, z), v(r, r, 2.6), Quat::IDENTITY, 180, 84, IVORY);
				}
			}
		}
		// Abutments.
		for s in [-1., 1.] {
			let x = s * (l - 3.);
			let g = self.ground(x).min(y - 2.) - 4.;
			cuboid(q, v(x - 3., g, -w), v(x + 3., y - 0.3, w), WALL);
			cuboid(q, v(x - 2., g, cz - 1.6), v(x + 2., cy - 1.2, cz + 1.6), WALL);
		}
		// Gate pylons at each end of the footway.
		for s in [-1., 1.] {
			let x = s * (l - 9.);
			for e in [-1., 1.] {
				q.block(v(x, y + 3., e * (w + 0.5)), v(1., 6., 1.), IVORY);
				q.cone(v(x, y + 7., e * (w + 0.5)), 0.8, 0.05, 2., COBALT);
			}
			q.block(v(x, y + 5.6, 0.), v(1., 0.8, 2. * w + 2.), COPE);
		}
		// Public stair beneath the deck.
		let sw = 3.;
		let pad = |q: &mut Quarter, a: Vec3, b: Vec3| {
			let lo = a.min(b) - v(sw * 0.5, 0., sw * 0.5);
			let hi = a.max(b) + v(sw * 0.5, 0., sw * 0.5);
			let g = self.ground(a.x).min(self.ground(b.x)).min(a.y) - 4.;
			cuboid(q, lo.with_y(g), hi, FLAGS);
		};
		pad(q, stair[0], stair[2]);
		flight(
			q,
			stair[3],
			stair[4],
			sw,
			Some(self.ground(stair[3].x).min(stair[3].y) - 4.),
			false,
		);
		for e in [-1., 1.] {
			let o = Vec3::X * e * (sw * 0.5 + 0.1);
			parapet(q, stair[3] + o, stair[4] + o, false);
		}
		pad(q, stair[5], stair[5]);
		let (foot, head, turn) = (stair[5] - Vec3::X * 1.5, stair[7], stair[8]);
		let run = foot.x - head.x;
		let legs = (run / 14.).ceil().max(1.) as usize;
		for i in 0..legs {
			let a = foot.lerp(head, i as f32 / legs as f32);
			let b = foot.lerp(head, (i + 1) as f32 / legs as f32);
			flight(q, a, b, sw, None, false);
			for e in [-1., 1.] {
				let o = Vec3::Z * e * (sw * 0.5 + 0.1);
				parapet(q, a + o, b + o, false);
			}
			let g = self.ground(b.x) - 3.;
			if b.y - g > 1. {
				cuboid(q, v(b.x - 0.5, g, b.z - 1.2), v(b.x + 0.5, b.y - 0.5, b.z + 1.2), WALL);
			}
		}
		cuboid(q, v(-l, y - 0.4, head.z - sw * 0.5), v(head.x, y, head.z + sw * 0.5), FLAGS);
		// Carry the level walk to the abutment on piers.
		let mut px = head.x - Self::BAY;
		while px > -l + 8. {
			let g = self.ground(px) - 3.;
			if y - g > 1. {
				cuboid(q, v(px - 0.5, g, head.z - 1.2), v(px + 0.5, y - 0.4, head.z + 1.2), WALL);
			}
			px -= Self::BAY;
		}
		cuboid(q, v(-l, y - 0.4, -self.side * w), v(turn.x + 2.5, y, head.z), FLAGS);
		let g = self.ground(-l + 2.) - 4.;
		cuboid(
			q,
			v(-l, g.min(y - 1.), -self.side * w),
			v(-l + 5., y - 0.4, head.z - self.side * 1.5),
			WALL,
		);
		let outer = head.z - self.side * (sw * 0.5 + 0.1);
		parapet(q, v(-l, y, outer), v(head.x, y, outer), false);
		if head.x > -l + 5.5 {
			let inner = head.z + self.side * (sw * 0.5 + 0.1);
			parapet(q, v(-l + 5., y, inner), v(head.x, y, inner), false);
		}
		q.court_walks.push(circuit(v(-l * 0.5, y, 0.), v(l * 0.5, y, 0.), 0.9));
	}
}
