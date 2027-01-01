//! Inventory bag as a 1:1 Bevy relationship, persisted beside the character.

use bevy::prelude::*;
use character_items::{
	BoltMaterial, ClothingMaterial, ClothingMesh, ClothingStats, FirearmBarrel, FirearmGrip,
	FirearmKitSpec, FirearmLooks, FirearmMaterial, FirearmMesh, FirearmScales, FirearmSight,
	FirearmSpec, FirearmStats, FirearmStock, FirearmTriggerBox, GrenadeMesh, GrenadeRecharge,
	GrenadeSpec, GrenadeStats, Inventory, InventoryItem, InventorySlot, ItemColor, SkillMapKind,
	SkillMapSpec, TanzId, WORN_CLOTHING_LIMIT,
};
use character_persist::{CharacterId, PersistError, SaveRoot};
use serde::{Deserialize, Serialize};
use std::fs;

use character_items::{Grip, ToolHand, ToolSlot};
const VERSION: u32 = 8;
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum SavedTool {
	Row(ToolSlot),
	Legacy(usize),
}

/// Capsule/session using an inventory bag.
///
/// 1:1 onto the bag entity (`bag`). Inserting it stamps [`CarriedBy`] so
/// despawn/replace stays consistent.
#[derive(Component, Debug, Clone, Copy)]
#[relationship(relationship_target = CarriedBy)]
pub struct InventoryUser {
	#[relationship]
	pub bag: Entity,
	pub settings: InventoryUserSettings,
}

impl InventoryUser {
	pub fn carrying(bag: Entity) -> Self {
		Self { bag, settings: InventoryUserSettings::default() }
	}
}

#[derive(Clone, Copy, Debug)]
pub struct InventoryUserSettings {
	pub worn_limit: usize,
}

impl Default for InventoryUserSettings {
	fn default() -> Self {
		Self { worn_limit: WORN_CLOTHING_LIMIT }
	}
}

/// Bag-side 1:1 target of [`InventoryUser`].
#[derive(Component, Debug)]
#[relationship_target(relationship = InventoryUser)]
pub struct CarriedBy(Entity);

pub struct InventoryUserPlugin;

impl Plugin for InventoryUserPlugin {
	fn build(&self, _app: &mut App) {}
}

#[derive(Serialize, Deserialize)]
struct InventoryFile {
	version: u32,
	id: CharacterId,
	items: Vec<InventoryItemFile>,
	#[serde(default)]
	clothing: Vec<usize>,
	#[serde(default)]
	weapons: Vec<SavedTool>,
	#[serde(default)]
	skills: Vec<usize>,
	#[serde(default)]
	tanzes: Vec<usize>,
}

