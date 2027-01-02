//! Complete character scene recipes and their entity-dependent fulfillment.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;
use character_inventory_user::spawn_bag;
use character_items::{CharacterSheet, Inventory, InventoryItem};
use damage::Health;
use firearm_user::{live_weapon_from_stats, spawn_held_kit, FirearmUserSettings};
use intelligence_lod::IntelligenceLod;
use mob_intelligence::{MobMemberBody, MobSlot, MobSystems};
use npc_intelligence::{NpcBody, NpcInstall};
use player::{
	apply_character_controller, apply_character_mobility, Npc, PlayerLook, PlayerYawOwner,
};
use routing_intelligence::{RoutingIntelligenceUser, RoutingSettings};
use spotting_intelligence::{InterestLayers, SpotBounds, SpotSubject};

use crate::{
	CharacterBrains, CharacterBuild, CharacterInventory, CharacterSpecies, FromMobNumber,
	GeneratedFirearm,
};

const ROUTING_BANDS: [f32; 3] = [160.0, 80.0, 32.0];

/// Authored constructor shape from the mobs sketch.
#[derive(Clone, Debug, PartialEq)]
pub struct MobCharacter<
	Build = CharacterBuild,
	Species = CharacterSpecies,
	InventoryProfile = CharacterInventory,
	Brains = CharacterBrains,
> {
	pub num: f32,
	pub build: Build,
	pub species: Species,
	pub inventory: InventoryProfile,
	pub brains: Brains,
}

impl<Build, Species, InventoryProfile, Brains>
	MobCharacter<Build, Species, InventoryProfile, Brains>
where
	Build: FromMobNumber,
	Species: FromMobNumber,
	InventoryProfile: FromMobNumber,
	Brains: FromMobNumber,
{
	pub fn from_num(num: f32) -> Self {
		Self {
			num,
			build: Build::from_num(num),
			species: Species::from_num(num),
			inventory: InventoryProfile::from_num(num),
			brains: Brains::from_num(num),
		}
	}
}

impl MobCharacter {
	pub fn scene_recipe(&self) -> CharacterSceneRecipe {
		let inventory_profile = if self.species.supports_inventory() {
			self.inventory
		} else {
			CharacterInventory::Empty
		};
		CharacterSceneRecipe {
			num: self.num,
			build: self.build,
			species: self.species,
			inventory_profile,
			inventory: inventory_profile.generate(self.num),
			brains: self.brains,
		}
	}
}

#[derive(Component, Clone, Debug, PartialEq)]
pub struct CharacterSceneRecipe {
	pub num: f32,
	pub build: CharacterBuild,
	pub species: CharacterSpecies,
	pub inventory_profile: CharacterInventory,
	pub inventory: Inventory,
	pub brains: CharacterBrains,
}

impl Default for CharacterSceneRecipe {
	fn default() -> Self {
		MobCharacter::from_num(0.0).scene_recipe()
	}
}

impl CharacterSceneRecipe {
	pub fn sheet(&self) -> CharacterSheet {
		self.build.apply(self.inventory.character_sheet())
	}

	pub fn armed(&self) -> bool {
		self.inventory.primary_weapon().is_some()
	}

	pub fn locomotion_capsule(&self) -> characters::LocomotionCapsule {
		self.species.model(self.build, &self.inventory).hull()
	}

	pub fn spawn(&self, commands: &mut Commands, transform: Transform) -> Entity {
		commands
			.spawn((
				Name::new("mob-character-scene"),
				self.clone(),
				transform,
				Visibility::default(),
			))
			.id()
	}
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterStats(pub CharacterSheet);

#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CharacterSceneSystems {
	Materialize,
}

/// The shared body materialization used by generated and authored mob members.
/// The recipe remains responsible for art, inventory, and its own intelligence.
pub fn materialize_mob_body(
	commands: &mut Commands,
	body: Entity,
	hull: characters::LocomotionCapsule,
	running_factor: f32,
	jump_factor: f32,
) -> NpcBody {
	let npc_body = NpcBody {
		agent_radius: hull.radius,
		feet_below_origin: hull.half_height(),
		eye_height: (hull.length + 2.0 * hull.radius) * 0.8,
	};
	apply_character_controller(commands, body, hull);
	apply_character_mobility(commands, body, running_factor, jump_factor);
	commands
		.entity(body)
		.insert((Npc, PlayerLook::default(), MobMemberBody(npc_body)));
	npc_body
}

/// Mesh-only reviews can use the complete atlas without crowd buffers.
#[derive(Resource, Default)]
pub(crate) struct PreviewGeneratedMobs {
	pub all_studies: bool,
}

fn concept_for(species: CharacterSpecies) -> Option<characters::ConceptSpecies> {
	let id = format!("{species:?}");
	characters::ConceptSpecies::ALL
		.iter()
		.copied()
		.find(|concept| concept.label().eq_ignore_ascii_case(&id))
}

