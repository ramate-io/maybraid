//! Masonry, planting and circulation shared by the temple-garden family.
use super::*;
use hollow::garth::{Lot, Roof};

pub(super) const BRONZE: u32 = brass(0xc08a45);
pub(super) const GILT: u32 = brass(0xe0ad5c);
pub(super) const VERDIGRIS: u32 = alloy(0x4f8a78);
pub(super) const TIMBER: u32 = wood(0x6b4130);
pub(super) const OAK: u32 = wood(0x9a6844);
pub(super) const WATER: u32 = Finish::Pool.tint(0x2f8a8c);
pub(super) const FALL: u32 = Finish::Spill.tint(0xbfe3e0);
pub(super) const FLAGS: u32 = Finish::StreetFlags.tint(0xcfae86);
pub(super) const PALE: u32 = flagstone(0xe2cba4);
pub(super) const SHADE: u32 = glaze(0x2a2f33);
pub(super) const EMBER: u32 = glow(0xffb65c);
pub(super) const TURF: u32 = matte(0x5d7a3a);
pub(super) const LEAVES: [u32; 4] = [0x3f6b38, 0x557f3c, 0x6f9142, 0x2f5a3c];
pub(super) const BLOOMS: [u32; 4] = [0xd8507a, 0xf0a23a, 0xf3e6d8, 0xa77ad0];
pub(super) const DYES: [u32; 4] = [0x9c3a2e, 0x23685f, 0xd39a3a, 0x3b4a7a];

/// Thickness that marks a visual tread. The collision bake replaces these
/// with one smooth ramp per [`Stairs::Flight`].
pub(super) const TREAD: f32 = Stairs::FLIGHT_TREAD;

/// One building era. Older work is darker, heavier and mossed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Era {
	pub wall: u32,
	pub base: u32,
	pub trim: u32,
	pub glaze: u32,
	pub accent: u32,
	pub metal: u32,
	pub old: bool,
}

impl Era {
	pub const COUNT: u32 = 5;
	pub fn of(i: u32) -> Self {
		match i % Self::COUNT {
			// Weathered basalt and moss-dark bronze.
			0 => Self {
				wall: ashlar(0x8a7a6c),
				base: basalt(0x4e4648),
				trim: stone(0xb3a088),
				glaze: tile(0x2f5d52),
				accent: tessera(0x7a4a32),
				metal: VERDIGRIS,
				old: true,
			},
			// Honey sandstone and verdigris copper.
			1 => Self {
				wall: ashlar(0xd2a56e),
				base: ashlar(0x9a6c4a),
				trim: marble(0xecd2a6),
				glaze: tile(0x3f8a78),
				accent: tessera(0x1f5f6a),
				metal: BRONZE,
				old: false,
			},
			// Rose tuff and deep blue tile.
			2 => Self {
				wall: ashlar(0xc48a72),
				base: basalt(0x6e4c4a),
				trim: stone(0xe6c2a4),
				glaze: tile(0x2c4f8a),
				accent: tessera(0x2f7a6a),
				metal: GILT,
				old: true,
			},
			// Ivory marble and gilt.
			3 => Self {
				wall: marble(0xeadcc0),
				base: ashlar(0xb8a48a),
				trim: marble(0xf6ecd8),
				glaze: tile(0x1f6f86),
				accent: tessera(0xa8452f),
				metal: GILT,
				old: false,
			},
			// Fired brick and saffron glaze.
			_ => Self {
				wall: ashlar(0xa85e40),
				base: basalt(0x5a4038),
				trim: stone(0xdcb48a),
				glaze: tile(0xc98a2e),
				accent: tessera(0x245e58),
				metal: BRONZE,
				old: false,
			},
		}
	}
}

/// Horizontal direction from `a` to `b` as a yaw that turns +Z onto it.
pub(super) fn yaw_of(d: Vec3) -> f32 {
	d.x.atan2(d.z)
}

