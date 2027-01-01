//! The Fold. Terraces face the launch trench. Their stairs open onto a
//! common loading gallery, so even a stationary hoist leaves a way home.
use super::*;
use bevy_math::vec3 as v;
#[cfg(test)]
mod checks;
mod crossings;
mod freight;
mod homes;
mod profile;
pub use profile::FoldSkin;

fn shell(q: &mut Quarter, skin: FoldSkin, at: Vec3, scale: Vec3, tint: u32) {
	q.instance(Form::Fold(skin), at, scale, Quat::IDENTITY, tint);
}

const ROAD: f32 = 1.12;
const PITCH: f32 = 4.1;
const SILT: u32 = flagstone(0xa99a85);
const BLACK: u32 = alloy(0x27343b);
const SHELL: u32 = Finish::Cast.tint(0xddc79d);
const LIGHT: u32 = glow(0xa0ddd1);
const RUST: u32 = Finish::Enamel.tint(0x9d4934);
const BRONZE: u32 = brass(0xcd934e);
const JADE: u32 = glaze(0x27706e);
const INK: u32 = Finish::Slate.tint(0x354456);
const LINEN: u32 = Finish::Sailcloth.tint(0xd9af72);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FoldRoom {
	tower: u8,
	level: u8,
}

/// Ten residential cores, then nine hoist halls on each bank. A bit at
/// position i opens the wall between freight halls i and i+1 on a bank.
#[derive(Debug, PartialEq)]
pub struct FoldPlan {
	seed: u32,
	heights: [u8; 10],
	links: [u8; 2],
	deck: u8,
	spans: [u8; 2],
}
fn side(bank: u8) -> f32 {
	if bank == 0 {
		-1.
	} else {
		1.
	}
}
fn crossing(i: u8) -> f32 {
	39. - 26. * i as f32
}
fn pose(tower: u8) -> (Vec3, f32) {
	let (bank, x, z) = if tower < 10 {
		(tower / 5, 32., 52. - 26. * (tower % 5) as f32)
	} else {
		((tower - 10) / 9, 56., 52. - 13. * ((tower - 10) % 9) as f32)
	};
	(v(x * side(bank), ROAD, z), if bank == 0 { PI } else { 0. })
}
impl FoldPlan {
	pub const LIMIT: usize = 8;
	fn new(seed: u32) -> Self {
		let h = SeededHash::new(seed);
		let deck = 4 + (h.unit(710) * 2.99) as u8;
		let heights = std::array::from_fn(|t| {
			let i = t as u32 % 5;
			if i == 4 {
				13
			} else {
				(4 + (h.unit(40 + i + t as u32 / 5 * 8) * 6.) as u8).max(deck + 1)
			}
		});
		let spans = [u8::from(h.unit(711) < 0.5), 2 + u8::from(h.unit(712) < 0.5)];
		let links = std::array::from_fn(|bank| {
			// One walk-through pair per three loading bays.
			let mut mask = 0;
			for i in 0..3 {
				mask |= 1 << (3 * i + u32::from(h.unit(720 + bank as u32 * 3 + i) < 0.5));
			}
			mask
		});
		Self { seed, heights, links, spans, deck }
	}
	fn height(&self) -> f32 {
		self.deck as f32 * PITCH
	}
	fn hash(&self, t: u8) -> SeededHash {
		SeededHash::new(self.seed.wrapping_add((t as u32 + 1) * 7103))
	}
	pub fn rooms(&self) -> impl Iterator<Item = FoldRoom> + '_ {
		(0..28).flat_map(|tower| {
			let levels = self.heights.get(tower as usize).copied().unwrap_or(2);
			(0..levels).map(move |level| FoldRoom { tower, level })
		})
	}
	fn offset(&self, id: FoldRoom) -> f32 {
		id.level as f32 * if id.tower < 10 { PITCH } else { self.height() }
	}
	pub fn select(&self, eye: Vec3, previous: &[FoldRoom]) -> Vec<FoldRoom> {
		let mut near = Vec::with_capacity(Self::LIMIT + 1);
		for id in self.rooms() {
			let (at, yaw) = pose(id.tower);
			let p = Quat::from_rotation_y(-yaw) * (eye - at);
			let (lo, hi, z) = if id.tower < 10 { (-19., 10.2, 10.7) } else { (-5.7, 5.7, 6.5) };
			let dy = p.y - self.offset(id);
			let d = (lo - p.x).max(p.x - hi).max(0.).powi(2)
				+ (p.z.abs() - z).max(0.).powi(2)
				+ (-dy).max(dy - PITCH).max(0.).powi(2);
			if d > 22. * 22. || (d > 18. * 18. && !previous.contains(&id)) {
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
	pub fn detail(&self, id: FoldRoom) -> Quarter {
		let (at, yaw) = pose(id.tower);
		let mut q = Quarter::default();
		q.section(at + Vec3::Y * self.offset(id), yaw, |q| {
			if id.tower < 10 {
				homes::fit(q, self, id)
			} else {
				freight::fit(q, self, id)
			}
		});
		q
	}
}

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let plan = FoldPlan::new(seed);
	q.public_walk = Some([v(46., ROAD, 50.), v(46., ROAD, -50.)]);
	q.block(v(0., -4.2, 0.), v(132., 8., 132.), basalt(0x453e39));
	for bank in 0..2 {
		let s = side(bank);
		q.block(v(s * 36., ROAD - 0.7, 0.), v(60., 1.4, 132.), SILT);
		q.block(v(s * 4.6, -0.04, 0.), v(0.7, 0.4, 132.), BLACK);
		q.block(v(s * 4.6, 0.17, 0.), v(0.068, 0.062, 132.), LIGHT);
		for i in 0..5 {
			let t = bank * 5 + i;
			let (at, yaw) = pose(t);
			q.section(at, yaw, |q| homes::stack(q, &plan, t));
			let p = v(9.2 * s, ROAD, at.z);
			q.cone(p + Vec3::Y * 0.42, 2.1, 2.4, 0.84, basalt(0x55535a));
			q.torus(p + Vec3::Y * 0.8, 2.36, 0.09, Quat::IDENTITY, BRONZE);
			q.trees.push(p + Vec3::Y * 0.84);
		}
		for i in 0..9 {
			let t = 10 + 9 * bank + i;
			let (at, yaw) = pose(t);
			q.section(at, yaw, |q| freight::hall(q, &plan, t));
		}
		crossings::gallery(q, &plan, s);
	}
	for i in 0..4 {
		crossings::coil(q, &plan, i);
	}
	for (z, y, angle) in [(22., 7., 0.06), (-24., 12., 3.21)] {
		q.section(v(0., y, z), angle, |q| meridian::ship(q, alloy(0x985338)));
	}
	q.view("terrace", v(4., 13., 41.), v(26., 12., 26.), 1.02);
	q.view("fold", v(71., 77., 106.), v(0., 26., 0.), 0.98);
	q.view("rail", v(-3.3, 4.8, 63.), v(4., 24., -12.), 1.22);
	q.view("lifts", v(-9., 28., 27.), v(32., 29., -13.), 1.12);
	let y = ROAD + plan.height();
	q.view("fold-gallery", v(45., y + 1.65, 32.), v(47., y + 2.5, 13.), 1.18);
	let z = crossing(plan.spans[0]);
	q.view("fold-crossing", v(16., y + 1.67, z), v(-12., y + 5., z), 1.25);
	q.view("fold-plan", v(0., 170., 4.), v(0., 0., 0.), 0.82);
	q.view("fold-throat", v(0., 10., 65.), v(0., 26., 10.), 1.22);
	q.view("fold-dawn", v(-54., 59., 101.), v(0., 28., 0.), 1.03);
	q.view("fold-bank", v(3., 7., 6.), v(32., 19., 0.), 1.28);
	q.view("fold-winch", v(45., y + 32., 74.), v(55., y + 17., 36.), 1.04);
	q.view("fold-rim", v(9., y + 11., 33.), v(28., y + 4., 10.), 1.22);
	q.fold = Some(Box::new(plan));
}
