//! Semantic mob LodScene host with trickled High roster stubs.

use std::sync::Arc;

use bevy::prelude::*;
use bevy::scene::prelude::{bsn, Scene};
use bevy::shape::Aabb3d;
use lod::lod_ref::LodRef;
use lod::scene::{LodScene, LodSceneCulls, LodSceneLevel, LodSceneStatus};
use lod::{cull_non_adjacent_bands, lod_host_scene_pending, SceneChunk};
use mob_characters::{CharacterSpecies, FromMobNumber};

use crate::roster_ref::MemberRosterRef;
use crate::{MobBrain, MobKind, MobMemberRecipe, MobRosterRecipe};

/// Semantic High band radius (metres) for streamed world mobs.
/// Playgrounds override with [`MobScene::with_high_radius`].
pub const DEFAULT_MOB_HIGH_RADIUS: f32 = 300.0;
/// Experimental outer envelope for already materialized members.
pub const DEFAULT_MOB_RETAIN_RADIUS: f32 = 400.0;
/// Farthest acquisition band in Discovery. Keep the extra 100 m of hysteresis
/// so circling a distant herd doesn't continually recreate the same bodies.
const ROAMING_RADIUS: f32 = 425.0;
pub const WORLD_MOB_RETAIN_RADIUS: f32 = ROAMING_RADIUS + 100.0;

#[derive(Clone, Debug)]
pub struct Mob<Roster = MobRosterRecipe, Intelligence = MobBrain> {
	pub num: f32,
	pub kind: MobKind,
	pub roster: Roster,
	pub intelligence: Intelligence,
}

impl Mob {
	pub fn from_num(num: f32) -> Self {
		Self::of_kind(MobKind::from_num(num), num)
	}

	pub fn of_kind(kind: MobKind, num: f32) -> Self {
		Self::of_kind_among(kind, num, &CharacterSpecies::VALUES)
	}

	/// [`Self::of_kind`] rolling members only from `species`
	/// (see [`MobRosterRecipe::from_kind_among`]).
	pub fn of_kind_among(kind: MobKind, num: f32, species: &[CharacterSpecies]) -> Self {
		let intelligence = MobBrain::for_kind(kind);
		let roster = MobRosterRecipe::from_kind_among(kind, num, intelligence.leash, species);
		Self { num, kind, roster, intelligence }
	}

	pub fn into_scene(self) -> MobScene {
		MobScene {
			mob: self,
			center: Vec3::ZERO,
			high_radius: DEFAULT_MOB_HIGH_RADIUS,
			retain_radius: DEFAULT_MOB_RETAIN_RADIUS,
			retaining_members: false,
		}
	}
}

#[derive(Component, Clone, Debug)]
pub struct MobScene {
	pub mob: Mob,
	pub center: Vec3,
	pub high_radius: f32,
	pub retain_radius: f32,
	pub(crate) retaining_members: bool,
}

impl Default for MobScene {
	fn default() -> Self {
		Mob::from_num(0.0).into_scene()
	}
}

impl MobScene {
	pub fn from_num(num: f32) -> Self {
		Mob::from_num(num).into_scene()
	}

	pub fn of_kind(kind: MobKind, num: f32) -> Self {
		Mob::of_kind(kind, num).into_scene()
	}

	/// Streamed and homeostatic encounters share the same population rules.
	/// Explicitly spawned scenes keep the full roster range and combat setup.
	pub fn for_world(kind: MobKind, num: f32) -> Self {
		let intelligence = MobBrain::for_world(kind, num);
		let roster = MobRosterRecipe::for_world(kind, num, intelligence.leash);
		// Large open-country silhouettes can be seen across a valley. Limit
		// the extra physics and AI in settlements with their larger rosters.
		let radius = match kind {
			MobKind::Herd | MobKind::Pack | MobKind::Rambles | MobKind::Raider => ROAMING_RADIUS,
			MobKind::Pleb | MobKind::Guard | MobKind::Brawler => 360.0,
		};
		Mob { num, kind, roster, intelligence }
			.into_scene()
			.with_high_radius(radius)
			.with_retain_radius(radius + 100.0)
	}

	pub fn with_high_radius(mut self, radius: f32) -> Self {
		self.high_radius = radius.max(1.0);
		// Existing playground overrides keep their original single boundary.
		self.retain_radius = self.high_radius;
		self
	}

	/// Configure the outer envelope; it cannot be narrower than acquisition.
	pub fn with_retain_radius(mut self, radius: f32) -> Self {
		self.retain_radius = radius.max(self.high_radius);
		self
	}

	pub fn at(mut self, center: Vec3) -> Self {
		self.center = center;
		self
	}

