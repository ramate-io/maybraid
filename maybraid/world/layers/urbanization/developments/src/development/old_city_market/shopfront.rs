//! A cloth shade and a trading bay in an otherwise ordinary shepherd's hut.
//! Keep everything in the frame of the hut. Richmond poses the complete host.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::Color;
use bevy_math::{Vec2, Vec3};
use bevy_shape::{Aabb2d, Aabb3d};
use building_components::{
	FurnitureNode, Layers, MassingVolume, PanelGeometry, PanelNode, PanelStyle, Placement,
};
use building_shaders::{RECIPE_FABRIC, RECIPE_HAY, RECIPE_TERRACOTTA};
use material_ref::MaterialRef;
use procedural_common::SeededHash;

/// South-facing openings (local −Z) leave a substantial pier on either side.
/// The pitched shade starts above the lintel and stays clear of the passage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shopfront {
	dye: u8,
	reach: f32,
	left_counter: bool,
	pub(crate) pitch: f32,
	pub(crate) roof_style: PanelStyle,
}

const LINTEL: f32 = 2.26;
const DRIP: f32 = 2.45;
const HEM: f32 = 0.15;
const FALL: f32 = 0.19;

impl Shopfront {
	pub(crate) fn new(hash: SeededHash) -> Self {
		Self {
			dye: (hash.unit(313) * 4.).floor() as u8,
			reach: 0.98 + hash.unit(317) * 0.40,
			left_counter: hash.unit(331) < 0.5,
			pitch: 0.28 + 0.38 * hash.unit(337),
			roof_style: match crate::DevelopmentFinish::market_roof_recipe(hash) {
				RECIPE_TERRACOTTA => PanelStyle::TerracottaTubes,
				RECIPE_HAY => PanelStyle::ShepherdsThatch,
				_ => PanelStyle::Flat,
			},
		}
	}

	pub(crate) fn opening(self, width: f32) -> (f32, f32) {
		((0.64 * width).min(3.2), LINTEL)
	}

	fn cloth(self) -> MaterialRef {
		let madder = Color::srgb_u8(185, 61, 50);
		let teal = Color::srgb_u8(24, 113, 119);
		let saffron = Color::srgb_u8(238, 163, 63);
		let ivory = Color::srgb_u8(249, 222, 163);
		let colors = match self.dye {
			0 => [madder, ivory],
			1 => [teal, ivory],
			2 => [saffron, madder],
			_ => [Color::srgb_u8(121, 47, 107), saffron],
		};
		MaterialRef::named(RECIPE_FABRIC).with_palette(colors)
	}

	fn span(bounds: Aabb3d) -> f32 {
		(bounds.max.x - bounds.min.x) * 0.89
	}

	pub(crate) fn panels(self, bounds: Aabb3d) -> Layers<PanelNode> {
		let span = Self::span(bounds);
		let origin = Vec3::new(
			(bounds.min.x + bounds.max.x - span) * 0.5,
			bounds.min.y + DRIP,
			bounds.min.z,
		);
		let canopy = Placement::new(origin + Vec3::Y * FALL, 0.)
			.with_pitch(-FALL.atan2(self.reach))
			.with_scale(Vec3::new(span, 0.07, self.reach.hypot(FALL)));
		let hem = Placement::new(origin - Vec3::Z * self.reach - Vec3::Y * HEM, 0.)
			.with_pitch(FRAC_PI_2)
			.with_scale(Vec3::new(span, 0.07, HEM));
		let cloth = self.cloth();
		Layers::from_labeled(
			"awning",
			vec![
				PanelNode::new(PanelStyle::Flat, PanelGeometry::rectangle(), canopy)
					.with_material(cloth.clone()),
				PanelNode::new(PanelStyle::Flat, PanelGeometry::rectangle(), hem)
					.with_material(cloth),
			],
		)
	}

	/// Preserve the projecting band of colour when the shell becomes a box.
	pub(crate) fn massing(self, bounds: Aabb3d) -> MassingVolume {
		let center =
			Vec2::new((bounds.min.x + bounds.max.x) * 0.5, bounds.min.z - self.reach * 0.5);
		let half = Vec2::new(Self::span(bounds), self.reach) * 0.5;
		MassingVolume::cuboid(Aabb2d::new(center, half), bounds.min.y + DRIP - HEM, FALL + HEM)
			.with_material(self.cloth())
			.accessory()
	}

	/// A side counter and a rear shelf. Leave the southern threshold and
	/// middle of the room open. Maputo owns the actual furniture assemblies.
	pub(crate) fn stock(self, bounds: Aabb3d) -> Layers<FurnitureNode> {
		let min = Vec3::from(bounds.min) + Vec3::new(0.26, 0.10, 0.26);
		let max = Vec3::from(bounds.max) - Vec3::splat(0.26);
		let host = Aabb3d::from_min_max(min, max);
		let counter_x = if self.left_counter { min.x } else { max.x - 0.7 };
		let counter_slot = Aabb3d::from_min_max(
			Vec3::new(counter_x, min.y, min.z + 0.65),
			Vec3::new(counter_x + 0.7, min.y + 0.98, max.z - 1.05),
		);
		let shelf_slot = Aabb3d::from_min_max(
			Vec3::new(min.x + 0.60, min.y, max.z - 0.42),
			Vec3::new(max.x - 0.60, min.y + 1.94, max.z),
		);
		let mut counter = FurnitureNode::counter(Placement::IDENTITY);
		let mut shelf = FurnitureNode::shelf(Placement::IDENTITY);
		counter.stamp_host_slot(&counter_slot, &host);
		shelf.stamp_host_slot(&shelf_slot, &host);
		Layers::from_free(vec![counter, shelf])
	}
}