/// A ten-stop circuit out along one side of `a..b` and back on the other.
pub(super) fn circuit(a: Vec3, b: Vec3, spread: f32) -> [Vec3; 10] {
	let side = (b - a).with_y(0.).normalize_or_zero().cross(Vec3::Y) * spread;
	std::array::from_fn(|i| {
		let (k, s) = if i < 5 { (i, 1.) } else { (9 - i, -1.) };
		a.lerp(b, k as f32 / 4.) + side * s
	})
}

/// A ten-stop loop around a rectangle.
pub(super) fn ring_walk(c: Vec3, hx: f32, hz: f32) -> [Vec3; 10] {
	[
		(-1., -1.),
		(0., -1.),
		(1., -1.),
		(1., -0.33),
		(1., 0.33),
		(1., 1.),
		(0., 1.),
		(-1., 1.),
		(-1., 0.33),
		(-1., -0.33),
	]
	.map(|(x, z)| c + v(x * hx, 0., z * hz))
}

impl Mason {
	pub fn u(&self, k: u32) -> f32 {
		self.hash.unit(k)
	}
	pub fn pick<T: Copy>(&self, k: u32, from: &[T]) -> T {
		from[((self.u(k) * from.len() as f32) as usize).min(from.len() - 1)]
	}

	/// Solid box between two corners in the current frame.
	pub fn slab(&mut self, x: [f32; 2], y: [f32; 2], z: [f32; 2], c: u32) {
		let lo = v(x[0].min(x[1]), y[0].min(y[1]), z[0].min(z[1]));
		let hi = v(x[0].max(x[1]), y[0].max(y[1]), z[0].max(z[1]));
		let size = hi - lo;
		if size.min_element() < 0.004 {
			return;
		}
		self.q.block(lo.midpoint(hi), size, c);
	}
	/// A walkable deck whose top is `top`.
	pub fn deck(&mut self, x: [f32; 2], z: [f32; 2], top: f32, depth: f32, c: u32) {
		self.slab(x, [top - depth, top], z, c);
	}
	/// A deck with one rectangular opening.
	pub fn pierced(&mut self, x: [f32; 2], z: [f32; 2], hole: [f32; 4], top: f32, d: f32, c: u32) {
		let [x0, x1, z0, z1] = hole;
		self.deck(x, [z[0], z0], top, d, c);
		self.deck(x, [z1, z[1]], top, d, c);
		self.deck([x[0], x0], [z0, z1], top, d, c);
		self.deck([x1, x[1]], [z0, z1], top, d, c);
	}
	pub fn within(&mut self, at: Vec3, yaw: f32, build: impl FnOnce(&mut Self)) {
		let parent = (self.q.origin, self.q.rotation);
		self.q.origin = self.q.point(at);
		self.q.rotation *= Quat::from_rotation_y(yaw);
		build(self);
		(self.q.origin, self.q.rotation) = parent;
	}

	/// A wall along X or Z with doorways given as (centre, width, head).
	#[allow(clippy::too_many_arguments)]
	pub fn wall(
		&mut self,
		a: Vec2,
		b: Vec2,
		y: [f32; 2],
		thick: f32,
		doors: &[(f32, f32, f32)],
		c: u32,
	) {
		let d = b - a;
		let len = d.length();
		if len < 0.05 {
			return;
		}
		let mid = a.midpoint(b);
		let mut cuts: Vec<_> = doors.to_vec();
		cuts.sort_by(|p, q| p.0.total_cmp(&q.0));
		self.within(v(mid.x, 0., mid.y), d.x.atan2(d.y), |m| {
			let t = [-thick * 0.5, thick * 0.5];
			let mut from = 0.;
			for (at, w, head) in cuts {
				let (s, e) = ((at - w * 0.5).max(from), (at + w * 0.5).min(len));
				m.slab(t, y, [from - len * 0.5, s - len * 0.5], c);
				m.slab(t, [(y[0] + head).min(y[1]), y[1]], [s - len * 0.5, e - len * 0.5], c);
				from = e;
			}
			m.slab(t, y, [from - len * 0.5, len * 0.5], c);
		});
	}

