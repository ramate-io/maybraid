//! Small waterside places that fill what the developments leave.
//! Local -Z faces the approach.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarginKind {
	/// Paved infill between neighbours, with a seat or a stall.
	Infill,
	/// Open drying green.
	DryingGreen,
	/// Reed bed on the natural bank.
	Reeds,
	/// Timber jetty reaching out over the water toward -Z.
	Jetty,
	/// Cargo stacked on a working quay.
	Wharf,
	/// Wash house over a dipping basin.
	WashHouse,
	/// Kitchen garden with a shed.
	Garden,
	/// Lock keeper's cottage.
	Keeper,
	/// Moored boats.
	Mooring,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Margin {
	pub kind: MarginKind,
	pub at: Vec3,
	pub yaw: f32,
	pub half: Vec2,
	pub seed: u32,
}

impl Margin {
	pub fn build(self, q: &mut Quarter) {
		let h = SeededHash::new(self.seed);
		let (w, d) = (self.half.x, self.half.y);
		q.lowest_floor = q.lowest_floor.min(self.at.y - 1.);
		let pad = |q: &mut Quarter, c| q.block(v(0., -3., 0.), v(2. * w, 6., 2. * d), c);
		q.section(self.at, self.yaw, |q| match self.kind {
			MarginKind::Infill => {
				pad(q, FLAGS);
				if w > 3. && d > 3. {
					match self.seed % 3 {
						0 => q.section(v(0., 0., d * 0.3), PI, |q| {
							bazaar::booth_front(q, h, self.seed as usize % 5)
						}),
						1 => {
							tree(q, v(0., 0., d * 0.3), false);
							bench(q, v(0., 0., d * 0.3 - 2.), 0.);
						}
						_ => {
							crate_stack(q, v(-0.6, 0., d * 0.3), h, 1);
							barrel(q, v(1.6, 0., d * 0.3 + 1.));
							lamp_post(q, v(-w + 1., 0., -d + 1.));
						}
					}
				} else if w > 1.2 && d > 1.2 {
					shrub(q, Vec3::ZERO, w.min(d).min(1.2), self.seed);
				}
			}
			MarginKind::DryingGreen => {
				pad(q, matte(0x7d9450));
				let n = ((2. * d - 2.) / 3.5).floor().clamp(1., 5.) as u32;
				for i in 0..n {
					let z = -d + 2. + i as f32 * 3.5;
					drying_line(q, v(-w + 1.5, 0., z), v(w - 1.5, 0., z), h, 10 + i * 30, false);
				}
			}
			MarginKind::Reeds => {
				for i in 0..6 {
					let p = v((h.unit(i) - 0.5) * 1.6 * w, -0.2, (h.unit(i + 20) - 0.5) * 1.6 * d);
					reeds(q, p, 2.5, SeededHash::new(salt(self.seed, i)), 22);
				}
				q.rock(
					v(w * 0.4, 0., 0.),
					v(1.2, 0.7, 0.9),
					Quat::from_rotation_y(h.unit(40)),
					Finish::RiverBoulder.tint(0x8a8278),
				);
			}
			MarginKind::Jetty => {
				slab(q, v(-1.3, -0.25, -d), v(1.3, 0., d), CEDAR);
				slab(q, v(-w, -0.25, -d), v(w, 0., -d + 2.6), CEDAR);
				let n = (2. * d / 3.).ceil() as i32;
				for i in 0..=n {
					let z = -d + 0.2 + (2. * d - 0.4) * i as f32 / n as f32;
					for s in [-1., 1.] {
						let x = if i == 0 { w - 0.2 } else { 1.2 };
						q.block(v(s * x, -1.6, z), v(0.28, 4.4, 0.28), OAK);
					}
				}
				lamp_post(q, v(w - 0.5, 0., -d + 2.2));
				barge(q, v(w + 2.2, -CanalBlock::RACE_DROP - 0.2, -d + 4.), 0., 9., h, false);
			}
			MarginKind::Wharf => {
				pad(q, flagstone(0x9c8a76));
				hoist(q, v(-w + 2., 0., -d + 2.), 0., 7., 4.5, false);
				for i in 0..4 {
					let p = v(-w * 0.2 + (i % 2) as f32 * 3.5, 0., (i / 2) as f32 * 3. - 1.);
					if p.x < w - 2.5 && p.z < d - 1.5 {
						crate_stack(q, p, h, i * 4);
					}
				}
				for i in 0..3 {
					barrel(q, v(w - 1.2, 0., d - 1.2 - i as f32));
				}
			}
			MarginKind::WashHouse => {
				pad(q, FLAGS);
				let (a, b) = ((w - 1.).min(5.), (d - 1.).min(3.5));
				q.block(v(0., 0.3, 0.), v(2. * a - 2., 0.6, 2. * b - 2.), ASHLAR);
				q.block(v(0., 0.6, 0.), v(2. * a - 2.8, 0.04, 2. * b - 2.8), WATER);
				for x in [-a, 0., a] {
					for z in [-b, b] {
						q.block(v(x, 1.6, z), v(0.35, 3.2, 0.35), OAK);
					}
				}
				q.block(v(0., 3.3, 0.), v(2. * a + 0.6, 0.3, 2. * b + 0.6), OAK);
				q.giwa(v(0., 3.4, 0.), 2. * a + 2., 2. * b + 2., 2.2, 0x2c6a66);
			}
			MarginKind::Garden => {
				pad(q, Finish::RiverGravel.tint(0xa39478));
				for i in 0..3 {
					let x = (i as f32 - 1.) * w * 0.6;
					q.block(v(x, 0.2, -d * 0.3), v(w * 0.45, 0.4, d * 0.8), OAK);
					q.block(
						v(x, 0.5, -d * 0.3),
						v(w * 0.4, 0.3, d * 0.72),
						matte([0x5f8a45, 0x7f9a48, 0x4d7a50][i]),
					);
				}
				q.block(v(-w * 0.4, 1.3, d * 0.55), v(3., 2.6, 2.6), CEDAR);
				q.rot(
					v(-w * 0.4, 2.8, d * 0.55),
					v(3.6, 0.15, 3.2),
					Quat::from_rotation_x(0.2),
					glaze(0x7a4a3a),
				);
				tree(q, v(w * 0.45, 0., d * 0.5), false);
			}
			MarginKind::Keeper => {
				pad(q, FLAGS);
				let style = if h.unit(3) < 0.6 { Style::Canal } else { Style::Clock };
				houses::build(q, h, 8., 8., self.seed % 4, style, false);
				q.group(Detail::Fittings, |q| shop::fit(q, h, 8., 8., self.seed % 4));
			}
			MarginKind::Mooring => {
				let n = ((2. * d) / 16.).floor().clamp(1., 4.) as u32;
				for i in 0..n {
					let z = -d + (i as f32 + 0.5) * 2. * d / n as f32;
					barge(q, v(0., -0.2, z), 0., 11., SeededHash::new(salt(self.seed, i)), false);
				}
			}
		});
	}
}
