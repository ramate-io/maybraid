//! Shared water infrastructure owned by the settlement: impounded
//! reaches with their quays and locks, bridge spans and the raised feeder.
//! Coordinates are local to the owning cell.
use super::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Waterworks {
	Pound(Pound),
	Span(Span),
	Feeder(Feeder),
	/// Several small pieces sharing one streaming owner.
	Group(Vec<Waterworks>),
	/// A paved apron: center, yaw, half extents.
	Apron {
		at: Vec3,
		yaw: f32,
		half: Vec2,
	},
	/// Open channel between two points at water level.
	Race {
		path: Vec<Vec3>,
		half: f32,
		lip: f32,
	},
	/// One graded street leg.
	Road {
		a: Vec3,
		b: Vec3,
		half: f32,
	},
	/// Straight flight from `low` up to `high`.
	Steps {
		low: Vec3,
		high: Vec3,
		half: f32,
	},
	/// Wheel house and raised race feeding a spillway lip.
	HeadRace {
		from: Vec3,
		to: Vec3,
		ground: f32,
		source: f32,
	},
}

impl Waterworks {
	pub fn build(&self, q: &mut Quarter) {
		match self {
			Self::Pound(p) => p.build(q),
			Self::Span(s) => s.build(q),
			Self::Feeder(f) => f.build(q),
			Self::Group(all) => all.iter().for_each(|w| w.build(q)),
			Self::Apron { at, yaw, half } => {
				q.lowest_floor = q.lowest_floor.min(at.y - 1.);
				q.section(*at, *yaw, |q| {
					q.block(v(0., -4., 0.), v(2. * half.x, 8., 2. * half.y), FLAGS);
				});
			}
			Self::Race { path, half, lip } => race(q, path, *half, *lip),
			Self::Road { a, b, half } => q.pave_avenue(&[*a, *b], *half),
			Self::Steps { low, high, half } => {
				q.lowest_floor = q.lowest_floor.min(low.y - 1.);
				let rise = high.y - low.y;
				let len = low.xz().distance(high.xz());
				let n = steps(rise);
				q.section(*low, heading(*low, *high), |q| {
					let t = len / n as f32;
					for i in 0..n {
						let top = rise * (i + 1) as f32 / n as f32;
						slab(
							q,
							v(-half, -1., i as f32 * t),
							v(*half, top, (i + 1) as f32 * t),
							ASHLAR,
						);
					}
				});
			}
			Self::HeadRace { from, to, ground, source } => {
				head_race(q, *from, *to, *ground, *source)
			}
		}
	}

	/// Horizontal reach of the piece around the cell origin.
	pub fn extent(&self) -> f32 {
		match self {
			Self::Pound(p) => p.a.xz().length().max(p.b.xz().length()) + p.half,
			Self::Span(s) => s.a.xz().length().max(s.b.xz().length()),
			Self::Feeder(f) => f.path.iter().map(|p| p.xz().length()).fold(0., f32::max),
			Self::Group(all) => all.iter().map(Self::extent).fold(0., f32::max),
			Self::Apron { at, half, .. } => at.xz().length() + half.length(),
			Self::Race { path, .. } => path.iter().map(|p| p.xz().length()).fold(0., f32::max),
			Self::Road { a: low, b: high, .. } | Self::Steps { low, high, .. } => {
				low.xz().length().max(high.xz().length())
			}
			Self::HeadRace { from, to, .. } => from.xz().length().max(to.xz().length()),
		}
	}

	/// Walkable routes that this piece alone supports.
	pub fn routes(&self) -> Vec<Vec<Vec3>> {
		match self {
			Self::Pound(p) => p.routes(),
			Self::Span(s) => vec![s.route()],
			Self::Feeder(f) => f.routes(),
			Self::Group(all) => all.iter().flat_map(Self::routes).collect(),
			_ => vec![],
		}
	}
}

/// Depth of masonry below the waterline and of the canal bed.
const FOOT: f32 = 7.;
const BED: f32 = 2.4;

fn heading(a: Vec3, b: Vec3) -> f32 {
	(b.x - a.x).atan2(b.z - a.z)
}

/// One level reach of canal from `a` to `b`, both at water level.
/// Quays run along either bank at `freeboard` above the water.
#[derive(Clone, Debug, PartialEq)]
pub struct Pound {
	pub a: Vec3,
	pub b: Vec3,
	pub half: f32,
	pub freeboard: f32,
	/// Quay width on the local -X and +X banks. Zero leaves the bank open.
	pub quays: [f32; 2],
	/// Intervals along the reach, per bank, where the quay edge stays clear
	/// of moorings and lamps (bridge landings, inlets).
	pub clear: [Vec<(f32, f32)>; 2],
	/// Intervals per bank where a bare wall replaces the quay.
	pub gaps: [Vec<(f32, f32)>; 2],
	/// Drop to the next reach at `b`. Positive values build a lock.
	pub fall: f32,
	/// Depth of the end quay closing each end; zero leaves it open.
	pub caps: [f32; 2],
	/// Openings (lateral intervals) left in each end quay.
	pub mouths: [Vec<(f32, f32)>; 2],
	/// Intervals per bank where the bank is open to a side channel.
	pub inlets: [Vec<(f32, f32)>; 2],
	/// Extend the water past each end to close bends.
	pub overlap: f32,
	/// Rise from the incoming river at `a`. Positive values build a wheel
	/// house that lifts river water over the head wall.
	pub lift: f32,
	pub seed: u32,
}

fn intervals(len: f32, gaps: &[(f32, f32)]) -> Vec<(f32, f32)> {
	let mut gaps = gaps.to_vec();
	gaps.sort_by(|p, q| p.0.total_cmp(&q.0));
	let mut out = vec![];
	let mut at = 0.;
	for (g0, g1) in gaps {
		if g0 > at + 0.3 {
			out.push((at, g0.min(len)));
		}
		at = at.max(g1);
	}
	if len > at + 0.3 {
		out.push((at, len));
	}
	out
}

