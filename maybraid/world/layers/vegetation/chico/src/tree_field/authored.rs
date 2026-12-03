//! Species-preserving adapter of the generated plant High IR into one grove catalog.
//!
//! No replacement recipe is grown here. The original structural stick endpoints,
//! frond runs, canopy placements, and palette inputs are shared with collision.
//! High stick IR does not carry SBS parent IDs: imported segments are independent
//! world-space structural records, not an invented procedural tree hierarchy.

use std::sync::Arc;

use bevy::prelude::*;
use vegetation_components::{FoliageGeometry, FrondKit, Placement};
use vegetation_groves::AuthoredGrovePlant;
use vegetation_tree_field::{
	BranchDescriptor, LeafDescriptor, PlantDescriptor, TreeField, TreeFieldSettings, TreePlant,
	LEAF_GEOMETRY_BALL, LEAF_GEOMETRY_FROND_SEGMENT, LEAF_GEOMETRY_FROND_TIP,
	LEAF_GEOMETRY_LAYERED_BALL,
};

use crate::ForestGroveTile;

/// Shared source for a single logical grove's visual and legacy-equivalent physics consumers.
#[derive(Clone, Debug)]
pub struct AuthoredGroveCatalog {
	pub field: Arc<TreeField>,
	pub plants: Vec<AuthoredGrovePlant>,
}

impl AuthoredGroveCatalog {
	pub fn from_tile(tile: &ForestGroveTile, settings: &TreeFieldSettings) -> Result<Self, String> {
		Self::from_tiles(std::slice::from_ref(tile), settings)
	}

	pub fn from_tiles(
		tiles: &[ForestGroveTile],
		settings: &TreeFieldSettings,
	) -> Result<Self, String> {
		let mut plants = Vec::new();
		for tile in tiles {
			plants.extend(match tile {
				ForestGroveTile::PalmShade(grove) => grove.authored_plants(),
				ForestGroveTile::JungleMassives(grove) => grove.authored_plants(),
				ForestGroveTile::TemperateLowerMassives(grove) => grove.authored_plants(),
				_ => return Err("grove kind is outside the species pilot allowlist".into()),
			});
		}
		let records = plants.iter().map(Self::plant).collect::<Result<Vec<_>, _>>()?;
		let field = TreeField::from_plants(records, settings).map_err(str::to_owned)?;
		Ok(Self { field: Arc::new(field), plants })
	}

