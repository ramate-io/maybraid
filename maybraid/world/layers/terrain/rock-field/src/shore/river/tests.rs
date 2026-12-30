use super::*;
use crate::Surface;
use bevy::prelude::Vec3Swizzles;
use terrain_watersheds::{nodes_from_polyline, HydroComplex, HydroParams};

fn channel(z: f32, key: u64) -> WaterFill {
	let path = [Vec2::new(-200., z), Vec2::new(400., z)];
	let mut nodes =
		nodes_from_polyline(&path, &[-7., -7.], 43., 6., &HydroParams::default(), 0., None);
	HydroNode::apply_river_sections(&mut nodes, &path, 1e6, Vec2::ZERO, 23);
	HydroNode::apply_river_topology(&mut nodes, key, 1, 2);
	HydroComplex::new(nodes[0].correction_index_bounds(), 23)
		.with_hydro(nodes)
		.water_fill()
}

fn empty() -> Patch {
	Patch { owner: (0, 0), blocks: Vec::new(), dunes: None, overflow: 0 }
}

#[test]
fn follows_deposits_instead_of_the_nominal_rim() -> Result<(), Pending> {
	let river = channel(48., 5);
	let sample = |p: Vec2| {
		let wet = (p.y - 48.).abs() < 18.;
		Ok(Surface { bed: if wet { -12. } else { -6.9 }, water: wet.then_some(-7.) })
	};
	let mut broken_banks = 0;
	let mut profiles = std::collections::HashSet::new();
	for world in 0..8 {
		let mut patch = empty();
		dress_banks(&mut patch, world, [&river].into_iter(), sample)?;
		let mut repeated = empty();
		dress_banks(&mut repeated, world, [&river, &river].into_iter(), sample)?;
		assert_eq!(patch, repeated);
		assert_eq!(patch.overflow, 0);
		let mut sides = [Vec::new(), Vec::new()];
		for b in patch.blocks {
			let p = b.center.xz();
			assert_eq!(owner(p), patch.owner);
			assert_eq!(b.water_level, Some(-7.));
			assert_eq!(b.support, -6.9);
			assert!((18.0..22.).contains(&(p.y - 48.).abs()));
			assert!(b.yaw.sin().abs() < 0.13);
			assert!((p.y - 48.).abs() > 12. + b.half.length());
			sides[usize::from(p.y > 48.)].push(p.x);
			profiles.insert(b.id.recipe);
		}
		for mut xs in sides {
			assert!(!xs.is_empty());
			xs.sort_unstable_by(f32::total_cmp);
			if xs.windows(2).any(|pair| pair[1] - pair[0] > 24.) {
				broken_banks += 1;
			}
		}
	}
	assert!(broken_banks >= 4, "expected gaps over three survey steps between clusters");
	assert_eq!(profiles, std::collections::HashSet::from([Recipe::Shelf, Recipe::Shore]));
	Ok(())
}

#[test]
fn no_phantom_banks_or_confluence_rocks() -> Result<(), Pending> {
	let river = channel(48., 5);
	let junction = channel(48., 6);
	let mut patch = empty();
	for water in [Some(-7.), None] {
		dress_banks(&mut patch, 42, [&river].into_iter(), |_| {
			Ok(Surface { bed: if water.is_some() { -10. } else { -6. }, water })
		})?;
	}
	dress_banks(&mut patch, 42, [&river, &junction].into_iter(), |_| {
		panic!("overlapping reaches should not need a terrain probe")
	})?;
	assert_eq!(patch, empty());
	assert_eq!(
		dress_banks(&mut patch, 42, [&river].into_iter(), |_| Err(Pending::Busy)),
		Err(Pending::Busy)
	);
	Ok(())
}
