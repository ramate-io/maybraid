//! Authored Bikanwarda identity and Lubikan catalog ids.

use encounters::EncounterId;

/// Stable slug. Future HCSG hosts should reuse this as `Id::Bytes`.
pub const BIKANWARDA_CHAINED_SLUG: &str = "bikanwarda.chained.v0";

// Charge and unlock consumers share identity and PLACEHOLDER balance values.
pub use bikanwarda_lubikans::{
	BIKANWARDA_ENRAGED_DEFINITION as ENRAGED_DEFINITION_ID,
	BIKANWARDA_WARD_DEFINITION as WARD_DEFINITION_ID,
	PLACEHOLDER_BIKANWARDA_ACTIVATION_COST as PLACEHOLDER_ENRAGED_COST,
	PLACEHOLDER_BIKANWARDA_ACTIVATION_COST as PLACEHOLDER_WARD_COST,
	PLACEHOLDER_BIKANWARDA_CAPACITY as PLACEHOLDER_ENRAGED_CAPACITY,
	PLACEHOLDER_BIKANWARDA_CAPACITY as PLACEHOLDER_WARD_CAPACITY,
};

pub fn chained_encounter_id() -> EncounterId {
	EncounterId::from_slug(BIKANWARDA_CHAINED_SLUG)
}

pub use bikanwarda_lubikans::{
	enraged_with_limits as enraged_definition, ward_with_limits as ward_definition,
};

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn chained_id_is_stable() {
		assert_eq!(chained_encounter_id(), EncounterId::from_slug(BIKANWARDA_CHAINED_SLUG));
		assert_eq!(chained_encounter_id().slug_str(), Some(BIKANWARDA_CHAINED_SLUG));
		assert_ne!(ENRAGED_DEFINITION_ID, WARD_DEFINITION_ID);
		assert!(!ENRAGED_DEFINITION_ID.is_self());
		assert!(!WARD_DEFINITION_ID.is_self());
	}
}
