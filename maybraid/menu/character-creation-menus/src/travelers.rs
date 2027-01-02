//! Player controls reference only features carried by the painted meshes.
//! The asset grids for the construction rigs stay in the concept playground.
use crate::{
	AssetValue as Asset, CharacterField as Field, CharacterMenu, ConceptSpecies, MenuEvent,
	SwatchValue as Dye,
};
use character_ui_menu::{LabelOption, ListValues, MenuComponent, MenuNode};

type Node = MenuNode<MenuEvent>;
fn choice<T: ListValues + LabelOption>(
	label: &'static str,
	current: T,
	field: Field,
	asset: impl Fn(T) -> Asset,
) -> Node {
	let values = T::values();
	let i = values.iter().position(|v| *v == current).unwrap_or(0);
	let pick = |j: usize| MenuEvent::SetAsset(field, asset(values[j % values.len()]));
	Node::LabeledCycle {
		label,
		value: current.label(),
		minus: pick(i + values.len() - 1),
		plus: pick(i + 1),
	}
}

pub(super) fn controls(menu: &CharacterMenu) -> Option<Node> {
	macro_rules! add {
        ($m:ident, $skin:expr,$sf:ident,$sv:ident,$ef:ident,$ev:ident, $($control:expr),+) => {{
            let m=&menu.$m;
            Node::fragment([
                $($control,)+
                Node::swatch("Skin", &$skin, |c|MenuEvent::SetSwatch(Field::$sf,Dye::$sv(c))),
                Node::swatch("Eyes", &m.head_features.value.eye_color, |c|MenuEvent::SetSwatch(Field::$ef,Dye::$ev(c))),
                Node::section(m.animation.label,m.animation.value.menu_node())
            ])
        }}
    }
	macro_rules! face {
		($m:ident) => {
			choice("Face", menu.$m.head_features.value.eye.value, Field::Eye, Asset::Eye)
		};
	}
	macro_rules! snout {
		($m:ident,$v:ident) => {
			choice("Snout", menu.$m.head_features.value.snout.value, Field::$v, Asset::$v)
		};
	}
	Some(match menu.species.value {
		ConceptSpecies::Brodler => add!(
			brodler,
			menu.brodler.head.value.skin,
			SkinColor,
			BrodlerSkin,
			BrodlerEyeColor,
			BrodlerEye,
			choice("Eye shape", menu.brodler.head_features.value.eye.value, Field::Eye, Asset::Eye),
			choice("Horns", menu.brodler.head.value.horns.value, Field::Horns, Asset::Horns),
			choice("Nose", menu.brodler.head_features.value.nose.value, Field::Nose, Asset::Nose)
		),
		ConceptSpecies::Mygr => add!(
			mygr,
			menu.mygr.head.value.skin,
			MygrSkinColor,
			MygrSkin,
			MygrEyeColor,
			MygrEye,
			face!(mygr),
			snout!(mygr, MygrMouth)
		),
		ConceptSpecies::Lero => add!(
			lero,
			menu.lero.head.value.skin,
			LeroSkinColor,
			LeroSkin,
			LeroEyeColor,
			LeroEye,
			snout!(lero, LeroMouth)
		),
		ConceptSpecies::Spibmom => add!(
			spibmom,
			menu.spibmom.head.value.skin,
			SpibmomSkinColor,
			SpibmomSkin,
			SpibmomEyeColor,
			SpibmomEye,
			face!(spibmom),
			snout!(spibmom, SpibmomMouth)
		),
		ConceptSpecies::Wumbus => add!(
			wumbus,
			menu.wumbus.head.value.skin,
			WumbusSkinColor,
			WumbusSkin,
			WumbusEyeColor,
			WumbusEye,
			face!(wumbus),
			Node::cycle("Horns", &menu.wumbus.head.value.horns, |d| MenuEvent::Cycle(
				Field::WumbusHorns,
				d
			)),
			snout!(wumbus, WumbusMouth)
		),
		ConceptSpecies::Tuberwaber => add!(
			tuberwaber,
			menu.tuberwaber.body.value.color,
			BodyColor,
			Tuberwaber,
			EyeColor,
			Tuberwaber,
			face!(tuberwaber),
			choice(
				"Nose",
				menu.tuberwaber.head_features.value.nose.value,
				Field::Nose,
				Asset::Nose
			)
		),
		ConceptSpecies::Dui => {
			let m = &menu.dui;
			Node::fragment([
				Node::cycle("Nose", &m.head_features.value.nose, |d| {
					MenuEvent::Cycle(Field::DuiNose, d)
				}),
				Node::swatch("Skin", &m.head.value.skin, |c| {
					MenuEvent::SetSwatch(Field::DuiSkinColor, Dye::DuiSkin(c))
				}),
				Node::section(m.animation.label, m.animation.value.menu_node()),
			])
		}
		_ => return None,
	})
}

#[test]
fn saved_wumbus_can_change_snout_without_changing_species() {
	use characters::{
		species::wumbus::{WumbusConfig, WumbusMouthMesh},
		CharacterAppearance,
	};
	let original = CharacterAppearance::Wumbus(WumbusConfig::default());
	let mut menu = CharacterMenu::for_saved("Aster".into(), &original, Default::default());
	for snout in [WumbusMouthMesh::Bovine, WumbusMouthMesh::CanineSnout] {
		assert!(menu.apply(MenuEvent::SetAsset(Field::WumbusMouth, Asset::WumbusMouth(snout))));
		let CharacterAppearance::Wumbus(look) = menu.appearance() else { panic!() };
		assert_eq!(look.snout, snout);
		assert!(!menu.apply(MenuEvent::SetSpecies(ConceptSpecies::Braidman)));
	}
}
