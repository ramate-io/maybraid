//! Furnished chambers of halls, towers and galleries. Each chamber is a
//! list of pieces placed by its plan and expanded only near the viewer.
use super::kit::*;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GarthRoom(u8);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Piece {
	Altar,
	Pew,
	Votive,
	Shelves,
	Desk,
	Cot,
	Refectory,
	Potting,
	Loom,
	Jars,
	Crates,
	Rug(f32, f32),
	Lantern(f32),
	Banner,
	Couch,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Chamber {
	pub name: &'static str,
	pub lo: Vec3,
	pub hi: Vec3,
	pub dye: u32,
	pub pieces: Vec<(Piece, Vec3, f32)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GarthRooms {
	seed: u32,
	chambers: Vec<Chamber>,
}

impl GarthRooms {
	pub const LIMIT: usize = 8;
	pub(super) fn new(seed: u32, chambers: Vec<Chamber>) -> Self {
		Self { seed, chambers }
	}
	pub fn seed(&self) -> u32 {
		self.seed
	}
	pub fn rooms(&self) -> impl Iterator<Item = GarthRoom> {
		(0..self.chambers.len().min(255)).map(|i| GarthRoom(i as u8))
	}
	pub fn name(&self, id: GarthRoom) -> &'static str {
		self.chambers[id.0 as usize].name
	}
	pub fn center(&self, id: GarthRoom) -> Vec3 {
		let c = &self.chambers[id.0 as usize];
		c.lo.midpoint(c.hi).with_y(c.lo.y)
	}
	pub fn select(&self, eye: Vec3, previous: &[GarthRoom]) -> Vec<GarthRoom> {
		let mut near: Vec<(f32, GarthRoom)> = self
			.rooms()
			.filter_map(|id| {
				let c = &self.chambers[id.0 as usize];
				let d = (c.lo - eye).max(eye - c.hi).max(Vec3::ZERO);
				let d =
					v(d.x, d.y * 1.5, d.z).length() - if previous.contains(&id) { 3. } else { 0. };
				(d < 16.).then_some((d, id))
			})
			.collect();
		near.sort_by(|a, b| a.0.total_cmp(&b.0));
		near.into_iter().take(Self::LIMIT).map(|(_, id)| id).collect()
	}
	pub fn detail(&self, id: GarthRoom) -> Quarter {
		let c = &self.chambers[id.0 as usize];
		let mut q = Quarter { lowest_floor: c.lo.y.min(0.), ..Quarter::default() };
		let h = SeededHash::new(self.seed.wrapping_add(977 * u32::from(id.0)));
		for (i, &(piece, at, yaw)) in c.pieces.iter().enumerate() {
			q.group(Detail::Hall, |q| q.section(at, yaw, |q| piece.build(q, c.dye, h, i as u32)));
		}
		q
	}
}

impl Mason {
	/// Open a chamber. Pieces added by `fill` use the current frame.
	pub fn chamber(
		&mut self,
		name: &'static str,
		lo: Vec3,
		hi: Vec3,
		fill: impl FnOnce(&mut Vec<(Piece, Vec3, f32)>),
	) {
		if self.far {
			return;
		}
		let mut pieces = Vec::new();
		fill(&mut pieces);
		let f = self.q.rotation * Vec3::Z;
		let turn = f.x.atan2(f.z);
		for p in &mut pieces {
			p.1 = self.q.point(p.1);
			p.2 += turn;
		}
		let (a, b) = (self.q.point(lo), self.q.point(hi));
		let dye = DYES[(self.rooms.len() + self.seed as usize) % 4];
		self.rooms.push(Chamber { name, lo: a.min(b), hi: a.max(b), dye, pieces });
	}
}

impl Piece {
	/// Pieces face local +Z.
	fn build(self, q: &mut Quarter, dye: u32, h: SeededHash, i: u32) {
		let cloth_dye = cloth(dye);
		match self {
			Self::Altar => {
				q.block(v(0., 0.15, 0.), v(3.6, 0.3, 2.0), marble(0xd8c4a4));
				q.block(v(0., 0.8, 0.), v(2.6, 1.0, 1.2), marble(0xeee2c8));
				q.block(v(0., 1.35, 0.), v(2.9, 0.1, 1.4), GILT);
				q.block(v(0., 0.95, 0.62), v(1.0, 0.8, 0.04), cloth_dye);
				q.torus(v(0., 2.6, -0.2), 0.9, 0.08, Quat::from_rotation_x(FRAC_PI_2), GILT);
				q.ball(v(0., 2.6, -0.2), v(0.45, 0.45, 0.2), EMBER);
				q.cylinder(v(0., 1.6, -0.2), 0.12, 0.4, GILT);
				for s in [-1., 1.] {
					q.cylinder(v(s * 1.1, 1.6, 0.2), 0.06, 0.4, matte(0xf2e6c8));
					q.ball(v(s * 1.1, 1.88, 0.2), v(0.06, 0.1, 0.06), EMBER);
				}
			}
			Self::Pew => {
				q.block(v(0., 0.42, 0.), v(2.6, 0.1, 0.5), OAK);
				q.block(v(0., 0.75, -0.24), v(2.6, 0.6, 0.08), TIMBER);
				for s in [-1.1, 1.1] {
					q.block(v(s, 0.2, 0.), v(0.12, 0.4, 0.46), TIMBER);
				}
				q.block(v(0., 0.5, 0.), v(2.2, 0.06, 0.4), cloth_dye);
			}
			Self::Votive => {
				q.block(v(0., 0.45, 0.), v(1.8, 0.9, 0.6), TIMBER);
				for j in 0..7 {
					let p = v(-0.72 + j as f32 * 0.24, 0.9, (h.unit(i * 9 + j) - 0.5) * 0.3);
					q.cylinder(p + Vec3::Y * 0.08, 0.05, 0.16, matte(0xf2e6c8));
					q.ball(p + Vec3::Y * 0.22, v(0.04, 0.07, 0.04), EMBER);
				}
			}
			Self::Shelves => {
				q.block(v(0., 1.2, -0.2), v(2.4, 2.4, 0.08), TIMBER);
				for s in [-1.2, 1.2] {
					q.block(v(s, 1.2, 0.), v(0.1, 2.4, 0.5), TIMBER);
				}
				for r in 0..4 {
					let y = 0.2 + r as f32 * 0.6;
					q.block(v(0., y, 0.), v(2.4, 0.06, 0.5), OAK);
					for j in 0..6 {
						let t = h.unit(i * 50 + r * 7 + j);
						let bh = 0.3 + t * 0.18;
						q.block(
							v(-0.95 + j as f32 * 0.38, y + 0.03 + bh * 0.5, 0.),
							v(0.3, bh, 0.34),
							cloth(DYES[(t * 3.99) as usize]),
						);
					}
				}
			}
			Self::Desk => {
				q.block(v(0., 0.8, 0.), v(1.8, 0.1, 0.9), OAK);
				for s in [-0.8, 0.8] {
					q.block(v(s, 0.38, 0.), v(0.12, 0.76, 0.8), TIMBER);
				}
				q.block(v(0., 0.86, 0.), v(0.9, 0.02, 0.6), matte(0xf2dcae));
				q.cylinder(v(0.65, 0.95, -0.2), 0.08, 0.2, glaze(0x2c6a5c));
				q.block(v(0., 0.22, 0.75), v(0.5, 0.44, 0.45), TIMBER);
			}
			Self::Cot => {
				q.block(v(0., 0.2, 0.), v(1.0, 0.4, 2.1), TIMBER);
				q.block(v(0., 0.47, 0.), v(0.95, 0.14, 2.0), cloth(0xeadfc8));
				q.block(v(0., 0.56, 0.35), v(1.0, 0.06, 1.2), Finish::Brocade.tint(dye));
				q.ball(v(0., 0.6, -0.7), v(0.35, 0.1, 0.22), cloth(0xf6efe0));
			}
			Self::Refectory => {
				furniture::table(q);
				furniture::benches(q);
				furniture::meal(q);
			}
			Self::Potting => {
				q.block(v(0., 0.85, 0.), v(2.4, 0.1, 0.8), OAK);
				for s in [-1.05, 1.05] {
					q.block(v(s, 0.4, 0.), v(0.12, 0.8, 0.7), TIMBER);
				}
				for j in 0..5 {
					let p = v(-0.9 + j as f32 * 0.45, 0.9, 0.);
					q.cone(p + Vec3::Y * 0.12, 0.11, 0.16, 0.24, matte(0xb5653e));
					q.ball(p + Vec3::Y * 0.36, Vec3::splat(0.18), matte(LEAVES[j as usize % 4]));
				}
			}
			Self::Loom => textiles::loom(q, dye, 0xc8b48a),
			Self::Jars => {
				for j in 0..4 {
					let p = v(-0.9 + j as f32 * 0.6, 0., (j % 2) as f32 * 0.3);
					let s = 0.7 + 0.4 * h.unit(i * 11 + j);
					q.cylinder(
						p + Vec3::Y * 0.4 * s,
						0.26,
						0.8 * s,
						glaze([0xb5653e, 0x2c6a5c][j as usize % 2]),
					);
					q.cylinder(p + Vec3::Y * 0.85 * s, 0.15, 0.12, glaze(0x8a4a30));
				}
			}
			Self::Crates => {
				q.block(v(-0.5, 0.45, 0.), Vec3::splat(0.9), OAK);
				q.block(v(0.5, 0.4, 0.1), Vec3::splat(0.8), wood(0x8a5a3a));
				q.block(v(-0.4, 1.2, 0.), Vec3::splat(0.6), wood(0xa87a50));
				q.ball(v(0.5, 1.0, 0.1), v(0.4, 0.25, 0.35), cloth(0xc8b48a));
			}
			Self::Rug(w, d) => {
				q.block(v(0., 0.012, 0.), v(w, 0.024, d), cloth_dye);
				for s in [-1., 1.] {
					q.block(v(s * (w * 0.5 - 0.15), 0.026, 0.), v(0.1, 0.01, d), cloth(0xd8b060));
				}
			}
			Self::Lantern(drop) => {
				q.beam(Vec3::ZERO, Vec3::Y * drop, 0.04, BRONZE);
				q.ball(Vec3::ZERO, v(0.3, 0.42, 0.3), EMBER);
				q.cone(Vec3::Y * 0.45, 0.34, 0.08, 0.25, BRONZE);
			}
			Self::Banner => {
				q.block(v(0., 0., 0.), v(1.2, 3.2, 0.05), cloth_dye);
				q.block(v(0., 1.65, 0.), v(1.5, 0.08, 0.08), BRONZE);
				q.rot(
					v(0., 0.3, 0.04),
					v(0.6, 0.6, 0.03),
					Quat::from_rotation_z(PI / 4.),
					cloth(0xd8b060),
				);
			}
			Self::Couch => {
				q.block(v(0., 0.22, 0.), v(2.2, 0.44, 0.8), marble(0xd8c8b0));
				q.block(v(0., 0.5, 0.), v(2.1, 0.12, 0.75), cloth_dye);
			}
		}
	}
}
