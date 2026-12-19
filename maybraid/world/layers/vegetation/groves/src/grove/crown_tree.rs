//! Direct, bounded structural recipes for the dense GPU grove species.
//! Build a load-bearing frame and crown anchors together in unit tree space.
//! Each crown placement is an ellipsoid frame for the shader's leaf sprays.

use std::f32::consts::TAU;

use bevy_math::Vec3;
use material_ref::MaterialRef;
use sbs_trees::grove_wood::{WoodProfile, WoodRole};
use vegetation_components::{CheapBallCollection, FoliageNode, Placement, WoodBranch};

use super::{AuthoredSpecies as Species, WoodSkeleton};

#[derive(Clone, Copy)]
struct Joint {
	point: Vec3,
	radius: f32,
	incoming: Option<u32>,
}

impl Joint {
	fn root(radius: f32) -> Self {
		Self { point: Vec3::ZERO, radius, incoming: None }
	}

	fn fork(self, width: f32) -> Self {
		Self { radius: self.radius * width, ..self }
	}
}

pub(super) struct CrownTree {
	edges: Vec<WoodBranch>,
	profile: WoodProfile,
	crowns: Vec<Placement>,
	seed: u32,
}

impl CrownTree {
	pub(super) fn build(
		species: Species,
		varietal: &str,
		variant: u32,
		placement: Placement,
	) -> Option<Self> {
		let (edges, crowns) = match species {
			Species::BraidOak => (80, 18),
			Species::HighBushShoots => (8, 4),
			Species::RorysHeadTrained => (30, 6),
			Species::Storybook
			| Species::VaseTree
			| Species::PenmarchTorch
			| Species::KamakuraTorch => (48, 14),
			Species::FriendsConifer | Species::LiamsConifer | Species::NorthernConifer => (40, 8),
			// The monumental jungle trees, palm fans and analytic temperate
			// conifer still use the specialized growth constructions.
			_ => return None,
		};
		let seed = varietal.bytes().fold(variant ^ (species as u32), |key, byte| {
			(key ^ u32::from(byte)).wrapping_mul(0x01000193)
		});
		let mut tree = Self {
			edges: Vec::with_capacity(edges),
			profile: WoodProfile { roles: Vec::with_capacity(edges), bends: Vec::new() },
			crowns: Vec::with_capacity(crowns),
			seed,
		};
		match species {
			Species::HighBushShoots => tree.shrub(varietal, placement.scale.y),
			Species::FriendsConifer | Species::LiamsConifer | Species::NorthernConifer => {
				tree.spire(species, varietal)
			}
			Species::RorysHeadTrained => tree.trained(varietal),
			_ => tree.forked(species, varietal),
		}
		Some(tree)
	}

	pub(super) fn finish(
		self,
		species: Species,
		variant: u32,
		placement: Placement,
		material: &MaterialRef,
	) -> (WoodSkeleton, FoliageNode) {
		let wood =
			WoodSkeleton::assemble(species, variant, self.edges, self.profile, placement, true);
		let crowns = CheapBallCollection::new(self.crowns).bake_bounds_from_placements();
		(
			wood,
			FoliageNode::cheap_ball_collection(crowns, placement).with_material(material.clone()),
		)
	}

	fn noise(&self, key: u32) -> f32 {
		let mut x = self.seed ^ key.wrapping_mul(0x9e37_79b9);
		x = (x ^ (x >> 16)).wrapping_mul(0x7feb_352d);
		x = (x ^ (x >> 15)).wrapping_mul(0x846c_a68b);
		((x ^ (x >> 16)) >> 8) as f32 / 16_777_216.0
	}

	fn extend(&mut self, from: Joint, end: Vec3, radius: f32, role: WoodRole) -> Joint {
		let id = self.edges.len() as u32;
		self.edges.push(WoodBranch {
			id,
			parent: from.incoming,
			start: from.point,
			end,
			start_radius: from.radius,
			end_radius: radius,
		});
		self.profile.roles.push(role);
		Joint { point: end, radius, incoming: Some(id) }
	}

