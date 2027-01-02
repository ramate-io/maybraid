//! One record per address on the street. The shell and the room recipe use
//! the same tower frame, even in angled houses and the two gate legs.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CourtDeck {
	Return,
	Gallery,
	Fold,
	Pylon,
	Fan,
}

impl CourtDeck {
	pub(super) fn half(self) -> (f32, f32) {
		match self {
			Self::Fan => (5.5, 5.79),
			Self::Pylon => (3.21, 8.28),
			Self::Fold => (11.91, 5.79),
			_ => (10., 6.21),
		}
	}
	pub(super) fn stair(self) -> f32 {
		match self {
			Self::Fan => -3.9,
			Self::Pylon => -1.77,
			Self::Fold => -9.,
			_ => -8.,
		}
	}
	/// Local [left, right, back, front] of each slab. The stairwell spans
	/// the entire pitch between the bottom nosing and the upper landing.
	pub fn panels(self) -> [[f32; 4]; 4] {
		let (w, d) = self.half();
		let x = self.stair();
		let (a, b, c, e) = if self == Self::Return {
			hall::stair_opening()
		} else {
			(x - 1., x + 1., -3.15, 3.15)
		};
		[[-w, w, -d, c], [-w, w, e, d], [-w, a, c, e], [b, w, c, e]]
	}
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
	House,
	Weaver,
	Studio,
	Home,
	Fold,
	Pylon,
	Fan,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tower {
	pub at: Vec3,
	pub yaw: f32,
	pub dye: u32,
	pub phase: f32,
	pub levels: u8,
	pub kind: Kind,
	pub trade: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CourtRoom {
	tower: u8,
	level: u8,
}

#[derive(Debug, PartialEq)]
pub struct CourtPlan {
	towers: Vec<Tower>,
	pub(super) boulevard: bool,
}

impl Default for CourtPlan {
	fn default() -> Self {
		Self { towers: Vec::with_capacity(22), boulevard: false }
	}
}
impl Quarter {
	pub fn loom_shell(seed: u32) -> Self {
		Self::generate(QuarterKind::LoomGate, seed)
	}
}

impl CourtPlan {
	pub const LIMIT: usize = 8;

	/// Find the facing wall of the house supporting this runner. The
	/// weaving house turns through a quarter turn at any of its six sites.
	pub(super) fn socket(&self, corner: Vec3, z: f32, v: f32) -> Vec3 {
		let side = corner.x.signum();
		let Some(t) = self
			.towers
			.iter()
			.filter(|t| t.at.x.signum() == side && t.at.x.abs() < 30. && t.kind != Kind::Pylon)
			.min_by(|a, b| (a.at.z - z).abs().total_cmp(&(b.at.z - z).abs()))
		else {
			return corner + Vec3::X * side;
		};
		let (w, d) = t.deck().half();
		let y = corner.y.min(t.levels as f32 * STOREY - 2.45);
		let offset = if t.kind == Kind::Weaver {
			vec3((v - 0.5) * 5. * side, y, d + 0.11)
		} else {
			vec3(-side * (w + 0.11), y, (z - t.at.z).clamp(-3., 3.) + (v - 0.5) * 4.)
		};
		t.at + Quat::from_rotation_y(t.yaw) * offset
	}
	pub(super) fn add(&mut self, q: &mut Quarter, t: Tower) {
		// Gate legs arrive inside nested sections. Their recorded poses
		// already include the gate's translation and the pylon's yaw.
		let saved = (q.origin, q.rotation);
		q.origin = t.at;
		q.rotation = Quat::from_rotation_y(t.yaw);
		t.shell(q, self.boulevard);
		if !self.boulevard {
			rooms::views(q, t);
		} else if t.kind == Kind::Fan && t.at.x < 0. {
			let top = (t.levels - 1) as f32 * STOREY;
			q.view(
				"palm-observatory",
				vec3(-0.8, top + 1.62, 3.68),
				vec3(2., top + 1.2, -0.65),
				1.28,
			);
			q.view("palm-fan-door", vec3(0., 1.6, 7.1), vec3(0., 1.6, 0.), 1.36);
		}
		(q.origin, q.rotation) = saved;
		self.towers.push(t);
	}
	pub fn floors(&self) -> impl Iterator<Item = CourtRoom> + '_ {
		self.towers
			.iter()
			.enumerate()
			.flat_map(|(i, t)| (0..t.levels).map(move |level| CourtRoom { tower: i as u8, level }))
	}
	pub fn position(&self, id: CourtRoom) -> Vec3 {
		self.towers[id.tower as usize].at + Vec3::Y * (id.level as f32 * STOREY)
	}
	pub fn detail(&self, id: CourtRoom) -> Quarter {
		let t = self.towers[id.tower as usize];
		let mut q = Quarter {
			origin: self.position(id),
			rotation: Quat::from_rotation_y(t.yaw),
			..Quarter::default()
		};
		q.landings.push(Landing {
			at: q.origin,
			rotation: q.rotation,
			level: id.level,
			levels: t.levels,
			rise: STOREY,
			stairs: Stairs::Court { deck: t.deck(), x: t.deck().stair() },
		});
		q.group(Detail::Circulation, |q| t.circulation(q, id.level));
		q.group(Detail::Workroom, |q| rooms::fit(q, t, id.level, self.boulevard));
		q
	}
	/// Distances to oriented floor volumes. Evaluate the inverse pose once
	/// per tower, reject entire rows before visiting their storeys.
	pub fn select(&self, eye: Vec3, previous: &[CourtRoom]) -> Vec<CourtRoom> {
		let mut nearest = Vec::with_capacity(Self::LIMIT + 1);
		for (i, t) in self.towers.iter().enumerate() {
			let p = Quat::from_rotation_y(-t.yaw) * (eye - t.at);
			let (w, d) = t.deck().half();
			let horizontal = (p.x.abs() - w).max(0.).powi(2) + (p.z.abs() - d).max(0.).powi(2);
			if horizontal > 28. * 28. {
				continue;
			}
			for level in 0..t.levels {
				let key = CourtRoom { tower: i as u8, level };
				let dy = ((p.y - (level as f32 + 0.5) * STOREY).abs() - STOREY * 0.5).max(0.);
				let dist = horizontal + dy * dy;
				if dist > 28. * 28. || (dist > 24. * 24. && !previous.contains(&key)) {
					continue;
				}
				let index = nearest.partition_point(|&(other, _)| other <= dist);
				if index < Self::LIMIT {
					nearest.insert(index, (dist, key));
					nearest.truncate(Self::LIMIT);
				}
			}
		}
		nearest.into_iter().map(|(_, key)| key).collect()
	}
}

impl Tower {
	pub(super) fn deck(self) -> CourtDeck {
		match self.kind {
			Kind::Home | Kind::Studio => CourtDeck::Gallery,
			Kind::House | Kind::Weaver => CourtDeck::Return,
			Kind::Fold => CourtDeck::Fold,
			Kind::Pylon => CourtDeck::Pylon,
			Kind::Fan => CourtDeck::Fan,
		}
	}

