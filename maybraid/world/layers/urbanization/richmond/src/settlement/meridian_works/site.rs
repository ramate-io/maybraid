//! A coarse survey of the reservation, taken once before planning.
use super::*;

const N: usize = 197;
const STEP: f32 = 10.;

pub(super) struct Site {
	heights: Vec<f32>,
	wet: Vec<bool>,
}

impl Site {
	pub fn survey(ground: &mut impl SiteGround) -> Option<Self> {
		let o = center() - Vec2::splat(980.);
		let mut heights = Vec::with_capacity(N * N);
		let mut wet = vec![false; N * N];
		for j in 0..N {
			for i in 0..N {
				let p = o + vec2(i as f32, j as f32) * STEP;
				let q = p.clamp(o + 0.5, o + 1959.5);
				heights.push(ground.height_at(q.x, q.y).filter(|y| y.is_finite())?);
			}
		}
		// Probe water on 80 m tiles and refine only the wet ones.
		let probe = |g: &mut _, p: Vec2, r: f32| -> bool {
			let pad = PadPlan::building_skirt(
				p,
				Vec2::splat(r),
				0.,
				0.,
				PadParams { berm: 0., ease: 0., round: 0. },
			);
			SiteGround::hydro_overlaps(g, &pad)
		};
		for tj in (0..N).step_by(8) {
			for ti in (0..N).step_by(8) {
				let c = o + vec2(ti as f32 + 4., tj as f32 + 4.) * STEP;
				if !probe(ground, c, 4.5 * STEP) {
					continue;
				}
				for j in tj..(tj + 8).min(N) {
					for i in ti..(ti + 8).min(N) {
						wet[j * N + i] =
							probe(ground, o + vec2(i as f32, j as f32) * STEP, STEP * 0.75);
					}
				}
			}
		}
		Some(Self { heights, wet })
	}

	fn grid(p: Vec2) -> Vec2 {
		((p - center() + 980.) / STEP).clamp(Vec2::ZERO, Vec2::splat((N - 1) as f32 - 0.001))
	}

	pub fn height(&self, p: Vec2) -> f32 {
		let g = Self::grid(p);
		let (i, j) = (g.x as usize, g.y as usize);
		let (tx, tz) = (g.x - i as f32, g.y - j as f32);
		let h = |a: usize, b: usize| self.heights[(j + b) * N + i + a];
		let top = h(0, 0) + (h(1, 0) - h(0, 0)) * tx;
		let bot = h(0, 1) + (h(1, 1) - h(0, 1)) * tx;
		top + (bot - top) * tz
	}

	pub fn wet(&self, p: Vec2) -> bool {
		let g = Self::grid(p).round();
		self.wet[g.y as usize * N + g.x as usize]
	}

	pub fn slope(&self, p: Vec2) -> f32 {
		let d = 20.;
		let dx = self.height(p + Vec2::X * d) - self.height(p - Vec2::X * d);
		let dz = self.height(p + Vec2::Y * d) - self.height(p - Vec2::Y * d);
		dx.hypot(dz) / (2. * d)
	}

	/// Lowest, median and highest ground under a strip, or None if wet.
	pub fn relief(&self, s: Strip) -> Option<(f32, f32, f32)> {
		let nx = (s.half.x / 10.).ceil().max(2.) as usize;
		let ny = (s.half.y / 10.).ceil().max(2.) as usize;
		let mut hs = Vec::with_capacity((nx + 1) * (ny + 1));
		for i in 0..=nx {
			for j in 0..=ny {
				let f = vec2(i as f32 / nx as f32, j as f32 / ny as f32) * 2. - 1.;
				let p = s.p + s.dir * s.half.x * f.x + s.dir.perp() * s.half.y * f.y;
				if self.wet(p) {
					return None;
				}
				hs.push(self.height(p));
			}
		}
		hs.sort_by(f32::total_cmp);
		Some((hs[0], hs[hs.len() / 2], hs[hs.len() - 1]))
	}

	pub fn wet_points(&self) -> impl Iterator<Item = Vec2> + '_ {
		let o = center() - Vec2::splat(980.);
		(0..N * N)
			.filter(|&k| self.wet[k])
			.map(move |k| o + vec2((k % N) as f32, (k / N) as f32) * STEP)
	}

	#[cfg(test)]
	pub fn samples(&self) -> (usize, &[f32]) {
		(N, &self.heights)
	}
}

/// Plan coordinates: `u` along the spine, `v` across it toward the city.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
	pub o: Vec2,
	pub u: Vec2,
	pub v: Vec2,
}

impl Frame {
	pub fn p(&self, u: f32, v: f32) -> Vec2 {
		self.o + self.u * u + self.v * v
	}
	pub fn d(&self, u: f32, v: f32) -> Vec2 {
		(self.u * u + self.v * v).normalize()
	}
	pub fn local(&self, p: Vec2) -> Vec2 {
		let d = p - self.o;
		vec2(d.dot(self.u), d.dot(self.v))
	}
	pub fn rect(&self, u0: f32, u1: f32, v0: f32, v1: f32) -> Strip {
		Strip {
			p: self.p((u0 + u1) * 0.5, (v0 + v1) * 0.5),
			dir: self.u,
			half: vec2((u1 - u0).abs() * 0.5, (v1 - v0).abs() * 0.5),
		}
	}
}
