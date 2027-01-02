//! Shared inventory layout: Clothing, Tools, Skill Maps, Tanzes, Lubikan.
//!
//! Character generation and the character-menu Inventory modal lower to the
//! same [`MenuNode`] tree. Generation is [`InventoryLayoutMode::ReadOnly`]
//! (view + Continue). The modal is [`InventoryLayoutMode::Interactive`]
//! (equip + drop). Each equippable section stacks an equipped pane over that
//! section's unequipped catalog. Lubikans use their ledger-owned ordered
//! queue, including the always-equipped Self. Tools is a UI grouping; the domain slot stays Weapons. Tanz tiles
//! reuse pose-capture catalog keys from `tanz-user`.

use character_items::{
	icon_catalog_key_for_label, self_lubikan_catalog_key, Inventory, InventoryItem, InventorySlot,
	SELF_LUBIKAN_CAPTURE_LABEL, WORN_CLOTHING_LIMIT,
};
use character_ui_menu::{
	AssetOption, EquipmentChoice, GridCatalogChoice, InventorySection, MenuNode,
	OrderedEquipmentRow, PreviewColor, ThumbnailCamera,
};
use lubikans::{LubikanAccountId, LubikanCatalog, LubikanOrder};
use std::time::Duration;
use tanz_user::TanzPose;

use crate::event::MenuEvent;

pub const INVENTORY_LABEL: &str = "Inventory";
pub const STARTER_KIT_LABEL: &str = "Starter Kit";
pub const TOOLS_LABEL: &str = "Tools";
pub const EQUIPPED_LABEL: &str = "Equipped";
pub const LUBIKAN_LABEL: &str = "Lubikan";

/// Equip / drop policy for one inventory layout instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryLayoutMode {
	/// Character-menu modal: tiles toggle wear / queue and can drop.
	Interactive,
	/// Character-generation Starter Kit: view only.
	ReadOnly,
}

impl InventoryLayoutMode {
	pub const fn allows_equip(self) -> bool {
		matches!(self, Self::Interactive)
	}

	pub const fn allows_drop(self) -> bool {
		matches!(self, Self::Interactive)
	}

	pub const fn allows(self, event: MenuEvent) -> bool {
		match event {
			MenuEvent::ToggleInventory(_)
			| MenuEvent::EquipInventory(_)
			| MenuEvent::AssignInventorySlot { .. }
			| MenuEvent::UnequipInventory(_)
			| MenuEvent::MoveEquippedInventory { .. }
			| MenuEvent::MoveLubikan { .. }
			| MenuEvent::AssignLubikanSlot { .. } => self.allows_equip(),
			MenuEvent::DropInventory(_) => self.allows_drop(),
			_ => false,
		}
	}
}

/// Scene-capture the layout waits on before painting tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryIconNeed {
	pub key: u64,
	pub silhouette: bool,
}

impl InventoryIconNeed {
	pub fn shaded(key: u64) -> Self {
		Self { key, silhouette: false }
	}

	pub fn silhouette(key: u64) -> Self {
		Self { key, silhouette: true }
	}
}

/// Whether the shared inventory should still show the loading wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryPaint {
	Loading,
	Ready,
}

/// Give up and paint placeholders rather than spin forever.
pub const INVENTORY_CAPTURE_TIMEOUT: Duration = Duration::from_secs(45);

/// Loading until every required capture reports filled or failed, or timeout.
pub fn inventory_paint_state(
	reported: impl IntoIterator<Item = bool>,
	waited: Duration,
	timeout: Duration,
) -> InventoryPaint {
	let reported: Vec<bool> = reported.into_iter().collect();
	if reported.iter().all(|&done| done) || waited >= timeout {
		InventoryPaint::Ready
	} else {
		InventoryPaint::Loading
	}
}

/// One sectioned inventory tree plus the chrome title and interactivity.
#[derive(Clone, Debug, PartialEq)]
pub struct InventoryLayout {
	pub title: &'static str,
	pub mode: InventoryLayoutMode,
	pub node: MenuNode<MenuEvent>,
	/// Scene captures used by the inventory tiles.
	pub captures: Vec<InventoryIconNeed>,
}

impl InventoryLayout {
	/// Read-only grant screen. Title is [`STARTER_KIT_LABEL`].
	pub fn starter_kit(items: impl Into<Vec<InventoryItem>>) -> Self {
		let inventory = Inventory::with_starter_outfit(items.into());
		Self::from_inventory(STARTER_KIT_LABEL, InventoryLayoutMode::ReadOnly, &inventory)
	}

	/// Interactive character-menu overlay. Title is [`INVENTORY_LABEL`].
	pub fn character_menu(inventory: &Inventory) -> Self {
		Self::from_inventory(INVENTORY_LABEL, InventoryLayoutMode::Interactive, inventory)
	}

	pub fn from_inventory(
		title: &'static str,
		mode: InventoryLayoutMode,
		inventory: &Inventory,
	) -> Self {
		Self::with_lubikans(title, mode, inventory, &LubikanOrder::default(), None, None)
	}

	pub fn character_menu_with_lubikans(inventory: &Inventory, lubikans: &LubikanOrder) -> Self {
		Self::character_menu_with_lubikan_catalog(inventory, lubikans, None)
	}

