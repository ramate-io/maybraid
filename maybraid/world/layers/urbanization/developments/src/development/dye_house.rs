//! River-facing dye works. +Z looks out across the mill race. The dry pad
//! supports the workshop, with an outboard waterwheel beyond its edge.
mod frame;
mod mill;
mod roof;

use bevy::prelude::Color;
use bevy_math::{vec2, vec3, Vec3};
use bevy_shape::Aabb3d;
use building_components::{BuildingComponents, Layers, PanelNode};
use building_shaders::{
	RECIPE_FABRIC, RECIPE_STONE, RECIPE_STUCCO, RECIPE_TERRACOTTA, RECIPE_WOOD,
};
use lod::scene::LodSceneLevel;
use material_ref::MaterialRef;
use procedural_common::SeededHash;

use crate::{Development, DevelopmentFinish, PadParams, PadPlan, SiteGround};
use frame::Frame;

#[derive(Debug, Clone, PartialEq)]
pub struct DyeHouse {
	pub origin: Vec3,
	seed: u32,
	finish: DevelopmentFinish,
}

fn paint(kind: &str, base: u32, second: u32) -> MaterialRef {
	let rgb = |n: u32| Color::srgb_u8((n >> 16) as u8, (n >> 8) as u8, n as u8);
	MaterialRef::named(kind).with_palette([rgb(base), rgb(second)])
}

/// Input to the dry-land assembly. River level and flow remain the
/// responsibility of the surrounding site, never part of the earthworks.
#[derive(Debug, Clone, PartialEq)]
pub struct Bank {
	at: Vec3,
	seed: u32,
}

impl Development for DyeHouse {
	type Plan = Bank;

	fn plan(ground: &mut impl SiteGround, cell: Aabb3d, seed: u32) -> Option<(Bank, Vec<PadPlan>)> {
		let size = cell.max - cell.min;
		if size.x < 18. || size.z < 14. {
			return None;
		}
		let mid = (cell.min + cell.max) * 0.5;
		let center = vec2(mid.x, mid.z - 0.5);
		let height = ground.height_at(center.x, center.y)?;
		if height - 1.84 < cell.min.y || height + 16.7 > cell.max.y {
			return None;
		}
		// The ease stops inside the masonry footing at Z=3.75.
		let pad = PadPlan::building_skirt(
			center,
			vec2(7.4, 3.5),
			0.,
			height,
			PadParams { berm: 0., ease: 0.75, round: 0. },
		);
		if ground.hydro_overlaps(&pad) {
			return None;
		}
		Some((Bank { at: vec3(mid.x, height, mid.z), seed }, vec![pad]))
	}

	fn build(bank: &Bank) -> Option<Self> {
		Some(Self {
			origin: bank.at,
			seed: bank.seed,
			finish: Self::finish(SeededHash::new(bank.seed)),
		})
	}
}

impl DyeHouse {
	fn finish(hash: SeededHash) -> DevelopmentFinish {
		let teal = hash.unit(27) < 0.8;
		DevelopmentFinish {
			wall: paint(RECIPE_STUCCO, 0xffedc6, 0xcb9957),
			roof: if teal {
				paint(RECIPE_TERRACOTTA, 0x22636a, 0x449999)
			} else {
				paint(RECIPE_TERRACOTTA, 0xae4128, 0xee975b)
			},
		}
	}
}

struct Palette {
	lime: MaterialRef,
	tile: MaterialRef,
	stone: MaterialRef,
	oak: MaterialRef,
	cedar: MaterialRef,
	gilt: MaterialRef,
	vermilion: MaterialRef,
	cloth: [MaterialRef; 4],
}

impl BuildingComponents for DyeHouse {
	fn panel_nodes_for_level(&self, level: LodSceneLevel) -> Layers<PanelNode> {
		let hash = SeededHash::new(self.seed);
		let dyes = match (hash.unit(403) * 3.) as usize {
			0 => [0xab3b39, 0x304363, 0xcf8943, 0x22746e],
			1 => [0x426375, 0x642940, 0xdab789, 0x654755],
			_ => [0xd26430, 0x704534, 0xc5a356, 0x798348],
		};
		let colors = Palette {
			lime: self.finish.wall.clone(),
			tile: self.finish.roof.clone(),
			stone: paint(RECIPE_STONE, 0xbda47d, 0x7a6653),
			oak: paint(RECIPE_WOOD, 0x452738, 0x8f4831),
			cedar: paint(RECIPE_WOOD, 0x99502c, 0xe39751),
			gilt: paint(RECIPE_STUCCO, 0xffb931, 0xfde399),
			vermilion: paint(RECIPE_WOOD, 0xb73217, 0xf88231),
			cloth: dyes.map(|dye| paint(RECIPE_FABRIC, dye, 0xffdc88)),
		};
		let mut frame = Frame::default();
		frame.workshop(&colors, hash);
		frame.gallery(&colors, SeededHash::new(self.seed));
		frame.wind_tower(&colors);
		frame.wheel(&colors);
		frame.layers(level)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{ground::tests::FlatGround, PadForm};

	#[test]
	fn mill_race_stays_beyond_the_dry_pad() -> anyhow::Result<()> {
		let cell = Aabb3d::from_min_max(vec3(8., -3., 18.), vec3(32., 20., 42.));
		let mut bank = FlatGround { height: 1., wet: false };
		let (plan, pads) =
			DyeHouse::plan(&mut bank, cell, 73).ok_or_else(|| anyhow::anyhow!("dry site"))?;
		let house = DyeHouse::build(&plan).ok_or_else(|| anyhow::anyhow!("workshop"))?;
		assert_eq!(house.origin, vec3(20., 1., 30.));
		let [PadForm::Flatten { center, building_half_extents, params, .. }] =
			pads[0].forms.as_slice()
		else {
			anyhow::bail!("expected a single bank pad")
		};
		assert!(center.y + params.influence_half(*building_half_extents).y < house.origin.z + 4.);
		bank.wet = true;
		assert!(DyeHouse::plan(&mut bank, cell, 73).is_none());
		let high = house.panel_nodes_for_level(LodSceneLevel::High);
		let medium = house.panel_nodes_for_level(LodSceneLevel::Medium);
		assert_eq!(high.labeled[&"structure".into()], medium.labeled[&"structure".into()]);
		assert!(high.labeled.values().flatten().all(|node| {
			let p = node.placement;
			p.translation.is_finite() && p.scale.is_finite() && p.scale.min_element() > 0.
		}));
		Ok(())
	}
}
