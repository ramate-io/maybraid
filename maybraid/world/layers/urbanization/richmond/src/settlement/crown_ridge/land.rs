//! Read the landform before placing anything: summit, ridge, saddle,
//! ravine and sheltered low ground.
use super::*;

pub(super) const STEP: f32 = 20.;
pub(super) const N: usize = 99;

pub(super) struct Land {
	pub origin: Vec2,
	pub heights: Vec<f32>,
	pub wet: Vec<bool>,
}

#[derive(Clone, Debug)]
pub(super) struct Landform {
	pub summit: Vec2,
	/// The most prominent second peak along the ridge.
	pub twin: Vec2,
	pub saddle: Vec2,
	/// Unit vector from the summit along the ridge toward the saddle.
	pub axis: Vec2,
	/// Unit vector down the flank that carries the town.
	pub down: Vec2,
	/// Floor of the ravine, from its head downhill.
	pub ravine: Vec<Vec2>,
	pub low: Vec2,
	pub relief: f32,
}

impl Land {
	pub fn sample(center: Vec2, ground: &mut impl SiteGround) -> Option<Self> {
		let origin = center - Vec2::splat(HALF);
		let mut heights = Vec::with_capacity(N * N);
		let mut wet = Vec::with_capacity(N * N);
		for j in 0..N {
			for i in 0..N {
				let p = origin + Vec2::new(i as f32, j as f32) * STEP;
				let p = p.clamp(origin + 0.5, origin + 2. * HALF - 0.5);
				let y = height(ground, p)?;
				heights.push(y);
				wet.push(is_wet(ground, p, STEP * 0.5));
			}
		}
		Some(Self { origin, heights, wet })
	}

	pub fn at(&self, i: usize, j: usize) -> Vec2 {
		self.origin + Vec2::new(i as f32, j as f32) * STEP
	}

	pub fn h(&self, p: Vec2) -> f32 {
		let u = ((p - self.origin) / STEP).clamp(Vec2::ZERO, Vec2::splat((N - 1) as f32 - 0.001));
		let (i, j) = (u.x as usize, u.y as usize);
		let (fx, fz) = (u.x - i as f32, u.y - j as f32);
		let g = |a: usize, b: usize| self.heights[b * N + a];
		let top = g(i, j) + (g(i + 1, j) - g(i, j)) * fx;
		let bot = g(i, j + 1) + (g(i + 1, j + 1) - g(i, j + 1)) * fx;
		top + (bot - top) * fz
	}

	pub fn is_wet(&self, p: Vec2) -> bool {
		let u = ((p - self.origin) / STEP)
			.round()
			.clamp(Vec2::ZERO, Vec2::splat((N - 1) as f32));
		self.wet[u.y as usize * N + u.x as usize]
	}

	pub fn gradient(&self, p: Vec2, r: f32) -> Vec2 {
		Vec2::new(
			self.h(p + Vec2::X * r) - self.h(p - Vec2::X * r),
			self.h(p + Vec2::Y * r) - self.h(p - Vec2::Y * r),
		) / (2. * r)
	}

	pub fn mean(&self, p: Vec2, r: f32) -> f32 {
		let mut s = self.h(p);
		for k in 0..8 {
			s += self.h(p + Vec2::from_angle(k as f32 * TAU / 8.) * r);
		}
		s / 9.
	}

