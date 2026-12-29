//! Shared immutable wood in metres in the tree frame. Scale is already baked,
//! leaving a single rigid placement for both consumers.
use std::collections::HashMap;
use std::sync::Arc;

use bevy_math::{Quat, Vec3};
use sbs_geometry::{sample_max_horizontal_radius_by_azimuth_height, AzimuthHeightBands};
use sbs_trees::grove_wood::{WoodProfile, WoodRole};
use vegetation_components::{Placement, WoodBranch};

use super::{roots, AuthoredSpecies};

pub const MIN_STICK_COLLIDER_LENGTH_M: f32 = 0.1;
pub const MIN_STICK_COLLIDER_RADIUS_M: f32 = 4.0 * 0.0254;

// Link is either the index of a parent tip, or an explicit start for a root
// or a discontinuity. The two collision bits refer to the whole chord (FIRST
// alone for straight wood) or the individual halves of a crook.
const FIRST: u32 = 1 << 31;
const SECOND: u32 = 1 << 30;
const EXPLICIT: u32 = 1 << 29;
const ROOT: u32 = 1 << 28;
const MISSING: u32 = 1 << 27;
const SUPPORT: u32 = 1 << 26;
const INDEX: u32 = SUPPORT - 1;
const KEEP: u32 = 1; // transient during pruning only

#[derive(Debug)]
struct Tip {
	point: Vec3,
	radius: f32,
	id: u32,
	link: u32,
}

#[derive(Debug)]
struct Start {
	point: Vec3,
	radius: f32,
	parent: u32,
}

#[derive(Debug)]
struct Graph {
	tips: Box<[Tip]>,
	starts: Box<[Start]>,
	// Only oak carries a side table. Root aprons always use straight edges.
	bends: Box<[Vec3]>,
}

#[derive(Clone, Debug)]
pub struct WoodSkeleton {
	graph: Arc<Graph>,
	root: Vec3,
	rotation: Quat,
	collision_bounds: Option<(Vec3, Vec3)>,
}

impl WoodSkeleton {
	pub(super) fn grow(
		species: AuthoredSpecies,
		variant: u32,
		edges: Vec<WoodBranch>,
		profile: WoodProfile,
		placement: Placement,
	) -> Self {
		Self::assemble(species, variant, edges, profile, placement, false)
	}

	/// Bounded recipes have already chosen their crown anchors. Retain
	/// every edge and skip silhouette sampling in that case.
	pub(super) fn assemble(
		species: AuthoredSpecies,
		variant: u32,
		mut edges: Vec<WoodBranch>,
		mut profile: WoodProfile,
		placement: Placement,
		bounded: bool,
	) -> Self {
		let radial_scale = placement.scale.abs().max_element();
		for edge in &mut edges {
			edge.start *= placement.scale;
			edge.end *= placement.scale;
			edge.start_radius *= radial_scale;
			edge.end_radius *= radial_scale;
		}
		for bend in &mut profile.bends {
			*bend *= placement.scale;
		}
		let apron = roots::apron(species, variant, &edges, Placement::IDENTITY);
		let mut flags = Self::select(species, &edges, &profile, bounded);
		// Standalone root sticks bypass the girth gate. Prop parents may
		// be inner canopy joints, so mark them before closing the ancestry.
		for edge in &apron {
			if let Some(mark) = edge.parent.and_then(|id| flags.get_mut(id as usize)) {
				*mark |= KEEP;
			}
		}
		for edge in edges.iter().rev() {
			if flags[edge.id as usize] != 0 {
				if let Some(parent) = edge.parent {
					flags[parent as usize] |= KEEP;
				}
			}
		}
		edges.retain(|edge| flags[edge.id as usize] != 0);
		if let Some(collar) = apron.first() {
			profile.bends.truncate(collar.id as usize);
			flags.resize(flags.len().max(collar.id as usize + apron.len()), 0);
			for edge in &apron {
				let id = edge.id as usize;
				if edge.start.distance(edge.end) >= MIN_STICK_COLLIDER_LENGTH_M {
					flags[id] |= FIRST;
				}
				// A prop attaches to a canopy limb or to a previous prop. Other
				// apron edges attach to the collar and then to their own knee.
				if edge.parent.is_some_and(|p| p < collar.id || flags[p as usize] & SUPPORT != 0) {
					flags[id] |= SUPPORT;
				}
			}
			edges.extend(apron);
		}
		// Growth IDs are bounded node slots. Reuse the transient selection
		// array as the source-to-packed map without hashing every branch.
		for (index, edge) in edges.iter().enumerate() {
			let slot = &mut flags[edge.id as usize];
			*slot = (*slot & !INDEX) | index as u32;
		}
		Self::pack(&edges, placement, |edge| {
			let id = edge.id as usize;
			(
				edge.parent.map(|p| flags[p as usize] & INDEX),
				flags[id] & (FIRST | SECOND | SUPPORT),
				profile.bends.get(id).copied().unwrap_or_default(),
			)
		})
	}

