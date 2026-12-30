//! Read the live Durham surface at the same positions the catalog probes.
//! Validate the entire reservation against water before asking for details.
use bevy::prelude::*;
use durham::DurhamSurface;
use urbanization_developments::{PadPlan, SiteGround};

pub(super) struct Survey<'a, 'w> {
	pub surface: &'a DurhamSurface<'w>,
	pub origin: Vec3,
}

impl SiteGround for Survey<'_, '_> {
	fn height_at(&mut self, x: f32, z: f32) -> Option<f32> {
		let pos = self.origin.xz() + Vec2::new(x, z);
		let h = self.surface.composed_height_at(pos)?;
		Some(h - self.origin.y)
	}
	fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
		// The capture site is checked as a whole before planning.
		false
	}
}

impl Survey<'_, '_> {
	pub fn dry(&self) -> Option<bool> {
		for x in -25..=25 {
			for z in -25..=25 {
				let p = self.origin.xz() + 2. * Vec2::new(x as f32, z as f32);
				if self.surface.water_column_at(p).ok()?.is_some() {
					return Some(false);
				}
			}
		}
		Some(true)
	}
}
