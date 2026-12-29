//! Connected structural edges from the authoritative grown ball-stick graph.
//!
//! Node indices are stable for a generated archetype. Empty phase-transition
//! edges are elided, while their actual ancestry is carried through to the next
//! nonempty edge. Coincident positions never imply a connection.

use sbs_geometry::{BallStickChain, Hysteresis};
use vegetation_components::authored::WoodBranch;

pub(crate) struct AuthoredWood;

impl AuthoredWood {
	pub(crate) fn from_chain<H: Hysteresis>(chain: &BallStickChain<H>) -> Vec<WoodBranch> {
		let mut incoming = vec![None; chain.nodes.len()];
		let mut branches = Vec::new();
		// BallStickChain::build is breadth-first: every parent precedes its children.
		for (parent_index, children) in chain.children.iter().enumerate() {
			let start = chain.nodes[parent_index];
			for &child_index in children {
				let end = chain.nodes[child_index];
				let parent = incoming[parent_index];
				if start.position.distance_squared(end.position) < 1e-12 {
					incoming[child_index] = parent;
					continue;
				}
				let id = child_index as u32;
				branches.push(WoodBranch {
					id,
					parent,
					start: start.position,
					end: end.position,
					start_radius: start.radius,
					end_radius: end.radius,
				});
				incoming[child_index] = Some(id);
			}
		}
		branches
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy::math::Vec3;
	use sbs_geometry::BallStickNode;
	use vegetation_components::VegetationComponents;

	#[derive(Clone)]
	struct TestNode(BallStickNode);

	impl Hysteresis for TestNode {
		fn ball_stick_node(&self) -> BallStickNode {
			self.0
		}
		fn next_hysteresis(&self) -> Vec<Self> {
			Vec::new()
		}
	}

	#[test]
	fn skips_empty_phase_edges_without_joining_coincident_roots() {
		let nodes = vec![
			BallStickNode::new(Vec3::ZERO, 0.4),
			BallStickNode::new(Vec3::ZERO, 0.7),
			BallStickNode::new(Vec3::Y, 0.3),
			BallStickNode::new(Vec3::X, 0.6),
			BallStickNode::new(Vec3::Y, 0.3),
			BallStickNode::new(Vec3::Y * 2.0, 0.2),
		];
		let chain = BallStickChain {
			hysteresis: nodes.iter().copied().map(TestNode).collect(),
			nodes,
			children: vec![vec![2], vec![3], vec![4], vec![], vec![5], vec![]],
		};
		let wood = AuthoredWood::from_chain(&chain);
		assert_eq!(wood.len(), 3);
		assert_eq!(wood[0].id, 2);
		assert_eq!(wood[0].parent, None);
		assert_eq!(wood[1].id, 3);
		assert_eq!(wood[1].parent, None);
		assert_eq!(wood[2].id, 5);
		assert_eq!(wood[2].parent, Some(2));
		assert_eq!(wood[2].start, Vec3::Y);
		assert_eq!(wood[2].end, Vec3::Y * 2.0);
		assert_eq!(wood[2].start_radius, 0.3);
		assert_eq!(wood[2].end_radius, 0.2);
	}

	fn check_source<H: Hysteresis>(
		chain: &BallStickChain<H>,
		wood: &[WoodBranch],
	) -> anyhow::Result<()> {
		let nonempty = chain.segments().filter(|edge| edge.ray().length_squared() >= 1e-12).count();
		assert_eq!(wood.len(), nonempty);
		assert!(!wood.is_empty());
		let mut seen = std::collections::BTreeMap::new();
		for branch in wood {
			let child_index = branch.id as usize;
			let source_parent = chain
				.parent_index(child_index)
				.ok_or_else(|| anyhow::anyhow!("branch ID must identify a real graph edge"))?;
			assert_eq!(branch.start, chain.nodes[source_parent].position);
			assert_eq!(branch.end, chain.nodes[child_index].position);
			assert_eq!(branch.start_radius, chain.nodes[source_parent].radius);
			assert_eq!(branch.end_radius, chain.nodes[child_index].radius);
			if let Some(parent) = branch.parent {
				let prior: &WoodBranch = seen
					.get(&parent)
					.ok_or_else(|| anyhow::anyhow!("structural parent must precede child"))?;
				assert_eq!(prior.end, branch.start);
			}
			seen.insert(branch.id, *branch);
		}
		Ok(())
	}

	#[test]
	fn all_pilot_species_export_their_real_generated_chain() -> anyhow::Result<()> {
		macro_rules! check {
			($tree:ty) => {{
				let tree = <$tree>::unit_from_num(7);
				let wood =
					tree.authored_wood().ok_or_else(|| anyhow::anyhow!("missing species wood"))?;
				check_source(&tree.chain, &wood)?;
				assert_eq!(wood, AuthoredWood::from_chain(&tree.chain));
			}};
		}
		check!(crate::WaialeaPalm);
		check!(crate::DatePalm);
		check!(crate::HonuBanyan);
		check!(crate::SopesBanyan);
		check!(crate::JungleStorybookTree);
		check!(crate::BraidOakTree);
		check!(crate::StorybookTree);
		check!(crate::RorysHeadTrained);
		check!(crate::FriendsConifer);
		check!(crate::NorthernConifer);
		check!(crate::LiamsConifer);
		check!(crate::TemperateConifer);
		check!(crate::VaseTree);
		check!(crate::PenmarchTorch);
		check!(crate::KamakuraTorch);
		check!(crate::HighBushShoots);

		Ok(())
	}
}
