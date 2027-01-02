//! Seeded architectural studies. Local coordinates in metres, with the
//! finished street at y=0. A section can be repeated, turned and nested
//! without changing its own geometry, lights or camera positions.
use bevy_math::{vec3, Quat, Vec3};
use procedural_common::SeededHash;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

mod bazaar;
mod bell_gate;
mod bourse;
mod choir;
mod cistern;
mod courts;
pub use courts::{
	Commons, Frontage, MarketCourt, MarketPlot, MarketSquare, Outbuilding, Outlying, Promenade,
	Verge,
};
mod eclipse;
mod fold;
mod furniture;
mod garth;
pub use garth::{
	CloisterForm, CloisterSite, Envelope, GarthContract, GarthPlot, GarthPlotKind, GarthRoom,
	GarthRooms, GarthRoute, GarthWorks, Gate, GateRole, Precinct, PrecinctUse, SpireForm,
	SpirePlot, SpireRank, SpireSite, StreetStyle, WorksEnd,
};
mod hall;
mod hollow;
mod housing;
pub use housing::Housing;
mod houses;
mod iron_hall;
mod meridian;
mod modern;
mod old_city;
mod rain;
mod ring;
mod sanctuary;
pub use sanctuary::{SunCrown, VaneSkin};
mod shop;
mod strip;
pub use strip::Strip;
mod site;
mod souk;
pub mod survey;
mod textiles;
#[cfg(test)]
mod walk;
mod weir;
pub use bazaar::{ExchangeGate, ExchangePaving, ExchangePlan, ShopFloor};
pub use bourse::{OverhangPlan, Wing};
pub use choir::{HornSkin, PodSkin, VesperPlan, VesperRoom};
pub use eclipse::{sky_profile, EclipseHall, EclipsePlan, EclipseRoom};
pub use fold::{FoldPlan, FoldRoom, FoldSkin};
pub use hollow::{HollowPlan, HollowRoom, RiverHouse, Waterfront};
pub use meridian::{port_veil, Hull, MeridianPlan, MeridianVault, PortRoom, PORT_EAVE};
pub use modern::loom::{CourtDeck, CourtPlan, CourtRoom};
pub use modern::profile::{collector, terrace, Drape, PalmSkin};
pub use rain::{OrraPlan, OrraRoom, RainSkin};
pub use ring::{RingPlan, RingRoom, RingStyle};
pub use site::QuarterSite;
pub use souk::MarketTradition;
pub use weir::{WeirFloor, WeirPlan};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuarterKind {
	/// Overhang, the multilevel freight district.
	Bourse,
	Halles,
	Fold,
	Choir,
	Raincourt,
	OldCity,
	Exchange,
	Sanctuary,
	PalmCourt,
	LoomGate,
	BlackWeir,
	Meridian,
	Eclipse,
	/// The low market beneath a lantern roof.
	IronHall,
	/// Infill developments selected by the containing settlement.
	Housing(Housing),
	/// Inhabited temple landmark with a climbable crown gallery.
	SpireCourt(SpireSite),
	/// Terraced gardens and galleries over a lower street.
	HangingCloisters(CloisterSite),
	/// Ordinary precincts of a temple city.
	Garth(Precinct),
}