#[derive(Serialize, Deserialize)]
struct InventoryFileV1 {
	version: u32,
	id: CharacterId,
	items: Vec<ClothingItemFile>,
	worn: Vec<usize>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum InventoryItemFile {
	Clothing {
		mesh: ClothingMesh,
		material: ClothingMaterial,
		color: ItemColor,
		#[serde(default)]
		stats: Option<ClothingStats>,
	},
	Firearm {
		mesh: FirearmMesh,
		#[serde(default)]
		kit: Option<FirearmKitFile>,
		#[serde(default)]
		scales: Option<FirearmScales>,
		#[serde(default)]
		looks: Option<FirearmLooks>,
		#[serde(default)]
		material: Option<FirearmMaterial>,
		#[serde(default)]
		color: Option<ItemColor>,
		#[serde(default)]
		bolt: Option<BoltMaterial>,
		#[serde(default)]
		finish: character_items::firearm::SavedFinish,
		#[serde(default)]
		stats: Option<FirearmStats>,
	},
	SkillMap {
		skill: SkillMapKind,
		seed: u32,
	},
	Grenade {
		#[serde(default)]
		mesh: GrenadeMesh,
		#[serde(default)]
		stats: Option<GrenadeStats>,
		#[serde(default)]
		recharge: f32,
	},
	Tanz {
		id: TanzId,
	},
	Blade {
		blade: character_items::Relic,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		hand: Option<ToolHand>,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		partner: Option<usize>,
	},
	// Read-only migration for the three fixed sets.
	Melee {
		pair: character_items::MeleePair,
	},
	Fisticuffs,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct FirearmKitFile {
	barrel: FirearmBarrel,
	grip: FirearmGrip,
	trigger_box: FirearmTriggerBox,
	stock: FirearmStock,
	#[serde(default)]
	sight: FirearmSight,
}

impl FirearmKitFile {
	fn from_spec(kit: FirearmKitSpec) -> Self {
		Self {
			barrel: kit.barrel,
			grip: kit.grip,
			trigger_box: kit.trigger_box,
			stock: kit.stock,
			sight: kit.sight,
		}
	}

	fn into_spec(self, body: FirearmMesh) -> FirearmKitSpec {
		FirearmKitSpec {
			body,
			barrel: self.barrel,
			grip: self.grip,
			trigger_box: self.trigger_box,
			stock: self.stock,
			sight: self.sight,
		}
	}
}

#[derive(Serialize, Deserialize)]
struct ClothingItemFile {
	mesh: ClothingMesh,
	material: ClothingMaterial,
	color: ItemColor,
}

impl InventoryItemFile {
	fn from_item(item: &InventoryItem) -> Self {
		match item {
			InventoryItem::Clothing { mesh, material, stats } => Self::Clothing {
				mesh: *mesh,
				material: material.id,
				color: material.color,
				stats: Some(*stats),
			},
			InventoryItem::Firearm { spec, stats } => Self::Firearm {
				mesh: spec.kit.body,
				kit: Some(FirearmKitFile::from_spec(spec.kit)),
				scales: Some(spec.scales),
				looks: Some(spec.looks),
				material: Some(spec.looks.body.material),
				color: Some(spec.looks.body.color),
				bolt: Some(spec.bolt),
				finish: character_items::firearm::SavedFinish::Relic(spec.finish),
				stats: Some(*stats),
			},
			InventoryItem::SkillMap { spec } => {
				Self::SkillMap { skill: spec.kind, seed: spec.seed }
			}
			InventoryItem::Grenade { spec, stats, recharge } => {
				Self::Grenade { mesh: spec.mesh, stats: Some(*stats), recharge: recharge.remaining }
			}
			InventoryItem::Tanz { id } => Self::Tanz { id: *id },
			InventoryItem::Melee { blade } => {
				Self::Blade { blade: *blade, hand: None, partner: None }
			}
			InventoryItem::Fisticuffs => Self::Fisticuffs,
		}
	}

	fn into_item(self, extra: &mut Vec<InventoryItem>) -> InventoryItem {
		match self {
			Self::Clothing { mesh, material, color, stats } => InventoryItem::Clothing {
				mesh,
				material: character_items::MaterialRefParams::new(material, color),
				stats: stats.unwrap_or_else(|| ClothingStats::generate(mesh, material, color)),
			},
			Self::Firearm { mesh, kit, scales, looks, material, color, bolt, finish, stats } => {
				let spec = FirearmSpec {
					finish: finish.resolve(mesh),
					kit: kit.map(|kit| kit.into_spec(mesh)).unwrap_or_else(|| mesh.concept_kit()),
					scales: scales.unwrap_or(FirearmScales::UNIT),
					looks: looks.unwrap_or_else(|| {
						FirearmLooks::uniform(
							material.unwrap_or(FirearmMaterial::BrushedMetal),
							color.unwrap_or(ItemColor::Natural),
						)
					}),
					bolt: bolt.unwrap_or(BoltMaterial::PlainLaser),
				};
				InventoryItem::Firearm {
					spec,
					stats: stats.unwrap_or_else(|| FirearmStats::generate(&spec)),
				}
			}
			Self::SkillMap { skill, seed } => {
				InventoryItem::skill_map(SkillMapSpec::new(skill, seed))
			}
			Self::Grenade { mesh, stats, recharge } => InventoryItem::Grenade {
				spec: GrenadeSpec { mesh },
				stats: stats.unwrap_or_else(GrenadeStats::standard),
				recharge: GrenadeRecharge { remaining: recharge },
			},
			Self::Tanz { id } => InventoryItem::Tanz { id },
			Self::Blade { blade, .. } => InventoryItem::blade(blade),
			Self::Melee { pair } => {
				let [left, right] = pair.blades();
				extra.push(InventoryItem::blade(left));
				InventoryItem::blade(right)
			}
			Self::Fisticuffs => InventoryItem::Fisticuffs,
		}
	}
}

impl ClothingItemFile {
	fn into_item(self) -> InventoryItem {
		InventoryItem::clothing(self.mesh, self.material, self.color)
	}
}

fn sanitize_selection(
	items: &[InventoryItem],
	indices: impl IntoIterator<Item = usize>,
	slot: InventorySlot,
) -> Vec<usize> {
	let mut selected = Vec::new();
	for index in indices {
		if index >= items.len() {
			continue;
		}
		if items[index].slot() != slot {
			continue;
		}
		if selected.contains(&index) {
			continue;
		}
		if slot == InventorySlot::Tanzes {
			if let Some(id) = items[index].tanz_id() {
				if selected
					.iter()
					.any(|&chosen| items.get(chosen).and_then(InventoryItem::tanz_id) == Some(id))
				{
					continue;
				}
			}
		}
		selected.push(index);
		if selected.len() >= slot.capacity() {
			break;
		}
	}
	selected
}

/// Keep the first valid use of each bag copy and recover a surviving hand
/// if a save contains a missing item, duplicate or incompatible pair.
fn validated_rows(
	items: &[InventoryItem],
	rows: impl IntoIterator<Item = ToolSlot>,
) -> Vec<ToolSlot> {
	let mut used = Vec::new();
	let mut out = Vec::new();
	for row in rows {
		let mut hands = row.hands();
		for side in [1, 0] {
			let Some(id) = hands[side] else { continue };
			match items.get(id).and_then(InventoryItem::grip) {
				_ if used.contains(&id) => hands[side] = None,
				Some(Grip::OneHand) if side == 1 || hands[1] != Some(id) => {}
				Some(Grip::Exclusive) if side == 1 => {
					hands[0] = None;
				}
				_ => hands[side] = None,
			}
		}
		if let Some(row) = ToolSlot::from_hands(hands) {
			used.extend(row.indices());
			out.push(row);
			if out.len() == InventorySlot::Weapons.capacity() {
				break;
			}
		}
	}
	out
}

/// Write `inventories/{id}.json`. Missing parent dirs are created.
pub fn save(root: &SaveRoot, id: CharacterId, inventory: &Inventory) -> Result<(), PersistError> {
	root.ensure_dirs()?;
	let file = InventoryFile {
		version: VERSION,
		id,
		items: inventory.items.iter().map(InventoryItemFile::from_item).collect(),
		clothing: sanitize_selection(
			&inventory.items,
			inventory.clothing.iter().copied(),
			InventorySlot::Clothing,
		),
		weapons: validated_rows(&inventory.items, inventory.weapons.iter().copied())
			.into_iter()
			.map(SavedTool::Row)
			.collect(),
		skills: sanitize_selection(
			&inventory.items,
			inventory.skills.iter().copied(),
			InventorySlot::Skills,
		),
		tanzes: sanitize_selection(
			&inventory.items,
			inventory.tanzes.iter().copied(),
			InventorySlot::Tanzes,
		),
	};
	let json = serde_json::to_string_pretty(&file)?;
	fs::write(root.inventory_path(id), json)?;
	Ok(())
}

/// Load the bag. A missing file is an empty inventory, not an error.
pub fn load(root: &SaveRoot, id: CharacterId) -> Result<Inventory, PersistError> {
	let path = root.inventory_path(id);
	let json = match fs::read_to_string(&path) {
		Ok(json) => json,
		Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
			let mut inventory = Inventory::default();
			inventory.ensure_fisticuffs();
			return Ok(inventory);
		}
		Err(error) => return Err(error.into()),
	};
	let value: serde_json::Value = serde_json::from_str(&json)?;
	let version = value.get("version").and_then(|version| version.as_u64()).unwrap_or(1);
	if version >= 2 {
		let file: InventoryFile = serde_json::from_value(value)?;
		let original_len = file.items.len();
		let mut extra = Vec::new();
		// Old saves put the side and partner on the selected item. Assign all
		// original indices before appending companions from the pre-v7 sets.
		let mut legacy = Vec::with_capacity(original_len);
		let mut items: Vec<_> = file
			.items
			.into_iter()
			.enumerate()
			.map(|(index, item)| {
				let row = match &item {
					InventoryItemFile::Blade { hand, partner, .. } => {
						let other = partner.filter(|&p| p < original_len && p != index);
						let mut hands = [other; 2];
						hands[hand.unwrap_or_default().index()] = Some(index);
						ToolSlot::from_hands(hands).unwrap_or(index.into())
					}
					InventoryItemFile::Melee { .. } => {
						ToolSlot::Pair { left: original_len + extra.len(), right: index }
					}
					_ => index.into(),
				};
				legacy.push(row);
				item.into_item(&mut extra)
			})
			.collect();
		items.append(&mut extra);
		let weapons = validated_rows(
			&items,
			file.weapons.into_iter().filter_map(|saved| match saved {
				SavedTool::Row(row) => Some(row),
				SavedTool::Legacy(i) => legacy.get(i).copied(),
			}),
		);
		let clothing = sanitize_selection(&items, file.clothing, InventorySlot::Clothing);

		let skills = sanitize_selection(&items, file.skills, InventorySlot::Skills);
		let tanzes = sanitize_selection(&items, file.tanzes, InventorySlot::Tanzes);
		let mut inventory = Inventory { items, clothing, weapons, skills, tanzes };

		inventory.dedup_tanz_kinds();
		inventory.ensure_fisticuffs();
		return Ok(inventory);
	}
	let file: InventoryFileV1 = serde_json::from_value(value)?;
	let items: Vec<InventoryItem> =
		file.items.into_iter().map(ClothingItemFile::into_item).collect();
	let clothing = sanitize_selection(&items, file.worn, InventorySlot::Clothing);
	let mut inventory =
		Inventory { items, clothing, weapons: Vec::new(), skills: Vec::new(), tanzes: Vec::new() };
	inventory.ensure_fisticuffs();
	Ok(inventory)
}

pub fn spawn_bag(commands: &mut Commands, host: Entity, inventory: Inventory) -> Entity {
	let bag = commands.spawn(inventory).id();
	commands.entity(host).insert(InventoryUser::carrying(bag));
	bag
}

#[cfg(test)]
mod tests {
	use super::*;
	use character_items::{ClothingMesh, ItemRng};