	/// Keep the outer spokes at several heights and the complete path to the
	/// apex. The largest forests retain more crown anchors. Banyan props,
	/// spreading arms and palm stems keep their full authored rhythm.
	fn select(
		species: AuthoredSpecies,
		edges: &[WoodBranch],
		profile: &WoodProfile,
		bounded: bool,
	) -> Vec<u32> {
		let mut flags = vec![0; profile.roles.len()];
		let Some(apex) = edges.iter().max_by(|a, b| a.end.y.total_cmp(&b.end.y)) else {
			return flags;
		};
		let height = apex.end.y;
		flags[apex.id as usize] = KEEP;
		if bounded
			|| edges.len() <= 32
			|| matches!(species, AuthoredSpecies::HonuBanyan | AuthoredSpecies::SopesBanyan)
		{
			flags.fill(KEEP);
		} else {
			let bands = match species {
				AuthoredSpecies::HighBushShoots => AzimuthHeightBands::new(8, 3),
				_ if height > 40.0 => AzimuthHeightBands::new(32, 12),
				AuthoredSpecies::FriendsConifer
				| AuthoredSpecies::NorthernConifer
				| AuthoredSpecies::LiamsConifer
				| AuthoredSpecies::TemperateConifer => AzimuthHeightBands::new(16, 8),
				_ => AzimuthHeightBands::new(16, 5),
			};
			for sample in sample_max_horizontal_radius_by_azimuth_height(edges, |e| e.end, bands) {
				flags[sample.item.id as usize] = KEEP;
			}
		}
		let mut fallback = None;
		let mut widest = (0.0, 0);
		let mut collides = false;
		for edge in edges {
			let id = edge.id as usize;
			let role = profile.roles[id];
			if role == WoodRole::Support {
				flags[id] |= SUPPORT;
			}
			if matches!(role, WoodRole::Trunk | WoodRole::Support)
				|| edge.end_radius >= 0.012 * height
			{
				flags[id] |= KEEP;
			}
			if role == WoodRole::Visual {
				continue;
			}
			let bend = profile.bends.get(id).copied().unwrap_or_default();
			for (part, segment) in Self::segments(*edge, bend).into_iter().enumerate() {
				let Some(segment) = segment else { continue };
				let bit = if part == 0 { FIRST } else { SECOND };
				let long = segment.start.distance(segment.end) >= MIN_STICK_COLLIDER_LENGTH_M;
				// High collection order breaks ties for the widest member.
				let rank = match role {
					WoodRole::SampledBranch(order) => order + 1,
					_ => 0,
				};
				if (segment.start_radius, rank) >= widest {
					widest = (segment.start_radius, rank);
					fallback = long.then_some((id, bit));
				}
				if long
					&& (matches!(role, WoodRole::Trunk | WoodRole::Support)
						|| segment.start_radius + 1e-5 >= MIN_STICK_COLLIDER_RADIUS_M)
				{
					flags[id] |= bit;
					collides = true;
				}
			}
		}
		// A merged High collection with no eligible members tests its single
		// widest member. This matters particularly for thin understory shoots.
		if !collides {
			if let Some((id, bit)) = fallback {
				flags[id] |= bit;
			}
		}
		flags
	}