	/// The mob's host at `transform`, its High band centered there.
	pub fn scene(&self, transform: Transform) -> impl Scene + 'static {
		let scene = self.clone().at(transform.translation);
		(
			lod_host_scene_pending(scene.level_for(&transform), scene.scene_bounds()),
			scene.contents(),
			bsn! {
				~{transform}
			},
		)
	}

	fn contents(&self) -> impl Scene + 'static {
		let host = self.clone();
		let kind = self.mob.kind;
		bsn! {
			~{host}
			~{kind}
			Name::new(format!("{kind:?} mob"))
			Visibility::default()
		}
	}

	pub fn spawn(&self, commands: &mut Commands, transform: Transform) -> Entity {
		let mut scene = self.clone();
		scene.center = transform.translation;
		commands.spawn_scene(scene.scene(transform)).id()
	}

	fn level_for(&self, transform: &Transform) -> LodSceneLevel {
		let radius = if self.retaining_members {
			self.retain_radius.max(self.high_radius)
		} else {
			self.high_radius
		};
		if transform.translation.distance(self.center) <= radius {
			LodSceneLevel::High
		} else {
			LodSceneLevel::UltraLow
		}
	}

	fn member_stub(member: &MobMemberRecipe, slot: u16) -> impl Scene + 'static {
		let roster = MemberRosterRef::new(Arc::clone(&member.character), slot, member.offset);
		bsn! {
			Name::new("roster-stub")
			~{roster}
			Transform::default()
			Visibility::Hidden
		}
	}

	fn children_scene(&self) -> impl Scene + 'static {
		let children: Vec<Box<dyn Scene>> = self
			.mob
			.roster
			.members
			.iter()
			.enumerate()
			.map(|(slot, member)| {
				Box::new(Self::member_stub(member, slot as u16)) as Box<dyn Scene>
			})
			.collect();
		bsn! {
			Transform::default()
			Visibility::default()
			Children [ {children} ]
		}
	}

	fn empty_scene() -> impl Scene + 'static {
		bsn! {
			Visibility::Inherited
		}
	}
}

impl LodScene for MobScene {
	fn scene_lod_level(&self, lod_ref: &LodRef) -> LodSceneLevel {
		self.level_for(lod_ref.current_transform)
	}

	fn scene_lod_status(&self, lod_ref: &LodRef) -> LodSceneStatus {
		let previous = self.level_for(lod_ref.previous_transform);
		let current = self.level_for(lod_ref.current_transform);
		if previous == current {
			LodSceneStatus::Unchanged
		} else {
			LodSceneStatus::Changed(current)
		}
	}

	fn scene_lod_culls(&self, _lod_ref: &LodRef, current: LodSceneLevel) -> LodSceneCulls {
		cull_non_adjacent_bands(current).with_customs()
	}