	#[test]
	fn legacy_pair_split_preserves_slot_and_mixed_hands_round_trip() {
		use character_items::Relic::*;
		let dir = tempfile::tempdir().unwrap();
		let root = SaveRoot::at(dir.path());
		let id = CharacterId(19);
		root.ensure_dirs().unwrap();
		let old = serde_json::json!({
			"version": 6,
			"id": id,
			"items": [
				{"kind":"melee","pair":"red-court"},
				{"kind":"fisticuffs"},
				{"kind":"melee","pair":"night-orchard"}
			],
			"weapons": [0,1]
		});
		fs::write(root.inventory_path(id), old.to_string()).unwrap();
		let mut bag = load(&root, id).unwrap();
		assert_eq!(bag.weapons, [ToolSlot::Pair { left: 3, right: 0 }, ToolSlot::Single(1)]);
		assert_eq!(bag.items.len(), 5);
		assert_eq!(bag.primary_blades(), Some([Some(Kestrel), Some(Regent)]));
		assert_eq!(bag.rank(4), None);
		assert!(bag.choose_tool(0, ToolHand::Left, 4));
		assert_eq!(bag.primary_blades(), Some([Some(Lantern), Some(Regent)]));
		save(&root, id, &bag).unwrap();
		assert_eq!(load(&root, id).unwrap(), bag);
	}

