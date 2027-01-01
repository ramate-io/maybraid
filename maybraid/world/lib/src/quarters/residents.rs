//! Local street destinations and small, district-owned Barking rosters.
use bevy::prelude::*;
use mob_characters::{
	brenal::{BrenalMode, CrowdMember, CrowdPatch, Pages},
	CharacterBrains, CharacterSpecies,
};
use mob_intelligence::{MemberOf, MobRespawnSupport, RosterBinding};
use mob_scenes::{Mob, MobKind, MobScene, PLAYER_GROUP};
use poi_intelligence::{PoiSupport, AGENT_SEPARATION};
use richmond::{DiscoverablePlace, DiscoverablePlaceLabel};
use urbanization_developments::quarters::{survey::Survey, Quarter, QuarterKind};

// Mob transforms are world space. Link their lifetime to the district without
// inheriting its pose. The mob presentation plugin retires unparented members.
#[derive(Component)]
#[relationship(relationship_target=Residents)]
pub(super) struct ResidentOf(pub(super) Entity);

#[derive(Component)]
#[relationship_target(relationship=ResidentOf, linked_spawn)]
pub(super) struct Residents(Vec<Entity>);

/// Leave the through lane clear. Search nearby along the same street when a
/// doorway, support or stall has claimed the preferred stop on this seed.
fn stops(quarter: Quarter) -> Vec<Vec3> {
	let Some([a, b]) = quarter.public_walk else {
		return Vec::new();
	};
	let heading = (b - a).normalize_or_zero();
	let side = heading.cross(Vec3::Y);
	let survey = Survey::new(quarter.parts);
	let mut accepted = Vec::with_capacity(5);
	for fraction in [0.08, 0.30, 0.52, 0.73, 0.93] {
		let base = a.lerp(b, fraction);
		let candidate = [0., 1., -1., 2., -2.]
			.into_iter()
			.flat_map(|dz| {
				[0.8, -0.8, 0., 1.25, -1.25]
					.into_iter()
					.map(move |dx| base + heading * dz + side * dx)
			})
			.filter_map(|at| survey.step(at))
			.find(|at| {
				accepted.iter().all(|p: &Vec3| p.xz().distance(at.xz()) > AGENT_SEPARATION)
					&& [-0.5, 0.5]
						.into_iter()
						.all(|step| survey.step(*at + heading * step).is_some())
			});
		if let Some(point) = candidate {
			accepted.push(point);
		}
	}
	accepted
}

pub(super) fn group(kind: MobKind, seed: u32, positions: &[Vec3]) -> Option<Mob> {
	let first = *positions.first()?;
	let role = match kind {
		MobKind::Pleb => CharacterBrains::Civilian,
		MobKind::Guard => CharacterBrains::Guard,
		MobKind::Raider => CharacterBrains::Raider,
		MobKind::Brawler => CharacterBrains::Brawler,
		_ => return None,
	};
	// Keep generated gear, scale and threat logic. Normal families can include
	// pets and roamers, so reserve only matching human-scale street slots.
	for lane in 0..16u32 {
		let num = (seed.wrapping_mul(2654435761).wrapping_add(lane * 7919) % 1_000_000) as f32;
		let mut mob = MobScene::for_world(kind, num).mob;
		mob.roster.members.retain(|member| {
			member.character.brains == role
				&& CharacterSpecies::PLAYER_SCALE_BIPEDS.contains(&member.character.species)
		});
		if mob.roster.members.len() < positions.len() {
			continue;
		}
		mob.roster.members.truncate(positions.len());
		for (member, at) in mob.roster.members.iter_mut().zip(positions) {
			member.offset =
				*at - first + Vec3::Y * member.character.locomotion_capsule().spawn_height();
		}
		if kind == MobKind::Pleb {
			// Keep the household home while individual civilians seek local
			// places or flee. Moving the tether while the bodies are culled
			// rematerializes the roster away from its surveyed street slots.
			mob.intelligence.journey = false;
			mob.intelligence.travel = None;
		}
		if kind != MobKind::Raider {
			let affiliations = &mut mob.intelligence.affiliations.0;
			affiliations.stop_antagonizing(PLAYER_GROUP);
			affiliations.stop_antagonizing(mob_scenes::FFA_GROUP);
		}
		return Some(mob);
	}
	None
}

