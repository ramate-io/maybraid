//! Persistent host brains for generated mob families.

use bevy::prelude::Component;
use mob_characters::{CHARACTER_POI, LOCAL_POI, SALOON_POI, URBAN_POI, VEGETATION_POI};
use mob_intelligence::{MobAffiliations, MobRespawn, MobTravel, PreyTargetingIntelligence};
use poi_intelligence::{PoiInterest, PoiInterests};
use threat_intelligence::{AffiliationStrength, Affiliations, ThreatGroupId, ThreatId};

use crate::MobKind;

/// Shared membership used to classify the controlled world player.
pub const PLAYER_GROUP: ThreatGroupId = ThreatGroupId::group(29);
/// Free-for-all membership shared by the player and brawler mobs.
pub const FFA_GROUP: ThreatGroupId = ThreatGroupId::group(35);
const HERD_GROUP: ThreatGroupId = ThreatGroupId::group(30);
const PACK_GROUP: ThreatGroupId = ThreatGroupId::group(31);
const RAIDER_GROUP: ThreatGroupId = ThreatGroupId::group(32);
const GUARD_GROUP: ThreatGroupId = ThreatGroupId::group(33);
const PLEB_GROUP: ThreatGroupId = ThreatGroupId::group(34);

#[derive(Component, Clone, Debug)]
pub struct MobBrain {
	pub kind: MobKind,
	pub leash: f32,
	pub interests: PoiInterests,
	pub affiliations: MobAffiliations,
	pub respawn: MobRespawn,
	pub travel: Option<MobTravel>,
	pub journey: bool,
}

impl Default for MobBrain {
	fn default() -> Self {
		Self::for_kind(MobKind::Herd)
	}
}

impl MobBrain {
	pub fn for_kind(kind: MobKind) -> Self {
		Self::new(kind, true)
	}

	pub(crate) fn for_world(kind: MobKind, num: f32) -> Self {
		let mut brain = Self::new(kind, kind.hostile_to_player());
		// About one herd in three migrates. The others stay near their
		// pasture, with individual forage, flight and return on the usual leash.
		if kind == MobKind::Herd && poi_intelligence::mix_seed(u64::from(num.to_bits())) % 3 != 0 {
			brain.travel = None;
			brain.journey = false;
		}
		brain
	}

	fn new(kind: MobKind, hostile_to_player: bool) -> Self {
		let (leash, travel, journey) = match kind {
			MobKind::Herd => (24.0, Some(MobTravel::new(1.7)), true),
			MobKind::Pack => (16.0, Some(MobTravel::new(4.0)), true),
			MobKind::Raider => (20.0, Some(MobTravel::new(2.4)), true),
			MobKind::Guard => (12.0, None, false),
			MobKind::Pleb => (28.0, Some(MobTravel::new(1.0)), true),
			MobKind::Rambles => (22.0, Some(MobTravel::new(2.0)), true),
			MobKind::Brawler => (14.0, None, false),
		};
		Self {
			kind,
			leash,
			interests: interests(kind),
			affiliations: MobAffiliations::new(affiliations(kind, hostile_to_player)),
			respawn: MobRespawn::default(),
			travel,
			journey,
		}
	}

	/// Player-prey grant for journeying hunt hosts (pack / raider). Stationary
	/// guard / brawler hosts and grazer families omit it. Range is host-to-player.
	pub fn prey_targeting(&self) -> Option<PreyTargetingIntelligence> {
		if self.travel.is_none() || !self.journey {
			return None;
		}
		match self.kind {
			MobKind::Pack | MobKind::Raider => Some(PreyTargetingIntelligence::player(24.0, 250.0)),
			MobKind::Herd
			| MobKind::Guard
			| MobKind::Pleb
			| MobKind::Rambles
			| MobKind::Brawler => None,
		}
	}
}

/// Stable individual identity plus world-player and free-for-all memberships.
pub fn player_affiliations(id: ThreatId) -> Affiliations {
	let mut affiliations = Affiliations::with_self(id);
	affiliations.join(PLAYER_GROUP, AffiliationStrength::permanent(1.0));
	affiliations.join(FFA_GROUP, AffiliationStrength::permanent(1.0));
	affiliations.antagonize(FFA_GROUP, AffiliationStrength::permanent(1.0));
	affiliations
}