	fn plant(source: &AuthoredGrovePlant) -> Result<TreePlant, String> {
		let mut branches = Vec::new();
		let mut leaves = Vec::new();
		let root = source.placement.translation;
		let mut min = root;
		let mut max = root;
		for node in &source.sticks {
			let palette = Self::palette(&node.material.palette);
			let placements: Vec<_> = match &node.collection {
				Some(collection) => collection
					.members
					.iter()
					.map(|member| {
						Self::transform(node.placement) * Self::transform(member.placement)
					})
					.collect(),
				None => vec![Self::transform(node.placement)],
			};
			for placement in placements {
				let p0 = placement.transform_point3(Vec3::ZERO);
				let p2 = placement.transform_point3(Vec3::Y);
				let radius = placement
					.transform_vector3(Vec3::X)
					.length()
					.max(placement.transform_vector3(Vec3::Z).length())
					* vegetation_components::sticks::STICK_KIT_HALF;
				min = min.min(p0.min(p2) - Vec3::splat(radius));
				max = max.max(p0.max(p2) + Vec3::splat(radius));
				branches.push(BranchDescriptor {
					p0,
					p1: (p0 + p2) * 0.5,
					p2,
					root_radius_m: radius,
					tip_radius_m: radius,
					stiffness: 1.0,
					keep_rank: 0.0,
					branch_id: source.stable_id().wrapping_add(branches.len() as u32),
					palette,
					..Default::default()
				});
			}
		}
		if branches.is_empty() && !source.foliage.is_empty() {
			return Err(format!(
				"{} has foliage but no authoritative wood",
				source.species.label()
			));
		}
		for node in &source.foliage {
			let palette = Self::palette(&node.material.palette);
			let mut append = |placement: Mat4, geometry| {
				let origin = placement.transform_point3(Vec3::ZERO);
				let axis_x = placement.transform_vector3(Vec3::X);
				let axis_y = placement.transform_vector3(Vec3::Y);
				let axis_z = placement.transform_vector3(Vec3::Z);
				let mut leaf = LeafDescriptor::authored(
					0,
					0,
					leaves.len() as u32,
					geometry,
					origin,
					axis_x,
					axis_y,
					axis_z,
					palette,
				);
				let (leaf_min, leaf_max) = leaf.world_kit_bounds();
				let center = (leaf_min + leaf_max) * 0.5;
				min = min.min(leaf_min);
				max = max.max(leaf_max);
				// Closest structural segment is attachment metadata only; explicit
				// authored axes determine render geometry without regrowing it.
				let parent = branches
					.iter()
					.enumerate()
					.min_by(|(_, a), (_, b)| {
						a.p1.distance_squared(center).total_cmp(&b.p1.distance_squared(center))
					})
					.map(|(index, _)| index as u32)
					.unwrap_or(0);
				leaf.parent_branch = parent;
				leaves.push(leaf);
			};
			match &node.geometry {
				FoliageGeometry::CheapBall => {
					append(Self::transform(node.placement), LEAF_GEOMETRY_BALL)
				}
				FoliageGeometry::LayeredBall => {
					append(Self::transform(node.placement), LEAF_GEOMETRY_LAYERED_BALL)
				}
				FoliageGeometry::CheapBallCollection(collection) => {
					for placement in &collection.placements {
						append(
							Self::transform(node.placement) * Self::transform(*placement),
							LEAF_GEOMETRY_BALL,
						);
					}
				}
				FoliageGeometry::StraightFrond => {
					append(Self::transform(node.placement), LEAF_GEOMETRY_FROND_TIP)
				}
				FoliageGeometry::StraightFrondSegment => {
					append(Self::transform(node.placement), LEAF_GEOMETRY_FROND_SEGMENT)
				}
				FoliageGeometry::FrondCollection(collection) => {
					for run in &collection.runs {
						for segment in &run.segments {
							append(
								Self::transform(node.placement)
									* Self::transform(segment.placement),
								match segment.kit {
									FrondKit::StraightFrond => LEAF_GEOMETRY_FROND_TIP,
									FrondKit::StraightFrondSegment => LEAF_GEOMETRY_FROND_SEGMENT,
								},
							);
						}
					}
				}
			}
		}
		let mut descriptor = PlantDescriptor::inactive().with_active().with_authored_geometry();
		descriptor.root = root;
		descriptor.up = source.placement.rotation() * Vec3::Y;
		descriptor.height_m = (max.y - min.y).max(0.01);
		descriptor.crown_radius_m = (max - min).xz().max_element() * 0.5;
		descriptor.plant_id = source.stable_id();
		descriptor.seed = source.variant;
		descriptor.species = source.species as u32 as f32;
		descriptor.aabb_min = min;
		descriptor.aabb_max = max;
		descriptor.wood_stiffness = 1.0;
		descriptor.foliage_density = 1.0;
		Ok(TreePlant { descriptor, branches, leaves })
	}

	fn transform(placement: Placement) -> Mat4 {
		Mat4::from_scale_rotation_translation(
			placement.scale,
			placement.rotation(),
			placement.translation,
		)
	}