impl Pound {
	pub fn new(a: Vec3, b: Vec3, half: f32, freeboard: f32, quays: [f32; 2], seed: u32) -> Self {
		Self {
			a,
			b,
			half,
			freeboard,
			quays,
			clear: Default::default(),
			gaps: Default::default(),
			fall: 0.,
			caps: [0.; 2],
			mouths: Default::default(),
			inlets: Default::default(),
			overlap: 0.,
			lift: 0.,
			seed,
		}
	}

	fn len(&self) -> f32 {
		self.a.xz().distance(self.b.xz())
	}

	fn world(&self, p: Vec3) -> Vec3 {
		self.a + Quat::from_rotation_y(heading(self.a, self.b)) * p
	}

	/// Length of the stepped descent that ends each quay before a lock.
	pub fn descent(fall: f32) -> f32 {
		if fall > 0.05 {
			run(fall) + 1.
		} else {
			0.
		}
	}

	fn routes(&self) -> Vec<Vec<Vec3>> {
		let len = self.len();
		let mut out = vec![];
		for (i, s) in [-1., 1.].into_iter().enumerate() {
			if self.quays[i] <= 0. {
				continue;
			}
			let x = s * (self.half + self.quays[i] * 0.5 + 0.3);
			let holes: Vec<_> = self.gaps[i].iter().chain(&self.inlets[i]).copied().collect();
			for (z0, z1) in intervals(len, &holes) {
				let y = self.freeboard;
				if self.fall > 0.05 && z1 >= len - 0.01 {
					let r = run(self.fall);
					out.push(vec![
						self.world(v(x, y, z0 + 0.3)),
						self.world(v(x, y, len - r - 0.5)),
						self.world(v(x, y - self.fall, len - 0.5)),
						self.world(v(x, y - self.fall, len - 0.2)),
					]);
				} else {
					out.push(vec![self.world(v(x, y, z0 + 0.3)), self.world(v(x, y, z1 - 0.3))]);
				}
			}
		}
		out
	}

	fn build(&self, q: &mut Quarter) {
		let len = self.len();
		let h = SeededHash::new(self.seed);
		let (w, y) = (self.half, self.freeboard);
		q.lowest_floor = q.lowest_floor.min(self.a.y - self.fall.max(0.) - 1.);
		let lock = self.fall > 0.05;
		q.section(self.a, heading(self.a, self.b), |q| {
			let o0 = if self.caps[0] > 0. { 0. } else { self.overlap };
			let o1 = if self.caps[1] > 0. || lock { 0. } else { self.overlap };
			slab(q, v(-w, -BED - 2., -o0), v(w, -BED, len + o1), BASALT);
			slab(q, v(-w, -BED, -o0), v(w, 0., len + o1), WATER);
			for i in 0..2 {
				let depth = self.caps[i];
				if depth <= 0. {
					continue;
				}
				let (z0, z1) = if i == 0 { (-depth, 0.) } else { (len, len + depth) };
				let (l, r) = (-w - self.quays[0].max(1.), w + self.quays[1].max(1.));
				let holes: Vec<_> =
					self.mouths[i].iter().map(|&(m0, m1)| (m0 - l, m1 - l)).collect();
				for (x0, x1) in intervals(r - l, &holes) {
					slab(q, v(l + x0, -FOOT, z0), v(l + x1, y - 0.3, z1), QUAYSTONE);
					slab(q, v(l + x0, y - 0.3, z0), v(l + x1, y, z1), FLAGS);
				}
			}
			for (i, s) in [-1., 1.].into_iter().enumerate() {
				let width = self.quays[i];
				if width <= 0. {
					for (z0, z1) in intervals(len, &self.inlets[i]) {
						slab(q, v(s * w, -FOOT, z0), v(s * (w + 1.), y, z1), QUAYSTONE);
					}
					continue;
				}
				for &(z0, z1) in &self.gaps[i] {
					slab(q, v(s * w, -FOOT, z0), v(s * (w + 0.6), y - 0.05, z1), QUAYSTONE);
				}
				let (x0, x1) = (s * w, s * (w + width));
				let holes: Vec<_> = self.gaps[i].iter().chain(&self.inlets[i]).copied().collect();
				for (z0, z1) in intervals(len, &holes) {
					let stepped = lock && z1 >= len - 0.01;
					let r = if stepped { run(self.fall) } else { 0. };
					let end = if stepped {
						len - r - 0.5
					} else {
						z1 + if z1 >= len - 0.01 { o1 } else { 0. }
					};
					let start = z0 - if z0 <= 0.01 { o0 } else { 0. };
					slab(q, v(x0, -FOOT, start), v(x1, y - 0.3, end), QUAYSTONE);
					slab(q, v(x0, y - 0.3, start), v(x1, y, end), FLAGS);
					slab(
						q,
						v(x0 - s * 0.08, y - 0.32, start),
						v(x0 + s * 0.5, y + 0.01, end),
						COPING,
					);
					slab(
						q,
						v(x0 - s * 0.03, -0.2, start),
						v(x0 + s * 0.1, 0.25, end),
						basalt(0x3d4a40),
					);
					if stepped {
						let mid = s * (w + width * 0.5);
						flight(
							q,
							v(mid, y - self.fall, len - 0.5),
							PI,
							width,
							self.fall,
							true,
							ASHLAR,
						);
						slab(
							q,
							v(x0, -FOOT - self.fall, end),
							v(x1, y - self.fall, len),
							QUAYSTONE,
						);
					}
					let blocked = |z: f32, m: f32| {
						z < z0 + m
							|| z > end - m || self.clear[i]
							.iter()
							.any(|&(c0, c1)| z > c0 - m && z < c1 + m)
					};
					let mut z = z0 + 4.;
					let mut k = 0u32;
					while z < end - 3. {
						let key = 50 * i as u32 + k * 7 + (z0 as u32);
						if !blocked(z, 2.) {
							if k % 3 == 1 {
								lamp_post(q, v(x0 + s * 0.45, y, z));
							} else {
								bollard(q, v(x0 + s * 0.3, y, z));
							}
						}
						if k % 4 == 2
							&& w >= 7. && h.unit(key) < 0.6
							&& !blocked(z, 8.) && !blocked(z + 6., 3.)
							&& !blocked(z - 6., 3.)
						{
							let bl = 10. + h.unit(key + 1) * 4.;
							barge(
								q,
								v(s * (w - 2.1), -0.2, z),
								if h.unit(key + 2) < 0.5 { 0. } else { PI },
								bl,
								SeededHash::new(salt(self.seed, key)),
								false,
							);
						}
						z += 9.;
						k += 1;
					}
				}
			}
			if lock {
				self.lock(q);
			}
			if self.lift > 0.3 && self.caps[0] > 0. {
				self.lift_house(q);
			}
		});
		// One household on the longest clear quay.
		for (i, s) in [-1., 1.].into_iter().enumerate() {
			if self.quays[i] < 3.5 {
				continue;
			}
			let x = s * (w + self.quays[i] * 0.5 + 0.4);
			let holes: Vec<_> = self.gaps[i].iter().chain(&self.inlets[i]).copied().collect();
			if let Some((z0, z1)) = intervals(len, &holes).into_iter().find(|(a, b)| b - a > 40.) {
				let z1 = (z1 - Self::descent(self.fall) - 4.).min(z0 + 50.);
				if z1 - z0 > 24. {
					q.court_walks.push(circuit(
						self.world(v(x, y, z0 + 4.)),
						self.world(v(x, y, z1)),
						0.6,
					));
					break;
				}
			}
		}
	}

