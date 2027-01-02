//! A settlement composes developments on one selected parcel. It owns the
//! connections and exposes one set of pads to terrain, vegetation and rocks.
//! Buildings, rooms and residents are expanded only by the presentation layer.
use bevy::math::{vec3, Rect, Vec2, Vec3, Vec3Swizzles};
use bevy::shape::Aabb3d;
use lod::gen::{Id, OriginalId};
use lod::hcsg::{self, GenerationContext};
use procedural_common::Bounds2;
use std::cmp::Reverse;
use std::sync::Arc;
use urbanization_cells::UrbanizationKind;
use urbanization_developments::{quarters::QuarterKind, PadParams, PadPlan, SiteGround};

use crate::pad::cell_center_xz;
use crate::storage::overlaps_xz_strictly;
use crate::{
	DevelopmentConfig, DevelopmentKind, DevelopmentPad, DevelopmentSite, DevelopmentSites,
	GroundCells, PadComplex, RichmondDevelopment, RichmondGround,
};

/// The primary member retains the parcel's setting ID and arrival point.
/// A standalone development is a settlement with no links.
pub struct Settlement<G> {
	pub(crate) city: Option<Box<three_markets::City<G>>>,
	pub anchor: Arc<RichmondDevelopment<G>>,
	pub(crate) courts: Vec<courts::FittedCourt>,
	pub(crate) perimeter: Option<perimeter::Perimeter>,
	pub(crate) outskirts: Vec<outskirts::Site>,
	pub(crate) footpaths: Arc<[Vec<Vec3>]>,
	pub links: Arc<[SettlementLink<G>]>,
}

pub struct SettlementLink<G> {
	pub development: RichmondDevelopment<G>,
	pub path: [Vec3; 4],
	/// None when both terraces meet on the same datum.
	pub grade: Option<DevelopmentPad>,
}

/// Market blocks can be open or closed. The choice belongs to the whole
/// settlement, independent of the order in which its cells stream in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketEnclosure {
	Open,
	Closed,
}

impl MarketEnclosure {
	fn preferred(seed: u32) -> Self {
		if procedural_common::SeededHash::new(seed).unit(0x5741_4c4c) < 0.5 {
			Self::Open
		} else {
			Self::Closed
		}
	}
}

/// Choose the neighboring development before fitting each entrance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettlementRecipe {
	Single,
	MarketRow { neighbor: QuarterKind },
	MarketBlock { neighbor: QuarterKind },
}

impl SettlementRecipe {
	fn select(site: &DevelopmentSite, config: &DevelopmentConfig) -> Self {
		if site.authored.is_some() || config.sites != DevelopmentSites::Urbanization {
			return Self::Single;
		}
		use DevelopmentKind::Quarter;
		let neighbor = match site.kind {
			Quarter(QuarterKind::IronHall | QuarterKind::Halles) => QuarterKind::Bourse,
			Quarter(QuarterKind::Bourse | QuarterKind::Exchange) => QuarterKind::IronHall,
			_ => return Self::Single,
		};
		match site.neighborhood {
			Some(
				UrbanizationKind::MixedAgeCity
				| UrbanizationKind::ModernCity
				| UrbanizationKind::Townships
				| UrbanizationKind::Colony,
			) => Self::MarketBlock { neighbor },
			_ => Self::MarketRow { neighbor },
		}
	}
}

/// Cardinal orientation of an entire row, including its street mouths,
/// foundations, grading and vegetation clearances.
#[derive(Clone, Copy)]
pub(crate) enum StreetAxis {
	NorthSouth,
	EastWest,
}

impl StreetAxis {
	fn from_yaw(yaw: f32) -> Self {
		if yaw == 0. {
			Self::NorthSouth
		} else {
			Self::EastWest
		}
	}

	pub(crate) fn yaw(self) -> f32 {
		match self {
			Self::NorthSouth => 0.,
			Self::EastWest => std::f32::consts::FRAC_PI_2,
		}
	}

	fn turn(self, local: Vec2) -> Vec2 {
		match self {
			Self::NorthSouth => local,
			Self::EastWest => Vec2::new(local.y, -local.x),
		}
	}

	pub(crate) fn extent(self, half: Vec2) -> Vec2 {
		self.turn(half).abs()
	}
}

