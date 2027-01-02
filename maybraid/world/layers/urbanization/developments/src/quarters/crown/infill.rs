//! Liminal pieces that close the gaps between hillside developments.
//! Local -Z faces the street that serves the piece.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfillKind {
	/// Closed party-wall building filling a slot between two blocks.
	Party,
	/// Paved overlook with seats and a tree.
	Overlook,
	/// Market stall on its own landing.
	Stall,
	/// Planted terrace.
	Garden,
	/// Detached hillside cottage.
	Cottage,
	/// Retaining wall with buttresses.
	Retaining,
	/// Paving that seals a seam.
	Paving,
	/// A single tree on open ground.
	Tree,
	/// Fountain court.
	Fountain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrownInfill {
	pub kind: InfillKind,
	pub at: Vec3,
	pub yaw: f32,
	pub half: Vec2,
	/// Height of the built volume, or of the wall.
	pub height: f32,
	/// Depth of footing below `at`.
	pub foot: f32,
	pub seed: u32,
}

impl CrownInfill {
	pub fn build(self, q: &mut Quarter) {
		let h = SeededHash::new(self.seed);
		let (w, d) = (self.half.x, self.half.y);
		if self.kind == InfillKind::Tree {
			q.trees.push(self.at);
			return;
		}
		q.lowest_floor = q.lowest_floor.min(self.at.y - 1.);
		let foot = self.foot.max(1.5);
		q.section(self.at, self.yaw, |q| {
			let plinth = |q: &mut Quarter, top: u32| {
				q.block(v(0., -0.15, 0.), v(2. * w, 0.3, 2. * d), top);
				q.block(v(0., -0.3 - foot * 0.5, 0.), v(2. * w - 0.04, foot, 2. * d - 0.04), WALL);
			};
			match self.kind {
				InfillKind::Party => {
					q.block(v(0., -foot * 0.5, 0.), v(2. * w, foot, 2. * d), WALL);
					let roof = [Roof::Gable, Roof::Hip, Roof::Flat][(h.unit(2) * 2.99) as usize];
					// Break long slots into several houses of unequal height.
					let n = (2. * w / 9.).round().max(1.) as u32;
					let each = 2. * w / n as f32;
					for i in 0..n {
						let k = SeededHash::new(self.seed.wrapping_add(i * 977));
						let x = -w + each * i as f32;
						let top = self.height * (0.8 + 0.4 * k.unit(3));
						let tone = TONES[(k.unit(4) * 5.99) as usize];
						massing(q, v(x, 0., -d), v(x + each, top, d), tone, roof, k, false);
						if each > 3. {
							q.block(v(x + each * 0.5, 1.2, -d - 0.05), v(1.4, 2.4, 0.14), TIMBER);
							q.block(
								v(x + each * 0.5, 2.7, -d - 0.5),
								v(2.4, 0.12, 1.),
								cloth(DYES[(k.unit(6) * 4.99) as usize]),
							);
						}
					}
				}
				InfillKind::Paving => plinth(q, FLAGS),
				InfillKind::Retaining => {
					let top = self.height;
					q.block(v(0., (top - foot) * 0.5, 0.), v(2. * w, top + foot, 2. * d), WALL);
					q.block(v(0., top + 0.1, 0.), v(2. * w + 0.2, 0.25, 2. * d + 0.2), COPE);
					let n = (2. * w / 6.).floor().max(1.) as i32;
					for i in 0..n {
						let x = -w + 2. * w * (i as f32 + 0.5) / n as f32;
						q.block(
							v(x, (top - foot) * 0.5 - 0.5, -d - 0.3),
							v(1., top + foot - 1., 0.8),
							DARKWALL,
						);
					}
				}
				InfillKind::Overlook | InfillKind::Fountain => {
					plinth(q, PAVE);
					parapet(q, v(-w, 0., d - 0.2), v(w, 0., d - 0.2), false);
					for s in [-1., 1.] {
						parapet(q, v(s * (w - 0.2), 0., -d + 1.), v(s * (w - 0.2), 0., d), false);
					}
					if self.kind == InfillKind::Fountain {
						furniture_kit::basin(q);
					} else {
						q.section(v(0., 0., d - 1.2), 0., furniture_kit::seat);
						if w > 3.5 {
							q.section(v(w - 1.8, 0., 0.), 0., furniture_kit::bed);
						}
					}
					q.section(v(-w + 0.9, 0., -d + 0.9), 0., furniture_kit::lamp_post);
				}
				InfillKind::Stall => {
					plinth(q, FLAGS);
					q.section(v(0., 0., 0.4), PI, |q| {
						saffron_kit::booth(q, h, self.seed as usize % 7)
					});
				}
				InfillKind::Garden => {
					plinth(q, TURF);
					parapet(q, v(-w, 0., d - 0.2), v(w, 0., d - 0.2), false);
					let n = ((w * d) / 8.).clamp(1., 5.) as u32;
					for i in 0..n {
						let p = v(
							(h.unit(10 + i) - 0.5) * 1.4 * w,
							0.,
							(h.unit(20 + i) - 0.5) * 1.4 * d,
						);
						q.trees.push(q.point(p));
						q.ball(p + v(1.2, 0.4, 0.8), v(0.9, 0.6, 0.8), matte(0x557a40));
					}
				}
				InfillKind::Cottage => {
					plinth(q, FLAGS);
					let style = [houses::Style::Ridge, houses::Style::Rain, houses::Style::Clock]
						[(h.unit(7) * 2.99) as usize];
					q.section(v(0., 0., 0.5), 0., |q| {
						houses::build(q, h, 7.6, 7.2, self.seed % 4, style, false);
						q.group(Detail::Fittings, furniture_kit::parlour);
					});
				}
				InfillKind::Tree => {}
			}
		});
	}
}
