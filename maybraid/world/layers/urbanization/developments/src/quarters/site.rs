//! Siting is independent of the expensive detail expansion. A caller can
//! reserve the ground from the plan alone, then build when in visual range.
use super::QuarterKind;
use crate::{PadParams, PadPlan, SiteGround};
use bevy_math::Vec2;

#[derive(Clone, Debug, PartialEq)]
pub struct QuarterSite {
	pub kind: QuarterKind,
	pub center: Vec2,
	pub yaw: f32,
	pub pad: PadPlan,
	pub seed: u32,
}

impl QuarterKind {
	/// Half extents of the main structure used to set the street datum.
	pub fn foundation(self) -> Vec2 {
		match self {
			Self::Halles | Self::Bourse => Vec2::new(32., 39.),
			Self::Fold => Vec2::splat(71.),
			Self::Choir => Vec2::splat(64.),
			Self::Raincourt => Vec2::new(52., 51.),
			Self::Exchange => Vec2::new(41., 39.),
			Self::Sanctuary => Vec2::splat(67.5),
			Self::Meridian => Vec2::new(91., 95.),
			Self::Eclipse => Vec2::splat(66.),
			Self::PalmCourt | Self::LoomGate | Self::BlackWeir => Vec2::splat(84.),
			Self::OldCity => Vec2::new(29., 51.),
		}
	}
	/// Earthwork also reserves the planted banks, gate stairs and landings
	/// that descend beyond the edge of the main foundation.
	fn reservation(self) -> Vec2 {
		match self {
			Self::Exchange => Vec2::splat(52.),
			Self::Sanctuary => Vec2::splat(70.),
			Self::Eclipse => Vec2::new(66., 75.),
			// Farthest bank stair extends 47 + (7.5 - 0.54) + 66 × 0.34 m.
			Self::Choir => Vec2::new(64., 77.),
			Self::Meridian
			| Self::Bourse
			| Self::Halles
			| Self::Fold
			| Self::Raincourt
			| Self::PalmCourt
			| Self::LoomGate
			| Self::BlackWeir
			| Self::OldCity => self.foundation(),
		}
	}

	pub fn plan(
		self,
		ground: &mut impl SiteGround,
		center: Vec2,
		yaw: f32,
		seed: u32,
	) -> Option<QuarterSite> {
		let params = PadParams::market();
		let half = self.reservation();
		let y = ground.height_upper_on_rect(center, params.influence_half(half), yaw)?;
		let pad = PadPlan::building_skirt(center, half, yaw, y, params);
		if ground.hydro_overlaps(&pad) {
			return None;
		}
		Some(QuarterSite { kind: self, center, yaw, pad, seed })
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::ground::tests::FlatGround;

	#[test]
	fn reservation_includes_outer_works() {
		use crate::quarters::{Form, Quarter};
		use bevy_math::{Vec3, Vec3Swizzles};

		for kind in [
			QuarterKind::Bourse,
			QuarterKind::Halles,
			QuarterKind::Fold,
			QuarterKind::Choir,
			QuarterKind::Raincourt,
			QuarterKind::OldCity,
			QuarterKind::Exchange,
			QuarterKind::Sanctuary,
			QuarterKind::PalmCourt,
			QuarterKind::LoomGate,
			QuarterKind::BlackWeir,
			QuarterKind::Meridian,
			QuarterKind::Eclipse,
		] {
			for seed in [0, 17, 73, u32::MAX] {
				for p in Quarter::generate(kind, seed).parts {
					// Bound the ground-bearing shapes in the quarter's local axes.
					let r = match p.form {
						Form::Arc { .. } => p.scale * Vec3::new(1., 1., 0.5),
						Form::Batter(_) => p.scale * 0.52,
						Form::Block | Form::Shard => p.scale * 0.5,
						Form::Frustum(top) => {
							let wide = (top as f32 / 1000.).max(1.);
							p.scale * Vec3::new(wide, 0.5, wide)
						}
						Form::Boulder => p.scale * 1.17,
						_ => continue,
					};
					let half = (p.rotation * Vec3::X).abs() * r.x
						+ (p.rotation * Vec3::Y).abs() * r.y
						+ (p.rotation * Vec3::Z).abs() * r.z;
					if p.center.y <= half.y {
						let edge = (p.center.abs() + half).xz();
						assert!(edge.cmple(kind.reservation()).all(), "{kind:?} {edge:?}");
					}
				}
			}
		}
	}

	#[test]
	fn water_vetoes_each_layout_before_detail_generation() {
		let mut ground = FlatGround { height: 42., wet: false };
		for kind in [
			QuarterKind::Bourse,
			QuarterKind::Halles,
			QuarterKind::Fold,
			QuarterKind::Choir,
			QuarterKind::Raincourt,
			QuarterKind::OldCity,
			QuarterKind::Exchange,
			QuarterKind::Sanctuary,
			QuarterKind::PalmCourt,
			QuarterKind::LoomGate,
			QuarterKind::BlackWeir,
			QuarterKind::Meridian,
			QuarterKind::Eclipse,
		] {
			ground.wet = false;
			let site = kind.plan(&mut ground, Vec2::ZERO, 0.75, 12);
			assert_eq!(site.map(|s| s.pad.height), Some(42.));
			ground.wet = true;
			assert!(kind.plan(&mut ground, Vec2::ZERO, 0.75, 12).is_none());
		}
	}
}
