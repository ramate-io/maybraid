//! Ward / Enraged catalog ids and summon recipes.
//!
//! Distinct from the fixture placeholder in [`lubikans`]. Charge numbers copy
//! the labeled PLACEHOLDER summon defaults until [#1135](https://github.com/ramate-io/maybraid/issues/1135)
//! agrees them.

use lubikans::{
	LubikanCatalog, LubikanSummonCatalog, LubikanSummonLifetime, LubikanSummonPresentation,
	LubikanSummonRecipe, PLACEHOLDER_SUMMON_HEALTH, PLACEHOLDER_SUMMON_LIFETIME_SECS,
};

pub use bikanwarda_lubikans::{
	enraged_definition, ward_definition, BIKANWARDA_ENRAGED_DEFINITION as ENRAGED_DEFINITION_ID,
	BIKANWARDA_WARD_DEFINITION as WARD_DEFINITION_ID,
};

pub fn ward_recipe() -> LubikanSummonRecipe {
	LubikanSummonRecipe {
		definition: WARD_DEFINITION_ID,
		health: PLACEHOLDER_SUMMON_HEALTH,
		lifetime: LubikanSummonLifetime::from_secs_f32(PLACEHOLDER_SUMMON_LIFETIME_SECS),
		presentation: LubikanSummonPresentation::ProvidedByDefinition,
	}
}

pub fn enraged_recipe() -> LubikanSummonRecipe {
	LubikanSummonRecipe {
		definition: ENRAGED_DEFINITION_ID,
		health: PLACEHOLDER_SUMMON_HEALTH,
		lifetime: LubikanSummonLifetime::from_secs_f32(PLACEHOLDER_SUMMON_LIFETIME_SECS),
		presentation: LubikanSummonPresentation::ProvidedByDefinition,
	}
}

/// Register both forms on the existing Self catalog / summon recipe table.
pub fn register_bikanwarda_summons(
	catalog: &mut LubikanCatalog,
	recipes: &mut LubikanSummonCatalog,
) {
	for definition in [ward_definition(), enraged_definition()] {
		if catalog.get(definition.id).is_none() {
			catalog.register(definition);
		}
	}
	recipes.register(ward_recipe());
	recipes.register(enraged_recipe());
}