impl QuarterKind {
	/// Independently selectable developments in preview order.
	pub const ALL: [Self; 14] = [
		Self::Bourse,
		Self::IronHall,
		Self::Halles,
		Self::Fold,
		Self::Choir,
		Self::Raincourt,
		Self::OldCity,
		Self::Meridian,
		Self::Eclipse,
		Self::Exchange,
		Self::Sanctuary,
		Self::PalmCourt,
		Self::LoomGate,
		Self::BlackWeir,
	];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Form {
	/// Arc in XY, centred on +Y. Inner radius is a percentage of the outer.
	Arc {
		degrees: u16,
		inner: u8,
	},
	Horn(HornSkin),
	Pod(PodSkin),
	Hull(Hull),
	/// Hollow spherical lining between the drum and the open crown.
	Firmament,
	Fold(FoldSkin),
	Rain(RainSkin),
	Palm(PalmSkin),
	/// Cut stone with an oblique crown, centred in a unit box.
	Shard,
	/// Rounded rammed-earth profile with top width in percent of the base.
	Batter(u8),
	/// Half-ellipse, with its spring line at local Y = 0 and crest at Y = 1.
	Vault,
	/// Shared ceramic slopes, raised seams and rafter assembly.
	Giwa(u8),
	Block,
	Ellipsoid,
	Boulder,
	/// Fractured bed of rock inside a unit half-extent box.
	Ledge,
	RiverHouse,
	SunVane(VaneSkin),
	Crown,
	Blade,
	/// Relative minor radius, thousandths of the major radius.
	Ring(u16),
	/// End-to-end rise in hundredths of a sag depth.
	Sail(i16),
	Awning,
	/// A woven length with embroidery on both selvedges.
	Runner,
	Ware(Ware),
	Arcade(Arcade),
	/// Top radius relative to the bottom radius, in thousandths.
	Frustum(u16),
}

/// Unit-width assemblies spanning a row of three windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Arcade {
	Wall,
	Shutters,
	Frame,
	Rail,
	Rear,
	Mark,
	Ribs,
	Merlons(u8),
	Cage,
}

/// Wheel-thrown profiles. XZ scale is radius, Y is height above the foot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ware {
	Flask,
	Storage,
	Dish,
	Spice,
	Lamp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instance {
	pub form: Form,
	pub center: Vec3,
	pub scale: Vec3,
	pub rotation: Quat,
	pub finish: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamp {
	pub at: Vec3,
	pub color: u32,
	pub intensity: f32,
	pub range: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
	pub name: &'static str,
	pub eye: Vec3,
	pub target: Vec3,
	pub fov: f32,
}

/// Nested visual ranges. A narrower range overrides the surrounding one.
/// They never remove geometry from the source used for walkability tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
	Structure,
	/// Keep fine components of a silhouette or ornament together across the street.
	Facade,
	Circulation,
	Hall,
	Workroom,
	Fittings,
	Tools,
}
#[derive(Debug, PartialEq)]
pub struct DetailRange {
	pub parts: std::ops::Range<usize>,
	pub layer: Detail,
}
/// Circulation metadata in the same district-local frame as the finished mesh.
/// A streamed storey owns the flight above it and its own landing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Landing {
	pub at: Vec3,
	pub rotation: Quat,
	pub level: u8,
	pub levels: u8,
	pub rise: f32,
	pub stairs: Stairs,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stairs {
	Court { deck: CourtDeck, x: f32 },
	Shop { width: f32 },
	Crossing,
	Drum,
	Flight(f32, f32, bool),
}

impl Stairs {
	// `Flight(run, width, patrol)` climbs from the landing toward local +Z.
	/// Thickness marking the visual treads of a [`Stairs::Flight`].
	pub const FLIGHT_TREAD: f32 = 0.2371;
}

#[derive(Debug, Default, PartialEq)]
pub struct Quarter {
	pub landings: Vec<Landing>,
	/// One unobstructed public route in local metres, from entrance to interior.
	/// Consumers still check each stop against this seed's finished geometry.
	pub public_walk: Option<[Vec3; 2]>,
	/// Household circuits on the cross streets between shops and housing.
	pub court_walks: Vec<[Vec3; 10]>,
	/// Lowest occupied floor relative to the local market datum.
	pub lowest_floor: f32,
	pub trees: Vec<Vec3>,
	pub saplings: Vec<Vec3>,
	pub parts: Vec<Instance>,
	pub details: Vec<DetailRange>,
	pub lamps: Vec<Lamp>,
	pub views: Vec<View>,
	/// The base district owns the catalog. Floor addresses are local to this plan.
	pub weir: Option<Box<WeirPlan>>,
	pub court: Option<Box<CourtPlan>>,
	pub exchange: Option<Box<ExchangePlan>>,
	pub fold: Option<Box<FoldPlan>>,
	pub orra: Option<Box<OrraPlan>>,
	pub vesper: Option<Box<VesperPlan>>,
	pub ports: Option<Box<MeridianPlan>>,
	pub eclipse: Option<EclipsePlan>,
	pub ring: Option<RingPlan>,
	pub overhang: Option<OverhangPlan>,
	pub hollow: Option<HollowPlan>,
	pub garth: Option<Box<GarthRooms>>,
	pub waterfront: Option<Waterfront>,
	pub river_house: Option<RiverHouse>,
	origin: Vec3,
	rotation: Quat,
}