	fn crown(&mut self, joint: Joint, size: Vec3, angle: f32) {
		self.crowns.push(Placement::new(joint.point, -angle).with_scale(size));
	}

	/// The asymmetric leader changes direction twice. Lower limbs reach
	/// farther and turn up at the elbows. The upper forks carry smaller,
	/// higher crown islands, leaving the space beneath each shoulder open.
	fn forked(&mut self, species: Species, varietal: &str) {
		let oak = species == Species::BraidOak;
		let (width, girth, arms, crown) = match species {
			Species::BraidOak => (0.46, 0.052, 5 + self.seed % 3, 0.20),
			Species::VaseTree => (0.39, 0.028, 6, 0.17),
			Species::PenmarchTorch => (0.17, 0.023, 5, 0.14),
			Species::KamakuraTorch => (0.21, 0.025, 5, 0.15),
			_ if varietal.contains("Tall") => (0.24, 0.028, 5, 0.16),
			_ => (0.34, 0.033, 6, 0.22),
		};
		let phase = self.noise(0) * TAU;
		let lean = radial(phase);
		let cross = lean.cross(Vec3::Y);
		let crooked = if oak { 1.0 } else { 0.45 };
		let mut trunk = Joint::root(girth);
		let mut joints = [trunk; 6];
		for (i, (x, y, z, taper)) in [
			(0.02, 0.14, -0.01, 0.88),
			(0.065, 0.29, 0.025, 0.75),
			(0.038, 0.42, 0.055, 0.64),
			(-0.018, 0.57, 0.035, 0.48),
			(0.035, 0.74, -0.025, 0.31),
			(0.075, 0.91, 0.012, 0.09),
		]
		.into_iter()
		.enumerate()
		{
			let end = (lean * x + cross * z) * crooked + Vec3::Y * y;
			trunk = self.extend(trunk, end, girth * taper, WoodRole::Trunk);
			joints[i] = trunk;
		}
		self.crown(trunk, Vec3::new(crown, 0.19, crown), phase);
		for i in 0..arms {
			let t = i as f32 / arms as f32;
			let angle = phase + i as f32 * 2.4 + 0.55 * (self.noise(10 + i) - 0.5);
			let out = radial(angle);
			let side = out.cross(Vec3::Y);
			let shoulder = joints[1 + (t * 3.8) as usize];
			let spread = if species == Species::VaseTree { 1.0 } else { 1.08 - 0.46 * t };
			let reach = out * width * spread * (0.78 + self.noise(20 + i) * 0.38);
			let twist = side * width * (self.noise(30 + i) - 0.5) * 0.48;
			let rise = match species {
				Species::VaseTree => 0.84 + 0.08 * self.noise(40 + i),
				Species::PenmarchTorch | Species::KamakuraTorch => 0.54 + 0.4 * t,
				_ => 0.53 + 0.34 * t + 0.09 * self.noise(40 + i),
			};
			let tip = shoulder.point + reach + Vec3::Y * (rise - shoulder.point.y);
			let elbow = shoulder.point
				+ reach * 0.31
				+ twist + Vec3::Y * (0.06 + self.noise(50 + i) * 0.09);
			let base = shoulder.fork(0.65);
			let mut branch = self.extend(base, elbow, base.radius * 0.81, WoodRole::Branch);
			if oak {
				let knuckle = elbow + reach * 0.21
					- twist * 0.5 - Vec3::Y * (0.025 + self.noise(60 + i) * 0.045);
				branch = self.extend(branch, knuckle, base.radius * 0.70, WoodRole::Branch);
			}
			let crotch = self.extend(
				branch,
				branch.point.lerp(tip, 0.48) - twist * 0.33,
				base.radius * 0.53,
				WoodRole::Branch,
			);
			for sign in [-1.0, 1.0] {
				let end =
					tip + side * sign * width * 0.19 + (Vec3::Y * 0.045 - reach * 0.09) * sign;
				let mut twig = crotch.fork(if sign > 0.0 { 0.59 } else { 0.76 });
				if oak {
					let kink = crotch.point.lerp(end, 0.54) + (side - Vec3::Y) * 0.024 * sign;
					twig = self.extend(twig, kink, twig.radius * 0.68, WoodRole::Branch);
				}
				let terminal = self.extend(twig, end, twig.radius * 0.28, WoodRole::Visual);
				let radius =
					crown * (0.75 + self.noise(70 + terminal.incoming.unwrap_or_default()) * 0.44);
				self.crown(terminal, Vec3::new(radius * 1.13, radius * 0.89, radius), angle);
			}
		}
		if oak {
			// One true transverse control per hop drives both Hermite
			// tangents and the shared two-span collision approximation.
			self.profile.bends = self
				.edges
				.iter()
				.map(|e| {
					let axis = e.end - e.start;
					let normal = axis.cross(radial(phase + e.id as f32 * 2.4)).normalize_or_zero();
					normal * (e.start_radius * 0.48).min(axis.length() * 0.13)
				})
				.collect();
		}
	}

