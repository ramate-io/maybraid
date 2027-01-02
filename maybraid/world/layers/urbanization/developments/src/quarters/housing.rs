//! Housing uses either a straight court or a pair of terraced lanes.
//! The same addresses drive distant outlines and inhabited interiors.
use super::*;
use bevy_math::vec3 as v;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Housing {
	ShopLane,
	Arcade,
	RentalCourt,
	PalmRow,
	/// Signed rise to the rear lane in decimeters.
	Alley(i8),
	/// Attached rows with offset passages. Same signed terrace datum as Alley.
	Medina(i8),
	/// Industrial and residential developments of Meridian Works.
	Works(WorksBlock),
}

impl Housing {
	pub const RAMP: f32 = 5.;
	pub const LANDING: f32 = (32. + Self::RAMP) * 0.5;
	pub fn terraced(self, rise: f32) -> Self {
		let dm = (rise * 10.).round().clamp(-13., 13.) as i8;
		match self {
			Self::Medina(_) => Self::Medina(dm),
			Self::Alley(_) => Self::Alley(dm),
			_ => self,
		}
	}
	pub fn rear_rise(self) -> f32 {
		match self {
			Self::Alley(dm) | Self::Medina(dm) => f32::from(dm.clamp(-13, 13)) * 0.1,
			_ => 0.,
		}
	}

	pub fn half_width(self) -> f32 {
		match self {
			Self::Works(w) => w.half().x,
			_ => 24.,
		}
	}

	pub fn half_depth(self) -> f32 {
		if let Self::Works(w) = self {
			return w.half().y;
		}
		if self == Self::Arcade {
			16.
		} else {
			32.
		}
	}

	/// The kind that governs presentation. The gated launch vault keeps
	/// Meridian's full-detail streaming and planting.
	pub fn presented(self) -> QuarterKind {
		match self {
			Self::Works(WorksBlock::Vault) => QuarterKind::Meridian,
			_ => QuarterKind::Housing(self),
		}
	}

	/// A street silhouette for distant views.
	pub fn skyline(self, seed: u32) -> Quarter {
		self.build(seed, true)
	}

	pub(super) fn build(self, seed: u32, distant: bool) -> Quarter {
		if let Self::Works(w) = self {
			return w.build(seed, distant);
		}
		if let Self::Medina(_) = self {
			return hollow::medina::build(seed, self.rear_rise(), distant);
		}
		if let Self::Alley(_) = self {
			return hollow::block::alley(seed, self.rear_rise(), distant);
		}
		let mut q = Quarter::default();
		let depth = self.half_depth();
		let doors = depth - 3.;
		q.block(v(0., -1.6, 0.), v(48., 3.2, depth * 2.), Finish::StreetFlags.tint(0xc8976a));
		// Narrow thresholds extend beyond the structural pad onto the road.
		for z in [-depth - 1.5, depth + 1.5] {
			q.block(v(0., -0.56, z), v(4.6, 1.12, 3.4), flagstone(0xc6946b));
		}
		if self == Self::PalmRow {
			modern::loom::row(&mut q, seed, distant);
		} else {
			hollow::block::build(&mut q, self, seed, distant);
		}
		if distant {
			for side in [-1., 1.] {
				for z in [-doors, doors] {
					q.trees.push(v(side * 5., 0., z));
				}
				q.trees.push(v(side * 20., 0., 0.));
			}
			for (i, p) in std::mem::take(&mut q.trees).into_iter().enumerate() {
				let h = SeededHash::new(seed.wrapping_add(i as u32));
				let rise = 4.3 + h.unit(50) * 2.7;
				q.block(p + Vec3::Y * (rise * 0.5), v(0.44, rise, 0.44), 0x5b3b29);
				for j in 0..3 {
					let a = j as f32 * 2.1 + h.unit(49) * 3.;
					let tint = if i % 4 == 1 {
						[0xc78686, 0xf4c9b3, 0xffdec7]
					} else {
						[0x527f50, 0x92b15a, 0xb6c66b]
					};
					q.ball(
						p + v(a.sin() * 1.56, rise + j as f32 * 0.77, a.cos() * 1.56),
						v(2.45, 1.73, 2.35),
						tint[j],
					);
				}
			}
			return q;
		}
		q.public_walk = Some([v(0., 0., doors), v(0., 0., -doors)]);
		for side in [-1., 1.] {
			q.block(v(side * 2.55, 0.009, 0.), v(0.18, 0.018, depth * 2.), glaze(0x276766));
			for z in [-doors, doors] {
				q.trees.push(v(side * 5., 0., z));
			}
			let at = v(side * 13., 0., 0.);
			q.section(at, side * FRAC_PI_2, |q| match self {
				Self::ShopLane | Self::Arcade => {
					bazaar::booth_front(q, SeededHash::new(seed), (seed % 4) as usize)
				}
				Self::RentalCourt | Self::Alley(_) | Self::Medina(_) | Self::Works(_) => {
					textiles::rack(q, 0x2b7991)
				}
				Self::PalmRow => {
					q.cylinder(Vec3::Y * 0.25, 1.92, 0.5, flagstone(0xb68161));
					q.cylinder(Vec3::Y * 0.5, 1.68, 0.06, Finish::Pool.tint(0x216353));
				}
			});
			q.trees.push(v(side * 20., 0., 0.));
		}
		q
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn through_passage_survives_furnishing() -> anyhow::Result<()> {
		for kind in [Housing::Arcade, Housing::ShopLane, Housing::RentalCourt, Housing::PalmRow] {
			for seed in [0, 42, 73, u32::MAX] {
				let mut q = Quarter::generate(QuarterKind::Housing(kind), seed);
				let outlines = kind.skyline(seed);
				assert!(outlines.parts.len() < q.parts.len());
				assert!(outlines.hollow.is_none() && outlines.court.is_none());
				if let Some(homes) = q.hollow.take() {
					assert!(homes.rooms().count() >= if kind == Housing::Arcade { 8 } else { 12 });
					for room in homes.rooms() {
						q.parts.extend(homes.detail(room).parts);
					}
				} else {
					let towers = q.court.take().ok_or_else(|| {
						anyhow::anyhow!("missing towers for {kind:?} seed {seed}")
					})?;
					assert!(towers.floors().count() >= 16);
					for room in towers.floors() {
						q.parts.extend(towers.detail(room).parts);
					}
				}
				let survey = survey::Survey::new(q.parts);
				let limit = (kind.half_depth() as i32 + 3) * 2;
				for z in -limit..=limit {
					for x in [-1.15, 0., 1.15] {
						let p = v(x, 0., z as f32 * 0.5);
						assert!(survey.step(p).is_some(), "{kind:?} {seed} {p:?}");
					}
				}
			}
		}
		Ok(())
	}
}