	pub fn character_menu_with_lubikan_catalog(
		inventory: &Inventory,
		lubikans: &LubikanOrder,
		catalog: Option<&LubikanCatalog>,
	) -> Self {
		Self::for_picker(inventory, lubikans, catalog, None)
	}

	fn with_lubikans(
		title: &'static str,
		mode: InventoryLayoutMode,
		inventory: &Inventory,
		lubikans: &LubikanOrder,
		catalog: Option<&LubikanCatalog>,
		tool_slot: Option<usize>,
	) -> Self {
		Self {
			title,
			mode,
			node: inventory_node(title, inventory, lubikans, catalog, mode, tool_slot),
			captures: Self::capture_needs(inventory, lubikans, catalog),
		}
	}

	/// Only the interactive picker offers hand changes. Starter and inspection
	/// screens keep the item's own name and stats.
	pub fn for_picker(
		inventory: &Inventory,
		lubikans: &LubikanOrder,
		catalog: Option<&LubikanCatalog>,
		tool_slot: Option<usize>,
	) -> Self {
		Self::with_lubikans(
			INVENTORY_LABEL,
			InventoryLayoutMode::Interactive,
			inventory,
			lubikans,
			catalog,
			tool_slot,
		)
	}

	/// Captures tracked while the menu waits to paint its item art.
	pub fn capture_needs(
		inventory: &Inventory,
		lubikans: &LubikanOrder,
		catalog: Option<&LubikanCatalog>,
	) -> Vec<InventoryIconNeed> {
		let mut captures = required_captures_for(inventory);
		captures.extend(lubikans.accounts().iter().filter_map(|account| {
			lubikan_icon_key(*account, catalog).map(InventoryIconNeed::silhouette)
		}));
		captures
	}

	/// Keep ledger accounts distinct from bag indices while sharing the ordered UI.
	pub fn lubikan_item_key(
		inventory: &Inventory,
		order: &LubikanOrder,
		account: LubikanAccountId,
	) -> Option<usize> {
		order.catalog_index(account).map(|index| inventory.items.len() + index)
	}

	pub fn allows(&self, event: MenuEvent) -> bool {
		self.mode.allows(event)
	}

	/// Clothing / Tools / Skill Maps / Tanzes / Lubikan in that order.
	pub fn section_labels(&self) -> Vec<&'static str> {
		section_labels(&self.node)
	}

	/// Return one page body by its shared typed section key.
	pub fn section_node(&self, section: InventorySection) -> Option<&MenuNode<MenuEvent>> {
		let MenuNode::Section { children, .. } = &self.node else {
			return None;
		};
		children.iter().find(|child| {
			matches!(child,
				MenuNode::Section { label, .. } if *label == section.label()
			)
		})
	}
}

fn required_captures_for(inventory: &Inventory) -> Vec<InventoryIconNeed> {
	let mut needs = vec![InventoryIconNeed::silhouette(self_lubikan_catalog_key())];
	for item in &inventory.items {
		if matches!(item, InventoryItem::SkillMap { .. }) {
			continue;
		}
		if let Some(id) = item.tanz_id() {
			needs.push(InventoryIconNeed::silhouette(TanzPose(id).icon_catalog_key()));
			continue;
		}
		if let Some(key) = item.icon_catalog_key() {
			if item.catalog_thumb_is_silhouette() {
				needs.push(InventoryIconNeed::silhouette(key));
			}
			needs.push(InventoryIconNeed::shaded(key));
		}
	}
	needs
}

fn inventory_node(
	title: &'static str,
	inventory: &Inventory,
	lubikans: &LubikanOrder,
	catalog: Option<&LubikanCatalog>,
	mode: InventoryLayoutMode,
	tool_slot: Option<usize>,
) -> MenuNode<MenuEvent> {
	MenuNode::section(
		title,
		MenuNode::fragment([
			typed_section(
				"Clothing",
				equipped_row("Clothing", WORN_CLOTHING_LIMIT, inventory, mode, |index, item| {
					clothing_tile(inventory, index, item, mode)
				}),
				clothing_catalog(inventory, mode),
			),
			typed_section(
				TOOLS_LABEL,
				tool_rows(inventory, mode),
				tools_catalog(inventory, mode, tool_slot),
			),
			typed_section(
				InventorySlot::Skills.label(),
				equipped_row(
					InventorySlot::Skills.label(),
					InventorySlot::Skills.capacity(),
					inventory,
					mode,
					|index, item| skills_tile(inventory, index, item, mode),
				),
				skills_catalog(inventory, mode),
			),
			typed_section(
				InventorySlot::Tanzes.label(),
				equipped_row(
					InventorySlot::Tanzes.label(),
					InventorySlot::Tanzes.capacity(),
					inventory,
					mode,
					|index, item| tanz_tile(inventory, index, item, mode),
				),
				tanz_catalog(inventory, mode),
			),
			lubikan_section(inventory, lubikans, catalog, mode),
		]),
	)
}

/// One typed slot: navy equipped pane stacked over the unequipped catalog.
fn typed_section(
	label: &'static str,
	equipped: OrderedEquipmentRow<MenuEvent>,
	unequipped: MenuNode<MenuEvent>,
) -> MenuNode<MenuEvent> {
	MenuNode::section(
		label,
		MenuNode::fragment([MenuNode::ordered_equipment([equipped]), unequipped]),
	)
}