// Prefer a 36 m ramp. Try a compact street on small sites and a longer
// run where the terraces need more distance to meet the grade limit.
#[derive(Clone, Copy)]
enum Spacing {
	SharedTerrace,
	Graded(f32),
}
const SPACINGS: [Spacing; 3] = [Spacing::Graded(36.), Spacing::Graded(16.), Spacing::Graded(72.)];
pub(crate) const HALF_WIDTH: f32 = 2.4;
// Start the grade 7 m after the level berm. Its 7.5 m core reaches the berm.
const TRANSITION: f32 = 7.;

impl<G> Settlement<G> {
	fn single(anchor: RichmondDevelopment<G>) -> Self {
		Self {
			city: None,
			anchor: Arc::new(anchor),
			links: Arc::from([]),
			courts: Vec::new(),
			outskirts: Vec::new(),
			footpaths: Arc::default(),
			perimeter: None,
		}
	}

	/// Report the fitted enclosure. A rejected wall leaves an open market.
	pub fn market_enclosure(&self) -> Option<MarketEnclosure> {
		if self.links.is_empty() {
			None
		} else if self.perimeter.is_some() {
			Some(MarketEnclosure::Closed)
		} else {
			Some(MarketEnclosure::Open)
		}
	}

	/// Favor larger groups and, for equal membership, shorter walks.
	/// Round each street to meters so tiny world-space rounding differences
	/// do not decide which of two equivalent blocks survives.
	fn compactness(&self) -> (usize, Reverse<u32>) {
		let meters = self
			.links
			.iter()
			.map(|link| link.path[0].xz().distance(link.path[3].xz()).round() as u32)
			.sum();
		(self.links.len(), Reverse(meters))
	}

	pub fn members(&self) -> impl Iterator<Item = &RichmondDevelopment<G>> {
		std::iter::once(self.anchor.as_ref())
			.chain(self.links.iter().map(|link| &link.development))
			.chain(self.city.iter().flat_map(|city| city.markets.iter()))
	}

	pub fn pad_complexes(&self) -> impl Iterator<Item = &PadComplex> {
		self.members()
			.flat_map(RichmondDevelopment::pad_complexes)
			.chain(self.city.iter().map(|city| &city.support))
			.chain(self.courts.iter().map(|c| &c.pad.complex))
			.chain(self.perimeter.iter().map(|p| &p.pad.complex))
			.chain(self.links.iter().filter_map(|link| link.grade.as_ref().map(|pad| &pad.complex)))
	}

	/// Enclose oblique foundations while leaving the ease open to planting.
	pub fn clearings(&self) -> impl Iterator<Item = Rect> + '_ {
		let sites = self.members().filter_map(|member| {
			let RichmondDevelopment::Quarter { plan, .. } = member else { return None };
			let half = PadParams::market().flatten_half(plan.kind.reservation());
			let (sin, cos) = plan.yaw.sin_cos();
			let half = half * cos.abs() + Vec2::new(half.y, half.x) * sin.abs();
			Some(Rect::from_center_size(plan.center, half * 2.))
		});
		sites
			.chain(self.city.iter().flat_map(|city| city.clearings.iter().copied()))
			.chain(self.courts.iter().map(|c| c.clearing))
			.chain(self.outskirts.iter().map(|p| p.clearing))
			.chain(self.perimeter.iter().flat_map(|p| p.clearings.iter().copied()))
			.chain(self.footpaths.iter().flat_map(|path| {
				path.windows(2).map(|p| Rect::from_corners(p[0].xz(), p[1].xz()).inflate(1.55))
			}))
			.chain(self.links.iter().map(|link| {
				let [a, _, _, b] = link.path;
				Rect::from_corners(a.xz(), b.xz()).inflate(HALF_WIDTH + PadParams::path().berm)
			}))
	}
}

impl<G: RichmondGround> Settlement<G> {
	fn fit(
		site: &DevelopmentSite,
		config: &DevelopmentConfig,
		ground: &mut impl SiteGround,
	) -> Self {
		let recipe = SettlementRecipe::select(site, config);
		let anchor = RichmondDevelopment::fit(site, config, ground);
		let settlement = Self::single(anchor);
		let (neighbor, compact) = match recipe {
			SettlementRecipe::Single => return settlement,
			SettlementRecipe::MarketRow { neighbor } => (neighbor, false),
			SettlementRecipe::MarketBlock { neighbor } => (neighbor, true),
		};
		let row = settlement.connect(neighbor, compact, config, ground);
		// A complete shared block already has the shortest possible
		// connections for these members. Keep the original axis on ties.
		if !compact || (row.links.len() == 2 && row.links.iter().all(|l| l.grade.is_none())) {
			return row;
		}
		let RichmondDevelopment::Quarter { plan, cell, .. } = row.anchor.as_ref() else {
			return row;
		};
		let Some(anchor) =
			RichmondDevelopment::quarter(*cell, plan.kind, plan.seed, StreetAxis::EastWest, ground)
		else {
			return row;
		};
		let turned = Self::single(anchor).connect(neighbor, true, config, ground);
		if turned.compactness() > row.compactness() {
			turned
		} else {
			row
		}
	}

