//! One seed describes both quays. Local +X always points out to the ships.
use super::*;
use vessel::Class;

pub(super) const DECK: f32 = 2.;
pub(super) const GALLERY: f32 = 5.04;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeridianPlan {
	seed: u32,
	vault: MeridianVault,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PortRoom(u8);

#[derive(Clone, Copy)]
pub(super) struct Bay {
	pub side: f32,
	pub offset: f32,
	pub end: Option<f32>,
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
		v(self.side * (41. + self.offset), 0., self.z)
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
	pub(super) fn new(seed: u32, vault: MeridianVault) -> Self {
		Self { seed, vault }
	}
	pub fn is_long(self) -> bool {
		self.vault == MeridianVault::Long
	}
	pub(super) fn offset(self) -> f32 {
		if self.is_long() {
			27.
		} else {
			0.
		}
	}
	pub(super) fn extension(self) -> f32 {
		if self.is_long() {
			40.
		} else {
			0.
		}
	}
	/// Select one opening in each third. One or more intact piers
	/// support the launch vault between any pair of passages.
	pub(super) fn crossings(self) -> [f32; 3] {
		let h = SeededHash::new(self.seed);
		[
			-(if self.is_long() { 5. } else { 0. }) - 5. * (h.unit(175) * 1.999).floor(),
			-15. - self.extension() * 0.5 - 5. * (h.unit(176) * 2.999).floor(),
			-35. - self.extension() - 5. * (h.unit(177) * 1.999).floor(),
		]
	}
	pub(super) fn bays(self) -> [Bay; 6] {
		let h = SeededHash::new(self.seed);
		std::array::from_fn(|i| {
			let bank = i / 3;
			let k = bank as u32 * 64;
			let side = if bank == 0 { 1. } else { -1. };
			// The cut shared by adjacent workshops moves exactly once.
			let half = 39. + self.extension() * 0.5;
			let cuts = [
				-half,
				-half / 3. + 2. * (h.unit(k + 1) - 0.5),
				half / 3. + 2. * (h.unit(k + 2) - 0.5),
				half,
			];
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
				offset: self.offset(),
				end: match slot {
					0 => Some((a - b) * 0.5),
					2 => Some((b - a) * 0.5),
					_ => None,
				},
				z: -9. - self.extension() * 0.5 + side * (a + b) * 0.5,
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
		let count = match self.vault {
			MeridianVault::Long => 28,
			MeridianVault::Marble => 20,
			MeridianVault::Ochre => 16,
		};
		(0..count).map(PortRoom)
	}
	fn address(self, bays: &[Bay; 6], key: PortRoom) -> (Vec3, f32, Vec3) {
		let floor = Vec3::Y * (DECK + GALLERY * f32::from(key.0 % 2));
		match key.0 / 2 {
			i @ 0..=5 => {
				let b = bays[i as usize];
				(floor + b.at(), b.yaw(), v(4., 4.4, 6.8))
			}
			i @ 6..=7 => (
				floor + v((25. + self.offset()) * if i == 6 { 1. } else { -1. }, 0., 18.),
				0.,
				v(8., 4.4, 7.),
			),
			i if self.vault == MeridianVault::Marble => {
				let side = if i == 8 { 1. } else { -1. };
				let z = if key.0 % 2 == 0 { -1. } else { -39. };
				(v(49.6 * side, DECK + marble::LEVEL, z), 0., v(16.2, 9., 9.))
			}
			i => {
				let z = self.crossings()[usize::from(i - 8) % 3];
				(floor + v(if i < 11 { 54. } else { -54. }, 0., z), FRAC_PI_2, v(7., 4.4, 7.5))
			}
		}
	}
	pub fn select(self, eye: Vec3, previous: &[PortRoom]) -> Vec<PortRoom> {
		let mut picked = Vec::with_capacity(Self::LIMIT + 1);
		let bays = self.bays();
		for key in self.rooms() {
			let (at, _, size) = self.address(&bays, key);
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
		let (at, yaw, _) = self.address(&bays, key);
		if self.vault == MeridianVault::Marble && key.0 >= 16 {
			q.section(at, yaw, |q| marble::furnish(q, key.0 % 2 == 0));
			return q;
		}
		let bay = bays.get((key.0 / 2) as usize).copied();
		let upper = key.0 % 2 == 1;
		let trade = if key.0 >= 16 {
			// The two banks have different uses, and each loft differs from its ground floor.
			(key.0 / 2 + 2 * u8::from(upper)) % 4
		} else if let Some(b) = bay {
			(b.work + 2 * u8::from(upper)) % 4
		} else if upper {
			1
		} else {
			2
		};
		q.section(at, yaw, |q| gallery::furnish(q, bay.is_some(), upper, trade));
		q
	}
}