fn interactive_event(mode: InventoryLayoutMode, event: MenuEvent) -> Option<MenuEvent> {
	mode.allows(event).then_some(event)
}

fn clothing_tile(
	inventory: &Inventory,
	index: usize,
	item: &InventoryItem,
	mode: InventoryLayoutMode,
) -> Option<GridCatalogChoice<MenuEvent>> {
	let mesh = item.mesh()?;
	let asset = mesh.asset();
	let rank = inventory.rank(index);
	Some(GridCatalogChoice {
		silhouette: None,
		label: item.name(),
		detail: item.catalog_detail(),
		path: asset.path,
		thumbnail_camera: asset.thumbnail_camera,
		preview: PreviewColor::of(item.material()?.color),
		image_key: item.icon_catalog_key(),
		selected: rank.is_some(),
		rank,
		item_key: Some(index),
		event: interactive_event(mode, MenuEvent::EquipInventory(index)),
	})
}

fn tools_tile(
	inventory: &Inventory,
	index: usize,
	item: &InventoryItem,
	mode: InventoryLayoutMode,
) -> Option<GridCatalogChoice<MenuEvent>> {
	if item.firearm_mesh().is_none() && item.grenade_spec().is_none() && !item.is_melee() {
		return None;
	}
	let rank = inventory.rank(index);
	let (path, thumbnail_camera) = match item.firearm_mesh() {
		Some(mesh) => {
			let asset = mesh.asset();
			(item.path(), asset.thumbnail_camera)
		}
		None => (item.path(), ThumbnailCamera::DEFAULT),
	};
	Some(GridCatalogChoice {
		silhouette: None,
		label: item.name(),
		detail: item.catalog_detail(),
		path,
		thumbnail_camera,
		preview: PreviewColor::WHITE,
		image_key: item.icon_catalog_key(),
		selected: rank.is_some(),
		rank,
		item_key: Some(index),
		event: interactive_event(mode, MenuEvent::EquipInventory(index)),
	})
}

fn skills_tile(
	inventory: &Inventory,
	index: usize,
	item: &InventoryItem,
	mode: InventoryLayoutMode,
) -> Option<GridCatalogChoice<MenuEvent>> {
	let spec = item.skill_map_spec()?;
	let [red, green, blue] = spec.kind.preview_srgb();
	let rank = inventory.rank(index);
	Some(GridCatalogChoice {
		silhouette: None,
		label: item.name(),
		detail: item.catalog_detail(),
		path: item.path(),
		thumbnail_camera: ThumbnailCamera::DEFAULT,
		preview: PreviewColor::srgb(red, green, blue),
		image_key: item.icon_catalog_key(),
		selected: rank.is_some(),
		rank,
		item_key: Some(index),
		event: interactive_event(mode, MenuEvent::EquipInventory(index)),
	})
}

fn tanz_tile(
	inventory: &Inventory,
	index: usize,
	item: &InventoryItem,
	mode: InventoryLayoutMode,
) -> Option<GridCatalogChoice<MenuEvent>> {
	let id = item.tanz_id()?;
	let rank = inventory.rank(index);
	Some(GridCatalogChoice {
		silhouette: Some(character_ui_menu::SilhouetteInk::Tanz),
		label: item.name(),
		detail: item.catalog_detail(),
		path: item.path(),
		thumbnail_camera: ThumbnailCamera::DEFAULT,
		preview: PreviewColor::WHITE,
		image_key: Some(TanzPose(id).icon_catalog_key()),
		selected: rank.is_some(),
		rank,
		item_key: Some(index),
		event: interactive_event(mode, MenuEvent::EquipInventory(index)),
	})
}

fn equipment_choice(
	index: usize,
	tile: GridCatalogChoice<MenuEvent>,
	mode: InventoryLayoutMode,
) -> EquipmentChoice<MenuEvent> {
	EquipmentChoice {
		tool_cell: None,
		item_key: index,
		tile,
		unequip: interactive_event(mode, MenuEvent::UnequipInventory(index)),
		move_left: interactive_event(mode, MenuEvent::MoveEquippedInventory { index, delta: -1 }),
		move_right: interactive_event(mode, MenuEvent::MoveEquippedInventory { index, delta: 1 }),
	}
}

fn equipped_row<F>(
	label: &'static str,
	capacity: usize,
	inventory: &Inventory,
	mode: InventoryLayoutMode,
	mut tile: F,
) -> OrderedEquipmentRow<MenuEvent>
where
	F: FnMut(usize, &InventoryItem) -> Option<GridCatalogChoice<MenuEvent>>,
{
	let slot = match label {
		"Skill Maps" => InventorySlot::Skills,
		"Tanzes" => InventorySlot::Tanzes,
		_ => InventorySlot::Clothing,
	};
	let choices = inventory
		.selected(slot)
		.filter_map(|index| {
			let item = inventory.items.get(index)?;
			tile(index, item).map(|choice| equipment_choice(index, choice, mode))
		})
		.collect();
	OrderedEquipmentRow { label, capacity, choices }
}

