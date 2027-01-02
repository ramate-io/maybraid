//! The Dye Mill, carried over member by member from its panel assembly
//! so that it streams, collides and shades with the rest of the quarter.
//! Local +Z looks across the race, as in the original.
use super::*;
use crate::development::dye_house::{Bank, DyeHouse};
use crate::Development;
use bevy::color::ColorToPacked;
use building_components::BuildingComponents;
use building_shaders::{RECIPE_FABRIC, RECIPE_STONE, RECIPE_TERRACOTTA, RECIPE_WOOD};
use lod::scene::LodSceneLevel;
use material_ref::MaterialRef;

fn finish(m: &MaterialRef) -> u32 {
	let rgb = m.palette.first().map_or(0xcccccc, |c| {
		let [r, g, b, _] = c.to_srgba().to_u8_array();
		(u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
	});
	let is = |name: &str| m.name == MaterialRef::named(name).name;
	if is(RECIPE_WOOD) {
		wood(rgb)
	} else if is(RECIPE_STONE) {
		ashlar(rgb)
	} else if is(RECIPE_TERRACOTTA) {
		tile(rgb)
	} else if is(RECIPE_FABRIC) {
		cloth(rgb)
	} else {
		rgb
	}
}

pub(super) fn build(q: &mut Quarter, seed: u32, distant: bool) {
	let h = SeededHash::new(seed);
	if distant {
		let roof = if h.unit(27) < 0.8 { 0x22636a } else { 0xae4128 };
		let tower = match h.unit(404) {
			n if n < 0.5 => -4.65,
			n if n < 0.75 => 0.,
			_ => 4.65,
		};
		q.block(v(0., -0.92, 0.), v(15., 1.84, 8.), 0xbda47d);
		q.block(v(0., 1.7, -1.), v(14.8, 3.4, 5.6), 0xf0dcb4);
		q.block(v(0., 5.2, -0.5), v(14.5, 3.4, 6.4), 0x6a3a30);
		q.batter(v(0., 8.4, 0.), v(17., 2.8, 10.), 0.45, roof);
		q.block(v(tower, 10.5, 0.), v(3.9, 4.4, 3.9), 0xf0dcb4);
		q.batter(v(tower, 13.9, 0.), v(6., 2.6, 6.), 0.4, roof);
		q.instance(
			Form::Frustum(1000),
			v(5.16, 1.12, 5.26),
			v(2.5, 1.4, 2.5),
			Quat::from_rotation_x(FRAC_PI_2),
			0x7a4a30,
		);
		return;
	}
	let Some(mill) = DyeHouse::build(&Bank::at(Vec3::ZERO, seed)) else { return };
	let layers = mill.panel_nodes_for_level(LodSceneLevel::High);
	let mut cache: Vec<(MaterialRef, u32)> = vec![];
	for (name, layer) in [("structure", Detail::Structure), ("joinery", Detail::Facade)] {
		let Some(nodes) = layers.labeled.get(&name.into()) else { continue };
		q.group(layer, |q| {
			for node in nodes {
				let p = node.placement;
				let r = p.rotation();
				let size = v(p.scale.x, p.scale.y * 0.4, p.scale.z);
				let center = p.translation + r * v(size.x * 0.5, 0., -size.z * 0.5);
				let c = match &node.material {
					Some(m) => match cache.iter().find(|(k, _)| k == m) {
						Some((_, c)) => *c,
						None => {
							let c = finish(m);
							cache.push((m.clone(), c));
							c
						}
					},
					None => 0xcccccc,
				};
				q.rot(center, size, r, c);
			}
		});
	}
	q.ball(v(-1.8, 2.9, 0.), Vec3::splat(0.18), LAMP);
}