	/// Norias on the upstream face of the head wall feed the summit pound
	/// through a trough carried over the end quay.
	fn lift_house(&self, q: &mut Quarter) {
		let y = self.freeboard;
		let face = -self.caps[0];
		let r = (self.lift * 0.5 + 2.).clamp(3., 5.);
		let top = y + 3.6;
		for s in [-1., 1.] {
			wheel(q, v(s * 3.2, -self.lift + r - 0.6, face - r - 0.4), r);
			slab(
				q,
				v(s * 2.2 - 0.4, -FOOT - self.lift, face - r - 1.),
				v(s * 2.2 + 0.4, top, face - r + 0.2),
				BRICK,
			);
			slab(q, v(s * 1.6 - 0.4, -FOOT, 0.), v(s * 1.6 + 0.4, top, 1.2), BRICK);
		}
		slab(q, v(-1.4, top, face - r - 1.), v(1.4, top + 0.4, 2.5), BRICK);
		slab(q, v(-1., top + 0.4, face - r - 1.), v(1., top + 0.8, 2.5), WATER);
		for s in [-1., 1.] {
			slab(q, v(s * 1., top + 0.4, face - r - 1.), v(s * 1.4, top + 1.1, 2.5), VERDIGRIS);
		}
		slab(q, v(-1., 0., 2.5), v(1., top + 0.8, 2.8), SPILL);
		slab(q, v(-2.6, top + 2.4, face - r - 1.6), v(2.6, top + 2.8, face - r + 0.8), COPING);
		q.cone(v(0., top + 4.6, face - r - 0.4), 3.4, 0.2, 3.6, VERDIGRIS);
		for s in [-1., 1.] {
			slab(
				q,
				v(s * 2.2 - 0.3, top, face - r - 0.7),
				v(s * 2.2 + 0.3, top + 2.4, face - r - 0.1),
				BRICK,
			);
		}
	}

	/// Mitre gates hold the upper pound. A side weir spills the surplus.
	fn lock(&self, q: &mut Quarter) {
		let (w, y, len, fall) = (self.half, self.freeboard, self.len(), self.fall);
		let chamber = (w * 0.45).clamp(3., 5.);
		let z = len - 1.2;
		// Masonry shoulders either side of the chamber.
		for s in [-1., 1.] {
			slab(q, v(s * chamber, -4. - fall, z - 1.5), v(s * w, y, len), QUAYSTONE);
			slab(q, v(s * chamber, y, z - 1.6), v(s * w, y + 0.02, len), COPING);
			// Spill notch on the shoulder face.
			let sw = w - chamber;
			if sw > 2. {
				let m = s * (chamber + sw * 0.5);
				slab(q, v(m - sw * 0.3, -fall - 0.2, len), v(m + sw * 0.3, 0.1, len + 0.25), SPILL);
				slab(q, v(m - sw * 0.3, -0.05, z - 1.6), v(m + sw * 0.3, y + 0.04, len), WATER);
				slab(
					q,
					v(m - sw * 0.35, -fall - 0.1, len),
					v(m + sw * 0.35, -fall + 0.08, len + 2.5),
					glaze(0xa9cfc8),
				);
			}
			// Gate leaf and balance beam.
			let hinge = v(s * chamber, 0., z);
			let tip = v(0., 0., z - chamber * 0.35);
			let d = tip - hinge;
			let yaw = d.x.atan2(d.z);
			let gh = fall + 2.6 + y * 0.6;
			q.rot(
				hinge.midpoint(tip).with_y(y * 0.6 - gh * 0.5),
				v(0.4, gh, d.length()),
				Quat::from_rotation_y(yaw),
				OAK,
			);
			q.beam(tip.with_y(y + 0.5), (hinge - d * 0.9).with_y(y + 0.9), 0.35, wood(0x3e2a22));
			q.block(hinge.with_y(y * 0.5), v(0.6, y + 1.4, 0.6), IRON);
			q.cylinder((hinge - d * 0.5).with_y(y + 0.6), 0.2, 1.2, COPPER);
		}
		slab(q, v(-chamber, -4. - fall, z), v(chamber, -1.5, len), BASALT);
		slab(q, v(-chamber, -fall - 0.3, z + 0.3), v(chamber, -fall, len + 0.1), DEEP);
		// Gantry over the chamber.
		let top = y + 6.;
		for s in [-1., 1.] {
			q.block(v(s * (chamber + 0.8), y + 3., z - 0.6), v(1.2, 6., 1.4), BRICK);
			q.cone(v(s * (chamber + 0.8), top + 1.2, z - 0.6), 1.1, 0.1, 2.4, VERDIGRIS);
		}
		q.block(v(0., top - 0.4, z - 0.6), v(2. * chamber + 1.6, 0.6, 0.8), IRON);
		q.torus(v(0., top - 1.6, z - 0.6), 0.9, 0.1, Quat::from_rotation_x(FRAC_PI_2), COPPER);
		q.ball(v(0., top - 1.6, z - 0.6), Vec3::splat(0.3), LAMP);
	}
}

