//! Keep the six lot numbers on each landing stable even where a public
//! garden replaces two homes or the central shop takes both frontages.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pattern {
	pub(crate) bell: usize,
	pub(crate) lane: usize,
	pub(crate) fork: Option<usize>,
	pub(crate) classic: bool,
	pub(super) courts: [Court; 14],
	occupied: u64,
}

pub(crate) const PLAZA: f32 = 16.;
pub(crate) const SPLIT: f32 = 5.35;
impl Pattern {
	pub(crate) fn new(seed: u32) -> Self {
		let k = SeededHash::new(seed);
		let mut p = Self {
			bell: 6,
			lane: 1,
			fork: None,
			classic: (0.68..0.84).contains(&k.unit(1012)),
			courts: std::array::from_fn(|i| court(seed, i / 2, i % 2)),
			occupied: (1 << 42) - 1,
		};
		if p.classic {
			return p;
		}
		let pick = |salt, n: usize| ((k.unit(salt) * n as f32) as usize).min(n - 1);
		match pick(1011, 3) {
			0 => p.bell = 2 + pick(1013, 3),
			1 => {
				p.lane = 2 * pick(1014, 2);
				p.bell = 1 + pick(1015, 5);
			}
			_ => {}
		}
		// Leave a full landing on both sides of a fork. In particular
		// don't run a diagonal flight into a pier of the bell tower.
		let mut rows = [1, 2, 3, 4, 5];
		rows.sort_by_key(|&r| k.unit(1100 + r as u32).to_bits());
		if k.unit(1016) < 0.82 {
			let r = rows.into_iter().find(|&r| r != p.bell && r != p.bell + 1).unwrap();
			p.fork = Some(r);
			p.occupied &= !(1 << (r * 6 + 3));
			p.courts[2 * r..2 * r + 2].fill(Court::Private);
		}
		// Allocate scarce uses before scattering the rest. Even a busy
		// market retains a workshop, a yard and both upper route types.
		let mut bays: [usize; 14] = std::array::from_fn(|i| i);
		bays.sort_by_key(|&i| k.unit(1200 + i as u32).to_bits());
		let mut free = bays.into_iter().filter(|&i| Some(i / 2) != p.fork);
		for kind in [Court::Gallery, Court::Workshop, Court::Garden, Court::Yard, Court::House] {
			p.courts[free.next().unwrap()] = kind;
		}
		for i in free.by_ref().take(1 + pick(1017, 3)) {
			p.courts[i] = Court::Square;
			p.occupied &= !(3 << (i / 2 * 6 + i % 2 * 2 + 1));
		}
		for i in free.take(pick(1018, 3)) {
			p.courts[i] = Court::House
		}
		p
	}
	pub(crate) fn active(self, i: usize) -> bool {
		self.occupied & (1 << i) != 0
	}
	pub(crate) fn square(self, row: usize, bay: usize) -> bool {
		self.courts[row * 2 + bay] == Court::Square
	}
	pub(crate) fn island(self, i: usize) -> bool {
		self.fork == Some(i / 6) && i % 6 == 2
	}
	pub(crate) fn house(self, i: usize) -> bool {
		(1..5).contains(&(i % 6)) && self.courts[i / 6 * 2 + (i % 6 - 1) / 2] == Court::House
	}
	pub(crate) fn trade(self, seed: u32, i: usize) -> u32 {
		let shop = if self.house(i) && i % 2 == 0 { i - 1 } else { i };
		if self.classic {
			(seed % 4 + (i + i / 6) as u32) % 4
		} else {
			(SeededHash::new(seed).unit(1320 + shop as u32) * 4.).min(3.) as u32
		}
	}

	// Move the summit apron into the climb. The original terrain lot,
	// total run, grade of each flight and all three lane axes survive.
	pub(crate) fn arrange(self, market: &mut OldCityMarket) {
		for (r, node) in market.nodes.iter_mut().enumerate() {
			let t = &mut node.terrace;
			if r > self.bell {
				node.position.y += PLAZA;
				t.center_xz.y += PLAZA;
				t.building.bounds.min.z += PLAZA;
				t.building.bounds.max.z += PLAZA;
				for b in &mut node.buildings {
					b.center_xz.y += PLAZA
				}
			}
			if r >= self.bell {
				for a in t.building.steps.iter_mut().chain(&mut t.building.retaining_walls) {
					a.min.z += PLAZA;
					a.max.z += PLAZA;
				}
			}
		}
		let mut branches = Vec::new();
		for (idx, e) in market.edges.iter_mut().enumerate() {
			let r = e.from;
			let path = &mut e.payload.path;
			if r >= self.bell {
				for v in path.iter_mut().skip(usize::from(r == self.bell)) {
					v.y += PLAZA
				}
			}
			if idx % 3 != 1 {
				continue;
			}
			let end = if self.fork == Some(r) {
				0
			} else if self.fork == Some(e.to) {
				2
			} else {
				continue;
			};
			let center = path[end].x;
			for p in &mut path[end..end + 2] {
				p.x -= SPLIT
			}
			let mut other = e.clone();
			for p in &mut other.payload.path[end..end + 2] {
				p.x += 2. * SPLIT
			}
			branches.push(other);
			let t = &mut market.nodes[r].terrace.building;
			let lo = center - SPLIT - 1.41;
			let hi = center + SPLIT + 1.41;
			for step in &mut t.steps[6..12] {
				step.min.x = lo;
				step.max.x = hi
			}
			t.retaining_walls[1].max.x = lo;
			t.retaining_walls[2].min.x = hi;
		}
		market.edges.extend(branches);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn seven_landings_support_different_routes_without_changing_the_site() {
		let mut locations = [false; 3];
		let mut forks = [false; 7];
		for seed in (0..512).chain([u32::MAX]) {
			let p = Pattern::new(seed);
			assert_eq!(p, Pattern::new(seed));
			let mut market = crate::development::old_city_market::lanes::local(seed).unwrap();
			let end = market.nodes[6].terrace.building.bounds.max.z + PLAZA;
			p.arrange(&mut market);
			assert!(market.topology_is_valid());
			assert_eq!(market.edges.len(), 18 + 2 * usize::from(p.fork.is_some()));
			let top = market.nodes[6].terrace.building.bounds.max.z;
			assert!((top + if p.bell == 6 { PLAZA } else { 0. } - end).abs() < 0.001);
			assert!(market.nodes.iter().all(|n| n
				.terrace
				.building
				.retaining_walls
				.iter()
				.all(|w| w.max.x > w.min.x)));
			if let Some(r) = p.fork {
				forks[r] = true;
				assert!(p.active(r * 6 + 2) && !p.active(r * 6 + 3));
				assert_eq!(market.incident_edges(r).count(), 8);
			}
			locations[if p.bell == 6 {
				0
			} else if p.lane == 1 {
				1
			} else {
				2
			}] = true;
			if p.classic {
				assert_eq!(p.occupied.count_ones(), 42);
				assert_eq!((p.fork, p.bell, p.lane), (None, 6, 1));
			} else {
				assert!((35..=40).contains(&p.occupied.count_ones()));
				for kind in [
					Court::Square,
					Court::House,
					Court::Gallery,
					Court::Workshop,
					Court::Yard,
					Court::Garden,
				] {
					assert!(p.courts.contains(&kind));
				}
			}
		}
		assert!(locations.into_iter().all(|seen| seen));
		assert!(forks[1..6].iter().all(|seen| *seen));
		assert!(Pattern::new(73).classic);
	}
}
