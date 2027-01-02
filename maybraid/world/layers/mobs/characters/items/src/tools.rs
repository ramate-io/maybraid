//! Each weapon queue position references one or two owned bag items.
//! Hand assignments travel with the row, never with an item in loot.
use crate::{BladeHands, Inventory, InventoryItem, InventorySlot, WEAPON_QUEUE_LIMIT};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolHand {
	Left,
	#[default]
	Right,
}

impl ToolHand {
	pub const fn index(self) -> usize {
		match self {
			Self::Left => 0,
			Self::Right => 1,
		}
	}
	pub const fn name(self) -> &'static str {
		match self {
			Self::Left => "Left",
			Self::Right => "Right",
		}
	}
}

/// Exclusive tools own the complete row until their handlers support composition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
	OneHand,
	Exclusive,
}

impl InventoryItem {
	pub fn grip(&self) -> Option<Grip> {
		match self {
			Self::Melee { .. } => Some(Grip::OneHand),
			Self::Firearm { .. } | Self::Grenade { .. } | Self::Fisticuffs => Some(Grip::Exclusive),
			_ => None,
		}
	}
}

/// A nonempty row. Single is the default right-hand socket, also used by exclusive tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolSlot {
	Single(usize),
	Left(usize),
	Pair { left: usize, right: usize },
}

impl From<usize> for ToolSlot {
	fn from(index: usize) -> Self {
		Self::Single(index)
	}
}
impl ToolSlot {
	pub fn hands(self) -> [Option<usize>; 2] {
		match self {
			Self::Single(i) => [None, Some(i)],
			Self::Left(i) => [Some(i), None],
			Self::Pair { left, right } => [Some(left), Some(right)],
		}
	}
	pub fn from_hands([l, r]: [Option<usize>; 2]) -> Option<Self> {
		match (l, r) {
			(Some(left), Some(right)) if left != right => Some(Self::Pair { left, right }),
			(None, Some(i)) => Some(Self::Single(i)),
			(Some(i), None) => Some(Self::Left(i)),
			_ => None,
		}
	}
	pub fn primary(self) -> usize {
		match self {
			Self::Single(i) | Self::Left(i) | Self::Pair { right: i, .. } => i,
		}
	}
	pub fn indices(self) -> impl Iterator<Item = usize> {
		self.hands().into_iter().flatten()
	}
	pub(crate) fn remap(self, map: &[Option<usize>]) -> Option<Self> {
		Self::from_hands(self.hands().map(|x| x.and_then(|i| map.get(i).copied().flatten())))
	}
}

