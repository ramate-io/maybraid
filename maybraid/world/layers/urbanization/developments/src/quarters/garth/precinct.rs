//! The ordinary precincts that sustain a temple city. Each shares one
//! 48 m square plot with a through lane from the front (+Z) to the back.
use super::crown::Crown;
use super::kit::*;
use super::rooms::Piece::*;
use super::*;
use hollow::garth::Roof;

const H: f32 = 24.;
const D: f32 = 8.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PrecinctUse {
	/// Carvers, weavers and bell founders around a work court.
	Workshops,
	/// Stalls and hostels for pilgrims.
	Market,
	/// Domed public baths around a warm pool.
	Baths,
	/// Glass-less shade houses and seed beds.
	Nursery,
	/// Kitchens, stores and cart sheds.
	ServiceYard,
	/// Attached homes around a planted court with a canal walk.
	Residences,
	/// Detached garden homes for the outskirts.
	GardenHomes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Precinct {
	pub kind: PrecinctUse,
	/// 0 at the fringe, 3 in the core.
	pub density: u8,
}

pub(super) struct Plan {
	seed: u32,
	site: Precinct,
	lane: f32,
	era: Era,
}

impl Precinct {
	pub const ALL: [PrecinctUse; 7] = [
		PrecinctUse::Workshops,
		PrecinctUse::Market,
		PrecinctUse::Baths,
		PrecinctUse::Nursery,
		PrecinctUse::ServiceYard,
		PrecinctUse::Residences,
		PrecinctUse::GardenHomes,
	];
	pub fn new(kind: PrecinctUse, density: u8) -> Self {
		Self { kind, density: density.min(3) }
	}
	pub fn half(self) -> Vec2 {
		Vec2::splat(H)
	}
	pub(super) fn plan(self, seed: u32) -> Plan {
		let h = SeededHash::new(seed);
		let lane = match self.kind {
			PrecinctUse::Baths => 0.,
			PrecinctUse::GardenHomes => ((h.unit(5) - 0.5) * 6.).round(),
			_ => [-6., -3., 0., 3., 6.][(h.unit(5) * 4.99) as usize],
		};
		Plan { seed, site: self, lane, era: Era::of((h.unit(6) * 5.) as u32) }
	}
}

impl Plan {
	fn lofts(&self) -> (u8, u8) {
		match self.site.density {
			0 => (1, 1),
			1 => (1, 2),
			2 => (2, 3),
			_ => (3, 4),
		}
	}
	fn route(&self) -> Vec<Vec3> {
		let x = self.lane;
		if self.site.kind == PrecinctUse::Baths {
			vec![
				v(0., 0., H),
				v(0., 0., 12.),
				v(-9., 0., 12.),
				v(-9., 0., -12.),
				v(0., 0., -12.),
				v(0., 0., -H),
			]
		} else {
			vec![v(x, 0., H), v(x, 0., -H)]
		}
	}

	pub fn contract(&self) -> GarthContract {
		let mut c = GarthContract::default();
		let x = self.lane;
		c.gate(GateRole::Public, v(x, 0., H), Vec2::Y, 5.);
		c.gate(GateRole::Side, v(x, 0., -H), Vec2::NEG_Y, 5.);
		c.grades.push(Envelope::new("court", [-H, H], [0., 0.], [-H, H]));
		c.route("through", GateRole::Public, self.route());
		c.crown = match self.site.kind {
			PrecinctUse::Baths => 24.,
			PrecinctUse::Market => 30.,
			PrecinctUse::GardenHomes => 9.,
			_ => 6. + 3. * f32::from(self.site.density) + 3.,
		};
		if self.site.kind == PrecinctUse::Baths {
			c.closed.push(Envelope::new("bath dome", [-7., 7.], [8., 24.], [-7., 7.]));
		}
		if self.site.kind == PrecinctUse::Market {
			let t = self.tower();
			c.closed.push(Envelope::new(
				"bell tower",
				[t.x - 2., t.x + 2.],
				[0., 30.],
				[t.z - 2., t.z + 2.],
			));
		}
		c
	}

	/// The wider side of the lane.
	fn wide(&self) -> f32 {
		if self.lane > 0. {
			-1.
		} else {
			1.
		}
	}
	fn tower(&self) -> Vec3 {
		v(self.lane + self.wide() * 11., 0., 0.)
	}

	pub fn build(&self, far: bool) -> Quarter {
		use PrecinctUse::*;
		let mut m = Mason::new(self.seed, far);
		let x = self.lane;
		let ground = match self.site.kind {
			GardenHomes | Nursery => Finish::RiverGravel.tint(0x9a8a68),
			_ => FLAGS,
		};
		if self.site.kind == GardenHomes {
			m.deck([x - 2., x + 2.], [-H, H], 0., 2.5, FLAGS);
		} else {
			m.deck([-H, H], [-H, H], 0., 3., ground);
		}
		match self.site.kind {
			Workshops => self.workshops(&mut m),
			Market => self.market(&mut m),
			Baths => self.baths(&mut m),
			Nursery => self.nursery(&mut m),
			ServiceYard => self.yard(&mut m),
			Residences => self.residences(&mut m),
			GardenHomes => self.homes(&mut m),
		}
		if !far {
			m.q.public_walk = Some(if self.site.kind == Baths {
				[v(-9., 0., 11.), v(-9., 0., -11.)]
			} else {
				[v(x, 0., H - 1.), v(x, 0., -H + 1.)]
			});
		}
		m.view("precinct", v(30., 28., 40.), Vec3::ZERO, 0.95);
		m.view("precinct-lane", v(x, 1.7, H + 4.), v(x, 3., 0.), 1.1);
		m.finish()
	}

	/// Perimeter rows facing inward onto the court, broken by the lane.
	fn enclosure(&self, m: &mut Mason, roof: Roof, lofts: (u8, u8)) {
		let x = self.lane;
		let f = H - D;
		for s in [-1., 1.] {
			let z = s * f;
			let face = vec2(0., -s);
			let k = if s > 0. { 100 } else { 300 };
			m.row(v(-f, 0., z), v(x - 3., 0., z), face, D, lofts, roof, k);
			m.row(v(x + 3., 0., z), v(f, 0., z), face, D, lofts, roof, k + 90);
			// Fill any stub too short for a house.
			for (a, b) in [(-f, x - 3.), (x + 3., f)] {
				if b - a < 6.6 {
					m.slab([a, b], [0., 5.], [z, s * H], self.era.wall);
				}
			}
			// Corner towers close the block.
			for c in [-1., 1.] {
				let top = 5. + 2.6 * f32::from(lofts.1);
				let lime = Finish::WornLime.tint(0xd8c09c);
				m.slab([c * f, c * H], [0., top], [z, s * H], lime);
				m.slab([c * f, c * H], [0., 1.2], [z, s * H], self.era.base);
				m.slab([c * f, c * H], [top, top + 0.4], [z, s * H], self.era.trim);
				let mid = v(c * (H - D / 2.), 0., s * (H - D / 2.));
				for (n, yaw) in [(0, if s > 0. { 0. } else { PI }), (1, c * FRAC_PI_2)] {
					m.within(mid, yaw, |m| {
						let o = D / 2.;
						let floors = ((top - 1.) / 3.) as i32;
						for i in 0..floors {
							let y = 1.9 + i as f32 * 3.;
							for dx in [-1.8, 1.8] {
								m.slab(
									[dx - 0.6, dx + 0.6],
									[y - 0.8, y + 0.8],
									[o, o + 0.08],
									SHADE,
								);
								if !m.far {
									m.arch(v(dx, y + 0.8, o + 0.08), 0.75, 0.2, 0., self.era.trim);
								}
							}
							if !m.far && i > 0 {
								m.slab([-o, o], [y - 1.5, y - 1.3], [o, o + 0.15], self.era.accent);
							}
						}
						if n == 0 {
							m.q.ball(
								v(0., top * 0.65, o + 0.2),
								v(0.9, top * 0.35, 0.35),
								matte(LEAVES[0]),
							);
						}
					});
				}
				let at = v(c * (H - D / 2.), top + 0.4, s * (H - D / 2.));
				if c > 0. && s > 0. && self.site.density == 3 && m.u(40) < 0.5 {
					// A chapel pinnacle carries the skyline into the dense blocks.
					let shaft = 3. + 5. * m.u(41);
					let kind =
						[Crown::Shikhara, Crown::Needle, Crown::Dome][(m.u(42) * 2.99) as usize];
					let crown = if kind == Crown::Dome { 8. } else { 10. + 8. * m.u(43) };
					m.attendant(at, 2.6, shaft, crown, kind, self.era);
				} else if (c * s) > 0. && self.site.kind != PrecinctUse::Residences {
					m.kiosk(at, 2.6, self.era);
				} else {
					m.q.block(at + Vec3::Y * 0.15, v(D - 1., 0.3, D - 1.), TURF);
					m.tree(at + Vec3::Y * 0.3, 7);
					m.shrub(at + v(2.5, 0.3, 2.5), 1., 8);
					m.shrub(at + v(-2.5, 0.3, -2.), 1., 9);
				}
			}
			m.row(v(s * f, 0., -f), v(s * f, 0., f), vec2(-s, 0.), D, lofts, roof, k + 500);
			if self.site.density >= 2 {
				m.slab([x - 3., x + 3.], [4.2, 7.4], [z, s * H], Finish::WornLime.tint(0xdcc4a0));
				m.slab([x - 3., x + 3.], [7.4, 7.7], [z, s * H], self.era.glaze);
				if !m.far {
					m.arch(v(x, 3.0, s * (H - 0.4)), 3.0, 0.6, 0., self.era.trim);
				}
			}
		}
	}

	/// Court space on side `s` of the lane, as an x range.
	fn side(&self, s: f32) -> [f32; 2] {
		let f = H - D - 1.8;
		let a = self.lane + s * 3.2;
		let b = s * f;
		[a.min(b), a.max(b)]
	}

	fn workshops(&self, m: &mut Mason) {
		self.enclosure(m, Roof::Mixed, self.lofts());
		let era = self.era;
		for s in [-1., 1.] {
			let [a, b] = self.side(s);
			let c = (a + b) / 2.;
			if b - a < 5. {
				continue;
			}
			// Open work sheds.
			for (i, z) in [-8., 8.].into_iter().enumerate() {
				let hw = ((b - a) / 2.).min(4.);
				for (dx, dz) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
					m.q.block(v(c + dx * (hw - 0.3), 1.8, z + dz * 3.), v(0.35, 3.6, 0.35), TIMBER);
				}
				m.slab(
					[c - hw, c + hw],
					[3.6, 3.9],
					[z - 3.5, z + 3.5],
					if i == 0 { tile(0xa8553a) } else { era.glaze },
				);
				m.chamber("workshop", v(c - hw, 0., z - 3.5), v(c + hw, 4., z + 3.5), |p| {
					if i == 0 {
						p.push((Loom, v(c, 0., z - 1.5), 0.));
						p.push((Jars, v(c, 0., z + 1.8), 0.));
					} else {
						p.push((Desk, v(c, 0., z - 1.5), 0.));
						p.push((Crates, v(c, 0., z + 1.8), 0.));
					}
				});
			}
			m.tree(v(c, 0., 0.), 40 + (s + 1.) as u32);
			m.tree(v(c + s * 2., 0., 2.5), 44 + (s + 1.) as u32);
			m.sapling(v(c - s * 1.5, 0., -2.8), 46);
		}
	}

	fn market(&self, m: &mut Mason) {
		self.enclosure(m, Roof::Mixed, self.lofts());
		let era = self.era;
		let t = self.tower();
		m.attendant(t, 2., 16., 12., Crown::of(self.seed), era);
		for s in [-1., 1.] {
			let [a, b] = self.side(s);
			if b - a < 4. {
				continue;
			}
			let bx = self.lane + s * 5.2;
			for (i, z) in [-10., -5., 5., 10.].into_iter().enumerate() {
				if m.far {
					m.q.block(v(bx, 2.8, z), v(3., 0.3, 4.), DYES[i]);
				} else {
					let h = SeededHash::new(self.seed.wrapping_add(i as u32 * 7 + (s + 1.) as u32));
					m.q.section(v(bx, 0., z), -s * FRAC_PI_2, |q| bazaar::booth_front(q, h, i));
				}
			}
			if b - a > 12. {
				let fx = self.lane + s * 11.;
				m.tree(v(fx, 0., -9.), 50);
				m.tree(v(fx, 0., 9.), 52);
				m.tree(v(fx + s * 3., 0., -12.), 54);
				m.tree(v(fx + s * 3., 0., 12.), 56);
			} else {
				m.fountain(v(self.lane + s * 5.4, 0., 0.), 1.5, era);
				m.tree(v(self.lane + s * 5.4, 0., 13.4), 58);
			}
		}
		if !m.far {
			for z in [-11., -4., 4., 11.] {
				m.q.arc_sail(
					v(self.lane - 3.5, 5.2, z),
					v(self.lane + 3.5, 5.2, z + 1.),
					3.,
					0.6,
					cloth(DYES[(z + 12.) as usize % 4]),
				);
			}
		}
	}

	fn baths(&self, m: &mut Mason) {
		let era = self.era;
		// Domed bathing hall in the middle, galleries on both flanks.
		for s in [-1., 1.] {
			m.row(
				v(s * (H - D), 0., -H + 1.),
				v(s * (H - D), 0., H - 1.),
				vec2(-s, 0.),
				D,
				(1, 2),
				Roof::Dome,
				700 + (s + 1.) as u32 * 100,
			);
			m.wall(
				vec2(-H + D, s * (H - 0.5)),
				vec2(H - D, s * (H - 0.5)),
				[0., 5.],
				1.,
				&[(H - D, 5., 4.)],
				era.wall,
			);
			m.slab([-3.5, 3.5], [5., 7.], [s * (H - 1.), s * H], era.wall);
			m.kiosk(v(0., 7., s * (H - 1.5)), 1.4, era);
		}
		let r = 6.5;
		if m.far {
			m.slab([-r, r], [0., 8.], [-r, r], era.wall);
		} else {
			for (a, b) in [
				(vec2(-r, -r), vec2(r, -r)),
				(vec2(-r, r), vec2(r, r)),
				(vec2(-r, -r), vec2(-r, r)),
				(vec2(r, -r), vec2(r, r)),
			] {
				m.wall(a, b, [0., 8.], 0.8, &[(r, 3., 3.6)], era.wall);
			}
			m.pierced(
				[-r - 0.4, r + 0.4],
				[-r - 0.4, r + 0.4],
				[-4.5, 4.5, -4.5, 4.5],
				8.4,
				0.6,
				era.trim,
			);
			m.pool([-3.6, 3.6], [-3.6, 3.6], 0., era);
			m.light(v(0., 6., 0.), 30000., 14.);
			m.chamber("bath hall", v(-r, 0., -r), v(r, 8., r), |p| {
				for (sx, sz) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
					p.push((Couch, v(sx * 4.2, 0., sz * 5.4), 0.));
				}
			});
		}
		m.within(Vec3::Y * 8.2, 0., |m| m.crown(Crown::Dome, 6.2, 15., era));
		for s in [-1., 1.] {
			m.pool([6., 12.], [s * 15.5, s * 20.], 0., era);
			m.tree(v(-9., 0., s * 18.), 60 + (s + 1.) as u32);
			m.tree(v(-13., 0., s * 20.), 64);
			m.tree(v(13.5, 0., s * 13.), 66);
			m.cypress(v(13.5, 0., s * 21.5), 6.);
			m.cypress(v(-4., 0., s * 18.), 6.);
			m.cypress(v(4., 0., s * 18.), 6.);
		}
		m.walk(circuit(v(9.5, 0., 10.), v(9.5, 0., -10.), 0.8));
	}

	fn nursery(&self, m: &mut Mason) {
		let era = self.era;
		let x = self.lane;
		for s in [-1., 1.] {
			let a = x + s * 3.5;
			let b = s * (H - 1.);
			let (a, b) = (a.min(b), a.max(b));
			// Potting houses at the back.
			m.row(
				v(a, 0., -H + D + 0.5),
				v(b, 0., -H + D + 0.5),
				Vec2::Y,
				D,
				(1, 1),
				Roof::Tile,
				900 + (s + 1.) as u32 * 100,
			);
			let n = ((b - a) / 4.5).floor() as usize;
			for i in 0..n {
				let c = a + (i as f32 + 0.5) * (b - a) / n as f32;
				if i % 3 == 1 {
					m.trellis([c - 1.8, c + 1.8], [-10., 8.], 0., 3., 30 + i as u32);
					m.tree(v(c, 0., 13.), 70 + i as u32);
					m.tree(v(c, 0., 19.), 75 + i as u32);
				} else {
					for (j, z) in [-11., -3., 5., 13.].into_iter().enumerate() {
						m.bed(
							[c - 1.3, c + 1.3],
							[z, z + 6.],
							0.,
							era,
							1000 + (i * 4 + j) as u32 * 50,
						);
						if (i + j) % 2 == 0 {
							m.sapling(v(c, 0.5, z + 3.), (i * 4 + j) as u32);
						}
					}
				}
			}
			m.rill(v(x + s * 2.8, 0., -12.), v(x + s * 2.8, 0., H - 1.), 0.5, era);
			m.wall(vec2(a, H - 0.4), vec2(b, H - 0.4), [0., 1.1], 0.5, &[], era.base);
			m.wall(vec2(s * (H - 0.4), -H), vec2(s * (H - 0.4), H), [0., 1.1], 0.5, &[], era.base);
		}
	}

	fn yard(&self, m: &mut Mason) {
		let era = self.era;
		let x = self.lane;
		let f = H - D;
		m.row(v(-H, 0., -f), v(x - 3., 0., -f), Vec2::Y, D, (1, 2), Roof::Tile, 1200);
		m.row(v(x + 3., 0., -f), v(H, 0., -f), Vec2::Y, D, (1, 2), Roof::Tile, 1300);
		m.wall(vec2(-H, H - 0.5), vec2(H, H - 0.5), [0., 3.5], 0.8, &[(x + H, 6., 3.5)], era.base);
		m.slab([x - 3.6, x + 3.6], [4., 4.8], [H - 1., H], era.trim);
		for s in [-1., 1.] {
			m.slab([x + s * 3., x + s * 3.6], [0., 4.], [H - 1., H], era.trim);
			m.wall(vec2(s * (H - 0.4), -f), vec2(s * (H - 0.4), H), [0., 3.5], 0.8, &[], era.base);
			let sx = s * (H - 4.5);
			// Cart sheds down both flanks.
			m.slab([sx - 3.8, sx + 3.8], [4., 4.3], [-12., 18.], tile(0x9a5a3a));
			for i in 0..6 {
				let z = -12. + i as f32 * 6.;
				m.q.block(v(sx - s * 3.5, 2., z), v(0.4, 4., 0.4), TIMBER);
			}
			m.chamber("store sheds", v(sx - 4., 0., -12.), v(sx + 4., 4., 18.), |p| {
				for i in 0..5 {
					let z = -9. + i as f32 * 6.;
					p.push((
						if i % 2 == 0 { Crates } else { Jars },
						v(sx + s * 1.5, 0., z),
						-s * FRAC_PI_2,
					));
				}
			});
		}
		let w = self.wide();
		let c = x + w * 8.;
		m.fountain(v(c, 0., 6.), 2., era);
		m.tree(v(c, 0., -6.), 80);
		m.tree(v(c + w * 4., 0., 14.), 82);
		m.tree(v(c - w * 2., 0., 17.), 84);
		m.tree(v(c + w * 5., 0., -2.), 86);
		// Stacked timber and a cart in the yard.
		for i in 0..3 {
			m.q.block(
				v(c + w * 5., 0.3 + i as f32 * 0.5, 6.),
				v(2.4 - i as f32 * 0.6, 0.5, 4.),
				OAK,
			);
		}
		m.q.block(v(c, 1., 11.), v(2., 0.3, 3.), TIMBER);
		for sx in [-1.1, 1.1] {
			m.q.instance(
				Form::Frustum(1000),
				v(c + sx, 0.6, 11.),
				v(0.6, 0.15, 0.6),
				Quat::from_rotation_z(FRAC_PI_2),
				TIMBER,
			);
		}
		// Kitchen chimney.
		let k = w * 13.;
		m.slab([k - 1., k + 1.], [0., 12.], [-13.5, -11.5], era.base);
		m.chamber("kitchen court", v(c - 4., 0., -14.), v(c + 4., 4., -9.), |p| {
			p.push((Refectory, v(c - w * 1.5, 0., -11.5), 0.));
		});
	}

	fn residences(&self, m: &mut Mason) {
		self.enclosure(m, Roof::Garden, self.lofts());
		let era = self.era;
		for s in [-1., 1.] {
			let [a, b] = self.side(s);
			let c = (a + b) / 2.;
			if b - a < 4. {
				m.rill(v(self.lane + s * 2.6, 0., -14.), v(self.lane + s * 2.6, 0., 14.), 0.5, era);
				continue;
			}
			let hw = ((b - a) / 2. - 0.5).min(3.);
			// A canal walk down the middle of each court.
			m.pool([c - 1.2, c + 1.2], [-11., 11.], 0., era);
			for z in [-9., -3., 3., 9.] {
				if hw > 2.9 {
					m.tree(v(c + s * 3.6, 0., z), 90 + (z + 10.) as u32);
				} else if z.abs() > 5. {
					m.tree(v(c, 0., z * 1.45), 95 + (z + 10.) as u32);
				}
			}
		}
		let w = self.wide();
		let [a, b] = self.side(w);
		if b - a > 10. {
			let wx = (a + b) / 2. - w * 3.2;
			m.walk(circuit(v(wx, 0., 10.), v(wx, 0., -10.), 0.6));
		}
	}

	fn homes(&self, m: &mut Mason) {
		let x = self.lane;
		let era = self.era;
		for s in [-1., 1.] {
			for (i, z) in [-12., 11.].into_iter().enumerate() {
				let k = 1500 + i as u32 * 40 + (s + 1.) as u32 * 200;
				let set = 6. + 4. * m.u(k);
				let z = z + (m.u(k + 1) - 0.5) * 4.;
				let fx = x + s * set;
				m.deck([x, fx], [z - 1.2, z + 1.2], 0., 2.5, FLAGS);
				m.deck([fx, fx + s * (D + 0.6)], [z - 4.6, z + 4.6], 0., 2.5, era.base);
				let lofts = 1 + u8::from(m.u(k + 2) < 0.3 && self.site.density > 0);
				let roof = m.pick(k + 3, &[Roof::Tile, Roof::Garden, Roof::Kiosk]);
				m.row(
					v(fx, 0., z - 4.),
					v(fx, 0., z + 4.),
					vec2(-s, 0.),
					D,
					(lofts, lofts),
					roof,
					k,
				);
				m.tree(v(x + s * 5., -0.1, z + 8.), k + 4);
				m.tree(v(fx + s * 5., -0.1, z - 8.), k + 6);
				m.tree(v(fx + s * 11., -0.1, z + 2.), k + 8);
				// Low orchard wall along the lane.
				m.slab([x + s * 2.6, x + s * 3.1], [-1.5, 0.9], [z + 2., z + 7.], era.base);
			}
		}
	}
}
