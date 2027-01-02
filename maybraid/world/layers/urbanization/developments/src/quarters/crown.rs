//! Crown of the Ridge. Reusable hillside developments and the public works
//! that join them. Each block meets its low street at local -Z and y = 0
//! and its high street at local +Z and `rise()`. One layout drives the
//! terraces, the walkable routes, the earthworks and the distant silhouette.
use super::*;
use bevy_math::{vec2, vec3 as v, Vec2, Vec3Swizzles};

mod baths;
#[cfg(test)]
mod checks;
mod civic;
mod frontage;
mod infill;
mod kit;
mod market;
mod saffron;
mod through;
mod towers;
mod works;

pub use infill::{CrownInfill, InfillKind};
use kit::*;
pub use works::{segment_distance, CrownSpan, CrownWay, CrownWorks, WayKind};

/// Storey shared by the through halls and the tower lobbies.
pub const CROWN_STOREY: f32 = 3.8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CrownForm {
	/// Civic court on the summit.
	Summit,
	/// Towers on separate plinths with lobbies joined by stairs and galleries.
	TowerHill,
	/// Hall whose doors open onto two public grades.
	Through,
	/// Folding stair lane with a bridge, an acute fork and a covered joint.
	StairMarket,
	/// Stepped Saffron trading quarter.
	Saffron,
	/// Cistern and baths fed by the contour aqueduct.
	Baths,
	Tenements,
	Townhouses,
	EastRidge,
	Orchard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CrownStyle {
	/// Stone drums, spires and shaded terraces.
	Ceremonial,
	/// Palm Court galleries and fan towers.
	Palm,
	/// Loom Gate screens and pylons.
	Loom,
}

/// Everything needed to rebuild one hillside development.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CrownBlock {
	pub form: CrownForm,
	pub style: CrownStyle,
	/// Rise from the low street to the high street in quarter storeys.
	pub climb: u8,
	/// Skyline weight from 0 at the fringe to 3 in the core.
	pub rank: u8,
	/// Mirror the layout across local X.
	pub flip: bool,
}

impl CrownForm {
	pub const ALL: [Self; 10] = [
		Self::Summit,
		Self::TowerHill,
		Self::Through,
		Self::StairMarket,
		Self::Saffron,
		Self::Baths,
		Self::Tenements,
		Self::Townhouses,
		Self::EastRidge,
		Self::Orchard,
	];

	pub fn name(self) -> &'static str {
		match self {
			Self::Summit => "Civic summit",
			Self::TowerHill => "Tower hill",
			Self::Through => "Through hall",
			Self::StairMarket => "Stair market",
			Self::Saffron => "Saffron steps",
			Self::Baths => "Cistern baths",
			Self::Tenements => "Tenements",
			Self::Townhouses => "Townhouses",
			Self::EastRidge => "East Ridge",
			Self::Orchard => "Orchard homes",
		}
	}

	pub fn half(self) -> Vec2 {
		match self {
			Self::Summit => vec2(38., 38.),
			Self::TowerHill => vec2(30., 22.),
			Self::Through => vec2(22., 22.),
			Self::StairMarket => vec2(26., 22.),
			Self::Saffron => vec2(26., 22.),
			Self::Baths => vec2(20., 22.),
			Self::Tenements => vec2(22., 16.),
			Self::Townhouses => vec2(22., 14.),
			Self::EastRidge => vec2(20., 13.),
			Self::Orchard => vec2(20., 14.),
		}
	}

	/// Allowed climb in quarter storeys, and its increment.
	pub fn climbs(self) -> (u8, u8, u8) {
		match self {
			Self::Summit | Self::EastRidge => (0, 0, 1),
			Self::Through | Self::StairMarket => (8, 12, 4),
			Self::TowerHill => (4, 8, 4),
			Self::Saffron | Self::Baths => (4, 8, 4),
			Self::Tenements => (2, 7, 1),
			Self::Townhouses => (1, 6, 1),
			Self::Orchard => (0, 4, 1),
		}
	}
}

/// Collision ramp under a flight of steps, from `a` up to `b`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrownRamp {
	pub a: Vec3,
	pub b: Vec3,
	pub width: f32,
}

impl CrownRamp {
	/// Distinctive depth of every visual tread that rides on a ramp.
	pub const TREAD: f32 = 0.731;

