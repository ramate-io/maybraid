//! Sediment shelves and a submerged trough, sampled after reach resolution.

use crate::basin::{BasinLakeGrade, BasinPlan};
use bevy_math::Vec2;
use procedural_common::Bounds2;
use terrain_stamps::PolylineCrossSection;

const INLETS_TO_SCAN: usize = 6;
const MAX_SHELVES: usize = 3;
const SAME_BAY_COSINE: f32 = 0.75;
const SHORE_SEARCH_LENGTH: f32 = 12_000.0;
const SHORE_SAMPLES: usize = 16;
const BISECTIONS: usize = 6;
const MOUTH_DEPTH: f32 = 4.0;
const MOUTH_INSET: f32 = 80.0;
const CATCHMENT_SCALE: f32 = 100_000_000.0;
const MIN_SHELF_RUN: f32 = 350.0;
const SHELF_LENGTH: f32 = 950.0;
const SHELF_EXTENSION: f32 = 850.0;
const STARVED_HEAD_DEPTH: f32 = 5.0;
const FULL_HEAD_RISE: f32 = 3.0;
const FULL_FAN_LOAD: f32 = 0.55;
const SHELF_DEPTH: f32 = 8.0;
const SMALL_INLET_EXTRA_DEPTH: f32 = 10.0;
const SHELF_HALF_WIDTH: Vec2 = Vec2::new(300.0, 620.0);
const SHELF_WIDTH_RATIO: f32 = 3.2;
const FAN_MOUTH_RATIO: f32 = 0.45;
const SHELF_FALLOFF: f32 = 420.0;
const SHELF_RELIEF: Vec2 = Vec2::new(-8.0, 6.0);
const TROUGH_RELIEF: Vec2 = Vec2::new(-35.0, 35.0);
const TROUGH_WET_TRANSITION: f32 = 20.0;
const NODE_BLEND: f32 = 120.0;
const RETAINED_RELIEF: f32 = 0.5;
const TROUGH_FRACTION: f32 = 0.6;
const TROUGH_DEPTH: f32 = 240.0;
const TROUGH_HALF_WIDTH: f32 = 180.0;
const TROUGH_FALLOFF: f32 = 520.0;

/// Sloping sediment fan or deeper trough tied to the drainage graph.
#[derive(Debug, Clone)]
pub struct BasinBedFeature {
	pub path: Vec<Vec2>,
	pub reference: Vec<f32>,
	/// Elevation at the mouth, grading to `level` at the submerged toe.
	pub head_level: f32,
	pub level: f32,
	pub water_level: f32,
	pub half_width: f32,
	pub falloff: f32,
	pub shelf: bool,
}

impl BasinBedFeature {
	pub fn bounds(&self) -> Bounds2 {
		let pad = Vec2::splat(self.half_width + self.falloff);
		Bounds2 {
			min: self.path.iter().copied().fold(Vec2::splat(f32::INFINITY), Vec2::min) - pad,
			max: self.path.iter().copied().fold(Vec2::splat(f32::NEG_INFINITY), Vec2::max) + pad,
		}
	}

	pub fn modulation(&self) -> terrain_stamps::RegionPolylineGradingModulation {
		let mut m = terrain_stamps::RegionPolylineGradingModulation::new(
			terrain_stamps::Region2D::Polyline(terrain_stamps::PolylineRegion::new(
				self.path.clone(),
				self.half_width,
			)),
			self.path.clone(),
			vec![self.level; self.path.len()],
			0.0,
			self.falloff,
		)
		.with_node_blend(NODE_BLEND)
		.with_retained_relief(
			self.reference.clone(),
			RETAINED_RELIEF,
			if self.shelf { SHELF_RELIEF } else { TROUGH_RELIEF },
		);
		if self.shelf {
			// A fan spreads from the confined mouth into standing water.
			// Use distance along the inlet so a dense bend cannot bias it.
			let length: f32 = self.path.windows(2).map(|p| p[0].distance(p[1])).sum();
			let mut distance = 0.0;
			let sections: Vec<_> = self
				.path
				.iter()
				.enumerate()
				.map(|(i, &p)| {
					if i > 0 {
						distance += p.distance(self.path[i - 1]);
					}
					let t = distance / length.max(f32::EPSILON);
					m.levels[i] = self.head_level + t * (self.level - self.head_level);
					let width = self.half_width * (FAN_MOUTH_RATIO + t * (1.0 - FAN_MOUTH_RATIO));
					PolylineCrossSection::symmetric(width, 0.0)
				})
				.collect();
			m.with_cross_sections(self.half_width, &sections).raise_only()
		} else {
			// Bathymetry can deepen existing water, not erase an emergent ridge.
			// Protected hydro necks remain the sole deliberate dry crossing.
			m.depression_only().below_water_only(self.water_level, TROUGH_WET_TRANSITION)
		}
	}
}

