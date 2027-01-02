//! Lower the saved Kin recipe into ordinary controller and mouse menu events.
use crate::{event::KinColor, BraidmanMenu, CharacterField as Field, MenuEvent, SwatchValue};
use character_ui_menu::{MenuComponent, MenuNode, SwatchChoice};
use characters::kin::{Dyes, KinRecipe};

type Node = MenuNode<MenuEvent>;

pub(super) fn cycle(label: &'static str, value: &'static str, field: Field) -> Node {
	Node::LabeledCycle {
		label,
		value,
		minus: MenuEvent::Cycle(field, -1),
		plus: MenuEvent::Cycle(field, 1),
	}
}

impl KinColor {
	fn channel(self, dyes: &mut Dyes) -> &mut [u8; 3] {
		match self {
			Self::Skin => &mut dyes.skin,
			Self::Hair => &mut dyes.hair,
			Self::Coat => &mut dyes.coat,
			Self::Cape => &mut dyes.cape,
			Self::Lining => &mut dyes.lining,
			Self::Trim => &mut dyes.trim,
			Self::Trousers => &mut dyes.trousers,
			Self::Sash => &mut dyes.sash,
		}
	}

	fn row(self, label: &'static str, mut dyes: Dyes) -> Node {
		let palette = match self {
			Self::Skin => [
				"#f1c598", "#dfa579", "#c8754c", "#aa6849", "#945a43", "#754234", "#563337",
				"#392538",
			],
			Self::Hair => [
				"#252338", "#35273c", "#5b3930", "#984738", "#bf743c", "#dba260", "#726057",
				"#e0d6c3",
			],
			Self::Coat => [
				"#434467", "#293c49", "#347787", "#52816f", "#873547", "#c37c52", "#b9916a",
				"#edc7a6",
			],
			Self::Cape => [
				"#ce4431", "#386a73", "#62637b", "#873547", "#eab04e", "#7e9555", "#434467",
				"#edc7a6",
			],
			Self::Lining => [
				"#873547", "#274057", "#473751", "#392b40", "#347787", "#b86847", "#eab04e",
				"#ffebc7",
			],
			Self::Trim => [
				"#ef6d3b", "#c37c52", "#b9916a", "#eab04e", "#ffebc7", "#62af9d", "#873547",
				"#392b40",
			],
			Self::Trousers => [
				"#edc7a6", "#ffebc7", "#b9916a", "#945a43", "#434467", "#293c49", "#386a73",
				"#473751",
			],
			Self::Sash => [
				"#347787", "#396573", "#62af9d", "#434467", "#873547", "#ce4431", "#eab04e",
				"#ffebc7",
			],
		};
		let active = *self.channel(&mut dyes);
		Node::LabeledSwatch {
			label,
			choices: palette
				.into_iter()
				.map(|hex| {
					let rgb = std::array::from_fn(|i| {
						u8::from_str_radix(&hex[1 + i * 2..3 + i * 2], 16).unwrap()
					});
					SwatchChoice {
						label: hex,
						color_hex: hex,
						selected: rgb == active,
						event: MenuEvent::SetSwatch(Field::KinColor(self), SwatchValue::Kin(rgb)),
					}
				})
				.collect(),
		}
	}
}

fn preset(recipe: Option<KinRecipe>) -> usize {
	match recipe {
		None => 0,
		Some(mut r) => {
			use characters::kin::Cut;
			if r.shape.upper == Cut::Worn && r.shape.lower == Cut::Worn {
				r.shape.upper = Cut::Base;
				r.shape.lower = Cut::Base;
			}
			(0..3).find(|i| KinRecipe::example(*i) == r).map_or(4, |i| usize::from(i) + 1)
		}
	}
}

// Clothing palettes are derived from the six dyes. They need no extra save field.
const OUTFITS: [(&str, [u32; 6]); 5] = [
	("Ember", [0x434467, 0xce4431, 0x873547, 0xef6d3b, 0xedc7a6, 0x347787]),
	("Reed", [0x293c49, 0x386a73, 0x274057, 0xc37c52, 0xedc7a6, 0x396573]),
	("Dusk", [0x347787, 0x62637b, 0x473751, 0xb9916a, 0xedc7a6, 0x347787]),
	("Orchard", [0x873547, 0x7e9555, 0x392b40, 0xeab04e, 0x293c49, 0xffebc7]),
	("Glacier", [0xedc7a6, 0x434467, 0x347787, 0x62af9d, 0x386a73, 0xce4431]),
];