fn race(q: &mut Quarter, path: &[Vec3], half: f32, lip: f32) {
	for [a, b] in path.array_windows() {
		q.lowest_floor = q.lowest_floor.min(a.y.min(b.y) - 1.);
		let len = a.xz().distance(b.xz());
		if len < 0.1 {
			continue;
		}
		q.section(*a, heading(*a, *b), |q| {
			let drop = a.y - b.y;
			let n = if drop.abs() > 0.05 { (drop.abs() / 0.4).ceil() as usize } else { 1 };
			for i in 0..n {
				let (z0, z1) = (len * i as f32 / n as f32, len * (i + 1) as f32 / n as f32);
				let y = -drop * i as f32 / n as f32;
				slab(q, v(-half, y - 1.5, z0), v(half, y, z1 + 0.05), WATER);
				for s in [-1., 1.] {
					slab(
						q,
						v(s * half, y - 2., z0),
						v(s * (half + 0.4), y + lip, z1 + 0.05),
						VERDIGRIS,
					);
				}
				if n > 1 {
					let next = -drop * (i + 1) as f32 / n as f32;
					slab(
						q,
						v(-half, next.min(y), z1 - 0.05),
						v(half, next.max(y), z1 + 0.1),
						SPILL,
					);
				}
			}
		});
	}
}

fn wheel(q: &mut Quarter, hub: Vec3, r: f32) {
	let turn = Quat::from_rotation_z(FRAC_PI_2);
	for e in [-0.5, 0.5] {
		q.torus(hub + Vec3::X * e, r, 0.14, turn, OAK);
		q.torus(hub + Vec3::X * e, r * 0.6, 0.08, turn, COPPER);
	}
	for k in 0..20 {
		let ang = k as f32 * TAU / 20.;
		let d = v(0., ang.cos(), ang.sin());
		q.rot(hub + d * r, v(1.3, 0.14, 0.8), Quat::from_rotation_x(ang), CEDAR);
		if k % 2 == 0 {
			q.beam(hub, hub + d * r, 0.14, OAK);
		}
	}
	q.beam(hub - Vec3::X, hub + Vec3::X, 0.45, IRON);
}

/// A noria lifts forebay water into a slate trough carried on piers to
/// the head of the weir.
fn head_race(q: &mut Quarter, from: Vec3, to: Vec3, ground: f32, source: f32) {
	let len = from.xz().distance(to.xz());
	let g = ground - from.y;
	let src = source - from.y;
	let slate = Finish::Slate.tint(0x474054);
	q.lowest_floor = q.lowest_floor.min(ground - 1.);
	q.section(from, heading(from, to), |q| {
		let hw = 1.9;
		// Intake culvert and wheel pit.
		slab(q, v(-hw - 3., -0.0 + g, -5.), v(hw + 3., g + 0.12, 6.), WATER);
		for s in [-1., 1.] {
			slab(q, v(s * (hw + 3.), g, -5.), v(s * (hw + 3.4), g + 0.5, 6.4), BASALT);
			wheel(q, v(s * (hw + 1.3), (g + src) * 0.5 + 4.2, 0.5), 4.6);
		}
		slab(q, v(-hw - 3.4, g, 6.), v(hw + 3.4, g + 0.5, 6.4), BASALT);
		let n = (len / 8.).ceil().max(1.) as usize;
		for i in 0..=n {
			let z = 2. + (len - 4.) * i as f32 / n as f32;
			slab(q, v(-1.2, g, z - 0.8), v(1.2, -1., z + 0.8), slate);
			slab(q, v(-1.4, -1.6, z - 1.), v(1.4, -1.3, z + 1.), COPPER);
		}
		slab(q, v(-hw - 0.4, -1., 0.), v(hw + 0.4, -0.5, len), slate);
		slab(q, v(-hw, -0.5, 0.), v(hw, -0.1, len), WATER);
		for s in [-1., 1.] {
			slab(q, v(s * hw, -0.5, 0.), v(s * (hw + 0.4), 0.3, len), slate);
			slab(q, v(s * hw, 0.3, 0.), v(s * (hw + 0.45), 0.4, len), COPPER);
		}
		slab(q, v(-hw, -0.5, -0.4), v(hw, 0.3, 0.), slate);
	});
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanKind {
	/// Low stone arches.
	Stone,
	/// Timber footbridge.
	Timber,
	/// Broad deck carrying shops on both sides under a shared roof.
	Inhabited,
}

/// A bridge from bank `a` to bank `b`. The level deck stands `rise`
/// above the banks and is reached by steps at both ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
	pub a: Vec3,
	pub b: Vec3,
	pub rise: f32,
	/// Half width of the through route.
	pub lane: f32,
	/// Depth reserved for shops on each side of the lane.
	pub shops: f32,
	/// Water level relative to `a`.
	pub water: f32,
	pub kind: SpanKind,
	pub seed: u32,
}

impl Span {
	/// Length of each approach stair.
	pub fn approach(rise: f32) -> f32 {
		if rise > 0.05 {
			run(rise)
		} else {
			0.
		}
	}

	/// Kerb between the through lane and the shop fronts.
	pub const KERB: f32 = 0.8;

	pub fn half_width(&self) -> f32 {
		if self.shops > 0. {
			self.lane + Self::KERB + self.shops + 0.3
		} else {
			self.lane
		}
	}

	fn route(&self) -> Vec<Vec3> {
		let len = self.a.xz().distance(self.b.xz());
		let r = Self::approach(self.rise);
		let t = Quat::from_rotation_y(heading(self.a, self.b));
		[
			v(0., 0., -0.4),
			v(0., 0., 0.),
			v(0., self.rise, r),
			v(0., self.rise, len - r),
			v(0., 0., len),
			v(0., 0., len + 0.4),
		]
		.map(|p| self.a + t * p)
		.to_vec()
	}

