//! HCSG presentation plugin for boss encounters.
//!
//! Presents generated boss encounters within channel regions. Each boss gets
//! a unique host with its own presentation lifecycle.
//!
//! The encounter owns its Doric column, cover, and spiritual tether.

use std::marker::PhantomData;

use avian3d::prelude::{Collider, Position, RigidBody, Sensor, SpatialQuery};
use bevy::prelude::*;
use bikanwarda_character::{encounter_meters, BikanwardaSpec};
use damage::Health;
use doric_column::{
	spawn::DoricColumnCoverShapes, spawn_doric_column_encounter, DoricColumnSpec,
	DoricColumnTerrainPlacement,
};
use encounters::EncounterInstance;
use lod::hcsg::PresentationPlugin;
use lod::lod_ref::LodRef;
use lod::scene::{LodScene, LodSceneLevel, LodSceneStatus};
use lod_avian::PhysicsInteractionLayer;

use crate::generation::BikanwardaBossEncounter;
use crate::identity::chained_encounter_id;

/// **PLACEHOLDER**: Boss health for chained encounter.
///
/// TODO: Derive from combat tuning / boss recipe once encounter balancing is complete.
/// Current value chosen to allow multiple player attack cycles for testing.
pub const PLACEHOLDER_BOSS_HEALTH: f32 = 1000.0;

/// Marks the root of a presented boss encounter.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct BossEncounterRoot;

/// Marker requesting actual boss assembly spawn.
#[derive(Component, Clone, Debug, Default)]
pub struct RequestBossAssembly {
	pub spec: BikanwardaSpec,
}

/// Relationship from encounter host to its spawned boss actor.
///
/// The host owns BossEncounterRoot, Health, and EncounterInstance.
/// The actor (child entity) owns BikanwardaRoot, actor components, and attack systems.
/// This relationship enables combat/attack/tether queries to find the actor from the host.
#[derive(Component, Clone, Copy, Debug)]
pub struct BossActor(pub Entity);

/// The encounter's column collider and parent of the Doric visual kit.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct BossColumn;

/// The cover collider at the base of the column.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct BossPedestal;

/// Authored 8 m XZ offset from boss to pillar, at live encounter scale.
pub const COLUMN_OFFSET_XZ: Vec2 = Vec2::new(encounter_meters(8.0), 0.0);
pub const PEDESTAL_RADIUS: f32 = encounter_meters(2.0);
pub const PEDESTAL_HEIGHT: f32 = encounter_meters(3.0);
pub const COLUMN_RADIUS: f32 = encounter_meters(1.0);
pub const COLUMN_HEIGHT: f32 = encounter_meters(15.0);

#[derive(Component)]
pub(crate) struct BossColumnVisual {
	pub tether_socket: Entity,
}

#[derive(Component)]
pub(crate) struct BossColumnGrounded;

/// Reuse the column kit's part geometry, materials, and shaft sockets. The
/// encounter already supplies cover colliders at its authored dimensions.
pub(crate) fn attach_column_visual(
	mut commands: Commands,
	columns: Query<Entity, (With<BossColumn>, Without<BossColumnVisual>)>,
) {
	for column in &columns {
		let mut spec = DoricColumnSpec::default();
		spec.scale = Vec3::splat((COLUMN_HEIGHT + PEDESTAL_HEIGHT) / spec.dims.total_height());
		let ground = Transform::from_xyz(0.0, -PEDESTAL_HEIGHT - COLUMN_HEIGHT * 0.5, 0.0);
		let kit = spawn_doric_column_encounter(&mut commands, &spec, ground, false);
		commands
			.entity(kit)
			.insert(ChildOf(column))
			.remove::<(DoricColumnCoverShapes, DoricColumnTerrainPlacement)>();
		let layout = spec.layout();
		let above_plinth = encounter_meters(1.0);
		let taper = layout.shaft.radius_top - layout.shaft.radius_bottom;
		let shaft_radius = layout.shaft.radius_bottom + taper * above_plinth / layout.shaft.height;
		let tether_socket = commands
			.spawn((
				Name::new("lower-pillar-tether-socket"),
				Transform::from_xyz(
					-shaft_radius - layout.chain_anchor_outset,
					layout.plinth.height + above_plinth,
					0.0,
				),
				ChildOf(kit),
			))
			.id();
		commands.entity(column).insert(BossColumnVisual { tether_socket });
	}
}

