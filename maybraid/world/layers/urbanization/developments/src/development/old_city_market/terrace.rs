//! Old City Market stall tiers and the stone terraces stalls cluster on.

use bevy::prelude::Color;
use bevy_math::{Vec2, Vec3};
use bevy_shape::{Aabb2d, Aabb3d};
use building_components::panels::{PanelNode, PanelStyle, PANEL_KIT_MAX, PANEL_KIT_MIN};
use building_components::{BuildingComponents, JointNode, Layers};
use building_components::{PanelGeometry, Placement};
use building_shaders::RECIPE_STONE;
use buildings::{Openings, RectFloor, RectFloorParams, RectFloorSlab};
use lod::scene::LodSceneLevel;
use material_ref::MaterialRef;

use crate::BuildingFootprint;

pub const MARKET_PLATFORM_HEIGHT: f32 = 0.35;

/// Stall-count tier assigned from graph topology.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OldCityMarketTier {
	Dense,
	Medium,
	Sparse,
}

/// One shared stone platform underneath a cluster of market buildings.
#[derive(Debug, Clone, PartialEq)]
pub struct OldCityMarketTerrace {
	pub bounds: Aabb3d,
	shell: RectFloor,
	pub(crate) base: f32,
	pub(crate) paving: Vec<super::hillside::Slab>,
	pub(crate) steps: Vec<Aabb3d>,
	pub(crate) retaining_walls: Vec<Aabb3d>,
	pub(super) arcade: Option<super::hall::Arcade>,
}

impl OldCityMarketTerrace {
	pub fn new(center: Vec2, footprint: Vec2, elevation: f32) -> Self {
		let bounds = Aabb3d::from_min_max(
			Vec3::new(center.x - footprint.x * 0.5, elevation, center.y - footprint.y * 0.5),
			Vec3::new(
				center.x + footprint.x * 0.5,
				elevation + MARKET_PLATFORM_HEIGHT,
				center.y + footprint.y * 0.5,
			),
		);
		let shell = RectFloorParams::new(
			Vec3::new(center.x, elevation, center.y),
			footprint,
			MARKET_PLATFORM_HEIGHT,
		)
		.floor(RectFloorSlab::Solid)
		.ceiling(RectFloorSlab::Solid)
		.style(PanelStyle::RoughStonework)
		.openings(Openings::new())
		.build();
		Self {
			bounds,
			shell,
			arcade: None,
			base: elevation,
			paving: Vec::new(),
			steps: Vec::new(),
			retaining_walls: Vec::new(),
		}
	}
}

impl BuildingFootprint for OldCityMarketTerrace {
	fn footprint_rects(&self) -> Vec<Aabb2d> {
		let mut rects = vec![Aabb2d {
			min: Vec2::new(self.bounds.min.x, self.bounds.min.z),
			max: Vec2::new(
				self.bounds.max.x,
				self.steps.last().map_or(self.bounds.max.z, |s| s.max.z),
			),
		}];
		rects.extend(self.paving.iter().map(|s| {
			let center = Vec2::new(s.center.x, s.center.z);
			let r = crate::yawed_plan_aabb_extent(s.size.x, s.size.z, s.yaw) * 0.5;
			Aabb2d { min: center - r, max: center + r }
		}));
		rects
	}
}

impl BuildingComponents for OldCityMarketTerrace {
	fn panel_nodes_for_level(&self, level: LodSceneLevel) -> Layers<PanelNode> {
		// Chalk and honey limestone. Keep a single shared recipe across
		// platforms so the paving reads as one continuous civic surface.
		let mut out = self.shell.panel_nodes_for_level(level).with_material(
			MaterialRef::named(RECIPE_STONE)
				.with_palette([Color::srgb_u8(210, 189, 151), Color::srgb_u8(156, 129, 103)])
				.with_scalars([0., 0.30, 0.24]),
		);
		let mut masonry =
			|bounds: Aabb3d, yaw: f32| {
				let size = Vec3::from(bounds.max - bounds.min);
				let origin = Vec3::from(bounds.min + bounds.max) * 0.5
					+ bevy_math::Quat::from_rotation_y(yaw) * Vec3::new(-size.x, 0., size.z) * 0.5;
				let placement =
					Placement::new(origin, yaw).with_scale(size / (PANEL_KIT_MAX - PANEL_KIT_MIN));
				out.push_free(
					PanelNode::new(PanelStyle::Flat, PanelGeometry::rectangle(), placement)
						.with_material(MaterialRef::named(RECIPE_STONE).with_palette([
							Color::srgb_u8(137, 125, 118),
							Color::srgb_u8(93, 83, 79),
						])),
				);
			};
		if self.base < self.bounds.min.y {
			let mut plinth = self.bounds;
			plinth.max.y = plinth.min.y;
			plinth.min.y = self.base;
			masonry(plinth, 0.);
		}
		for &step in self.steps.iter().chain(&self.retaining_walls) {
			masonry(step, 0.);
		}
		for slab in &self.paving {
			masonry(Aabb3d::new(slab.center, slab.size * 0.5), slab.yaw);
		}
		if let Some(arcade) = &self.arcade {
			out.extend_under("arcade", arcade.panel_nodes_for_level(level));
		}
		out
	}

	fn joint_nodes_for_level(&self, level: LodSceneLevel) -> Layers<JointNode> {
		self.shell.joint_nodes_for_level(level)
	}
}
#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn terrace_owns_a_renderable_shared_footprint() -> anyhow::Result<()> {
		let terrace = OldCityMarketTerrace::new(Vec2::new(12.0, 18.0), Vec2::new(30.0, 24.0), 7.0);
		let footprint = terrace
			.footprint_rects()
			.into_iter()
			.next()
			.ok_or_else(|| anyhow::anyhow!("terrace should have a footprint"))?;
		assert_eq!(footprint.min, Vec2::new(-3.0, 6.0));
		assert_eq!(footprint.max, Vec2::new(27.0, 30.0));
		assert!(!terrace.panel_nodes_for_level(LodSceneLevel::High).is_empty());
		Ok(())
	}
}
