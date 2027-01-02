//! The merchant house. A quay door and an inland door share one work
//! aisle. Open windows on every loft look back across the water.
use super::*;

const WALLS: [u32; 8] =
	[0xe6d6b8, 0xc98a5e, 0xa9bdb4, 0xd9b27a, 0xb8654a, 0x8fa3ad, 0xe0c9a0, 0xc7a48c];
const ROOFS: [u32; 6] = [0x2c6a66, 0x3b4658, 0x9c4a32, 0x35505a, 0x7a4a3a, 0x4b6b5c];

#[derive(Clone, Copy, Debug)]
pub(super) struct Lot {
	pub home: Home,
	/// Ground door onto the inland side.
	pub rear: bool,
	/// First-floor door at the front, opening onto a gallery.
	pub gallery: bool,
	/// Extra decorative crown above the top loft, in metres.
	pub crown: f32,
	/// Neighbour on the local -X and +X sides.
	pub joined: [bool; 2],
	/// 0 merchant, 1 dwelling, 2 bonded store, 3 gatehouse.
	pub look: u8,
}

pub(super) fn lofts(home: Home, k: SeededHash) -> (u8, f32) {
	home.lofts(k)
}

pub(super) fn roof(home: Home, k: SeededHash) -> f32 {
	let (n, rise) = lofts(home, k);
	EAVES + f32::from(n) * rise
}

/// Distance of the walking line from the front and rear walls on a landing.
pub(super) const LANDING: f32 = 0.86;

/// Walk up one storey from the front of the room and back to its aisle.
pub(super) fn climb(h: Home, k: SeededHash, low: f32, y: f32) -> Vec<Vec3> {
	let (start, turn) = (-h.b + LANDING, h.b - LANDING);
	let mid = (low + y) * 0.5;
	let low = low.max(0.034);
	let mut path = vec![];
	if stairs::Plan::for_home(h, k) == stairs::Plan::Corner {
		let (exit, aisle) = (-h.a + 1.0, h.b - 2.35);
		path.extend([
			h.world(h.a - 0.82, low, start),
			h.world(h.a - 0.82, mid, turn),
			h.world(exit, y, turn),
			h.world(exit, y, aisle),
			h.world(-0.67, y, aisle),
		]);
	} else {
		path.extend([
			h.world(h.a - 0.76, low, start),
			h.world(h.a - 0.76, mid, turn),
			h.world(h.a - 2.03, mid, turn),
			h.world(h.a - 2.03, y, start),
		]);
	}
	path.push(h.world(-0.67, y, start));
	path
}

pub(super) fn hash(seed: u32, i: usize) -> SeededHash {
	SeededHash::new(seed.wrapping_add(3571 * i as u32))
}

/// Wall along X at `z` from -a to a, with rectangular openings
/// `(center, half width, sill, head)` sorted by center.
fn pierced(
	q: &mut Quarter,
	a: f32,
	z: f32,
	y0: f32,
	y1: f32,
	holes: &[(f32, f32, f32, f32)],
	c: u32,
) {
	let t = 0.06;
	let mut x = -a;
	for &(m, w, sill, head) in holes {
		slab(q, v(x, y0, z - t), v(m - w, y1, z + t), c);
		slab(q, v(m - w, y0, z - t), v(m + w, y0 + sill, z + t), c);
		slab(q, v(m - w, y0 + head, z - t), v(m + w, y1, z + t), c);
		x = m + w;
	}
	slab(q, v(x, y0, z - t), v(a, y1, z + t), c);
}

fn window(
	q: &mut Quarter,
	m: f32,
	w: f32,
	y: f32,
	sill: f32,
	head: f32,
	z: f32,
	out: f32,
	trim: u32,
	lit: bool,
) {
	let mid = y + (sill + head) * 0.5;
	let tall = head - sill;
	q.block(v(m, y + sill, z + out * 0.12), v(2. * w + 0.3, 0.12, 0.34), COPING);
	q.block(v(m, y + head + 0.08, z + out * 0.06), v(2. * w + 0.3, 0.16, 0.3), trim);
	q.block(v(m, mid, z), v(0.05, tall, 0.05), OAK);
	q.block(v(m, y + head - tall * 0.3, z), v(2. * w, 0.05, 0.05), OAK);
	for s in [-1., 1.] {
		q.block(v(m + s * (w + 0.3), mid, z + out * 0.14), v(0.5, tall, 0.05), trim);
	}
	if lit {
		q.block(v(m, y + head - 0.05, z - out * 0.12), v(2. * w - 0.1, 0.05, 0.04), LAMP);
	}
}

