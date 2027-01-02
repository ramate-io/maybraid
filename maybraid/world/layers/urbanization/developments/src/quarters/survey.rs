//! Lightweight geometric checks for the quarter previews. The index is
//! built only on request. It covers solid blocks, arch sectors and the
//! round supports used for circulation, without simulating dynamics.
use super::*;
use bevy_math::vec3 as v;

// Index even the furnishings. A route tested against an unfurnished shell
// alone could put a table through a doorway when the page becomes resident.
pub struct Survey {
	parts: Vec<Instance>,
	bins: Vec<Vec<usize>>,
	radius: f32,
	height: f32,
}
pub(super) const R: f32 = 0.34;
// The taper scales the top radius only. Extending the height as well
// makes flared capitals below a floor obstruct the gallery above.
fn frustum_half(scale: Vec3, top: u16) -> Vec3 {
	let radius = (top as f32 / 1000.).max(1.);
	scale * v(radius, 0.5, radius)
}

impl Survey {
	fn cell(d: f32) -> usize {
		((d + 100.) / 4.).clamp(0., 49.) as usize
	}
	pub fn new(parts: Vec<Instance>) -> Self {
		Self::for_body(parts, R, 1.81)
	}
	pub(super) fn for_body(parts: Vec<Instance>, radius: f32, height: f32) -> Self {
		let mut bins = vec![Vec::new(); 2500];
		for (i, p) in parts.iter().enumerate() {
			let s = p.scale;
			let mut center = p.center;
			let half = match p.form {
				Form::Block | Form::Shard | Form::Palm(PalmSkin::Cushion) => s * 0.5,
				Form::Batter(_) => s * 0.52,
				// A narrow curved tread occupies only a small slice of its
				// disk. Bound that slice in local XY before binning it. The
				// inner-radius endpoints are the Y minima up to a half turn.
				Form::Arc { degrees, inner }
					if degrees <= 180 && (p.rotation * Vec3::Z).y.abs() > 0.99999 && s.x == s.y =>
				{
					let (sin, cos) = (degrees as f32 * 0.5).to_radians().sin_cos();
					let lo = s.y * inner as f32 * 0.01 * cos;
					center += p.rotation * Vec3::Y * ((s.y + lo) * 0.5);
					v(s.x * sin, (s.y - lo) * 0.5, s.z * 0.5) + Vec3::splat(0.14)
				}
				Form::Arc { .. } => s * v(1., 1., 0.5),
				Form::Frustum(top) => frustum_half(s, top),
				Form::Ledge | Form::RiverHouse => s,
				Form::Ellipsoid => s,
				Form::Ware(_) => s,
				_ => continue,
			};
			let extent = (p.rotation * Vec3::X).abs() * half.x
				+ (p.rotation * Vec3::Y).abs() * half.y
				+ (p.rotation * Vec3::Z).abs() * half.z
				+ Vec3::splat(radius);
			let (lo, hi) = (center - extent, center + extent);
			for ix in Self::cell(lo.x)..=Self::cell(hi.x) {
				for iz in Self::cell(lo.z)..=Self::cell(hi.z) {
					bins[ix + 50 * iz].push(i);
				}
			}
		}
		Self { parts, bins, radius, height }
	}
	fn nearby(&self, at: Vec3) -> impl Iterator<Item = &Instance> {
		self.bins[Self::cell(at.x) + 50 * Self::cell(at.z)]
			.iter()
			.map(|&i| &self.parts[i])
	}

	/// Project a short horizontal stride onto the highest reachable surface.
	pub fn step(&self, at: Vec3) -> Option<Vec3> {
		let mut y = f32::NEG_INFINITY;
		for p in self.nearby(at) {
			let s = p.scale;
			let up = p.rotation.inverse() * Vec3::Y;
			let d = p.rotation.inverse() * (at - p.center);
			let delta = match p.form {
				Form::Block
					if up.y > 0.99999
						&& d.x.abs() <= s.x * 0.5 + 0.001
						&& d.z.abs() <= s.z * 0.5 + 0.001 =>
				{
					s.y * 0.5 - d.y
				}
				Form::Frustum(1000) if up.y > 0.99999 && d.x.hypot(d.z) <= s.x => s.y * 0.5 - d.y,
				Form::Arc { degrees, inner } if up.z.abs() > 0.999 => {
					let r = d.truncate().length();
					if r < s.x * inner as f32 * 0.01
						|| r > s.x || d.x.atan2(d.y).abs()
						> (degrees as f32 * 0.5).to_radians() + 0.00001
					{
						continue;
					}
					s.z * 0.5 - d.z * up.z
				}
				_ => continue,
			};
			if delta.abs() <= 0.2 {
				y = y.max(at.y + delta);
			}
		}
		if !y.is_finite() {
			return None;
		}
		let foot = at.with_y(y);
		self.check(foot).ok().map(|_| foot)
	}

