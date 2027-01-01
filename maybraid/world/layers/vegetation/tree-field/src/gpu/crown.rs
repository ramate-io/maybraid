//! The three crown draws share one compacted list and index buffer per band.
//! Slot offsets mirror finalize.wesl. A diagnostic omission must apply to both
//! passes, including when just one of the two ranges survives.
use vegetation_grass_field::GroveDrawMask;
use vegetation_shaders::wesl::tuft::{crown_sectors, tuft_vertex_count};

pub const BODY: usize = 6;
pub const FRINGE: usize = 9;
const FULL: usize = 12;

pub fn visible(mask: &GroveDrawMask) -> Option<usize> {
	match (mask.body, mask.fringe) {
		(true, true) => None,
		(true, false) => Some(FRINGE),
		(false, true) => Some(BODY),
		(false, false) => Some(FULL),
	}
}

// Reuse identical procedural vertices in tuft.wesl. Unlike the heterogeneous
// leaf template, no padding, unused triangles or duplicate poles are needed.
pub fn indices(lod: u32) -> Vec<u32> {
	let sectors = crown_sectors(lod);
	let count = tuft_vertex_count(lod);
	let mut result = Vec::with_capacity(count as usize);
	for sector in 0..sectors {
		let a = sector * 12;
		let b = ((sector + 1) % sectors) * 12;
		let (lo, next_lo, hi, next_hi) = (a + 1, b + 1, a + 5, b + 5);
		result.extend([0, lo, next_lo, next_lo, lo, hi, next_lo, hi, next_hi, next_hi, hi, 11]);
	}
	let fan: &[u32] =
		if lod == 0 { &[0, 1, 2, 0, 2, 5, 0, 5, 8, 0, 8, 1] } else { &[0, 1, 2, 0, 2, 5] };
	for base in (sectors * 12..count).step_by(fan.len()) {
		result.extend(fan.iter().map(|offset| base + offset));
	}
	result
}

#[cfg(test)]
mod tests {
	use super::*;
	use vegetation_shaders::wesl::tuft::crown_surface;

	#[test]
	fn indices_preserve_every_triangle_and_attribute() {
		for lod in 0..3 {
			let mesh = indices(lod);
			assert_eq!(mesh.len(), tuft_vertex_count(lod) as usize);
			for (i, index) in mesh.into_iter().enumerate() {
				assert!(index < tuft_vertex_count(lod));
				for flat in [false, true] {
					assert_eq!(
						crown_surface(71, flat, lod, i as u32, 0.84, 0.80),
						crown_surface(71, flat, lod, index, 0.84, 0.80)
					);
				}
			}
		}
	}

	#[test]
	fn indexed_full_size_crowns_preserve_the_original_surface_and_fit_the_template() {
		use crate::layout::WoodLod;
		use crate::template::{LeafTemplate, WoodTemplate};
		use vegetation_shaders::wesl::tuft::tuft_vertex;

		for lod in 0..3 {
			let template = LeafTemplate::for_lod(WoodLod::from_bucket(lod).unwrap());
			let base = template.index_count() + 12;
			let slots = template.draw_vertices(true).len() / WoodTemplate::VERTEX_STRIDE as usize;
			for (i, index) in indices(lod).into_iter().enumerate() {
				assert!(((base + index) as usize) < slots);
				for seed in [0, 71, u32::MAX] {
					for flat in [false, true] {
						assert_eq!(
							tuft_vertex(seed, flat, lod, i as u32),
							tuft_vertex(seed, flat, lod, index)
						);
					}
				}
			}
		}
	}

	#[test]
	fn visible_matches_depth_ranges() {
		for (body, fringe, expected) in [
			(false, false, Some(FULL)),
			(false, true, Some(BODY)),
			(true, false, Some(FRINGE)),
			(true, true, None),
		] {
			assert_eq!(visible(&GroveDrawMask { body, fringe, ..Default::default() }), expected);
		}
	}
}
