//! Orra. The head races feed two streets of canal houses. Each house
//! has a public workshop, a private stair and a loggia above the walk.
use super::*;
use bevy_math::vec3 as v;
#[cfg(test)]
mod checks;
mod district;
mod house;
mod profile;
mod works;
pub use profile::RainSkin;

const GOLD: u32 = brass(0xc68a43);
const INK: u32 = alloy(0x293b46);
const LIME: u32 = Finish::Cast.tint(0xe9d4b1);
const CLAY: u32 = Finish::Cast.tint(0xb15f37);
const WATER: u32 = Finish::Pool.tint(0x24777e);
const JADE: u32 = Finish::Enamel.tint(0x216d69);
const DYES: [u32; 5] = [0xac4630, 0xe4a335, 0x176a74, 0xe1c18a, 0x333d66];
const RISE: f32 = 3.6;
const PITCH: f32 = 8.2;
const GAP: f32 = 5.;
const WALK: f32 = 13.49;
const COURT: f32 = 2.39;

#[derive(Debug, PartialEq)]
pub struct OrraPlan(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OrraRoom {
	house: u8,
	upper: bool,
}

#[derive(Clone, Copy)]
struct Bank {
	sign: f32,
	branch: u8,
	bridges: [u8; 2],
	steps: u8,
	head: f32,
}

impl Bank {
	fn level(self) -> f32 {
		self.steps as f32 * 0.16
	}
	fn z(self, i: u8) -> f32 {
		-40.5 + i as f32 * PITCH + if i >= self.branch { GAP } else { 0. }
	}
	fn cut(self) -> f32 {
		self.z(self.branch) - (PITCH + GAP) * 0.5
	}
	fn position(self, outer: bool, i: u8) -> Vec3 {
		let x = if outer { 38.8 + self.head * 0.63 } else { 15.9 + self.head };
		v(self.sign * x, if outer { self.level() } else { 0. }, self.z(i))
	}
	fn yaw(self) -> f32 {
		self.sign * FRAC_PI_2
	}
}

impl OrraPlan {
	pub const LIMIT: usize = 8;

	/// Local X of the four head races where they meet the front edge at Z -46.
	pub fn races(seed: u32) -> [f32; 4] {
		let plan = Self(seed);
		let outer = |i| 26. + plan.bank(i).head * 0.55;
		[-outer(0), -3.89, 3.89, outer(1)]
	}
	fn bank(&self, id: u8) -> Bank {
		let h = SeededHash::new(self.0);
		let key = 13 * id as u32;
		Bank {
			sign: if id == 0 { -1. } else { 1. },
			branch: 2 + (h.unit(20 + key) * 2.999) as u8,
			// Leave the centre of each shade arcade clear. Two out of
			// three open bays get a bridge across the service channel.
			bridges: [[1, 3], [3, 5], [1, 5]][(h.unit(23 + key) * 2.999) as usize],
			steps: 3 + (h.unit(21 + key) * 2.999) as u8,
			head: h.unit(22 + key) * 1.54 - 0.77,
		}
	}
	fn site(&self, id: u8) -> (Vec3, f32) {
		let bank = self.bank(id / 15);
		let lot = id % 15;
		(bank.position(lot >= 6, if lot >= 6 { lot - 6 } else { lot }), bank.yaw())
	}
	fn hash(&self, id: u8) -> SeededHash {
		SeededHash::new(self.0.wrapping_add((1 + id as u32) * 641))
	}
	pub fn rooms(&self) -> impl Iterator<Item = OrraRoom> {
		(0..30).flat_map(|house| [false, true].map(|upper| OrraRoom { house, upper }))
	}
	pub fn select(&self, eye: Vec3, previous: &[OrraRoom]) -> Vec<OrraRoom> {
		let mut near = Vec::with_capacity(Self::LIMIT + 1);
		for id in self.rooms() {
			let (at, _) = self.site(id.house);
			let p = eye - at - Vec3::Y * (if id.upper { RISE } else { 0. } + RISE * 0.5);
			let d = (p.abs() - v(6.8, RISE * 0.5, 3.9)).max(Vec3::ZERO).length_squared();
			if d > 19. * 19. || (d > 15. * 15. && !previous.contains(&id)) {
				continue;
			}
			let i = near.partition_point(|&(cost, _)| cost <= d);
			if i < Self::LIMIT {
				near.insert(i, (d, id));
				near.truncate(Self::LIMIT);
			}
		}
		near.into_iter().map(|(_, id)| id).collect()
	}
	pub fn detail(&self, id: OrraRoom) -> Quarter {
		let mut q = Quarter::default();
		let (at, yaw) = self.site(id.house);
		let floor = at + Vec3::Y * if id.upper { RISE } else { 0. };
		q.section(floor, yaw, |q| house::fit(q, self, id));
		q
	}
}

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let plan = OrraPlan(seed);
	q.view("orra", v(-46., 37., -64.), v(0., 9., 6.), 0.98);
	q.view("races", v(-1.45, 1.82, -29.), v(0., 13., 25.), 0.97);
	q.view("veins", v(3.4, 5., 14.), v(4., 10.7, 20.5), 1.04);
	q.view("steps", v(2.15, 1.72, -3.6), v(-3., 13., 29.), 1.26);
	q.view("kilns", v(49., 20., -27.), v(-3., 12., 14.), 1.01);
	q.view("gutter", v(-26., 1.81, -33.), v(-26., 4.15, 0.), 1.2);
	q.view("court", v(-6., 12., -28.), v(1., 12., 21.), 1.03);
	q.view("orra-crown", v(22., 24., -21.), v(0., 18., 26.), 1.1);
	q.view("orra-map", v(0., 110., -0.1), v(0., 0., 0.), 0.87);
	q.block(v(0., -2.5, 0.), v(96., 5., 94.), flagstone(0xb69878));
	district::procession(q);
	q.public_walk = Some([v(0., 0., -40.), v(0., 0., 8.)]);
	q.section(v(0., 2.35, 29.), 0., |q| cistern::build(q, seed));
	works::build(q);
	for i in 0..2 {
		district::bank(q, plan.bank(i));
	}
	for id in 0..30 {
		let (at, yaw) = plan.site(id);
		q.section(at, yaw, |q| house::shell(q, &plan, id));
	}
	q.orra = Some(Box::new(plan));
}