	fn connect(
		self,
		neighbor: QuarterKind,
		compact: bool,
		config: &DevelopmentConfig,
		ground: &mut impl SiteGround,
	) -> Self {
		let mut links = Vec::new();
		for side in [-1., 1.] {
			let mut choices = compact.then_some(Spacing::SharedTerrace).into_iter().chain(SPACINGS);
			if let Some(link) =
				choices.find_map(|spacing| self.fit_end(neighbor, side, spacing, config, ground))
			{
				links.push(link);
			}
		}
		Self { links: links.into(), ..self }
	}

	fn fit_end(
		&self,
		other: QuarterKind,
		side: f32,
		spacing: Spacing,
		config: &DevelopmentConfig,
		ground: &mut impl SiteGround,
	) -> Option<SettlementLink<G>> {
		let RichmondDevelopment::Quarter { plan, cell, .. } = self.anchor.as_ref() else {
			return None;
		};
		let start = plan.kind.street_entrance(side > 0.)?;
		let finish = other.street_entrance(side < 0.)?;
		let market = PadParams::market();
		let near = market.flatten_half(plan.kind.reservation()).y;
		let far = market.flatten_half(other.reservation()).y;
		let distance = match spacing {
			Spacing::SharedTerrace => near + far,
			Spacing::Graded(run) => near + far + 2. * TRANSITION + run,
		};
		let orientation = StreetAxis::from_yaw(plan.yaw);
		let center = plan.center + orientation.turn(Vec2::new(start.x - finish.x, side * distance));
		let half = orientation.extent(market.influence_half(other.reservation()));
		// Keep the entire neighbor, including its easing skirt, in the owning
		// leaf. The connecting grade lies between the two wider supports.
		let min = center - half;
		let max = center + half;
		if min.x < cell.min.x || min.y < cell.min.z || max.x > cell.max.x || max.y > cell.max.z {
			return None;
		}
		let mut parcel = *cell;
		parcel.min.x = min.x;
		parcel.min.z = min.y;
		parcel.max.x = max.x;
		parcel.max.z = max.y;
		ground.height_at(center.x, center.y)?;
		let seed = config.seed ^ urbanization_developments::cell_salt(parcel);
		let mut development =
			RichmondDevelopment::quarter(parcel, other, seed, orientation, ground)?;
		if let Spacing::SharedTerrace = spacing {
			share_terrace(&mut development, plan.pad.height, ground)?;
		}
		let end_y = development.pads().first()?.height;
		let street = plan.center + orientation.turn(Vec2::X * start.x);
		let forward = orientation.turn(Vec2::Y * side);
		let axis = vec3(forward.x, 0., forward.y);
		let p = vec3(street.x, plan.pad.height, street.y);
		let q = p.with_y(end_y) + axis * distance;
		let (a, b, grade) = match spacing {
			Spacing::SharedTerrace => {
				// The berms meet at the same level. No ramp or additional
				// earthwork is needed to pave the short street between them.
				(p + axis * plan.kind.reservation().y, q - axis * other.reservation().y, None)
			}
			Spacing::Graded(_) => {
				let a = p + axis * (near + TRANSITION);
				let b = q - axis * (far + TRANSITION);
				(a, b, Some(grade(ground, a, b)?))
			}
		};
		let path = [p + axis * start.y.abs(), a, b, q - axis * finish.y.abs()];
		Some(SettlementLink { development, path, grade })
	}
}

/// Reuse the primary street level only on compatible land. Probe the
/// footprint before committing to a cut or a raised edge. The dry-site
/// test and parcel checks already covered the full apron at this position.
fn share_terrace<G>(
	member: &mut RichmondDevelopment<G>,
	height: f32,
	ground: &mut impl SiteGround,
) -> Option<()> {
	let RichmondDevelopment::Quarter { plan, pads, .. } = member else { return None };
	if (plan.pad.height - height).abs() > 5. {
		return None;
	}
	let half = plan.kind.reservation();
	for row in -4..=4 {
		for column in -4..=4 {
			let local = half * Vec2::new(column as f32, row as f32) * 0.25;
			let at = plan.center + StreetAxis::from_yaw(plan.yaw).turn(local);
			let fill = height - ground.height_at(at.x, at.y)?;
			if !(-3.0..=16.0).contains(&fill) {
				return None;
			}
		}
	}
	plan.pad = PadPlan::building_skirt(plan.center, half, plan.yaw, height, PadParams::market());
	*pads.first_mut()? = DevelopmentPad::from(&plan.pad);
	Some(())
}

