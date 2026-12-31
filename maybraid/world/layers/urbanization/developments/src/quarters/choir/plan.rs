use super::*;
pub(super) const HALL: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VesperPlan(u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VesperRoom {
	pub(super) pod: u8,
	pub(super) level: u8,
}

#[derive(Clone, Copy)]
pub(super) struct Pod {
	pub id: usize,
	pub at: Vec3,
	pub r: f32,
	pub yaw: f32,
	pub levels: u8,
	pub spoke: bool,
	pub dye: u32,
	pub trade: u8,
	pub rise: f32,
	pub width: f32,
	pub pitch: f32,
}
pub(super) struct Layout {
	pub pods: [Pod; HALL + 1],
}

impl Layout {
	pub fn edges(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
		(0..HALL)
			.map(|i| (i, (i + 1) % HALL))
			.chain((0..HALL).filter(|&i| self.pods[i].spoke).map(|i| (i, HALL)))
	}
}
impl VesperPlan {
	pub const LIMIT: usize = 6;
	pub(super) fn new(seed: u32) -> Self {
		Self(seed)
	}
	pub(super) fn layout(&self) -> Layout {
		let h = SeededHash::new(self.0);
		// One of each pair opens onto the hall. The ninth also carries
		// the return bridge so there is always a short circuit home.
		let links = [1, 3, 5, 7].map(|i| i + usize::from(h.unit(480 + i as u32) > 0.5));
		let stacks = [1, 4, 7].map(|i| i + (h.unit(520 + i as u32) * 2.999) as usize);
		let mut pods = std::array::from_fn(|id| {
			let k = id as u32 * 32;
			let unit = |j| h.unit(k + j);
			let solo = id == HALL;
			let spoke = links.contains(&id) || id == 9;
			let levels =
				if solo || stacks.contains(&id) || (id != 0 && unit(13) > 0.83) { 2 } else { 1 };
			let mut at =
				ray(PI + id as f32 * TAU / 10. + (unit(8) - 0.5) * 0.073) * (34.8 + unit(9) * 8.4);
			at.y = if levels == 2 { 10.55 + unit(7) * 1.8 } else { 7.85 + unit(7) * 2.2 };
			// The first balcony and the public hall retain the old camera anchors.
			if id == 0 {
				at = v(4. * (unit(0) - 0.5), 7., -45. + 4. * (unit(1) - 0.5));
			}
			if solo {
				at = v(-7. + 4. * (unit(0) - 0.5), 8.7 + unit(7) * 2.1, 10. + 4. * (unit(1) - 0.5));
			}
			let yaw = if solo {
				0.14
			} else if id == 0 {
				(unit(4) - 0.5) * 1.8
			} else {
				angle(-at) + (unit(4) - 0.5) * 0.84
			};
			Pod {
				id,
				at,
				yaw,
				spoke,
				levels,
				r: if solo { 10.75 } else { 6.72 + unit(6) * 0.78 },
				dye: DYES[(unit(11) * 4.99) as usize],
				trade: if id == 0 { 0 } else { ((self.0 % 4 + id as u32) % 4) as u8 },
				rise: if solo { 32. } else { 12. + unit(2) * 10. },
				width: if solo { 14.8 } else { 5.1 + unit(3) * 3.55 },
				pitch: 0.36 + unit(5) * 0.43,
			}
		});
		// Limit each gradient after accounting for the dry landings.
		// Short links constrain nearby elevations first.
		for _ in 0..=HALL {
			let mut changed = false;
			for i in 0..HALL {
				for j in [(i + 1) % HALL, HALL] {
					if j == HALL && !pods[i].spoke {
						continue;
					}
					let (a, b) = (pods[i], pods[j]);
					let run = (b.at - a.at).with_y(0.).length() - a.r - b.r + 1.4;
					let (hi, lo) = if a.at.y > b.at.y { (i, j) } else { (j, i) };
					let cap = pods[lo].at.y + run * 0.225;
					if pods[hi].at.y > cap {
						pods[hi].at.y = cap;
						changed = true;
					}
				}
			}
			if !changed {
				break;
			}
		}
		Layout { pods }
	}

	pub fn rooms(&self) -> impl Iterator<Item = VesperRoom> {
		self.layout()
			.pods
			.into_iter()
			.flat_map(|p| (0..=p.levels).map(move |level| VesperRoom { pod: p.id as u8, level }))
	}

	pub fn select(&self, eye: Vec3, previous: &[VesperRoom]) -> Vec<VesperRoom> {
		let mut near = Vec::with_capacity(Self::LIMIT + 1);
		for p in self.layout().pods {
			let delta = eye - p.at;
			let radial = (delta.with_y(0.).length() - p.r).max(0.);
			for level in 0..=p.levels {
				let id = VesperRoom { pod: p.id as u8, level };
				let y = ((delta.y + RISE * level as f32 - RISE * 0.5).abs() - RISE * 0.5).max(0.);
				let d = radial * radial + y * y;
				if d > 19. * 19. || (d > 15. * 15. && !previous.contains(&id)) {
					continue;
				}
				let i = near.partition_point(|&(cost, _)| cost <= d);
				if i < Self::LIMIT {
					near.insert(i, (d, id));
					near.truncate(Self::LIMIT);
				}
			}
		}
		near.into_iter().map(|(_, id)| id).collect()
	}
	pub fn detail(&self, id: VesperRoom) -> Quarter {
		let p = self.layout().pods[id.pod as usize];
		let mut q = Quarter::default();
		q.section(p.at - Vec3::Y * RISE * id.level as f32, p.yaw, |q| home::fit(q, p, id.level));
		q
	}
}
