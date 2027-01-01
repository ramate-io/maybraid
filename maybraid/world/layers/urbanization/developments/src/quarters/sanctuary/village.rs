//! Workshops and shaded courts placed along the street plan.
use super::*;
#[derive(Clone, Copy, Debug)]
pub(super) enum Layout {
	Rear,
	Screen,
	Wing,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Lot {
	pub at: Vec3,
	pub yaw: f32,
	pub id: u32,
	pub half: f32,
	pub side: f32,
	pub garden: bool,
	pub layout: Layout,
	round: bool,
	trade: u32,
}

// Split one street edge into whole shops. Keep a minimum width for the
// workbench, the off-centre doorway and the path to the bed.
pub(super) fn frontage(
	out: &mut Vec<Lot>,
	hash: SeededHash,
	id: u32,
	from: Vec3,
	to: Vec3,
	face: Vec3,
	garden: bool,
) {
	let base = 3401 + id * 120;
	let length = from.distance(to);
	let n = (length / (9.6 + hash.unit(base) * 3.5))
		.round()
		.max(2.)
		.min((length / 8.4).floor()) as u32;
	let gap = (hash.unit(base + 1) * n as f32).floor().min((n - 1) as f32) as u32;
	let yaw = face.x.atan2(face.z);
	let mut left = 0.;
	let jitter = ((length / n as f32 - 8.25) * 0.5).clamp(0., 0.85);
	for j in 0..n {
		let id = base + j * 11;
		let roll = |i| hash.unit(id + i);
		let right = if j + 1 == n {
			length
		} else {
			length * (j + 1) as f32 / n as f32 + jitter * (2. * roll(2) - 1.)
		};
		let at = from.lerp(to, 0.5 * (left + right) / length) + face * ((roll(3) - 0.5) * 0.78);
		out.push(Lot {
			at,
			yaw,
			id,
			half: ((right - left) * 0.5 - 0.8).min(5.6),
			side: if roll(4) < 0.5 { -1. } else { 1. },
			garden: garden && j == gap,
			layout: match roll(8) {
				n if n < 0.35 => Layout::Rear,
				n if n > 0.55 && right - left > 10.3 => Layout::Wing,
				_ => Layout::Screen,
			},
			round: roll(5) < 0.4,
			trade: (roll(6) * 2.999) as u32,
		});
		left = right;
	}
}
pub(super) fn build(q: &mut Quarter, hash: SeededHash, site: Site) {
	let plan = streets::Plan::new(site, hash);
	plan.pave(q);
	let plots = plan.lots;
	let first = plots.iter().find(|p| !p.garden).unwrap().id;
	let mut wing = false;
	let green = plots.iter().find(|p| p.garden).unwrap().id;
	for p in plots {
		q.section(p.at, p.yaw, |q| {
			if p.garden {
				p.court(q);
				if p.id == green {
					q.view("sun-garden", v(-1., 1.72, 4.8), v(0.86, 1.97, -1.8), 1.32);
				}
			} else {
				p.home(q, hash);
				if matches!(p.layout, Layout::Wing) && !wing {
					wing = true;
					q.view(
						"sun-wing",
						v(p.side * (p.half - 1.49), 1.74, -2.53),
						v(p.side * (p.half - 1.47), 1.37, 0.15),
						1.38,
					);
				}
				if p.id == first {
					q.view("sun-room", v(0., 1.74, 2.98), v(-p.side * 0.41, 1.53, -1.47), 1.41);
					q.view("sun-street", v(-1.45, 1.62, 6.84), v(-0.11, 2.28, 0.), 1.27);
				}
			}
		});
	}
	q.view("sun-plan", v(0., 213., 0.1), v(0., 0., -13.), 0.79);
}
impl Lot {
	fn court(self, q: &mut Quarter) {
		let w = self.half;
		q.block(v(0., 0.05, 0.), v(2. * w, 0.1, 10.), flagstone(0xca946b));
		// Keep the basin screened from the alley, with an open band
		// above standing height to let the orchard show through.
		let clay = Finish::WornLime.tint(0xc78658);
		q.block(v(0., 0.99, -4.), v(2. * w, 1.98, 0.54), clay);
		q.block(v(0., 3.11, -4.), v(2. * w, 0.46, 0.54), clay);
		let opening = w - 1.14;
		for side in [-1., 1.] {
			q.block(v(side * (w - 0.57), 2.43, -4.), v(1.14, 0.90, 0.54), clay);
		}
		q.group(Detail::Facade, |q| {
			q.block(v(0., 0.33, -4.28), v(2. * w, 0.66, 0.19), ashlar(0x985d47));
			q.block(v(0., 2., -4.), v(2. * opening + 0.52, 0.11, 0.83), glaze(0x296261));
			q.block(v(0., 2.87, -4.13), v(2. * opening + 0.63, 0.14, 1.04), wood(0x583630));
			for k in -4..=4 {
				q.rot(
					v(opening * k as f32 / 4.6, 2.43, -4.),
					v(0.075, 0.86, 0.54),
					Quat::from_rotation_y(0.71),
					OXIDE,
				);
			}
		});
		q.block(v(0., 0.43, -3.15), v(w * 1.7, 0.68, 1.55), ashlar(0xbe7355));
		q.block(v(0., 0.794, -3.15), v(w * 1.52, 0.05, 1.24), Finish::Pool.tint(0x286463));
		for s in [-1., 1.] {
			let x = s * (w - 0.48);
			q.block(v(x, 0.32, 0.), v(0.93, 0.46, 5.18), vein(IVORY));
			q.block(v(x, 0.61, 0.), v(0.94, 0.13, 5.12), cloth(0xa84e36));
			for z in [-3., 3.] {
				q.block(v(x, 2.29, z), v(0.23, 4.58, 0.23), wood(0x523731));
			}
			q.arc_sail(
				v(x, 4.58, -3.),
				v(x, 4.58, 3.),
				1.98,
				0.97,
				Finish::Sailcloth.tint(0x256062),
			);
		}
		q.section(v(0.72, 0.1, 0.), 0., orchard_tree);
	}
	fn home(self, q: &mut Quarter, hash: SeededHash) {
		let w = self.half;
		let h = 3.46 + hash.unit(self.id + 7) * 1.04;
		let c =
			Finish::WornLime.tint([0xe1ac74, 0xca7849, 0xc78e73, 0xf5d398][self.id as usize % 4]);
		let dye = [0x226762, 0x903e35, 0x254964][self.trade as usize];
		let timber = wood(0x583630);
		let wing = matches!(self.layout, Layout::Wing);
		let screen = matches!(self.layout, Layout::Screen);
		q.block(v(0., 0.06, 0.), v(2. * w, 0.12, 8.), flagstone(0xc4966b));
		// The sleeping bay borrows light from the rear alley above eye level.
		// Leave a deep, shaded slit between the lintel and the lower wall.
		let vent = if self.round { 1.45 } else { 2.1 };
		q.section(v(0., 0., -3.82), PI, |q| {
			q.block(v(0., 1.18, 0.), v(2. * w, 2.36, 0.36), c);
			q.block(v(0., (h + 2.97) * 0.5, 0.), v(2. * w, h - 2.97, 0.36), c);
			for s in [-1., 1.] {
				q.block(v(s * (w + vent) * 0.5, 2.665, 0.), v(w - vent, 0.61, 0.36), c);
			}
			q.group(Detail::Facade, |q| {
				q.block(v(0., 0.34, 0.19), v(2. * w, 0.68, 0.16), ashlar(0xa1674a));
				q.block(v(0., 2.33, 0.12), v(vent * 2. + 0.38, 0.1, 0.54), glaze(dye));
				for i in -4..=4 {
					q.rot(
						v(vent * i as f32 / 4.4, 2.67, 0.05),
						v(0.08, 0.65, 0.25),
						Quat::from_rotation_y(0.46),
						OXIDE,
					);
				}
				q.block(v(0., 3.04, 0.26), v(vent * 2. + 0.6, 0.16, 0.77), timber);
			});
		});
		for side in [-1., 1.] {
			let dx = w - 0.18;
			// Side lights serve the workbench or the private wing.
			let sill = if side == self.side && wing { 1.88 } else { 1.24 };
			let centre = -side * 1.48;
			q.section(v(side * dx, 0., 0.), side * FRAC_PI_2, |q| {
				q.block(v(0., sill * 0.5, 0.), v(7.69, sill, 0.36), c);
				q.block(v(0., (2.66 + h) * 0.5, 0.), v(7.69, h - 2.66, 0.36), c);
				for (start, end) in [(-3.845, centre - 1.27), (centre + 1.27, 3.845)] {
					q.block(
						v((start + end) * 0.5, (sill + 2.66) * 0.5, 0.),
						v(end - start, 2.66 - sill, 0.36),
						c,
					);
				}
				q.group(Detail::Facade, |q| {
					for i in -2..=2 {
						q.rot(
							v(centre + i as f32 * 0.47, (sill + 2.66) * 0.5, 0.15),
							v(0.08, 2.66 - sill, 0.39),
							Quat::from_rotation_y(side * 0.63),
							OXIDE,
						);
					}
					q.block(v(centre, sill, 0.18), v(2.84, 0.12, 0.52), glaze(dye));
					q.block(v(centre, 2.74, 0.25), v(3.24, 0.16, 0.68), timber);
					for i in [-1., 1.] {
						q.block(
							v(centre + i * 1.29, (sill + 2.66) * 0.5, 0.21),
							v(0.065, 2.66 - sill, 0.09),
							LIP,
						);
					}
				});
			});
			let x = side * (w + 1.) * 0.5;
			for (y, height, tint) in [(0.6, 1.2, ashlar(0x9b6449)), ((h + 2.36) / 2., h - 2.36, c)]
			{
				q.block(v(x, y, 3.79), v(w - 1., height, 0.42), tint);
			}
			for s in [-1., 1.] {
				q.block(v(x + s * (w - 1.) * 0.375, 1.78, 3.79), v((w - 1.) * 0.25, 1.16, 0.42), c);
			}
			for j in -1..=1 {
				q.block(v(x + j as f32 * (w - 1.) * 0.126, 1.78, 3.76), v(0.06, 1.16, 0.1), OXIDE);
			}
			q.block(v(x, 1.21, 3.99), v((w - 1.) * 0.59, 0.1, 0.38), glaze(dye));
			q.block(v(side, 1.37, 3.91), v(0.13, 2.74, 0.42), timber);
			q.block(v(side, 1.37, 4.13), v(0.044, 2.74, 0.03), LIP);
			q.block(v(side * 1.73, 1.45, 5.63), v(0.105, 2.9, 0.105), timber);
		}
		q.block(v(0., (h + 2.65) * 0.5, 3.79), v(2., h - 2.65, 0.42), c);
		// Projecting eaves give each plot a shaded stoop. A shop's
		// dyed fringe repeats the fabric in its sleeping bay.
		q.group(Detail::Facade, |q| {
			for s in [-1., 1.] {
				let x = s * (w - 0.4);
				q.block(v(x, h * 0.5, 4.04), v(0.14, h, 0.17), timber);
				q.block(v(s * (w + 1.) * 0.5, 2.47, 4.04), v(w - 1.12, 0.21, 0.48), timber);
				q.block(v(s * 1.72, 2.8, 5.66), v(0.16, 0.36, 0.18), LIP);
				q.block(v(x, 0.29, 4.52), v(0.69, 0.58, 0.91), ashlar(0xb88c67));
				q.cone(v(x, 0.88, 4.52), 0.32, 0.18, 0.61, glaze(dye));
			}
			q.block(v(0., 2.91, 5.64), v(3.94, 0.12, 0.17), timber);
			for i in -5..=5 {
				let height = if i % 3 == 0 { 0.32 } else { 0.21 };
				q.block(
					v(i as f32 * 0.323, 2.91 - height * 0.5, 5.71),
					v(0.316, height, 0.07),
					cloth(if i % 3 == 0 { IVORY } else { dye }),
				);
			}
		});
		q.arc_sail(
			v(0., h - 0.4, 3.93),
			v(0., 2.92, 5.66),
			3.64,
			0.42,
			Finish::Sailcloth.tint(dye),
		);
		q.block(v(0., h, 0.), v(w * 2. + 0.52, 0.32, 8.53), c);
		q.block(v(0., h - 0.26, 0.), v(w * 2. + 0.24, 0.13, 8.2), BLUE);
		if self.round {
			let r = w.min(3.78) * 0.94;
			q.ball(v(0., h + 1.36, 0.), v(r, 1.32, r), glaze(dye));
			q.cylinder(v(0., h + 0.81, 0.), r + 0.12, 1.36, c);
			q.torus(v(0., h + 1.52, 0.), r, 0.057, Quat::IDENTITY, LIP);
		} else {
			q.batter(v(-self.side * (w - 1.12), h + 0.89, -2.6), v(1.5, 1.77, 1.43), 0.78, c);
			q.block(v(-self.side * (w - 1.12), h + 1.77, -2.6), v(1.54, 0.16, 1.49), OXIDE);
		}
		// An offset opening breaks the sightline from street to bed.
		let a = self.side;
		let gap = 0.85 * a;
		if wing {
			let cut = a * (w - 2.64);
			q.block(v(cut, h * 0.5, 1.49), v(0.22, h, 4.46), c);
			q.block(v(cut, h * 0.5, -3.18), v(0.22, h, 0.94), c);
			q.block(v(cut, h - 0.44, -1.73), v(0.24, 0.88, 2.), timber);
			q.block(v(cut - a * 0.13, 1.36, -0.71), v(0.04, 2.72, 0.085), LIP);
			q.block(v(-a * (w - 1.55), h * 0.5, -0.44), v(2.78, h, 0.24), timber);
		} else {
			for s in [-1., 1.] {
				let length = w - 0.89 - s * gap;
				// Short screens leave a second way around the sleeping bay.
				if screen && s == a {
					continue;
				}
				q.block(v(s * (w - length / 2.), h / 2., -0.44), v(length, h, 0.24), c);
			}
			if screen {
				q.block(v(a * 1.87, h * 0.5, -0.44), v(0.26, h, 0.26), timber);
			}
			q.block(v(gap, h - 0.36, -0.44), v(1.8, 0.72, 0.28), timber);
		}
		q.group(Detail::Workroom, |q| {
			let x = -a * (w - 1.4);
			// Recessed joinery and a woven screen opposite the work table.
			if !wing {
				let top = h - 0.72;
				for s in [-1., 1.] {
					let jamb = gap + s * 0.92;
					q.block(v(jamb, top * 0.5, -0.29), v(0.12, top, 0.22), timber);
					q.block(v(jamb, top * 0.5, -0.17), v(0.031, top, 0.045), LIP);
				}
				q.block(v(gap, top, -0.26), v(2.3, 0.14, 0.23), OXIDE);
				q.block(v(gap, top - 0.081, -0.22), v(1.78, 0.03, 0.068), glow(0xffdda1));
			}
			q.block(v(0., 0.28, -3.56), v(2. * w - 0.63, 0.36, 0.15), timber);
			for z in [-3.6, -0.26, 1.74, 3.46] {
				q.block(v(0., h - 0.41, z), v(w * 2. - 0.58, 0.27, 0.21), timber);
			}
			q.block(v(0., 1.45, -3.6), v(2.2, 1.63, 0.12), Finish::Brocade.tint(dye));
			q.block(v(x, 1.97, -0.28), v(1.52, 1.87, 0.07), cloth(dye));
			for y in [1.13, 2.79] {
				q.block(v(x, y, -0.233), v(1.56, 0.06, 0.04), LIP);
			}
			q.torus(v(x, 2.03, -0.19), 0.44, 0.038, Quat::from_rotation_x(FRAC_PI_2), LIP);
			q.ball(v(x, 2.03, -0.16), v(0.27, 0.27, 0.055), glaze(0xd68549));
			for k in -3..=3 {
				q.block(v(x + k as f32 * 0.21, 0.986, -0.28), v(0.088, 0.18, 0.06), cloth(IVORY));
			}
			let bed = if wing { v(a * (w - 1.49), 0., 1.27) } else { v(x, 0., -2.15) };
			q.section(bed, 0., |q| {
				q.block(v(0., 0.42, 0.), v(1.69, 0.6, 2.53), timber);
				q.block(v(0., 0.79, 0.), v(1.72, 0.17, 2.56), cloth(IVORY));
				q.block(v(0., 0.9, 0.39), v(1.74, 0.1, 1.37), cloth(dye));
			});
			q.block(v(gap, 0.136, -1.41), v(1.42, 0.03, 3.06), Finish::Brocade.tint(dye));
			q.section(v(x, 0.12, 1.56), FRAC_PI_2, |q| {
				furniture::table(q);
				match self.trade {
					0 => furniture::meal(q),
					1 => furniture::scrolls(q),
					_ => {
						for i in -2..=2 {
							q.cylinder(
								v(i as f32 * 0.58, 1.12, 0.),
								0.21,
								0.39,
								cloth(if i % 2 == 0 { RED } else { JADE }),
							);
						}
					}
				}
			});
			if wing {
				q.block(
					v(a * (w - 2.78), 1.68, 1.64),
					v(0.08, 2.33, 2.56),
					Finish::Brocade.tint(dye),
				);
				q.block(v(-a * (w - 1.72), 0.48, -2.83), v(2.38, 0.72, 1.1), timber);
			} else {
				let z = if screen { 2.36 } else { 1.69 };
				let length = if screen { 1.76 } else { 3.12 };
				q.block(v(a * (w - 0.86), 0.43, z), v(0.87, 0.61, length), timber);
				q.block(v(a * (w - 0.86), 0.81, z), v(0.94, 0.16, length + 0.06), cloth(dye));
			}
			q.cylinder(v(0., h - 0.6, 1.8), 0.19, 0.52, glow(0xffc473));
		});
		q.light(v(0., h - 1., 1.8), 0xffaf67, 2050., 5.2);
	}
}

#[test]
fn street_plans_keep_four_gardens_and_separate_roofs() {
	let mut layouts = std::collections::HashSet::new();
	for seed in 0..512 {
		let hash = SeededHash::new(seed);
		let site = Site::new(hash);
		let plan = streets::Plan::new(site, hash);
		assert_eq!(plan.lots.iter().filter(|p| p.garden).count(), 4);
		// The pole of a crosswise market can be on either side of the
		// cross street. Count the orientations independently of setbacks.
		let mut turn = 0;
		let mut boxes = Vec::new();
		for lot in plan.lots {
			let w = lot.half;
			let (width, depth) = if lot.garden { (w, 5.) } else { (w + 0.26, 4.265) };
			let (dx, dz) = if lot.yaw.sin().abs() > 0.5 {
				(depth, width)
			} else {
				if lot.at.x * site.hand < 0. {
					turn = if lot.at.z < 28.5 { 1 } else { 2 };
				}
				(width, depth)
			};
			let lo = lot.at - v(dx, 0., dz);
			let hi = lot.at + v(dx, 0., dz);
			for &(a, b) in &boxes {
				assert!(
					!lo.cmple(b).all() || !hi.cmpge(a).all(),
					"overlap on seed {seed} at {:?}",
					lot.at
				);
			}
			boxes.push((lo, hi));
		}
		layouts.insert((site.hand > 0., site.elbow, turn));
	}
	assert_eq!(layouts.len(), 2 * 2 * 3);
}