pub(crate) fn materialize_character_scenes(
	preview: Option<Res<PreviewGeneratedMobs>>,
	clock: Option<Res<crate::brenal::PatchClock>>,
	keys: Query<(&mob_intelligence::MobId, &MobSlot)>,
	assets: Option<Res<AssetServer>>,
	mut commands: Commands,
	scenes: Query<
		(Entity, &CharacterSceneRecipe, &Transform, Has<MobSlot>),
		Added<CharacterSceneRecipe>,
	>,
) {
	for (body, recipe, transform, belongs_to_mob) in &scenes {
		let hull = recipe.locomotion_capsule();
		let sheet = recipe.sheet();
		let health = Health::from_max(f32::from(sheet.health));
		let npc_body = materialize_mob_body(
			&mut commands,
			body,
			hull,
			f32::from(sheet.running) / f32::from(CharacterSheet::BASE.running),
			f32::from(sheet.jump) / f32::from(CharacterSheet::BASE.jump),
		);
		commands.entity(body).insert((
			Name::new(format!("{:?} {:?}", recipe.species, recipe.brains)),
			PlayerYawOwner::Wish,
			recipe.build,
			recipe.species,
			recipe.brains,
			CharacterStats(sheet),
			SpotSubject::new(
				InterestLayers::CHARACTER,
				SpotBounds::capsule(hull.radius, hull.half_height()),
			),
			health,
			recipe.species.flinch_profile(),
		));
		crate::attack::install(&mut commands, body, recipe, hull);
		spawn_bag(&mut commands, body, recipe.inventory.clone());
		if let Some(clock) = &clock {
			let roster = keys.get(body).ok().map(|(&id, &slot)| (id, slot));
			crate::brenal::spawn(
				&mut commands,
				body,
				recipe,
				roster,
				transform.translation,
				clock.0,
				hull,
			);
		} else {
			// Mesh-only previews and headless tests have no ShaderBuffer assets.
			// Give Kin its heading without queuing a second character assembly.
			let facing = Quat::from_rotation_y(FRAC_PI_2);
			let visual = commands
				.spawn((
					ChildOf(body),
					characters::CharacterRoot,
					characters::CharacterHeading::from_rotation(facing),
					PlayerYawOwner::Wish,
					Transform::from_rotation(facing),
					Visibility::Inherited,
				))
				.id();
			if let (Some(looks), Some(assets)) = (&preview, &assets) {
				if let Some(species) = concept_for(recipe.species) {
					let member = crate::number::index(recipe.num, 0x4b49_4e00, 3) as u8;
					crate::brenal::fit_hits(
						&mut commands,
						body,
						recipe.species,
						member as usize,
						hull,
					);
					if species == characters::ConceptSpecies::Braidman {
						commands.entity(visual).insert(characters::kin::Assemble {
							recipe: {
								use characters::kin::{Cut, KinRecipe};
								let mut look = KinRecipe::example(member);
								look.shape.upper = Cut::Worn;
								look.shape.lower = Cut::Worn;
								let worn: Vec<_> = recipe
									.inventory
									.worn_items()
									.filter_map(InventoryItem::mesh)
									.collect();
								look = look.fitted(&worn);
								look.shape.chest.adjust(
									crate::number::index(recipe.num, 0x4241_5303, 80) as f32 / 100.
										- 0.19,
								);
								look.shape.belly.adjust(
									crate::number::index(recipe.num, 0x4241_5304, 80) as f32 / 100.
										- 0.19,
								);
								look
							},
							hull,
						});
					} else if matches!(
						species,
						characters::ConceptSpecies::Chupri | characters::ConceptSpecies::Hars
					) || looks.all_studies
					{
						characters::kin::KinPreview::spawn(
							&mut commands,
							assets,
							visual,
							species,
							member,
							hull,
						);
					}
				}
			}
		}
		if let Some(InventoryItem::Firearm { spec, stats }) = recipe.inventory.primary_weapon() {
			let live = live_weapon_from_stats(*stats, sheet.damage).with_weapon_identity(spec);
			spawn_held_kit(
				&mut commands,
				body,
				FirearmUserSettings { aim_yaw_limit: PI, ..default() },
				GeneratedFirearm::from_spec(*spec),
				live,
			);
		}

		if belongs_to_mob {
			commands.entity(body).insert(IntelligenceLod::missing());
		}
		if recipe.brains.uses_long_range_routing() && !belongs_to_mob {
			commands.entity(body).insert(RoutingIntelligenceUser::new(
				RoutingSettings::from_segments(ROUTING_BANDS),
			));
		}
		if !belongs_to_mob {
			recipe.brains.personality(recipe.armed()).install(
				&mut commands,
				body,
				NpcInstall {
					at: transform.translation,
					body: npc_body,
					health,
					armed: recipe.armed(),
					poi_interests: recipe.brains.interests(),
					keep_tether_in_combat: Some(recipe.brains.keep_tether_in_combat()),
					..default()
				},
			);
		}
	}
}