	#[test]
	fn version_seven_preserves_a_left_lead_and_migrates_into_rows() {
		let dir = tempfile::tempdir().unwrap();
		let root = SaveRoot::at(dir.path());
		root.ensure_dirs().unwrap();
		let id = CharacterId(24);
		let old = serde_json::json!({"version":7,"id":id,
    "items":[{"kind":"blade","blade":"regent","hand":"left","partner":2},
       {"kind":"blade","blade":"thorn","hand":"left"},
       {"kind":"blade","blade":"skate","hand":"right"},{"kind":"fisticuffs"}],
    "weapons":[0,1,3]});
		fs::write(root.inventory_path(id), old.to_string()).unwrap();
		let bag = load(&root, id).unwrap();
		assert_eq!(
			bag.weapons,
			[ToolSlot::Pair { left: 0, right: 2 }, ToolSlot::Left(1), ToolSlot::Single(3)]
		);
		save(&root, id, &bag).unwrap();
		assert_eq!(load(&root, id).unwrap(), bag);
		let json = fs::read_to_string(root.inventory_path(id)).unwrap();
		assert!(!json.contains("partner"));
	}

	#[test]
	fn starter_outfit_round_trips() {
		let dir = tempfile::tempdir().expect("tempdir");
		let root = SaveRoot::at(dir.path());
		let id = CharacterId(7);
		let mut rng = ItemRng::from_seed(3);
		let items = rng.random_starter_loadout();
		let inventory = Inventory::with_starter_outfit(items);
		save(&root, id, &inventory).expect("save");
		let loaded = load(&root, id).expect("load");
		assert_eq!(loaded, inventory);
		assert_eq!(loaded.weapons.len(), 3);
		assert_eq!(loaded.equipped_tanzes(), character_items::BASE_STARTER_TANZES.to_vec());
		assert!(loaded.items.iter().any(|item| item.grenade_spec().is_some()));
		assert!(loaded.items[0].clothing_stats().is_some_and(|stats| stats.weight > 0));
		assert!(loaded
			.items
			.iter()
			.any(|item| item.firearm_stats().is_some_and(|stats| stats.damage > 0)));
		assert_eq!(loaded.items.iter().filter(|item| item.is_fisticuffs()).count(), 1);
	}

