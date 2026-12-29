//! Collision-bearing root aprons. These are bounded structural edges, not
//! decorative twigs. The caller uses the same edges for wood and stick physics.

use bevy_math::Vec3;
use vegetation_components::{Placement, WoodBranch};

use super::AuthoredSpecies;

/// A collar and paired root edges, plus at most two three-edge banyan props.
pub(super) fn apron(
	species: AuthoredSpecies,
	seed: u32,
	wood: &[WoodBranch],
	placement: Placement,
) -> Vec<WoodBranch> {
	let (count, flare, reach, rise) = match species {
		AuthoredSpecies::HonuBanyan | AuthoredSpecies::SopesBanyan => (8, 1.55, 5.4, 1.8),
		AuthoredSpecies::BraidOak | AuthoredSpecies::RorysHeadTrained => (6, 1.45, 4.2, 1.6),
		AuthoredSpecies::FriendsConifer
		| AuthoredSpecies::NorthernConifer
		| AuthoredSpecies::LiamsConifer
		| AuthoredSpecies::TemperateConifer => (5, 1.24, 3.2, 1.1),
		AuthoredSpecies::WaialeaPalm | AuthoredSpecies::DatePalm => (4, 1.14, 2.3, 0.85),
		AuthoredSpecies::Storybook
		| AuthoredSpecies::JungleStorybook
		| AuthoredSpecies::VaseTree => (5, 1.35, 3.7, 1.35),
		_ => return Vec::new(),
	};
	let root = placement.translation;
	let up = (placement.rotation() * Vec3::Y).normalize_or(Vec3::Y);
	let x = (placement.rotation() * Vec3::X).normalize_or(Vec3::X);
	let z = x.cross(up).normalize_or(Vec3::Z);
	let height = wood.iter().map(|edge| (edge.end - root).dot(up)).fold(0.0_f32, f32::max);
	if height < 2.5 {
		return Vec::new();
	}
	// Only basal source wood determines girth; an enormous canopy arm must not
	// produce an enormous ground apron on a slim trunk.
	let radius = wood
		.iter()
		.filter(|edge| {
			let delta = edge.start - root;
			edge.start_radius >= 0.12
				&& delta.dot(up).abs() <= height * 0.12
				&& (delta - up * delta.dot(up)).length() <= height * 0.08
		})
		.min_by(|a, b| {
			a.start
				.distance_squared(root)
				.total_cmp(&b.start.distance_squared(root))
				.then_with(|| b.start_radius.total_cmp(&a.start_radius))
		})
		.map(|edge| edge.start_radius)
		.unwrap_or(0.0);
	if !radius.is_finite() || radius < 0.12 {
		return Vec::new();
	}
	let Some(first_id) = wood.iter().map(|edge| edge.id).max().and_then(|id| id.checked_add(1))
	else {
		return Vec::new();
	};
	if first_id.checked_add(1 + count * 2).is_none() {
		return Vec::new();
	}
	let collar_height = (radius * rise).min(height * 0.08);
	let collar_top = root + up * collar_height;
	let mut result = vec![WoodBranch {
		id: first_id,
		parent: None,
		start: root - up * radius * 0.65,
		end: collar_top,
		start_radius: radius * flare,
		end_radius: radius * 0.82,
	}];
	let phase =
		(seed.wrapping_mul(0x9e37_79b9) as f64 / u32::MAX as f64) as f32 * std::f32::consts::TAU;
	for index in 0..count {
		let variation = ((seed ^ index.wrapping_mul(0x85eb_ca6b)).wrapping_mul(0xc2b2_ae35) >> 8)
			as f32 / 16_777_215.0;
		let angle =
			phase + std::f32::consts::TAU * (index as f32 + 0.18 * variation) / count as f32;
		let direction = x * angle.cos() + z * angle.sin();
		let length = (radius * reach * (0.82 + 0.30 * variation)).min(height * 0.16);
		let knee = root + direction * length * 0.44 + up * collar_height * 0.13;
		// No terrain sampler is available here. Bury toes deeply below the local
		// root plane, including sloping placements; never terminate on its surface.
		let toe = root + direction * length - up * (length * 0.72 + radius * 0.2);
		let id = first_id + 1 + index * 2;
		result.push(WoodBranch {
			id,
			parent: Some(first_id),
			start: collar_top,
			end: knee,
			start_radius: radius * 0.62,
			end_radius: radius * 0.32,
		});
		result.push(WoodBranch {
			id: id + 1,
			parent: Some(id),
			start: knee,
			end: toe,
			start_radius: radius * 0.32,
			end_radius: radius * 0.055,
		});
	}
	if matches!(species, AuthoredSpecies::HonuBanyan | AuthoredSpecies::SopesBanyan) {
		// Brace two mature limbs on opposite sides. Keep the buttress under
		// the joint even if the whole tree has a tilted placement.
		let radial = x * phase.cos() + z * phase.sin();
		for side in [radial, -radial] {
			let support = wood
				.iter()
				.filter(|edge| {
					let offset = edge.end - root;
					let level = offset.dot(up) / height;
					(0.22..0.83).contains(&level) && offset.dot(side) > height * 0.12
				})
				.max_by(|a, b| a.end_radius.total_cmp(&b.end_radius));
			let Some(limb) = support else { continue };
			let Some(id) = first_id.checked_add(result.len() as u32) else { break };
			if id > u32::MAX - 3 {
				break;
			}
			let girth = limb.end_radius.min(radius * 0.54);
			if girth < 0.12 {
				continue;
			}
			let drop = (limb.end - root).dot(up);
			let curve = side * (drop * 0.055);
			let foot = limb.end - up * (drop + girth) + curve;
			let mut point = limb.end;
			let mut parent = limb.id;
			let mut width = girth;
			for (index, (end, end_radius)) in [
				(limb.end - up * drop * 0.26 - curve, girth * 0.68),
				(foot + up * drop * 0.16 - curve * 0.52, girth * 0.74),
				(foot, girth * 1.36),
			]
			.into_iter()
			.enumerate()
			{
				let child = id + index as u32;
				result.push(WoodBranch {
					id: child,
					parent: Some(parent),
					start: point,
					end,
					start_radius: width,
					end_radius,
				});
				parent = child;
				point = end;
				width = end_radius;
			}
		}
	}
	result
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy_math::Quat;

	fn trunk(placement: Placement) -> Vec<WoodBranch> {
		vec![WoodBranch {
			id: 7,
			parent: None,
			start: Vec3::ZERO,
			end: Vec3::Y * 50.0,
			start_radius: 2.0,
			end_radius: 1.0,
		}
		.transformed(placement)]
	}

	#[test]
	fn banyan_props_connect_to_mature_limb_endpoints() {
		let mut wood = trunk(Placement::IDENTITY);
		for (index, side) in [1.0, -1.0].into_iter().enumerate() {
			wood.push(WoodBranch {
				id: 8 + index as u32,
				parent: Some(7),
				start: wood[0].end,
				end: Vec3::new(side * 15.0, 30.0, 0.0),
				start_radius: 1.0,
				end_radius: 0.7,
			});
		}
		let extra = apron(AuthoredSpecies::SopesBanyan, 0, &wood, Placement::IDENTITY);
		assert_eq!(extra.len(), 23);
		for (limb, prop) in wood[1..].iter().zip(extra[17..].chunks_exact(3)) {
			assert_eq!(prop[0].parent, Some(limb.id));
			assert_eq!(prop[0].start, limb.end);
			assert!(prop[2].end.y < 0.0);
			assert!(prop.windows(2).all(|pair| pair[0].end == pair[1].start));
		}
	}

	#[test]
	fn species_profiles_are_bounded_connected_and_buried_on_slopes() -> anyhow::Result<()> {
		let placement = Placement::new(Vec3::new(12.0, 9.0, -4.0), 0.0)
			.with_rotation(Quat::from_rotation_z(0.43));
		let up = placement.rotation() * Vec3::Y;
		let wood = trunk(placement);
		for (species, count) in [
			(AuthoredSpecies::HonuBanyan, 17),
			(AuthoredSpecies::BraidOak, 13),
			(AuthoredSpecies::TemperateConifer, 11),
			(AuthoredSpecies::DatePalm, 9),
		] {
			let extra = apron(species, 13, &wood, placement);
			assert_eq!(extra.len(), count);
			assert_eq!(extra, apron(species, 13, &wood, placement));
			for edge in &extra {
				assert!(edge.start.is_finite() && edge.end.is_finite());
				assert!(edge.start_radius >= edge.end_radius && edge.end_radius > 0.0);
				if let Some(parent) = edge.parent {
					let parent = extra
						.iter()
						.find(|candidate| candidate.id == parent)
						.ok_or_else(|| anyhow::anyhow!("root parent missing"))?;
					assert_eq!(parent.end, edge.start);
				}
			}
			for toe in extra.iter().skip(2).step_by(2) {
				assert!((toe.end - placement.translation).dot(up) < -toe.end_radius);
			}
		}
		assert!(apron(AuthoredSpecies::PalmBush, 13, &wood, placement).is_empty());
		Ok(())
	}
}
