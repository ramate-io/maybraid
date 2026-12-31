//! Only the seed and the chosen hall survive on the site. Rebuild a local
//! layout when constructing the shell or requesting an individual page.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EclipseHall {
	Sanctum,
	Repository,
	Garden,
	Assembly,
	Reliquary,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EclipsePlan {
	pub seed: u32,
	pub hall: EclipseHall,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct EclipseRoom(u8);

impl EclipsePlan {
	pub const LIMIT: usize = 4;
	pub fn new(seed: u32) -> Self {
		use EclipseHall::*;
		let hall = [Sanctum, Repository, Garden, Assembly, Reliquary]
			[(SeededHash::new(seed).unit(121) * 4.999) as usize];
		Self { seed, hall }
	}
	// Four side halls, two tower landings, two store bays and the central chamber.
	pub fn rooms(self) -> impl Iterator<Item = EclipseRoom> {
		(0..9).map(EclipseRoom)
	}
	pub fn position(self, id: EclipseRoom) -> Vec3 {
		Self::anchor(self.into(), id)
	}
	fn anchor(p: Plan, id: EclipseRoom) -> Vec3 {
		let side = if id.0 % 2 == 0 { -1. } else { 1. };
		let wing = p.wings[(id.0 % 2) as usize];
		ORIGIN
			+ match id.0 {
				0..=3 => v(side * wing.x, 1.5, wing.courts[id.0 as usize / 2]),
				4 | 5 => polar(side * spire::TURN, spire::RADIUS, ABOVE + 1.),
				6 | 7 => v(side * 14., lower::FLOOR + 1., 19.),
				_ => v(0., 3., -5.),
			}
	}
	pub fn select(self, eye: Vec3, previous: &[EclipseRoom]) -> Vec<EclipseRoom> {
		let plan = self.into();
		let mut near = Vec::with_capacity(Self::LIMIT + 1);
		for id in self.rooms() {
			let d = eye.distance(Self::anchor(plan, id));
			let reach = match id.0 {
				8 => 24.,
				6 | 7 => 16.,
				_ => 14.,
			};
			let score = d - if previous.contains(&id) { 3. } else { 0. };
			if score <= reach {
				near.push((score, id));
			}
		}
		near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
		near.into_iter().take(Self::LIMIT).map(|(_, id)| id).collect()
	}
	pub fn detail(self, id: EclipseRoom) -> Quarter {
		let mut q = Quarter::default();
		let p = Plan::from(self);
		let side = if id.0 % 2 == 0 { -1. } else { 1. };
		let at = Self::anchor(p, id);
		match id.0 {
			0..=3 => {
				let front = id.0 < 2;
				q.section(at.with_y(ORIGIN.y), if front { PI } else { 0. }, |q| {
					precinct::furnish(
						q,
						front == (side == p.hand),
						if front { side } else { -side },
					)
				});
			}
			4 | 5 => {
				q.section(at.with_y(ORIGIN.y + ABOVE), (side * spire::TURN).to_radians(), |q| {
					q.section(v(0., 0., 5.94), 0., |q| {
						furniture::table(q);
						furniture::scrolls(q);
					});
				})
			}
			6 | 7 => q.section(at - Vec3::Y, 0., |q| lower::stores(q, side == p.hand)),
			_ => q.section(ORIGIN, 0., |q| halls::furnish(q, p)),
		}
		q
	}
}

impl Quarter {
	pub fn eclipse(plan: EclipsePlan) -> Self {
		let mut q = Self::default();
		build_plan(&mut q, plan);
		q
	}
}