	#[test]
	fn missing_file_is_normalized_with_fisticuffs() {
		let dir = tempfile::tempdir().expect("tempdir");
		let root = SaveRoot::at(dir.path());
		let loaded = load(&root, CharacterId(1)).expect("load");
		assert_eq!(loaded.items, vec![InventoryItem::Fisticuffs]);
		assert!(loaded.weapons.is_empty());
	}

	#[test]
	fn clothing_labels_are_kebab_case() {
		assert_eq!(ClothingMesh::TankTop.label(), "tank-top");
		let json = serde_json::to_string(&ClothingMesh::TankTop).expect("json");
		assert_eq!(json, "\"tank-top\"");
	}

	#[test]
	fn mixed_bag_round_trips_firearms() {
		let dir = tempfile::tempdir().expect("tempdir");
		let root = SaveRoot::at(dir.path());
		let id = CharacterId(9);
		let items = vec![
			InventoryItem::clothing(
				ClothingMesh::Pants,
				ClothingMaterial::Cloth,
				ItemColor::Natural,
			),
			InventoryItem::firearm(FirearmMesh::Bullpup),
			InventoryItem::firearm(FirearmMesh::Reltor),
		];
		let inventory = Inventory {
			items,
			clothing: vec![0],
			weapons: vec![1.into(), 2.into()],
			skills: Vec::new(),
			tanzes: Vec::new(),
		};
		save(&root, id, &inventory).expect("save");
		let json = fs::read_to_string(root.inventory_path(id)).expect("read");
		assert!(json.contains("\"kind\": \"firearm\""));
		let loaded = load(&root, id).expect("load");
		assert_eq!(loaded.weapons, vec![1.into(), 2.into()]);
		assert_eq!(loaded.items.iter().filter(|item| item.is_fisticuffs()).count(), 1);
		assert!(json.contains("\"stats\""));
	}

	#[test]
	fn v2_file_without_stats_rolls_from_identity() {
		let dir = tempfile::tempdir().expect("tempdir");
		let root = SaveRoot::at(dir.path());
		root.ensure_dirs().expect("dirs");
		let id = CharacterId(11);
		let json = r#"{
			"version": 2,
			"id": "0000000000000000000000000000000b",
			"items": [
				{ "kind": "clothing", "mesh": "pants", "material": "cloth", "color": "natural" },
				{ "kind": "firearm", "mesh": "bullpup" }
			],
			"clothing": [0],
			"weapons": [1]
		}"#;
		fs::write(root.inventory_path(id), json).expect("write");
		let loaded = load(&root, id).expect("load");
		assert_eq!(loaded.items.len(), 3);
		assert_eq!(
			loaded.items[0],
			InventoryItem::clothing(
				ClothingMesh::Pants,
				ClothingMaterial::Cloth,
				ItemColor::Natural
			)
		);
		assert_eq!(loaded.items[1], InventoryItem::firearm(FirearmMesh::Bullpup));
		assert!(loaded.items[2].is_fisticuffs());
		assert_eq!(loaded.clothing, vec![0]);
		assert_eq!(loaded.weapons, vec![1.into()]);
	}

