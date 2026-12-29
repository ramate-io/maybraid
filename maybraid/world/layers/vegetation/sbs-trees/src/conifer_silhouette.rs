//! Small, height-relative conifer refinements shared by wood, foliage and collision.

use bevy::math::Vec3;
use sbs_geometry::{BallStickChain, BallStickNode, LiamsConiferChain, LiamsConiferPhase};

pub(crate) struct ConiferSilhouette {
	height: f32,
	phase: f32,
}

impl ConiferSilhouette {
	pub(crate) fn apply(chain: &mut BallStickChain<LiamsConiferChain>, height: f32, seed: i32) {
		let shape = Self { height: height.max(1e-4), phase: seed as f32 * 2.399_963_1 };
		for (node, state) in chain.nodes.iter_mut().zip(&mut chain.hysteresis) {
			let stalk = matches!(state.phase, LiamsConiferPhase::Stalk(_));
			*node = shape.node(*node, stalk);
			match &mut state.phase {
				LiamsConiferPhase::Stalk(line) => {
					line.start = shape.node(line.start, true);
					line.end = line.end.map(|node| shape.node(node, true));
					for node in &mut line.tail {
						*node = shape.node(*node, true);
					}
					line.radius = line.start.radius;
				}
				LiamsConiferPhase::BranchOut(branch) => {
					let old = branch.inner.node.position;
					let before = old - branch.inner.incoming_ray;
					branch.inner.incoming_ray = shape.position(old) - shape.position(before);
					branch.inner.node = shape.node(branch.inner.node, false);
				}
			}
		}
	}

	fn position(&self, point: Vec3) -> Vec3 {
		let t = (point.y / self.height).clamp(0.0, 1.0);
		let radius = point.x.hypot(point.z);
		let reach = (radius / (self.height * 0.28)).clamp(0.0, 1.0);
		let lean = self.height * (0.028 * t * t + 0.009 * (t * std::f32::consts::PI).sin());
		let sag = self.height
			* (-0.035 * (reach * std::f32::consts::PI).sin() * (1.0 - t) + 0.018 * reach.powi(3));
		// Taper even branch generators with constant projection. The lower
		// whorls keep their reach, the spire approaches the bent trunk.
		let spread = 1.14 - 0.91 * t * t;
		Vec3::new(point.x * spread, point.y, point.z * spread)
			+ Vec3::new(self.phase.cos() * lean, sag, self.phase.sin() * lean)
	}

	fn node(&self, mut node: BallStickNode, stalk: bool) -> BallStickNode {
		if stalk {
			let t = (node.position.y / self.height).clamp(0.0, 1.0);
			node.radius *= 1.0 - 0.78 * t;
		}
		node.position = self.position(node.position);
		node
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use sbs_geometry::{Hysteresis, LiamsConiferSbs};

	#[test]
	fn spire_reach_narrows_relative_to_the_curved_trunk() {
		let shape = ConiferSilhouette { height: 200.0, phase: 2.0 };
		let reach = |y| {
			let stem = Vec3::Y * y;
			(shape.position(stem + Vec3::X * 30.0) - shape.position(stem))
				.with_y(0.0)
				.length()
		};
		assert!(reach(195.0) < reach(40.0) * 0.30);
	}

	#[test]
	fn refinement_keeps_graph_and_collision_source_synchronized() {
		let geometry = LiamsConiferSbs::default();
		let mut chain = geometry.build_chain();
		let original = chain.nodes.clone();
		let topology = chain.children.clone();
		ConiferSilhouette::apply(&mut chain, geometry.scale.stalk_height, 17);
		assert_eq!(chain.children, topology);
		assert_eq!(chain.nodes.len(), original.len());
		assert!(chain.nodes.iter().zip(&original).any(|(new, old)| new.position != old.position));
		for (node, state) in chain.nodes.iter().zip(&chain.hysteresis) {
			assert_eq!(*node, state.ball_stick_node());
			assert!(node.position.is_finite());
			assert!(node.radius > 0.0);
		}
		let mut repeated = geometry.build_chain();
		ConiferSilhouette::apply(&mut repeated, geometry.scale.stalk_height, 17);
		assert_eq!(chain.nodes, repeated.nodes);
	}
}
