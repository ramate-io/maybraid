//! Bounded visual current evaluated from the same contributors as the free surface.
use crate::primitive::{complex::HydroComplex, hydro::HydroFootprint};
use bevy_math::{Vec2, Vec3};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SurfaceFlow {
	pub velocity: Vec2,
	pub turbulence: f32,
}

impl HydroComplex {
	/// Visual current, in metres per second. Standing contributors dilute the
	/// momentum at mouths. No normalization after blending: junction speed is real.
	pub fn surface_flow(&self, p: Vec2, rest_normal: Vec3, clearance: f32) -> SurfaceFlow {
		if !clearance.is_finite() || clearance <= 0.0 {
			return SurfaceFlow::default();
		}
		let n = rest_normal.try_normalize().filter(|n| n.is_finite()).unwrap_or(Vec3::Y);
		let gravity = Vec3::NEG_Y;
		let tangent = gravity - n * gravity.dot(n);
		let downhill = Vec2::new(tangent.x, tangent.z);
		let mut velocity = Vec2::ZERO;
		let mut turbulence = 0.0;
		let mut weight = 0.0;
		for c in self.surface_contributors(p) {
			weight += c.weight;
			let Some(axis) = c.node.downstream_unit() else { continue };
			let HydroFootprint::Reach(reach) = &c.node.primitive.footprint else { continue };
			let projected = downhill.dot(axis);
			// A falling authored reach cannot use the flat-water fallback to push
			// visually uphill against the supplied resting-surface gradient.
			if c.node.river_topology.is_some() && c.node.reach_grade() > 1e-6 && projected < -1e-6 {
				continue;
			}
			let along = projected.max(0.0);
			// Fade lateral banks, not capsule end caps: an adjacent reach
			// can own the free surface at its cap inside a connected channel.
			let cross_track = reach.frame(p).1.abs();
			let wet_width = c.node.reach_half_width(p).max(0.01);
			let bank = (1.0 - cross_track / wet_width).clamp(0.0, 1.0);
			let lateral =
				(downhill - axis * downhill.dot(axis)).clamp_length_max(0.25 * along * bank);
			let dir = (axis * along + lateral).try_normalize().unwrap_or(axis);
			let grade = c.node.reach_grade().clamp(0.0, 1.0);
			let area = c.node.contributing_area.max(0.0);
			let speed = (((grade * 9.81 * clearance.min(8.0)).sqrt() * 2.0
				+ 0.18 + area.sqrt().ln_1p() * 0.025)
				* (reach.half_width / wet_width).clamp(1.0, 1.3))
			.clamp(0.0, 6.0);
			let shallow = (clearance / 0.35).clamp(0.0, 1.0);
			velocity += c.weight * dir * speed * bank.sqrt() * shallow;
			turbulence += c.weight * (speed * grade.sqrt() / clearance.max(0.4)).clamp(0.0, 1.0);
		}
		if weight > 1e-6 {
			velocity /= weight;
			turbulence /= weight;
		}
		if !velocity.is_finite() {
			return SurfaceFlow::default();
		}
		SurfaceFlow {
			velocity: velocity.clamp_length_max(6.0),
			turbulence: turbulence.clamp(0.0, 1.0),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::primitive::{
		hydro::{Ellipse, HydroElevation, HydroPrimitive, RadialBowl, ReachProfile, ReachSegment},
		node::HydroNode,
		parameters::HydroParams,
	};
	use procedural_common::Bounds2;
	fn reach(a: Vec2, b: Vec2, levels: [f32; 2]) -> HydroNode {
		HydroNode::new(
			HydroPrimitive {
				footprint: HydroFootprint::Reach(ReachSegment { a, b, half_width: 10.0 }),
				elevation: HydroElevation::Reach(ReachProfile {
					surface_a: levels[0],
					surface_b: levels[1],
					center_depth: 4.0,
				}),
				influence_pad: 10.0,
			},
			HydroParams::default(),
			10.0,
		)
	}
	fn complex(nodes: Vec<HydroNode>) -> HydroComplex {
		HydroComplex::new(Bounds2::from_xz(-100.0, -100.0, 100.0, 100.0), 1).with_hydro(nodes)
	}
	#[test]
	fn tilted_and_reversed_reach_flow_downhill() {
		for node in [
			reach(Vec2::new(-40.0, 0.0), Vec2::new(40.0, 0.0), [40.0, 30.0]),
			reach(Vec2::new(40.0, 0.0), Vec2::new(-40.0, 0.0), [30.0, 40.0]),
		] {
			let c = complex(vec![node]);
			let flow = c.surface_flow(Vec2::ZERO, Vec3::new(0.125, 1.0, 0.0), 4.0);
			assert!(flow.velocity.x > 0.0 && flow.velocity.y.abs() < 1e-5);
			assert!(flow.velocity.length() <= 6.0);
			assert_eq!(c.surface_flow(Vec2::new(0.0, 10.0), Vec3::Y, 0.0), SurfaceFlow::default());
		}
	}
	#[test]
	fn level_direction_and_degenerate_reach_are_finite() {
		let directed =
			reach(-Vec2::X * 40.0, Vec2::X * 40.0, [30.0, 30.0]).with_downstream(Vec2::X, 1000.0);
		assert!(complex(vec![directed]).surface_flow(Vec2::ZERO, Vec3::Y, 2.0).velocity.x > 0.0);
		for node in [
			reach(Vec2::ZERO, Vec2::ZERO, [30.0, 30.0]),
			reach(-Vec2::X * 40.0, Vec2::X * 40.0, [30.0, 30.0]),
		] {
			assert_eq!(
				complex(vec![node]).surface_flow(Vec2::ZERO, Vec3::Y, 2.0).velocity,
				Vec2::ZERO
			);
		}
	}
	#[test]
	fn lake_is_still_and_dilutes_river_mouth() {
		let lake = HydroNode::new(
			HydroPrimitive {
				footprint: HydroFootprint::Ellipse(Ellipse {
					center: Vec2::ZERO,
					radii: Vec2::splat(30.0),
					rotation: 0.0,
				}),
				elevation: HydroElevation::Radial(RadialBowl { surface: 30.0, center_depth: 4.0 }),
				influence_pad: 10.0,
			},
			HydroParams::default(),
			10.0,
		);
		assert_eq!(
			complex(vec![lake.clone()]).surface_flow(Vec2::ZERO, Vec3::Y, 4.0).velocity,
			Vec2::ZERO
		);
		let river =
			reach(-Vec2::X * 40.0, Vec2::X * 40.0, [30.0, 30.0]).with_downstream(Vec2::X, 1000.0);
		let speed = complex(vec![river.clone()])
			.surface_flow(Vec2::ZERO, Vec3::Y, 4.0)
			.velocity
			.length();
		let mouth = complex(vec![river, lake])
			.surface_flow(Vec2::ZERO, Vec3::Y, 4.0)
			.velocity
			.length();
		assert!(mouth > 0.0 && mouth < speed);
	}
	#[test]
	fn bend_and_junction_keep_bounded_momentum() {
		let a = reach(Vec2::new(-40.0, -20.0), Vec2::ZERO, [32.0, 30.0]);
		let b = reach(Vec2::new(-40.0, 20.0), Vec2::ZERO, [32.0, 30.0]);
		let c = reach(Vec2::ZERO, Vec2::new(40.0, 10.0), [30.0, 28.0]);
		let h = complex(vec![
			a.clone().with_body_key(1),
			b.clone().with_body_key(1),
			c.clone().with_body_key(1),
		]);
		for p in [Vec2::ZERO, Vec2::new(10.0, 2.5), Vec2::new(-10.0, 0.0)] {
			let flow = h.surface_flow(p, Vec3::new(0.05, 1.0, 0.0), 4.0);
			assert!(
				flow.velocity.is_finite() && flow.velocity.x > 0.0 && flow.velocity.length() <= 6.0
			);
		}
		// Unkeyed pocket streams retain their min-level policy. Their end cap
		// is not a lateral bank and must not stop motion through the overlap.
		let pocket = complex(vec![a, b, c]);
		let flow = pocket.surface_flow(Vec2::new(-10.0, 0.0), Vec3::new(0.05, 1.0, 0.0), 4.0);
		assert!(flow.velocity.x > 0.0 && flow.velocity.is_finite());
	}
}