	fn pack(
		edges: &[WoodBranch],
		placement: Placement,
		properties: impl Fn(&WoodBranch) -> (Option<u32>, u32, Vec3),
	) -> Self {
		assert!(edges.len() <= INDEX as usize);
		let mut tips = Vec::with_capacity(edges.len());
		let mut starts = Vec::new();
		let mut bends = Vec::new();
		for (i, edge) in edges.iter().enumerate() {
			let (parent, mask, bend) = properties(edge);
			if bend != Vec3::ZERO {
				bends.resize(i, Vec3::ZERO);
				bends.push(bend);
			}
			let link = if let Some(index) = parent.filter(|&p| {
				let previous = &edges[p as usize];
				previous.end == edge.start && previous.end_radius == edge.start_radius
			}) {
				index
			} else {
				// Preserve unresolved IDs on imported graphs so validators can
				// report invalid ancestry instead of inventing a disconnected root.
				let (tag, parent) = match (edge.parent, parent) {
					(None, _) => (ROOT, 0),
					(Some(id), None) => (MISSING, id),
					(_, Some(index)) => (0, index),
				};
				let link = EXPLICIT | tag | starts.len() as u32;
				starts.push(Start { point: edge.start, radius: edge.start_radius, parent });
				link
			};
			tips.push(Tip {
				point: edge.end,
				radius: edge.end_radius,
				id: edge.id,
				link: link | mask,
			});
		}
		let mut result = Self {
			graph: Arc::new(Graph {
				tips: tips.into_boxed_slice(),
				starts: starts.into_boxed_slice(),
				bends: bends.into_boxed_slice(),
			}),
			root: placement.translation,
			rotation: placement.rotation(),
			collision_bounds: None,
		};
		let bounds = result
			.collision_edges()
			.map(|edge| {
				let pad = Vec3::splat(edge.start_radius.max(MIN_STICK_COLLIDER_RADIUS_M));
				(edge.start.min(edge.end) - pad, edge.start.max(edge.end) + pad)
			})
			.reduce(|(lo, hi), (a, b)| (lo.min(a), hi.max(b)));
		result.collision_bounds = bounds;
		result
	}

	pub fn len(&self) -> usize {
		self.graph.tips.len()
	}

	pub fn is_empty(&self) -> bool {
		self.graph.tips.is_empty()
	}

	pub fn element_bytes(&self) -> usize {
		std::mem::size_of_val(&*self.graph.tips)
			+ std::mem::size_of_val(&*self.graph.starts)
			+ std::mem::size_of_val(&*self.graph.bends)
	}

	/// An aerial descender or a structural prop rooted under a mature limb.
	pub fn is_support(&self, index: usize) -> bool {
		self.graph.tips.get(index).is_some_and(|tip| tip.link & SUPPORT != 0)
	}

	pub fn parent_index(&self, index: usize) -> Option<usize> {
		let link = self.graph.tips.get(index)?.link;
		let slot = (link & INDEX) as usize;
		if link & (ROOT | MISSING) != 0 {
			None
		} else if link & EXPLICIT != 0 {
			Some(self.graph.starts[slot].parent as usize)
		} else {
			Some(slot)
		}
	}

	pub fn get(&self, index: usize) -> Option<WoodBranch> {
		self.graph.tips.get(index).map(|tip| self.edge(tip))
	}

	fn edge(&self, tip: &Tip) -> WoodBranch {
		let slot = (tip.link & INDEX) as usize;
		let (point, radius, parent) = if tip.link & EXPLICIT == 0 {
			let start = &self.graph.tips[slot];
			(start.point, start.radius, Some(start.id))
		} else {
			let start = &self.graph.starts[slot];
			let parent = if tip.link & MISSING != 0 {
				Some(start.parent)
			} else {
				(tip.link & ROOT == 0).then(|| self.graph.tips[start.parent as usize].id)
			};
			(start.point, start.radius, parent)
		};
		WoodBranch {
			id: tip.id,
			parent,
			start: self.root + self.rotation * point,
			end: self.root + self.rotation * tip.point,
			start_radius: radius,
			end_radius: tip.radius,
		}
	}

	pub fn iter(&self) -> impl ExactSizeIterator<Item = WoodBranch> + DoubleEndedIterator + '_ {
		self.graph.tips.iter().map(|tip| self.edge(tip))
	}

	/// World-space transverse displacement of the curve at t=0.5.
	pub fn bend(&self, index: usize) -> Vec3 {
		self.graph.bends.get(index).map_or(Vec3::ZERO, |&b| self.rotation * b)
	}

	/// With displacement 4t(1-t)b the worst deviation from either linear
	/// half occurs at t=1/4 or 3/4. This bounds centerline error, not cap fit.
	pub fn max_collision_curve_error(&self) -> f32 {
		self.graph
			.bends
			.iter()
			.zip(&self.graph.tips)
			.filter(|(_, tip)| tip.link & (FIRST | SECOND) != 0)
			.map(|(bend, _)| bend.length() * 0.25)
			.fold(0.0, f32::max)
	}

	fn segments(edge: WoodBranch, bend: Vec3) -> [Option<WoodBranch>; 2] {
		if bend == Vec3::ZERO {
			return [Some(edge), None];
		}
		let middle = (edge.start + edge.end) * 0.5 + bend;
		let radius = (edge.start_radius + edge.end_radius) * 0.5;
		[
			Some(WoodBranch { end: middle, end_radius: radius, ..edge }),
			Some(WoodBranch { start: middle, start_radius: radius, ..edge }),
		]
	}

	pub(super) fn collision_edges(&self) -> impl Iterator<Item = WoodBranch> + '_ {
		self.graph
			.tips
			.iter()
			.enumerate()
			.filter(|(_, tip)| tip.link & (FIRST | SECOND) != 0)
			.flat_map(|(i, tip)| {
				let mut parts = Self::segments(self.edge(tip), self.bend(i));
				if tip.link & FIRST == 0 {
					parts[0] = None;
				}
				if tip.link & SECOND == 0 {
					parts[1] = None;
				}
				parts.into_iter().flatten()
			})
	}

	pub(super) fn collision_bounds(&self) -> Option<(Vec3, Vec3)> {
		self.collision_bounds
	}
}