fn outfit(d: Dyes) -> Option<usize> {
	let colors = [d.coat, d.cape, d.lining, d.trim, d.trousers, d.sash]
		.map(|[r, g, b]| u32::from_be_bytes([0, r, g, b]));
	OUTFITS.iter().position(|(_, palette)| *palette == colors)
}

fn slider(label: &'static str, v: characters::kin::Volume, field: Field) -> Node {
	Node::slider(label, &character_ui_menu::Slider::new(v.fraction(), 0., 1., 0.01), |d| {
		MenuEvent::SliderDelta(field, d)
	})
}

pub fn controls(menu: &BraidmanMenu, classic: Node, locked: bool) -> Node {
	let style = cycle(
		"Preset",
		["Classic", "Neri", "Seren", "Orr", "Custom"][preset(menu.kin)],
		Field::KinStyle,
	);
	let Some(recipe) = menu.kin else {
		return Node::fragment([style, classic]);
	};
	let s = recipe.shape;
	let d = recipe.dyes;
	use KinColor::*;
	Node::fragment([
		if locked { Node::fragment([]) } else { style },
		Node::section(
			"Features",
			Node::fragment([
				cycle("Face", s.face.label(), Field::KinFace),
				cycle("Eyes", s.eyes.label(), Field::KinEyes),
				cycle("Nose", s.nose.label(), Field::KinNose),
				cycle("Facial hair", s.beard.label(), Field::KinBeard),
				cycle("Hair", s.hair.label(), Field::KinHair),
			]),
		),
		if locked {
			Node::fragment([])
		} else {
			Node::fragment([
				cycle("Cape", s.cape.label(), Field::KinCape),
				cycle("Clasp", s.clasp.label(), Field::KinClasp),
			])
		},
		Node::section(
			"Colors",
			Node::fragment([
				Skin.row("Skin", d),
				Hair.row("Hair", d),
				Coat.row("Coat", d),
				Cape.row("Cape", d),
				Lining.row("Lining", d),
				Trim.row("Trim", d),
				Trousers.row("Trousers", d),
				Sash.row("Sash", d),
				cycle("Outfit", outfit(d).map_or("Custom", |i| OUTFITS[i].0), Field::KinOutfit),
			]),
		),
		Node::section(
			"Build",
			Node::fragment([
				slider("Chest", s.chest, Field::KinChest),
				slider("Belly", s.belly, Field::KinBelly),
				slider("Back", s.back, Field::KinBack),
				slider("Butt", s.butt, Field::KinButt),
				slider("Hips", s.hips, Field::KinHips),
				slider("Head size", s.head_size, Field::KinHeadSize),
			]),
		),
		if locked {
			Node::section(
				"Dress",
				Node::fragment([
					cycle("Top", s.upper.label(), Field::KinUpper),
					cycle("Bottom", s.lower.label(), Field::KinLower),
					cycle("Cape", s.cape.label(), Field::KinCape),
					cycle("Clasp", s.clasp.label(), Field::KinClasp),
				]),
			)
		} else {
			Node::fragment([])
		},
		Node::section(menu.animation.label, menu.animation.value.menu_node()),
	])
}

