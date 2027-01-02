//! Shared infrastructure owned by the settlement. Geometry is in the
//! frame of the owning cell, so a bridge keeps its deck and collision
//! whichever neighbouring development is loaded.
use super::*;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub enum WorksSpan {
	/// Paved street. `rails` lays a freight track down its middle.
	Street { path: Arc<[Vec3]>, half: f32, rails: bool, kerbs: bool },
	/// Round paved junction.
	Junction { at: Vec3, radius: f32 },
	/// Level paved apron.
	Apron { at: Vec3, half: Vec2, yaw: f32 },
	/// Continuous paving beneath a whole terrace, closing every seam.
	Ground { at: Vec3, half: Vec2, yaw: f32 },
	/// Sunken freight cutting along local Z, centred on `at` at bank level.
	/// Ramps of length `ramp` at either end return the track to the banks.
	/// `gaps` are Z offsets where a crossing interrupts the parapet.
	Cut { at: Vec3, yaw: f32, length: f32, ramp: [f32; 2], gaps: Arc<[f32]> },
	/// Footbridge across local Z over a cutting centred on `at`.
	/// With `lift` zero the deck stays at bank level.
	Bridge { at: Vec3, yaw: f32, lift: f32 },
	/// Elevated supply channel. Each point is the channel floor; `piers`
	/// holds the channel point and ground height of every allowed pier.
	Arcade { path: Arc<[Vec3]>, piers: Arc<[(Vec3, f32)]> },
	/// Impounding reservoir whose outlet meets the arcade at `outlet`.
	Reservoir { at: Vec3, yaw: f32, level: f32 },
	/// Retaining or boundary wall following the ground.
	Wall { path: Arc<[Vec3]>, height: f32 },
	/// Straight freight incline with side walls.
	Incline { from: Vec3, to: Vec3, half: f32 },
	/// Low guide lights marking the clear launch corridor.
	Beacon { path: Arc<[Vec3]>, half: f32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorksLink {
	pub spans: Arc<[WorksSpan]>,
}

impl WorksLink {
	/// Half width of the cutting floor.
	pub const CUT_HALF: f32 = 7.;
	pub const CUT_DEPTH: f32 = 4.5;
	/// Width of the built bank either side of the cutting.
	pub const BANK: f32 = 7.;
	/// Height of the supply intake above the quench house floor.
	pub const INTAKE: f32 = 16.;
	pub const BRIDGE_LIFT: f32 = 2.7;
	pub const RESERVOIR: f32 = 34.;

	pub fn new(spans: Vec<WorksSpan>) -> Self {
		Self { spans: spans.into() }
	}

	/// Half length of a footbridge including its stairs.
	pub fn bridge_reach(lift: f32) -> f32 {
		Self::CUT_HALF + 1.5 + if lift > 0. { 3. + lift / 0.18 * 0.38 } else { 0. }
	}

	pub fn build(&self, q: &mut Quarter) {
		for span in self.spans.iter() {
			span.build(q);
		}
	}

	/// Representative points for streaming demand.
	pub fn anchors(&self) -> impl Iterator<Item = Vec3> + '_ {
		self.spans.iter().flat_map(|s| -> Vec<Vec3> {
			match s {
				WorksSpan::Street { path, .. }
				| WorksSpan::Arcade { path, .. }
				| WorksSpan::Wall { path, .. }
				| WorksSpan::Beacon { path, .. } => path.to_vec(),
				WorksSpan::Cut { at, yaw, length, .. } => {
					let d = Quat::from_rotation_y(*yaw) * Vec3::Z * (*length * 0.5);
					vec![*at - d, *at, *at + d]
				}
				WorksSpan::Incline { from, to, .. } => vec![*from, *to],
				WorksSpan::Junction { at, .. }
				| WorksSpan::Apron { at, .. }
				| WorksSpan::Ground { at, .. }
				| WorksSpan::Bridge { at, .. }
				| WorksSpan::Reservoir { at, .. } => vec![*at],
			}
		})
	}
}

fn slope(d: Vec3) -> Quat {
	Quat::from_rotation_y(d.x.atan2(d.z)) * Quat::from_rotation_x(-d.y.atan2(d.xz().length()))
}

fn deck(q: &mut Quarter, a: Vec3, b: Vec3, width: f32, thick: f32, c: u32) {
	let d = b - a;
	if d.xz().length_squared() < 0.01 {
		return;
	}
	let r = slope(d);
	q.lowest_floor = q.lowest_floor.min(a.y.min(b.y) - 1.);
	q.rot(a.midpoint(b) - r * Vec3::Y * thick * 0.5, v(width, thick, d.length() + 0.3), r, c);
}

fn stripe(q: &mut Quarter, a: Vec3, b: Vec3, offset: f32, width: f32, c: u32) {
	let d = b - a;
	if d.xz().length_squared() < 0.01 {
		return;
	}
	let r = slope(d);
	q.rot(a.midpoint(b) + r * v(offset, 0.01, 0.), v(width, 0.04, d.length() + 0.2), r, c);
}

impl WorksSpan {
	/// The same span moved by `d`.
	pub fn shifted(&self, d: Vec3) -> Self {
		let path = |p: &Arc<[Vec3]>| -> Arc<[Vec3]> { p.iter().map(|q| *q + d).collect() };
		let mut s = self.clone();
		match &mut s {
			Self::Street { path: p, .. }
			| Self::Wall { path: p, .. }
			| Self::Beacon { path: p, .. } => *p = path(p),
			Self::Arcade { path: p, piers } => {
				*p = path(p);
				*piers = piers.iter().map(|(q, g)| (*q + d, g + d.y)).collect();
			}
			Self::Incline { from, to, .. } => {
				*from += d;
				*to += d;
			}
			Self::Junction { at, .. }
			| Self::Apron { at, .. }
			| Self::Ground { at, .. }
			| Self::Cut { at, .. }
			| Self::Bridge { at, .. }
			| Self::Reservoir { at, .. } => *at += d,
		}
		s
	}

	fn build(&self, q: &mut Quarter) {
		match self {
			Self::Street { path, half, rails, kerbs } => {
				let surface = if *rails { APRON } else { SETTS };
				for [a, b] in path.array_windows().copied() {
					deck(q, a, b, half * 2., 3., surface);
					if *rails {
						for s in [-0.9, 0.9] {
							stripe(q, a, b, s, 0.18, IRON);
						}
						for s in [-1., 1.] {
							stripe(q, a, b, s * (half - 0.5), 0.25, SAFETY);
						}
					} else if *kerbs {
						for s in [-1., 1.] {
							stripe(q, a, b, s * (half - 0.25), 0.4, PLINTH);
						}
					}
				}
			}
			Self::Junction { at, radius } => {
				q.lowest_floor = q.lowest_floor.min(at.y - 1.);
				q.cylinder(*at - Vec3::Y * 1.51, *radius, 3., SETTS);
			}
			Self::Apron { at, half, yaw } => {
				q.lowest_floor = q.lowest_floor.min(at.y - 1.);
				q.rot(
					*at - Vec3::Y * 2.,
					v(half.x * 2., 4., half.y * 2.),
					Quat::from_rotation_y(*yaw),
					APRON,
				);
			}
			Self::Ground { at, half, yaw } => {
				q.lowest_floor = q.lowest_floor.min(at.y - 1.);
				let r = Quat::from_rotation_y(*yaw);
				q.rot(*at - Vec3::Y * 0.56, v(half.x * 2., 1., half.y * 2.), r, SETTS);
				q.rot(*at - Vec3::Y * 8.5, v(half.x * 2. - 0.4, 15., half.y * 2. - 0.4), r, PLINTH);
			}
			Self::Cut { at, yaw, length, ramp, gaps } => {
				q.lowest_floor = q.lowest_floor.min(at.y - WorksLink::CUT_DEPTH - 1.);
				q.section(*at, *yaw, |q| cut(q, *length, *ramp, gaps));
			}
			Self::Bridge { at, yaw, lift } => {
				q.lowest_floor = q.lowest_floor.min(at.y - 1.);
				q.section(*at, *yaw, |q| bridge(q, *lift));
			}
			Self::Arcade { path, piers } => arcade(q, path, piers),
			Self::Reservoir { at, yaw, level } => {
				q.lowest_floor = q.lowest_floor.min(at.y - 1.);
				q.section(*at, *yaw, |q| reservoir(q, *level));
			}
			Self::Wall { path, height } => {
				for [a, b] in path.array_windows().copied() {
					let d = b - a;
					let len = d.xz().length();
					if len < 0.1 {
						continue;
					}
					let low = a.y.min(b.y) - 6.;
					let top = a.y.max(b.y) + height;
					q.lowest_floor = q.lowest_floor.min(a.y.min(b.y) - 1.);
					q.section(a.midpoint(b).with_y(0.), d.x.atan2(d.z), |q| {
						q.block(v(0., (low + top) * 0.5, 0.), v(1.6, top - low, len + 0.4), BRICK);
						q.block(v(0., top + 0.2, 0.), v(2.1, 0.4, len + 0.5), BONE);
						q.block(
							v(0., (low + top + 1.) * 0.5, -len * 0.5),
							v(2.8, top + 1. - low, 2.4),
							PLINTH,
						);
					});
				}
			}
			Self::Incline { from, to, half } => {
				let (a, b) = (*from, *to);
				deck(q, a, b, half * 2., 1., APRON);
				let d = b - a;
				let len = d.xz().length();
				let low = a.y.min(b.y) - 3.;
				q.section(a, d.x.atan2(d.z), |q| {
					let n = (len / 4.).ceil() as usize;
					for i in 0..n {
						let t = (i as f32 + 0.5) / n as f32;
						let y = d.y * t - 0.9;
						let bottom = low - a.y;
						if y > bottom {
							q.block(
								v(0., (y + bottom) * 0.5, len * t),
								v(half * 2. - 0.2, y - bottom, len / n as f32 + 0.05),
								PLINTH,
							);
						}
					}
				});
				for s in [-1., 1.] {
					stripe(q, a, b, s * 0.9, 0.18, IRON);
					let side = Vec3::Y.cross(d.with_y(0.).normalize()) * s * (half - 0.15);
					q.beam(a + side + Vec3::Y * 1.05, b + side + Vec3::Y * 1.05, 0.14, SAFETY);
					q.beam(a + side + Vec3::Y * 0.4, b + side + Vec3::Y * 0.4, 0.3, IRON);
				}
			}
			Self::Beacon { path, half } => {
				for [a, b] in path.array_windows().copied() {
					let d = b - a;
					let side = Vec3::Y.cross(d.with_y(0.).normalize_or_zero());
					for s in [-1., 1.] {
						let p = a + side * s * *half;
						q.block(p + Vec3::Y * -1., v(1.6, 4., 1.6), PLINTH);
						q.block(p + Vec3::Y * 1.3, v(0.8, 0.6, 0.8), OPAL);
					}
				}
			}
		}
	}
}

fn cut(q: &mut Quarter, length: f32, ramp: [f32; 2], gaps: &[f32]) {
	let (w, depth, bank) = (WorksLink::CUT_HALF, WorksLink::CUT_DEPTH, WorksLink::BANK);
	let (z0, z1) = (-length * 0.5, length * 0.5);
	let (f0, f1) = (z0 + ramp[0], z1 - ramp[1]);
	q.block(v(0., -depth - 1., (f0 + f1) * 0.5), v(w * 2., 2., f1 - f0), APRON);
	let mut runs = vec![(v(0., -depth, f0), v(0., -depth, f1))];
	if ramp[0] > 0. {
		runs.push((v(0., 0., z0), v(0., -depth, f0)));
	}
	if ramp[1] > 0. {
		runs.push((v(0., -depth, f1), v(0., 0., z1)));
	}
	for (i, &(a, b)) in runs.iter().enumerate() {
		if i > 0 {
			let d = b - a;
			let r = slope(d);
			q.rot(a.midpoint(b) - r * Vec3::Y, v(w * 2., 2., d.length() + 0.2), r, APRON);
		}
		for t in [-3., 3.] {
			for s in [-0.9, 0.9] {
				stripe(q, a, b, t + s, 0.18, IRON);
			}
		}
	}
	for s in [-1., 1.] {
		// Retaining wall and paved bank.
		q.block(
			v(s * (w + bank * 0.5), -depth * 0.5 - 1.5, 0.),
			v(bank, depth + 3., length),
			PLINTH,
		);
		q.block(v(s * (w + bank * 0.5), -0.1, 0.), v(bank, 0.24, length), CONCRETE);
		q.block(v(s * (w + 0.3), 0.03, 0.), v(0.6, 0.04, length), SAFETY);
		let n = (length / 12.).floor() as usize;
		for i in 0..n {
			let z = z0 + (i as f32 + 0.5) * length / n as f32;
			q.block(v(s * (w - 0.15), -depth * 0.5, z), v(0.3, depth, 1.), BRICK);
			if i % 2 == 0 && z > f0 && z < f1 {
				q.block(v(s * (w - 0.32), -1.2, z), v(0.06, 0.3, 0.6), LAMP);
			}
		}
		// Parapet, interrupted at each crossing.
		let mut cuts: Vec<f32> = gaps.to_vec();
		cuts.sort_by(f32::total_cmp);
		let mut edge = z0;
		for g in cuts.into_iter().chain([z1 + 2.6]) {
			let end = (g - 2.6).min(z1);
			if end - edge > 0.5 {
				guard(q, v(s * (w + 0.2), 0., edge), v(s * (w + 0.2), 0., end));
			}
			edge = edge.max(g + 2.6);
		}
	}
	// Wagons stand on the second track, clear of the crossings.
	let mut k = Kit { q, far: false, h: SeededHash::new(length as u32), seed: 0 };
	let mut z = f0 + 10.;
	let mut i = 0;
	while z < f1 - 10. {
		if gaps.iter().all(|g| (g - z).abs() > 14.) && i % 3 != 2 {
			yard::wagon(&mut k, v(3.6, -depth, z), i * 7);
		}
		z += 16.;
		i += 1;
	}
}

fn bridge(q: &mut Quarter, lift: f32) {
	let w = WorksLink::CUT_HALF;
	let span = w + 1.5;
	let mut k = Kit { q, far: false, h: SeededHash::new(7), seed: 0 };
	let end = if lift > 0. { span + 3. } else { span };
	k.slab(-2.5, 2.5, -end, end, lift, 0.5, STEEL);
	k.paint(-1.8, 1.8, -end, end, lift, TIMBER);
	for s in [-1., 1.] {
		k.rail(v(s * 2.4, lift, -end), v(s * 2.4, lift, end));
		// Bowstring truss.
		let x = s * 2.75;
		k.b(v(x, lift - 0.3, 0.), v(0.4, 0.8, span * 2.), TEAL);
		let n = 8;
		let at = |i: usize| {
			let t = i as f32 / n as f32;
			v(x, lift + 3.6 * (t * PI).sin(), -span + 2. * span * t)
		};
		for i in 0..n {
			k.q.beam(at(i), at(i + 1), 0.4, TEAL);
			if i > 0 {
				k.q.beam(at(i).with_y(lift), at(i), 0.18, IRON);
				k.q.beam(at(i).with_y(lift), at(i + 1), 0.12, IRON);
			}
		}
		// Abutments sit in the banks, outside the clearance envelope.
		k.b(v(0., (lift - 1.) * 0.5, s * (w + 0.9)), v(6., lift + 1., 1.6), PLINTH);
		if lift > 0. {
			let run = lift / 0.18 * 0.38;
			k.flight(v(0., 0., s * (end + run)), v(0., lift, s * end), 4.6, true);
			k.slab(-3., 3., s * end, s * (end + run + 1.), 0.02, 2., CONCRETE);
		}
	}
	for i in [3, 5] {
		let t = i as f32 / 8.;
		k.b(v(0., lift + 3.6 * (t * PI).sin(), -span + 2. * span * t), v(5.5, 0.3, 0.3), TEAL);
	}
	k.b(v(0., lift + 3.4, 0.), v(0.5, 0.3, 0.5), LAMP);
}

fn arcade(q: &mut Quarter, path: &[Vec3], piers: &[(Vec3, f32)]) {
	for [a, b] in path.array_windows().copied() {
		let d = b - a;
		if d.xz().length_squared() < 0.01 {
			continue;
		}
		let r = slope(d);
		let len = d.length() + 0.6;
		let m = a.midpoint(b);
		q.rot(m - r * Vec3::Y * 0.6, v(4.4, 1.2, len), r, BRICK);
		q.rot(m - r * Vec3::Y * 1.4, v(3.4, 0.5, len), r, PLINTH);
		for s in [-1., 1.] {
			q.rot(m + r * v(s * 1.9, 0.7, 0.), v(0.6, 1.4, len), r, BRICK);
			q.rot(m + r * v(s * 1.9, 1.5, 0.), v(0.9, 0.25, len), r, BONE);
		}
		q.rot(m + r * Vec3::Y * 0.9, v(3.2, 0.1, len), r, WATER);
		// A service main slung beneath the channel.
		q.instance(
			Form::Frustum(1000),
			m - r * Vec3::Y * 2.3,
			v(0.55, len, 0.55),
			r * Quat::from_rotation_x(FRAC_PI_2),
			COPPER,
		);
	}
	for p in path.iter().skip(1).take(path.len().saturating_sub(2)) {
		q.cylinder(*p - Vec3::Y * 0.1, 3., 3.2, BRICK);
		q.cylinder(*p + Vec3::Y * 1.6, 3.3, 0.4, BONE);
	}
	for &(top, ground) in piers {
		let foot = ground - 4.;
		let h = top.y - 1.2 - foot;
		if h < 1. {
			continue;
		}
		q.lowest_floor = q.lowest_floor.min(ground - 1.);
		q.batter(v(top.x, foot + h * 0.5, top.z), v(3.2, h, 3.2), 0.75, BRICK);
		q.block(v(top.x, top.y - 1.8, top.z), v(4.6, 1., 4.6), BONE);
		q.block(v(top.x, ground + 0.6, top.z), v(3.8, 1.6, 3.8), PLINTH);
	}
	// Arches between neighbouring piers on ordinary bays.
	for [(a, ga), (b, gb)] in piers.array_windows().copied() {
		let d = (b - a).with_y(0.);
		let len = d.length();
		let rise = (len * 0.4).min(6.);
		let spring = a.y.min(b.y) - 1.6 - rise;
		if !(6. ..40.).contains(&len) || spring < ga.max(gb) + 3. {
			continue;
		}
		let yaw = Quat::from_rotation_y(d.x.atan2(d.z) + FRAC_PI_2);
		q.arc(a.midpoint(b).with_y(spring), v(len * 0.5, rise, 2.4), yaw, 180, 86, BRICK);
	}
}

/// An earth and masonry impoundment. The outlet faces local -Z.
fn reservoir(q: &mut Quarter, level: f32) {
	let r = WorksLink::RESERVOIR;
	let body = level + 12.;
	q.cylinder(v(0., level - body * 0.5 - 1., 0.), r, body, PLINTH);
	q.cone(v(0., level * 0.5 - 6., 0.), r + 10., r, level + 10., ashlar(0x7d7468));
	q.cylinder(v(0., level - 0.95, 0.), r - 2., 0.1, WATER);
	let flat = Quat::from_rotation_x(FRAC_PI_2);
	for i in 0..4 {
		let turn = Quat::from_rotation_y(i as f32 * FRAC_PI_2) * flat;
		q.arc(v(0., level, 0.), v(r + 0.5, r + 0.5, 2.4), turn, 90, 93, BONE);
	}
	// Draw-off tower and outlet.
	let t = v(0., 0., -r + 6.);
	q.cylinder(t + Vec3::Y * (level + 3.), 3.5, 8., BRICK);
	q.cone(t + Vec3::Y * (level + 8.5), 4.4, 0.5, 3., ROOF);
	q.block(v(0., level - 0.6, -r), v(4.4, 1.2, 12.), BRICK);
	for s in [-1., 1.] {
		q.block(v(s * 1.9, level + 0.7, -r), v(0.6, 1.4, 12.), BRICK);
	}
	q.block(v(0., level + 0.9, -r), v(3.2, 0.1, 12.), WATER);
}
