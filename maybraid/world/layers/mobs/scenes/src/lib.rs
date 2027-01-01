//! Generated rosters presented as semantic LodScene mobs with persistent brains.

mod ambient;
mod brain;
mod kind;
mod plugin;
mod roster;
mod roster_ref;
mod scene;

pub use ambient::{HerdAmbientClock, HerdVoice, HERD_NEAR};
pub use brain::{player_affiliations, MobBrain, FFA_GROUP, PLAYER_GROUP};
pub use kind::MobKind;
pub use mob_intelligence::{
	install_prey_targeting, PreySubject, PreyTargetMemory, PreyTargetingIntelligence,
};
pub use plugin::{MobLodRefreshMode, MobSceneSystems, MobScenesPlugin};
pub use roster::{MobMemberRecipe, MobRosterRecipe};
pub use roster_ref::{register_member_scene_recipe, MemberPlacement, MemberSceneRecipe};
pub use scene::{
	Mob, MobScene, DEFAULT_MOB_HIGH_RADIUS, DEFAULT_MOB_RETAIN_RADIUS, WORLD_MOB_RETAIN_RADIUS,
};
