//! Ownership lives on the coarse grid. Subcells and spine stations are only
//! sampling addresses, so a reload never renumbers a surviving rock.
use bevy::prelude::*;
use vegetation_shaders::wesl::hash::{hash_u32, hash_u32_to_unit, plant_id};

pub const SIDE: f32 = 96.;
pub const CAPACITY: usize = 48;
pub type Owner = (i32, i32);

pub fn owner(p: Vec2) -> Owner {
	let i = (p / SIDE).floor().as_ivec2();
	(i.x, i.y)
}

pub fn origin(cell: Owner) -> Vec2 {
	IVec2::new(cell.0, cell.1).as_vec2() * SIDE
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum Recipe {
	Stone,
	Talus,
	Crag,
	Shore,
	Headland,
	Reef,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FeatureId {
	pub world: u32,
	pub owner: Owner,
	pub recipe: Recipe,
	pub candidate: u32,
}

impl FeatureId {
	pub fn seed(self) -> u32 {
		let x = plant_id(self.world, self.owner.0 as u32);
		let z = plant_id(x, self.owner.1 as u32);
		plant_id(plant_id(z, self.recipe as u32), self.candidate)
	}
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
	pub id: FeatureId,
	pub center: Vec3,
	pub half: Vec3,
	pub yaw: f32,
	pub dip: f32,
	pub tone: f32,
	pub wet: f32,
}

impl Block {
	pub fn rotation(self) -> Quat {
		Quat::from_rotation_y(-self.yaw) * Quat::from_rotation_z(self.dip)
	}

	pub fn contains_xz(&self, p: Vec2, margin: f32) -> bool {
		let local = Vec2::from_angle(-self.yaw).rotate(p - self.center.xz());
		local.abs().cmple(self.half.xz() + Vec2::splat(margin)).all()
	}
}

#[derive(Debug, Clone, Copy)]
pub struct Surface {
	pub bed: f32,
	/// None means a confirmed dry column. Missing terrain is a failed sample.
	pub water: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pending {
	Busy,
	Missing,
}

pub type Samples = Result<Surface, Pending>;

#[derive(Debug, Clone, PartialEq)]
pub struct Patch {
	pub owner: Owner,
	pub blocks: Vec<Block>,
	pub overflow: usize,
}

pub(crate) fn rand(seed: u32, lane: u32) -> f32 {
	hash_u32_to_unit(seed ^ hash_u32(lane))
}

#[derive(Clone, Copy)]
pub(crate) struct Site {
	pub id: FeatureId,
	pub point: Vec2,
	pub half: Vec3,
	pub yaw: f32,
	pub dip: f32,
	pub tone: f32,
}

impl Patch {
	pub(crate) fn insert(&mut self, rock: Block) {
		if self.blocks.len() == CAPACITY {
			self.overflow += 1;
		} else {
			self.blocks.push(rock);
		}
	}

	pub(crate) fn plant(
		&mut self,
		site: Site,
		sample: &mut impl FnMut(Vec2) -> Samples,
	) -> Result<(), Pending> {
		let Site { id, point, half, yaw, dip, tone } = site;
		let center = sample(point)?;
		let axis = Vec2::from_angle(yaw);
		let a = axis * half.x * 0.72;
		let b = axis.perp() * half.z * 0.72;
		let mut lo = center.bed;
		let mut hi = lo;
		for v in [a + b, a - b, -a + b, -a - b] {
			let support = sample(point + v)?;
			if support.water.is_some() {
				return Ok(());
			}
			lo = lo.min(support.bed);
			hi = hi.max(support.bed);
		}
		if center.water.is_some() || !lo.is_finite() || hi - lo > half.y * 1.55 {
			return Ok(());
		}
		// Even the raised end of the tilted base cuts below the lowest
		// support. Reject pieces whose crowns would disappear into the slope.
		let burial = half.y * (0.35 + 0.38 * rand(id.seed(), 24));
		let y = lo + half.y * dip.cos() - half.x * dip.sin().abs() - burial;
		if y + half.y < center.bed + 0.12 {
			return Ok(());
		}
		self.insert(Block {
			id,
			center: Vec3::new(point.x, y, point.y),
			half,
			yaw,
			dip,
			tone,
			wet: 0.,
		});
		Ok(())
	}

	pub fn generate(
		world: u32,
		cell: Owner,
		mut sample: impl FnMut(Vec2) -> Samples,
	) -> Result<Self, Pending> {
		let mut patch = Self { owner: cell, blocks: Vec::new(), overflow: 0 };
		let base = origin(cell);
		let id = |recipe, candidate| FeatureId { world, owner: cell, recipe, candidate };
		let seed = id(Recipe::Crag, 0).seed();
		let tone = rand(seed, 1);
		// Curved fracture with an opening, staggered along and across strike.
		if rand(seed, 2) < 0.24 {
			let yaw = rand(seed, 3) * std::f32::consts::TAU;
			let axis = Vec2::from_angle(yaw);
			let mid =
				base + Vec2::new(0.34 + rand(seed, 4) * 0.32, 0.34 + rand(seed, 5) * 0.32) * SIDE;
			let dip = (rand(seed, 6) - 0.5) * 0.42;
			for i in 0..11 {
				let key = id(Recipe::Crag, i);
				let k = key.seed();
				if rand(k, 7) < 0.16 {
					continue;
				}
				let t = i as f32 * 0.2 - 1.;
				let scale = (1.0 - 0.67 * t.abs()) * (0.50 + 0.81 * rand(k, 8));
				let point = mid
					+ axis * (t * 24. + rand(k, 9))
					+ axis.perp() * (5. * t * t + 7. * rand(k, 10) - 3.5);
				patch.plant(
					Site {
						id: key,
						point,
						half: Vec3::new(3.6, 2.6 + rand(k, 11) * 3.2, 3.1 + rand(k, 12) * 2.)
							* scale,
						yaw: yaw + t * 0.32 + (rand(k, 13) - 0.5) * 0.45,
						dip: dip + (rand(k, 14) - 0.5) * 0.31,
						tone,
					},
					&mut sample,
				)?;
			}
		}
		for i in 0..36 {
			let k = id(Recipe::Stone, i).seed();
			if rand(k, 1) > 0.36 {
				continue;
			}
			let point = base
				+ (Vec2::new((i % 6) as f32, (i / 6) as f32)
					+ 0.14 + Vec2::new(rand(k, 2), rand(k, 3)) * 0.72)
					* (SIDE / 6.);
			if patch.blocks.iter().any(|r| r.contains_xz(point, 2.)) {
				continue;
			}
			let c = sample(point)?;
			if c.water.is_some() {
				continue;
			}
			let mut grade = Vec2::ZERO;
			let mut bend = 0.;
			let mut bank = false;
			for axis in [Vec2::X, Vec2::Y] {
				let a = sample(point + axis * 6.)?;
				let b = sample(point - axis * 6.)?;
				grade += axis * ((a.bed - b.bed) / 12.);
				bend += a.bed + b.bed - 2. * c.bed;
				bank |= a.water.is_some() || b.water.is_some();
			}
			let slope = grade.length();
			let recipe = if bank {
				if slope < 0.18 || tone < 0.58 {
					continue;
				}
				Recipe::Shore
			} else if bend > 0.35 && slope > 0.24 {
				Recipe::Talus
			} else if rand(k, 4) < 0.12 && slope < 0.55 {
				Recipe::Stone
			} else {
				continue;
			};
			let radius = 0.44 + rand(k, 5).powi(2) * 1.86;
			let yaw = if recipe == Recipe::Stone {
				rand(k, 6) * std::f32::consts::TAU
			} else {
				grade.perp().to_angle()
			};
			let half = Vec3::new(1.28, 0.70 + 0.45 * rand(k, 7), 0.78) * radius;
			patch.plant(
				Site { id: id(recipe, i), point, half, yaw, dip: 0.15 * rand(k, 8), tone },
				&mut sample,
			)?;
		}
		Ok(patch)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::collections::{BTreeMap, HashSet};

	fn level(_: Vec2) -> Samples {
		Ok(Surface { bed: 10., water: None })
	}

	#[test]
	fn reordering_and_reentry_preserve_adjacent_ownership() -> anyhow::Result<()> {
		let cells: Vec<_> = (-5..=5).flat_map(|x| (-3..=3).map(move |z| (x, z))).collect();
		let mut resident = BTreeMap::new();
		let mut seen = HashSet::new();
		for &c in &cells {
			let p = Patch::generate(42, c, level)
				.map_err(|_| anyhow::anyhow!("flat patch deferred"))?;
			assert_eq!(p.overflow, 0);
			for b in &p.blocks {
				assert_eq!(owner(b.center.xz()), c);
				assert_eq!(b.id.owner, c);
				assert!(seen.insert(b.id));
				assert!(b.center.y - b.half.y < 10.);
			}
			resident.insert(c, p);
		}
		assert!(seen.len() > 50);
		for &c in cells.iter().rev() {
			assert_eq!(resident.remove(&c), Patch::generate(42, c, level).ok());
		}
		assert_eq!(owner(Vec2::new(-0.01, SIDE)), (-1, 1));
		Ok(())
	}

	#[test]
	fn unavailable_surface_never_produces_a_dry_admission() {
		for pending in [Pending::Busy, Pending::Missing] {
			assert_eq!(Patch::generate(1, (0, 0), |_| Err(pending)), Err(pending));
		}
		let wet = Patch::generate(1, (0, 0), |_| Ok(Surface { bed: -2., water: Some(0.) }));
		assert!(wet.is_ok_and(|p| p.blocks.is_empty()));
	}

	#[test]
	fn overflow_preserves_the_first_structural_records() {
		let mut p = Patch { owner: (0, 0), blocks: vec![], overflow: 0 };
		for i in 0..CAPACITY + 7 {
			p.insert(Block {
				id: FeatureId {
					owner: p.owner,
					world: 7,
					recipe: Recipe::Stone,
					candidate: i as u32,
				},
				center: Vec3::ZERO,
				half: Vec3::ONE,
				yaw: 0.,
				dip: 0.,
				tone: 0.,
				wet: 0.,
			});
		}
		assert_eq!(p.blocks.len(), CAPACITY);
		assert_eq!(p.overflow, 7);
		assert_eq!(p.blocks[CAPACITY - 1].id.candidate, CAPACITY as u32 - 1);
	}
}