impl Inventory {
	pub fn equipped_tools(&self) -> impl Iterator<Item = usize> + '_ {
		self.weapons.iter().copied().flat_map(ToolSlot::indices)
	}
	pub fn blade_hands(&self, row: ToolSlot) -> Option<BladeHands> {
		self.items.get(row.primary())?.relic()?;
		Some(row.hands().map(|id| id.and_then(|i| self.items.get(i)?.relic())))
	}
	pub fn primary_blades(&self) -> Option<BladeHands> {
		self.blade_hands(*self.weapons.first()?)
	}

	/// Replace both hands atomically, moving the selected copies from any other
	/// rows. Compact only after resolving the destination against the old order.
	pub fn set_tool_slot(&mut self, position: usize, hands: [Option<usize>; 2]) -> bool {
		if position >= WEAPON_QUEUE_LIMIT || position > self.weapons.len() {
			return false;
		}
		let choice = ToolSlot::from_hands(hands);
		if choice.is_none() && (hands != [None, None] || position == self.weapons.len()) {
			return false;
		}
		for i in hands.into_iter().flatten() {
			match self.items.get(i).and_then(InventoryItem::grip) {
				Some(Grip::OneHand) => {}
				Some(Grip::Exclusive) if hands == [None, Some(i)] => {}
				_ => return false,
			}
		}
		let mut next = Vec::with_capacity(WEAPON_QUEUE_LIMIT);
		for (slot, row) in self.weapons.iter().enumerate() {
			if slot == position {
				next.extend(choice);
			} else {
				next.extend(ToolSlot::from_hands(
					row.hands().map(|id| id.filter(|v| !hands.contains(&Some(*v)))),
				));
			}
		}
		if position == self.weapons.len() {
			next.extend(choice);
		}
		self.weapons = next;
		true
	}

	/// Confirming a solo blade keeps it equipped. In a pair it clears that hand.
	/// Selecting the opposite copy swaps
	/// hands, including moving a solo blade into the empty hand.
	pub fn choose_tool(&mut self, position: usize, hand: ToolHand, index: usize) -> bool {
		let Some(grip) = self.items.get(index).and_then(InventoryItem::grip) else { return false };
		let row = self.weapons.get(position).copied();
		let mut hands = row.map(ToolSlot::hands).unwrap_or_default();
		let side = hand.index();
		if grip == Grip::Exclusive {
			if hands == [None, Some(index)] {
				return self.unequip(index);
			}
			if position == self.weapons.len() {
				return self.set_tool_slot(position, [None, Some(index)]);
			}
			// Preserve whole-slot swaps for already equipped guns and charges.
			return self.assign_to_slot(InventorySlot::Weapons, position, index);
		}
		if row.is_some_and(|r| {
			self.items.get(r.primary()).and_then(InventoryItem::grip) == Some(Grip::Exclusive)
		}) {
			hands = [None, None];
		}
		if hands[side] == Some(index) {
			if hands[1 - side].is_none() {
				return true;
			}
			hands[side] = None;
		} else if hands[1 - side] == Some(index) {
			hands.swap(0, 1);
		} else {
			hands[side] = Some(index);
		}
		self.set_tool_slot(position, hands)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{FirearmMesh, Relic};
	#[test]
	fn confirming_a_solo_blade_never_promotes_fists() {
		use ToolHand::{Left, Right};
		let mut bag = Inventory::with_starter_outfit(vec![
			InventoryItem::blade(Relic::Skate),
			InventoryItem::Fisticuffs,
		]);
		for hand in [Right, Left, Right] {
			assert!(bag.choose_tool(0, hand, 0));
			let old = bag.clone();
			assert!(bag.choose_tool(0, hand, 0));
			assert_eq!(old, bag);
			assert_eq!(bag.primary_blades().unwrap()[hand.index()], Some(Relic::Skate));
		}
		assert!(bag.unequip(0));
		assert!(matches!(bag.primary_weapon(), Some(InventoryItem::Fisticuffs)));
	}
	#[test]
	fn exclusive_tools_reserve_a_whole_slot_and_cycle_with_the_pair() {
		use ToolHand::*;
		let mut bag = Inventory::with_starter_outfit(vec![
			InventoryItem::firearm(FirearmMesh::Bullpup),
			InventoryItem::standard_grenade(),
			InventoryItem::blade(Relic::Skate),
			InventoryItem::blade(Relic::Lantern),
			InventoryItem::Fisticuffs,
		]);
		assert!(bag.choose_tool(2, Left, 3));
		let pair = ToolSlot::Pair { left: 3, right: 2 };
		for exclusive in [0, 1, 4] {
			let before = bag.clone();
			assert!(!bag.set_tool_slot(2, [Some(3), Some(exclusive)]));
			assert!(!bag.set_tool_slot(2, [Some(exclusive), Some(2)]));
			assert_eq!(bag, before);
		}
		assert!(bag.choose_tool(2, Left, 0));
		assert_eq!(bag.weapons, [pair, 1.into(), 0.into()]);
		assert!(bag.cycle_weapons(1));
		assert!(matches!(bag.primary_weapon(), Some(InventoryItem::Grenade { .. })));
		assert!(bag.cycle_weapons(1));
		assert!(matches!(bag.primary_weapon(), Some(InventoryItem::Firearm { .. })));
		assert!(bag.cycle_weapons(1));
		assert_eq!(bag.primary_blades(), Some([Some(Relic::Lantern), Some(Relic::Skate)]));
		assert!(bag.choose_tool(0, Right, 4));
		assert_eq!(bag.weapons[0], ToolSlot::Single(4));
		assert_eq!(bag.rank(3), None);
		assert_eq!(bag.rank(2), None);
		assert!(bag.choose_tool(0, Left, 4));
		assert!(bag.choose_tool(2, Left, 1));
		assert_eq!(bag.weapons, [0.into(), 1.into()]);
	}
}
