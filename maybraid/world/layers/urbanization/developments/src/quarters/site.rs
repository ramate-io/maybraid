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
	/// Local landing for a precinct with a single public approach.
	pub fn precinct_entrance(self, seed: u32) -> Option<Vec2> {
		match self {
			Self::PalmCourt => Some(Vec2::new(4.4, 82.5)),
			Self::Choir => Some(super::choir::entrance(seed)),
			Self::Sanctuary => Some(super::sanctuary::entrance(seed)),
			Self::Raincourt => Some(Vec2::new(0., -46.)),
			Self::Halles => self.street_entrance(true),
			Self::SpireCourt(_) | Self::HangingCloisters(_) | Self::Garth(_) => {
				super::garth::entrance(self, seed)
			}
			_ => None,
		}
	}

	/// Local street endpoint on the requested side. Overlap the floor
	/// slightly to avoid a seam. Ring Hall has only a +Z entrance.
	pub fn street_entrance(self, positive_z: bool) -> Option<Vec2> {
		let sign = if positive_z { 1. } else { -1. };
		match self {
			Self::Housing(h) => Some(Vec2::new(0., sign * (h.half_depth() - 0.2))),
			Self::Bourse => Some(Vec2::new(0., sign * 36.5)),
			Self::IronHall => Some(Vec2::new(-1.4, sign * 36.5)),
			Self::Halles if positive_z => Some(Vec2::new(0., 32.)),
			Self::Exchange => Some(Vec2::new(0., sign * 46.5)),
			_ => None,
		}
	}

	/// Half extents of the main structure used to set the street datum.
	pub fn foundation(self) -> Vec2 {
		match self {
			Self::Housing(h) => Vec2::new(24., h.half_depth()),
			Self::Halles | Self::Bourse | Self::IronHall => Vec2::new(32., 39.),
			Self::Fold => Vec2::splat(71.),
			Self::Choir => Vec2::splat(64.),
			Self::Raincourt => Vec2::new(52., 51.),
			Self::Exchange => Vec2::new(41., 39.),
			Self::Sanctuary => Vec2::splat(67.5),
			Self::Meridian => Vec2::new(91., 95.),
			Self::Eclipse => Vec2::splat(66.),
			Self::PalmCourt | Self::LoomGate | Self::BlackWeir => Vec2::splat(84.),
			Self::OldCity => Vec2::new(29., 51.),
			Self::SpireCourt(_) | Self::HangingCloisters(_) | Self::Garth(_) => {
				super::garth::reservation(self)
			}
		}
	}
	/// Earthwork also reserves the planted banks, gate stairs and landings
	/// that descend beyond the edge of the main foundation.
	pub fn reservation(self) -> Vec2 {
		match self {
			Self::Exchange => Vec2::splat(52.),
			Self::Sanctuary => Vec2::splat(70.),
			Self::Eclipse => Vec2::new(66., 75.),
			// Farthest bank stair extends 47 + (7.5 - 0.54) + 66 × 0.34 m.
			Self::Choir => Vec2::new(64., 77.),
			Self::Meridian
			| Self::Bourse
			| Self::IronHall
			| Self::Halles
			| Self::Fold
			| Self::Raincourt
			| Self::PalmCourt
			| Self::LoomGate
			| Self::BlackWeir
			| Self::Housing(_)
			| Self::SpireCourt(_)
			| Self::HangingCloisters(_)
			| Self::Garth(_)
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
		// Dusk Chime needs viable lane geometry before we reserve a pad.
		if self == Self::OldCity {
			crate::development::old_city_market::lanes::local(seed)?;
		}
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

impl super::Quarter {
	/// Low, overlapping courses of ochre paving follow the sampled surface.
	/// A narrow band of darker stones picks out the bend at walking height.
	pub fn pave_footpath(&mut self, path: &[bevy_math::Vec3]) {
		use super::{flagstone, Finish};
		use bevy_math::{vec3, Quat, Vec3, Vec3Swizzles};
		let surface = Finish::MarketFlags.tint(0xd4a46b);
		for (index, [a, b]) in path.array_windows().copied().enumerate() {
			let d = b - a;
			if d.xz().length_squared() < 0.01 {
				continue;
			}
			self.lowest_floor = self.lowest_floor.min(a.y.min(b.y) - 0.5);
			let r = Quat::from_rotation_y(d.x.atan2(d.z))
				* Quat::from_rotation_x(-d.y.atan2(d.xz().length()));
			let up = r * Vec3::Y;
			let top = a.midpoint(b);
			let length = d.length() + 0.46;
			// A round landing joins the porch steps to the path. On tight
			// bends follow the mean slope to cover the outside of the elbow.
			let incoming = if index == 0 { d } else { a - path[index - 1] };
			if index == 0 || incoming.xz().normalize().dot(d.xz().normalize()) < 0.91 {
				let normal = |v: Vec3| (Vec3::Y - v * (v.y / v.length_squared())).normalize();
				let n = (normal(incoming) + normal(d)).normalize();
				self.instance(
					super::Form::Frustum(1000),
					a - n * 0.236,
					vec3(1.32, 0.5, 1.32),
					Quat::from_rotation_arc(Vec3::Y, n),
					surface,
				);
			}
			self.rot(top - up * 0.24, vec3(2.48, 0.48, length), r, surface);
			for side in [-1., 1.] {
				self.rot(
					top + r * vec3(1.18 * side, -0.009, 0.),
					vec3(0.15, 0.046, length),
					r,
					flagstone(0x8b6745),
				);
			}
		}
	}

	/// Pave a north-south street in local coordinates. Each straight reach
	/// contributes a single supporting block to the usual collision bake.
	pub fn pave_street(&mut self, path: [bevy_math::Vec3; 4], half_width: f32) {
		use super::{flagstone, Finish};
		use bevy_math::{vec3, Quat, Vec3};
		for [start, finish] in path.array_windows().copied() {
			let delta = finish - start;
			let rotation = Quat::from_rotation_x(-(delta.y / delta.z).atan());
			let top = (start + finish) * 0.5 + Vec3::Y * 0.02;
			let up = rotation * Vec3::Y;
			// A continuous structural slab per reach, with flush stone edging.
			let length = delta.length() + 0.024;
			self.rot(
				top - up * 0.23,
				vec3(2. * half_width, 0.46, length),
				rotation,
				Finish::MarketFlags.tint(0xc49b71),
			);
			for side in [-1., 1.] {
				self.rot(
					top + Vec3::X * side * (half_width - 0.16) - up * 0.008,
					vec3(0.32, 0.04, length),
					rotation,
					flagstone(0x765441),
				);
			}
		}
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

		for kind in QuarterKind::ALL {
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
		for kind in QuarterKind::ALL {
			ground.wet = false;
			let site = kind.plan(&mut ground, Vec2::ZERO, 0.75, 12);
			assert_eq!(site.map(|s| s.pad.height), Some(42.));
			ground.wet = true;
			assert!(kind.plan(&mut ground, Vec2::ZERO, 0.75, 12).is_none());
		}
	}
}