	fn trained(&mut self, varietal: &str) {
		let vine = varietal == "TrainedVineRory";
		let phase = if vine { 0.0 } else { self.noise(0) * TAU };
		let root = Joint::root(0.043);
		let knee =
			self.extend(root, Vec3::Y * 0.26 + radial(phase) * 0.028, 0.034, WoodRole::Trunk);
		let head = self.extend(knee, Vec3::Y * 0.51, 0.028, WoodRole::Trunk);
		for i in 0..4 {
			let angle = phase + i as f32 * TAU * 0.25;
			let reach = if vine && i % 2 == 1 { 0.09 } else { 0.34 };
			let arm = head.fork(0.58);
			let elbow = self.extend(
				arm,
				head.point + radial(angle) * reach * 0.65 + Vec3::Y * 0.06,
				0.011,
				WoodRole::Branch,
			);
			let tip = self.extend(
				elbow,
				radial(angle) * reach + Vec3::Y * (0.70 + 0.14 * self.noise(i + 1)),
				0.003,
				WoodRole::Visual,
			);
			self.crown(tip, Vec3::new(0.31, 0.34, 0.25), angle);
		}
	}

	fn shrub(&mut self, varietal: &str, height: f32) {
		let willow = varietal == "RareRiparianHighBush";
		let groups = if willow { 4 } else { 2 + self.seed % 3 };
		let phase = self.noise(0) * TAU;
		for i in 0..groups {
			let angle = phase + i as f32 * TAU / groups as f32;
			let spread = radial(angle) * (0.18 + self.noise(10 + i) * 0.19);
			let crown =
				spread + Vec3::Y * (if i == 0 { 0.77 } else { 0.46 + 0.22 * self.noise(20 + i) });
			let root = Joint::root(if willow { 0.034 } else { 0.018 });
			let role = if height < 1.2 { WoodRole::Visual } else { WoodRole::Understory };
			let elbow = self.extend(root, spread * 0.45 + Vec3::Y * 0.31, root.radius * 0.67, role);
			let tip = self.extend(elbow, crown, 0.004, WoodRole::Visual);
			self.crown(tip, Vec3::new(0.47, 0.48, 0.37), angle);
		}
	}

	fn spire(&mut self, species: Species, varietal: &str) {
		let width = match species {
			Species::FriendsConifer => 0.39,
			Species::LiamsConifer => 0.29,
			_ => 0.24,
		};
		let phase = self.noise(0) * TAU;
		let lean = radial(phase) * if varietal.contains("Windswept") { 0.16 } else { 0.035 };
		let mut trunk = Joint::root(0.022);
		for tier in 0..7 {
			let t = tier as f32 / 6.0;
			let end = Vec3::Y * (0.20 + 0.77 * t) + lean * t * t;
			trunk = self.extend(trunk, end, 0.020 - 0.018 * t, WoodRole::Trunk);
			let radius = width * (1.0 - 0.81 * t) * (0.94 + self.noise(10 + tier) * 0.12);
			let angle = phase + tier as f32 * 2.4;
			self.crown(trunk, Vec3::new(radius, 0.22 - 0.12 * t, radius * 0.92), angle);
			if tier < 6 {
				for spoke in 0..3 {
					let dir = radial(angle + TAU * spoke as f32 / 3.0);
					let tip = end + (dir * 0.54 - Vec3::Y * 0.09) * radius;
					self.extend(trunk.fork(0.30), tip, trunk.radius * 0.08, WoodRole::Branch);
				}
			}
		}
	}
}