	fn build(&self, q: &mut Quarter) {
		let len = self.a.xz().distance(self.b.xz());
		let r = Self::approach(self.rise);
		let (y, hw) = (self.rise, self.half_width());
		let h = SeededHash::new(self.seed);
		q.lowest_floor = q.lowest_floor.min(self.a.y - 1.);
		let timber = self.kind == SpanKind::Timber;
		let deck = if timber { CEDAR } else { FLAGS };
		let body = if timber { OAK } else { ASHLAR };
		q.section(self.a, heading(self.a, self.b), |q| {
			let (z0, z1) = (r, len - r);
			slab(q, v(-hw, y - 0.6, z0), v(hw, y, z1), deck);
			if r > 0. {
				let sw = if self.shops > 0. { self.lane } else { hw };
				flight(q, Vec3::ZERO, 0., 2. * sw, y, true, body);
				flight(q, v(0., 0., len), PI, 2. * sw, y, true, body);
				for s in [-1., 1.] {
					for (za, zb, ya, yb) in [(0., z0, 0., y), (len, z1, 0., y)] {
						let x = s * (sw + 0.15);
						q.beam(
							v(x, ya + 0.9, za),
							v(x, yb + 0.9, zb),
							0.3,
							if timber { OAK } else { COPING },
						);
						slab(q, v(x - 0.15, -0.5, za), v(x + 0.15, 0.6, zb), body);
					}
					if self.shops > 0. {
						for z in [z0 + 0.1, z1 - 0.1] {
							rail(q, v(s * (sw + 0.3), y, z), v(s * hw, y, z), COPPER);
						}
					}
				}
			}
			// Piers and arches.
			let span = z1 - z0;
			let bays = (span / if timber { 6. } else { 11. }).round().max(1.) as usize;
			let bay = span / bays as f32;
			let bed = self.water - 3.;
			let soffit = y - 0.6;
			for i in 0..=bays {
				let z = z0 + bay * i as f32;
				if timber {
					for s in [-1., 1.] {
						slab(
							q,
							v(s * (hw - 0.3) - 0.18, bed, z - 0.18),
							v(s * (hw - 0.3) + 0.18, soffit, z + 0.18),
							OAK,
						);
					}
				} else {
					let t = if i == 0 || i == bays { 1.0 } else { 0.9 };
					slab(q, v(-hw, bed, z - t), v(hw, soffit, z + t), body);
					if i > 0 && i < bays {
						for s in [-1., 1.] {
							q.rot(
								v(s * hw, (bed + self.water + 1.) * 0.5, z),
								v(1.3, self.water + 1. - bed, 1.3),
								Quat::from_rotation_y(PI * 0.25),
								QUAYSTONE,
							);
						}
					}
				}
				if i < bays && !timber {
					let clear = bay - 1.8;
					let arch = (clear * 0.5).min(soffit - self.water - 0.2).max(0.6);
					let spring = soffit - arch;
					let m = z + bay * 0.5;
					let turn = Quat::from_rotation_y(FRAC_PI_2);
					q.arc(
						v(0., spring, m),
						v(clear * 0.5 + 0.5, arch + 0.4, 2. * hw - 0.1),
						turn,
						180,
						86,
						body,
					);
					for s in [-1., 1.] {
						q.arc(
							v(s * hw, spring, m),
							v(clear * 0.5 + 0.55, arch + 0.45, 0.2),
							turn,
							180,
							88,
							COPING,
						);
						// Spandrels.
						for e in [-1., 1.] {
							for k in 0..3 {
								let f = k as f32 / 3.;
								let zz = m + e * clear * 0.5 * (1. - f * 0.3 - 0.05);
								let low =
									spring + arch * (1. - (1. - f * 0.3).powi(2)).max(0.).sqrt();
								slab(
									q,
									v(s * hw - 0.2, low.min(soffit - 0.1), zz - clear * 0.03),
									v(s * hw + 0.0, soffit, zz + clear * 0.03),
									body,
								);
							}
						}
					}
				}
			}
			for s in [-1., 1.] {
				let x = s * (hw - 0.15);
				if self.shops > 0. || timber {
					rail(q, v(x, y, z0), v(x, y, z1), CEDAR);
				} else {
					slab(q, v(x - 0.18, y, z0), v(x + 0.18, y + 0.9, z1), body);
					slab(q, v(x - 0.25, y + 0.9, z0), v(x + 0.25, y + 1.02, z1), COPING);
				}
				if self.kind == SpanKind::Stone {
					for z in [z0 + 0.4, z1 - 0.4] {
						q.section(v(x, y + 1., z), 0., |q| {
							q.cylinder(v(0., 1.2, 0.), 0.08, 2.4, IRON);
							q.block(v(0., 2.6, 0.), v(0.34, 0.5, 0.34), LAMP);
							q.cone(v(0., 2.98, 0.), 0.36, 0.06, 0.26, VERDIGRIS);
						});
					}
				}
			}
			if self.kind == SpanKind::Inhabited {
				// One roof over the through route, carried on the deck.
				let top = y + 9.6;
				let cover = glaze(pick(h, 3, &[0x2c6a66, 0x9c4a32, 0x3b4658]));
				q.arc(
					v(0., top, len * 0.5),
					v(self.lane + 0.6, 2.2, span),
					Quat::IDENTITY,
					180,
					92,
					cover,
				);
				let n = (span / 6.).round().max(1.) as usize;
				for i in 0..=n {
					let z = z0 + 0.3 + (span - 0.6) * i as f32 / n as f32;
					q.arc(
						v(0., top, z),
						v(self.lane + 0.7, 2.3, 0.3),
						Quat::IDENTITY,
						180,
						90,
						COPPER,
					);
					q.block(v(0., top, z), v(2. * self.lane + 0.4, 0.25, 0.25), OAK);
					if i < n {
						q.block(
							v(0., top - 1.5, z + span / n as f32 * 0.5),
							v(0.04, 3.4, 0.04),
							IRON,
						);
						q.ball(
							v(0., top - 3.4, z + span / n as f32 * 0.5),
							v(0.35, 0.45, 0.35),
							LAMP,
						);
					}
					if i == 0 || i == n {
						for s in [-1., 1.] {
							slab(
								q,
								v(s * (self.lane + 0.3) - 0.3, y, z - 0.3),
								v(s * (self.lane + 0.3) + 0.3, top, z + 0.3),
								BRICK,
							);
						}
					}
				}
				for s in [-1., 1.] {
					slab(
						q,
						v(s * (self.lane + 0.3) - 0.2, top - 0.4, z0),
						v(s * (self.lane + 0.3) + 0.2, top, z1),
						OAK,
					);
				}
			}
		});
		if self.kind == SpanKind::Inhabited && len - 2. * r > 16. {
			let t = Quat::from_rotation_y(heading(self.a, self.b));
			q.court_walks.push(circuit(
				self.a + t * v(0., y, r + 2.),
				self.a + t * v(0., y, len - r - 2.),
				1.,
			));
		}
	}
}