	/// A straight flight climbing from `a` to `b`, both on the walking line.
	/// `solid` fills down to that level; otherwise treads ride on stringers.
	pub fn flight(&mut self, a: Vec3, b: Vec3, width: f32, solid: Option<f32>, c: u32) {
		let rise = b.y - a.y;
		let d = (b - a).with_y(0.);
		let run = d.length();
		if rise <= 0.01 || run < 0.1 {
			return;
		}
		let yaw = yaw_of(d);
		self.within(a, yaw, |m| {
			let pitch = Quat::from_rotation_x(-rise.atan2(run));
			let slope = run.hypot(rise);
			let mid = v(0., rise * 0.5, run * 0.5);
			if m.far {
				m.q.rot(mid - pitch * Vec3::Y * 0.2, v(width, 0.4, slope), pitch, c);
				return;
			}
			let n = (rise / 0.185).ceil().max(1.) as usize;
			let (r, t) = (rise / n as f32, run / n as f32);
			for i in 0..n {
				let top = r * (i + 1) as f32;
				let z = t * (i as f32 + 0.5);
				m.q.block(v(0., top - TREAD * 0.5, z), v(width, TREAD, t), c);
			}
			if let Some(floor) = solid {
				// Keep the fill under the ramp so it never meets a foot.
				let fill = floor - a.y;
				let chunks = (run / 1.2).ceil() as usize;
				for i in 0..chunks {
					let z0 = run * i as f32 / chunks as f32;
					let z1 = run * (i + 1) as f32 / chunks as f32;
					let top = rise * z0 / run - 0.2;
					m.slab([-width * 0.5 + 0.02, width * 0.5 - 0.02], [fill, top], [z0, z1], c);
				}
			} else {
				for s in [-1., 1.] {
					m.q.rot(
						mid + v(s * (width * 0.5 - 0.15), 0., 0.) - pitch * Vec3::Y * 0.42,
						v(0.3, 0.36, slope),
						pitch,
						c,
					);
				}
			}
			let at = m.q.point(Vec3::ZERO);
			let rotation = m.q.rotation;
			m.q.landings.push(Landing {
				at,
				rotation,
				level: 0,
				levels: 2,
				rise,
				stairs: Stairs::Flight(run, width, false),
			});
		});
	}
	/// Let a resident use the most recent flight.
	pub fn patrolled(&mut self) {
		if let Some(Landing { stairs: Stairs::Flight(.., patrol), .. }) = self.q.landings.last_mut()
		{
			*patrol = true;
		}
	}

	/// A masonry parapet on the line from `a` to `b`.
	pub fn parapet(&mut self, a: Vec3, b: Vec3, era: Era) {
		self.rail(a, b, 1.0, 0.3, era.wall, era.trim);
	}
	pub fn rail(&mut self, a: Vec3, b: Vec3, h: f32, t: f32, body: u32, cap: u32) {
		let d = b - a;
		let len = d.xz().length();
		if len < 0.1 {
			return;
		}
		let mid = a.midpoint(b);
		let r = Quat::from_rotation_y(yaw_of(d)) * Quat::from_rotation_x(-d.y.atan2(len));
		let l = d.length();
		self.q.rot(mid + Vec3::Y * (h * 0.5 - 0.05), v(t, h - 0.1, l), r, body);
		if !self.far {
			self.q.rot(mid + Vec3::Y * (h - 0.05), v(t + 0.1, 0.1, l + 0.04), r, cap);
		}
	}
	/// A parapet carrying a trough of planting that spills over `out`.
	pub fn planted_parapet(&mut self, a: Vec3, b: Vec3, out: Vec3, era: Era, k: u32) {
		self.rail(a, b, 0.95, 0.5, era.wall, era.trim);
		let len = a.distance(b);
		let n = (len / if self.far { 4. } else { 1.5 }).ceil().max(1.) as usize;
		for i in 0..n {
			let p = a.lerp(b, (i as f32 + 0.5) / n as f32);
			let s = self.u(k + i as u32 * 7);
			let leaf = LEAVES[(s * 3.99) as usize];
			if self.far {
				self.q.ball(p + Vec3::Y * 1.15, v(1.6, 0.6, 1.6), leaf);
				continue;
			}
			self.q.ball(p + Vec3::Y * 1.12, v(0.62, 0.36, 0.62), matte(leaf));
			self.q.foliage(
				p + Vec3::Y * 1.25,
				v(0.7, 0.55, 0.7),
				Quat::from_rotation_y(s * 6.),
				leaf,
			);
			if i % 2 == 0 {
				let drop = 0.8 + 1.6 * self.u(k + 3 + i as u32);
				let hang = p + out * 0.36 + Vec3::Y * (1.0 - drop * 0.5);
				let tint = if s < 0.3 { BLOOMS[(k as usize + i) % 4] } else { leaf };
				self.q.ball(hang, v(0.42, drop * 0.55, 0.42), matte(tint));
			}
		}
	}