pub fn apply(menu: &mut BraidmanMenu, event: MenuEvent) -> bool {
	if !menu.kin_editor {
		return false;
	}
	if let MenuEvent::Cycle(Field::KinStyle, delta) = event {
		let current = preset(menu.kin) as i32;
		let start = match current {
			1..=3 => current - 1,
			_ if delta < 0 => 0,
			_ => -1,
		};
		let next = (start + delta).rem_euclid(3);
		menu.kin = Some({
			let mut recipe = KinRecipe::example(next as u8);
			recipe.shape.upper = characters::kin::Cut::Worn;
			recipe.shape.lower = characters::kin::Cut::Worn;
			recipe
		});
		return true;
	}
	let Some(recipe) = menu.kin.as_mut() else {
		return false;
	};
	let s = &mut recipe.shape;
	match event {
		MenuEvent::Cycle(Field::KinOutfit, delta) => {
			let d = &mut recipe.dyes;
			let start = outfit(*d).map_or(if delta < 0 { 0 } else { -1 }, |i| i as i32);
			let next = (start + delta).rem_euclid(OUTFITS.len() as i32) as usize;
			[d.coat, d.cape, d.lining, d.trim, d.trousers, d.sash] = OUTFITS[next].1.map(|color| {
				let [_, r, g, b] = color.to_be_bytes();
				[r, g, b]
			});
		}
		MenuEvent::SliderDelta(Field::KinBack, d) => return s.back.adjust(d),
		MenuEvent::SliderDelta(Field::KinButt, d) => return s.butt.adjust(d),
		MenuEvent::SliderDelta(Field::KinHips, d) => return s.hips.adjust(d),
		MenuEvent::SliderDelta(Field::KinChest, d) => return s.chest.adjust(d),
		MenuEvent::SliderDelta(Field::KinBelly, d) => return s.belly.adjust(d),
		MenuEvent::SliderDelta(Field::KinHeadSize, d) => return s.head_size.adjust(d),
		MenuEvent::Cycle(Field::KinUpper, d) => s.upper = s.upper.cycle(d),
		MenuEvent::Cycle(Field::KinLower, d) => s.lower = s.lower.cycle(d),
		MenuEvent::Cycle(Field::KinFace, d) => s.face = s.face.cycle(d),
		MenuEvent::Cycle(Field::KinEyes, d) => s.eyes = s.eyes.cycle(d),
		MenuEvent::Cycle(Field::KinNose, d) => s.nose = s.nose.cycle(d),
		MenuEvent::Cycle(Field::KinBeard, d) => s.beard = s.beard.cycle(d),
		MenuEvent::Cycle(Field::KinHair, d) => s.hair = s.hair.cycle(d),
		MenuEvent::Cycle(Field::KinCape, d) => s.cape = s.cape.cycle(d),
		MenuEvent::Cycle(Field::KinClasp, d) => s.clasp = s.clasp.cycle(d),
		MenuEvent::SetSwatch(Field::KinColor(channel), SwatchValue::Kin(rgb)) => {
			*channel.channel(&mut recipe.dyes) = rgb
		}
		_ => return false,
	}
	true
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::CharacterMenu;
	use characters::kin::{Cape, Clasp, Face, Hair};
	#[test]
	fn outfits_cycle_without_changing_the_wearer() {
		let mut menu = CharacterMenu::for_create(vec![]);
		menu.braidman.kin_editor = true;
		let mut custom = KinRecipe::example(2);
		custom.dyes.hair = [30, 20, 10];
		custom.dyes.coat = [4, 5, 6];
		menu.braidman.kin = Some(custom);
		for i in 0..=OUTFITS.len() {
			assert!(menu.apply(MenuEvent::Cycle(Field::KinOutfit, 1)));
			let style = menu.braidman.kin.unwrap();
			assert_eq!(outfit(style.dyes), Some(i % OUTFITS.len()));
			assert_eq!(style.shape, custom.shape);
			assert_eq!(style.dyes.skin, custom.dyes.skin);
			assert_eq!(style.dyes.hair, custom.dyes.hair);
			// Every outfit should also be reproducible with the individual swatches.
			for channel in [
				KinColor::Coat,
				KinColor::Cape,
				KinColor::Lining,
				KinColor::Trim,
				KinColor::Trousers,
				KinColor::Sash,
			] {
				let Node::LabeledSwatch { choices, .. } = channel.row("", style.dyes) else {
					panic!("missing dye row")
				};
				assert_eq!(choices.iter().filter(|c| c.selected).count(), 1);
			}
		}
		assert!(menu.apply(MenuEvent::Cycle(Field::KinOutfit, -1)));
		assert_eq!(outfit(menu.braidman.kin.unwrap().dyes), Some(OUTFITS.len() - 1));
	}

	#[test]
	fn independent_creator_choices_survive_inventory_and_reload() {
		let mut menu = CharacterMenu::for_create(vec![]);
		menu.braidman.kin_editor = true;
		for field in [
			Field::KinStyle,
			Field::KinFace,
			Field::KinCape,
			Field::KinEyes,
			Field::KinNose,
			Field::KinBeard,
		] {
			assert!(menu.apply(MenuEvent::Cycle(field, 1)));
		}
		assert!(menu.apply(MenuEvent::Cycle(Field::KinClasp, -1)));
		let dye =
			MenuEvent::SetSwatch(Field::KinColor(KinColor::Hair), SwatchValue::Kin([39, 111, 128]));
		assert!(menu.apply(dye));
		assert!(menu.apply(MenuEvent::SliderDelta(Field::KinChest, 0.41)));
		assert!(menu.apply(MenuEvent::SliderDelta(Field::KinBelly, 2.)));
		let recipe = menu.braidman.kin.unwrap();
		assert_eq!(recipe.shape.eyes, characters::kin::Eyes::Almond);
		assert_eq!(recipe.shape.nose, characters::kin::Nose::Broad);
		assert_eq!(recipe.shape.beard, characters::kin::Beard::Moustache);
		assert_eq!(recipe.shape.chest.fraction(), 0.63);
		assert_eq!(recipe.shape.belly.fraction(), 1.);
		assert_eq!(recipe.shape.face, Face::Seren);
		assert_eq!(recipe.shape.hair, Hair::Ponytail);
		assert_eq!(recipe.shape.cape, Cape::Windblown);
		assert_eq!(recipe.shape.clasp, Clasp::None);
		assert_eq!(recipe.dyes.hair, [39, 111, 128]);
		menu.set_inventory(Default::default());
		let mut loaded =
			CharacterMenu::for_saved("Ash".into(), &menu.appearance(), Default::default());
		assert_eq!(loaded.braidman.kin, Some(recipe));
		assert_eq!(loaded.appearance(), menu.appearance());
		assert!(loaded.apply(MenuEvent::SliderDelta(Field::KinHeadSize, 0.12)));
		assert_eq!(loaded.braidman.kin.unwrap().shape.head_size.fraction(), 0.34);
		assert!(!loaded.apply(MenuEvent::SetSpecies(crate::ConceptSpecies::Brodler)));
	}

	#[test]
	fn primary_design_edits_the_bag_preserving_stats_and_other_items() {
		use character_items::{firearm::Finish, FirearmMesh, InventoryItem};
		let guns = vec![
			InventoryItem::firearm(FirearmMesh::Bullpup),
			InventoryItem::firearm(FirearmMesh::Reltor),
		];
		let mut create = CharacterMenu::for_create(guns.clone());
		create.braidman.kin_editor = true;
		assert!(create.apply(MenuEvent::Cycle(Field::KinStyle, 1)));
		let rolled = create.inventory.clone().unwrap();
		for field in [Field::WeaponFinish, Field::PrimaryWeapon, Field::KinUpper, Field::KinLower] {
			assert!(!create.apply(MenuEvent::Cycle(field, 1)));
		}
		assert_eq!(create.inventory.as_ref(), Some(&rolled));
		assert_eq!(create.braidman.kin.unwrap().shape.upper, characters::kin::Cut::Worn);
		let mut menu = CharacterMenu::for_saved("Ash".into(), &create.appearance(), rolled);
		assert!(menu.apply(MenuEvent::Cycle(Field::WeaponFinish, 2)));
		let bag = menu.inventory.as_ref().unwrap();
		let gun = bag.primary_weapon().unwrap();
		assert_eq!(gun.firearm_spec().unwrap().finish, Finish::Tern);
		assert_eq!(gun.firearm_stats(), guns[0].firearm_stats());
		assert_ne!(gun.capture_id_label(), guns[0].capture_id_label());
		assert!(menu.apply(MenuEvent::Cycle(Field::PrimaryWeapon, 1)));
		assert_eq!(menu.inventory.as_ref().unwrap().primary_weapon(), Some(&guns[1]));
	}
}