fn clothing_catalog(inventory: &Inventory, mode: InventoryLayoutMode) -> MenuNode<MenuEvent> {
	MenuNode::grid_catalog(
		"Clothing",
		WORN_CLOTHING_LIMIT,
		inventory
			.items
			.iter()
			.enumerate()
			.filter_map(|(index, item)| clothing_tile(inventory, index, item, mode)),
	)
}

fn tool_rows(inventory: &Inventory, mode: InventoryLayoutMode) -> OrderedEquipmentRow<MenuEvent> {
	let mut choices = Vec::new();
	for (pos, row) in inventory.weapons.iter().enumerate() {
		for (side, index) in row.hands().into_iter().enumerate() {
			let Some(index) = index else { continue };
			let Some(item) = inventory.items.get(index) else { continue };
			let Some(mut tile) = tools_tile(inventory, index, item, mode) else { continue };
			let split = mode.allows_equip() && item.grip() == Some(character_items::Grip::OneHand);
			if split {
				tile.detail.clear();
				tile.label = format!("{}  {}", if side == 0 { "L" } else { "R" }, item.name());
			}
			let mut choice = equipment_choice(index, tile, mode);
			choice.tool_cell = split.then_some(pos * 2 + side);
			choices.push(choice);
		}
	}
	OrderedEquipmentRow { label: TOOLS_LABEL, capacity: InventorySlot::Weapons.capacity(), choices }
}

fn tools_catalog(
	inventory: &Inventory,
	mode: InventoryLayoutMode,
	tool_slot: Option<usize>,
) -> MenuNode<MenuEvent> {
	MenuNode::grid_catalog(
		TOOLS_LABEL,
		InventorySlot::Weapons.capacity(),
		inventory.items.iter().enumerate().filter_map(|(index, item)| {
			let mut tile = tools_tile(inventory, index, item, mode)?;
			if let Some(cell) = tool_slot {
				let position = cell / 2;
				let side = cell % 2;
				let hands = inventory.weapons.get(position).map(|r| r.hands()).unwrap_or_default();
				let target = if side == 0 { "Left" } else { "Right" };
				let action = if item.grip() == Some(character_items::Grip::Exclusive) {
					if hands.contains(&Some(index)) {
						"Clear slot"
					} else if tile.rank.is_some() && position == inventory.weapons.len() {
						"Move slot"
					} else if tile.rank.is_some() {
						"Swap slots"
					} else {
						"Whole slot"
					}
				} else if hands[side] == Some(index) {
					if hands[1 - side].is_some() {
						"Clear hand"
					} else {
						"Equipped"
					}
				} else if hands[1 - side] == Some(index) {
					"Swap hands"
				} else {
					target
				};
				if action != target {
					tile.label = format!("{action} · {}", tile.label);
				}
				tile.detail =
					if let Some(rank) = tile.rank.filter(|&rank| rank as usize != position + 1) {
						format!("From slot {rank}")
					} else {
						format!("Slot {} · {target}", position + 1)
					};
			}
			Some(tile)
		}),
	)
}

fn skills_catalog(inventory: &Inventory, mode: InventoryLayoutMode) -> MenuNode<MenuEvent> {
	MenuNode::grid_catalog(
		InventorySlot::Skills.label(),
		InventorySlot::Skills.capacity(),
		inventory
			.items
			.iter()
			.enumerate()
			.filter_map(|(index, item)| skills_tile(inventory, index, item, mode)),
	)
}

fn tanz_catalog(inventory: &Inventory, mode: InventoryLayoutMode) -> MenuNode<MenuEvent> {
	MenuNode::grid_catalog(
		InventorySlot::Tanzes.label(),
		InventorySlot::Tanzes.capacity(),
		inventory
			.items
			.iter()
			.enumerate()
			.filter_map(|(index, item)| tanz_tile(inventory, index, item, mode)),
	)
}

fn lubikan_icon_key(account: LubikanAccountId, catalog: Option<&LubikanCatalog>) -> Option<u64> {
	catalog?.get(account.definition())?.silhouette.map(icon_catalog_key_for_label)
}

fn lubikan_section(
	inventory: &Inventory,
	order: &LubikanOrder,
	catalog: Option<&LubikanCatalog>,
	mode: InventoryLayoutMode,
) -> MenuNode<MenuEvent> {
	let choices = order
		.accounts()
		.iter()
		.copied()
		.enumerate()
		.filter_map(|(position, account)| {
			let item_key = InventoryLayout::lubikan_item_key(inventory, order, account)?;
			let is_self = account.is_self();
			let definition = account.definition();
			let image_key = if is_self {
				Some(self_lubikan_catalog_key())
			} else {
				lubikan_icon_key(account, catalog)
			};
			Some(EquipmentChoice {
				tool_cell: None,
				item_key,
				tile: GridCatalogChoice {
					silhouette: Some(character_ui_menu::SilhouetteInk::Lubikan),
					label: definition
						.display_name(catalog.and_then(|catalog| catalog.label(definition))),
					detail: String::from(if is_self { "Always equipped" } else { "Equipped" }),
					path: if is_self { SELF_LUBIKAN_CAPTURE_LABEL } else { "" },
					thumbnail_camera: ThumbnailCamera::DEFAULT,
					preview: PreviewColor::WHITE,
					image_key,
					selected: true,
					rank: u8::try_from(position + 1).ok(),
					item_key: Some(item_key),
					event: interactive_event(mode, MenuEvent::MoveLubikan { account, delta: 0 }),
				},
				// Owned accounts remain in the queue. Self cannot be removed or dropped.
				unequip: None,
				move_left: interactive_event(mode, MenuEvent::MoveLubikan { account, delta: -1 }),
				move_right: interactive_event(mode, MenuEvent::MoveLubikan { account, delta: 1 }),
			})
		})
		.collect();
	MenuNode::section(
		LUBIKAN_LABEL,
		MenuNode::ordered_equipment([OrderedEquipmentRow {
			label: LUBIKAN_LABEL,
			capacity: order.accounts().len().max(1),
			choices,
		}]),
	)
}

