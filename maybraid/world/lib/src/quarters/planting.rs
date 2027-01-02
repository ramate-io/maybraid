//! The planter positions follow the street plan, including the elevation of
//! each terrace. Chico still generates the wood graphs and canopy anchors.
use bevy::prelude::*;
use chico::{grove_gpu_owner_settings, AuthoredGroveCatalog, WORLD_FOREST_TREE_VARIANTS};
use std::sync::Arc;
use urbanization_developments::quarters::{Quarter, QuarterKind};
use vegetation_groves::{
	conifer_sapling::ConiferSaplingCell, orchard::OrchardCell, palm_shade::PalmShadeCell,
	rolling_oaks::RollingOaksCell, AuthoredGrovePlant, ConiferSapling, GroveCellVariant,
	GroveExtent, Orchard, PalmShade, RollingOaks,
};
use vegetation_tree_field::TreeGrove;

pub fn place(
	commands: &mut Commands,
	root: Entity,
	site: Transform,
	kind: QuarterKind,
	quarter: &Quarter,
) {
	if quarter.trees.is_empty() && quarter.saplings.is_empty() {
		return;
	}
	match grow(site, kind, &quarter.trees, &quarter.saplings) {
		Ok(grove) => {
			// TreeGrove descriptors are already world-space. The relation only
			// manages their lifetime, retiring the catalog with this district.
			commands.spawn((ChildOf(root), Name::new("Quarter planting"), grove));
		}
		Err(reason) => {
			error!("Cannot build {kind:?} tree catalog: {reason}");
			commands.write_message(AppExit::error());
		}
	}
}

fn grow(
	site: Transform,
	kind: QuarterKind,
	trees: &[Vec3],
	saplings: &[Vec3],
) -> std::result::Result<TreeGrove, String> {
	// Work in world coordinates from the beginning. Moving the root after
	// growth would strand the woody skeleton and leaves at their old pose.
	let mut min = site.translation;
	let mut max = site.translation;
	let roots: Vec<_> = trees
		.iter()
		.chain(saplings)
		.map(|&local| {
			let p = site.transform_point(local);
			min = min.min(p);
			max = max.max(p);
			p
		})
		.collect();
	let extent = GroveExtent::new(min, max + Vec3::ONE);
	let mut plants = match kind {
		QuarterKind::Raincourt
		| QuarterKind::Exchange
		| QuarterKind::PalmCourt
		| QuarterKind::LoomGate
		| QuarterKind::BlackWeir => palms(kind, &roots, trees.len(), &extent),
		QuarterKind::Fold
		| QuarterKind::Housing(_)
		| QuarterKind::Halles
		| QuarterKind::Bourse
		| QuarterKind::IronHall
		| QuarterKind::Choir
		| QuarterKind::Sanctuary
		| QuarterKind::Meridian
		| QuarterKind::Eclipse => {
			let cells: Vec<_> = roots
				.iter()
				.enumerate()
				.map(|(i, &p)| {
					let variant = if i % 4 == 1 {
						OrchardCell::PaleBloomStorybook
					} else {
						OrchardCell::FruitingStorybook
					};
					GroveCellVariant::new(
						variant,
						p,
						if kind == QuarterKind::Choir {
							if (p - site.translation).xz().length() > 32. {
								4.6 + 0.68 * (i % 3) as f32
							} else {
								2.05
							}
						} else if matches!(kind, QuarterKind::IronHall | QuarterKind::Bourse)
							&& (p - site.translation).xz().length() > 42.
						{
							1.65 + (i % 3) as f32 * 0.25
						} else {
							0.82
						},
					)
				})
				.collect();
			Orchard::from_placements(
				&cells,
				Default::default(),
				&extent,
				WORLD_FOREST_TREE_VARIANTS,
			)
			.gpu_authored_plants()
		}
		QuarterKind::OldCity => street_trees(&roots, trees.len(), &extent),
		QuarterKind::SpireCourt(_) | QuarterKind::HangingCloisters(_) | QuarterKind::Garth(_) => {
			garden(&roots, trees.len(), &extent)
		}
	};
	// Tint the native crowns with the district palette.
	if matches!(
		kind,
		QuarterKind::Choir
			| QuarterKind::Raincourt
			| QuarterKind::Meridian
			| QuarterKind::Eclipse
			| QuarterKind::PalmCourt
			| QuarterKind::LoomGate
			| QuarterKind::BlackWeir
	) {
		let palette = if kind == QuarterKind::Choir {
			[0x487870, 0x819358, 0x9e6659]
		} else if kind == QuarterKind::Raincourt {
			[0x62814f, 0x296558, 0x77914b]
		} else if kind == QuarterKind::BlackWeir {
			[0x24433f, 0x536244, 0x275456]
		} else if matches!(kind, QuarterKind::PalmCourt | QuarterKind::LoomGate) {
			[0x337563, 0x6b965f, 0x296261]
		} else if kind == QuarterKind::Eclipse {
			[0xc54a2b, 0xec802a, 0xc22d27]
		} else {
			[0x439682, 0x317867, 0x4c9859]
		};
		for tree in &mut plants {
			let color = super::rgb(palette[tree.stable_id() as usize % 3]);
			for leaves in &mut tree.foliage {
				leaves.material = leaves.material.clone().with_palette([color]);
			}
		}
	}
	let catalog = AuthoredGroveCatalog::from_authored_plants(plants, &grove_gpu_owner_settings())?;
	Ok(TreeGrove(catalog.field))
}