	fn scene_with_level(&self, _lod_ref: &LodRef, level: LodSceneLevel) -> impl Scene + 'static {
		match level {
			LodSceneLevel::High => Box::new(self.children_scene()) as Box<dyn Scene>,
			_ => Box::new(Self::empty_scene()) as Box<dyn Scene>,
		}
	}

	fn scene_chunks_with_level(&self, _lod_ref: &LodRef, level: LodSceneLevel) -> SceneChunk {
		if level != LodSceneLevel::High {
			return SceneChunk::primitive(Self::empty_scene());
		}
		let members = self.mob.roster.members.clone();
		let count = members.len();
		let mut iter = members.into_iter().enumerate();
		SceneChunk::lazy(count as u32, count, move || {
			let (slot, member) = iter.next()?;
			Some(SceneChunk::weighted(1, Self::member_stub(&member, slot as u16)))
		})
	}

	fn scene_bounds(&self) -> Aabb3d {
		let radius = self.mob.intelligence.leash.max(2.0);
		Aabb3d::from_min_max(Vec3::new(-radius, -2.0, -radius), Vec3::new(radius, 8.0, radius))
	}

	fn host_contents(&self, _lod_ref: &LodRef) -> impl Scene + 'static {
		self.contents()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn with_lod<R>(distance: f32, f: impl FnOnce(&LodRef<'_>) -> R) -> R {
		let transform = Transform::from_xyz(distance, 0.0, 0.0);
		let bounds = Aabb3d::from_min_max(Vec3::ZERO, Vec3::ONE);
		let lod_ref = LodRef {
			entity: Entity::PLACEHOLDER,
			previous_transform: &transform,
			current_transform: &transform,
			bounds: &bounds,
		};
		f(&lod_ref)
	}

	#[test]
	fn world_encounters_cover_the_terrestrial_catalog_in_small_groups() {
		use std::collections::HashSet;

		let mut seen = HashSet::new();
		for kind in MobKind::VALUES {
			for seed in 1..=32 {
				let scene = MobScene::for_world(kind, seed as f32);
				let members = &scene.mob.roster.members;
				let (min, max) = kind.count_range();
				assert!((min..=max.min(14)).contains(&members.len()));
				let mut species = HashSet::new();
				for member in members {
					let character = &member.character;
					species.insert(character.species);
					if matches!(kind, MobKind::Raider | MobKind::Guard | MobKind::Brawler) {
						assert!(character.armed());
					}
					if !character.species.has_grips() {
						assert!(!character.armed());
					}
					if character.species == CharacterSpecies::Thumplus {
						assert_eq!(kind, MobKind::Rambles);
						assert!(members.len() <= 2);
					}
				}
				assert!(species.len() <= 3);
				if kind == MobKind::Pack {
					assert_eq!(species.len(), 1);
				}
				if matches!(kind, MobKind::Pack | MobKind::Herd) {
					assert!(species.iter().all(|s| s.is_quadruped()));
				}
				seen.extend(species);
			}
		}
		assert_eq!(seen, HashSet::from(CharacterSpecies::VALUES));
	}

	#[test]
	fn characters_exist_only_in_high_semantic_lod() {
		let mob = MobScene::of_kind(MobKind::Pleb, 4.0);
		with_lod(0.0, |lod_ref| {
			let high = mob.scene_chunks_with_level(lod_ref, LodSceneLevel::High);
			assert_eq!(high.total_primitives(), mob.mob.roster.members.len());
			let low = mob.scene_chunks_with_level(lod_ref, LodSceneLevel::UltraLow);
			assert_eq!(low.total_primitives(), 1);
		});
	}

	#[test]
	fn far_mobs_keep_host_but_drop_high() {
		let mob = MobScene::default().with_high_radius(100.0);
		with_lod(99.0, |lod_ref| assert_eq!(mob.scene_lod_level(lod_ref), LodSceneLevel::High));
		with_lod(101.0, |lod_ref| {
			assert_eq!(mob.scene_lod_level(lod_ref), LodSceneLevel::UltraLow);
			assert!(mob
				.scene_lod_culls(lod_ref, LodSceneLevel::UltraLow)
				.should_cull(LodSceneLevel::High));
		});
	}

	#[test]
	fn discovery_extends_spotting_and_keeps_the_outer_band_for_live_members() {
		for (kind, radius) in [(MobKind::Herd, 425.0), (MobKind::Guard, 360.0)] {
			let mut mob = MobScene::for_world(kind, 4.0);
			assert!(mob.retain_radius <= WORLD_MOB_RETAIN_RADIUS);
			with_lod(radius, |r| assert_eq!(mob.scene_lod_level(r), LodSceneLevel::High));
			with_lod(radius + 1., |r| assert_eq!(mob.scene_lod_level(r), LodSceneLevel::UltraLow));
			mob.retaining_members = true;
			with_lod(radius + 100., |r| assert_eq!(mob.scene_lod_level(r), LodSceneLevel::High));
			with_lod(radius + 101., |r| {
				assert_eq!(mob.scene_lod_level(r), LodSceneLevel::UltraLow)
			});
		}
	}

	#[test]
	fn default_acquire_and_retain_envelopes() {
		assert_eq!(DEFAULT_MOB_HIGH_RADIUS, 300.0);
		assert_eq!(MobScene::default().retain_radius, 400.0);
		assert_eq!(MobScene::default().high_radius, DEFAULT_MOB_HIGH_RADIUS);
	}

	#[test]
	fn empty_and_unfulfilled_hosts_do_not_acquire_the_retention_annulus() {
		let mut mob = MobScene::default();
		with_lod(350.0, |reference| {
			assert_eq!(mob.scene_lod_level(reference), LodSceneLevel::UltraLow);
		});
		mob.retaining_members = true;
		with_lod(350.0, |reference| {
			assert_eq!(mob.scene_lod_level(reference), LodSceneLevel::High);
		});
		mob.retaining_members = false;
		with_lod(350.0, |reference| {
			assert_eq!(mob.scene_lod_level(reference), LodSceneLevel::UltraLow);
		});
	}

	#[test]
	fn stationary_viewer_rechecks_a_moving_host() {
		let mut mob = MobScene::default();
		mob.retaining_members = true;
		for (center, expected) in [
			(399.0, LodSceneLevel::High),
			(401.0, LodSceneLevel::UltraLow),
			(299.0, LodSceneLevel::High),
		] {
			mob.center = Vec3::new(center, 0.0, 0.0);
			with_lod(0.0, |reference| {
				assert_eq!(mob.scene_lod_level(reference), expected);
				assert_eq!(mob.scene_lod_level_from_levels(&[*reference]), expected);
			});
		}
	}

	#[test]
	fn high_plants_are_roster_ref_stubs() {
		let mob = MobScene::of_kind(MobKind::Pleb, 4.0);
		assert!(!mob.mob.roster.members.is_empty());
		for (slot, member) in mob.mob.roster.members.iter().enumerate() {
			let stub =
				MemberRosterRef::new(Arc::clone(&member.character), slot as u16, member.offset);
			assert_eq!(stub.slot, slot as u16);
			assert_eq!(stub.offset, member.offset);
			assert!(Arc::ptr_eq(&stub.recipe, &member.character));
		}
	}

	#[test]
	fn generated_mob_retains_a_real_character_recipe() {
		let mob = MobScene::of_kind(MobKind::Brawler, 11.0);
		assert!(mob.mob.roster.members.iter().all(|member| {
			member.character.species.is_biped()
				&& member.character.brains == mob_characters::CharacterBrains::Brawler
				&& member.character.armed()
		}));
	}
}
