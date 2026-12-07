//! Materialize the captured forms on their existing owned summon entities.

use avian3d::prelude::{Position, SpatialQuery};
use bevy::prelude::*;
use bikanwarda_attacks::BikanwardaMouthSocket;
use bikanwarda_character::{
	apply_bikanwarda_assembly, encounter_meters, BikanwardaActorRecipe, BikanwardaAnchors,
	BikanwardaRoot, BikanwardaSpec,
};
use characters::{CharacterLocomotion, CharacterRecipe};
use lod_avian::PhysicsInteractionLayer;
use lubikans::{LubikanSummon, LubikanSummonPlacementRejected, LubikanSystems};
use maybraid_spawns_support::{probe_search_with_locomotion, PlacementSearch, SupportProbeOutcome};
use spotting_intelligence::{InterestLayers, SpotDirective, SpottingUser};

use crate::BikanwardaSummonForm;

#[derive(Resource, Default)]
pub(crate) struct SummonBodies;

/// Presents real Ward and Enraged actors on the generic summon lifecycle.
pub struct BikanwardaSummonBodiesPlugin;

impl Plugin for BikanwardaSummonBodiesPlugin {
	fn build(&self, app: &mut App) {
		app.init_resource::<SummonBodies>()
			.add_systems(Update, attach_summon_body.after(LubikanSystems::Summon));
	}
}

/// These cast-and-timeout summons hold position, so validate their final
/// support before furnishing the static body and enabling combat.
pub(crate) fn attach_summon_body(
	spatial: Option<SpatialQuery>,
	locomotion: Option<Res<CharacterLocomotion>>,
	summons: Query<(Entity, &LubikanSummon, &Transform), Without<BikanwardaRoot>>,
	mut rejected: MessageWriter<LubikanSummonPlacementRejected>,
	mut commands: Commands,
) {
	let locomotion = locomotion.as_deref().copied().unwrap_or_default();
	for (entity, summon, transform) in &summons {
		let spec = match BikanwardaSummonForm::from_definition(summon.definition) {
			Some(BikanwardaSummonForm::Ward) => BikanwardaSpec::ward(),
			Some(BikanwardaSummonForm::Enraged) => BikanwardaSpec::enraged(),
			None => continue,
		};
		let hull = BikanwardaActorRecipe::from_spec(spec.clone())
			.components()
			.scaled_locomotion_capsule();
		let search = PlacementSearch::outdoor_hint(
			transform.translation.xz(),
			transform.translation.y,
			hull,
		);
		let filter = PhysicsInteractionLayer::Fixed
			.query_filter()
			.with_excluded_entities([summon.owner]);
		let placement = spatial
			.as_ref()
			.map(|spatial| probe_search_with_locomotion(spatial, &filter, search, &locomotion));
		let Some(SupportProbeOutcome::Ready { pose, .. }) = placement else {
			if summon.elapsed.as_secs_f32() >= 2.0 {
				rejected.write(LubikanSummonPlacementRejected(entity));
			}
			continue;
		};
		commands.entity(entity).insert((
			Transform::from_translation(pose.position).with_rotation(transform.rotation),
			Position(pose.position),
			SpottingUser::new(
				Vec3::Y * hull.half_height() * 0.75,
				[SpotDirective::new(InterestLayers::CHARACTER, encounter_meters(50.0))],
			),
		));
		apply_bikanwarda_assembly(&mut commands, entity, &spec);

		let anchors = BikanwardaAnchors::for_capsule(hull);
		if let Some(mouth) = anchors.get(bikanwarda_character::anchors::names::MOUTH_EMIT) {
			commands.spawn((
				Name::new("bikanwarda_mouth_socket"),
				BikanwardaMouthSocket,
				ChildOf(entity),
				*mouth,
			));
		}
	}
}