	fn check(&self, at: Vec3) -> Result<(), Option<&Instance>> {
		let mut supported = false;
		for p in self.nearby(at) {
			let d = p.rotation.inverse() * (at - p.center);
			let s = p.scale;
			let up = p.rotation.inverse() * Vec3::Y;
			let half = match p.form {
				Form::RiverHouse => {
					// Check the shell itself, including the carved jambs.
					let feet = d + RiverHouse::OFFSET;
					if feet.x.abs() <= s.x + self.radius && feet.z.abs() <= s.z + self.radius {
						for y in [0.21, 0.59, 1., 1.44, self.height] {
							let center = feet + Vec3::Y * y;
							for offset in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z, Vec3::ZERO] {
								if RiverHouse::field(center + self.radius * offset) < 0.035 {
									return Err(Some(p));
								}
							}
						}
					}
					continue;
				}
				Form::Arc { degrees, inner } => {
					// Horizontal terraces and stairs have their height along
					// local Z. Test the walker's full height against each rim.
					if up.z.abs() > 0.999 {
						let floor = -d.z * up.z;
						let radius = d.truncate().length();
						supported |= (floor + s.z * 0.5).abs() < 0.004
							&& radius >= s.x * inner as f32 * 0.01
							&& radius <= s.x && d.x.atan2(d.y).abs()
							<= (degrees as f32 * 0.5).to_radians() + 0.00001;
						if floor + s.z * 0.5 >= 0.201 && floor - s.z * 0.5 <= self.height {
							let r = d.truncate().length();
							if !(r < s.x * inner as f32 * 0.01 - self.radius
								|| r > s.x + self.radius || d.x.atan2(d.y).abs()
								> (degrees as f32 * 0.5).to_radians() + (self.radius / r).asin())
							{
								return Err(Some(p));
							}
						}
						continue;
					}
					// Test vertical arch sectors in their own plane. A box
					// around the vault would falsely block the whole nave.
					if d.z.abs() > s.z * 0.5 + self.radius {
						continue;
					}
					for rise in [0.24, 0.72, 1.2, self.height] {
						let h = (d + up * rise) / s;
						let r = h.truncate().length();
						let angle = h.x.atan2(h.y).abs();
						if !(r < inner as f32 * 0.01 - self.radius / s.x
							|| r > 1. + self.radius / s.x
							|| angle > (degrees as f32 * 0.5).to_radians() + self.radius / s.y)
						{
							return Err(Some(p));
						}
					}
					continue;
				}
				Form::Block => {
					if up.y > 0.99999
						&& d.x.abs() < s.x * 0.5 + 0.002
						&& d.z.abs() < s.z * 0.5 + 0.002
						&& (d.y - s.y * 0.5).abs() < 0.004
					{
						supported = true;
					}
					s * 0.5
				}
				Form::Frustum(1000) if up.y > 0.99999 => {
					let r = d.x.hypot(d.z);
					if r > s.x + self.radius {
						continue;
					}
					supported |= r <= s.x && (d.y - s.y * 0.5).abs() < 0.004;
					s * v(1., 0.5, 1.)
				}
				Form::Frustum(t) => frustum_half(s, t),
				Form::Ledge => s,
				Form::Ellipsoid | Form::Ware(_) => s,
				_ => s * 0.5,
			};
			let (mut lo, mut hi) = (0.201_f32, self.height);
			for k in 0..3 {
				let r = half[k] + self.radius * (1. - up[k] * up[k]).max(0.).sqrt();
				if up[k].abs() < 0.00001 {
					if d[k].abs() > r {
						hi = 0.;
						break;
					}
				} else {
					let mid = -d[k] / up[k];
					let spread = r / up[k].abs();
					lo = lo.max(mid - spread);
					hi = hi.min(mid + spread);
				}
			}
			if lo <= hi {
				return Err(Some(p));
			}
		}
		supported.then_some(()).ok_or(None)
	}
	/// Why a walker cannot stand at `at`, for diagnostics.
	pub fn obstruction(&self, at: Vec3) -> Option<Instance> {
		self.check(at).err().flatten().copied()
	}
	#[cfg(test)]
	pub(super) fn probe(&self, at: Vec3) {
		match self.check(at) {
			Ok(()) => (),
			Err(None) => panic!("no support at {at:?}"),
			Err(Some(p)) => panic!("{at:?} hits {p:?}"),
		}
	}
	#[cfg(test)]
	pub(super) fn line(&self, a: Vec3, b: Vec3) {
		let n = (a.distance(b) / 0.41).ceil().max(1.);
		for j in 0..=n as usize {
			self.probe(a.lerp(b, j as f32 / n));
		}
	}
}
