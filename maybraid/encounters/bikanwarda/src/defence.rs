//! Bray can raise a brief defence against incoming ranged fire.

use attacks::{
	AttackPresentationEvent, AttackPresentationKind, AttackRetired, AttackStage, AttackSuspended,
	AttackSystems,
};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bikanwarda_attacks::BRAY;
use damage::{DamageApplied, DamageSystems, Health};
use encounters::{
	EncounterInstance, EncounterPhase, EncounterProgressStore, EncounterSystems,
	EncounterTimeEnabled,
};
use projectiles::ProjectileBarrier;

use crate::chains::ChainRoot;
use crate::presentation::{BossActor, BossEncounterRoot};
use crate::tether::BossTetherChain;

mod material;

use self::material::ForcefieldMaterial;

const RADIUS: f32 = 70.0;
const DURATION_SECS: f32 = 5.0;
const REARM_SECS: f32 = 12.0;
const PRESSURE_SECS: f32 = 5.0;

#[derive(Component, Default)]
pub(crate) struct BossDefence {
	rearm: Timer,
	pressure: Timer,
	chain_pressure: Option<(Vec3, f32)>,
}

impl BossDefence {
	pub(crate) fn tick(&mut self, dt: std::time::Duration) {
		self.rearm.tick(dt);
		self.pressure.tick(dt);
	}

	pub(crate) fn chain_pressure(&self, now: f32) -> Option<Vec3> {
		self.chain_pressure
			.filter(|(_, recorded)| now - recorded <= PRESSURE_SECS)
			.map(|(position, _)| position)
	}

	pub(crate) fn requested(&self) -> bool {
		self.ready() && !self.pressure.duration().is_zero() && !self.pressure.is_finished()
	}

	pub(crate) fn clear_request(&mut self) {
		self.pressure = Timer::from_seconds(0.0, TimerMode::Once);
	}

	fn ready(&self) -> bool {
		self.rearm.duration().is_zero() || self.rearm.is_finished()
	}

	fn raise(&mut self) {
		self.rearm = Timer::from_seconds(REARM_SECS, TimerMode::Once);
		self.clear_request();
	}
}

#[derive(Component)]
struct Forcefield {
	host: Entity,
	timer: Timer,
}

#[derive(Clone)]
struct ForcefieldVisual {
	mesh: Handle<Mesh>,
	rim: Handle<Mesh>,
	edge: Handle<StandardMaterial>,
}

pub(crate) fn configure(app: &mut App) {
	material::configure(app);
	app.add_systems(Update, (expire, raise_on_bray).chain().after(AttackSystems::Advance))
		.add_systems(PostUpdate, record_pressure.after(DamageSystems::Apply))
		.add_systems(
			PostUpdate,
			remove_inactive.after(EncounterSystems::Resolve).after(EncounterSystems::Phase),
		);
}

pub(crate) fn active_host(
	host: Entity,
	health: &Health,
	instance: Option<&EncounterInstance>,
	progress: Option<&EncounterProgressStore>,
) -> bool {
	!health.is_dead()
		&& !progress.zip(instance).is_some_and(|(progress, instance)| {
			progress.get(instance.id).is_none_or(|record| {
				record.instance != Some(host)
					|| record.is_finished()
					|| record.phase != EncounterPhase::Combat
			})
		})
}

fn record_pressure(
	time: Res<Time>,
	mut applied: MessageReader<DamageApplied>,
	poses: Query<&GlobalTransform>,
	tethers: Query<&ChildOf, (With<BossTetherChain>, With<ChainRoot>)>,
	hosts: Query<(&BossActor, &Health), With<BossEncounterRoot>>,
	mut actors: Query<&mut BossDefence>,
) {
	for hit in applied.read().filter(|hit| !hit.is_zero_effect()) {
		let Some(source) = hit.source else { continue };
		let chain = tethers.get(hit.target).ok();
		let host = chain.map_or(hit.target, ChildOf::parent);
		let Ok((actor, health)) = hosts.get(host) else { continue };
		if health.is_dead() || source == actor.0 || source == host {
			continue;
		}
		let Ok([source_pose, boss_pose]) = poses.get_many([source, actor.0]) else {
			continue;
		};
		let Ok(mut defence) = actors.get_mut(actor.0) else { continue };
		let source = source_pose.translation();
		if chain.is_some() {
			defence.chain_pressure = Some((source, time.elapsed_secs()));
		}
		if defence.ready()
			&& (chain.is_some()
				|| source.distance_squared(boss_pose.translation()) > RADIUS * RADIUS)
		{
			defence.pressure = Timer::from_seconds(PRESSURE_SECS, TimerMode::Once);
		}
	}
}