/// A raised feeder channel on arches. `path` follows the channel's water
/// surface from inlet to outlet. The towpath runs beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Feeder {
	/// Water surface along the channel, falling gently downstream.
	pub path: Vec<Vec3>,
	/// Ground level under each path point.
	pub ground: Vec<f32>,
	/// Optional terrace edge: distance along the path where the ground
	/// changes from the first level to the last.
	pub terrace: Option<f32>,
	/// Side of the towpath: -1 or +1 in the channel frame.
	pub side: f32,
	pub seed: u32,
	/// Height of the receiving basin's water at the outlet.
	pub outlet: f32,
	/// Height of the source water at the inlet.
	pub inlet: f32,
	/// Distances along the path kept free of piers for crossing streets.
	pub crossings: Vec<f32>,
}

impl Feeder {
	pub const HALF: f32 = 1.4;
	pub const WALK: f32 = 2.4;
	pub const BAY: f32 = 12.;

	pub fn length(&self) -> f32 {
		self.path.array_windows().map(|[a, b]| a.xz().distance(b.xz())).sum()
	}

	/// Total fall of the channel from inlet to outlet lip.
	pub fn fall(&self) -> f32 {
		match (self.path.first(), self.path.last()) {
			(Some(a), Some(b)) => a.y - b.y,
			_ => 0.,
		}
	}

	fn walk_x(&self) -> f32 {
		self.side * (Self::HALF + 0.4 + Self::WALK * 0.5)
	}

	/// Deck level of the towpath beside a water point.
	fn deck(p: Vec3) -> f32 {
		p.y + 0.3
	}

	fn frame(&self, i: usize) -> (Vec3, Quat, f32) {
		let (a, b) = (self.path[i], self.path[i + 1]);
		(a, Quat::from_rotation_y(heading(a, b)), a.xz().distance(b.xz()))
	}

	const LANDING: f32 = 3.;
	/// Horizontal reach of the outfall cascade.
	pub const CASCADE: f32 = 9.;
	/// Length of the flume that carries the outfall over the quay.
	pub const FLUME: f32 = 9.;

	fn stair_x(&self) -> f32 {
		self.side * (Self::HALF + 0.4 + Self::WALK + 1.3)
	}

	/// A stair beside each end climbs outward along the towpath to a
	/// landing. Returns (foot, head) in cell coordinates.
	pub fn stairs(&self) -> [(Vec3, Vec3); 2] {
		let n = self.path.len();
		let x = self.stair_x();
		let (a, t, _) = self.frame(0);
		let top0 = Self::deck(a);
		let g0 = self.ground[0];
		let head0 = (a + t * v(x, 0., Self::LANDING)).with_y(top0);
		let foot0 = (a + t * v(x, 0., Self::LANDING + run(top0 - g0))).with_y(g0);
		let (b, t, len) = self.frame(n - 2);
		let top1 = Self::deck(self.path[n - 1]);
		let g1 = self.ground[n - 1];
		let head1 = (b + t * v(x, 0., len - Self::LANDING)).with_y(top1);
		let foot1 = (b + t * v(x, 0., len - Self::LANDING - run(top1 - g1))).with_y(g1);
		[(foot0, head0), (foot1, head1)]
	}

	fn routes(&self) -> Vec<Vec<Vec3>> {
		let [(f0, h0), (f1, h1)] = self.stairs();
		let x = self.walk_x();
		let sx = self.stair_x();
		let m = Self::LANDING * 0.5;
		let (a, t, _) = self.frame(0);
		let mut upper = vec![f0 + (f0 - h0).with_y(0.).normalize_or_zero() * 1.5, f0, h0];
		upper.push((a + t * v(sx, 0., m)).with_y(h0.y));
		upper.push((a + t * v(x, 0., m)).with_y(h0.y));
		let last = self.path.len() - 2;
		for i in 0..=last {
			let (a, t, len) = self.frame(i);
			upper.push(
				(a + t * v(x, 0., len * 0.5)).with_y(Self::deck(a.lerp(self.path[i + 1], 0.5))),
			);
		}
		let (b, t, len) = self.frame(last);
		upper.push((b + t * v(x, 0., len - m)).with_y(h1.y));
		upper.push((b + t * v(sx, 0., len - m)).with_y(h1.y));
		upper.extend([h1, f1, f1 + (f1 - h1).with_y(0.).normalize_or_zero() * 1.5]);
		vec![upper]
	}

	/// Point on the centerline at distance `d`, with its heading.
	fn floor(&self, d: f32, g: f32) -> f32 {
		match self.terrace {
			Some(t) if d < t => self.ground[0],
			Some(_) => self.ground[self.ground.len() - 1],
			None => g,
		}
	}

	pub fn at(&self, d: f32) -> (Vec3, Vec3, f32) {
		let total = d;
		let mut d = d;
		let last = self.path.len() - 2;
		for i in 0..=last {
			let (a, b) = (self.path[i], self.path[i + 1]);
			let len = a.xz().distance(b.xz());
			if d <= len || i == last {
				let t = (d / len).clamp(0., 1.);
				let g = self.ground[i] + (self.ground[i + 1] - self.ground[i]) * t;
				return (
					a.lerp(b, t),
					(b - a).with_y(0.).normalize_or_zero(),
					self.floor(total, g),
				);
			}
			d -= len;
		}
		(self.path[0], Vec3::Z, self.ground[0])
	}

