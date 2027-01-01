//! A pair of streets, four lots per side, six elevations. The address is
//! floor / lot / bank. Reconstruct a lot without storing a list of rooms.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverhangPlan(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Wing(pub(super) u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Use {
	Foundry,
	Dispatch,
	Survey,
	Council,
	Archive,
	Dining,
	Nursery,
}

impl Wing {
	pub(super) fn at(floor: u8, lot: u8, bank: u8) -> Self {
		Self(floor * 8 + lot * 2 + bank)
	}
	pub(super) fn level(self) -> u8 {
		self.0 / 8
	}
	pub(super) fn lot(self) -> u8 {
		self.0 / 2 % 4
	}
	pub(super) fn bank(self) -> u8 {
		self.0 % 2
	}
	pub(super) fn sign(self) -> f32 {
		if self.bank() == 0 {
			-1.
		} else {
			1.
		}
	}
	pub(super) fn y(self) -> f32 {
		self.level() as f32 * H
	}
	pub(super) fn z(self) -> f32 {
		street(self.lot())
	}
	pub(super) fn origin(self) -> Vec3 {
		v(ROOT * self.sign(), self.y(), self.z())
	}
	pub(super) fn yaw(self) -> f32 {
		-self.sign() * FRAC_PI_2
	}
}

impl OverhangPlan {
	pub const LIMIT: usize = 6;
	pub(super) fn roll(self, k: u32) -> f32 {
		SeededHash::new(self.0).unit(k)
	}
	pub(super) fn hand(self) -> u8 {
		u8::from(self.roll(17) < 0.5)
	}
	// The passage through a pair of buildings moves between decks.
	pub(super) fn link(self, floor: u8) -> u8 {
		let mut bay = (self.roll(21) * 3.999) as u8;
		for i in 1..=floor {
			// Never stack two covered crossings. Reserve the highest
			// street-facing lot for a long survey office.
			let step = 1 + (self.roll(21 + u32::from(i)) * 2.999) as u8;
			let next = (bay + step) % 4;
			bay = if i == TOP && next == 3 { (bay + 1) % 3 } else { next };
		}
		bay
	}
	pub(super) fn crossing(self, w: Wing) -> bool {
		w.level() > 0 && w.lot() == self.link(w.level())
	}
	/// Public cross streets which do not pass through a building.
	pub fn promenade(self, floor: u8) -> Option<f32> {
		matches!(floor, 2 | 4).then(|| street((self.link(floor) + 2) % 4))
	}
	pub(super) fn lane(self, floor: u8, lot: u8) -> bool {
		self.promenade(floor) == Some(street(lot))
	}
	fn owner(self, w: Wing) -> u8 {
		// The two end lots alternate across the street, while the inner
		// lots can stack into a double-height cluster on the same bank.
		if w.lot() == 0 || w.lot() == 3 {
			(self.hand() + w.level() + w.lot()) % 2
		} else {
			u8::from(self.roll(100 + u32::from(w.0 / 2)) < 0.5)
		}
	}
	pub(super) fn occupied(self, w: Wing) -> bool {
		if w.level() == 0 {
			return w.lot() != 1 || w.bank() == self.hand();
		}
		if self.crossing(w) {
			return true;
		}
		if self.lane(w.level(), w.lot()) {
			return false;
		}
		w.bank() == self.owner(w)
			&& (matches!(w.lot(), 0 | 3) || self.roll(160 + u32::from(w.0 / 2)) > 0.24)
	}
	pub fn rooms(self) -> impl Iterator<Item = Wing> {
		(0..48).map(Wing).filter(move |&w| self.occupied(w))
	}
	/// Length to the spring line of the curved lookout, or to a bridge door.
	pub(super) fn length(self, w: Wing) -> f32 {
		let u = self.roll(240 + w.0 as u32);
		if w.level() == 0 {
			7. + 2.4 * u
		} else if self.crossing(w) {
			8. + 6. * u
		} else if w.lot() == 3 && w.level() >= 3 {
			21. + 4. * u
		} else {
			10. + 14. * u
		}
	}
	pub(super) fn width(self, w: Wing) -> f32 {
		4.45 + 1.33 * self.roll(320 + w.0 as u32)
	}
	pub(super) fn job(self, w: Wing) -> Use {
		use Use::*;
		if w.level() == 0 {
			return if (w.lot() + w.bank()) % 2 == 0 { Foundry } else { Dispatch };
		}
		if self.crossing(w) {
			return if w.bank() == (w.level() + self.hand()) % 2 { Council } else { Dining };
		}
		if w.lot() == 3 && w.level() >= 3 {
			return Survey;
		}
		[Archive, Nursery, Survey, Dispatch][(self.roll(400 + w.0 as u32) * 3.999) as usize]
	}
	pub fn position(self, w: Wing) -> Vec3 {
		let reach = self.length(w) + if self.crossing(w) { 0. } else { self.width(w) };
		w.origin() + v(-w.sign() * reach * 0.5, 1.55, 0.)
	}
	pub fn select(self, eye: Vec3, previous: &[Wing]) -> Vec<Wing> {
		let mut near = Vec::new();
		for w in self.rooms() {
			let center = self.position(w);
			let mut delta = (eye - center).abs();
			// Distance to the whole floor plate, including its projecting end.
			delta.x = (delta.x - (center.x - w.origin().x).abs()).max(0.);
			delta.z = (delta.z - self.width(w)).max(0.);
			delta.y *= 2.25;
			let score = delta.length() - if previous.contains(&w) { 2. } else { 0. };
			if score < 13. {
				near.push((score, w))
			}
		}
		near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
		near.into_iter().take(Self::LIMIT).map(|(_, w)| w).collect()
	}
	pub fn detail(self, w: Wing) -> Quarter {
		let mut q = Quarter::default();
		q.section(w.origin(), w.yaw(), |q| rooms::fit(q, self, w));
		q
	}
}