	pub fn shrub(&mut self, at: Vec3, r: f32, k: u32) {
		let s = self.u(k);
		let leaf = LEAVES[(s * 3.99) as usize];
		self.q.ball(at + Vec3::Y * r * 0.55, v(r, r * 0.75, r), matte(leaf));
		if self.far {
			return;
		}
		self.q.foliage(
			at + Vec3::Y * r * 0.7,
			v(r * 1.1, r * 0.9, r * 1.1),
			Quat::from_rotation_y(s * TAU),
			leaf,
		);
		if s > 0.55 {
			let bloom = BLOOMS[(k % 4) as usize];
			for j in 0..3 {
				let a = s * 9. + j as f32 * 2.1;
				self.q.ball(
					at + v(a.cos() * r * 0.6, r * (0.95 + 0.1 * j as f32), a.sin() * r * 0.6),
					Vec3::splat(r * 0.24),
					matte(bloom),
				);
			}
		}
	}
	/// A slender cypress. Its trunk is solid; the foliage is not.
	pub fn cypress(&mut self, at: Vec3, h: f32) {
		let r = h * 0.13;
		self.q.cylinder(at + Vec3::Y * 0.6, 0.16, 1.2, TIMBER);
		self.q.ball(at + Vec3::Y * (h * 0.5 + 0.4), v(r, h * 0.5, r), matte(0x2c4f34));
		if !self.far {
			self.q
				.ball(at + Vec3::Y * (h * 0.42), v(r * 1.15, h * 0.3, r * 1.1), matte(0x365c38));
		}
	}
	/// A broad tree. Near the viewer Chico grows it; far away a proxy stands in.
	pub fn tree(&mut self, at: Vec3, k: u32) {
		let p = self.q.point(at);
		if self.far {
			let h = 4.5 + 2.5 * self.u(k);
			self.q.block(at + Vec3::Y * h * 0.4, v(0.5, h * 0.8, 0.5), 0x5b3b29);
			let leaf = if self.u(k + 1) < 0.15 { 0xd99a9a } else { LEAVES[(k % 3) as usize] };
			self.q.ball(at + Vec3::Y * h, v(3.0, 2.4, 3.0), leaf);
		} else {
			self.q.trees.push(p);
		}
	}
	pub fn sapling(&mut self, at: Vec3, k: u32) {
		if self.far {
			self.q.ball(at + Vec3::Y * 2.2, v(1.5, 1.6, 1.5), LEAVES[(k % 3) as usize]);
		} else {
			let p = self.q.point(at);
			self.q.saplings.push(p);
		}
	}
	/// Raised bed with planting.
	pub fn bed(&mut self, x: [f32; 2], z: [f32; 2], y: f32, era: Era, k: u32) {
		self.slab(x, [y, y + 0.5], z, era.base);
		let (x0, x1, z0, z1) = (x[0].min(x[1]), x[0].max(x[1]), z[0].min(z[1]), z[0].max(z[1]));
		self.slab([x0 + 0.2, x1 - 0.2], [y + 0.5, y + 0.56], [z0 + 0.2, z1 - 0.2], TURF);
		let step = if self.far { 4. } else { 1.7 };
		let nx = ((x1 - x0) / step).floor().max(1.) as u32;
		let nz = ((z1 - z0) / step).floor().max(1.) as u32;
		for i in 0..nx {
			for j in 0..nz {
				let key = k + i * 31 + j * 7;
				let px = x0 + (i as f32 + 0.5) * (x1 - x0) / nx as f32;
				let pz = z0 + (j as f32 + 0.5) * (z1 - z0) / nz as f32;
				let r = (0.55 + 0.3 * self.u(key)).min((x1 - x0).min(z1 - z0) * 0.5);
				self.shrub(v(px, y + 0.5, pz), r, key);
			}
		}
	}
	/// A walled pool with its water surface at `y + 0.45`.
	pub fn pool(&mut self, x: [f32; 2], z: [f32; 2], y: f32, era: Era) {
		let (x0, x1, z0, z1) = (x[0].min(x[1]), x[0].max(x[1]), z[0].min(z[1]), z[0].max(z[1]));
		let t = 0.35;
		self.slab([x0, x1], [y, y + 0.6], [z0, z0 + t], era.trim);
		self.slab([x0, x1], [y, y + 0.6], [z1 - t, z1], era.trim);
		self.slab([x0, x0 + t], [y, y + 0.6], [z0 + t, z1 - t], era.trim);
		self.slab([x1 - t, x1], [y, y + 0.6], [z0 + t, z1 - t], era.trim);
		self.slab([x0 + t, x1 - t], [y, y + 0.45], [z0 + t, z1 - t], WATER);
		if !self.far {
			self.slab([x0 - 0.03, x1 + 0.03], [y + 0.12, y + 0.3], [z0 - 0.03, z0], era.accent);
			self.slab([x0 - 0.03, x1 + 0.03], [y + 0.12, y + 0.3], [z1, z1 + 0.03], era.accent);
		}
	}
	pub fn fountain(&mut self, at: Vec3, r: f32, era: Era) {
		self.q.cylinder(at + Vec3::Y * 0.3, r, 0.6, era.trim);
		self.q.cylinder(at + Vec3::Y * 0.61, r - 0.3, 0.04, WATER);
		self.q.cylinder(at + Vec3::Y * 1.2, r * 0.14, 1.4, era.wall);
		self.q.cone(at + Vec3::Y * 2.0, r * 0.15, r * 0.45, 0.4, era.glaze);
		self.q.ball(at + Vec3::Y * 2.45, Vec3::splat(r * 0.13), era.metal);
	}
	/// A flush rill that can be stepped across.
	pub fn rill(&mut self, a: Vec3, b: Vec3, w: f32, era: Era) {
		let d = b - a;
		let len = d.xz().length();
		if len < 0.1 {
			return;
		}
		let r = Quat::from_rotation_y(yaw_of(d)) * Quat::from_rotation_x(-d.y.atan2(len));
		let mid = a.midpoint(b);
		self.q.rot(mid + Vec3::Y * 0.015, v(w, 0.03, d.length()), r, WATER);
		if !self.far {
			for s in [-1., 1.] {
				self.q.rot(
					mid + r * v(s * (w * 0.5 + 0.08), 0.02, 0.),
					v(0.16, 0.04, d.length()),
					r,
					era.accent,
				);
			}
		}
	}
	/// A raised channel. `a` and `b` lie on the water surface.
	pub fn channel(&mut self, a: Vec3, b: Vec3, w: f32, era: Era) {
		let d = b - a;
		let len = d.xz().length();
		if len < 0.1 {
			return;
		}
		let r = Quat::from_rotation_y(yaw_of(d)) * Quat::from_rotation_x(-d.y.atan2(len));
		let mid = a.midpoint(b);
		let l = d.length();
		self.q.rot(mid + r * v(0., -0.4, 0.), v(w + 0.6, 0.5, l), r, era.wall);
		self.q.rot(mid + r * v(0., -0.08, 0.), v(w, 0.16, l), r, WATER);
		for s in [-1., 1.] {
			self.q
				.rot(mid + r * v(s * (w * 0.5 + 0.15), 0.0, 0.), v(0.3, 0.4, l), r, era.trim);
		}
	}
	/// A falling sheet of water.
	pub fn fall(&mut self, top: Vec3, bottom: f32, w: f32, yaw: f32) {
		let h = top.y - bottom;
		if h < 0.1 {
			return;
		}
		self.q.rot(
			top - Vec3::Y * h * 0.5,
			v(w, h, 0.12),
			Quat::from_rotation_y(yaw),
			if self.far { 0xcfe8e6 } else { FALL },
		);
	}