fn section_labels(node: &MenuNode<MenuEvent>) -> Vec<&'static str> {
	let MenuNode::Section { children, .. } = node else {
		return Vec::new();
	};
	children
		.iter()
		.filter_map(|child| match child {
			MenuNode::Section { label, .. } => Some(*label),
			_ => None,
		})
		.collect()
}

#[cfg(test)]
mod tests {
	use super::{InventoryLayout, InventoryLayoutMode, STARTER_KIT_LABEL};
	use crate::MenuEvent;
	use character_items::{
		self_lubikan_catalog_key, ClothingMaterial, ClothingMesh, FirearmMesh, Inventory,
		InventoryItem, ItemColor, ItemRng, SkillMapKind, SkillMapSpec, STARTER_CLOTHING_COUNT,
	};
	use character_ui_menu::MenuNode;

	/// Test-only bag large enough that Clothing + Tools overflow a short pane
	/// even at four 52px-thumb columns. Never used by generation or the real
	/// Starter Kit.
	fn overflow_inventory_items() -> Vec<InventoryItem> {
		let mut items: Vec<InventoryItem> = ClothingMesh::VALUES
			.iter()
			.copied()
			.map(|mesh| InventoryItem::clothing(mesh, ClothingMaterial::Cloth, ItemColor::Natural))
			.collect();
		items.extend(FirearmMesh::VALUES.iter().copied().map(InventoryItem::firearm));
		items.push(InventoryItem::standard_grenade());
		items.push(InventoryItem::Fisticuffs);
		items.push(InventoryItem::skill_map(SkillMapSpec::new(SkillMapKind::Fireball, 1)));
		items.push(InventoryItem::skill_map(SkillMapSpec::new(SkillMapKind::Dumbwave, 2)));
		items
	}

	fn sample_items() -> Vec<InventoryItem> {
		vec![
			InventoryItem::clothing(ClothingMesh::Pants, ClothingMaterial::Cloth, ItemColor::Red),
			InventoryItem::firearm(FirearmMesh::Bullpup),
			InventoryItem::standard_grenade(),
			InventoryItem::skill_map(SkillMapSpec::new(SkillMapKind::Fireball, 1)),
			InventoryItem::tanz(character_items::TanzId::HealingSalute),
		]
	}

	#[test]
	fn both_instances_share_the_four_section_headers() {
		let items = sample_items();
		let starter = InventoryLayout::starter_kit(items.clone());
		let menu = InventoryLayout::character_menu(&Inventory::with_starter_outfit(items));
		assert_eq!(
			starter.section_labels(),
			["Clothing", "Tools", "Skill Maps", "Tanzes", "Lubikan"]
		);
		assert_eq!(starter.section_labels(), menu.section_labels());
		assert_eq!(starter.title, STARTER_KIT_LABEL);
		assert_eq!(menu.title, "Inventory");
		assert_eq!(starter.mode, InventoryLayoutMode::ReadOnly);
		assert_eq!(menu.mode, InventoryLayoutMode::Interactive);
	}

	#[test]
	fn shared_section_keys_resolve_the_inventory_pages_in_order() {
		let layout =
			InventoryLayout::character_menu(&Inventory::with_starter_outfit(sample_items()));
		assert_eq!(
			character_ui_menu::InventorySection::ALL.map(|section| {
				layout.section_node(section).and_then(|node| match node {
					MenuNode::Section { label, .. } => Some(*label),
					_ => None,
				})
			}),
			[Some("Clothing"), Some("Tools"), Some("Skill Maps"), Some("Tanzes"), Some("Lubikan"),]
		);
	}

	#[test]
	fn lubikan_inventory_uses_registered_name_and_silhouette() -> anyhow::Result<()> {
		use character_ui_menu::InventorySection;
		use lubikans::{
			LubikanCatalog, LubikanDefinition, LubikanDefinitionId, LubikanLedger, LubikanOrder,
		};

		let mut catalog = LubikanCatalog::default();
		let mut ledger = LubikanLedger::default();
		let form = LubikanDefinition::new(LubikanDefinitionId::from_raw(1), 100.0, 25.0)
			.with_label("Bikanwarda (Ward)")
			.with_silhouette("bikanwarda-ward");
		catalog.register(form);
		ledger.ensure_owned(form);
		let inventory = Inventory::with_starter_outfit(Vec::new());
		let order = LubikanOrder::from_ledger(&ledger);
		let layout = InventoryLayout::character_menu_with_lubikan_catalog(
			&inventory,
			&order,
			Some(&catalog),
		);
		let Some(MenuNode::Section { children, .. }) =
			layout.section_node(InventorySection::Lubikan)
		else {
			anyhow::bail!("missing Lubikan section");
		};
		let Some(MenuNode::OrderedEquipment { rows }) = children.first() else {
			anyhow::bail!("missing ordered equipment");
		};
		let tiles = &rows[0].choices;
		assert_eq!(tiles[0].tile.label, "Self");
		assert_eq!(tiles[1].tile.label, "Bikanwarda (Ward)");
		let key = character_items::icon_catalog_key_for_label("bikanwarda-ward");
		assert_eq!(tiles[1].tile.image_key, Some(key));
		assert!(layout.captures.contains(&super::InventoryIconNeed::silhouette(key)));
		Ok(())
	}