/// Fit both prop colliders at their own footprint when fixed ground streams in.
pub(crate) fn ground_column(
	mut commands: Commands,
	spatial: Option<SpatialQuery>,
	hosts: Query<(&GlobalTransform, &Children, Option<&BossActor>), With<BossEncounterRoot>>,
	columns: Query<(), With<BossColumn>>,
	pedestals: Query<(), (With<BossPedestal>, Without<BossColumnGrounded>)>,
	sensors: Query<(), With<Sensor>>,
	mut transforms: Query<&mut Transform, Or<(With<BossColumn>, With<BossPedestal>)>>,
) {
	let Some(spatial) = spatial else { return };
	for (host, children, actor) in &hosts {
		let Some(pedestal) = children.iter().find(|&entity| pedestals.contains(entity)) else {
			continue;
		};
		let Some(column) = children.iter().find(|&entity| columns.contains(entity)) else {
			continue;
		};
		let Ok([mut base, mut pillar]) = transforms.get_many_mut([pedestal, column]) else {
			continue;
		};
		let hint = host.transform_point(base.translation - Vec3::Y * PEDESTAL_HEIGHT * 0.5);
		let origin = hint + Vec3::Y * COLUMN_HEIGHT;
		let mut filter = PhysicsInteractionLayer::Fixed
			.query_filter()
			.with_excluded_entities([pedestal, column]);
		if let Some(actor) = actor {
			filter.excluded_entities.insert(actor.0);
		}
		let Some(hit) = spatial.cast_ray_predicate(
			origin,
			Dir3::NEG_Y,
			COLUMN_HEIGHT * 3.0,
			false,
			&filter,
			&|entity| !sensors.contains(entity),
		) else {
			continue;
		};
		let ground = origin - Vec3::Y * hit.distance;
		let delta = host.affine().inverse().transform_vector3(ground - hint);
		base.translation += delta;
		pillar.translation += delta;
		commands
			.entity(pedestal)
			.insert((Position(host.transform_point(base.translation)), BossColumnGrounded));
		commands
			.entity(column)
			.insert(Position(host.transform_point(pillar.translation)));
	}
}

/// One LOD level: boss character with physics and presentation.
///
/// The prop cover starts at authored height and settles to its own terrain contact.
impl LodScene for BikanwardaBossEncounter {
	fn scene_lod_status(&self, _lod_ref: &LodRef) -> LodSceneStatus {
		LodSceneStatus::Unchanged
	}

	fn scene_with_level(&self, _lod_ref: &LodRef, _level: LodSceneLevel) -> impl Scene + 'static {
		let name = Name::new(format!(
			"boss-encounter-{}",
			chained_encounter_id().slug_str().unwrap_or("unknown")
		));
		let instance = EncounterInstance::new(chained_encounter_id());
		let position = self.boss_position;
		let terrain_y = self.terrain_y;
		let spec = self.boss.value.actor.recipe.spec.clone();

		// Column stands BESIDE the boss (not underneath), both grounded at terrain Y.
		let column_offset_xz = COLUMN_OFFSET_XZ;

		// Child transforms are LOCAL to root. Root is at boss position (terrain_y + hull_offset).
		// Pedestal and column grounded at terrain_y, so their local Y = terrain_y - position.y
		let local_ground_y = terrain_y - position.y;

		let pedestal_local_y = local_ground_y + PEDESTAL_HEIGHT * 0.5;
		let column_local_y = local_ground_y + PEDESTAL_HEIGHT + COLUMN_HEIGHT * 0.5;

		// Build child scenes for pedestal and column as separate entities
		let children: Vec<Box<dyn Scene>> = vec![
			Box::new(bsn! {
				Name::new("boss-pedestal")
				BossPedestal
				Transform::from_translation(Vec3::new(column_offset_xz.x, pedestal_local_y, column_offset_xz.y))
				Visibility::default()
				Collider::cylinder(PEDESTAL_RADIUS, PEDESTAL_HEIGHT)
				RigidBody::Static
				PhysicsInteractionLayer::fixed_layers()
			}),
			Box::new(bsn! {
				Name::new("boss-column")
				BossColumn
				Transform::from_translation(Vec3::new(column_offset_xz.x, column_local_y, column_offset_xz.y))
				Visibility::default()
				Collider::cylinder(COLUMN_RADIUS, COLUMN_HEIGHT)
				RigidBody::Static
				PhysicsInteractionLayer::fixed_layers()
			}),
		];