	/// Timber pergola over a rectangle, grown over with vines.
	pub fn trellis(&mut self, x: [f32; 2], z: [f32; 2], y: f32, h: f32, k: u32) {
		let (x0, x1, z0, z1) = (x[0].min(x[1]), x[0].max(x[1]), z[0].min(z[1]), z[0].max(z[1]));
		if self.far {
			self.slab([x0, x1], [y + h, y + h + 0.4], [z0, z1], 0x4f7a3a);
			return;
		}
		let along_x = x1 - x0 >= z1 - z0;
		let (len, span) = if along_x { (x1 - x0, z1 - z0) } else { (z1 - z0, x1 - x0) };
		let c = v((x0 + x1) * 0.5, y, (z0 + z1) * 0.5);
		self.within(c, if along_x { FRAC_PI_2 } else { 0. }, |m| {
			let posts = (len / 4.).ceil().max(1.) as usize;
			for i in 0..=posts {
				let pz = -len * 0.5 + 0.15 + (len - 0.3) * i as f32 / posts as f32;
				for s in [-1., 1.] {
					m.q.block(v(s * (span * 0.5 - 0.15), h * 0.5, pz), v(0.24, h, 0.24), TIMBER);
				}
			}
			for s in [-1., 1.] {
				m.q.block(v(s * (span * 0.5 - 0.15), h, 0.), v(0.2, 0.26, len), TIMBER);
			}
			let slats = (len / 0.9).ceil() as usize;
			for i in 0..=slats {
				let pz = -len * 0.5 + len * i as f32 / slats as f32;
				m.q.block(v(0., h + 0.2, pz), v(span + 0.5, 0.14, 0.12), OAK);
				if i % 2 == 0 {
					let s = m.u(k + i as u32);
					let leaf = if s < 0.2 { BLOOMS[3] } else { LEAVES[(s * 3.99) as usize] };
					m.q.ball(
						v((s - 0.5) * span * 0.6, h + 0.35, pz),
						v(span * 0.32, 0.3, 0.9),
						matte(leaf),
					);
				}
			}
		});
	}