fn radial(angle: f32) -> Vec3 {
	let (sin, cos) = angle.sin_cos();
	Vec3::new(cos, 0.0, sin)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::AuthoredGrovePlant;
	use sbs_trees::{BraidOakTree, HighBushShoots};
	use std::sync::Arc;
	use vegetation_components::FoliageGeometry;

	#[test]
	fn bounded_wood_and_crown_anchors_are_deterministic_and_connected() -> anyhow::Result<()> {
		for (species, max_edges, max_groups) in [
			(Species::BraidOak, 80, 15),
			(Species::Storybook, 48, 13),
			(Species::RorysHeadTrained, 24, 4),
			(Species::VaseTree, 48, 13),
			(Species::PenmarchTorch, 30, 11),
			(Species::KamakuraTorch, 30, 11),
			(Species::FriendsConifer, 36, 7),
			(Species::NorthernConifer, 36, 7),
			(Species::LiamsConifer, 36, 7),
			(Species::HighBushShoots, 8, 4),
		] {
			for seed in 0..12 {
				let placement = Placement::new(Vec3::new(-5000.0, 80.0, 245.0), 0.37)
					.with_scale(Vec3::splat(18.0));
				let build = || {
					CrownTree::build(species, "test", seed, placement)
						.ok_or_else(|| anyhow::anyhow!("missing bounded recipe"))
				};
				let tree = build()?;
				assert_eq!(tree.edges, build()?.edges);
				assert_eq!(tree.crowns, build()?.crowns);
				let (wood, foliage) = tree.finish(species, seed, placement, &Default::default());
				assert!(wood.len() <= max_edges);
				if species == Species::BraidOak {
					assert!(wood.len() >= 35);
					assert!(wood.max_collision_curve_error() > 0.0);
					assert!(wood.iter().any(|e| e.end.y < placement.translation.y));
				}
				for (i, edge) in wood.iter().enumerate() {
					assert!(edge.start.distance_squared(edge.end) > 0.0);
					if let Some(id) = edge.parent {
						let p = wood.parent_index(i).ok_or_else(|| anyhow::anyhow!("orphan"))?;
						assert!(p < i);
						assert_eq!(wood.get(p).map(|e| (e.id, e.end)), Some((id, edge.start)));
					}
				}
				let FoliageGeometry::CheapBallCollection(group) = foliage.geometry else {
					anyhow::bail!("missing crown frames");
				};
				assert!((1..=max_groups).contains(&group.placements.len()));
				for crown in group.placements {
					let anchor = placement.compose_child(crown).translation;
					assert!(wood.iter().any(|edge| edge.end.distance(anchor) < 0.001));
				}
			}
		}
		Ok(())
	}

	#[test]
	fn gpu_oaks_and_shrubs_never_force_the_legacy_kit_chain() {
		let material = MaterialRef::default();
		macro_rules! verify {
			($tree:expr, $species:expr) => {{
				let tree = Arc::new($tree);
				let capture = |gpu| {
					AuthoredGrovePlant::from_vegetation(
						$species,
						"test",
						7,
						Arc::clone(&tree),
						Placement::IDENTITY,
						&material,
						&material,
						&material,
						gpu,
					)
				};
				let gpu = capture(true);
				assert!(!tree.chain.is_grown());
				assert!(gpu.sticks.is_empty());
				assert!(gpu.wood.is_some());
				let legacy = capture(false);
				assert!(tree.chain.is_grown());
				assert!(!legacy.sticks.is_empty());
				assert_eq!(gpu.stable_id(), legacy.stable_id());
			}};
		}
		verify!(BraidOakTree::unit_from_num(7), Species::BraidOak);
		verify!(HighBushShoots::unit_from_num(7), Species::HighBushShoots);
	}
}