fn doorway(q: &mut Quarter, m: f32, w: f32, y: f32, head: f32, z: f32, out: f32, trim: u32) {
	for s in [-1., 1.] {
		q.block(v(m + s * (w + 0.08), y + head * 0.5, z + out * 0.1), v(0.16, head, 0.2), OAK);
	}
	q.block(v(m, y + head + 0.1, z + out * 0.06), v(2. * w + 0.5, 0.2, 0.34), trim);
}

impl Lot {
	fn wall(self, k: SeededHash) -> u32 {
		match self.look {
			2 => pick(k, 81, &[0xa65a40, 0x8f5444, 0xb07a56]),
			3 => pick(k, 81, &[0x6a5a5c, 0x5c5f6a, 0x7a5a50]),
			_ => pick(k, 81, &WALLS),
		}
	}

	pub(super) fn build(self, q: &mut Quarter, k: SeededHash, trade: u32, distant: bool) {
		let h = self.home;
		let (a, b, s) = (h.a, h.b, h.side);
		let (n, rise) = lofts(h, k);
		let top = roof(h, k);
		let wall = self.wall(k);
		let skin = match self.look {
			2 => Finish::Cast.tint(wall),
			3 => Finish::Slate.tint(wall),
			_ => Finish::WornLime.tint(wall),
		};
		let paint = [0x23605c, 0x8e3b2c, 0x2a4566, 0x6b4a2e][trade as usize % 4];
		let trim = lacquer(paint);
		let tile_c = if self.look == 3 { 0x3a3644 } else { pick(k, 291, &ROOFS) };
		let front = -b + 0.06;
		let back = b - 0.06;
		let rear_x = -0.67 * s;
		let floor_y = |j: u8| EAVES + f32::from(j) * rise;

		if distant {
			q.block(v(0., top * 0.5, 0.), v(2. * a, top, 2. * b), wall);
			q.block(v(0., 1.3, -b), v(1.7 * a, 2.4, 0.2), 0x4a3328);
			for j in 0..n {
				let y = floor_y(j) + rise * 0.52;
				q.block(v(0., y, -b), v(1.4 * a, rise * 0.5, 0.2), paint);
				q.block(v(0., y, b), v(1.2 * a, rise * 0.45, 0.2), 0x4a4040);
			}
		} else {
			q.block(v(0., 0.017, 0.), v(2. * a, 0.034, 2. * b), wood(0xa87450));
			// Ground floor: quay door between two shop windows.
			let bay = (a + 1.0) * 0.5;
			let bw = ((a - 1.0) * 0.5 - 0.45).clamp(0.3, 0.9);
			let holes = [(-bay, bw, 0.8, 2.2), (0., 0.95, 0., 2.4), (bay, bw, 0.8, 2.2)];
			pierced(q, a, front, 0., EAVES, &holes, skin);
			doorway(q, 0., 0.95, 0., 2.4, front, -1., trim);
			for m in [-bay, bay] {
				q.block(v(m, 0.8, front - 0.12), v(2. * bw + 0.2, 0.1, 0.34), CEDAR);
				q.block(v(m, 1.5, front), v(0.05, 1.4, 0.05), OAK);
				q.block(v(m, 2.26, front - 0.08), v(2. * bw + 0.2, 0.12, 0.3), trim);
			}
			if self.rear {
				pierced(q, a, back, 0., EAVES, &[(rear_x, 0.68, 0., 2.3)], skin);
				doorway(q, rear_x, 0.68, 0., 2.3, back, 1., trim);
			} else {
				pierced(q, a, back, 0., EAVES, &[(rear_x, 0.7, 0.9, 2.1)], skin);
				window(q, rear_x, 0.7, 0., 0.9, 2.1, back, 1., trim, false);
			}
			q.group(Detail::Facade, |q| {
				shop::frontage(q, k, b * 2., trade);
				if self.look == 0 && !self.gallery && k.unit(77) < 0.55 {
					let dye = pick(k, 78, &DYES);
					for i in -3..=3 {
						let c = cloth(if i % 2 == 0 { dye } else { 0xead7b0 });
						q.rot(
							v(i as f32 * 0.62, 2.72, -b - 0.5),
							v(0.62, 0.04, 1.05),
							Quat::from_rotation_x(-0.3),
							c,
						);
					}
				}
			});
			for j in 0..n {
				let y = floor_y(j);
				let base = if j == 0 { 0. } else { y - rise };
				q.section(Vec3::Y * base, 0., |q| {
					stairs::Plan::for_home(h, k).build(q, h, y - base, j == 0, j + 1 == n);
				});
				let head = (rise - 0.4).min(2.2);
				let lit = k.unit(400 + u32::from(j)) < 0.35;
				if j == 0 && self.gallery {
					let m = -s * (a * 0.62);
					let mut holes = [(0., 0.75, 0., head.min(2.15)), (m, 0.55, 0.85, head)];
					holes.sort_by(|p, r| p.0.total_cmp(&r.0));
					pierced(q, a, front, y, y + rise, &holes, skin);
					doorway(q, 0., 0.75, y, head.min(2.15), front, -1., trim);
					window(q, m, 0.55, y, 0.85, head, front, -1., trim, lit);
				} else if self.look == 2 {
					// Loading doors stacked under the hoist beam.
					let m = -s * 0.6;
					pierced(q, a, front, y, y + rise, &[(m, 0.9, 0.5, head)], skin);
					q.block(v(m, y + 0.5 + 0.5, front), v(1.8, 0.06, 0.06), IRON);
					q.block(v(m, y + head + 0.1, front - 0.1), v(2.2, 0.2, 0.4), COPING);
					for e in [-1., 1.] {
						q.block(
							v(m + e * 1.35, y + (0.5 + head) * 0.5, front - 0.14),
							v(0.85, head - 0.5, 0.06),
							trim,
						);
					}
				} else {
					let holes = [(-a * 0.5, 0.7, 0.85, head), (a * 0.5, 0.7, 0.85, head)];
					pierced(q, a, front, y, y + rise, &holes, skin);
					for (m, w, sill, hd) in holes {
						window(q, m, w, y, sill, hd, front, -1., trim, lit);
					}
					if j == 0 && k.unit(125) < 0.4 {
						q.block(v(-a * 0.5, y + 0.72, -b - 0.28), v(1.7, 0.3, 0.36), trim);
						shrub(q, v(-a * 0.5, y + 0.7, -b - 0.28), 0.4, trade);
					}
				}
				q.block(v(0., y, front - 0.12), v(2. * a, 0.16, 0.12), COPING);
				let m = -s * a * 0.47;
				let w = (a * 0.61).min(1.67) * 0.5;
				let rhead = (rise - 0.44).min(2.03);
				let w = w.min(0.7);
				let mut holes = [(m, w, 0.75, rhead), (s * a * 0.12, 0.5, 0.75, rhead)];
				holes.sort_by(|p, r| p.0.total_cmp(&r.0));
				pierced(q, a, back, y, y + rise, &holes, skin);
				for (m, w, sill, hd) in holes {
					window(q, m, w, y, sill, hd, back, 1., trim, false);
				}
				q.block(v(0., y, back + 0.12), v(2. * a, 0.16, 0.12), COPING);
			}
			q.block(v(0., top - 0.09, 0.), v(2. * a, 0.18, 2. * b), wood(0x8a5c40));
			// Exposed flanks. Shared party walls belong to the row.
			for (i, e) in [-1., 1.].into_iter().enumerate() {
				if !self.joined[i] {
					q.block(v(e * (a - 0.06), top * 0.5, 0.), v(0.12, top, 2. * b), skin);
					for j in 0..n {
						let y = floor_y(j) + rise * 0.55;
						q.block(v(e * (a + 0.02), y, 0.), v(0.06, 1.3, 1.6), GLASS);
						q.block(v(e * (a + 0.06), y - 0.7, 0.), v(0.2, 0.1, 1.9), COPING);
					}
				}
			}
		}
		self.crown_roof(q, k, top, tone(skin, distant), tone(glaze(tile_c), distant), distant);
	}