/// Packed in the high byte of an instance finish. The low three bytes
/// carry sRGB colour. Bare colours are lime plaster.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finish {
	Stucco,
	Stone,
	Wood,
	Tile,
	Cloth,
	Glow,
	Brass,
	Glaze,
	Lacquer,
	Alloy,
	Matte,
	Marble,
	Ashlar,
	Basalt,
	Tessera,
	Flagstone,
	Cast,
	Frit,
	Linen,
	Window,
	CollectorPane,
	Pool,
	Sailcloth,
	Slate,
	Spill,
	Brocade,
	Pavers,
	Enamel,
	MarketFlags,
	Nacre,
	HullPaint,
	/// Rolled metal with recessed joints in the near-field height map.
	BandedAlloy,
	/// Limewash weathered through to its warm scratch coat.
	WornLime,
	/// Worn street flags, including below the local ground datum.
	StreetFlags,
	/// Thin kiln-fired inserts under roof lips and above screens.
	Porcelain,
	/// Rounded fieldstone in lime mortar, at two physical pitches.
	RiverRock,
	RiverGravel,
	/// Uncut rock faces have continuous bedding, without masonry joints.
	Outcrop,
	RiverBoulder,
}
impl Finish {
	const fn tint(self, rgb: u32) -> u32 {
		((self as u32) << 24) | (rgb & 0x00ff_ffff)
	}
}

impl Instance {
	pub fn finish_kind(&self) -> Finish {
		match self.finish >> 24 {
			value if value == Finish::Stone as u32 => Finish::Stone,
			value if value == Finish::Wood as u32 => Finish::Wood,
			value if value == Finish::Tile as u32 => Finish::Tile,
			value if value == Finish::Cloth as u32 => Finish::Cloth,
			value if value == Finish::Glow as u32 => Finish::Glow,
			value if value == Finish::Brass as u32 => Finish::Brass,
			value if value == Finish::Glaze as u32 => Finish::Glaze,
			value if value == Finish::Lacquer as u32 => Finish::Lacquer,
			value if value == Finish::Alloy as u32 => Finish::Alloy,
			value if value == Finish::Matte as u32 => Finish::Matte,
			value if value == Finish::Marble as u32 => Finish::Marble,
			value if value == Finish::Ashlar as u32 => Finish::Ashlar,
			value if value == Finish::Basalt as u32 => Finish::Basalt,
			value if value == Finish::Tessera as u32 => Finish::Tessera,
			value if value == Finish::Flagstone as u32 => Finish::Flagstone,
			value if value == Finish::Cast as u32 => Finish::Cast,
			value if value == Finish::Frit as u32 => Finish::Frit,
			value if value == Finish::Linen as u32 => Finish::Linen,
			value if value == Finish::Window as u32 => Finish::Window,
			value if value == Finish::CollectorPane as u32 => Finish::CollectorPane,
			value if value == Finish::Pool as u32 => Finish::Pool,
			value if value == Finish::Sailcloth as u32 => Finish::Sailcloth,
			value if value == Finish::Slate as u32 => Finish::Slate,
			value if value == Finish::Brocade as u32 => Finish::Brocade,
			value if value == Finish::Enamel as u32 => Finish::Enamel,
			value if value == Finish::MarketFlags as u32 => Finish::MarketFlags,
			value if value == Finish::HullPaint as u32 => Finish::HullPaint,
			value if value == Finish::Nacre as u32 => Finish::Nacre,
			value if value == Finish::Pavers as u32 => Finish::Pavers,
			value if value == Finish::Spill as u32 => Finish::Spill,
			value if value == Finish::BandedAlloy as u32 => Finish::BandedAlloy,
			value if value == Finish::WornLime as u32 => Finish::WornLime,
			value if value == Finish::StreetFlags as u32 => Finish::StreetFlags,
			value if value == Finish::RiverRock as u32 => Finish::RiverRock,
			value if value == Finish::RiverGravel as u32 => Finish::RiverGravel,
			value if value == Finish::RiverBoulder as u32 => Finish::RiverBoulder,
			value if value == Finish::Outcrop as u32 => Finish::Outcrop,
			value if value == Finish::Porcelain as u32 => Finish::Porcelain,
			_ => Finish::Stucco,
		}
	}
}
const fn marble(rgb: u32) -> u32 {
	Finish::Marble.tint(rgb)
}
const fn ashlar(rgb: u32) -> u32 {
	Finish::Ashlar.tint(rgb)
}
const fn basalt(rgb: u32) -> u32 {
	Finish::Basalt.tint(rgb)
}
const fn tessera(rgb: u32) -> u32 {
	Finish::Tessera.tint(rgb)
}
const fn flagstone(rgb: u32) -> u32 {
	Finish::Flagstone.tint(rgb)
}
const fn stone(rgb: u32) -> u32 {
	Finish::Stone.tint(rgb)
}
const fn wood(rgb: u32) -> u32 {
	Finish::Wood.tint(rgb)
}
const fn tile(rgb: u32) -> u32 {
	Finish::Tile.tint(rgb)
}
const fn cloth(rgb: u32) -> u32 {
	Finish::Cloth.tint(rgb)
}
const fn glow(rgb: u32) -> u32 {
	Finish::Glow.tint(rgb)
}
const fn brass(rgb: u32) -> u32 {
	Finish::Brass.tint(rgb)
}
const fn glaze(rgb: u32) -> u32 {
	Finish::Glaze.tint(rgb)
}
const fn lacquer(rgb: u32) -> u32 {
	Finish::Lacquer.tint(rgb)
}
const fn alloy(rgb: u32) -> u32 {
	Finish::Alloy.tint(rgb)
}

