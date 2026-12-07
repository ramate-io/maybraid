//! Bikanwarda catalog ids and fixture accounts.

use lubikans::{LubikanAccountId, LubikanDefinition, LubikanDefinitionId};

/// Shared PLACEHOLDER balance row for charge, unlock and summon consumers.
pub const PLACEHOLDER_BIKANWARDA_CAPACITY: f32 = 100.0;
pub const PLACEHOLDER_BIKANWARDA_ACTIVATION_COST: f32 = 25.0;
pub const PLACEHOLDER_BIKANWARDA_MAX_STOCK: u32 = 4;

pub const BIKANWARDA_WARD_CAPTURE_ID: &str = "bikanwarda-ward";
pub const BIKANWARDA_ENRAGED_CAPTURE_ID: &str = "bikanwarda-enraged";

/// Ward form catalog entry ([#1136](https://github.com/ramate-io/maybraid/issues/1136)).
pub const BIKANWARDA_WARD_DEFINITION: LubikanDefinitionId = LubikanDefinitionId::from_raw(1);
/// Enraged form catalog entry (summon lifecycle [#1135](https://github.com/ramate-io/maybraid/issues/1135)).
pub const BIKANWARDA_ENRAGED_DEFINITION: LubikanDefinitionId = LubikanDefinitionId::from_raw(2);

/// Instance-0 Ward account for one owner.
pub const BIKANWARDA_WARD_ACCOUNT: LubikanAccountId =
	LubikanAccountId::unique(BIKANWARDA_WARD_DEFINITION);
/// Instance-0 Enraged account for one owner.
pub const BIKANWARDA_ENRAGED_ACCOUNT: LubikanAccountId =
	LubikanAccountId::unique(BIKANWARDA_ENRAGED_DEFINITION);

pub fn is_bikanwarda_definition(id: LubikanDefinitionId) -> bool {
	id == BIKANWARDA_WARD_DEFINITION || id == BIKANWARDA_ENRAGED_DEFINITION
}

pub fn is_bikanwarda_account(id: LubikanAccountId) -> bool {
	is_bikanwarda_definition(id.definition())
}

/// Default Ward row for fixtures and catalog registration.
pub fn ward_definition() -> LubikanDefinition {
	ward_with_limits(PLACEHOLDER_BIKANWARDA_CAPACITY, PLACEHOLDER_BIKANWARDA_ACTIVATION_COST)
}

pub fn ward_with_limits(capacity: f32, cost: f32) -> LubikanDefinition {
	LubikanDefinition::with_stock(
		BIKANWARDA_WARD_DEFINITION,
		capacity,
		cost,
		PLACEHOLDER_BIKANWARDA_MAX_STOCK,
	)
	.with_label("Bikanwarda (Ward)")
	.with_silhouette(BIKANWARDA_WARD_CAPTURE_ID)
}

/// Default Enraged row. Charge rules match Ward until product decides otherwise.
pub fn enraged_definition() -> LubikanDefinition {
	enraged_with_limits(PLACEHOLDER_BIKANWARDA_CAPACITY, PLACEHOLDER_BIKANWARDA_ACTIVATION_COST)
}

pub fn enraged_with_limits(capacity: f32, cost: f32) -> LubikanDefinition {
	LubikanDefinition::with_stock(
		BIKANWARDA_ENRAGED_DEFINITION,
		capacity,
		cost,
		PLACEHOLDER_BIKANWARDA_MAX_STOCK,
	)
	.with_label("Bikanwarda (Enraged)")
	.with_silhouette(BIKANWARDA_ENRAGED_CAPTURE_ID)
}