/// Temple gardens mix orchard trees with a few taller shade trees.
/// Saplings stay small enough for roof terraces.
fn garden(roots: &[Vec3], count: usize, extent: &GroveExtent) -> Vec<AuthoredGrovePlant> {
	let cells: Vec<_> = roots
		.iter()
		.enumerate()
		.map(|(i, &p)| {
			let variant = if i % 5 == 2 {
				OrchardCell::PaleBloomStorybook
			} else {
				OrchardCell::FruitingStorybook
			};
			let scale = if i < count { 0.95 + (i % 4) as f32 * 0.18 } else { 0.6 };
			GroveCellVariant::new(variant, p, scale)
		})
		.collect();
	Orchard::from_placements(&cells, Default::default(), extent, WORLD_FOREST_TREE_VARIANTS)
		.gpu_authored_plants()
}

fn palms(
	kind: QuarterKind,
	roots: &[Vec3],
	count: usize,
	extent: &GroveExtent,
) -> Vec<AuthoredGrovePlant> {
	let (street, secondary) = roots.split_at(count);
	let exchange = matches!(kind, QuarterKind::Exchange | QuarterKind::Raincourt);
	let variant =
		if exchange { PalmShadeCell::ClusterDatePalm } else { PalmShadeCell::LowerWaialeaPalm };
	let positions = if exchange { street } else { roots };
	let cells: Vec<_> = positions.iter().map(|&p| GroveCellVariant::new(variant, p, 1.)).collect();
	let mut grove =
		PalmShade::from_placements(&cells, Default::default(), extent, WORLD_FOREST_TREE_VARIANTS);
	for (i, palm) in Arc::make_mut(&mut grove.plants).iter_mut().enumerate() {
		let h = palm.placement.scale.y;
		// Keep the rooftop palms shorter than the boulevard canopy.
		palm.placement.scale = Vec3::splat(if exchange {
			3. + h * 0.44
		} else if i < count {
			2.48 + h * 0.20 + ((i * 7) % 5) as f32 * 0.32
		} else {
			2.8 + h * 0.14
		});
	}
	let mut plants = grove.gpu_authored_plants();
	if exchange {
		// The outer berm has its own row of narrow evergreens.
		let cells: Vec<_> = secondary
			.iter()
			.map(|&p| GroveCellVariant::new(ConiferSaplingCell::NorthernSapling, p, 1.))
			.collect();
		let mut grove = ConiferSapling::from_placements(
			&cells,
			Default::default(),
			extent,
			WORLD_FOREST_TREE_VARIANTS,
		);
		for tree in Arc::make_mut(&mut grove.plants) {
			tree.placement.scale = Vec3::splat(tree.placement.scale.y + 4.);
		}
		plants.extend(grove.gpu_authored_plants());
	}
	plants
}

