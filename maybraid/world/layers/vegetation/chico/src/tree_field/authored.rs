//! Adapt authoritative species wood graphs and decorative foliage into one GPU catalog.
//!
//! Wood endpoints, radii, and parent identities come from the generated skeleton.
//! Shared tangents blend unambiguous corners without sampling a new CPU centerline.
//! Palm leaves stay compact analytic fronds; physics reads the same local graph and
//! never includes decorative rachis geometry.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use bevy::prelude::*;
use vegetation_components::{FoliageGeometry, FrondKit, Placement};
use vegetation_groves::{AuthoredGrovePlant, AuthoredSpecies};
use vegetation_tree_field::{
	BranchDescriptor, LeafDescriptor, PalmFrondParameters, PlantDescriptor, TreeField,
	TreeFieldSettings, TreePlant, LEAF_GEOMETRY_BALL, LEAF_GEOMETRY_FROND_SEGMENT,
	LEAF_GEOMETRY_FROND_TIP, LEAF_GEOMETRY_HANGING, LEAF_GEOMETRY_LAYERED_BALL, PARENT_NONE,
};

use crate::ForestGroveTile;

/// Shared source for a single logical grove's visual and legacy-equivalent physics consumers.
#[derive(Clone, Debug)]
pub struct AuthoredGroveCatalog {
	pub field: Arc<TreeField>,
	pub plants: Arc<[AuthoredGrovePlant]>,
	pub(super) detail_counts: [usize; 3],
}

impl AuthoredGroveCatalog {
	pub fn from_tile(tile: &ForestGroveTile, settings: &TreeFieldSettings) -> Result<Self, String> {
		Self::from_tiles(std::slice::from_ref(tile), settings)
	}

	pub fn from_tiles(
		tiles: &[ForestGroveTile],
		settings: &TreeFieldSettings,
	) -> Result<Self, String> {
		Self::build(tiles, settings, false)
	}

	pub(super) fn build(
		tiles: &[ForestGroveTile],
		settings: &TreeFieldSettings,
		streamed: bool,
	) -> Result<Self, String> {
		Self::from_shared(Self::grow(tiles), settings, streamed)
	}