	fn shell(self, q: &mut Quarter, boulevard: bool) {
		let h = self.levels as f32 * STOREY;
		let deck = self.deck();
		let (w, d) = deck.half();
		let balcony = deck == CourtDeck::Gallery;
		let pylon = deck == CourtDeck::Pylon;
		// The ground plate sits just proud of the court paving.
		q.block(Vec3::Y * h, vec3(w * 2., 0.34, d * 2.), cast(LIME));
		q.block(Vec3::Y * -0.12, vec3(w * 2., 0.24, d * 2.), flagstone(0x9b7157));
		for level in 1..self.levels {
			let y = level as f32 * STOREY;
			q.instance(
				Form::Palm(PalmSkin::Deck(deck)),
				Vec3::Y * y,
				Vec3::ONE,
				Quat::IDENTITY,
				wood(0x8e5439),
			);
			if balcony && level == 1 {
				continue;
			}
			// A continuous waist below the window cut-outs. The facade
			// stands outside the usable room, including at the stair turn.
			let (center, size) = if pylon {
				(vec3(w - 0.12, y + 0.54, 0.), vec3(0.24, 1.08, 2. * d))
			} else {
				(vec3(0., y + 0.54, d - 0.13), vec3(2. * w, 1.08, 0.26))
			};
			q.block(center, size, cast(self.dye));
		}
		if pylon {
			self.pylon(q, w, d, h);
			return;
		}
		for sign in [-1., 1.] {
			// The work bay looks out through the tall slit on its end
			// wall. A dark return closes the back of the stair tower.
			let low = if balcony { 2. * STOREY } else { STOREY };
			if sign < 0. || deck == CourtDeck::Fold {
				q.block(
					vec3(sign * (w - 0.19), (h + low) * 0.5, 0.),
					vec3(0.38, h - low, 2. * d - 0.08),
					cast(LIME),
				);
			} else {
				for level in (if balcony { 2 } else { 1 })..self.levels {
					let y = STOREY * level as f32;
					q.block(
						vec3(w - 0.18, y + 0.54, 0.),
						vec3(0.36, 1.08, 2. * d - 0.12),
						cast(0xbca185),
					);
				}
				for z in [-5.76, 5.76] {
					q.block(
						vec3(w - 0.18, (h + low) * 0.5, z),
						vec3(0.36, h - low, 0.74),
						wood(TEAK),
					);
				}
			}
			q.block(
				vec3(sign * (w - 0.16), STOREY * 0.5, 0.),
				vec3(0.32, STOREY, 2. * d - 0.08),
				cast(LIME),
			);
			let span = w - 1.6;
			q.block(
				vec3(sign * (w - span * 0.5), 0.53, d - 0.14),
				vec3(span, 1.06, 0.28),
				cast(LIME),
			);
			q.block(vec3(sign * 1.62, h * 0.5, d - 0.16), vec3(0.2, h, 0.3), alloy(SHADE));
			q.block(vec3(sign * 1.49, 1.55, d), vec3(0.05, 2.42, 0.055), glow(0xffcc73));
			if self.kind == Kind::House || balcony {
				let a = vec3(sign * 8.7, 0., 5.45);
				for dir in [-1., 1.] {
					q.beam(a, a + vec3(dir * 1.62, 3.72, 0.88), 0.53, cast(LIME));
				}
				q.batter(a + Vec3::Y * 0.45, vec3(1.26, 0.9, 1.37), 0.75, basalt(INK));
			}
		}
		q.block(vec3(0., h * 0.5, -d + 0.18), vec3(w * 2., h, 0.36), cast(0xb99e81));
		q.block(vec3(0., STOREY - 0.41, d - 0.13), vec3(2. * w, 0.37, 0.35), brass(BRASS));
		if balcony {
			housing::CourtHouse {
				floors: self.levels as usize,

				accent: self.dye,
				phase: self.phase * TAU,
			}
			.garden(q);
		}
		if deck == CourtDeck::Fan {
			housing::fan(q, self.at.x.signum(), self.levels as usize);
		} else if balcony && boulevard {
			housing::CourtHouse {
				floors: self.levels as usize,
				accent: self.dye,
				phase: self.phase * TAU,
			}
			.build(q);
		} else if deck == CourtDeck::Fold {
			housing::folded_facade(q, self.levels as usize, self.dye);
		} else {
			let base = if balcony || self.kind == Kind::Weaver { 2. * STOREY } else { STOREY };
			facade(q, self.levels as usize, self.dye, self.phase, base);
		}
	}
	fn pylon(self, q: &mut Quarter, w: f32, d: f32, h: f32) {
		// Window slots on the outer face line up with the four tall fins.
		for sign in [-1., 1.] {
			q.block(vec3(0., h * 0.5, sign * (d - 0.14)), vec3(2. * w, h, 0.28), cast(LIME));
			q.block(vec3(w - 0.18, h * 0.5, sign * 1.6), vec3(0.36, h, 0.32), brass(BRASS));
			q.block(
				vec3(w - 0.18, 1.65, sign * (d + 1.6) * 0.5),
				vec3(0.42, 3.3, d - 1.6),
				basalt(SHADE),
			);
			q.block(vec3(w + 0.04, 1.46, sign * 1.52), vec3(0.07, 2.78, 0.068), glow(0xfab768));
		}
		q.block(vec3(-w + 0.12, h * 0.5, 0.), vec3(0.25, h, 2. * d), cast(self.dye));
		q.block(vec3(w - 0.14, 3.35, 0.), vec3(0.36, 0.56, 2. * d), alloy(INK));
		for z in [-7.97, -4.6, 4.6, 7.97] {
			q.block(vec3(w - 0.14, h * 0.5, z), vec3(0.29, h, 0.37), alloy(SHADE));
		}
	}
	pub(super) fn partition(self, level: u8) -> hall::Partition {
		if self.kind == Kind::Weaver && level == 0 {
			return hall::Partition::Open;
		}
		if self.kind == Kind::Weaver && level == 1 {
			return hall::Partition::Screen;
		}
		match (self.trade as usize + level as usize) % 3 {
			0 => hall::Partition::Open,
			1 => hall::Partition::Counter,
			_ => hall::Partition::Screen,
		}
	}
	fn circulation(self, q: &mut Quarter, level: u8) {
		let deck = self.deck();
		if deck == CourtDeck::Return {
			let hall = hall::Hall {
				rise: STOREY,
				wall: cast,
				base: LIME,
				dye: self.dye,
				levels: self.levels,
			};
			hall.detail(q, level, self.partition(level));
			return;
		}
		let x = deck.stair();
		if level > 0 {
			for sign in [-1., 1.] {
				let at = vec3(x + sign, 0., 0.);
				hall::guard(q, at - Vec3::Z * 3.15, at + Vec3::Z * 3.15);
			}
		}
		if level + 1 == self.levels {
			hall::guard(q, vec3(x - 1., 0., 3.15), vec3(x + 1., 0., 3.15));
		} else {
			let step = |k: f32| vec3(x, STOREY * (k + 1.) / 21., 3. - k * 0.3);
			for i in 0..21 {
				q.block(
					step(i as f32) - Vec3::Y * 0.096,
					vec3(1.98, 0.192, 0.30),
					if i % 7 == 0 { brass(GILT) } else { cast(0xae866e) },
				);
			}
			for sign in [-1., 1.] {
				let at = |k| step(k) + Vec3::X * sign * 0.95;
				for k in [0., 10., 20.] {
					let p = at(k);
					q.beam(p - Vec3::Y * 0.13, p + Vec3::Y * 0.91, 0.062, alloy(INK));
				}
				for (y, width, c) in [(0.91, 0.084, brass(BRASS)), (-0.15, 0.18, alloy(SHADE))] {
					q.beam(at(0.) + Vec3::Y * y, at(20.) + Vec3::Y * y, width, c);
				}
			}
		}
		q.light(vec3(x + 1.32, 2.75, 1.45), 0xffdbaf, 4400., 7.);
		q.block(vec3(x + 1.26, 3.5, 0.), vec3(0.064, 0.06, 5.82), glow(0xffc981));
	}
}

#[cfg(test)]
#[path = "checks.rs"]
mod checks;