fn street_trees(roots: &[Vec3], count: usize, extent: &GroveExtent) -> Vec<AuthoredGrovePlant> {
	let placements: Vec<_> = roots
		.iter()
		.enumerate()
		.map(|(i, &position)| {
			let variant = if i < count && i % 3 == 0 {
				RollingOaksCell::RollingBraidOak
			} else {
				RollingOaksCell::RareRollingStorybook
			};
			GroveCellVariant::new(variant, position, 1.)
		})
		.collect();
	let mut grove = RollingOaks::from_placements(
		&placements,
		Default::default(),
		extent,
		WORLD_FOREST_TREE_VARIANTS,
	);
	// Retain varietal height variation within two nursery grades. Apply
	// the size before generating both the wood and its crown attachments.
	for (i, tree) in Arc::make_mut(&mut grove.plants).iter_mut().enumerate() {
		let fraction = ((tree.placement.scale.y - 5.) / 15.).clamp(0., 1.);
		let height = if i < count { 6.1 + 3.9 * fraction } else { 2.05 + 1.25 * fraction };
		tree.placement.scale = Vec3::splat(height);
	}
	let mut plants = grove.gpu_authored_plants();

	// Autumn colour on a few trees. Keep Chico bark, silhouettes and
	// all the other grove palettes intact.
	for tree in &mut plants {
		let color = match tree.stable_id() % 7 {
			0 => Color::srgb_u8(220, 109, 26),
			1 => Color::srgb_u8(235, 157, 34),
			2 => Color::srgb_u8(161, 57, 33),
			_ => continue,
		};
		for leaves in &mut tree.foliage {
			leaves.material = leaves.material.clone().with_palette([color]);
		}
	}
	plants
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn district_plantings_preserve_planter_order() -> std::result::Result<(), String> {
		use vegetation_groves::AuthoredSpecies::*;
		for (kind, species, secondary) in [
			(QuarterKind::Raincourt, DatePalm, NorthernConifer),
			(QuarterKind::Exchange, DatePalm, NorthernConifer),
			(QuarterKind::PalmCourt, WaialeaPalm, WaialeaPalm),
			(QuarterKind::LoomGate, WaialeaPalm, WaialeaPalm),
			(QuarterKind::BlackWeir, WaialeaPalm, WaialeaPalm),
			(QuarterKind::Halles, Storybook, Storybook),
			(QuarterKind::Bourse, Storybook, Storybook),
			(QuarterKind::IronHall, Storybook, Storybook),
			(QuarterKind::Fold, Storybook, Storybook),
			(QuarterKind::Choir, Storybook, Storybook),
			(QuarterKind::Sanctuary, Storybook, Storybook),
			(QuarterKind::Meridian, Storybook, Storybook),
			(QuarterKind::Eclipse, Storybook, Storybook),
		] {
			let q = Quarter::generate(kind, 73);
			let grove = grow(Transform::IDENTITY, kind, &q.trees, &q.saplings)?;
			assert!(!q.trees.is_empty());
			assert_eq!(grove.0.plants.len(), q.trees.len() + q.saplings.len());
			for (i, root) in q.trees.iter().chain(&q.saplings).enumerate() {
				let tree = &grove.0.plants[i];
				let expected = if i < q.trees.len() { species } else { secondary };
				assert_eq!(tree.species, expected as u32 as f32);
				assert_eq!(tree.root, *root);
				assert!(tree.branch_count > 0 && tree.leaf_count > 0);
			}
		}
		Ok(())
	}

	#[test]
	fn grove_keeps_rotated_and_raised_planter_roots() -> std::result::Result<(), String> {
		let pose =
			Transform::from_xyz(21618., 57., 20762.).with_rotation(Quat::from_rotation_y(-2.41));
		let positions = [Vec3::new(12., 4., -15.), Vec3::new(-2., 0.42, 5.)];
		let grove = grow(pose, QuarterKind::OldCity, &positions[..1], &positions[1..])?;
		assert_eq!(grove.0.plants.len(), 2);
		for (plant, position) in grove.0.plants.iter().zip(positions) {
			assert_eq!(plant.root, pose.transform_point(position));
			assert!(plant.branch_count > 0 && plant.leaf_count > 0);
		}
		assert!(grove.0.plants[0].height_m > grove.0.plants[1].height_m);
		Ok(())
	}
}