fn interests(kind: MobKind) -> PoiInterests {
	match kind {
		MobKind::Herd => PoiInterests::new([
			PoiInterest::new(VEGETATION_POI, 1.5),
			PoiInterest::new(LOCAL_POI, 0.35),
		]),
		MobKind::Pack => PoiInterests::new([
			PoiInterest::new(CHARACTER_POI, 1.6),
			PoiInterest::new(VEGETATION_POI, 0.25),
		]),
		MobKind::Raider => PoiInterests::new([
			PoiInterest::new(CHARACTER_POI, 1.25),
			PoiInterest::new(URBAN_POI, 1.0),
		]),
		MobKind::Guard => PoiInterests::new([
			PoiInterest::new(URBAN_POI, 1.4),
			PoiInterest::new(LOCAL_POI, 0.95),
			PoiInterest::new(CHARACTER_POI, 0.6),
		]),
		MobKind::Pleb => {
			PoiInterests::new([PoiInterest::new(URBAN_POI, 1.2), PoiInterest::new(LOCAL_POI, 0.9)])
		}
		MobKind::Rambles => PoiInterests::new([
			PoiInterest::new(LOCAL_POI, 1.0),
			PoiInterest::new(URBAN_POI, 0.5),
			PoiInterest::new(VEGETATION_POI, 0.5),
		]),
		MobKind::Brawler => PoiInterests::new([
			PoiInterest::new(SALOON_POI, 1.6),
			PoiInterest::new(URBAN_POI, 0.75),
			PoiInterest::new(LOCAL_POI, 0.6),
			PoiInterest::new(CHARACTER_POI, 1.0),
		]),
	}
}

fn affiliations(kind: MobKind, hostile_to_player: bool) -> Affiliations {
	let own = group(kind);
	let mut affiliations = Affiliations::default();
	affiliations.join(own, AffiliationStrength::permanent(1.0));
	if hostile_to_player {
		affiliations.antagonize(PLAYER_GROUP, AffiliationStrength::permanent(1.0));
	}
	match kind {
		MobKind::Pack => {
			affiliations.antagonize(HERD_GROUP, AffiliationStrength::permanent(1.0));
			affiliations.mitigate(PACK_GROUP, AffiliationStrength::permanent(1.0));
		}
		MobKind::Raider => {
			affiliations.antagonize(PLEB_GROUP, AffiliationStrength::permanent(0.8));
			affiliations.antagonize(GUARD_GROUP, AffiliationStrength::permanent(0.7));
			affiliations.mitigate(RAIDER_GROUP, AffiliationStrength::permanent(1.0));
		}
		MobKind::Guard => {
			affiliations.antagonize(RAIDER_GROUP, AffiliationStrength::permanent(1.0));
			affiliations.mitigate(GUARD_GROUP, AffiliationStrength::permanent(1.0));
			affiliations.mitigate(PLEB_GROUP, AffiliationStrength::permanent(0.6));
		}
		MobKind::Brawler => {
			affiliations.antagonize(FFA_GROUP, AffiliationStrength::permanent(1.0));
		}
		MobKind::Herd | MobKind::Pleb | MobKind::Rambles => {
			affiliations.antagonize(PACK_GROUP, AffiliationStrength::permanent(1.0));
			affiliations.mitigate(own, AffiliationStrength::permanent(1.0));
		}
	}
	affiliations
}