	#[test]
	fn v1_clothing_file_still_loads() {
		let dir = tempfile::tempdir().expect("tempdir");
		let root = SaveRoot::at(dir.path());
		root.ensure_dirs().expect("dirs");
		let id = CharacterId(4);
		let json = r#"{
			"version": 1,
			"id": "00000000000000000000000000000004",
			"items": [
				{ "mesh": "pants", "material": "cloth", "color": "natural" },
				{ "mesh": "tank-top", "material": "cloth", "color": "red" }
			],
			"worn": [0, 1, 1, 99]
		}"#;
		fs::write(root.inventory_path(id), json).expect("write");
		let loaded = load(&root, id).expect("load");
		assert_eq!(loaded.items.len(), 3);
		assert_eq!(loaded.clothing, vec![0, 1]);
		assert!(loaded.weapons.is_empty());
		assert!(loaded.skills.is_empty());
		assert_eq!(loaded.items[0].mesh(), Some(ClothingMesh::Pants));
		assert!(loaded.items[2].is_fisticuffs());
	}

	#[test]
	fn skill_map_round_trips() {
		use character_items::{SkillMapKind, SkillMapSpec};

		let dir = tempfile::tempdir().expect("tempdir");
		let root = SaveRoot::at(dir.path());
		let id = CharacterId(13);
		let items = vec![
			InventoryItem::clothing(
				ClothingMesh::Pants,
				ClothingMaterial::Cloth,
				ItemColor::Natural,
			),
			InventoryItem::skill_map(SkillMapSpec::new(SkillMapKind::Dumbwave, 0xA11A_5EED)),
		];
		let inventory = Inventory {
			items,
			clothing: vec![0],
			weapons: Vec::new(),
			skills: vec![1],
			tanzes: Vec::new(),
		};
		save(&root, id, &inventory).expect("save");
		let json = fs::read_to_string(root.inventory_path(id)).expect("read");
		assert!(json.contains("\"kind\": \"skill-map\""));
		assert!(json.contains("\"dumbwave\""));
		let loaded = load(&root, id).expect("load");
		assert_eq!(loaded.skills, vec![1]);
		assert!(loaded.items.iter().any(InventoryItem::is_fisticuffs));
	}

	#[test]
	fn grenade_round_trips_remaining_recharge() {
		let dir = tempfile::tempdir().expect("tempdir");
		let root = SaveRoot::at(dir.path());
		let id = CharacterId(15);
		let items = vec![InventoryItem::Grenade {
			spec: GrenadeSpec::standard(),
			stats: GrenadeStats::standard(),
			recharge: GrenadeRecharge { remaining: 2.5 },
		}];
		let inventory = Inventory {
			items,
			clothing: Vec::new(),
			weapons: vec![0.into()],
			skills: Vec::new(),
			tanzes: Vec::new(),
		};
		save(&root, id, &inventory).expect("save");
		let json = fs::read_to_string(root.inventory_path(id)).expect("read");
		assert!(json.contains("\"kind\": \"grenade\""));
		assert!(json.contains("2.5"));
		let loaded = load(&root, id).expect("load");
		assert_eq!(loaded.weapons, vec![0.into()]);
		assert_eq!(loaded.items.iter().filter_map(InventoryItem::grenade_spec).count(), 1);
		assert!(loaded.items.iter().any(InventoryItem::is_fisticuffs));
	}

	#[test]
	fn v4_file_without_skills_stays_empty() {
		let dir = tempfile::tempdir().expect("tempdir");
		let root = SaveRoot::at(dir.path());
		root.ensure_dirs().expect("dirs");
		let id = CharacterId(14);
		let json = r#"{
			"version": 4,
			"id": "0000000000000000000000000000000e",
			"items": [
				{ "kind": "clothing", "mesh": "pants", "material": "cloth", "color": "natural" }
			],
			"clothing": [0],
			"weapons": []
		}"#;
		fs::write(root.inventory_path(id), json).expect("write");
		let loaded = load(&root, id).expect("load");
		assert!(loaded.skills.is_empty());
		assert!(loaded.tanzes.is_empty());
		assert_eq!(loaded.clothing, vec![0]);
		assert!(loaded.items.iter().any(InventoryItem::is_fisticuffs));
		assert!(loaded.weapons.is_empty());
	}

	#[test]
	fn fisticuffs_round_trips_and_older_saves_keep_their_primary() {
		let dir = tempfile::tempdir().expect("tempdir");
		let root = SaveRoot::at(dir.path());
		let id = CharacterId(21);
		let inventory = Inventory {
			items: vec![InventoryItem::firearm(FirearmMesh::Bullpup), InventoryItem::Fisticuffs],
			clothing: Vec::new(),
			weapons: vec![1.into(), 0.into()],
			skills: Vec::new(),
			tanzes: Vec::new(),
		};
		save(&root, id, &inventory).expect("save");
		let json = fs::read_to_string(root.inventory_path(id)).expect("read");
		assert!(json.contains("\"kind\": \"fisticuffs\""));
		assert_eq!(load(&root, id).expect("load"), inventory);

		let older = CharacterId(22);
		root.ensure_dirs().expect("dirs");
		fs::write(
			root.inventory_path(older),
			r#"{
			"version": 5,
			"id": "00000000000000000000000000000016",
			"items": [
				{ "kind": "firearm", "mesh": "bullpup" },
				{ "kind": "firearm", "mesh": "reltor" },
				{ "kind": "grenade" }
			],
			"clothing": [],
			"weapons": [0, 1, 2],
			"skills": []
		}"#,
		)
		.expect("write");
		let loaded = load(&root, older).expect("load");
		assert_eq!(loaded.weapons, vec![0.into(), 1.into(), 2.into()]);
		assert_eq!(
			loaded.primary_weapon().and_then(InventoryItem::firearm_mesh),
			Some(FirearmMesh::Bullpup)
		);
		assert_eq!(loaded.items.iter().filter(|item| item.is_fisticuffs()).count(), 1);
		assert!(loaded
			.items
			.iter()
			.enumerate()
			.any(|(index, item)| { item.is_fisticuffs() && loaded.rank(index).is_none() }));
	}

	#[test]
	fn tanz_selection_round_trips() {
		let dir = tempfile::tempdir().expect("tempdir");
		let root = SaveRoot::at(dir.path());
		let id = CharacterId(21);
		let items = vec![
			InventoryItem::tanz(TanzId::HealingSalute),
			InventoryItem::tanz(TanzId::LeftStrafe),
			InventoryItem::tanz(TanzId::RightStrafe),
			InventoryItem::tanz(TanzId::ForwardDash),
		];
		let mut inventory = Inventory {
			items,
			clothing: Vec::new(),
			weapons: Vec::new(),
			skills: Vec::new(),
			tanzes: vec![3, 0, 1],
		};
		inventory.ensure_fisticuffs();
		save(&root, id, &inventory).expect("save");
		let json = fs::read_to_string(root.inventory_path(id)).expect("read");
		assert!(json.contains("\"kind\": \"tanz\""));
		assert!(json.contains("\"healing_salute\""));
		assert_eq!(load(&root, id).expect("load"), inventory);
	}

	#[test]
	fn older_saves_without_tanzes_load_empty() {
		let dir = tempfile::tempdir().expect("tempdir");
		let root = SaveRoot::at(dir.path());
		root.ensure_dirs().expect("dirs");
		let id = CharacterId(22);
		let json = r#"{
			"version": 5,
			"id": "00000000000000000000000000000016",
			"items": [
				{ "kind": "clothing", "mesh": "pants", "material": "cloth", "color": "natural" },
				{ "kind": "tanz", "id": "healing_salute" }
			],
			"clothing": [0],
			"weapons": [],
			"skills": []
		}"#;
		fs::write(root.inventory_path(id), json).expect("write");
		let loaded = load(&root, id).expect("load");
		assert_eq!(loaded.items.len(), 3);
		assert!(loaded.tanzes.is_empty());
		assert_eq!(loaded.items[1].tanz_id(), Some(TanzId::HealingSalute));
		assert!(loaded.items[2].is_fisticuffs());
	}

	#[test]
	fn tanz_selection_drops_malformed_wrong_slot_and_repeats() {
		let dir = tempfile::tempdir().expect("tempdir");
		let root = SaveRoot::at(dir.path());
		root.ensure_dirs().expect("dirs");
		let id = CharacterId(23);
		let json = r#"{
			"version": 6,
			"id": "00000000000000000000000000000017",
			"items": [
				{ "kind": "clothing", "mesh": "pants", "material": "cloth", "color": "natural" },
				{ "kind": "tanz", "id": "left_strafe" },
				{ "kind": "tanz", "id": "right_strafe" },
				{ "kind": "tanz", "id": "left_strafe" }
			],
			"clothing": [0],
			"weapons": [],
			"skills": [],
			"tanzes": [99, 0, 1, 1, 2, 3]
		}"#;
		fs::write(root.inventory_path(id), json).expect("write");
		let loaded = load(&root, id).expect("load");
		assert_eq!(loaded.items.len(), 4, "duplicate Tanz kinds are dropped from the bag");
		assert_eq!(loaded.tanzes, vec![1, 2]);
		assert_eq!(loaded.equipped_tanzes(), vec![TanzId::LeftStrafe, TanzId::RightStrafe]);
		assert!(loaded.items[3].is_fisticuffs());
	}

	#[test]
	fn standalone_specs_read_old_finishes_and_preserve_explicit_restyles() {
		use character_items::firearm::Finish;
		for &body in FirearmMesh::VALUES {
			let spec = FirearmSpec::from_mesh(body);
			let mut json = serde_json::to_value(spec).unwrap();
			json["finish"] = "original".into();
			assert_eq!(serde_json::from_value::<FirearmSpec>(json.clone()).unwrap(), spec);
			json.as_object_mut().unwrap().remove("finish");
			assert_eq!(serde_json::from_value::<FirearmSpec>(json).unwrap(), spec);
			for finish in Finish::ALL {
				let styled = FirearmSpec { finish, ..spec };
				let encoded = serde_json::to_value(styled).unwrap();
				assert_eq!(serde_json::from_value::<FirearmSpec>(encoded).unwrap(), styled);
			}
		}
	}

	#[test]
	fn legacy_firearms_upgrade_without_rerolling_or_reordering_the_bag() {
		use character_items::firearm::Finish;
		let dir = tempfile::tempdir().unwrap();
		let root = SaveRoot::at(dir.path());
		let id = CharacterId(72);
		let mut spec = FirearmSpec::from_mesh(FirearmMesh::Snailer);
		spec.kit.sight = FirearmSight::Leskop;
		let mut gun = InventoryItem::from_firearm_spec(spec);
		if let InventoryItem::Firearm { stats, .. } = &mut gun {
			stats.damage = 101;
		}
		let mut bag =
			Inventory::with_starter_outfit(vec![gun, InventoryItem::firearm(FirearmMesh::Reltor)]);
		bag.ensure_fisticuffs();
		save(&root, id, &bag).unwrap();
		let file = root.inventory_path(id);
		let mut json: serde_json::Value =
			serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
		json["items"][0]["finish"] = "original".into();
		json["items"][1].as_object_mut().unwrap().remove("finish");
		fs::write(&file, serde_json::to_vec(&json).unwrap()).unwrap();
		let loaded = load(&root, id).unwrap();
		assert_eq!(loaded, bag);
		let first = loaded.primary_weapon().unwrap();
		assert_eq!(first.firearm_spec().unwrap().finish, Finish::Tern);
		assert!(first.name().ends_with("Tern"));
		save(&root, id, &loaded).unwrap();
		let upgraded: serde_json::Value =
			serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
		assert_eq!(upgraded["items"][0]["finish"], "tern");
		assert_eq!(upgraded["items"][1]["finish"], "sandpiper");
		assert_eq!(load(&root, id).unwrap(), bag);
	}

	#[test]
	fn finish_persists_in_inventory_file() {
		let dir = tempfile::tempdir().unwrap();
		let root = SaveRoot::at(dir.path());
		let id = CharacterId(73);
		let mut spec = FirearmSpec::from_mesh(FirearmMesh::Bullpup);
		spec.finish = character_items::firearm::Finish::Sandpiper;
		let mut bag = Inventory::with_starter_outfit(vec![InventoryItem::from_firearm_spec(spec)]);
		bag.ensure_fisticuffs();
		save(&root, id, &bag).unwrap();
		assert_eq!(load(&root, id).unwrap(), bag);
	}
}