/// Import a visual-only world graph, preserving arbitrary input order and IDs.
impl From<Vec<WoodBranch>> for WoodSkeleton {
	fn from(edges: Vec<WoodBranch>) -> Self {
		let indices: HashMap<_, _> =
			edges.iter().enumerate().map(|(i, e)| (e.id, i as u32)).collect();
		Self::pack(&edges, Placement::IDENTITY, |edge| {
			(edge.parent.and_then(|id| indices.get(&id).copied()), 0, Vec3::ZERO)
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use sbs_trees::{grove_wood::GroveWood, BraidOakTree, StorybookTree};
	use vegetation_components::VegetationComponents;

	fn twig(id: u32, radius: f32) -> WoodBranch {
		WoodBranch {
			id,
			parent: None,
			start: Vec3::ZERO,
			end: Vec3::Y,
			start_radius: radius,
			end_radius: radius * 0.5,
		}
	}

	#[test]
	fn sparse_ids_and_discontinuous_starts_round_trip_even_out_of_order() {
		let root = twig(u32::MAX, 0.5);
		let child = WoodBranch {
			start: root.end,
			end: Vec3::Y * 2.0,
			parent: Some(root.id),
			..twig(27, root.end_radius)
		};
		let fork = WoodBranch {
			start: root.end,
			end: Vec3::Y + Vec3::X,
			parent: Some(root.id),
			..twig(4, 0.1)
		};
		let source = vec![child, root, fork, twig(0, 0.2)];
		let wood = WoodSkeleton::from(source.clone());
		assert_eq!(wood.iter().collect::<Vec<_>>(), source);
		assert_eq!(wood.parent_index(0), Some(1));
		assert_eq!(wood.parent_index(2), Some(1));
		assert_eq!(wood.parent_index(3), None);
		assert_eq!(wood.get(4), None);
		assert_eq!(wood.element_bytes(), 4 * 24 + 3 * 20);
		assert!(Arc::ptr_eq(&wood.graph, &wood.clone().graph));
	}

	#[test]
	fn thin_supports_and_understory_have_distinct_collision_rules() {
		let build = |roles| {
			WoodSkeleton::grow(
				AuthoredSpecies::HighBushShoots,
				7,
				vec![twig(0, 0.04), twig(1, 0.06), twig(2, 0.3)],
				WoodProfile { roles, bends: vec![] },
				Placement::IDENTITY,
			)
		};
		let props = build(vec![WoodRole::Support, WoodRole::Branch, WoodRole::Visual]);
		assert!(props.is_support(0));
		assert_eq!(props.collision_edges().map(|e| e.id).collect::<Vec<_>>(), [0]);
		let shoots = build(vec![WoodRole::Understory, WoodRole::Understory, WoodRole::Visual]);
		assert_eq!(shoots.collision_edges().map(|e| e.id).collect::<Vec<_>>(), [1]);
	}

	#[test]
	fn storybook_keeps_the_highest_path_and_world_geometry_while_pruning() -> anyhow::Result<()> {
		let tree = StorybookTree::unit_from_num(7);
		let source = tree.authored_wood().ok_or_else(|| anyhow::anyhow!("missing tree"))?;
		let placement = Placement::new(Vec3::new(-5000.0, 4.0, 3100.0), 1.8)
			.with_pitch(0.31)
			.with_scale(Vec3::splat(16.0));
		let wood = WoodSkeleton::grow(
			AuthoredSpecies::Storybook,
			7,
			source.clone(),
			tree.wood_profile(),
			placement,
		);
		assert!(wood.len() < source.len());
		let top = source
			.iter()
			.max_by(|a, b| a.end.y.total_cmp(&b.end.y))
			.ok_or_else(|| anyhow::anyhow!("missing apex"))?;
		assert!(wood.iter().any(|branch| branch.id == top.id));
		let by_id: HashMap<_, _> =
			source.iter().map(|e| (e.id, e.transformed(placement))).collect();
		for (i, edge) in wood.iter().enumerate() {
			if let Some(parent) = edge.parent {
				let index = wood.parent_index(i).ok_or_else(|| anyhow::anyhow!("orphan"))?;
				assert!(index < i);
				assert_eq!(wood.get(index).map(|p| p.id), Some(parent));
			}
			if let Some(original) = by_id.get(&edge.id) {
				assert_eq!(edge.parent, original.parent);
				assert!(edge.start.distance(original.start) < 0.002);
				assert!(edge.end.distance(original.end) < 0.002);
				assert_eq!(edge.start_radius, original.start_radius);
				assert_eq!(edge.end_radius, original.end_radius);
			}
		}
		Ok(())
	}

	#[test]
	fn massive_banyan_keeps_its_full_spread_and_both_props() {
		let stem = WoodBranch { end: Vec3::Y * 220.0, end_radius: 1.0, ..twig(0, 3.0) };
		let arm = |id, side| WoodBranch {
			start: stem.end,
			end: Vec3::new(side, 125.0, 0.0),
			parent: Some(0),
			..twig(id, 1.0)
		};
		let tree = WoodSkeleton::grow(
			AuthoredSpecies::SopesBanyan,
			0,
			vec![stem, arm(1, 50.0), arm(2, -50.0)],
			WoodProfile {
				roles: vec![WoodRole::Trunk, WoodRole::Branch, WoodRole::Branch],
				bends: vec![],
			},
			Placement::IDENTITY,
		);
		assert_eq!(tree.get(0), Some(stem));
		let supports: Vec<_> = tree
			.iter()
			.enumerate()
			.filter_map(|(i, edge)| tree.is_support(i).then_some(edge))
			.collect();
		assert_eq!(supports.len(), 6);
		for prop in supports.chunks_exact(3) {
			assert_eq!(prop[0].start.y, 125.0);
			assert!(prop[2].end.y < 0.0);
			assert!(prop.iter().all(|e| tree.collision_edges().any(|span| span == *e)));
		}
	}

	#[test]
	fn oak_capsules_share_the_unshifted_crook_and_fit_cached_bounds() -> anyhow::Result<()> {
		let tree = BraidOakTree::unit_from_num(7);
		let source = tree.authored_wood().ok_or_else(|| anyhow::anyhow!("missing oak"))?;
		let placement =
			Placement::new(Vec3::new(45.0, 6.0, 22.0), 1.3).with_scale(Vec3::splat(20.0));
		let wood = WoodSkeleton::grow(
			AuthoredSpecies::BraidOak,
			7,
			source,
			tree.wood_profile(),
			placement,
		);
		let (min, max) =
			wood.collision_bounds().ok_or_else(|| anyhow::anyhow!("missing bounds"))?;
		let mut checked = 0;
		let parts: Vec<_> = wood.collision_edges().collect();
		for span in &parts {
			let pad = Vec3::splat(span.start_radius.max(MIN_STICK_COLLIDER_RADIUS_M));
			assert!((span.start.min(span.end) - pad).cmpge(min).all());
			assert!((span.start.max(span.end) + pad).cmple(max).all());
		}
		for pair in parts.windows(2).filter(|p| p[0].id == p[1].id) {
			let (i, edge) = wood
				.iter()
				.enumerate()
				.find(|(_, e)| e.id == pair[0].id)
				.ok_or_else(|| anyhow::anyhow!("missing crook"))?;
			let bend = wood.bend(i);
			assert!(bend.length() > 0.0);
			assert!(bend.dot((edge.end - edge.start).normalize()).abs() < 0.001);
			assert_eq!(pair[0].start, edge.start);
			assert_eq!(pair[1].end, edge.end);
			assert_eq!(pair[0].end, pair[1].start);
			assert_eq!(pair[0].end_radius, pair[1].start_radius);
			assert_eq!(pair[0].end, (edge.start + edge.end) * 0.5 + bend);
			let quarter = edge.start.lerp(edge.end, 0.25) + 0.75 * bend;
			let chord = pair[0].start.lerp(pair[0].end, 0.5);
			assert!(quarter.distance(chord) <= wood.max_collision_curve_error() + 1e-4);
			checked += 1;
		}
		assert!(checked > 0);
		Ok(())
	}
}