	fn build(&self, q: &mut Quarter) {
		if self.path.len() < 2 {
			return;
		}
		let low = self.ground.iter().copied().fold(f32::INFINITY, f32::min);
		q.lowest_floor = q.lowest_floor.min(low - 1.);
		let (hw, x) = (Self::HALF, self.walk_x());
		let s = self.side;
		let inner = -s * (hw + 0.5);
		let outer = s * (hw + 0.4 + Self::WALK);
		let mid = (inner + outer) * 0.5;
		let width = (outer - inner).abs();
		let mut along = 0.;
		let segs = self.path.len() - 1;
		for i in 0..segs {
			let (a, b) = (self.path[i], self.path[i + 1]);
			let len = a.xz().distance(b.xz());
			let drop = a.y - b.y;
			let (g0, g1) = (self.ground[i] - a.y, self.ground[i + 1] - a.y);
			q.section(a, heading(a, b), |q| {
				// Choose bays so that each crossing sits mid-arch.
				let mut cuts = vec![0.];
				let mut marks: Vec<f32> = self
					.crossings
					.iter()
					.map(|c| c - along)
					.filter(|c| *c > 6. && *c < len - 6.)
					.collect();
				marks.sort_by(f32::total_cmp);
				let mut fixed = vec![];
				for m in marks {
					fixed.push(m - 5.);
					fixed.push(m + 5.);
				}
				fixed.push(len);
				let mut prev = 0.;
				for (k, &f) in fixed.iter().enumerate() {
					let gap = f - prev;
					if k % 2 == 1 {
						cuts.push(f);
					} else if gap > 0.5 {
						let n = (gap / Self::BAY).round().max(1.) as usize;
						for j in 1..=n {
							cuts.push(prev + gap * j as f32 / n as f32);
						}
					}
					prev = f;
				}
				for w in cuts.windows(2) {
					let (z0, z1) = (w[0], w[1]);
					let y = -drop * (z0 + z1) * 0.5 / len + 0.3;
					let y = if i == 0 && z0 == 0. {
						0.3
					} else if i + 1 == segs && z1 >= len - 0.01 {
						0.3 - drop
					} else {
						y
					};
					let g = self.floor(
						along + (z0 + z1) * 0.5,
						a.y + g0 + (g1 - g0) * (z0 + z1) * 0.5 / len,
					) - a.y;
					// Trough and towpath.
					slab(q, v(inner, y - 1.3, z0), v(outer, y - 0.9, z1), BRICK);
					slab(q, v(-hw, y - 0.9, z0), v(hw, y - 0.3, z1), WATER);
					slab(q, v(-s * hw, y - 0.9, z0), v(inner, y + 0.5, z1), BRICK);
					slab(q, v(-s * hw, y + 0.5, z0), v(inner - s * 0.08, y + 0.62, z1), COPING);
					slab(q, v(s * hw, y - 0.9, z0), v(s * (hw + 0.4), y + 0.1, z1), VERDIGRIS);
					slab(q, v(s * (hw + 0.4), y - 0.9, z0), v(outer, y, z1), FLAGS);
					let r0 = if i == 0 { z0.max(Self::LANDING) } else { z0 };
					let r1 = if i + 1 == segs { z1.min(len - Self::LANDING) } else { z1 };
					if r1 > r0 {
						rail(q, v(outer - s * 0.1, y, r0), v(outer - s * 0.1, y, r1), COPPER);
					}
					slab(
						q,
						v(inner - s * 0.1, y - 1.4, z0),
						v(outer + s * 0.1, y - 1.2, z1),
						COPING,
					);
					// Arch under the bay.
					let bay = z1 - z0;
					let clear = bay - 2.;
					let soffit = y - 1.4;
					let room = soffit - g;
					if room > 2.5 && clear > 2. {
						let arch = (clear * 0.5).min(room - 2.2).max(0.5).min(4.5);
						let spring = soffit - arch - 0.3;
						let m = (z0 + z1) * 0.5;
						let turn = Quat::from_rotation_y(FRAC_PI_2);
						q.arc(
							v(mid, spring, m),
							v(clear * 0.5 + 0.6, arch + 0.5, width - 0.2),
							turn,
							180,
							86,
							ASHLAR,
						);
						for e in [inner, outer] {
							q.arc(
								v(e, spring, m),
								v(clear * 0.5 + 0.65, arch + 0.55, 0.3),
								turn,
								180,
								90,
								VERDIGRIS,
							);
						}
						for e in [-1., 1.] {
							for k in 0..4 {
								let f0 = 0.45 + k as f32 * 0.14;
								let f1 = (f0 + 0.14).min(1.);
								let lo = spring + arch * (1. - f0 * f0).sqrt();
								slab(
									q,
									v(mid - width * 0.5 + 0.15, lo, m + e * f0 * clear * 0.5),
									v(
										mid + width * 0.5 - 0.15,
										soffit + 0.05,
										m + e * f1 * clear * 0.5,
									),
									BRICK,
								);
							}
						}
					}
				}
				for (k, &z) in cuts.iter().enumerate() {
					if k == 0 && i > 0 {
						continue;
					}
					let y = -drop * z / len + 0.3;
					let g = self.floor(along + z, a.y + g0 + (g1 - g0) * z / len) - a.y;
					slab(
						q,
						v(inner + s * 0.1, g - 3., z - 1.),
						v(outer - s * 0.1, y - 1.3, z + 1.),
						BRICK,
					);
					slab(
						q,
						v(inner - s * 0.1, g - 3., z - 1.2),
						v(outer + s * 0.1, g + 0.8, z + 1.2),
						QUAYSTONE,
					);
				}
				if i > 0 {
					q.cylinder(v(0., -0.6, 0.), hw + 0.5, 1.4, BRICK);
					q.cylinder(v(0., -0.3, 0.), hw, 0.1, WATER);
					q.cylinder(v(x, -0.15, 0.), Self::WALK * 0.75, 0.9, FLAGS);
				}
			});
			along += len;
		}
		// Stairs and landings at both ends.
		let n = self.path.len();
		for (end, (f, hd)) in self.stairs().into_iter().enumerate() {
			let rise = hd.y - f.y;
			flight(q, f, heading(f, hd), 2.2, rise, true, ASHLAR);
			let d = (hd - f).with_y(0.).normalize_or_zero();
			let side = d.cross(Vec3::Y) * 1.1;
			for e in [-1., 1.] {
				q.beam(f + side * e + Vec3::Y, hd + side * e + Vec3::Y, 0.1, COPPER);
				q.beam(f + side * e + Vec3::Y * 0.5, hd + side * e + Vec3::Y * 0.5, 0.08, IRON);
			}
			let c = f - d * 1.5;
			q.rot(c - Vec3::Y * 2., v(3.4, 4., 3.), Quat::from_rotation_y(d.x.atan2(d.z)), FLAGS);
			let (o, yaw, z0) = if end == 0 {
				(self.path[0], heading(self.path[0], self.path[1]), 0.)
			} else {
				let l = self.path[n - 2].xz().distance(self.path[n - 1].xz());
				(
					self.path[n - 2].with_y(self.path[n - 1].y),
					heading(self.path[n - 2], self.path[n - 1]),
					l - Self::LANDING,
				)
			};
			q.section(o, yaw, |q| {
				let edge = outer + s * 2.5;
				let z1 = z0 + Self::LANDING;
				slab(q, v(outer, -rise - 3., z0), v(edge, 0.3, z1), BRICK);
				let back = if end == 0 { z0 + 0.1 } else { z1 - 0.1 };
				rail(q, v(s * (hw + 0.4), 0.3, back), v(edge, 0.3, back), COPPER);
				rail(q, v(edge - s * 0.1, 0.3, z0), v(edge - s * 0.1, 0.3, z1), COPPER);
			});
		}
		self.intake(q);
		self.outfall(q);
	}

