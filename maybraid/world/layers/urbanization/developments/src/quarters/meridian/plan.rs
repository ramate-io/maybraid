//! One seed describes both quays. Local +X always points out to the ships.
use super::*;
use vessel::Class;

pub(super) const DECK: f32 = 2.;
pub(super) const GALLERY: f32 = 5.04;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeridianPlan(u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PortRoom(u8);

#[derive(Clone, Copy)]
pub(super) struct Bay {
	pub side: f32,
	pub z: f32,
	pub half: f32,
	pub turn: f32,
	pub shift: f32,
	pub ship: Option<Class>,
	pub work: u8,
	pub dye: usize,
	pub lift: f32,
}
impl Bay {
	pub fn at(self) -> Vec3 {
		v(self.side * 41., 0., self.z)
	}
	pub fn yaw(self) -> f32 {
		if self.side > 0. {
			0.
		} else {
			PI
		}
	}
}
impl MeridianPlan {
	pub const LIMIT: usize = 6;
	pub(super) fn new(seed: u32) -> Self {
		Self(seed)
	}
	/// Select one opening in each third. One or more intact piers
	/// support the launch vault between any pair of passages.
	pub(super) fn crossings(self) -> [f32; 3] {
		let h = SeededHash::new(self.0);
		[
			-5. * (h.unit(175) * 1.999).floor(),
			-15. - 5. * (h.unit(176) * 2.999).floor(),
			-35. - 5. * (h.unit(177) * 1.999).floor(),
		]
	}
	pub(super) fn bays(self) -> [Bay; 6] {
		let h = SeededHash::new(self.0);
		std::array::from_fn(|i| {
			let bank = i / 3;
			let k = bank as u32 * 64;
			let side = if bank == 0 { 1. } else { -1. };
			// The cut shared by adjacent workshops moves exactly once.
			let cuts =
				[-39., -13. + 2. * (h.unit(k + 1) - 0.5), 13. + 2. * (h.unit(k + 2) - 0.5), 39.];
			let slot = i % 3;
			let (a, b) = (cuts[slot], cuts[slot + 1]);
			// Leave a lane between the projecting rail tips and the next bay.
			let travel = ((b - a) * 0.5 - 11.38).min(1.6);
			let roll = |j| h.unit(k + 8 + slot as u32 * 12 + j);
			let vacancy = (h.unit(k + 3) * if bank == 0 { 1.999 } else { 2.999 }) as usize;
			let class = match (roll(1) * 2.999) as usize {
				0 => Class::Courier,
				1 => Class::Ferry,
				_ => Class::Hauler,
			};
			Bay {
				side,
				z: -9. + side * (a + b) * 0.5,
				half: (b - a) * 0.5,
				turn: if roll(2) < 0.5 { -1. } else { 1. },
				shift: (roll(3) * 2. - 1.) * travel,
				ship: (slot != vacancy).then_some(class),
				work: if slot == vacancy { 0 } else { 1 + (roll(4) * 2.999) as u8 },
				dye: (roll(5) * 3.999) as usize,
				lift: 3.3 + roll(6) * 4.8,
			}
		})
	}
	/// The six translucent panels use the renderer's sorted transparent pass.
	/// The frames and the rest of the port use the opaque instance catalog.
	pub fn canopies(self) -> impl Iterator<Item = (Vec3, f32, Vec3)> {
		self.bays()
			.into_iter()
			.map(|b| (b.at() + Vec3::Y * DECK, b.yaw(), gallery::roof_size(b)))
	}
	pub fn rooms(self) -> impl Iterator<Item = PortRoom> {
		(0..16).map(PortRoom)
	}
	fn address(bays: &[Bay; 6], key: PortRoom) -> (Vec3, f32, Vec3) {
		let floor = Vec3::Y * (DECK + GALLERY * f32::from(key.0 % 2));
		match key.0 / 2 {
			i @ 0..=5 => {
				let b = bays[i as usize];
				(floor + b.at(), b.yaw(), v(4., 4.4, 6.8))
			}
			i => (floor + v(if i == 6 { 25. } else { -25. }, 0., 18.), 0., v(8., 4.4, 7.)),
		}
	}
	pub fn select(self, eye: Vec3, previous: &[PortRoom]) -> Vec<PortRoom> {
		let mut picked = Vec::with_capacity(Self::LIMIT + 1);
		let bays = self.bays();
		for key in self.rooms() {
			let (at, _, size) = Self::address(&bays, key);
			let d = ((eye - at - Vec3::Y * size.y * 0.5).abs() - size * v(1., 0.5, 1.))
				.max(Vec3::ZERO)
				.length_squared();
			if d > 22. * 22. || (d > 18. * 18. && !previous.contains(&key)) {
				continue;
			}
			let i = picked.partition_point(|&(distance, _)| distance <= d);
			if i < Self::LIMIT {
				picked.insert(i, (d, key));
				picked.truncate(Self::LIMIT);
			}
		}
		picked.into_iter().map(|(_, key)| key).collect()
	}
	pub fn detail(self, key: PortRoom) -> Quarter {
		let mut q = Quarter::default();
		let bays = self.bays();
		let (at, yaw, _) = Self::address(&bays, key);
		let bay = bays.get((key.0 / 2) as usize).copied();
		q.section(at, yaw, |q| gallery::furnish(q, bay, key.0 % 2 == 1));
		q
	}
}
