//! A formation shares a strike, a dominant mass and a bed of stone.
//! Only the gross pieces become colliders. Detail stays in the GPU slots.
use crate::recipe::{rand, Site};
use crate::{origin, owner, FeatureId, Owner, Recipe, SIDE};
use bevy::prelude::*;
use vegetation_shaders::wesl::hash::value_noise_2;

/// Sample lithology in metres, independently of the streaming grid. Outcrops
/// use one sample at their centre. Loose stones pick up local variations.
pub(crate) fn lithology(world: u32, point: Vec2) -> f32 {
	let offset = Vec2::new(rand(world, 34), rand(world, 35)) * 512.;
	let field = value_noise_2(point / 208. + offset);
	let vein = value_noise_2(point / 57. - offset);
	(0.5 + 1.55 * (field - 0.5) + 0.35 * (vein - 0.5)).clamp(0., 1.)
}

pub(crate) fn outcrop(world: u32, cell: Owner) -> impl Iterator<Item = Site> {
	// Preserve the old crag lottery and its centre even when the profile changes.
	let anchor = FeatureId { world, owner: cell, recipe: Recipe::Crag, candidate: 0 };
	let seed = anchor.seed();
	let yaw = rand(seed, 3) * std::f32::consts::TAU;
	let axis = Vec2::from_angle(yaw);
	let mid = origin(cell) + (0.34 + Vec2::new(rand(seed, 4), rand(seed, 5)) * 0.32) * SIDE;

	let dip = (rand(seed, 6) - 0.5) * 0.32;
	let profile = rand(seed, 17);
	// A long broken spine needs room for both tips in this owner.
	let spine = profile >= 0.76 && rand(seed, 18) < 0.25;
	let mid = if spine { mid.lerp(origin(cell) + SIDE * 0.5, 0.75) } else { mid };
	let tone = lithology(world, mid);
	let (recipe, count) = if profile < 0.30 {
		(Recipe::Fin, 7)
	} else if profile < 0.57 {
		(Recipe::Shelf, 9)
	} else if profile < 0.76 {
		(Recipe::Tor, 6)
	} else {
		(Recipe::Crag, if spine { 17 } else { 11 })
	};
	let stations = if rand(seed, 2) < 0.32 { count } else { 0 };
	(0..stations).filter_map(move |i| {
		let id = FeatureId { recipe, candidate: i, ..anchor };
		let k = id.seed();
		let t = 2. * i as f32 / (count - 1) as f32 - 1.;
		let jitter = |lane| rand(k, lane) - 0.5;
		let size = 0.8 + rand(k, 8) * 0.38;
		let (offset, half, turn, lean) = match recipe {
			// Parallel fins of unequal height, with a leaning lead blade.
			Recipe::Fin => {
				let height = 2. + 6.8 * (1. - (t + 0.22).abs()).max(0.);
				(
					Vec2::new(t * 15. + jitter(12) * 1.9, 5. * jitter(9)),
					Vec3::new(1.6 + rand(k, 11), height, 2.4 + rand(k, 12)),
					0.28 * t,
					0.19 + 0.12 * jitter(10),
				)
			}
			// A broken lower ledge follows the curve of a taller backing wall.
			Recipe::Shelf => {
				if (i == 5 || i == 7) && rand(k, 7) < 0.46 {
					return None;
				}
				let ledge = i >= 4;
				let u = i as f32 - if ledge { 6. } else { 1.5 };
				let along = 7.3 * u + jitter(9) * 3.;
				let across = (if ledge { 4.2 } else { -2.4 }) + u * u * 0.85 + jitter(10) * 2.;
				let height =
					(if ledge { 1.15 } else { 3.55 }) * (1. - 0.25 * u.abs()) + rand(k, 12) * 0.65;
				(
					Vec2::new(along, across),
					Vec3::new(4.4 + 1.8 * rand(k, 11), height, 2.4 + 1.6 * rand(k, 14)),
					u * 0.19 + 0.25 * jitter(15),
					dip * 0.55 + 0.08 * jitter(11),
				)
			}
			// A large, weathered core and progressively smaller satellites.
			Recipe::Tor => {
				let radius = if i == 0 { 0. } else { 5. + rand(k, 9) * 3. };
				let r = if i == 0 { 5.3 } else { 3.2 - 0.42 * i as f32 };
				(
					Vec2::from_angle(i as f32 * 2.4) * radius,
					Vec3::new(1.05, 1.24, 0.87) * r,
					i as f32,
					dip,
				)
			}
			_ => {
				if rand(k, 7) < 0.16 {
					return None;
				}
				(
					Vec2::new(
						t * (if spine { 40. } else { 24. }) + rand(k, 9),
						5. * t * t + 7. * jitter(10),
					),
					Vec3::new(3.6, 2.6 + rand(k, 11) * 3.2, 3.1 + rand(k, 12) * 2.)
						* (1. - 0.67 * t.abs()),
					t * 0.32,
					dip + 0.31 * jitter(14),
				)
			}
		};
		let point = mid + axis.rotate(offset);
		(owner(point) == cell).then_some(Site {
			id,
			point,
			half: half * size,
			yaw: yaw + turn + 0.26 * jitter(13),
			dip: lean,
			tone,
		})
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::collections::HashSet;

	#[test]
	fn formations_fit_the_owner_and_share_one_bed() {
		let mut profiles = HashSet::new();
		let mut colors = HashSet::new();
		for x in -12..12 {
			for z in -12..12 {
				let cell = (x, z);
				let mut tone = None;
				for site in outcrop(42, cell) {
					assert_eq!(owner(site.point), cell);
					assert_eq!(site.id.owner, cell);
					assert!(site.half.min_element() > 0.);
					// Ground::gather includes 10 m of support, queries allow 12 m.
					assert!(site.half.xz().length() * 0.72 < 10.);
					assert!(site.half.length() < 12.);
					assert!((0.0..=1.0).contains(&site.tone));
					assert_eq!(site.tone, *tone.get_or_insert(site.tone));
					profiles.insert(site.id.recipe);
					colors.insert((site.tone * 4.).round() as u32);
				}
			}
		}
		assert_eq!(
			profiles,
			HashSet::from([Recipe::Crag, Recipe::Shelf, Recipe::Tor, Recipe::Fin])
		);
		assert_eq!(colors.len(), 5);
	}

	#[test]
	fn mineral_field_is_continuous_across_streaming_boundaries() {
		for x in -3..=3 {
			let p = Vec2::new(x as f32 * SIDE, -1.7 * SIDE);
			let a = lithology(35, p - Vec2::X * 0.01);
			let b = lithology(35, p + Vec2::X * 0.01);
			assert!((a - b).abs() < 0.001);
		}
	}
}
