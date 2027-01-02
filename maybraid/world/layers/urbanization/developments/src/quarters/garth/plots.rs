//! Liminal pieces between and beyond the temple city's developments.
//! Local -Z faces the street that serves the plot.
use super::crown::Crown;
use super::kit::*;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GarthPlotKind {
	/// A paved, planted square with a fountain.
	Square,
	/// A small paved infill garden.
	Pocket,
	/// A narrow infill house closing a gap in the street wall.
	Infill,
	/// Market stalls.
	Stalls,
	/// A wayside shrine under a small spire.
	Shrine,
	/// A walled orchard.
	Orchard,
	/// A detached garden cottage.
	Cottage,
	/// A loose grove on open ground.
	Grove,
	/// A stepped garden terrace.
	Terrace,
	/// A few trees softening open ground between wards.
	Copse,
	/// A single street tree in a planter.
	Tree,
	/// A pilgrim gate spanning the street.
	Gate,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GarthPlot {
	pub kind: GarthPlotKind,
	pub at: Vec3,
	pub yaw: f32,
	/// Half extents of the plot.
	pub half: Vec2,
	pub seed: u32,
}

impl GarthPlotKind {
	pub fn half(self) -> Vec2 {
		match self {
			Self::Square => vec2(16., 16.),
			Self::Pocket => vec2(5., 5.),
			Self::Infill => vec2(5., 6.),
			Self::Stalls => vec2(5., 3.),
			Self::Shrine => vec2(6., 6.),
			Self::Orchard => vec2(14., 11.),
			Self::Cottage => vec2(8., 8.),
			Self::Grove => vec2(12., 12.),
			Self::Terrace => vec2(12., 8.),
			Self::Copse => vec2(5., 5.),
			Self::Tree => vec2(1.5, 1.5),
			Self::Gate => vec2(8., 2.),
		}
	}
}

impl GarthPlot {
	pub fn build(self, q: &mut Quarter) {
		use GarthPlotKind::*;
		let mut m = Mason::new(self.seed, false);
		m.q = std::mem::take(q);
		m.q.lowest_floor = m.q.lowest_floor.min(self.at.y - 1.);
		let era = Era::of(self.seed >> 3);
		let (hx, hz) = (self.half.x, self.half.y);
		m.within(self.at, self.yaw, |m| match self.kind {
			Square => {
				m.deck([-hx, hx], [-hz, hz], 0.02, 2., Finish::MarketFlags.tint(0xdcc4a0));
				m.q.cylinder(v(0., 0.03, 0.), hx.min(hz) * 0.62, 0.04, tessera(0x2f6f68));
				m.q.cylinder(v(0., 0.04, 0.), hx.min(hz) * 0.58, 0.04, PALE);
				m.fountain(Vec3::ZERO, 3.2, era);
				for (i, (sx, sz)) in
					[(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)].into_iter().enumerate()
				{
					let c = v(sx * hx * 0.62, 0., sz * hz * 0.62);
					m.bed(
						[c.x - 2.2, c.x + 2.2],
						[c.z - 2.2, c.z + 2.2],
						0.,
						era,
						10 + i as u32 * 60,
					);
					m.tree(c + Vec3::Y * 0.5, i as u32 * 3);
					m.bench(c - v(sx * 3.2, 0., 0.), -sx * FRAC_PI_2);
					m.lamp(v(sx * 4.5, 0., sz * hz * 0.8));
				}
				let r = hx.min(hz) * 0.36;
				m.walk(ring_walk(v(0., 0.06, 0.), r, r));
			}
			Pocket => {
				m.deck([-hx, hx], [-hz, hz], 0., 2.5, FLAGS);
				let pick = m.u(1);
				if pick < 0.4 {
					m.fountain(v(0., 0., hz * 0.2), (hx.min(hz) * 0.4).min(2.), era);
				} else {
					m.bed([-hx * 0.7, hx * 0.7], [0., hz * 0.8], 0., era, 20);
					m.tree(v(0., 0.5, hz * 0.4), 3);
				}
				m.bench(v(0., 0., -hz * 0.5), PI);
			}
			Infill => {
				m.deck([-hx, hx], [-hz, hz], 0., 2.5, FLAGS);
				let floors = 2 + (self.seed % 3);
				let tone = m.pick(2, &[0xe6d2ae, 0xd9b48a, 0xeadfc8, 0xcfa07a]);
				let lime = Finish::WornLime.tint(tone);
				let (w, d) = (hx - 0.2, hz - 0.4);
				let top = 3.2 * floors as f32;
				// An enterable ground room under closed upper floors.
				m.wall(vec2(-w, -d), vec2(w, -d), [0., 3.2], 0.3, &[(w, 2.2, 2.5)], lime);
				m.wall(vec2(-w, d), vec2(w, d), [0., 3.2], 0.3, &[], lime);
				for s in [-1., 1.] {
					m.wall(vec2(s * w, -d), vec2(s * w, d), [0., 3.2], 0.3, &[], lime);
				}
				m.q.block(v(0., 0.45, d - 0.8), v(w * 1.4, 0.9, 0.8), OAK);
				m.slab([-w - 0.15, w + 0.15], [3.2, top], [-d - 0.15, d + 0.15], lime);
				for f in 1..floors {
					let y = 3.2 * f as f32 + 1.6;
					for s in [-1., 1.] {
						m.q.block(v(s * w * 0.5, y, -d - 0.18), v(1.2, 1.5, 0.1), SHADE);
						m.q.ball(
							v(s * w * 0.5, y - 0.9, -d - 0.35),
							v(0.7, 0.25, 0.25),
							matte(LEAVES[f as usize % 3]),
						);
					}
				}
				m.slab([-w - 0.2, w + 0.2], [3.1, 3.4], [-d - 0.2, d + 0.2], era.accent);
				for f in 1..floors {
					let y = 3.2 * f as f32 + 1.6;
					for s in [-1., 1.] {
						m.q.block(v(s * w * 0.5, y, d + 0.18), v(1.2, 1.5, 0.1), SHADE);
						for k in [-1., 1.] {
							m.q.block(v(s * (w + 0.18), y, k * d * 0.45), v(0.1, 1.5, 1.2), SHADE);
							m.q.ball(
								v(s * (w + 0.35), y - 0.9, k * d * 0.45),
								v(0.25, 0.25, 0.7),
								matte(LEAVES[f as usize % 3]),
							);
						}
					}
				}
				m.q.ball(v(w + 0.3, top * 0.6, 0.), v(0.4, top * 0.4, 1.1), matte(LEAVES[0]));
				m.q.ball(v(-w - 0.3, top * 0.7, 0.), v(0.4, top * 0.3, 1.0), matte(LEAVES[1]));
				m.slab([-w - 0.3, w + 0.3], [top, top + 0.3], [-d - 0.3, d + 0.3], era.glaze);
				m.slab([-w + 0.3, w - 0.3], [top + 0.3, top + 0.5], [-d + 0.3, d - 0.3], TURF);
				m.shrub(v(-w * 0.4, top + 0.5, 0.), 1.3, 5);
				m.shrub(v(w * 0.4, top + 0.5, d * 0.3), 1.1, 6);
			}
			Stalls => {
				m.deck([-hx, hx], [-hz, hz], 0., 2., FLAGS);
				let n = ((hx * 2.) / 4.6).floor().max(1.) as u32;
				for i in 0..n {
					let x = -hx + (i as f32 + 0.5) * hx * 2. / n as f32;
					let h = SeededHash::new(self.seed.wrapping_add(i));
					m.q.section(v(x, 0., 0.3), PI, |q| bazaar::booth_front(q, h, i as usize));
				}
			}
			Shrine => {
				m.deck([-hx, hx], [-hz, hz], 0., 3., era.base);
				m.deck([-3.5, 3.5], [-2., 4.5], 0.54, 0.6, era.wall);
				for i in 0..3 {
					let y = 0.18 * (i + 1) as f32;
					m.deck([-1.6, 1.6], [-3.2 + 0.4 * i as f32, -2.], y, 0.6, era.trim);
				}
				for (sx, sz) in [(-2.6, -1.2), (2.6, -1.2), (-2.6, 3.8), (2.6, 3.8)] {
					m.column(v(sx, 0.54, sz), 0.3, 3.6, era);
				}
				m.slab([-3.2, 3.2], [4.1, 4.7], [-1.8, 4.4], era.wall);
				let kind = [Crown::Shikhara, Crown::Needle, Crown::Dome][(self.seed % 3) as usize];
				let tall = 7. + 6. * m.u(4);
				m.within(v(0., 4.7, 1.3), 0., |m| match kind {
					Crown::Dome => m.crown(kind, 2.8, 7., era),
					Crown::Needle => {
						m.course(0., tall, 2.8, 0.2, era.glaze);
						m.finial(tall, 0.6, era);
					}
					_ => m.bud(3., tall + 2., era),
				});
				m.q.block(v(0., 1.1, 3.), v(1.6, 1.1, 0.9), era.trim);
				m.q.ball(v(0., 2.1, 3.), Vec3::splat(0.35), EMBER);
				for s in [-1., 1.] {
					m.cypress(v(s * (hx - 1.), 0., -hz + 1.2), 6.);
				}
			}
			Orchard => {
				// Walls follow the ground loosely; trees stand in rows.
				let wall = Finish::RiverRock.tint(0x9a8670);
				m.wall(vec2(-hx, -hz), vec2(hx, -hz), [-2.5, 1.1], 0.6, &[(hx, 3., 1.1)], wall);
				m.wall(vec2(-hx, hz), vec2(hx, hz), [-2.5, 1.1], 0.6, &[], wall);
				for s in [-1., 1.] {
					m.wall(vec2(s * hx, -hz), vec2(s * hx, hz), [-2.5, 1.1], 0.6, &[], wall);
				}
				let nx = (hx * 2. / 6.5) as i32;
				let nz = (hz * 2. / 6.5) as i32;
				for i in 0..nx {
					for j in 0..nz {
						let x = -hx + (i as f32 + 0.5) * hx * 2. / nx as f32;
						let z = -hz + (j as f32 + 0.5) * hz * 2. / nz as f32;
						m.tree(v(x, -0.1, z), (i * 7 + j) as u32);
					}
				}
			}
			Cottage => {
				m.deck([-5., 5.], [-5., 5.], 0., 3., era.base);
				let h = SeededHash::new(self.seed);
				let style = if m.u(8) < 0.5 { houses::Style::Ridge } else { houses::Style::Canal };
				houses::build(&mut m.q, h, 8., 7.6, self.seed % 4, style, false);
				m.q.group(Detail::Fittings, |q| shop::fit(q, h, 8., 7.6, self.seed % 4));
				m.deck([-1.2, 1.2], [-hz - 3., -5.], 0., 1.5, FLAGS);
				m.tree(v(hx - 1.5, -0.1, hz - 2.), 1);
				m.tree(v(-hx + 1.5, -0.1, 1.), 2);
				m.shrub(v(3.5, 0., -4.6), 0.7, 3);
				m.shrub(v(-3.5, 0., -4.6), 0.7, 4);
			}
			Grove => {
				let n = 5 + self.seed % 5;
				for i in 0..n {
					let a = m.u(10 + i) * TAU;
					let r = m.u(40 + i).sqrt();
					m.tree(v(a.cos() * r * hx, -0.2, a.sin() * r * hz), i);
				}
			}
			Terrace => {
				for i in 0..3 {
					let z0 = -hz + i as f32 * hz * 2. / 3.;
					let y = i as f32 * 1.2;
					m.deck([-hx, hx], [z0, z0 + hz * 2. / 3.], y, 4., era.base);
					m.deck(
						[-hx + 0.3, hx - 0.3],
						[z0 + 0.3, z0 + hz * 2. / 3.],
						y + 0.03,
						0.1,
						TURF,
					);
					for j in 0..4 {
						let x = -hx + (j as f32 + 0.5) * hx / 2.;
						if (j + i) % 2 == 0 {
							m.tree(v(x, y, z0 + hz / 3.), (i * 4 + j) as u32);
						} else {
							m.shrub(v(x, y, z0 + hz / 3.), 1., (i * 4 + j) as u32);
						}
					}
				}
			}
			Copse => {
				for i in 0..3 {
					let a = m.u(10 + i) * TAU;
					let r = hx * (0.3 + 0.5 * m.u(20 + i));
					m.tree(v(a.cos() * r, -0.3, a.sin() * r), i);
				}
			}
			Tree => {
				m.q.cylinder(v(0., -0.5, 0.), 1.2, 2., era.base);
				if self.seed.is_multiple_of(3) {
					m.cypress(v(0., 0.5, 0.), 7.);
				} else {
					m.tree(v(0., 0.5, 0.), 1);
				}
			}
			Gate => {
				for s in [-1., 1.] {
					m.slab([s * (hx - 3.), s * hx], [-2., 9.], [-1.5, 1.5], era.wall);
					m.within(v(s * (hx - 1.5), 9., 0.), 0., |m| m.bud(1.6, 7., era));
				}
				m.slab([-hx + 3., hx - 3.], [7., 9.], [-1.3, 1.3], era.wall);
				m.slab([-hx, hx], [8.6, 9.1], [-1.7, 1.7], era.accent);
				m.q.arc(v(0., 4.5, 0.), v(hx - 3., 2.8, 2.4), Quat::IDENTITY, 180, 85, era.trim);
			}
		});
		*q = m.q;
	}
}