	/// Intake tower: a wheel house lifts or admits water to the channel head.
	fn intake(&self, q: &mut Quarter) {
		let a = self.path[0];
		let g = self.ground[0] - a.y;
		let src = self.inlet - a.y;
		let s = -self.side;
		q.section(a, heading(a, self.path[1]), |q| {
			let c = v(s * 1.2, 0., -3.2);
			slab(q, v(c.x - 2.6, g.min(src) - 3., c.z - 3.), v(c.x + 2.6, 4., c.z + 3.), BRICK);
			slab(q, v(c.x - 2.9, 4., c.z - 3.3), v(c.x + 2.9, 4.4, c.z + 3.3), COPING);
			q.cone(c.with_y(7.), 4., 0.2, 5.2, VERDIGRIS);
			q.cylinder(c.with_y(10.2), 0.12, 1.6, COPPER);
			for k in 0..3 {
				q.block(
					c.with_y(2.2 - k as f32 * 3.) + v(s * 2.62, 0., 0.),
					v(0.08, 1.6, 2.4),
					GLASS,
				);
			}
			slab(q, v(-Self::HALF, -0.6, -0.5), v(Self::HALF, 0., 0.2), WATER);
			// Lifting wheel on the outer face, dipping to the source.
			let r = ((0. - src) * 0.5 + 0.6).clamp(2.5, 5.5);
			let hub = v(c.x + s * 3.6, src + r - 0.6, c.z);
			wheel(q, hub, r);
			q.beam(hub - Vec3::X * s * 1.2, hub, 0.4, IRON);
		});
	}

	/// A flume carries the outfall over the quay, then a cascade drops
	/// into the receiving basin.
	fn outfall(&self, q: &mut Quarter) {
		let n = self.path.len();
		let b = self.path[n - 1];
		let drop = (b.y - self.outlet).max(0.5);
		let s = -self.side;
		let yaw = heading(self.path[n - 2], b);
		let hw = Self::HALF;
		q.section(b, yaw, |q| {
			let l = Self::FLUME;
			slab(q, v(-hw - 0.4, -1.1, 0.), v(hw + 0.4, -0.6, l), BRICK);
			slab(q, v(-hw, -0.6, 0.), v(hw, 0., l), WATER);
			for e in [-1., 1.] {
				slab(q, v(e * hw, -0.6, 0.), v(e * (hw + 0.4), 0.5, l), BRICK);
				slab(q, v(e * hw, 0.5, 0.), v(e * (hw + 0.48), 0.62, l), COPING);
			}
			slab(q, v(-1.8, -drop - 3., l - 1.), v(1.8, -1.1, l), BRICK);
		});
		let b = b + Quat::from_rotation_y(yaw) * Vec3::Z * Self::FLUME;
		q.section(b, yaw, |q| {
			let tiers = (drop / 2.2).ceil().max(1.) as usize;
			let step = drop / tiers as f32;
			let t = Self::CASCADE / tiers as f32;
			let x = s * 0.4;
			for k in 0..tiers {
				let y = -(k as f32) * step;
				let z = k as f32 * t;
				slab(q, v(x - 1.3, y - step, z), v(x + 1.3, y, z + 0.25), SPILL);
				if k + 1 < tiers {
					slab(
						q,
						v(x - 1.8, -drop - 3., z),
						v(x + 1.8, y - step - 0.1, z + t),
						QUAYSTONE,
					);
					slab(
						q,
						v(x - 1.4, y - step - 0.1, z + 0.2),
						v(x + 1.4, y - step, z + t),
						WATER,
					);
					for e in [-1., 1.] {
						slab(
							q,
							v(x + e * 1.4, y - step - 0.1, z),
							v(x + e * 1.8, y - step + 0.4, z + t),
							BRICK,
						);
					}
				} else {
					slab(
						q,
						v(x - 2., -drop - 0.1, z),
						v(x + 2., -drop + 0.06, z + 3.),
						glaze(0xa9cfc8),
					);
				}
			}
		});
	}
}