	fn crown_roof(
		self,
		q: &mut Quarter,
		k: SeededHash,
		top: f32,
		skin: u32,
		cover: u32,
		distant: bool,
	) {
		let (a, b) = (self.home.a, self.home.b);
		let mut y = top;
		if self.crown > 0. {
			// A closed lantern stage marks gatehouses and lock towers.
			let c = self.crown;
			q.block(v(0., y + c * 0.5, 0.), v(2. * a - 0.6, c, 2. * b - 0.6), skin);
			let bands = (c / 3.).floor().max(1.) as i32;
			for i in 0..bands {
				let m = y + (i as f32 + 0.5) * c / bands as f32;
				q.block(v(0., m, 0.), v(a * 1.1, 1.5, 2. * b - 0.5), tone(GLASS, distant));
				q.block(v(0., m, 0.), v(2. * a - 0.5, 1.5, b * 1.1), tone(GLASS, distant));
			}
			y += c;
			q.block(v(0., y, 0.), v(2. * a, 0.4, 2. * b), tone(COPING, distant));
			let r = a.min(b);
			q.cylinder(v(0., y + 1., 0.), r * 0.8, 2., tone(GLASS, distant));
			q.cone(v(0., y + 2. + r * 0.9, 0.), r, 0.15, r * 1.8, cover);
			q.cylinder(v(0., y + 2. + r * 1.8 + 0.8, 0.), 0.1, 2., tone(COPPER, distant));
			if !distant {
				q.torus(v(0., y + 2., 0.), r * 0.95, 0.12, Quat::IDENTITY, COPPER);
				houses::sector_clock(q, k, v(0., top + c * 0.5, -b + 0.2), COPPER);
			}
			return;
		}
		q.block(v(0., y + 0.05, 0.), v(2. * a, 0.24, 2. * b + 0.5), tone(OAK, distant));
		let choice = if self.look == 2 { 0. } else { k.unit(279) };
		if choice < 0.62 {
			// Steep gable with its ridge running back from the water.
			let pitch = 2.6 + k.unit(280) * 1.8;
			let len = a.hypot(pitch);
			for e in [-1., 1.] {
				q.rot(
					v(e * a * 0.5, y + 0.15 + pitch * 0.5, 0.),
					v(len, 0.22, 2. * b - 0.3),
					Quat::from_rotation_z(-e * pitch.atan2(a)),
					cover,
				);
			}
			// Stepped gables stand proud of the slopes at both ends.
			let courses = if distant { 3 } else { 5 };
			let hh = (pitch + 0.5) / courses as f32;
			for i in 0..courses {
				let w = 2. * a * (1. - i as f32 / courses as f32) * 0.98;
				let m = y + (i as f32 + 0.5) * hh;
				for e in [-1., 1.] {
					q.block(v(0., m, e * (b - 0.15)), v(w, hh, 0.34), skin);
					if !distant {
						q.block(
							v(0., m + hh * 0.5, e * (b - 0.15)),
							v(w + 0.12, 0.12, 0.44),
							COPING,
						);
					}
				}
			}
			q.block(v(0., y + pitch + 0.2, 0.), v(0.3, 0.25, 2. * b - 0.3), tone(COPPER, distant));
			if !distant {
				q.block(v(0., y + pitch * 0.4, -b - 0.05), v(1.0, 1.1, 0.08), GLASS);
				if self.look == 2 || k.unit(281) < 0.4 {
					// Hoist beam projecting over the quay.
					q.block(v(0., y + pitch * 0.78, -b - 0.7), v(0.24, 0.28, 1.8), OAK);
					q.block(v(0., y + pitch * 0.78 - 1.2, -b - 1.4), v(0.04, 2.4, 0.04), IRON);
				}
			}
		} else if choice < 0.85 {
			q.vault(v(0., y + 0.15, 0.), v(2. * a - 0.1, 2.2, 2. * b + 0.4), cover);
			if !distant {
				for z in [-b, 0., b] {
					q.vault(v(0., y + 0.15, z), v(2. * a, 2.28, 0.12), COPPER);
				}
			}
		} else {
			for e in [-1., 1.] {
				q.block(v(0., y + 0.5, e * (b - 0.1)), v(2. * a, 0.8, 0.2), skin);
			}
			q.block(v(a * 0.3, y + 1.3, b * 0.3), v(2.8, 2.4, 2.8), skin);
			q.block(v(a * 0.3, y + 2.6, b * 0.3), v(3.2, 0.25, 3.2), cover);
			if !distant {
				q.arc_sail(
					v(-a + 0.6, y + 2.3, -b + 0.8),
					v(-a + 0.6, y + 2.1, b - 1.),
					2.4,
					0.3,
					cloth(pick(k, 5, &DYES)),
				);
				for z in [-b + 0.8, b - 1.] {
					q.block(v(-a + 0.6, y + 1.2, z), v(0.1, 2.4, 0.1), OAK);
				}
			}
		}
		if k.unit(300) < 0.5 {
			q.block(v(a * 0.55, y + 2.4, b * 0.4), v(0.7, 3.6, 0.7), tone(BRICK, distant));
		}
	}
}

/// One wall on the shared line between two attached lots, in the frame
/// of the first. It spans both depths and the taller roof.
pub(super) fn party_wall(
	q: &mut Quarter,
	left: (Lot, SeededHash),
	right: (Lot, SeededHash),
	edge: f32,
) {
	let (l, kl) = left;
	let (r, kr) = right;
	let (tl, tr) = (roof(l.home, kl), roof(r.home, kr));
	let skin = if tl >= tr { l.wall(kl) } else { r.wall(kr) };
	let inv = Quat::from_rotation_y(l.home.yaw).inverse();
	let off = (inv * (r.home.at - l.home.at)).z;
	let lo = (-l.home.b).min(off - r.home.b);
	let hi = l.home.b.max(off + r.home.b);
	let top = tl.max(tr);
	q.section(l.home.at, l.home.yaw, |q| {
		q.block(
			v(edge * l.home.a, top * 0.5, (lo + hi) * 0.5),
			v(0.16, top, hi - lo),
			Finish::WornLime.tint(skin),
		);
	});
}
