use super::*;

/// A room address uses the original twenty structural bays per storey.
/// Four cardinal bays are streets or light wells and have no room pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RingRoom(pub(super) u8);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingStyle {
	/// Low striped roof, straight stairs and free-standing market stalls.
	Arcade,
	/// Tensioned sails, suspended crossings and recessed through shops.
	Suspended,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingPlan {
	seed: u32,
	pub style: RingStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trade {
	Wholesale,
	Ceramics,
	Loom,
	Tea,
	Auction,
	Store,
}
impl RingRoom {
	pub(super) fn bay(self) -> u8 {
		self.0 % 20
	}
	pub(super) fn level(self) -> u8 {
		self.0 / 20
	}
	pub(super) fn angle(self) -> f32 {
		self.bay() as f32 * 18.
	}
	pub(super) fn floor(self) -> f32 {
		self.level() as f32 * H
	}
}
impl RingPlan {
	pub const LIMIT: usize = 6;
	pub fn new(seed: u32) -> Self {
		// Draw the style independently of the shop and gallery rolls.
		let style = if SeededHash::new(seed).unit(1) < 0.5 {
			RingStyle::Arcade
		} else {
			RingStyle::Suspended
		};
		Self { seed, style }
	}
	/// Pin a market independently of the seed used for its bays and fittings.
	pub fn with_style(seed: u32, style: RingStyle) -> Self {
		Self { seed, style }
	}
	pub fn seed(self) -> u32 {
		self.seed
	}
	pub fn rooms(self) -> impl Iterator<Item = RingRoom> {
		(0..60).filter(|i| i % 5 != 0).map(RingRoom)
	}
	pub(super) fn roll(self, key: u32) -> f32 {
		SeededHash::new(self.seed).unit(key)
	}
	pub(super) fn dye(self, i: u8) -> u32 {
		DYES[(self.roll(700 + i as u32) * 4.999) as usize]
	}
	// A complete drum, a pair of alternating breaks, or half rings joined
	// via the outer freight loop. Only side bays can open into the well.
	pub(super) fn layout(self) -> u8 {
		(self.roll(20) * 2.999) as u8
	}
	pub(super) fn gap(self, level: u8, bay: u8) -> bool {
		if !matches!(level, 1 | 2) || !matches!(bay, 5 | 15) {
			return false;
		}
		match self.layout() {
			0 => false,
			1 => (bay == 5) == ((level == 1) == (self.roll(21) < 0.5)),
			_ => true,
		}
	}
	pub(super) fn bridge(self, level: u8) -> Option<f32> {
		if !(1..=2).contains(&level) || (self.layout() != 2 && level != self.main()) {
			return None;
		}
		let hand = if self.roll(23) < 0.5 { -1. } else { 1. };
		Some(hand * (if level == 1 { 1. } else { -1. }) * (7. + (self.roll(24) * 8.99).floor()))
	}
	pub(super) fn main(self) -> u8 {
		if self.roll(22) > 0.68 {
			1
		} else {
			2
		}
	}
	pub(super) fn trade(self, id: RingRoom) -> Trade {
		use Trade::*;
		// Rotate the work sequence in each quadrant. Each sector has four
		// positions, even when neighbouring wings share a dye.
		let shift = (self.roll(100 + (id.0 / 5) as u32) * 3.999) as usize;
		let k = (id.bay() as usize % 5 - 1 + shift) % 4;
		match id.level() {
			0 => [Wholesale, Ceramics, Store, Wholesale][k],
			1 => [Loom, Tea, Ceramics, Store][k],
			_ => [Auction, Tea, Loom, Auction][k],
		}
	}
	pub(super) fn lift(self, id: RingRoom) -> f32 {
		if id.level() > 0
			&& (self.trade(id) == Trade::Auction || self.roll(300 + id.0 as u32) < 0.32)
		{
			0.54
		} else {
			0.
		}
	}
	pub fn position(self, id: RingRoom) -> Vec3 {
		match self.style {
			RingStyle::Arcade => ray(id.angle(), arcade::STALL, id.floor() + 1.55),
			RingStyle::Suspended => ray(id.angle(), 17.52, id.floor() + self.lift(id) + 1.55),
		}
	}
	pub fn select(self, eye: Vec3, previous: &[RingRoom]) -> Vec<RingRoom> {
		let mut near = Vec::with_capacity(12);
		for id in self.rooms() {
			let mut d = self.position(id) - eye;
			d.y *= 2.15;
			let score = d.length() - if previous.contains(&id) { 2. } else { 0. };
			if score <= 12.6 {
				near.push((score, id));
			}
		}
		near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
		near.into_iter().take(Self::LIMIT).map(|(_, id)| id).collect()
	}
	pub fn detail(self, id: RingRoom) -> Quarter {
		let mut q = Quarter::default();
		match self.style {
			RingStyle::Arcade => arcade::goods(&mut q, self, id),
			RingStyle::Suspended => {
				q.section(Vec3::Y * (id.floor() + self.lift(id)), id.angle().to_radians(), |q| {
					shop::goods(q, self, id)
				})
			}
		}
		q
	}
}