const fn matte(rgb: u32) -> u32 {
	Finish::Matte.tint(rgb)
}
impl Quarter {
	fn arc(&mut self, p: Vec3, radii_depth: Vec3, turn: Quat, degrees: u16, inner: u8, c: u32) {
		self.instance(Form::Arc { degrees, inner }, p, radii_depth, turn, c);
	}
	fn batter(&mut self, p: Vec3, size: Vec3, ratio: f32, finish: u32) {
		let top = (ratio.clamp(0.4, 1.) * 100.).round() as u8;
		self.instance(Form::Batter(top), p, size, Quat::IDENTITY, finish);
	}
	fn vault(&mut self, p: Vec3, size: Vec3, finish: u32) {
		self.instance(Form::Vault, p, size, Quat::IDENTITY, finish);
	}
	fn giwa(&mut self, center: Vec3, width: f32, depth: f32, height: f32, tint: u32) {
		for (part, finish) in [glaze(tint), glaze(0x637377), wood(0x633b2c)].into_iter().enumerate()
		{
			self.instance(
				Form::Giwa(part as u8),
				center,
				vec3(width, height, depth),
				Quat::IDENTITY,
				finish,
			);
		}
	}
	pub fn generate(kind: QuarterKind, seed: u32) -> Self {
		let mut q = Self::default();
		match kind {
			QuarterKind::Housing(block) => return block.build(seed, false),
			QuarterKind::SpireCourt(_)
			| QuarterKind::HangingCloisters(_)
			| QuarterKind::Garth(_) => return garth::build(kind, seed),
			QuarterKind::Fold => fold::build(&mut q, seed),
			QuarterKind::Halles => return Self::ring(RingPlan::new(seed)),
			QuarterKind::Bourse => bourse::build(&mut q, seed),
			QuarterKind::IronHall => iron_hall::build(&mut q, seed),
			QuarterKind::Choir => choir::build(&mut q, seed),
			QuarterKind::Raincourt => rain::build(&mut q, seed),
			QuarterKind::OldCity => old_city::build(&mut q, seed),
			QuarterKind::Exchange => return Self::exchange(seed, ExchangePaving::Flagstone),
			QuarterKind::Sanctuary => sanctuary::build(&mut q, seed),
			QuarterKind::PalmCourt => modern::build(&mut q, seed),
			QuarterKind::LoomGate => modern::loom::build(&mut q, seed),
			QuarterKind::BlackWeir => weir::build(&mut q, seed),
			QuarterKind::Meridian => return Self::meridian(seed, MeridianVault::Long),
			QuarterKind::Eclipse => eclipse::build(&mut q, seed),
		}
		q
	}