	#[test]
	fn read_only_mode_rejects_equip_and_drop() {
		let layout = InventoryLayout::starter_kit(sample_items());
		assert!(!layout.allows(MenuEvent::ToggleInventory(0)));
		assert!(!layout.allows(MenuEvent::EquipInventory(0)));
		assert!(!layout.allows(MenuEvent::AssignInventorySlot {
			hand: Some(character_items::ToolHand::Right),
			slot: character_items::InventorySlot::Weapons,
			position: 0,
			index: 0,
		}));
		assert!(!layout.allows(MenuEvent::AssignLubikanSlot {
			position: 0,
			account: lubikans::LubikanAccountId::SELF,
		}));
		assert!(!layout.allows(MenuEvent::UnequipInventory(0)));
		assert!(!layout.allows(MenuEvent::MoveEquippedInventory { index: 0, delta: 1 }));
		assert!(!layout.allows(MenuEvent::DropInventory(0)));
		assert!(!layout.allows(MenuEvent::Save));
		assert!(!InventoryLayoutMode::ReadOnly.allows_equip());
		assert!(!InventoryLayoutMode::ReadOnly.allows_drop());
	}

	#[test]
	fn interactive_mode_allows_equip_and_drop() {
		let inventory = Inventory::with_starter_outfit(sample_items());
		let layout = InventoryLayout::character_menu(&inventory);
		assert!(layout.allows(MenuEvent::ToggleInventory(0)));
		assert!(layout.allows(MenuEvent::EquipInventory(0)));
		assert!(layout.allows(MenuEvent::AssignInventorySlot {
			hand: Some(character_items::ToolHand::Right),
			slot: character_items::InventorySlot::Weapons,
			position: 0,
			index: 0,
		}));
		assert!(layout.allows(MenuEvent::AssignLubikanSlot {
			position: 0,
			account: lubikans::LubikanAccountId::SELF,
		}));
		assert!(layout.allows(MenuEvent::UnequipInventory(0)));
		assert!(layout.allows(MenuEvent::MoveEquippedInventory { index: 0, delta: -1 }));
		assert!(layout.allows(MenuEvent::DropInventory(0)));
		assert!(InventoryLayoutMode::Interactive.allows_equip());
		assert!(InventoryLayoutMode::Interactive.allows_drop());
	}

	#[test]
	fn overflow_bag_has_more_tiles_than_a_short_viewport() {
		let items = overflow_inventory_items();
		let layout = InventoryLayout::starter_kit(items);
		let MenuNode::Section { children, .. } = &layout.node else {
			panic!("starter kit must be a section");
		};
		let tiles: usize = children
			.iter()
			.map(|child| match child {
				MenuNode::Section { children, .. } => children
					.iter()
					.map(|inner| match inner {
						MenuNode::GridCatalog { choices, .. } => choices.len(),
						MenuNode::OrderedEquipment { rows } => {
							rows.iter().map(|row| row.choices.len()).sum()
						}
						_ => 0,
					})
					.sum(),
				_ => 0,
			})
			.sum();
		// Shared inventory is four 52px-thumb columns. 12 clothing + 5
		// firearms + 1 grenade + 2 skill maps is ~20 tiles → at least five
		// rows, plus four section headers. A 400px pane cannot show that.
		assert!(tiles >= 18, "overflow bag should have many tiles, got {tiles}");
	}

	fn clothing_tile_count(layout: &InventoryLayout) -> usize {
		let MenuNode::Section { children, .. } = &layout.node else {
			return 0;
		};
		let mut count = 0;
		for child in children {
			let MenuNode::Section { label: "Clothing", children } = child else {
				continue;
			};
			for inner in children {
				match inner {
					MenuNode::OrderedEquipment { .. } => {}
					MenuNode::GridCatalog { choices, .. } => count += choices.len(),
					_ => {}
				}
			}
		}
		count
	}

