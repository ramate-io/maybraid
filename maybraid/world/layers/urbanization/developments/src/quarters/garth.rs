//! The temple-garden family: Spire Court, Hanging Cloisters and the
//! ordinary precincts that sustain them. Every type publishes one
//! [`GarthContract`] before any geometry exists, so a settlement can fit
//! thresholds, grades, water and shared spans from the plan alone.
use super::*;
use bevy_math::{vec2, vec3 as v, Vec2, Vec3Swizzles};

#[cfg(test)]
mod checks;
mod cloister;
mod crown;
mod kit;
mod plots;
mod precinct;
mod rooms;
mod spire;
mod works;

pub use cloister::{CloisterForm, CloisterSite};
pub use plots::{GarthPlot, GarthPlotKind};
pub use precinct::{Precinct, PrecinctUse};
pub use rooms::{GarthRoom, GarthRooms};
pub use spire::{SpireForm, SpirePlot, SpireRank, SpireSite};
pub use works::{GarthWorks, StreetStyle, WorksEnd};

/// Who a threshold serves. Upper thresholds meet settlement-owned spans.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateRole {
	Public,
	Side,
	Service,
	Upper,
}

/// A threshold on the plot boundary in local metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
	pub role: GateRole,
	pub at: Vec3,
	/// Outward horizontal direction.
	pub out: Vec2,
	pub width: f32,
}

/// An axis-aligned local volume. `lo.y..hi.y` bounds its height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Envelope {
	pub name: &'static str,
	pub lo: Vec3,
	pub hi: Vec3,
}

impl Envelope {
	fn new(name: &'static str, x: [f32; 2], y: [f32; 2], z: [f32; 2]) -> Self {
		Self {
			name,
			lo: v(x[0].min(x[1]), y[0], z[0].min(z[1])),
			hi: v(x[0].max(x[1]), y[1], z[0].max(z[1])),
		}
	}
	pub fn center(&self) -> Vec3 {
		self.lo.midpoint(self.hi)
	}
	pub fn half(&self) -> Vec2 {
		(self.hi - self.lo).xz() * 0.5
	}
}

/// A named walkable sequence from one landing to another.
#[derive(Clone, Debug, PartialEq)]
pub struct GarthRoute {
	pub name: &'static str,
	pub role: GateRole,
	pub points: Vec<Vec3>,
}

/// Everything a planner or a test needs without expanding geometry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GarthContract {
	pub gates: Vec<Gate>,
	/// Ground terraces. `hi.y` is the finished grade under that rectangle.
	pub grades: Vec<Envelope>,
	/// Volumes that must stay open, including streets under raised decks.
	pub clearances: Vec<Envelope>,
	/// Parts of the reservation left to a neighbour or a liminal plot.
	pub rebates: Vec<Envelope>,
	/// Footprints of the piers that carry raised structure.
	pub piers: Vec<Envelope>,
	/// Decorative or closed volumes with no walkable interior.
	pub closed: Vec<Envelope>,
	/// Water surface from inlet to outlet. Never rises downstream.
	pub water: Vec<Vec3>,
	pub routes: Vec<GarthRoute>,
	/// Height of the tallest finial above the local datum.
	pub crown: f32,
}

impl GarthContract {
	fn gate(&mut self, role: GateRole, at: Vec3, out: Vec2, width: f32) {
		self.gates.push(Gate { role, at, out, width });
	}
	fn route(&mut self, name: &'static str, role: GateRole, points: Vec<Vec3>) {
		self.routes.push(GarthRoute { name, role, points });
	}
	pub fn find(&self, role: GateRole) -> Option<Gate> {
		self.gates.iter().copied().find(|g| g.role == role)
	}
	pub fn path(&self, name: &str) -> Option<&[Vec3]> {
		self.routes.iter().find(|r| r.name == name).map(|r| r.points.as_slice())
	}
	pub fn inlet(&self) -> Option<Vec3> {
		self.water.first().copied()
	}
	pub fn outlet(&self) -> Option<Vec3> {
		self.water.last().copied()
	}
}