	fn point(&self, local: Vec3) -> Vec3 {
		self.origin + self.rotation * local
	}
	fn group(&mut self, layer: Detail, build: impl FnOnce(&mut Self)) {
		let start = self.parts.len();
		let index = self.details.len();
		self.details.push(DetailRange { parts: start..start, layer });
		build(self);
		self.details[index].parts.end = self.parts.len();
	}
	fn section(&mut self, origin: Vec3, yaw: f32, build: impl FnOnce(&mut Self)) {
		let parent = (self.origin, self.rotation);
		self.origin = self.point(origin);
		self.rotation *= Quat::from_rotation_y(yaw);
		build(self);
		(self.origin, self.rotation) = parent;
	}
	fn instance(&mut self, form: Form, center: Vec3, scale: Vec3, rotation: Quat, finish: u32) {
		self.parts.push(Instance {
			form,
			center: self.point(center),
			scale,
			rotation: self.rotation * rotation,
			finish,
		});
	}
	fn block(&mut self, p: Vec3, size: Vec3, c: u32) {
		self.rot(p, size, Quat::IDENTITY, c);
	}
	fn rot(&mut self, p: Vec3, size: Vec3, r: Quat, c: u32) {
		self.instance(Form::Block, p, size, r, c);
	}
	fn beam(&mut self, a: Vec3, b: Vec3, width: f32, c: u32) {
		let d = b - a;
		self.rot(
			(a + b) * 0.5,
			vec3(width, d.length(), width),
			Quat::from_rotation_arc(Vec3::Y, d.normalize()),
			c,
		);
	}
	fn cylinder(&mut self, p: Vec3, r: f32, h: f32, c: u32) {
		self.cone(p, r, r, h, c);
	}
	fn cone(&mut self, p: Vec3, r: f32, top: f32, h: f32, c: u32) {
		let ratio = (1000. * top / r).round() as u16;
		self.instance(Form::Frustum(ratio), p, vec3(r, h, r), Quat::IDENTITY, c);
	}
	fn ball(&mut self, p: Vec3, r: Vec3, c: u32) {
		self.instance(Form::Ellipsoid, p, r, Quat::IDENTITY, c);
	}
	fn foliage(&mut self, at: Vec3, radii: Vec3, rotation: Quat, c: u32) {
		self.instance(Form::Crown, at, radii, rotation, matte(c));
	}
	fn rock(&mut self, at: Vec3, radii: Vec3, rotation: Quat, c: u32) {
		self.instance(Form::Boulder, at, radii, rotation, c);
	}
	fn blade(&mut self, at: Vec3, radii: Vec3, rotation: Quat, c: u32) {
		self.instance(Form::Blade, at, radii, rotation, c);
	}
	fn torus(&mut self, at: Vec3, r: f32, tube: f32, rotation: Quat, c: u32) {
		let ratio = (tube * 1000. / r).round().clamp(1., 999.) as u16;
		self.instance(Form::Ring(ratio), at, Vec3::splat(r), rotation, c);
	}
	fn arc_sail(&mut self, a: Vec3, b: Vec3, width: f32, sag: f32, c: u32) {
		let d = b - a;
		let reach = d.x.hypot(d.z);
		let sag = sag.max(0.01);
		let rise = (d.y * 100. / sag).round() as i16;
		self.instance(
			Form::Sail(rise),
			a.midpoint(b),
			vec3(width, sag, reach),
			Quat::from_rotation_y(d.x.atan2(d.z)),
			c,
		);
	}
	fn light(&mut self, p: Vec3, color: u32, intensity: f32, range: f32) {
		self.lamps.push(Lamp { at: self.point(p), color, intensity, range });
	}
	fn view(&mut self, name: &'static str, eye: Vec3, target: Vec3, fov: f32) {
		self.views
			.push(View { name, eye: self.point(eye), target: self.point(target), fov });
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn section_poses_geometry_lights_and_cameras_together() {
		let mut q = Quarter::default();
		q.section(Vec3::X * 10., FRAC_PI_2, |q| {
			q.section(Vec3::Z * 3., 0., |q| {
				q.ball(Vec3::ZERO, Vec3::ONE, glow(0xff8833));
				q.light(Vec3::ZERO, 0xff8833, 100., 3.);
				q.view("lantern", Vec3::Z, Vec3::ZERO, 0.78);
			});
		});
		assert!(q.parts[0].center.distance(Vec3::X * 13.) < 1e-4);
		assert_eq!(q.parts[0].center, q.lamps[0].at);
		assert_eq!(q.views[0].target, q.lamps[0].at);
		assert!(q.views[0].eye.distance(Vec3::X * 14.) < 1e-4);
		assert_eq!(q.point(Vec3::ONE), Vec3::ONE);
	}
	#[test]
	fn market_roofs_and_foliage_keep_their_finishes() {
		let q = Quarter::generate(QuarterKind::OldCity, 73);
		for (form, expected) in [
			(Form::Giwa(0), Finish::Glaze),
			(Form::Giwa(1), Finish::Glaze),
			(Form::Giwa(2), Finish::Wood),
			(Form::Crown, Finish::Matte),
		] {
			let mut parts = q.parts.iter().filter(|p| p.form == form).peekable();
			assert!(parts.peek().is_some(), "missing {form:?}");
			assert!(parts.all(|p| p.finish_kind() == expected), "{form:?}");
		}
	}

	#[test]
	fn iron_hall_and_overhang_have_independent_views() {
		for kind in [QuarterKind::IronHall, QuarterKind::Bourse] {
			assert_eq!(QuarterKind::ALL.iter().filter(|&&k| k == kind).count(), 1);
		}
		let market = Quarter::generate(QuarterKind::IronHall, 73);
		let district = Quarter::generate(QuarterKind::Bourse, 73);
		assert!(market.overhang.is_none() && district.overhang.is_some());
		assert!(market.views.iter().any(|v| v.name == "iron-hall"));
		assert!(district.views.iter().any(|v| v.name == "hall"));
		let legacy = Quarter::iron_hall(73);
		assert_eq!(market.parts, legacy.parts);
		assert_eq!(market.views.len(), legacy.views.len());
		for (view, old) in market.views.iter().zip(&legacy.views) {
			assert_eq!(view.name.strip_prefix("iron-"), Some(old.name));
			assert!(!district.views.iter().any(|v| v.name == view.name));
		}
	}

	#[test]
	fn repeatable_assemblies() {
		for kind in QuarterKind::ALL {
			let baseline = Quarter::generate(kind, 73);
			assert_eq!(baseline, Quarter::generate(kind, 73));
			assert_ne!(baseline.parts, Quarter::generate(kind, 74).parts);
			for seed in [0, 1, 17, 73, 127, u32::MAX] {
				let q = Quarter::generate(kind, seed);
				assert!(q.views.len() >= 2);
				let names: std::collections::HashSet<_> = q.views.iter().map(|v| v.name).collect();
				assert_eq!(names.len(), q.views.len());
				for light in &q.lamps {
					assert!(light.intensity > 0. && light.range > 0. && light.at.is_finite());
				}
				assert!(q.parts.len() < 20000);
				for p in q.parts {
					if let Form::Arc { degrees, inner } = p.form {
						assert!((1..360).contains(&degrees) && (1..100).contains(&inner));
					}
					assert!(
						p.center.is_finite()
							&& p.rotation.is_normalized()
							&& p.scale.is_finite()
							&& p.scale.min_element() > 0.,
						"{kind:?} {p:?}"
					);
				}
				for v in q.views {
					assert!(v.eye.distance(v.target) > 0.1 && (0.1..PI).contains(&v.fov));
				}
			}
		}
	}
}