	fn section_body<'a>(
		layout: &'a InventoryLayout,
		label: &'static str,
	) -> &'a [MenuNode<MenuEvent>] {
		let MenuNode::Section { children, .. } = &layout.node else {
			panic!("inventory must be a section");
		};
		children
			.iter()
			.find_map(|child| match child {
				MenuNode::Section { label: section, children } if *section == label => {
					Some(children.as_slice())
				}
				_ => None,
			})
			.unwrap_or_else(|| panic!("{label} section"))
	}

	#[test]
	fn each_equippable_section_keeps_equipped_items_in_its_catalog() {
		let layout =
			InventoryLayout::character_menu(&Inventory::with_starter_outfit(sample_items()));
		for label in ["Clothing", "Tools", "Skill Maps", "Tanzes"] {
			let body = section_body(&layout, label);
			assert!(
				matches!(body, [MenuNode::OrderedEquipment { .. }, MenuNode::GridCatalog { .. }]),
				"{label} must stack equipped over unequipped, got {body:?}"
			);
			let MenuNode::OrderedEquipment { rows } = &body[0] else {
				unreachable!();
			};
			assert_eq!(rows.len(), 1);
			assert_eq!(rows[0].label, label);
			let MenuNode::GridCatalog { choices, .. } = &body[1] else {
				unreachable!();
			};
			for equipped in &rows[0].choices {
				assert!(
					choices.iter().any(|choice| {
						choice.item_key == Some(equipped.item_key) && choice.selected
					}),
					"{label} catalog must retain each equipped item as checked"
				);
			}
		}
		let lubikan = section_body(&layout, "Lubikan");
		assert!(
			matches!(lubikan, [MenuNode::OrderedEquipment { .. }]),
			"Lubikans use the same ordered equipped pane"
		);
	}

	#[test]
	fn fisticuffs_capture_is_required_before_the_layout_paints() {
		use super::InventoryIconNeed;
		use character_items::fisticuffs_catalog_key;

		let items = vec![
			InventoryItem::clothing(ClothingMesh::Pants, ClothingMaterial::Cloth, ItemColor::Red),
			InventoryItem::Fisticuffs,
		];
		let layout = InventoryLayout::character_menu(&Inventory::with_starter_outfit(items));
		let key = fisticuffs_catalog_key();
		assert!(layout.captures.contains(&InventoryIconNeed::silhouette(key)));
		assert!(layout.captures.contains(&InventoryIconNeed::shaded(key)));
	}

	#[test]
	fn generated_starter_kit_has_exactly_three_clothing_tiles() {
		let mut rng = ItemRng::from_seed(42);
		let items = rng.random_starter_loadout();
		assert_eq!(
			items.iter().filter(|item| item.mesh().is_some()).count(),
			STARTER_CLOTHING_COUNT
		);
		assert!(items.iter().any(InventoryItem::is_fisticuffs));
		let layout = InventoryLayout::starter_kit(items);
		assert_eq!(clothing_tile_count(&layout), STARTER_CLOTHING_COUNT);
		assert_eq!(STARTER_CLOTHING_COUNT, 3);
		assert!(tools_tile_labels(&layout).iter().any(|label| label == "Fisticuffs"));
	}

	#[test]
	fn tool_picker_names_target_hand_and_source_slot() {
		use character_items::{Relic::*, ToolSlot};
		use character_ui_menu::MenuNode;
		let mut bag = Inventory::with_all_worn(vec![
			InventoryItem::blade(Regent),
			InventoryItem::blade(Lantern),
			InventoryItem::blade(Skate),
		]);
		bag.weapons = vec![ToolSlot::Pair { left: 1, right: 0 }, ToolSlot::Single(2)];
		let layout =
			InventoryLayout::for_picker(&bag, &lubikans::LubikanOrder::default(), None, Some(0));
		let MenuNode::GridCatalog { choices, .. } =
			super::tools_catalog(&bag, super::InventoryLayoutMode::Interactive, Some(0))
		else {
			panic!("tools")
		};
		assert_eq!(choices[0].label, "Swap hands · Regent");
		assert_eq!(choices[1].label, "Clear hand · Lantern");
		assert_eq!(choices[2].detail, "From slot 2");
		assert_eq!(
			tools_tile_labels(&layout),
			["Swap hands · Regent", "Clear hand · Lantern", "Skate"]
		);
	}

	fn tools_tile_labels(layout: &InventoryLayout) -> Vec<String> {
		let MenuNode::Section { children, .. } = &layout.node else {
			return Vec::new();
		};
		for child in children {
			let MenuNode::Section { label: "Tools", children } = child else {
				continue;
			};
			for inner in children {
				if let MenuNode::GridCatalog { choices, .. } = inner {
					return choices.iter().map(|choice| choice.label.clone()).collect();
				}
			}
		}
		Vec::new()
	}

	#[test]
	fn tanz_tiles_include_owned_unequipped_and_use_pose_catalog_keys() {
		use character_items::TanzId;
		use tanz_user::TanzPose;

		let items = vec![
			InventoryItem::tanz(TanzId::HealingSalute),
			InventoryItem::tanz(TanzId::LeftStrafe),
			InventoryItem::firearm(FirearmMesh::Bullpup),
		];
		let mut inventory = Inventory::with_starter_outfit(items);
		let salute = inventory
			.items
			.iter()
			.position(|item| item.tanz_id() == Some(TanzId::HealingSalute))
			.expect("salute");
		let left = inventory
			.items
			.iter()
			.position(|item| item.tanz_id() == Some(TanzId::LeftStrafe))
			.expect("left strafe");
		assert_eq!(
			inventory.tanzes,
			vec![salute, left],
			"create-mode outfits queue owned starter Tanzes"
		);
		assert!(inventory.unequip(left));
		let layout = InventoryLayout::character_menu(&inventory);
		let MenuNode::Section { children, .. } = &layout.node else {
			panic!("inventory must be a section");
		};
		let tanzes_body = children.iter().find_map(|child| match child {
			MenuNode::Section { label: "Tanzes", children } => Some(children.as_slice()),
			_ => None,
		});
		let Some([MenuNode::OrderedEquipment { rows }, MenuNode::GridCatalog { .. }]) = tanzes_body
		else {
			panic!("Tanzes must stack equipped over unequipped");
		};
		let tanz_row = rows.iter().find(|row| row.label == "Tanzes").expect("Tanzes row");
		assert_eq!(tanz_row.capacity, 4);
		assert_eq!(tanz_row.choices.len(), 1);
		assert_eq!(tanz_row.choices[0].item_key, salute);
		assert_eq!(tanz_row.choices[0].tile.label, "Healing Salute");
		assert_eq!(tanz_row.choices[0].tile.detail, "A · Forward");
		assert_eq!(
			tanz_row.choices[0].tile.image_key,
			Some(TanzPose(TanzId::HealingSalute).icon_catalog_key())
		);
		assert_eq!(tanz_row.choices[0].tile.rank, Some(1));
		assert_eq!(
			tanz_row.choices[0].tile.silhouette,
			Some(character_ui_menu::SilhouetteInk::Tanz)
		);
		assert_eq!(tanz_row.choices[0].unequip, Some(MenuEvent::UnequipInventory(salute)));
		let tanzes = children.iter().find_map(|child| match child {
			MenuNode::Section { label: "Tanzes", children } => children.get(1),
			_ => None,
		});
		let Some(MenuNode::GridCatalog { choices, max_selected, .. }) = tanzes else {
			panic!("Tanzes unequipped must be a catalog");
		};
		assert_eq!(*max_selected, 4);
		assert_eq!(choices.len(), 2);
		let owned_salute = choices.iter().find(|choice| choice.label == "Healing Salute");
		assert!(owned_salute.is_some_and(|choice| choice.selected && choice.rank == Some(1)));
		let owned_left = choices.iter().find(|choice| choice.label == "Left Strafe");
		assert!(owned_left.is_some_and(|choice| !choice.selected && choice.rank.is_none()));
		assert_eq!(owned_left.and_then(|choice| choice.item_key), Some(1));
		assert_eq!(owned_left.and_then(|choice| choice.event), Some(MenuEvent::EquipInventory(1)));
		assert!(layout.captures.iter().any(|need| {
			need.silhouette && need.key == TanzPose(TanzId::LeftStrafe).icon_catalog_key()
		}));
	}

	#[test]
	fn both_layouts_use_the_self_lubikan_ordered_tile() -> anyhow::Result<()> {
		let starter = InventoryLayout::starter_kit(sample_items());
		let menu = InventoryLayout::character_menu(&Inventory::with_starter_outfit(sample_items()));
		for layout in [&starter, &menu] {
			let [MenuNode::OrderedEquipment { rows }] = section_body(layout, "Lubikan") else {
				anyhow::bail!("Lubikan must be ordered equipment");
			};
			let row = rows.first().ok_or_else(|| anyhow::anyhow!("Lubikan row"))?;
			assert_eq!(row.choices.len(), 1);
			let choice = &row.choices[0];
			assert_eq!(choice.tile.label, "Self");
			assert_eq!(choice.tile.detail, "Always equipped");
			assert_eq!(choice.tile.image_key, Some(self_lubikan_catalog_key()));
			assert_eq!(choice.tile.silhouette, Some(character_ui_menu::SilhouetteInk::Lubikan));
			assert_eq!(choice.tile.rank, Some(1));
			assert!(choice.tile.selected);
			assert_eq!(choice.unequip, None);
			assert_eq!(choice.tile.event.is_some(), layout.mode.allows_equip());
			assert_eq!(choice.move_left.is_some(), layout.mode.allows_equip());
		}
		Ok(())
	}

	#[test]
	fn layout_stays_loading_until_every_capture_reports() {
		use super::{inventory_paint_state, InventoryPaint, INVENTORY_CAPTURE_TIMEOUT};
		use std::time::Duration;

		let layout = InventoryLayout::starter_kit(sample_items());
		assert!(!layout.captures.is_empty());
		assert_eq!(
			inventory_paint_state(
				layout.captures.iter().map(|_| false),
				Duration::ZERO,
				INVENTORY_CAPTURE_TIMEOUT
			),
			InventoryPaint::Loading
		);
		let mut some = vec![false; layout.captures.len()];
		some[0] = true;
		assert_eq!(
			inventory_paint_state(some, Duration::ZERO, INVENTORY_CAPTURE_TIMEOUT),
			InventoryPaint::Loading
		);
		assert_eq!(
			inventory_paint_state(
				layout.captures.iter().map(|_| true),
				Duration::ZERO,
				INVENTORY_CAPTURE_TIMEOUT
			),
			InventoryPaint::Ready
		);
	}

	#[test]
	fn timeout_reveals_without_every_report() {
		use super::{inventory_paint_state, InventoryPaint, INVENTORY_CAPTURE_TIMEOUT};

		let layout = InventoryLayout::starter_kit(sample_items());
		assert_eq!(
			inventory_paint_state(
				layout.captures.iter().map(|_| false),
				INVENTORY_CAPTURE_TIMEOUT,
				INVENTORY_CAPTURE_TIMEOUT
			),
			InventoryPaint::Ready
		);
	}
}