const fn group(kind: MobKind) -> ThreatGroupId {
	match kind {
		MobKind::Herd => HERD_GROUP,
		MobKind::Pack => PACK_GROUP,
		MobKind::Raider => RAIDER_GROUP,
		MobKind::Guard => GUARD_GROUP,
		MobKind::Pleb => PLEB_GROUP,
		MobKind::Rambles => ThreatGroupId::group(36),
		MobKind::Brawler => FFA_GROUP,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn world_herds_graze_locally_while_packs_keep_traveling() {
		let mut migrating = 0;
		for seed in 0..96 {
			let herd = MobBrain::for_world(MobKind::Herd, seed as f32);
			assert_eq!(herd.journey, herd.travel.is_some());
			assert!(herd.interests.weight(VEGETATION_POI).is_some());
			migrating += usize::from(herd.journey);
		}
		assert!((16..48).contains(&migrating));
		let pack = MobBrain::for_world(MobKind::Pack, 1.);
		assert!(pack.travel.is_some() && pack.journey && pack.prey_targeting().is_some());
		assert!(MobBrain::for_kind(MobKind::Herd).journey);
	}

	#[test]
	fn world_guards_protect_passersby_from_raiders_without_targeting_them() {
		let player = player_affiliations(ThreatId(1));
		let raider = MobBrain::for_world(MobKind::Raider, 1.).affiliations.for_member(ThreatId(2));
		let guard = MobBrain::for_world(MobKind::Guard, 1.).affiliations.for_member(ThreatId(3));
		assert!(guard.threat_weight(&raider, 0.0) > 0.0);
		for kind in MobKind::VALUES {
			let member = MobBrain::for_world(kind, 1.).affiliations.for_member(ThreatId(4));
			let hostile = matches!(kind, MobKind::Pack | MobKind::Raider | MobKind::Brawler);
			assert_eq!(member.threat_weight(&player, 0.0) > 0.0, hostile, "{kind:?}");
		}
	}

	#[test]
	fn every_mob_family_recognizes_the_player_group_as_hostile() {
		let player = player_affiliations(ThreatId(1));
		for kind in MobKind::VALUES {
			let member = MobBrain::for_kind(kind).affiliations.for_member(ThreatId(2));
			assert!(
				member.threat_weight(&player, 0.0) >= 1.0,
				"{kind:?} did not recognize the player as hostile"
			);
		}
	}

	#[test]
	fn player_affiliations_include_stable_individual_identity() {
		let id = ThreatId(7);
		let player = player_affiliations(id);
		let mut damaged = Affiliations::default();
		damaged.antagonize(ThreatGroupId::individual(id), AffiliationStrength::permanent(1.0));
		assert!(damaged.threat_weight(&player, 0.0) >= 1.0);
	}

	#[test]
	fn player_and_brawlers_share_ffa_hostility() {
		let player = player_affiliations(ThreatId(1));
		let brawler = MobBrain::for_kind(MobKind::Brawler).affiliations.for_member(ThreatId(2));
		assert!(player.threat_weight(&brawler, 0.0) >= 1.0);
		assert!(brawler.threat_weight(&player, 0.0) >= 1.0);
	}

	#[test]
	fn guard_and_brawler_brains_fall_back_to_local_and_urban_places() {
		let guard = MobBrain::for_kind(MobKind::Guard).interests;
		assert_eq!(guard.weight(URBAN_POI), Some(1.4));
		assert_eq!(guard.weight(LOCAL_POI), Some(0.95));
		let brawler = MobBrain::for_kind(MobKind::Brawler).interests;
		assert_eq!(brawler.weight(SALOON_POI), Some(1.6));
		assert_eq!(brawler.weight(URBAN_POI), Some(0.75));
		assert_eq!(brawler.weight(LOCAL_POI), Some(0.6));
	}

	#[test]
	fn journeying_hunters_install_player_prey_inside_high() -> anyhow::Result<()> {
		let pack = MobBrain::for_kind(MobKind::Pack);
		let targeting =
			pack.prey_targeting().ok_or_else(|| anyhow::anyhow!("pack hunts the player"))?;
		assert_eq!(targeting.kind, poi_intelligence::PoiKind::new("world/player"));
		assert!((targeting.duration - 24.0).abs() < 1e-4);
		assert!((targeting.off_course_distance - 250.0).abs() < 1e-4);
		assert!(targeting.engage.intersects(threat_intelligence::ThreatSource::RECEIVED_DAMAGE));

		let raider = MobBrain::for_kind(MobKind::Raider);
		let targeting = raider
			.prey_targeting()
			.ok_or_else(|| anyhow::anyhow!("raider hunts the player"))?;
		assert!((targeting.off_course_distance - 250.0).abs() < 1e-4);

		assert!(MobBrain::for_kind(MobKind::Guard).prey_targeting().is_none());
		assert!(MobBrain::for_kind(MobKind::Brawler).prey_targeting().is_none());
		assert!(MobBrain::for_kind(MobKind::Herd).prey_targeting().is_none());
		assert!(MobBrain::for_kind(MobKind::Pleb).prey_targeting().is_none());
		assert!(MobBrain::for_kind(MobKind::Rambles).prey_targeting().is_none());
		Ok(())
	}
}
