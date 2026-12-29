//! Charge owned Bikanwarda forms near the loaded encounter pillar.

use std::time::Duration;

use bevy::{prelude::*, transform::TransformSystems};
use bikanwarda_encounter::{BossColumn, BossEncounterRoot};
use bikanwarda_lubikans::{BIKANWARDA_ENRAGED_ACCOUNT, BIKANWARDA_WARD_ACCOUNT};
use damage::{Downed, Health};
use lod::hcsg::RetiredHost;
use lubikans::{
	LubikanAwardPhase, LubikanBodyOf, LubikanCatalog, LubikanChargeReason, LubikanChargeRequest,
	LubikanLedger,
};
use maybraid_session::{WorldGameplayEnabled, WorldPlaySessionEnded};
use maybraid_spawns_support::PendingActorSupport;
use world_player::{AwaitingTerrainSurface, Player};

const RADIUS: f32 = 30.0;
const CHARGE: f32 = 25.0;
const INTERVAL: Duration = Duration::from_secs(5);
const FORMS: [lubikans::LubikanAccountId; 2] =
	[BIKANWARDA_WARD_ACCOUNT, BIKANWARDA_ENRAGED_ACCOUNT];

#[derive(Default)]
struct PillarDwell {
	visit: Option<(Entity, Entity, Entity)>,
	elapsed: Duration,
}

impl PillarDwell {
	fn reset(&mut self) {
		*self = Self::default();
	}
}

