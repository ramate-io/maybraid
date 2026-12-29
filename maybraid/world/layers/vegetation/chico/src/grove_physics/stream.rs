//! Independent reads of the same generation scheme as visual presentation.
//! Tickets retain their snapshot until the last interested actor leaves.
use super::{DistantGeometry, ForestPhysics, GroveActor};
use crate::{ForestGround, GroveGpuVisuals, GrownGrove};
use bevy::prelude::*;
use bevy::shape::Aabb3d;
use lod::hcsg::{HcsgClass, HcsgDemand, HcsgStorage, HcsgTicket, TicketPoll};
use std::collections::{HashMap, HashSet};

// Share subscriptions between actors. Overlap avoids any uncovered seam while
// the next block loads. The request also includes roots of overhanging trees.
const CELL: f32 = 256.;
const OVERLAP: f32 = 80.;
const ROOT_MARGIN: f32 = 256.;
const MAX_REGIONS: usize = 40;
const MAX_NEW: usize = 2;
const KEEP_FRAMES: u32 = 120;

fn cell(at: Vec3) -> IVec2 {
	(at.xz() / CELL).floor().as_ivec2()
}
fn region(key: IVec2, pad: f32) -> Aabb3d {
	let low = key.as_vec2() * CELL;
	Aabb3d::from_min_max(
		Vec3::new(low.x - pad, -10000., low.y - pad),
		Vec3::new(low.x + CELL + pad, 10000., low.y + CELL + pad),
	)
}
struct Region<G: ForestGround> {
	ticket: HcsgTicket<GrownGrove<G>>,
	ready: bool,
	stamp: u32,
	read: usize,
}
pub(super) struct Demand<G: ForestGround> {
	regions: HashMap<IVec2, Region<G>>,
	frame: u32,
	epoch: Option<u64>,
	requests: HashMap<IVec2, u32>,
	wanted: HashSet<IVec2>,
}
impl<G: ForestGround> Default for Demand<G> {
	fn default() -> Self {
		Self { regions: default(), frame: 0, epoch: None, requests: default(), wanted: default() }
	}
}

pub(super) fn stream<G: ForestGround>(
	demand: Res<HcsgDemand>,
	storage: Res<HcsgStorage>,
	actors: Query<&Transform, With<GroveActor>>,
	mut subscriptions: Local<Demand<G>>,
	mut forest: ResMut<ForestPhysics>,
	mut commands: Commands,
	published: Option<Res<DistantGeometry>>,
	detail: Option<Res<lod_avian::DistantDetail>>,
) {
	let Ok(epoch) = demand.try_epoch() else { return };
	let subs = &mut *subscriptions;
	if subs.epoch != Some(epoch) {
		*subs = Demand { epoch: Some(epoch), ..default() };
		forest.clear(&mut commands);
	}
	if !GroveGpuVisuals::admitted() {
		if published.is_some() {
			commands.remove_resource::<DistantGeometry>();
			forest.clear(&mut commands);
			*subs = Demand::default();
		}
		return;
	}
	if published.is_none() {
		commands
			.insert_resource(DistantGeometry::with_detail(forest.rays.clone(), detail.as_deref()));
	}
	subs.frame = subs.frame.wrapping_add(1);
	let now = subs.frame;
	let wanted = &mut subs.wanted;
	wanted.clear();
	for actor in &actors {
		wanted.insert(cell(actor.translation));
	}
	for point in forest.rays.take_requests() {
		subs.requests.insert(cell(point), now);
	}
	subs.requests.retain(|_, t| now.wrapping_sub(*t) <= KEEP_FRAMES);
	let mut dirty = false;
	// Immediately release speculative tickets when an actor would be starved.
	// A busy ray must never block movement in a newly visited cell.
	let missing = wanted.iter().filter(|key| !subs.regions.contains_key(key)).count();
	if missing > 0 && subs.regions.len() + missing > MAX_REGIONS {
		subs.regions.retain(|key, _| wanted.contains(key));
		dirty = true;
	}
	let mut starts = 0;
	// Gameplay actors get first claim, ahead of lookahead for long rays.
	for &key in wanted.iter().chain(subs.requests.keys()) {
		if let Some(r) = subs.regions.get_mut(&key) {
			r.stamp = now;
			continue;
		}
		if starts >= MAX_NEW || (subs.regions.len() >= MAX_REGIONS && !wanted.contains(&key)) {
			continue;
		}
		if let Ok(ticket) = demand.try_request(region(key, OVERLAP + ROOT_MARGIN), HcsgClass::Near)
		{
			subs.regions.insert(key, Region { ticket, ready: false, stamp: now, read: 0 });
			starts += 1;
		}
	}
	// Poll actor tickets first and rotate through busy cells fairly.
	let mut pending = subs
		.regions
		.iter()
		.filter(|(_, r)| !r.ready)
		.map(|(&key, _)| key)
		.collect::<Vec<_>>();
	pending.sort_unstable_by_key(|k| (!wanted.contains(k), k.x, k.y));
	let active = pending.partition_point(|k| wanted.contains(k));
	if active > 0 {
		pending[..active].rotate_left(now as usize % active);
	}
	let other = pending.len() - active;
	if other > 0 {
		pending[active..].rotate_left(now as usize % other);
	}
	pending.truncate(4);
	subs.regions.retain(|key, r| {
		if now.wrapping_sub(r.stamp) > KEEP_FRAMES {
			dirty = true;
			return false;
		}
		if r.ready || !pending.contains(key) {
			return true;
		}

		let Ok(status) = r.ticket.try_poll(&storage) else { return true };
		if matches!(status, TicketPoll::Failed | TicketPoll::Stale) {
			dirty = true;
			return false;
		}
		for grove in &r.ticket.values()[r.read..] {
			if !grove.plants().is_empty() {
				forest.register(grove.id, grove.plants());
			}
		}
		r.read = r.ticket.values().len();
		r.ready = status == TicketPoll::Ready;
		dirty |= r.ready;
		true
	});
	if dirty {
		let keep: HashSet<_> =
			subs.regions.values().flat_map(|r| r.ticket.values()).map(|v| v.id).collect();
		forest.retain_sources(&keep);
		forest.coverage = subs
			.regions
			.iter()
			.filter(|(_, r)| r.ready)
			.map(|(&cell, _)| region(cell, OVERLAP))
			.collect();
		forest.rays.set_coverage(forest.coverage.clone());
	}
}
