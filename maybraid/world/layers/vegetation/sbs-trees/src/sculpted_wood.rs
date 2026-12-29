//! Deterministic wood shaping before foliage/collision extraction. Only collidable
//! structural edges are subdivided; the original graph's ancestry is retained.
use bevy::math::{Quat, Vec3, Vec3Swizzles};
use sbs_geometry::{BallStickChain, BallStickNode, Hysteresis};
use sbs_geometry::{StorybookTreeChain, StorybookTreePhase};
use std::collections::VecDeque;

pub(crate) struct SculptedWood;
impl SculptedWood {
	pub(crate) fn broadleaf(
		source: BallStickChain<StorybookTreeChain>,
		height: f32,
		seed: i32,
	) -> BallStickChain<StorybookTreeChain> {
		Self::shape(source, height, seed, false, |state, node| match &mut state.phase {
			StorybookTreePhase::Stalk(p) => p.start = node,
			StorybookTreePhase::BranchOut(p) => p.inner.node = node,
		})
	}

	pub(crate) fn shape<H: Hysteresis + Clone>(
		source: BallStickChain<H>,
		height: f32,
		seed: i32,
		banyan: bool,
		mut set_node: impl FnMut(&mut H, BallStickNode),
	) -> BallStickChain<H> {
		let h = height.max(1e-4);
		let phase = (seed as u32).wrapping_mul(2654435761) as f32
			* (std::f32::consts::TAU / u32::MAX as f32);
		let pose = |mut p: Vec3| {
			// Descenders terminate on the local ground, becoming structural prop columns.
			if banyan {
				p.y = p.y.max(0.0);
			}
			let y = (p.y / h).max(0.0);
			let r = p.xz().length() / h;
			let azimuth = p.z.atan2(p.x);
			let twist = if banyan { 0.48 } else { 0.85 };
			let turn = twist * y + 0.28 * (r * 2.4 + phase).sin() * r.min(1.0);
			let mut shaped = Quat::from_rotation_y(turn) * p;
			let asymmetry = 1.0 + 0.18 * (azimuth + phase).sin();
			shaped.x *= asymmetry;
			shaped.z *= asymmetry;
			let lean = Vec3::new(phase.cos(), 0.0, phase.sin());
			shaped += lean * (h * 0.065 * (y * 2.3).sin());
			shaped += Vec3::new(-lean.z, 0.0, lean.x) * (h * 0.035 * (y * 4.7).sin());
			// Rising shoulders and gently falling outer tips, with a fixed ground plane.
			shaped.y += h * 0.13 * (r * 2.8).sin() * y.min(1.0);
			shaped
		};
		let mut has_parent = vec![false; source.nodes.len()];
		for children in &source.children {
			for &child in children {
				has_parent[child] = true;
			}
		}
		let mut result =
			BallStickChain { nodes: Vec::new(), hysteresis: Vec::new(), children: Vec::new() };
		let mut queue = VecDeque::new();
		for (index, parented) in has_parent.iter().enumerate() {
			if !parented {
				let mut node = source.nodes[index];
				node.position = pose(node.position);
				let mut state = source.hysteresis[index].clone();
				set_node(&mut state, node);
				let output = result.nodes.len();
				result.nodes.push(node);
				result.hysteresis.push(state);
				result.children.push(Vec::new());
				queue.push_back((index, output));
			}
		}
		while let Some((original, output)) = queue.pop_front() {
			for &child in &source.children[original] {
				let a = source.nodes[original];
				let b = source.nodes[child];
				let count = if a.position.distance(b.position) > h * 0.08 { 3 } else { 1 };
				let mut parent = output;
				for step in 1..=count {
					let t = step as f32 / count as f32;
					let node = BallStickNode::new(
						pose(a.position.lerp(b.position, t)),
						a.radius + (b.radius - a.radius) * t,
					);
					let mut state = source.hysteresis[child].clone();
					set_node(&mut state, node);
					let next = result.nodes.len();
					result.children[parent].push(next);
					result.nodes.push(node);
					result.hysteresis.push(state);
					result.children.push(Vec::new());
					parent = next;
				}
				queue.push_back((child, parent));
			}
		}
		result
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[derive(Clone)]
	struct State(BallStickNode);
	impl Hysteresis for State {
		fn ball_stick_node(&self) -> BallStickNode {
			self.0
		}
		fn next_hysteresis(&self) -> Vec<Self> {
			Vec::new()
		}
	}
	fn source(scale: f32) -> BallStickChain<State> {
		let nodes = vec![
			BallStickNode::new(Vec3::ZERO, scale * 0.04),
			BallStickNode::new(Vec3::Y * scale, scale * 0.02),
			BallStickNode::new(Vec3::new(0.5, -1.0, 0.0) * scale, scale * 0.01),
		];
		BallStickChain {
			hysteresis: nodes.iter().copied().map(State).collect(),
			nodes,
			children: vec![vec![1], vec![2], vec![]],
		}
	}
	#[test]
	fn shaped_wood_keeps_ancestry_ground_and_massive_scale() -> anyhow::Result<()> {
		let shape = |scale| {
			SculptedWood::shape(source(scale), scale, 17, true, |state, node| state.0 = node)
		};
		let unit = shape(1.0);
		let massive = shape(200.0);
		let again = shape(1.0);
		assert_eq!(unit.children, massive.children);
		assert_eq!(unit.nodes.len(), 7);
		for (index, node) in unit.nodes.iter().enumerate() {
			assert_eq!(node.position, again.nodes[index].position);
			assert_eq!(node.position, unit.hysteresis[index].ball_stick_node().position);
			assert!(node.position.y >= 0.0);
			assert!((node.position * 200.0 - massive.nodes[index].position).length() < 1e-4);
			assert!((node.radius * 200.0 - massive.nodes[index].radius).abs() < 1e-5);
			for &child in &unit.children[index] {
				assert!(child > index);
			}
		}
		assert_eq!(unit.nodes[0].position, Vec3::ZERO);
		assert_eq!(unit.nodes[6].position.y, 0.0);
		assert!(
			(unit.nodes[1].position - unit.nodes[0].position)
				.cross(unit.nodes[3].position - unit.nodes[0].position)
				.length() > 0.001,
			"stalk has a genuine curved structural centerline"
		);
		Ok(())
	}
}