	/// Whether `part` is a tread whose collision comes from a ramp.
	pub fn carries(q: &Quarter, part: &Instance) -> bool {
		!q.ramps.is_empty() && part.form == Form::Block && part.scale.y == Self::TREAD
	}
}

/// A public way through a block, in block coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct CrownRoute {
	pub name: &'static str,
	pub points: Vec<Vec3>,
	/// Whether the route passes indoors.
	pub indoor: bool,
}

/// One level terrace of the block, for earthworks and maps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrownTerrace {
	pub min: Vec2,
	pub max: Vec2,
	pub y: f32,
}

/// Coarse description shared with the settlement planner.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CrownPlan {
	pub routes: Vec<CrownRoute>,
	pub terraces: Vec<CrownTerrace>,
	/// Doors of individual homes and lobbies: outside point, then inside point.
	pub doors: Vec<[Vec3; 2]>,
	pub views: Vec<View>,
	/// Tallest roof above the low street.
	pub top: f32,
}

impl CrownBlock {
	pub fn new(form: CrownForm, style: CrownStyle, rise: f32, rank: u8, flip: bool) -> Self {
		let (lo, hi, step) = form.climbs();
		let quarters = (rise / (CROWN_STOREY * 0.25) / f32::from(step)).round() * f32::from(step);
		let climb = quarters.clamp(f32::from(lo), f32::from(hi)) as u8;
		Self { form, style, climb, rank: rank.min(3), flip }
	}

	pub fn half(self) -> Vec2 {
		self.form.half()
	}

	pub fn rise(self) -> f32 {
		if self.form == CrownForm::EastRidge {
			return hollow::crown::Lot::GARDEN;
		}
		f32::from(self.climb) * CROWN_STOREY * 0.25
	}

	fn storeys(self) -> u8 {
		self.climb / 4
	}

	fn hand(self) -> f32 {
		if self.flip {
			-1.
		} else {
			1.
		}
	}

	/// Low entrance on the front edge.
	pub fn front(self, seed: u32) -> Vec3 {
		let x = match self.form {
			CrownForm::Through => through::FRONT,
			CrownForm::StairMarket => market::front(seed) * self.hand(),
			CrownForm::Tenements | CrownForm::Townhouses | CrownForm::EastRidge => {
				frontage::gate(self, seed)
			}
			_ => 0.,
		};
		v(x, 0., -self.half().y)
	}

	/// High entrance on the rear edge.
	pub fn rear(self, seed: u32) -> Vec3 {
		let x = match self.form {
			CrownForm::Through => through::REAR,
			CrownForm::StairMarket => market::rear(seed) * self.hand(),
			CrownForm::Tenements | CrownForm::Townhouses | CrownForm::EastRidge => {
				frontage::gate(self, seed)
			}
			_ => 0.,
		};
		v(x, self.rise(), self.half().y)
	}

	/// Height of the aqueduct channel above the upper terrace of the baths.
	pub const CHANNEL: f32 = baths::CHANNEL;

	/// Where the aqueduct channel enters the cistern.
	pub fn intake(self) -> Vec3 {
		v(baths::INTAKE * self.hand(), self.rise() + baths::CHANNEL, self.half().y)
	}

	pub fn plan(self, seed: u32) -> CrownPlan {
		let mut q = Quarter::default();
		self.expand(&mut q, seed, Mode::Plan)
	}

	pub(super) fn build(self, seed: u32, distant: bool) -> Quarter {
		let mut q = Quarter::default();
		let plan = self.expand(&mut q, seed, if distant { Mode::Far } else { Mode::Near });
		if !distant {
			q.views.extend(plan.views);
		}
		q
	}

	fn expand(self, q: &mut Quarter, seed: u32, mode: Mode) -> CrownPlan {
		let mut kit = Kit::new(q, self, seed, mode);
		match self.form {
			CrownForm::Summit => civic::build(&mut kit),
			CrownForm::TowerHill => towers::build(&mut kit),
			CrownForm::Through => through::build(&mut kit),
			CrownForm::StairMarket => market::build(&mut kit),
			CrownForm::Saffron => saffron::build(&mut kit),
			CrownForm::Baths => baths::build(&mut kit),
			_ => frontage::build(&mut kit),
		}
		kit.finish()
	}
}