fn grade(ground: &mut impl SiteGround, a: Vec3, b: Vec3) -> Option<DevelopmentPad> {
	let length = a.xz().distance(b.xz());
	if length < 1. || (b.y - a.y).abs() > length / 8. {
		return None;
	}
	// Grade pads only raise terrain. Reject ridges through the street and
	// gullies deep enough to require a bridge or retaining wall.
	let direction = (b.xz() - a.xz()) / length;
	for i in -4..=(length / 2.).ceil() as i32 + 4 {
		let along = 2. * i as f32;
		let y = a.y + (b.y - a.y) * (along / length).clamp(0., 1.);
		for dx in [-HALF_WIDTH, 0., HALF_WIDTH] {
			let at = a.xz() + direction * along + direction.perp() * dx;
			let fill = y - ground.height_at(at.x, at.y)?;
			if !(-0.05..=8.).contains(&fill) {
				return None;
			}
		}
	}
	let pad = PadPlan::graded_polyline(&[a.xz(), b.xz()], &[a.y, b.y], 5.5, PadParams::path());
	(!ground.hydro_overlaps(&pad)).then(|| DevelopmentPad::from(&pad))
}

mod centers;
mod courts;
mod footpaths;
pub(crate) mod garden_of_spires;
mod lanes;
mod outskirts;
mod perimeter;
pub(crate) mod three_markets;
pub use garden_of_spires::GardenStudy;

impl<G: RichmondGround> Settlement<G> {
	/// Filled settlement `id`, or `None` when the site is empty or nothing fits.
	///
	/// Uses a cached value when present; otherwise builds only as much of the
	/// site stack as needed to learn whether anything fits.
	pub fn try_get_filled(cx: &mut GenerationContext, id: Id) -> Option<Arc<Self>> {
		if let Some(development) = cx.get::<Self>(id) {
			return development.anchor.is_filled().then_some(development);
		}
		let site = cx.get_or_generate::<DevelopmentSite>(id)?;
		if !site.is_filled() {
			return None;
		}
		let development = cx.get_or_generate::<Self>(id)?;
		development.anchor.is_filled().then_some(development)
	}

	/// Whether [`crate::Built`] discovery should include `id`.
	pub fn builds_filled(cx: &mut GenerationContext, id: Id) -> bool {
		Self::try_get_filled(cx, id).is_some()
	}

	/// Development site ids in `region` whose primary development is filled.
	pub fn original_filled_site_ids(cx: &mut GenerationContext, region: Aabb3d) -> Vec<OriginalId> {
		cx.original_ids_for::<DevelopmentSite>(region)
			.into_iter()
			.filter(|OriginalId(id)| Self::builds_filled(cx, *id))
			.collect()
	}

	/// Filled settlements originating in `bounds`, for pad composition.
	pub fn filled_in(cx: &mut GenerationContext, bounds: Aabb3d) -> Vec<Arc<Self>> {
		cx.original_ids_for::<DevelopmentSite>(bounds)
			.into_iter()
			.filter_map(|OriginalId(id)| Self::try_get_filled(cx, id))
			.collect()
	}

	/// Pad nodes of the filled `settlements` affecting `region`, merged
	/// into one sample-time blend pass.
	///
	/// One complex matters for overlapping pads: sequential modulation
	/// would let later ease skirts smear earlier exact terraces.
	pub fn merge_pads<'a>(
		region: Aabb3d,
		settlements: impl IntoIterator<Item = &'a Self>,
	) -> PadComplex {
		let bounds = Bounds2::from_xz(region.min.x, region.min.z, region.max.x, region.max.z);
		let nodes = settlements
			.into_iter()
			.filter(|development| {
				development.anchor.is_filled()
					&& overlaps_xz_strictly(region, development.anchor.cell())
			})
			.flat_map(Self::pad_complexes)
			.flat_map(|complex| complex.pads.iter())
			.filter(|node| node.correction_intersects(bounds))
			.cloned()
			.collect();
		PadComplex::from_nodes(nodes)
	}
}

#[cfg(test)]
mod tests;
