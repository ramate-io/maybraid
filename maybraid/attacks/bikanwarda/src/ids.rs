use attacks::AttackId;

/// Shared catalog keys. Encounter and summoned owners invoke the same ids.
pub const PARADE: AttackId = AttackId("bikanwarda.parade");
/// Sequential blast used by the Parade driver. Not an encounter-facing move.
pub const PARADE_BLAST: AttackId = AttackId("bikanwarda.parade_blast");
pub const GOD_BEAM: AttackId = AttackId("bikanwarda.god_beam");
pub const BRAY: AttackId = AttackId("bikanwarda.bray");

/// Top-level moves in the shared rotation. Parade's sequential blasts are internal.
pub const AUTHORED_ATTACKS: [AttackId; 3] = [PARADE, GOD_BEAM, BRAY];