impl QuarterKind {
	/// Developments of the temple-garden family. They stay out of
	/// [`QuarterKind::ALL`] because only a settlement plan selects them.
	pub fn garth(self) -> bool {
		matches!(self, Self::SpireCourt(_) | Self::HangingCloisters(_) | Self::Garth(_))
	}

	pub fn garth_contract(self, seed: u32) -> Option<GarthContract> {
		match self {
			Self::SpireCourt(site) => Some(site.plan(seed).contract()),
			Self::HangingCloisters(site) => Some(site.plan(seed).contract()),
			Self::Garth(site) => Some(site.plan(seed).contract()),
			_ => None,
		}
	}

	/// Distance at which a distant silhouette gives way to the full
	/// structure. `None` keeps the full structure at every distance.
	pub fn skyline_reach(self) -> Option<f32> {
		match self {
			Self::Housing(_) => Some(79.),
			Self::Garth(_) => Some(84.),
			Self::HangingCloisters(_) => Some(120.),
			Self::SpireCourt(_) => Some(150.),
			_ => None,
		}
	}

	/// How far the distant silhouette is drawn.
	pub fn skyline_horizon(self) -> f32 {
		match self {
			Self::SpireCourt(_) => 2200.,
			Self::HangingCloisters(_) | Self::Garth(_) => 1300.,
			_ => 700.,
		}
	}

	pub fn skyline(self, seed: u32) -> Option<Quarter> {
		match self {
			Self::Housing(block) => Some(block.skyline(seed)),
			Self::SpireCourt(site) => Some(site.plan(seed).build(true)),
			Self::HangingCloisters(site) => Some(site.plan(seed).build(true)),
			Self::Garth(site) => Some(site.plan(seed).build(true)),
			_ => None,
		}
	}
}

pub(super) fn build(kind: QuarterKind, seed: u32) -> Quarter {
	match kind {
		QuarterKind::SpireCourt(site) => site.plan(seed).build(false),
		QuarterKind::HangingCloisters(site) => site.plan(seed).build(false),
		QuarterKind::Garth(site) => site.plan(seed).build(false),
		_ => Quarter::default(),
	}
}

pub(super) fn reservation(kind: QuarterKind) -> Vec2 {
	match kind {
		QuarterKind::SpireCourt(_) => SpireSite::HALF,
		QuarterKind::HangingCloisters(_) => CloisterSite::HALF,
		QuarterKind::Garth(site) => site.half(),
		_ => Vec2::ZERO,
	}
}

pub(super) fn entrance(kind: QuarterKind, seed: u32) -> Option<Vec2> {
	kind.garth_contract(seed)?.find(GateRole::Public).map(|g| g.at.xz())
}

/// Collects geometry, homes and furnished rooms for one development.
struct Mason {
	q: Quarter,
	far: bool,
	seed: u32,
	hash: SeededHash,
	homes: Vec<hollow::garth::Lot>,
	rooms: Vec<rooms::Chamber>,
}

impl Mason {
	fn new(seed: u32, far: bool) -> Self {
		Self {
			q: Quarter::default(),
			far,
			seed,
			hash: SeededHash::new(seed),
			homes: Vec::new(),
			rooms: Vec::new(),
		}
	}

	fn finish(mut self) -> Quarter {
		if !self.far {
			if !self.homes.is_empty() {
				hollow::garth::raise(&mut self.q, self.seed, &self.homes, false);
			}
			if !self.rooms.is_empty() {
				self.q.garth = Some(Box::new(GarthRooms::new(self.seed, self.rooms)));
			}
		} else if !self.homes.is_empty() {
			hollow::garth::raise(&mut self.q, self.seed, &self.homes, true);
		}
		self.q
	}
}