	pub fn column(&mut self, at: Vec3, r: f32, h: f32, era: Era) {
		self.q.cylinder(at + Vec3::Y * h * 0.5, r, h, era.trim);
		if !self.far {
			self.q.block(at + Vec3::Y * 0.2, v(r * 2.5, 0.4, r * 2.5), era.base);
			self.q.block(at + Vec3::Y * (h - 0.2), v(r * 2.7, 0.4, r * 2.7), era.accent);
		}
	}
	/// A round-headed arch spanning local X between two springing points.
	pub fn arch(&mut self, at: Vec3, half: f32, depth: f32, yaw: f32, c: u32) {
		self.q.arc(at, v(half, half, depth), Quat::from_rotation_y(yaw), 180, 80, c);
	}
	/// An arcade from `a` to `b` with a beam at `top`.
	pub fn arcade(&mut self, a: Vec3, b: Vec3, top: f32, era: Era) {
		let d = b - a;
		let len = d.xz().length();
		let n = (len / 4.).round().max(1.) as usize;
		let bay = len / n as f32;
		let spring = (top - bay * 0.5 - 0.3).max(2.4);
		self.within(a, yaw_of(d), |m| {
			for i in 0..=n {
				m.column(v(0., 0., bay * i as f32), 0.28, spring, era);
			}
			for i in 0..n {
				if !m.far {
					m.arch(
						v(0., spring, bay * (i as f32 + 0.5)),
						bay * 0.5,
						0.5,
						FRAC_PI_2,
						era.wall,
					);
				}
			}
			m.slab([-0.35, 0.35], [top - 0.5, top], [-0.3, len + 0.3], era.wall);
		});
	}