pub(super) fn populate(
	commands: &mut Commands,
	root: Entity,
	site: Transform,
	kind: QuarterKind,
	seed: u32,
	q: Quarter,
) {
	let points = stops(q);
	let mut positions = Vec::new();
	for (i, at) in points.into_iter().enumerate() {
		let label = match (kind, i) {
			(QuarterKind::Exchange | QuarterKind::IronHall, 2) => DiscoverablePlaceLabel::Stall,
			(QuarterKind::Sanctuary, 4) => DiscoverablePlaceLabel::Sanctum,
			(QuarterKind::PalmCourt, 4) => DiscoverablePlaceLabel::Highrise,
			_ => DiscoverablePlaceLabel::Storey,
		};
		commands.spawn((
			ChildOf(root),
			Transform::from_translation(at),
			DiscoverablePlace::host(label, 1.5, 1.25).with_arrival_local(Some(Vec3::ZERO)),
		));
		positions.push(site.transform_point(at));
	}
	// Benchmark control keeps the same Discovery, ambient mobs and POIs.
	if positions.len() < 4
		|| (std::env::var_os("MAYBRAID_HCSG_QUARTER").is_some()
			&& std::env::var("MAYBRAID_QUARTER_RESIDENTS").as_deref() == Ok("off"))
	{
		return;
	}
	// Most districts are peaceful. Occasional raiders approach from the entry.
	let visitor = if seed % 4 == 1 && matches!(kind, QuarterKind::IronHall | QuarterKind::Exchange)
	{
		MobKind::Raider
	} else {
		MobKind::Brawler
	};
	for (family, first, slots) in [
		(visitor, 0, &positions[..1]),
		(MobKind::Pleb, 1, &positions[1..3]),
		(MobKind::Guard, 3, &positions[3..4]),
	] {
		let Some(mob) = group(family, seed, slots) else {
			continue;
		};
		let host = mob
			.into_scene()
			.with_high_radius(150.)
			.with_retain_radius(190.)
			.spawn(commands, Transform::from_translation(slots[0]));
		// Admission runs after transform propagation. Roster fulfillment can
		// read the host next Update, before Bevy computes its first world pose.
		commands.entity(host).insert((
			ResidentOf(root),
			CrowdPatch::new(root, first),
			StreetSlots(slots.into()),
			GlobalTransform::from_translation(slots[0]),
		));
	}
}

#[derive(Component)]
pub(super) struct StreetSlots(Box<[Vec3]>);

/// The outdoor support sweep can hit a gallery above the surveyed street.
/// Request the narrow floor probe only at the original slots. Later journey
/// arrivals and respawns retain the support selected by the mob systems.
pub(super) fn street_support(
	mut commands: Commands,
	bindings: Query<&RosterBinding, Added<RosterBinding>>,
	hosts: Query<&StreetSlots>,
	bodies: Query<&Transform, Without<MobRespawnSupport>>,
) {
	for binding in &bindings {
		let (Ok(slots), Ok(body)) = (hosts.get(binding.host), bodies.get(binding.body)) else {
			continue;
		};
		let Some(at) = slots.0.get(usize::from(binding.slot)) else { continue };
		if at.xz().distance(body.translation.xz()) < 0.25 {
			commands
				.entity(binding.body)
				.insert(MobRespawnSupport::new(PoiSupport::Floor, Some(at.y)));
		}
	}
}