	fn palette(colors: &[Color]) -> Vec3 {
		let color = colors.first().copied().unwrap_or(Color::WHITE).to_linear();
		Vec3::new(color.red, color.green, color.blue)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use vegetation_groves::jungle_massives::JungleMassivesCell;
	use vegetation_groves::palm_shade::PalmShadeCell;
	use vegetation_groves::temperate_lower_massives::TemperateLowerMassivesCell;
	use vegetation_groves::{
		AuthoredSpecies, GroveCellVariant, GroveExtent, JungleMassives, PalmShade,
		TemperateLowerMassives,
	};

	fn placements<T: Copy>(variants: &[T]) -> Vec<GroveCellVariant<T>> {
		variants
			.iter()
			.enumerate()
			.map(|(index, variant)| {
				GroveCellVariant::new(*variant, Vec3::new(index as f32 * 25.0, 3.0, 20.0), 0.9)
			})
			.collect()
	}

	#[test]
	fn every_pilot_varietal_preserves_the_generated_high_ir() -> anyhow::Result<()> {
		let extent = GroveExtent::new(Vec3::ZERO, Vec3::new(100.0, 1.0, 100.0));
		let tiles = [
			ForestGroveTile::PalmShade(PalmShade::from_placements(
				&placements(&[
					PalmShadeCell::TowerWaialeaPalm,
					PalmShadeCell::LowerWaialeaPalm,
					PalmShadeCell::ShadeDatePalm,
					PalmShadeCell::ClusterDatePalm,
				]),
				Default::default(),
				&extent,
				4,
			)),
			ForestGroveTile::JungleMassives(JungleMassives::from_placements(
				&placements(&[
					JungleMassivesCell::MassiveJungleStorybook,
					JungleMassivesCell::MassiveHonuBanyan,
					JungleMassivesCell::MassiveSopesBanyan,
				]),
				Default::default(),
				&extent,
				4,
			)),
			ForestGroveTile::TemperateLowerMassives(TemperateLowerMassives::from_placements(
				&placements(&[
					TemperateLowerMassivesCell::LowerMassiveBraidOak,
					TemperateLowerMassivesCell::LowerMassiveStorybook,
					TemperateLowerMassivesCell::RareLowerMassiveRory,
				]),
				Default::default(),
				&extent,
				4,
			)),
		];
		let catalog = AuthoredGroveCatalog::from_tiles(&tiles, &super::super::owner_settings())
			.map_err(anyhow::Error::msg)?;
		assert_eq!(catalog.plants.len(), 10);
		assert_eq!(catalog.field.plants.len(), 10);
		let species: std::collections::BTreeSet<_> =
			catalog.plants.iter().map(|p| p.species).collect();
		assert_eq!(species.len(), 8);
		assert!(species.contains(&AuthoredSpecies::SopesBanyan));
		assert!(species.contains(&AuthoredSpecies::WaialeaPalm));
		assert!(species.contains(&AuthoredSpecies::DatePalm));
		for (source, descriptor) in catalog.plants.iter().zip(&catalog.field.plants) {
			assert_eq!(descriptor.root, source.placement.translation);
			assert_eq!(descriptor.plant_id, source.stable_id());
			assert_eq!(descriptor.species, source.species as u32 as f32);
			let wood_count: usize = source
				.sticks
				.iter()
				.map(|node| {
					node.collection.as_ref().map_or(1, |collection| collection.members.len())
				})
				.sum();
			assert_eq!(descriptor.branch_count as usize, wood_count);
			let leaf_count: usize = source
				.foliage
				.iter()
				.map(|node| match &node.geometry {
					FoliageGeometry::CheapBallCollection(c) => c.placements.len(),
					FoliageGeometry::FrondCollection(c) => {
						c.runs.iter().map(|run| run.segments.len()).sum()
					}
					_ => 1,
				})
				.sum();
			assert_eq!(descriptor.leaf_count as usize, leaf_count);
			assert!(wood_count > 0);
			assert!(leaf_count > 0);
			if matches!(source.species, AuthoredSpecies::WaialeaPalm | AuthoredSpecies::DatePalm) {
				assert!(catalog.field.leaves
					[descriptor.leaf_range().start as usize..descriptor.leaf_range().end as usize]
					.iter()
					.any(|leaf| leaf.geometry == LEAF_GEOMETRY_FROND_SEGMENT
						|| leaf.geometry == LEAF_GEOMETRY_FROND_TIP));
			}
		}
		let again = AuthoredGroveCatalog::from_tiles(&tiles, &super::super::owner_settings())
			.map_err(anyhow::Error::msg)?;
		assert_eq!(catalog.field.plants, again.field.plants);
		assert_eq!(catalog.field.branches, again.field.branches);
		assert_eq!(catalog.field.leaves, again.field.leaves);
		let settings = TreeFieldSettings { max_plants: 1, ..super::super::owner_settings() };
		assert!(AuthoredGroveCatalog::from_tiles(&tiles, &settings).is_err());
		Ok(())
	}

	#[test]
	fn nested_rotated_nonuniform_foliage_keeps_its_affine_axes_and_palette() -> anyhow::Result<()> {
		use vegetation_components::{CheapBallCollection, FoliageNode, StickNode};
		let parent =
			Placement::new(Vec3::new(5.0, 7.0, -3.0), 0.6).with_scale(Vec3::new(2.0, 3.0, 4.0));
		let child =
			Placement::new(Vec3::new(1.0, 2.0, 3.0), -0.3).with_scale(Vec3::new(0.5, 0.6, 0.7));
		let mut leaf = FoliageNode::cheap_ball(parent);
		leaf.geometry = FoliageGeometry::CheapBallCollection(CheapBallCollection::new([child]));
		leaf.material.palette = vec![Color::srgb(0.2, 0.5, 0.1)];
		let source = AuthoredGrovePlant {
			species: AuthoredSpecies::Storybook,
			varietal: "test",
			variant: 2,
			placement: parent,
			sticks: vec![StickNode::trunk(parent)],
			foliage: vec![leaf],
		};
		let plant = AuthoredGroveCatalog::plant(&source).map_err(anyhow::Error::msg)?;
		let leaf = plant
			.leaves
			.first()
			.ok_or_else(|| anyhow::anyhow!("missing authored foliage"))?;
		let transform =
			AuthoredGroveCatalog::transform(parent) * AuthoredGroveCatalog::transform(child);
		assert!((leaf.origin - transform.transform_point3(Vec3::ZERO)).length() < 1e-5);
		assert!((leaf.axis_x - transform.transform_vector3(Vec3::X)).length() < 1e-5);
		assert!((leaf.axis_y - transform.transform_vector3(Vec3::Y)).length() < 1e-5);
		assert!((leaf.axis_z - transform.transform_vector3(Vec3::Z)).length() < 1e-5);
		assert_eq!(
			leaf.palette,
			AuthoredGroveCatalog::palette(&source.foliage[0].material.palette)
		);
		Ok(())
	}
}
