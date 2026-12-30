//! Independent terrain detail over published Durham columns.
mod dune;
mod formation;
mod gpu;
mod physics;
mod profile;
mod recipe;
mod shore;
mod stream;
pub use dune::{Dunes, SandCover};
pub use physics::{RockActor, RockBody, RockIndex, RockQuery};
pub use recipe::{
	origin, owner, Block, FeatureId, Owner, Patch, Pending, Recipe, Samples, Surface, CAPACITY,
	SIDE,
};
pub use stream::{RockExclusion, RockExclusions, RockField, RockSettings, RockSystems};

use bevy::prelude::*;

pub struct RockFieldPlugin;

impl Plugin for RockFieldPlugin {
	fn build(&self, app: &mut App) {
		app.init_resource::<RockSettings>().init_resource::<RockField>().add_systems(
			Update,
			stream::update.in_set(RockSystems).after(lod::hcsg::HcsgSessionRestarted),
		);
		app.add_systems(Update, dune::present.after(RockSystems));
		gpu::install(app);
		physics::install(app);
	}
}