	pub fn lamp(&mut self, at: Vec3) {
		if self.far {
			return;
		}
		self.q.cylinder(at + Vec3::Y * 1.5, 0.1, 3.0, BRONZE);
		self.q.cylinder(at + Vec3::Y * 0.25, 0.25, 0.5, basalt(0x5a504c));
		self.q.ball(at + Vec3::Y * 3.25, v(0.26, 0.34, 0.26), EMBER);
		self.q.cone(at + Vec3::Y * 3.7, 0.36, 0.05, 0.4, BRONZE);
	}
	pub fn bench(&mut self, at: Vec3, yaw: f32) {
		if self.far {
			return;
		}
		self.within(at, yaw, |m| {
			m.q.block(v(0., 0.22, 0.), v(1.8, 0.44, 0.5), ashlar(0xa08a70));
			m.q.block(v(0., 0.48, 0.), v(2.2, 0.1, 0.6), OAK);
		});
	}
	pub fn light(&mut self, at: Vec3, power: f32, range: f32) {
		if !self.far {
			self.q.light(at, 0xffc98a, power, range);
		}
	}
	pub fn view(&mut self, name: &'static str, eye: Vec3, target: Vec3, fov: f32) {
		if !self.far {
			self.q.view(name, eye, target, fov);
		}
	}
	pub fn walk(&mut self, path: [Vec3; 10]) {
		if !self.far {
			let path = path.map(|p| self.q.point(p));
			self.q.court_walks.push(path);
		}
	}

	/// One inhabited house. Its door faces local -Z of `yaw`.
	#[allow(clippy::too_many_arguments)]
	pub fn home(&mut self, at: Vec3, yaw: f32, a: f32, b: f32, lofts: u8, roof: Roof, tone: u32) {
		let (sin, cos) = {
			let f = self.q.rotation * (Quat::from_rotation_y(yaw) * Vec3::Z);
			(f.x, f.z)
		};
		self.homes
			.push(Lot { at: self.q.point(at), yaw: sin.atan2(cos), a, b, lofts, roof, tone });
	}

	/// A party-wall row along the front line `a..b`. Doors face `face`.
	/// Houses extend `depth` behind the line.
	#[allow(clippy::too_many_arguments)]
	pub fn row(
		&mut self,
		a: Vec3,
		b: Vec3,
		face: Vec2,
		depth: f32,
		lofts: (u8, u8),
		roof: Roof,
		k: u32,
	) {
		let d = b - a;
		let len = d.xz().length();
		if len < 6.6 {
			return;
		}
		let n = (len / 7.6).round().max(1.) as usize;
		let w = len / n as f32;
		// Local -Z of the house must point along `face`.
		let back = v(-face.x, 0., -face.y);
		let yaw = yaw_of(back);
		for i in 0..n {
			let key = k + i as u32 * 13;
			let span = (lofts.1 - lofts.0) as f32 + 0.999;
			let count = lofts.0 + (self.u(key) * span) as u8;
			let at = a + d * ((i as f32 + 0.5) / n as f32) + back * depth * 0.5;
			let roof = match roof {
				Roof::Mixed => self.pick(
					key + 1,
					&[Roof::Garden, Roof::Garden, Roof::Dome, Roof::Tile, Roof::Kiosk],
				),
				other => other,
			};
			let tone =
				self.pick(key + 2, &[0xe6d2ae, 0xd9b48a, 0xeadfc8, 0xcfa07a, 0xd8c0a0, 0xc9b8a0]);
			self.home(at, yaw, w * 0.5, depth * 0.5, count.min(4), roof, tone);
		}
	}
}