	pub(crate) fn grow(tiles: &[ForestGroveTile]) -> Arc<[AuthoredGrovePlant]> {
		let mut plants = Vec::new();
		for tile in tiles {
			plants.extend(match tile {
				ForestGroveTile::Alpine(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::AridConiferSapling(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::BushScrub(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::ChristmasTaiga(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::ConiferMassives(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::ConiferSapling(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::DateGrove(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::Dryland(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::ForlornSavanna(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::GoettingenFollow(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::HighBush(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::JerrysChaparral(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::JungleLowerMassives(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::JungleMassives(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::Leeward(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::LevantineScrub(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::LowBush(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::Orchard(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::PalmShade(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::RiparianGeneral(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::RiparianMix(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::RiverineGreen(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::RollingOaks(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::Shamanhome(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::SpottyBushes(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::Storytellers(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::StrangeOasis(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::TemperateLowerMassives(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::TemperateMassives(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::TradeWinds(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::TropicalThicket(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::TropicalTufts(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::TropicalUndergrowth(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::UnendingJungle(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::Vineyard(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::WanderingAcacia(grove) => grove.gpu_authored_plants(),
				ForestGroveTile::BraidGrass(_)
				| ForestGroveTile::CommonTufts(_)
				| ForestGroveTile::MonsterGrass(_)
				| ForestGroveTile::TallGrass(_)
				| ForestGroveTile::WildGrass(_) => Vec::new(),
			});
		}
		plants.into()
	}

	pub(crate) fn from_shared(
		plants: Arc<[AuthoredGrovePlant]>,
		settings: &TreeFieldSettings,
		streamed: bool,
	) -> Result<Self, String> {
		if !streamed {
			return Self::full(plants, settings);
		}
		let mut detail_counts = [plants.len(), 0, 0];
		let records = plants
			.iter()
			.map(|source| {
				let mut record = Self::geometry(source, true)?;
				detail_counts[1] += source.wood.as_ref().map_or(0, |w| w.len());
				detail_counts[2] += record.leaves.len();
				super::compact::simplify(&mut record, source);
				Ok(record)
			})
			.collect::<Result<Vec<_>, String>>()?;
		let field = TreeField::from_plants(records, settings).map_err(str::to_owned)?;
		Ok(Self { field: Arc::new(field), plants, detail_counts })
	}

	/// Build a catalog from already generated source plants without changing
	/// their world poses or regenerating their structural records.
	pub fn from_authored_plants(
		plants: Vec<AuthoredGrovePlant>,
		settings: &TreeFieldSettings,
	) -> Result<Self, String> {
		Self::full(plants.into(), settings)
	}

	fn full(
		plants: Arc<[AuthoredGrovePlant]>,
		settings: &TreeFieldSettings,
	) -> Result<Self, String> {
		let field = Self::detail(&plants, settings)?;
		let detail_counts = [field.plants.len(), field.branches.len(), field.leaves.len()];
		Ok(Self { field: Arc::new(field), plants, detail_counts })
	}

	pub(super) fn detail(
		plants: &[AuthoredGrovePlant],
		settings: &TreeFieldSettings,
	) -> Result<TreeField, String> {
		let records = plants.iter().map(Self::plant).collect::<Result<Vec<_>, _>>()?;
		TreeField::from_plants(records, settings).map_err(str::to_owned)
	}

	fn plant(source: &AuthoredGrovePlant) -> Result<TreePlant, String> {
		Self::geometry(source, false)
	}

	fn geometry(source: &AuthoredGrovePlant, compact: bool) -> Result<TreePlant, String> {
		let branches = if compact {
			super::compact::trunk(source, Self::palette(&source.stick_material.palette))?
		} else {
			Self::wood(source)?
		};
		let mut leaves = Vec::new();
		let root = source.placement.translation;
		let mut min = root;
		let mut max = root;
		for branch in &branches {
			let (wood_min, wood_max) = branch.authored_bounds();
			min = min.min(wood_min);
			max = max.max(wood_max);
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
				min = min.min(leaf_min);
				max = max.max(leaf_max);
				// Authored foliage has its complete world anchor/frame. The renderer
				// does not use this reserved root reference to infer an attachment.
				leaf.parent_branch = if branches.is_empty() { PARENT_NONE } else { 0 };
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
		if let Some(fronds) = &source.fronds {
			let palette = Self::palette(&source.frond_material.palette);
			for frond in fronds {
				if frond.leaflet_count > vegetation_tree_field::MAX_PALM_LEAFLET_PAIRS {
					return Err(format!(
						"{} frond exceeds 32 leaflet pairs",
						source.species.label()
					));
				}
				let leaf = LeafDescriptor::palm_frond(
					0,
					if branches.is_empty() { PARENT_NONE } else { 0 },
					frond.id,
					PalmFrondParameters {
						origin: frond.origin,
						axis_x: frond.forward,
						axis_y: frond.up,
						axis_z: frond.right,
						length: frond.length,
						width: frond.width,
						arch_lift: frond.arch_lift,
						droop: frond.droop,
						twist: frond.twist,
						leaflet_count: frond.leaflet_count,
						leaflet_length_scale: frond.leaflet_length_scale,
					},
					palette,
				);
				let (leaf_min, leaf_max) = leaf.world_kit_bounds();
				min = min.min(leaf_min);
				max = max.max(leaf_max);
				leaves.push(leaf);
			}
		}

		// Decorative hanging sprays fit inside the original source envelope, keeping
		// the catalog's spatial identity, framing and collision source unchanged.
		leaves.extend(Self::hanging_accents(source, &leaves, min, max));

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

	fn hanging_accents(
		source: &AuthoredGrovePlant,
		leaves: &[LeafDescriptor],
		min: Vec3,
		max: Vec3,
	) -> Vec<LeafDescriptor> {
		// Sope has a longer, fuller fringe; Honu carries occasional short sprays.
		// Other species retain their source silhouette for a deliberate contrast.
		let (stride, limit, length_ratio, length_cap) = match source.species {
			AuthoredSpecies::SopesBanyan => (2, 24, 1.05, 18.0),
			AuthoredSpecies::HonuBanyan => (4, 12, 0.70, 10.0),
			_ if source.varietal == "RareRiparianHighBush" => (2, 12, 1.40, 6.0),
			_ => return Vec::new(),
		};
		let masses: Vec<_> = leaves
			.iter()
			.filter(|leaf| matches!(leaf.geometry, LEAF_GEOMETRY_BALL | LEAF_GEOMETRY_LAYERED_BALL))
			.collect();
		if masses.is_empty() {
			return Vec::new();
		}
		let lower = masses.iter().map(|leaf| leaf.origin.y).fold(f32::INFINITY, f32::min);
		let upper = masses.iter().map(|leaf| leaf.origin.y).fold(f32::NEG_INFINITY, f32::max);
		let root = source.placement.translation;
		let outer =
			masses.iter().map(|leaf| (leaf.origin - root).xz().length()).fold(0.0, f32::max);
		let mut candidates = Vec::new();
		for leaf in masses {
			let offset = leaf.origin - root;
			let radial = Vec3::new(offset.x, 0.0, offset.z);
			if leaf.origin.y > lower + (upper - lower) * 0.75 || radial.length() < outer * 0.45 {
				continue;
			}
			let radius =
				(leaf.axis_x.xz().length() + leaf.axis_y.xz().length() + leaf.axis_z.xz().length())
					* 0.5;
			// Anchor at the center of the downward lobe, shared by near
			// and mid geometry. A radial offset from the old solid shell
			// can fall completely outside a porous crown. Only this one
			// attachment point is needed on the CPU.
			let local = vegetation_shaders::wesl::tuft::lower_attachment(
				leaf.leaf_id,
				leaf.geometry == LEAF_GEOMETRY_LAYERED_BALL,
			);
			let origin =
				leaf.origin + leaf.axis_x * local.x + leaf.axis_y * local.y + leaf.axis_z * local.z;
			let length = (radius * length_ratio)
				.min(length_cap)
				.min((origin.y - root.y.max(min.y) - 0.1) / 1.1);
			if length < 0.3 {
				continue;
			}
			let width = (radius * 0.65).min(length * 0.75).clamp(0.2, 12.0);
			let rank = Self::accent_rank(source.stable_id() ^ leaf.leaf_id);
			let yaw = (rank & 65535) as f32 * (std::f32::consts::TAU / 65535.0);
			let rotation = Quat::from_rotation_y(yaw);
			let accent = LeafDescriptor::authored(
				0,
				leaf.parent_branch,
				leaf.leaf_id | 0x0080_0000,
				LEAF_GEOMETRY_HANGING,
				origin,
				rotation * Vec3::X * width,
				Vec3::Y * length,
				rotation * Vec3::Z * width,
				leaf.palette,
			);
			let (accent_min, accent_max) = accent.world_kit_bounds();
			if accent_min.cmpge(min).all() && accent_max.cmple(max).all() {
				candidates.push((rank, accent));
			}
		}
		let count = candidates.len().div_ceil(stride).min(limit);
		candidates.sort_unstable_by_key(|(rank, leaf)| (*rank, leaf.leaf_id));
		candidates.into_iter().take(count).map(|(_, leaf)| leaf).collect()
	}

	fn accent_rank(mut value: u32) -> u32 {
		value = (value ^ (value >> 16)).wrapping_mul(0x7feb_352d);
		value = (value ^ (value >> 15)).wrapping_mul(0x846c_a68b);
		value ^ (value >> 16)
	}

	fn wood(source: &AuthoredGrovePlant) -> Result<Vec<BranchDescriptor>, String> {
		let wood = source
			.wood
			.as_ref()
			.ok_or_else(|| format!("{} has no authoritative wood graph", source.species.label()))?;
		// Only a detail upgrade needs a world-space copy. Decode once for
		// validation, tangent continuity and parent-first GPU emission.
		let skeleton = wood;
		let wood: Vec<_> = skeleton.iter().collect();
		let mut by_id = HashMap::with_capacity(wood.len());
		for (index, branch) in wood.iter().enumerate() {
			if by_id.insert(branch.id, index).is_some() {
				return Err("duplicate source branch identity".into());
			}
			if !branch.start.is_finite()
				|| !branch.end.is_finite()
				|| !branch.start_radius.is_finite()
				|| !branch.end_radius.is_finite()
				|| branch.start_radius < 0.0
				|| branch.end_radius < 0.0
			{
				return Err("invalid source branch geometry".into());
			}
		}
		let mut children = vec![Vec::new(); wood.len()];
		let mut roots = VecDeque::new();
		for (index, branch) in wood.iter().enumerate() {
			if let Some(parent) = branch.parent {
				let parent_index = *by_id.get(&parent).ok_or("missing source parent branch")?;
				children[parent_index].push(index);
			} else {
				roots.push_back(index);
			}
		}
		let mut tangent_start: Vec<_> =
			wood.iter().map(|branch| branch.end - branch.start).collect();
		let mut tangent_end = tangent_start.clone();
		for (parent, next) in children.iter().enumerate() {
			if let [child] = next.as_slice() {
				let before = wood[parent].end - wood[parent].start;
				let after = wood[*child].end - wood[*child].start;
				let joined = wood[parent].end.distance_squared(wood[*child].start) < 1e-8;
				if joined && before.length_squared() > 1e-12 && after.length_squared() > 1e-12 {
					if let Some(direction) =
						(before.normalize() + after.normalize()).try_normalize()
					{
						// The absolute Hermite tangent weights sum to t(1-t) <= 1/4.
						// Bound transverse change to 0.8 m, hence at most 20 cm
						// of rest-space centerline displacement from the chord.
						let chord = before.length().min(after.length());
						let turn = direction
							.cross(before.normalize())
							.length()
							.max(direction.cross(after.normalize()).length());
						let tangent = direction * chord.min(0.8 / turn.max(1e-6));
						tangent_end[parent] = tangent;
						tangent_start[*child] = tangent;
					}
				}
			}
		}
		let palette = Self::palette(&source.stick_material.palette);
		let mut emitted = HashMap::<u32, u32>::with_capacity(wood.len());
		let mut branches: Vec<BranchDescriptor> = Vec::with_capacity(wood.len());
		while let Some(index) = roots.pop_front() {
			let branch = &wood[index];
			let bend = skeleton.bend(index);
			if bend != Vec3::ZERO {
				// Quadratic through the shared midpoint, expressed as Hermite derivatives.
				let axis = branch.end - branch.start;
				tangent_start[index] = axis + 4.0 * bend;
				tangent_end[index] = axis - 4.0 * bend;
			}
			let parent = branch.parent.and_then(|id| emitted.get(&id).copied());
			let depth = parent.map_or(0, |parent| branches[parent as usize].depth + 1);
			let descriptor = BranchDescriptor {
				p0: branch.start,
				p1: (branch.start + branch.end) * 0.5,
				p2: branch.end,
				parent_index: parent.unwrap_or(PARENT_NONE),
				parent_t: 1.0,
				major_parent: parent.unwrap_or(PARENT_NONE),
				depth,
				root_radius_m: branch.start_radius,
				tip_radius_m: branch.end_radius,
				stiffness: 1.0,
				keep_rank: 0.0,
				branch_id: branch.id,
				palette,
				..Default::default()
			}
			.with_tangents(tangent_start[index], tangent_end[index])
			.with_junction_blend(branch.parent.map_or(0.0, |id| {
				let parent = by_id[&id];
				if children[parent].len() > 1
					&& wood[parent].end.distance_squared(branch.start) < 1e-8
				{
					0.18
				} else {
					0.0
				}
			}));
			emitted.insert(branch.id, branches.len() as u32);
			branches.push(descriptor);
			roots.extend(children[index].iter().copied());
		}
		if branches.len() != wood.len() {
			return Err("cyclic source branch graph".into());
		}
		// Reverse parent order encodes a conservative size per subtree. A
		// 1 px cutoff can remove a tip at most six pixels long, never a
		// parent with a surviving child. Reserve the path to the tallest
		// point, including the entire stem of a narrow distant palm.
		if let Some((top, _)) =
			branches.iter().enumerate().max_by(|(_, a), (_, b)| a.p2.y.total_cmp(&b.p2.y))
		{
			branches[top].keep_rank = f32::MAX;
		}
		for i in (0..branches.len()).rev() {
			let b = &branches[i];
			let size = (b.keep_rank + b.p0.distance(b.p2) / 6.0).max(2.0 * b.max_radius_m());
			let parent = b.parent_index;
			branches[i].keep_rank = size;
			if parent != PARENT_NONE {
				let parent = &mut branches[parent as usize];
				parent.keep_rank = parent.keep_rank.max(size);
			}
		}
		Ok(branches)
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

	#[test]
	fn all_grove_kinds_admit_their_generated_woody_catalogs() -> anyhow::Result<()> {
		let extent =
			GroveExtent::new(Vec3::new(1600.0, 0.0, 1800.0), Vec3::new(1700.0, 1.0, 1900.0));
		let mut species = std::collections::BTreeSet::new();
		for &kind in crate::ForestGroveKind::ALL {
			let tile =
				crate::grow_tile(kind, extent, &vegetation_groves::FlatTerrainSample::default());
			let catalog = AuthoredGroveCatalog::from_tile(&tile, &super::super::owner_settings())
				.map_err(|error| anyhow::anyhow!("{kind:?}: {error}"))?;
			assert_eq!(catalog.plants.len(), catalog.field.plants.len());
			for (source, descriptor) in catalog.plants.iter().zip(&catalog.field.plants) {
				species.insert(source.species);
				assert_eq!(descriptor.root, source.placement.translation);
				assert_eq!(descriptor.plant_id, source.stable_id());
				assert_eq!(
					descriptor.branch_count as usize,
					source.wood.as_ref().map_or(0, |w| w.len())
				);
				assert!(!source.varietal.is_empty());
				if source.species == AuthoredSpecies::PalmBush {
					assert!(source.foliage.is_empty(), "palms bypass sampled legacy rachis");
					assert!(source.fronds.is_some());
					assert_eq!(descriptor.branch_count, 0);
				}
			}
		}
		for expected in [
			AuthoredSpecies::FriendsConifer,
			AuthoredSpecies::NorthernConifer,
			AuthoredSpecies::LiamsConifer,
			AuthoredSpecies::TemperateConifer,
			AuthoredSpecies::HighBushShoots,
			AuthoredSpecies::PalmBush,
			AuthoredSpecies::PenmarchTorch,
		] {
			assert!(species.contains(&expected), "missing {expected:?}");
		}
		Ok(())
	}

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
	fn every_pilot_varietal_preserves_authoritative_geometry_and_legacy_collisions(
	) -> anyhow::Result<()> {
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
			let wood_count = source
				.wood
				.as_ref()
				.ok_or_else(|| anyhow::anyhow!("missing authoritative graph"))?
				.len();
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
				.sum::<usize>()
				+ source.fronds.as_ref().map_or(0, Vec::len);
			let records = &catalog.field.leaves
				[descriptor.leaf_range().start as usize..descriptor.leaf_range().end as usize];
			let hanging =
				records.iter().filter(|leaf| leaf.geometry == LEAF_GEOMETRY_HANGING).count();
			assert_eq!(descriptor.leaf_count as usize, leaf_count + hanging);
			if !matches!(source.species, AuthoredSpecies::SopesBanyan | AuthoredSpecies::HonuBanyan)
			{
				assert_eq!(hanging, 0);
			}
			assert!(wood_count > 0);
			assert!(leaf_count > 0);
			if matches!(source.species, AuthoredSpecies::WaialeaPalm | AuthoredSpecies::DatePalm) {
				assert!(source.foliage.is_empty(), "GPU palm must bypass sampled High foliage");
				assert!(catalog.field.leaves
					[descriptor.leaf_range().start as usize..descriptor.leaf_range().end as usize]
					.iter()
					.all(|leaf| leaf.geometry == vegetation_tree_field::LEAF_GEOMETRY_PALM_FROND));
			}
		}
		let legacy: Vec<_> = tiles
			.iter()
			.flat_map(|tile| match tile {
				ForestGroveTile::PalmShade(grove) => grove.authored_plants(),
				ForestGroveTile::JungleMassives(grove) => grove.authored_plants(),
				ForestGroveTile::TemperateLowerMassives(grove) => grove.authored_plants(),
				_ => Vec::new(),
			})
			.collect();
		for (gpu, legacy) in catalog.plants.iter().zip(&legacy) {
			assert_eq!(gpu.stable_id(), legacy.stable_id());
			assert!(gpu.sticks.is_empty());
			let graph: std::collections::HashSet<_> = gpu
				.wood
				.as_ref()
				.ok_or_else(|| anyhow::anyhow!("missing GPU skeleton"))?
				.iter()
				.map(|b| b.id)
				.collect();
			let poses = crate::plant_collider_poses(gpu);
			assert!(!poses.is_empty(), "{}", gpu.species.label());
			assert_eq!(poses.len(), gpu.collision_edges().count());
			for ((pose, radius, _), edge) in poses.iter().zip(gpu.collision_edges()) {
				assert!(graph.contains(&edge.id));
				assert!(pose.translation.distance((edge.start + edge.end) * 0.5) < 0.002);
				assert!(*radius >= vegetation_groves::MIN_STICK_COLLIDER_RADIUS_M);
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
			..graph_source(vec![wood_branch(10, None, Vec3::ZERO, Vec3::Y)])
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
	fn wood_branch(
		id: u32,
		parent: Option<u32>,
		start: Vec3,
		end: Vec3,
	) -> vegetation_components::WoodBranch {
		vegetation_components::WoodBranch {
			id,
			parent,
			start,
			end,
			start_radius: 0.4,
			end_radius: 0.2,
		}
	}

	fn graph_source(wood: Vec<vegetation_components::WoodBranch>) -> AuthoredGrovePlant {
		AuthoredGrovePlant {
			species: AuthoredSpecies::Storybook,
			varietal: "graph-test",
			variant: 0,
			placement: Placement::new(Vec3::ZERO, 0.0),
			sticks: vec![],
			foliage: vec![],
			wood: Some(wood.into()),
			fronds: None,
			stick_material: Default::default(),
			frond_material: Default::default(),
		}
	}

	#[test]
	fn wood_remaps_true_sparse_parents_and_blends_connected_corners() -> anyhow::Result<()> {
		let root = wood_branch(10, None, Vec3::ZERO, Vec3::Y);
		let mut child = wood_branch(30, Some(10), Vec3::Y, Vec3::Y + Vec3::X);
		child.start_radius = root.end_radius;
		child.end_radius = 0.05;
		// Nearby disconnected wood is not an inferred parent, and input order is immaterial.
		let decoy = wood_branch(99, None, Vec3::Y, Vec3::Y + Vec3::Z);
		let source = graph_source(vec![child, decoy, root]);
		let branches = AuthoredGroveCatalog::wood(&source).map_err(anyhow::Error::msg)?;
		let root_index = branches
			.iter()
			.position(|b| b.branch_id == 10)
			.ok_or_else(|| anyhow::anyhow!("missing root"))?;
		let root = &branches[root_index];
		let child = branches
			.iter()
			.find(|b| b.branch_id == 30)
			.ok_or_else(|| anyhow::anyhow!("missing child"))?;
		assert_eq!(child.parent_index, root_index as u32);
		assert_eq!(child.depth, root.depth + 1);
		assert_eq!(root.p2, child.p0);
		assert_eq!(root.tip_radius_m, child.root_radius_m);
		assert_eq!(child.tip_radius_m, 0.05);
		assert_eq!(root.tangent_end, child.tangent_start);
		assert!((child.tangent_start - (Vec3::X + Vec3::Y).normalize()).length() < 1e-6);
		assert_eq!(
			branches
				.iter()
				.find(|b| b.branch_id == 99)
				.ok_or_else(|| anyhow::anyhow!("missing decoy"))?
				.parent_index,
			PARENT_NONE
		);
		let plant = AuthoredGroveCatalog::plant(&source).map_err(anyhow::Error::msg)?;
		for branch in &plant.branches {
			for point in [
				branch.p0,
				branch.p0 + branch.tangent_start / 3.0,
				branch.p2 - branch.tangent_end / 3.0,
				branch.p2,
			] {
				let pad = Vec3::splat(branch.max_radius_m() * 1.2);
				assert!((point - pad).cmpge(plant.descriptor.aabb_min).all());
				assert!((point + pad).cmple(plant.descriptor.aabb_max).all());
			}
		}
		Ok(())
	}

	#[test]
	fn invalid_wood_graphs_fail_without_spatial_fallback() {
		for wood in [
			vec![wood_branch(1, Some(7), Vec3::ZERO, Vec3::Y)],
			vec![
				wood_branch(1, Some(2), Vec3::ZERO, Vec3::Y),
				wood_branch(2, Some(1), Vec3::Y, Vec3::X),
			],
			vec![
				wood_branch(1, None, Vec3::ZERO, Vec3::Y),
				wood_branch(1, None, Vec3::ZERO, Vec3::X),
			],
		] {
			assert!(AuthoredGroveCatalog::wood(&graph_source(wood)).is_err());
		}
	}
	#[test]
	fn hanging_accents_are_selective_stable_and_preserve_source_envelopes() -> anyhow::Result<()> {
		use vegetation_components::{FoliageNode, StickNode};
		let mut source = graph_source(vec![wood_branch(10, None, Vec3::ZERO, Vec3::Y * 40.0)]);
		source.sticks = vec![StickNode::trunk(Placement::new(Vec3::ZERO, 0.0))];
		source.foliage = (0..128)
			.map(|id| {
				let angle = (id % 32) as f32 * std::f32::consts::TAU / 32.0;
				FoliageNode::cheap_ball(
					Placement::new(
						Vec3::new(
							angle.cos() * 20.0,
							20.0 + (id / 32) as f32 * 3.0,
							angle.sin() * 20.0,
						),
						angle,
					)
					.with_scale(Vec3::splat(8.0)),
				)
			})
			.collect();
		let baseline = AuthoredGroveCatalog::plant(&source).map_err(anyhow::Error::msg)?;
		let original_colliders = crate::authored_stick_collider_poses(&source.sticks);
		let mut counts = Vec::new();
		for (species, cap, length_cap) in
			[(AuthoredSpecies::SopesBanyan, 24, 18.0), (AuthoredSpecies::HonuBanyan, 12, 10.0)]
		{
			source.species = species;
			let plant = AuthoredGroveCatalog::plant(&source).map_err(anyhow::Error::msg)?;
			assert_eq!(plant.branches, baseline.branches);
			assert_eq!(plant.descriptor.aabb_min, baseline.descriptor.aabb_min);
			assert_eq!(plant.descriptor.aabb_max, baseline.descriptor.aabb_max);
			assert_eq!(&plant.leaves[..baseline.leaves.len()], baseline.leaves.as_slice());
			assert_eq!(crate::authored_stick_collider_poses(&source.sticks), original_colliders);
			let accents = &plant.leaves[baseline.leaves.len()..];
			assert!(!accents.is_empty() && accents.len() <= cap);
			counts.push(accents.len());
			for accent in accents {
				assert_eq!(accent.geometry, LEAF_GEOMETRY_HANGING);
				assert_eq!(accent.axis_y.x, 0.0);
				assert_eq!(accent.axis_y.z, 0.0);
				assert!(accent.axis_y.y > 0.0 && accent.axis_y.y <= length_cap);
				let parent = &baseline.leaves[(accent.leaf_id & 0x007f_ffff) as usize];
				assert!(accent.origin.y < parent.origin.y);
				// Near and middle use 24 and 12 vertices per lobe respectively.
				for (lod, stride) in [(0, 24), (1, 12)] {
					let local = vegetation_shaders::wesl::tuft_vertex(
						parent.leaf_id,
						parent.geometry == LEAF_GEOMETRY_LAYERED_BALL,
						lod,
						10 * stride,
					)
					.position;
					let point = parent.origin
						+ parent.axis_x * local.x
						+ parent.axis_y * local.y
						+ parent.axis_z * local.z;
					assert!(point.distance(accent.origin) < 1e-4);
				}
				let (min, max) = accent.world_kit_bounds();
				assert!(min.cmpge(plant.descriptor.aabb_min).all());
				assert!(max.cmple(plant.descriptor.aabb_max).all());
				assert!(min.y >= source.placement.translation.y);
			}
			let mut shuffled = baseline.leaves.clone();
			shuffled.reverse();
			assert_eq!(
				accents,
				AuthoredGroveCatalog::hanging_accents(
					&source,
					&shuffled,
					baseline.descriptor.aabb_min,
					baseline.descriptor.aabb_max
				)
			);
		}
		assert!(counts[0] > counts[1], "Sope fringe is denser than Honu");
		for species in [
			AuthoredSpecies::BraidOak,
			AuthoredSpecies::WaialeaPalm,
			AuthoredSpecies::DatePalm,
			AuthoredSpecies::JungleStorybook,
			AuthoredSpecies::Storybook,
			AuthoredSpecies::RorysHeadTrained,
		] {
			source.species = species;
			assert!(AuthoredGroveCatalog::hanging_accents(
				&source,
				&baseline.leaves,
				baseline.descriptor.aabb_min,
				baseline.descriptor.aabb_max
			)
			.is_empty());
		}
		// Underground wood bounds must never let a low canopy's accent cross ground.
		source.species = AuthoredSpecies::SopesBanyan;
		let mut low = baseline.leaves.clone();
		for leaf in &mut low {
			leaf.origin.y = 4.0;
		}
		for accent in AuthoredGroveCatalog::hanging_accents(
			&source,
			&low,
			Vec3::splat(-100.0),
			Vec3::splat(100.0),
		) {
			assert!(accent.world_kit_bounds().0.y >= source.placement.translation.y);
		}
		Ok(())
	}
}