type ReadyPlayer<'w, 's> = Query<
	'w,
	's,
	(Entity, &'static GlobalTransform, &'static Health, Option<&'static LubikanBodyOf>),
	(With<Player>, Without<Downed>, Without<AwaitingTerrainSurface>, Without<PendingActorSupport>),
>;

pub(super) fn configure(app: &mut App) {
	app.add_systems(
		PostUpdate,
		charge_near_pillar
			.in_set(LubikanAwardPhase::Credit)
			.after(TransformSystems::Propagate),
	);
}

fn charge_near_pillar(
	time: Res<Time>,
	gameplay: Res<WorldGameplayEnabled>,
	mut ended: MessageReader<WorldPlaySessionEnded>,
	players: ReadyPlayer,
	columns: Query<(Entity, &GlobalTransform, &ChildOf), With<BossColumn>>,
	hosts: Query<(), (With<BossEncounterRoot>, Without<RetiredHost>)>,
	ledgers: Query<&LubikanLedger>,
	catalog: Res<LubikanCatalog>,
	mut dwell: Local<PillarDwell>,
	mut charges: MessageWriter<LubikanChargeRequest>,
) {
	if ended.read().count() != 0 {
		dwell.reset();
		return;
	}
	if !gameplay.0 {
		return;
	}
	let Ok((player, pose, health, body_of)) = players.single() else {
		dwell.reset();
		return;
	};
	let holder = body_of.map_or(player, LubikanBodyOf::character);
	let Ok(ledger) = ledgers.get(holder) else {
		dwell.reset();
		return;
	};
	if health.is_dead() || !FORMS.into_iter().any(|form| ledger.contains(form)) {
		dwell.reset();
		return;
	}
	// In overlapping areas, finish the interval at the same eligible pillar.
	let nearby = columns
		.iter()
		.filter(|(_, _, parent)| hosts.contains(parent.parent()))
		.filter_map(|(column, transform, _)| {
			let origin = transform.translation();
			let squared = pose.translation().distance_squared(origin);
			let visit = (player, holder, column);
			let new_visit = Some(visit) != dwell.visit;
			(squared <= RADIUS * RADIUS).then_some((new_visit, squared, origin, visit))
		})
		.min_by(|(new_a, distance_a, ..), (new_b, distance_b, ..)| {
			new_a.cmp(new_b).then_with(|| distance_a.total_cmp(distance_b))
		});
	let Some((new_visit, _, origin, visit)) = nearby else {
		dwell.reset();
		return;
	};
	if new_visit {
		*dwell = PillarDwell { visit: Some(visit), ..default() };
	}
	dwell.elapsed += time.delta();
	if dwell.elapsed < INTERVAL {
		return;
	}
	// A slow frame can grant only one pulse, with no stored catch-up awards.
	dwell.elapsed = Duration::ZERO;
	for form in FORMS {
		let Some(account) = ledger.account(form) else { continue };
		let current = account.charge();
		let cap = catalog
			.get(form.definition())
			.map_or(current.capacity(), |row| row.stock_capacity());
		let amount = (cap - current.current()).min(CHARGE);
		if amount > 0.0 {
			debug!(target: "world.charge", ?player, account = form.to_bits(), amount, ?origin, "queued Bikanwarda pillar charge");
			charges.write(LubikanChargeRequest::new(
				player,
				Some(form),
				amount,
				LubikanChargeReason::OCCUPANCY,
				Some(origin),
			));
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy::time::TimeUpdateStrategy;
	use lubikans::{LubikanAccountId, LubikanSelfConfig, LubikansPlugin};

	fn setup() -> (App, Entity, Entity) {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, TransformPlugin, LubikansPlugin))
			.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(250)))
			.insert_resource(WorldGameplayEnabled(true))
			.add_message::<WorldPlaySessionEnded>();
		configure(&mut app);
		let ward = bikanwarda_lubikans::ward_definition();
		let enraged = bikanwarda_lubikans::enraged_definition();
		let mut catalog = app.world_mut().resource_mut::<LubikanCatalog>();
		catalog.register(ward);
		catalog.register(enraged);
		let holder = app.world_mut().spawn_empty().id();
		let mut ledger = LubikanLedger::with_self(&LubikanSelfConfig::default());
		ledger.ensure_owned(ward);
		app.world_mut().entity_mut(holder).insert(ledger);
		let player = spawn_player(&mut app, holder);
		app.update();
		(app, player, holder)
	}

	fn spawn_player(app: &mut App, holder: Entity) -> Entity {
		app.world_mut()
			.spawn((
				Player,
				LubikanBodyOf(holder),
				Health::default(),
				Transform::from_xyz(4.0, -350.0, 0.0),
			))
			.id()
	}

	fn spawn_pillar(app: &mut App, x: f32) -> Entity {
		let host = app
			.world_mut()
			.spawn((BossEncounterRoot, Transform::from_xyz(x, -350.0, 0.0)))
			.id();
		app.world_mut()
			.spawn((BossColumn, ChildOf(host), Transform::from_xyz(2.0, 2.0, 0.0)));
		host
	}

	fn charge(app: &App, holder: Entity, account: LubikanAccountId) -> Option<f32> {
		app.world()
			.get::<LubikanLedger>(holder)?
			.account(account)
			.map(|row| row.charge().current())
	}

	fn advance(app: &mut App, ticks: usize) {
		for _ in 0..ticks {
			app.update();
		}
	}

	#[test]
	fn completed_pillar_charges_owned_forms_once_per_interval_and_caps() -> anyhow::Result<()> {
		let (mut app, _, holder) = setup();
		spawn_pillar(&mut app, 0.0);
		spawn_pillar(&mut app, 9.0);
		app.world_mut()
			.get_mut::<LubikanLedger>(holder)
			.ok_or_else(|| anyhow::anyhow!("bound character ledger"))?
			.ensure_owned(bikanwarda_lubikans::enraged_definition());
		advance(&mut app, 19);
		assert_eq!(charge(&app, holder, BIKANWARDA_WARD_ACCOUNT), Some(0.0));
		advance(&mut app, 1);
		assert_eq!(charge(&app, holder, BIKANWARDA_WARD_ACCOUNT), Some(25.0));
		assert_eq!(charge(&app, holder, BIKANWARDA_ENRAGED_ACCOUNT), Some(25.0));
		advance(&mut app, 100);
		assert_eq!(charge(&app, holder, BIKANWARDA_WARD_ACCOUNT), Some(100.0));
		assert_eq!(charge(&app, holder, BIKANWARDA_ENRAGED_ACCOUNT), Some(100.0));
		assert_eq!(charge(&app, holder, LubikanAccountId::SELF), Some(0.0));
		Ok(())
	}

	#[test]
	fn paused_time_and_unloaded_sites_do_not_charge_or_grant_forms() -> anyhow::Result<()> {
		let (mut app, player, holder) = setup();
		let host = spawn_pillar(&mut app, 0.0);
		advance(&mut app, 19);
		app.world_mut().insert_resource(WorldGameplayEnabled(false));
		advance(&mut app, 30);
		assert_eq!(charge(&app, holder, BIKANWARDA_WARD_ACCOUNT), Some(0.0));
		app.world_mut().insert_resource(WorldGameplayEnabled(true));
		advance(&mut app, 1);
		assert_eq!(charge(&app, holder, BIKANWARDA_WARD_ACCOUNT), Some(25.0));
		assert_eq!(charge(&app, holder, BIKANWARDA_ENRAGED_ACCOUNT), None);

		advance(&mut app, 19);
		app.world_mut()
			.entity_mut(player)
			.insert(Transform::from_xyz(35.0, -350.0, 0.0));
		advance(&mut app, 20);
		app.world_mut().entity_mut(player).insert(Transform::from_xyz(4.0, -350.0, 0.0));
		advance(&mut app, 19);
		assert_eq!(charge(&app, holder, BIKANWARDA_WARD_ACCOUNT), Some(25.0));
		app.world_mut().entity_mut(host).insert(RetiredHost);
		advance(&mut app, 20);
		assert_eq!(charge(&app, holder, BIKANWARDA_WARD_ACCOUNT), Some(25.0));
		app.world_mut().despawn(host);
		spawn_pillar(&mut app, 0.0);
		app.world_mut()
			.get_mut::<Health>(player)
			.ok_or_else(|| anyhow::anyhow!("active player health"))?
			.current = 0.0;
		advance(&mut app, 20);
		assert_eq!(charge(&app, holder, BIKANWARDA_WARD_ACCOUNT), Some(25.0));
		Ok(())
	}

	#[test]
	fn pillar_replacement_body_replacement_and_session_end_reset_the_interval() {
		let (mut app, player, holder) = setup();
		let host = spawn_pillar(&mut app, 0.0);
		advance(&mut app, 19);
		app.world_mut().entity_mut(host).insert(RetiredHost);
		spawn_pillar(&mut app, 1.0);
		advance(&mut app, 1);
		assert_eq!(charge(&app, holder, BIKANWARDA_WARD_ACCOUNT), Some(0.0));

		advance(&mut app, 18);
		app.world_mut().despawn(player);
		spawn_player(&mut app, holder);
		advance(&mut app, 1);
		assert_eq!(charge(&app, holder, BIKANWARDA_WARD_ACCOUNT), Some(0.0));

		advance(&mut app, 18);
		app.world_mut().write_message(WorldPlaySessionEnded);
		advance(&mut app, 20);
		assert_eq!(charge(&app, holder, BIKANWARDA_WARD_ACCOUNT), Some(0.0));
		advance(&mut app, 1);
		assert_eq!(charge(&app, holder, BIKANWARDA_WARD_ACCOUNT), Some(25.0));
	}
}