		// Boss health (placeholder - see PLACEHOLDER_BOSS_HEALTH doc)
		let boss_health = Health::from_max(PLACEHOLDER_BOSS_HEALTH);

		// Root entity with boss assembly and children for column/pedestal
		bsn! {
			~{name}
			BossEncounterRoot::default()
			instance
			boss_health
			RequestBossAssembly { spec }
			Transform::from_translation(position)
			Visibility::default()
			Children [ {children} ]
		}
	}
}

/// Presents boss encounters over channel `C` within its regions.
///
/// Each generated encounter gets one host with its own scene. Hosts retire
/// when the viewer leaves the region.
pub struct BossEncounterPresentationPlugin<C>(PhantomData<fn() -> C>);

impl<C> Default for BossEncounterPresentationPlugin<C> {
	fn default() -> Self {
		Self(PhantomData)
	}
}

impl<C: Send + Sync + 'static> Plugin for BossEncounterPresentationPlugin<C> {
	fn build(&self, app: &mut App) {
		app.add_plugins(PresentationPlugin::<C, BikanwardaBossEncounter>::default());
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use avian3d::prelude::PhysicsPlugins;
	use bevy::app::App;
	use bevy::time::TimeUpdateStrategy;
	use lod::hcsg::{HcsgBoundsPlugin, HcsgClass, ViewerHcsgBounds};

	struct TestChannel;

	impl ViewerHcsgBounds for TestChannel {
		const CLASS: HcsgClass = HcsgClass::Near;

		fn regions_around(viewer: Vec3) -> Vec<bevy::shape::Aabb3d> {
			vec![bevy::shape::Aabb3d::new(viewer, Vec3::splat(100.0))]
		}
	}

	#[test]
	fn presentation_plugin_builds() {
		let mut app = App::new();
		app.add_plugins((
			bevy::MinimalPlugins,
			HcsgBoundsPlugin::<TestChannel>::default(),
			BossEncounterPresentationPlugin::<TestChannel>::default(),
		));
	}

	#[test]
	fn column_uses_ground_at_the_pedestal_footprint() -> anyhow::Result<()> {
		let mut app = App::new();
		app.add_plugins((
			MinimalPlugins,
			TransformPlugin,
			AssetPlugin::default(),
			bevy::mesh::MeshPlugin,
			PhysicsPlugins::default(),
		))
		.insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(20)))
		.add_systems(PostUpdate, ground_column.after(bevy::transform::TransformSystems::Propagate));
		let world = app.world_mut();
		let host = world.spawn((BossEncounterRoot, Transform::from_xyz(20.0, 0.0, -30.0))).id();
		let base = world
			.spawn((
				ChildOf(host),
				BossPedestal,
				Transform::from_xyz(3.0, PEDESTAL_HEIGHT * 0.5, 0.0),
				RigidBody::Static,
				Collider::cylinder(PEDESTAL_RADIUS, PEDESTAL_HEIGHT),
				PhysicsInteractionLayer::fixed_layers(),
			))
			.id();
		let column = world
			.spawn((
				ChildOf(host),
				BossColumn,
				Transform::from_xyz(3.0, PEDESTAL_HEIGHT + COLUMN_HEIGHT * 0.5, 0.0),
				RigidBody::Static,
				Collider::cylinder(COLUMN_RADIUS, COLUMN_HEIGHT),
				PhysicsInteractionLayer::fixed_layers(),
			))
			.id();
		world.spawn((
			Transform::from_xyz(23.0, 1.8, -30.0),
			RigidBody::Static,
			Collider::cuboid(2.0, 0.4, 2.0),
			PhysicsInteractionLayer::fixed_layers(),
		));
		app.finish();
		app.cleanup();
		for _ in 0..8 {
			app.update();
		}
		let world = app.world();
		assert!(world.get::<BossColumnGrounded>(base).is_some());
		let at = world
			.get::<GlobalTransform>(base)
			.ok_or_else(|| anyhow::anyhow!("base pose"))?
			.translation();
		assert!(at.distance(Vec3::new(23.0, 2.0 + PEDESTAL_HEIGHT * 0.5, -30.0)) < 0.01, "{at:?}");
		let shaft = world
			.get::<GlobalTransform>(column)
			.ok_or_else(|| anyhow::anyhow!("column pose"))?
			.translation();
		assert!((shaft.y - (2.0 + PEDESTAL_HEIGHT + COLUMN_HEIGHT * 0.5)).abs() < 0.01);
		Ok(())
	}
}