	pub fn cells(&self, margin: f32) -> impl Iterator<Item = Vec2> + '_ {
		let m = (margin / STEP) as usize;
		(m..N - m).flat_map(move |j| (m..N - m).map(move |i| self.at(i, j)))
	}

	pub fn read(&self, h: SeededHash) -> Option<Landform> {
		let center = self.origin + Vec2::splat(HALF);
		// Summit: the highest dry ground with room around it for the town.
		let mut peaks: Vec<(f32, Vec2)> = self
			.cells(420.)
			.filter(|&p| !self.is_wet(p))
			.map(|p| (self.mean(p, 40.) - p.distance(center) * 0.03, p))
			.collect();
		peaks.sort_by(|a, b| b.0.total_cmp(&a.0));
		let summit = peaks.first()?.1;
		let top = self.h(summit);

		// Second peak: the most prominent high ground across a dip.
		let mut twin = (f32::MIN, summit + Vec2::X * 500., summit + Vec2::X * 250.);
		for p in self.cells(260.) {
			let dist = p.distance(summit);
			if !(380. ..900.).contains(&dist) || self.is_wet(p) {
				continue;
			}
			let y = self.mean(p, 40.);
			let n = (dist / 20.) as usize;
			let mut dip = (f32::MAX, p);
			for i in 3..n.saturating_sub(3) {
				let q = summit.lerp(p, i as f32 / n as f32);
				// A saddle is the highest crossing near this station.
				let side = (p - summit).normalize().perp();
				let pass = (-6..=6)
					.map(|k| q + side * (k as f32 * 25.))
					.map(|c| (self.h(c), c))
					.fold((f32::MIN, q), |a, b| if b.0 > a.0 { b } else { a });
				if pass.0 < dip.0 {
					dip = pass;
				}
			}
			let prominence = (y - dip.0).clamp(0., 60.);
			let score = y + prominence * 1.5 - dist * 0.02;
			if score > twin.0 {
				twin = (score, p, dip.1);
			}
		}
		let (_, twin, saddle) = twin;
		let axis = (twin - summit).normalize_or(Vec2::X);

		// Choose the flank with steadier, buildable fall.
		let flank = |s: f32| {
			let d = axis.perp() * s;
			let mut cost = 0.;
			for t in [0., 150., 300.] {
				let a = summit + axis * t;
				for r in [100., 200., 300., 400.] {
					let p = a + d * r;
					let g = self.gradient(p, 30.).length();
					cost += (g - 0.16).abs() * 10. + if self.is_wet(p) { 20. } else { 0. };
					if (p - center).abs().max_element() > HALF - 150. {
						cost += 10.;
					}
				}
			}
			cost
		};
		let bias = (h.unit(90) - 0.5) * 3.;
		let down = if flank(1.) + bias <= flank(-1.) { axis.perp() } else { -axis.perp() };

		let ravine = self.ravine(summit, axis, down, h);
		let low = self.shelter(summit, down);
		Some(Landform { summit, twin, saddle, axis, down, ravine, low, relief: top - self.h(low) })
	}

	/// Sheltered low ground below the town.
	pub fn shelter(&self, summit: Vec2, down: Vec2) -> Vec2 {
		let mut low = (f32::MAX, summit + down * 500.);
		for p in self.cells(200.) {
			let d = p - summit;
			if d.dot(down) < 300. || d.length() > 800. || self.is_wet(p) {
				continue;
			}
			let g = self.gradient(p, 40.).length();
			let score = self.h(p) + g * 200. + d.dot(down.perp()).abs() * 0.05;
			if score < low.0 {
				low = (score, p);
			}
		}
		low.1
	}

	/// The deepest incision draining off the flank beside the summit.
	fn ravine(&self, summit: Vec2, axis: Vec2, down: Vec2, h: SeededHash) -> Vec<Vec2> {
		let mut best = (f32::MIN, summit - axis * 200. + down * 120.);
		for a in -12..=16 {
			let along = a as f32 * 30.;
			if along.abs() < 150. {
				continue;
			}
			for r in [120., 180., 240.] {
				let p = summit + axis * along + down * r;
				let cut = 0.5 * (self.h(p + axis * 90.) + self.h(p - axis * 90.)) - self.h(p);
				let score = cut - (along.abs() - 220.).abs() * 0.03 + h.unit((a + 20) as u32) * 2.;
				if score > best.0 {
					best = (score, p);
				}
			}
		}
		self.drain(best.1, down)
	}

	/// Follow the fall line from `from`.
	pub fn drain(&self, from: Vec2, down: Vec2) -> Vec<Vec2> {
		let mut p = from;
		let mut dir = down;
		let mut path = vec![p];
		for _ in 0..16 {
			let mut next = (f32::MAX, dir);
			for k in -4..=4 {
				let d = Vec2::from_angle(k as f32 * 0.15).rotate(dir);
				if d.dot(down) < 0.5 {
					continue;
				}
				let y = self.h(p + d * 30.) + (k as f32).abs() * 0.3;
				if y < next.0 {
					next = (y, d);
				}
			}
			dir = dir.lerp(next.1, 0.5).normalize();
			p += dir * 30.;
			path.push(p);
		}
		path
	}
}