/// Benchmark-only evidence of actual materialization and movement, separate
/// from the general world population and the number of planned roster slots.
pub(super) fn audit(
	hosts: Query<(&ResidentOf, &MobKind, &CrowdPatch)>,
	pages: Res<Pages>,
	mode: Res<BrenalMode>,
	visuals: Query<
		(&ChildOf, Has<CrowdMember>, Has<characters::member::PackedBody>, Option<&Visibility>),
		With<characters::CharacterRoot>,
	>,
	draws: Query<(), With<Mesh3d>>,
	bodies: Query<(
		Entity,
		&MemberOf,
		&Transform,
		Has<maybraid_spawns_support::PendingActorSupport>,
		Option<&Visibility>,
		Has<damage::Downed>,
	)>,
	mut origins: Local<std::collections::HashMap<Entity, Vec3>>,
	mut tick: Local<u32>,
) {
	*tick += 1;
	if !(*tick).is_multiple_of(120) {
		return;
	}
	let mut count = 0;
	let mut moving = 0;
	let mut min_y = f32::INFINITY;
	let mut max_y = f32::NEG_INFINITY;
	let mut held = 0;
	let Some((ResidentOf(owner), _, _)) = hosts.iter().next() else {
		return;
	};
	let owner = *owner;
	let (mask, meshes) = pages.patch(owner).unwrap_or((0, &[]));
	let mut expected = 0u16;
	let mut kin = 0;
	let mut legacy = 0;
	let mut duplicates = 0;
	let mut hidden = 0u16;
	let mut downed = 0u16;
	for (id, member, t, pending, body_visibility, retiring) in &bodies {
		if !hosts.contains(member.mob) {
			continue;
		}
		if let Ok((district, kind, patch)) = hosts.get(member.mob) {
			assert_eq!(district.0, owner, "benchmark requires one district");
			let bit = 1u16 << patch.lane(member.slot);
			duplicates += usize::from(expected & bit != 0);
			expected |= bit;
			let mut headings = 0;
			if retiring {
				downed |= bit;
			}
			for (parent, crowd, packed, visibility) in &visuals {
				if parent.parent() == id {
					headings += 1;
					if body_visibility == Some(&Visibility::Hidden)
						|| visibility == Some(&Visibility::Hidden)
					{
						hidden |= bit;
					}
					if crowd && packed {
						kin += 1;
					} else {
						legacy += 1;
					}
				}
			}
			duplicates += usize::from(headings > 1);
			eprintln!(
				"RESIDENT frame={} kind={kind:?} slot={} lane={} at={:?}",
				*tick,
				member.slot,
				patch.lane(member.slot),
				t.translation
			);
		}
		count += 1;
		held += usize::from(pending);
		let start = origins.entry(id).or_insert(t.translation);
		if start.xz().distance(t.translation.xz()) > 0.5 {
			moving += 1;
		}
		min_y = min_y.min(t.translation.y);
		max_y = max_y.max(t.translation.y);
	}
	let roles: Vec<_> = hosts.iter().map(|(_, kind, _)| *kind).collect();
	let submitted = meshes.iter().filter(|e| draws.contains(**e)).count();
	eprintln!("KIN frame={} mode={:?} live={count} kin={kin} legacy={legacy} duplicates={duplicates} bound={expected} hidden={hidden} downed={downed} mask={mask} draws={submitted}", *tick, *mode);
	eprintln!("RESIDENTS frame={} roles={roles:?} members={count} moved={moving} held={held} y={min_y:.2}..{max_y:.2}",*tick);
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn every_quarter_has_separated_walkable_stops() -> anyhow::Result<()> {
		for kind in QuarterKind::ALL {
			for seed in [0, 1, 7, 17, 73, 114, u32::MAX] {
				let quarter = Quarter::generate(kind, seed);
				let [start, end] = quarter.public_walk.ok_or_else(|| {
					anyhow::anyhow!("missing public walk for {kind:?} seed {seed}")
				})?;
				let points = stops(quarter);
				assert!(points.len() >= 4, "{kind:?} seed {seed}: {points:?}");
				for (i, point) in points.iter().enumerate() {
					let floor = start.y.min(end.y) - 0.2..=start.y.max(end.y) + 0.2;
					assert!(floor.contains(&point.y), "{kind:?} seed {seed}: {point:?}");
					for other in &points[..i] {
						assert!(point.xz().distance(other.xz()) > AGENT_SEPARATION);
					}
				}
			}
		}
		assert!(stops(Quarter::default()).is_empty());
		Ok(())
	}

	#[test]
	fn public_stops_have_physical_support() -> anyhow::Result<()> {
		use avian3d::prelude::Collider;
		for kind in QuarterKind::ALL {
			let q = Quarter::generate(kind, 73);
			let mut world = World::new();
			let root = world.spawn(Transform::IDENTITY).id();
			super::super::collision(&mut world.commands(), &q, root);
			world.flush();
			let mut shapes = world.query::<(&Transform, &Collider)>();
			for foot in stops(q) {
				let supported = shapes.iter(&world).any(|(t, c)| {
					c.cast_ray(
						t.translation,
						t.rotation,
						foot + Vec3::Y * 0.25,
						Vec3::NEG_Y,
						0.44,
						true,
					)
					.is_some_and(|(distance, normal)| distance > 0.16 && normal.y > 0.7)
				});
				anyhow::ensure!(supported, "{kind:?} missing physical floor at {foot:?}");
			}
		}
		Ok(())
	}

	#[test]
	fn roles_keep_capsule_clearance_and_respond_to_threats() -> anyhow::Result<()> {
		let points = [Vec3::new(15., -423., 12.), Vec3::new(11., -422.96, 12.)];
		for kind in [MobKind::Pleb, MobKind::Guard, MobKind::Brawler, MobKind::Raider] {
			let slots = if kind == MobKind::Pleb { &points[..] } else { &points[..1] };
			let mob = group(kind, 73, slots).ok_or_else(|| anyhow::anyhow!("missing {kind:?}"))?;
			assert_eq!(mob.roster.members.len(), slots.len());
			for (member, point) in mob.roster.members.iter().zip(slots) {
				let feet = slots[0] + member.offset
					- Vec3::Y * member.character.locomotion_capsule().spawn_height();
				assert!(feet.distance(*point) < 0.001);
			}
			assert_eq!(mob.intelligence.prey_targeting().is_some(), kind == MobKind::Raider);
			assert_eq!(
				mob.intelligence.affiliations.0.known_antagonists.contains_key(&PLAYER_GROUP),
				kind == MobKind::Raider
			);
			if matches!(kind, MobKind::Guard | MobKind::Pleb) {
				assert!(!mob.intelligence.journey);
				assert!(mob.intelligence.travel.is_none());
			}
		}
		Ok(())
	}

	#[test]
	fn roster_has_world_pose_before_first_propagation() {
		let mut app = App::new();
		app.add_plugins((
			MinimalPlugins,
			bevy::asset::AssetPlugin::default(),
			bevy::scene::ScenePlugin,
		));
		let world = app.world_mut();
		let site =
			Transform::from_xyz(21642., -422.88, 20784.).with_rotation(Quat::from_rotation_y(1.2));
		let owner = world.spawn(site).id();
		let kind = QuarterKind::Sanctuary;
		let q = Quarter::generate(kind, 73);
		populate(&mut world.commands(), owner, site, kind, 73, q);
		world.flush();
		let mut hosts = world.query_filtered::<(&Transform, &GlobalTransform), With<ResidentOf>>();
		assert_eq!(hosts.iter(&world).count(), 3);
		for (local, global) in hosts.iter(&world) {
			assert!(local.translation.distance(site.translation) < 120.);
			assert_eq!(global.translation(), local.translation);
		}
	}

	#[test]
	fn surveyed_floor_applies_only_to_initial_street_placement() {
		let mut app = App::new();
		app.add_systems(Update, street_support);
		let at = Vec3::new(15., -423., 12.);
		let world = app.world_mut();
		let host = world.spawn(StreetSlots(Box::new([at]))).id();
		let initial = world.spawn(Transform::from_translation(at + Vec3::Y)).id();
		let moved = world.spawn(Transform::from_translation(at + Vec3::X * 5.)).id();
		let terrain = MobRespawnSupport::new(PoiSupport::Terrain, None);
		let respawn = world.spawn((Transform::from_translation(at), terrain)).id();
		for body in [initial, moved, respawn] {
			world.spawn(RosterBinding { body, host, slot: 0 });
		}
		app.update();
		assert_eq!(
			app.world().get::<MobRespawnSupport>(initial).copied(),
			Some(MobRespawnSupport::new(PoiSupport::Floor, Some(at.y)))
		);
		assert!(app.world().get::<MobRespawnSupport>(moved).is_none());
		assert_eq!(app.world().get::<MobRespawnSupport>(respawn), Some(&terrain));
	}

	#[test]
	fn linked_rosters_retire_with_only_their_district() {
		let mut world = World::new();
		let owner = world.spawn_empty().id();
		let other = world.spawn_empty().id();
		let guard = world.spawn(ResidentOf(owner)).id();
		let visitor = world.spawn(ResidentOf(owner)).id();
		let neighbor = world.spawn(ResidentOf(other)).id();
		world.despawn(owner);
		assert!(!world.entities().contains(guard));
		assert!(!world.entities().contains(visitor));
		assert!(world.entities().contains(neighbor));
	}
}
