use attacks::AttackId;

/// Shared catalog keys. Encounter and summoned owners invoke the same ids.
pub const PARADE: AttackId = AttackId("bikanwarda.parade");
/// Sequential blast used by the Parade driver. Not an encounter-facing move.
pub const PARADE_BLAST: AttackId = AttackId("bikanwarda.parade_blast");
pub const GOD_BEAM: AttackId = AttackId("bikanwarda.god_beam");
pub const BRAY: AttackId = AttackId("bikanwarda.bray");

/// Top-level moves in the shared rotation. Parade's sequential blasts are internal.
pub const AUTHORED_ATTACKS: [AttackId; 3] = [PARADE, GOD_BEAM, BRAY];

const SUMMON_PARADE: AttackId = AttackId("bikanwarda.summon.parade");
const SUMMON_PARADE_BLAST: AttackId = AttackId("bikanwarda.summon.parade_blast");
const SUMMON_GOD_BEAM: AttackId = AttackId("bikanwarda.summon.god_beam");
const SUMMON_BRAY: AttackId = AttackId("bikanwarda.summon.bray");

/// Catalog identity with the captured forms' separate reach and timing.
pub fn summon_attack_id(id: AttackId) -> AttackId {
	match id {
		PARADE => SUMMON_PARADE,
		PARADE_BLAST => SUMMON_PARADE_BLAST,
		GOD_BEAM => SUMMON_GOD_BEAM,
		BRAY => SUMMON_BRAY,
		_ => id,
	}
}

/// Shared move identity for behavior and presentation across both profiles.
pub fn canonical_attack_id(id: AttackId) -> AttackId {
	match id {
		SUMMON_PARADE => PARADE,
		SUMMON_PARADE_BLAST => PARADE_BLAST,
		SUMMON_GOD_BEAM => GOD_BEAM,
		SUMMON_BRAY => BRAY,
		_ => id,
	}
}