impl BasinPlan {
	pub(in crate::basin) fn author_lake_bed(
		&self,
		grade: &mut BasinLakeGrade,
		group: u64,
		water: f32,
		height: &impl Fn(Vec2) -> f32,
	) {
		fn at(path: &[Vec2], distance: f32) -> Vec2 {
			let mut remaining = distance.max(0.0);
			for edge in path.windows(2) {
				let length = edge[0].distance(edge[1]);
				if remaining <= length {
					return edge[0].lerp(edge[1], remaining / length.max(f32::EPSILON));
				}
				remaining -= length;
			}
			path.last().copied().unwrap_or(Vec2::ZERO)
		}
		let base = grade.modulation(&self.points);
		let bed_at = |p: Vec2| base.modify_elevation(height(p), p.x, p.y);
		let mut inlets: Vec<_> = self
			.reaches
			.iter()
			.filter(|r| {
				self.points.iter().any(|p| p.key == r.to && p.lake_group == Some(group))
					&& self.points.iter().any(|p| p.key == r.from && p.lake_group != Some(group))
			})
			.collect();
		inlets.sort_by(|a, b| {
			b.contributing_area.total_cmp(&a.contributing_area).then(a.key.cmp(&b.key))
		});
		let mut directions: Vec<Vec2> = Vec::new();
		for reach in inlets.into_iter().take(INLETS_TO_SCAN) {
			if directions.len() == MAX_SHELVES {
				break;
			}
			let direction = (reach.path[0] - grade.center).normalize_or_zero();
			if directions.iter().any(|d| d.dot(direction) > SAME_BAY_COSINE) {
				continue;
			}
			let length: f32 = reach.path.windows(2).map(|p| p[0].distance(p[1])).sum();
			let start = (length - SHORE_SEARCH_LENGTH.max(length * 0.75)).max(0.0);
			let mut previous = start;
			let mut mouth = None;
			// Locate the actual terrain-contour shore on this inlet, not the
			// boundary of an invisible hydraulic ellipse. Fixed work, no retries.
			for i in 0..=SHORE_SAMPLES {
				let distance = start + (length - start) * i as f32 / SHORE_SAMPLES as f32;
				if bed_at(at(&reach.path, distance)) < water - MOUTH_DEPTH {
					let mut dry = previous;
					let mut wet = distance;
					for _ in 0..BISECTIONS {
						let mid = (dry + wet) * 0.5;
						if bed_at(at(&reach.path, mid)) < water - MOUTH_DEPTH {
							wet = mid;
						} else {
							dry = mid;
						}
					}
					mouth = Some(wet + MOUTH_INSET);
					break;
				}
				previous = distance;
			}
			let Some(start) = mouth else {
				continue;
			};
			let discharge = reach.contributing_area / (reach.contributing_area + CATCHMENT_SCALE);
			let deposition = discharge * (0.4 + 0.6 * reach.sediment);
			let end = (start + SHELF_LENGTH + deposition * SHELF_EXTENSION).min(length);
			if end - start < MIN_SHELF_RUN {
				continue;
			}
			let mut path = vec![at(&reach.path, start)];
			let mut distance = 0.0;
			for edge in reach.path.windows(2) {
				distance += edge[0].distance(edge[1]);
				if distance > start && distance < end {
					path.push(edge[1]);
				}
			}
			path.push(at(&reach.path, end));
			let shelf = BasinBedFeature {
				reference: path.iter().map(|&p| bed_at(p)).collect(),
				path,
				head_level: water - STARVED_HEAD_DEPTH
					+ (FULL_HEAD_RISE + STARVED_HEAD_DEPTH) * (deposition / FULL_FAN_LOAD).min(1.0),
				level: water - SHELF_DEPTH - SMALL_INLET_EXTRA_DEPTH * (1.0 - discharge),
				water_level: water,
				half_width: (reach.channel_half_width
					* SHELF_WIDTH_RATIO
					* (0.8 + 0.6 * reach.sediment))
					.clamp(SHELF_HALF_WIDTH.x, SHELF_HALF_WIDTH.y),
				falloff: SHELF_FALLOFF,
				shelf: true,
			};
			let b = shelf.bounds();
			if self.bounds.contains(b.min) && self.bounds.contains(b.max) {
				grade.bed_features.push(shelf);
				directions.push(direction);
			}
		}
		// Follow the protected channels toward both major arms. Confine
		// extra scour to submerged terrain, leaving emergent ridges intact.
		let arm = |slot: u64| {
			self.points
				.iter()
				.find(|p| p.lake_group == Some(group) && p.key.0 == group + slot)
		};
		let (Some(a), Some(b)) = (arm(1), arm(2)) else { return };
		let path = vec![
			grade.center.lerp(a.position, TROUGH_FRACTION),
			grade.center,
			grade.center.lerp(b.position, TROUGH_FRACTION),
		];
		grade.bed_features.push(BasinBedFeature {
			reference: path.iter().map(|&p| bed_at(p)).collect(),
			path,
			head_level: water - TROUGH_DEPTH,
			level: water - TROUGH_DEPTH,
			water_level: water,
			half_width: TROUGH_HALF_WIDTH,
			falloff: TROUGH_FALLOFF,
			shelf: false,
		});
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn sediment_fan_widens_downstream_and_preserves_a_ridge() {
		let feature = BasinBedFeature {
			path: vec![Vec2::ZERO, Vec2::X * 1000.0],
			reference: vec![-100.0; 2],
			head_level: 2.0,
			level: -12.0,
			water_level: 0.0,
			half_width: 500.0,
			falloff: 200.0,
			shelf: true,
		};
		let fan = feature.modulation();
		let mouth = fan.modify_elevation(-100.0, 0.0, 450.0);
		let tip = fan.modify_elevation(-100.0, 1000.0, 450.0);
		assert_eq!(mouth, -100.0);
		assert_eq!(fan.modify_elevation(-100.0, 0.0, 0.0), feature.head_level);
		assert_eq!(fan.modify_elevation(-100.0, 500.0, 0.0), -5.0);
		assert_eq!(tip, feature.level);
		assert_eq!(fan.modify_elevation(40.0, 1000.0, 450.0), 40.0);
	}
}