type ShieldHosts<'w, 's> = Query<
	'w,
	's,
	(&'static BossActor, &'static Health, Option<&'static EncounterInstance>),
	With<BossEncounterRoot>,
>;

fn raise_on_bray(
	mut presented: MessageReader<AttackPresentationEvent>,
	progress: Option<Res<EncounterProgressStore>>,
	hosts: ShieldHosts,
	mut actors: Query<
		(&ChildOf, &mut BossDefence),
		(Without<AttackSuspended>, Without<AttackRetired>),
	>,
	meshes: Option<ResMut<Assets<Mesh>>>,
	materials: Option<ResMut<Assets<StandardMaterial>>>,
	field_materials: Option<ResMut<Assets<ForcefieldMaterial>>>,
	mut visual: Local<Option<ForcefieldVisual>>,
	mut commands: Commands,
) {
	let mut assets = meshes.zip(materials).zip(field_materials);
	for event in presented.read().filter(|event| {
		event.definition == BRAY
			&& matches!(event.kind, AttackPresentationKind::Stage { to: AttackStage::Execute, .. })
	}) {
		let Ok((parent, mut defence)) = actors.get_mut(event.owner) else { continue };
		let host = parent.parent();
		let Ok((actor, health, instance)) = hosts.get(host) else { continue };
		if actor.0 != event.owner
			|| !active_host(host, health, instance, progress.as_deref())
			|| !defence.ready()
		{
			continue;
		}

		defence.raise();
		let mut field = commands.spawn((
			Name::new("Bikanwarda forcefield"),
			Forcefield { host, timer: Timer::from_seconds(DURATION_SECS, TimerMode::Once) },
			ProjectileBarrier { radius: RADIUS, owner: event.owner },
			ChildOf(event.owner),
			Transform::IDENTITY,
			Visibility::Inherited,
		));
		if let Some(((meshes, materials), field_materials)) = assets.as_mut() {
			let visual = visual.get_or_insert_with(|| ForcefieldVisual {
				mesh: meshes.add(Sphere::new(RADIUS).mesh().uv(64, 32)),
				rim: meshes.add(Torus::new(RADIUS - 0.16, RADIUS + 0.16)),
				edge: materials.add(StandardMaterial {
					base_color: Color::srgba(0.38, 1.0, 0.80, 0.7),
					alpha_mode: AlphaMode::Add,
					unlit: true,
					..default()
				}),
			});
			let field = field
				.insert((
					Mesh3d(visual.mesh.clone()),
					MeshMaterial3d(field_materials.add(ForcefieldMaterial::new(DURATION_SECS))),
					NotShadowCaster,
				))
				.id();
			commands.spawn((
				Mesh3d(visual.rim.clone()),
				MeshMaterial3d(visual.edge.clone()),
				NotShadowCaster,
				ChildOf(field),
			));
		}
		debug!(owner = ?event.owner, radius = RADIUS, duration = DURATION_SECS, "raised Bikanwarda forcefield");
	}
}

fn expire(
	time: Res<Time>,
	enabled: Option<Res<EncounterTimeEnabled>>,
	mut fields: Query<(Entity, &mut Forcefield, Option<&MeshMaterial3d<ForcefieldMaterial>>)>,
	mut materials: Option<ResMut<Assets<ForcefieldMaterial>>>,
	mut commands: Commands,
) {
	if enabled.as_ref().is_some_and(|enabled| !enabled.0) {
		return;
	}
	for (entity, mut field, material) in &mut fields {
		if field.timer.tick(time.delta()).is_finished() {
			commands.entity(entity).try_despawn();
			continue;
		}
		let material = material
			.zip(materials.as_deref_mut())
			.and_then(|(handle, materials)| materials.get_mut(&handle.0));
		if let Some(mut material) = material {
			material.set_age(field.timer.elapsed_secs());
		}
	}
}

fn remove_inactive(
	progress: Option<Res<EncounterProgressStore>>,
	hosts: ShieldHosts,
	actors: Query<(), (With<BossDefence>, Without<AttackSuspended>, Without<AttackRetired>)>,
	fields: Query<(Entity, &Forcefield, &ChildOf)>,
	mut commands: Commands,
) {
	for (entity, field, parent) in &fields {
		let actor = parent.parent();
		let active = actors.contains(actor)
			&& hosts.get(field.host).is_ok_and(|(bound, health, instance)| {
				bound.0 == actor && active_host(field.host, health, instance, progress.as_deref())
			});
		if !active {
			commands.entity(entity).try_despawn();
		}
	}
}
