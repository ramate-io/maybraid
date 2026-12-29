//! Lake-margin detail after hydro corrections. Placement reads hydraulic
//! primitives, never the result of the height modulation it is defining.
use bevy::{prelude::*, shape::Aabb3d};
use terrain_watersheds::{HydroComplex, HydroElevation, HydroFootprint};

#[derive(Clone, Copy, Debug)]
pub enum CoastPolicy {
	Natural,
	/// A survey station and an offshore direction, for a reproducible fixture.
	Survey {
		station: Vec2,
		axis: Vec2,
	},
}

/// Use one switch for the shoreline elevation and its structural rocks.
pub fn rocks_enabled() -> bool {
 !matches!(std::env::var("MAYBRAID_ROCKS").as_deref(), Ok("off" | "0" | "false"))
}

impl CoastPolicy {
	pub fn from_env() -> Option<Self> {
		if !rocks_enabled() {
			return None;
		}
		let Ok(spec) = std::env::var("MAYBRAID_ROCK_SHORE") else { return Some(Self::Natural) };
		let values = spec.split(',').map(str::parse::<f32>).collect::<Result<Vec<_>, _>>().ok()?;
		let &[x, z, dx, dz] = values.as_slice() else { return None };
		let station = Vec2::new(x, z);
		let axis = Vec2::new(dx, dz).try_normalize()?;
		station.is_finite().then_some(Self::Survey { station, axis })
	}

	pub fn overlapping(self, bounds: Aabb3d, hydro: &HydroComplex) -> Vec<ShoreSpine> {
		let mut out = Vec::new();
		for node in &hydro.hydrology {
			let primitive = &node.primitive;
			let (HydroFootprint::Ellipse(e), HydroElevation::Radial(bowl)) =
				(&primitive.footprint, &primitive.elevation)
			else {
				continue;
			};
			if e.radii.min_element() < 180.0 {
				continue;
			}
			let (station, axis) = match self {
				Self::Natural => {
					// One sector on a large lake, independent of terrain tiling.
					let axis = Vec2::from_angle(e.rotation);
					(e.center - axis * e.radii.x, axis)
				}
				Self::Survey { station, axis } => {
					if e.sdf(station + axis * 44.) > 0. {
						continue;
					}
					(station, axis)
				}
			};
			let spine = ShoreSpine { station, axis, level: bowl.surface };
			if !spine.overlaps(bounds) || out.contains(&spine) {
				continue;
			}
			// Reject the entire spine near a reach, including its mouth and
			// an extra margin for the dressing that protrudes from the bulk.
			if hydro.hydrology.iter().any(|other| {
				matches!(other.primitive.footprint, HydroFootprint::Reach(_))
					&& (-4..=7).any(|i| other.primitive.phi(spine.point(i as f32 * 8.)) < 32.)
			}) {
				continue;
			}
			out.push(spine);
		}
		out
	}
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShoreSpine {
	pub station: Vec2,
	pub axis: Vec2,
	pub level: f32,
}
impl ShoreSpine {
	pub fn point(&self, t: f32) -> Vec2 {
		self.station + self.axis * t + self.axis.perp() * (4.0 * (t / 17.).sin())
	}
	pub fn overlaps(&self, bounds: Aabb3d) -> bool {
		let a = self.point(-32.);
		let b = self.point(60.);
		(a.min(b) - 24.).cmple(bounds.max.xz()).all()
			&& (a.max(b) + 24.).cmpge(bounds.min.xz()).all()
	}
	/// Two finite, smoothly feathered lobes. The 14 m gap is reserved even
	/// where a wave or shoreline shader would make it look dry.
	pub fn elevation(&self, bed: f32, p: Vec2) -> f32 {
		let t = (p - self.station).dot(self.axis);
		if !(-32.0..60.0).contains(&t) || (20.0..=34.0).contains(&t) {
			return bed;
		}
		let lateral = (p - self.point(t)).dot(self.axis.perp());
		let (along, width, crest) = if t < 20. {
			((t + 6.) / 26., 12., self.level + 4.4 - 0.093 * t)
		} else {
			((t - 47.) / 13., 6., self.level - 0.42)
		};
		let w = (1. - along * along - (lateral / width).powi(2)).max(0.);
		let blend = (w * 1.9).min(1.);
		// A bounded lift from the pre-detail bed. Never cut into land or
		// create a distant plateau across deep water.
		bed + (crest - bed).clamp(0., 9.) * blend * blend * (3. - 2. * blend)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn reserved_cross_section_and_unaffected_bed() {
		let s = ShoreSpine { station: Vec2::new(96., 8.), axis: Vec2::X, level: 3. };
		let mut min_before = f32::MAX;
		let mut min_after = f32::MAX;
		for i in 80..=136 {
			for j in -80..=80 {
				let p = s.point(i as f32 * 0.25) + Vec2::Y * j as f32 * 0.25;
				let bed = -2. - (j as f32 * 0.04).cos();
				let after = s.elevation(bed, p);
				assert_eq!(after, bed);
				min_before = min_before.min(s.level - bed);
				min_after = min_after.min(s.level - after);
			}
		}
		assert_eq!(min_before, min_after);
		assert!(min_after >= 4.);
		assert!(s.elevation(-1., s.point(0.)) > s.level);
		assert!(s.elevation(-1., s.point(47.)) < s.level);
		assert_eq!(s.elevation(-1., s.point(100.)), -1.);
		assert_eq!(s.elevation(20., s.point(0.)), 20.);
	}

	#[test]
	fn a_natural_sector_is_shared_by_neighbors_but_rejected_at_an_outlet() {
		use procedural_common::Bounds2;
		use terrain_watersheds::{
			primitives_from_polyline, ComplexParams, Ellipse, HydroPrimitive, RadialBowl,
		};
		let lake = HydroPrimitive {
			footprint: HydroFootprint::Ellipse(Ellipse {
				center: Vec2::new(220., 0.),
				radii: Vec2::new(220., 200.),
				rotation: 0.,
			}),
			elevation: HydroElevation::Radial(RadialBowl { surface: 7., center_depth: 15. }),
			influence_pad: 16.,
		};
		let hydro = |primitives| {
			HydroComplex::from_primitives(
				Bounds2::from_xz(-512., -512., 512., 512.),
				42,
				primitives,
				ComplexParams::default(),
			)
		};
		let left = Aabb3d::from_min_max(Vec3::splat(-96.), Vec3::new(0., 96., 96.));
		let right = Aabb3d::from_min_max(Vec3::new(0., -96., -96.), Vec3::splat(96.));
		let clear = hydro(vec![lake.clone()]);
		let spine = CoastPolicy::Natural.overlapping(left, &clear);
		assert_eq!(spine.len(), 1);
		assert_eq!(spine, CoastPolicy::Natural.overlapping(right, &clear));
		let mut joined =
			primitives_from_polyline(&[Vec2::ZERO, Vec2::new(-100., 0.)], &[7., 5.], 5., 2., 16.);
		joined.push(lake);
		assert!(CoastPolicy::Natural.overlapping(right, &hydro(joined)).is_empty());
	}
}