/// Register just the recipe materializer for a controlled physics or rendering fixture.
/// Games install this via MobCharacterScenesPlugin.
pub fn configure_character_scene_systems(app: &mut App) {
	crate::attack::configure(app);
	app.configure_sets(Update, CharacterSceneSystems::Materialize.before(MobSystems::Bind))
		.add_systems(
			Update,
			materialize_character_scenes.in_set(CharacterSceneSystems::Materialize),
		);
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn quadrupeds_drop_incompatible_inventory() {
		let character = MobCharacter {
			num: 3.0,
			build: CharacterBuild::Tank,
			species: CharacterSpecies::Epiphant,
			inventory: CharacterInventory::Mist,
			brains: CharacterBrains::Guard,
		};
		let recipe = character.scene_recipe();
		assert_eq!(recipe.inventory_profile, CharacterInventory::Empty);
		assert!(recipe.inventory.items.is_empty());
	}

	#[test]
	fn generated_character_retains_inventory_and_build_stats() {
		let character = MobCharacter {
			num: 9.0,
			build: CharacterBuild::Master,
			species: CharacterSpecies::Braidman,
			inventory: CharacterInventory::Grunt,
			brains: CharacterBrains::Brawler,
		};
		let recipe = character.scene_recipe();
		assert!(recipe.armed());
		assert!(recipe.sheet().health > CharacterSheet::BASE.health);
	}

	#[test]
	fn player_scale_bipeds_are_the_bipeds_in_the_player_capsule_band() {
		for species in CharacterSpecies::BIPEDS {
			let capsule = MobCharacter {
				num: 1.0,
				build: CharacterBuild::Base,
				species,
				inventory: CharacterInventory::Grunt,
				brains: CharacterBrains::Brawler,
			}
			.scene_recipe()
			.locomotion_capsule();
			let height = capsule.length + 2.0 * capsule.radius;
			let in_band = (1.4..=2.1).contains(&height) && capsule.radius <= 0.5;
			assert_eq!(
				CharacterSpecies::PLAYER_SCALE_BIPEDS.contains(&species),
				in_band,
				"{species:?}: {height:.2} m tall, {:.2} m radius",
				capsule.radius
			);
		}
	}

	#[test]
	fn generated_previews_use_catalog_labels_and_preserve_the_motor_origin() {
		use characters::kin::KinPreview;
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, AssetPlugin::default()))
			.init_asset::<Mesh>()
			.add_systems(Update, materialize_character_scenes);
		let spawn = |app: &mut App, species| {
			let recipe = MobCharacter {
				num: 3.0,
				build: CharacterBuild::Base,
				species,
				inventory: CharacterInventory::Empty,
				brains: CharacterBrains::Guard,
			}
			.scene_recipe();
			app.world_mut().spawn((recipe, Transform::default())).id()
		};
		let stock = spawn(&mut app, CharacterSpecies::Braidman);
		app.update();
		assert_eq!(app.world_mut().query::<&KinPreview>().iter(app.world()).count(), 0);
		app.insert_resource(PreviewGeneratedMobs { all_studies: true });
		for species in CharacterSpecies::VALUES {
			spawn(&mut app, species);
		}
		app.update();
		let world = app.world_mut();
		let mut query = world.query_filtered::<(&ChildOf, &Transform, &Name), With<KinPreview>>();
		let mut labels = std::collections::HashSet::new();
		for (parent, transform, name) in query.iter(world) {
			let visual = parent.parent();
			assert!(world.get::<characters::CharacterRoot>(visual).is_some());
			let body = world.get::<ChildOf>(visual).unwrap().parent();
			assert_ne!(stock, body);
			let recipe = world.get::<CharacterSceneRecipe>(body).unwrap();
			let hull = recipe.locomotion_capsule();
			assert_eq!(transform.translation.y, -hull.half_height());
			assert_eq!(world.get::<CharacterStats>(body).unwrap().0, recipe.sheet());
			let species = concept_for(recipe.species).unwrap();
			assert!(name.as_str().starts_with(&format!("characters/kin/{}-", species.label())));
			labels.insert(species);
		}
		let mut modular = world.query::<(&characters::kin::Assemble, &ChildOf)>();
		for (request, parent) in modular.iter(world) {
			assert_ne!(parent.parent(), stock);
			let recipe = world.get::<CharacterSceneRecipe>(parent.parent()).unwrap();
			assert_eq!(recipe.species, CharacterSpecies::Braidman);
			assert_eq!(request.hull.half_height(), recipe.locomotion_capsule().half_height());
			labels.insert(characters::ConceptSpecies::Braidman);
		}
		assert_eq!(labels.len(), CharacterSpecies::VALUES.len());
	}
}
