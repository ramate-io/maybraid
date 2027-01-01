//! A [`RichmondDevelopment`] is a fitted member of a [`crate::Settlement`].
//!
//! Every [`Development`] in [`urbanization_developments`] generates the same
//! way, as a [`DevelopmentCell`] over ground `G`. The primary member uses
//! the first kind that fits the selected [`DevelopmentSite`].

pub mod site;

use bevy::math::Vec2;
use bevy::shape::Aabb3d;
use std::marker::PhantomData;
use urbanization_developments::{
	Development, LesHalles, OldCityMarket, PadParams, PadPlan, RingFort, ShepherdsCommune,
	ShepherdsVillage, SingleHighrise, SiteGround, SkybridgeBazaar, SuburbanHomes, TempleComplex,
	Terrace, WizardsTower,
};

use crate::artifact::BuiltDevelopment;
use crate::config::DevelopmentConfig;
use crate::ground::RichmondGround;
use crate::pad::{cell_center_xz, PadComplex};
use urbanization_developments::quarters::{QuarterKind, QuarterSite};

use site::{AuthoredCourtyard, DevelopmentKind, DevelopmentSite};

/// Pad baked from a post-Watershed height sample: flatten terrace + ease skirt.
#[derive(Debug, Clone)]
pub struct DevelopmentPad {
	pub height: f32,
	pub complex: PadComplex,
}

impl From<&PadPlan> for DevelopmentPad {
	fn from(plan: &PadPlan) -> Self {
		Self { height: plan.height, complex: PadComplex::from(plan) }
	}
}

/// A [`Development`] a [`DevelopmentSite`] can be.
pub trait SiteDevelopment: Development {
	const KIND: DevelopmentKind;

	fn into_built(self) -> BuiltDevelopment;
}

macro_rules! site_developments {
	($($development:ident),* $(,)?) => {$(
		impl SiteDevelopment for $development {
			const KIND: DevelopmentKind = DevelopmentKind::$development;

			fn into_built(self) -> BuiltDevelopment {
				BuiltDevelopment::$development(Box::new(self))
			}
		}
	)*};
}

site_developments!(
	LesHalles,
	ShepherdsVillage,
	ShepherdsCommune,
	RingFort,
	TempleComplex,
	SingleHighrise,
	SuburbanHomes,
	WizardsTower,
	SkybridgeBazaar,
	OldCityMarket,
);

/// Development `D` planned on one site over ground `G`.
pub struct DevelopmentCell<D: Development, G> {
	pub cell: Aabb3d,
	pub plan: D::Plan,
	pub pads: Vec<DevelopmentPad>,
	_ground: PhantomData<fn() -> G>,
}

impl<D: SiteDevelopment, G> DevelopmentCell<D, G> {
	pub fn built(&self) -> Option<BuiltDevelopment> {
		D::build(&self.plan).map(D::into_built)
	}

	fn plan(
		site: &DevelopmentSite,
		config: &DevelopmentConfig,
		ground: &mut impl SiteGround,
	) -> Option<Self> {
		let (plan, pads) = D::plan(ground, site.cell, config.seed)?;
		let pads = pads.iter().map(DevelopmentPad::from).collect();
		Some(Self { cell: site.cell, plan, pads, _ground: PhantomData })
	}
}

/// One development cell over ground `G`.
pub enum RichmondDevelopment<G> {
	Empty(Aabb3d),
	Quarter { cell: Aabb3d, plan: Box<QuarterSite>, pads: Vec<DevelopmentPad> },
	LesHalles(DevelopmentCell<LesHalles, G>),
	ShepherdsVillage(DevelopmentCell<ShepherdsVillage, G>),
	ShepherdsCommune(DevelopmentCell<ShepherdsCommune, G>),
	RingFort(DevelopmentCell<RingFort, G>),
	TempleComplex(DevelopmentCell<TempleComplex, G>),
	SingleHighrise(DevelopmentCell<SingleHighrise, G>),
	SuburbanHomes(DevelopmentCell<SuburbanHomes, G>),
	WizardsTower(DevelopmentCell<WizardsTower, G>),
	SkybridgeBazaar(DevelopmentCell<SkybridgeBazaar, G>),
	OldCityMarket(DevelopmentCell<OldCityMarket, G>),
}

impl<G: RichmondGround> RichmondDevelopment<G> {
	/// The first of `site`'s kinds that fits on `ground`, else [`Self::Empty`].
	/// An authored development must also build, in its courtyard if it has one.
	pub(crate) fn fit(
		site: &DevelopmentSite,
		config: &DevelopmentConfig,
		ground: &mut impl SiteGround,
	) -> Self {
		for kind in site.kinds() {
			let Some(development) = Self::plan_kind(site, config, ground, kind) else {
				continue;
			};
			let Some(authored) = &site.authored else {
				return development;
			};
			let development = match authored.courtyard {
				Some(courtyard) => development.with_authored_courtyard(courtyard),
				None => Some(development),
			};
			if let Some(development) = development.filter(|d| d.built().is_some()) {
				return development;
			}
		}
		Self::Empty(site.cell)
	}

	pub(crate) fn quarter(
		cell: Aabb3d,
		kind: QuarterKind,
		seed: u32,
		axis: super::settlement::StreetAxis,
		ground: &mut impl SiteGround,
	) -> Option<Self> {
		// Richmond indexes by cell, so even the easing skirt must fit.
		let half = Vec2::new(cell.max.x - cell.min.x, cell.max.z - cell.min.z) * 0.5;
		if !axis
			.extent(PadParams::market().influence_half(kind.reservation()))
			.cmple(half)
			.all()
		{
			return None;
		}
		let plan = kind.plan(ground, cell_center_xz(cell), axis.yaw(), seed)?;
		Some(Self::Quarter {
			cell,
			pads: vec![DevelopmentPad::from(&plan.pad)],
			plan: Box::new(plan),
		})
	}

	fn plan_kind(
		site: &DevelopmentSite,
		config: &DevelopmentConfig,
		ground: &mut impl SiteGround,
		kind: DevelopmentKind,
	) -> Option<Self> {
		fn cell<D: SiteDevelopment, G>(
			site: &DevelopmentSite,
			config: &DevelopmentConfig,
			ground: &mut impl SiteGround,
		) -> Option<DevelopmentCell<D, G>> {
			DevelopmentCell::<D, G>::plan(site, config, ground)
		}
		Some(match kind {
			DevelopmentKind::Empty => return None,
			DevelopmentKind::Quarter(kind) => {
				let cell = site.cell;
				let seed = if site.authored.is_some() {
					config.seed
				} else {
					config.seed ^ urbanization_developments::cell_salt(cell)
				};
				Self::quarter(cell, kind, seed, super::settlement::StreetAxis::NorthSouth, ground)?
			}
			DevelopmentKind::LesHalles => Self::LesHalles(cell(site, config, ground)?),
			DevelopmentKind::ShepherdsVillage => {
				Self::ShepherdsVillage(cell(site, config, ground)?)
			}
			DevelopmentKind::ShepherdsCommune => {
				Self::ShepherdsCommune(cell(site, config, ground)?)
			}
			DevelopmentKind::RingFort => Self::RingFort(cell(site, config, ground)?),
			DevelopmentKind::TempleComplex => Self::TempleComplex(cell(site, config, ground)?),
			DevelopmentKind::SingleHighrise => Self::SingleHighrise(cell(site, config, ground)?),
			DevelopmentKind::SuburbanHomes => Self::SuburbanHomes(cell(site, config, ground)?),
			DevelopmentKind::WizardsTower => Self::WizardsTower(cell(site, config, ground)?),
			DevelopmentKind::SkybridgeBazaar => Self::SkybridgeBazaar(cell(site, config, ground)?),
			DevelopmentKind::OldCityMarket => Self::OldCityMarket(cell(site, config, ground)?),
		})
	}

	/// Re-pads a single-terrace kind as the authored walled courtyard.
	fn with_authored_courtyard(self, courtyard: AuthoredCourtyard) -> Option<Self> {
		let footprint = self.footprint_half_extents()?;
		let half = (footprint + Vec2::splat(courtyard.margin)).min(Vec2::splat(courtyard.max_half))
			+ Vec2::splat(courtyard.overhang);
		self.with_courtyard(half, PadParams { berm: 0.0, ease: courtyard.ease, round: 0.0 })
	}
}

impl<G> RichmondDevelopment<G> {
	pub fn cell(&self) -> Aabb3d {
		match self {
			Self::Empty(cell) => *cell,
			Self::Quarter { cell, .. } => *cell,
			Self::LesHalles(d) => d.cell,
			Self::ShepherdsVillage(d) => d.cell,
			Self::ShepherdsCommune(d) => d.cell,
			Self::RingFort(d) => d.cell,
			Self::TempleComplex(d) => d.cell,
			Self::SingleHighrise(d) => d.cell,
			Self::SuburbanHomes(d) => d.cell,
			Self::WizardsTower(d) => d.cell,
			Self::SkybridgeBazaar(d) => d.cell,
			Self::OldCityMarket(d) => d.cell,
		}
	}

	pub fn kind(&self) -> DevelopmentKind {
		match self {
			Self::Empty(_) => DevelopmentKind::Empty,
			Self::Quarter { plan, .. } => DevelopmentKind::Quarter(plan.kind),
			Self::LesHalles(_) => DevelopmentKind::LesHalles,
			Self::ShepherdsVillage(_) => DevelopmentKind::ShepherdsVillage,
			Self::ShepherdsCommune(_) => DevelopmentKind::ShepherdsCommune,
			Self::RingFort(_) => DevelopmentKind::RingFort,
			Self::TempleComplex(_) => DevelopmentKind::TempleComplex,
			Self::SingleHighrise(_) => DevelopmentKind::SingleHighrise,
			Self::SuburbanHomes(_) => DevelopmentKind::SuburbanHomes,
			Self::WizardsTower(_) => DevelopmentKind::WizardsTower,
			Self::SkybridgeBazaar(_) => DevelopmentKind::SkybridgeBazaar,
			Self::OldCityMarket(_) => DevelopmentKind::OldCityMarket,
		}
	}

	pub fn is_filled(&self) -> bool {
		!matches!(self, Self::Empty(_))
	}

	/// The terrace, for kinds fitted to one terrace.
	pub fn terrace(&self) -> Option<&Terrace> {
		match self {
			Self::LesHalles(d) => Some(&d.plan),
			Self::RingFort(d) => Some(&d.plan),
			Self::TempleComplex(d) => Some(&d.plan),
			Self::SingleHighrise(d) => Some(&d.plan),
			Self::SuburbanHomes(d) => Some(&d.plan),
			Self::WizardsTower(d) => Some(&d.plan),
			Self::SkybridgeBazaar(d) => Some(&d.plan),
			Self::Empty(_)
			| Self::Quarter { .. }
			| Self::ShepherdsVillage(_)
			| Self::ShepherdsCommune(_)
			| Self::OldCityMarket(_) => None,
		}
	}

	pub fn pads(&self) -> &[DevelopmentPad] {
		match self {
			Self::Empty(_) => &[],
			Self::Quarter { pads, .. } => pads,
			Self::LesHalles(d) => &d.pads,
			Self::ShepherdsVillage(d) => &d.pads,
			Self::ShepherdsCommune(d) => &d.pads,
			Self::RingFort(d) => &d.pads,
			Self::TempleComplex(d) => &d.pads,
			Self::SingleHighrise(d) => &d.pads,
			Self::SuburbanHomes(d) => &d.pads,
			Self::WizardsTower(d) => &d.pads,
			Self::SkybridgeBazaar(d) => &d.pads,
			Self::OldCityMarket(d) => &d.pads,
		}
	}

	fn terrace_pads_mut(&mut self) -> Option<(&Terrace, &mut Vec<DevelopmentPad>)> {
		match self {
			Self::LesHalles(d) => Some((&d.plan, &mut d.pads)),
			Self::RingFort(d) => Some((&d.plan, &mut d.pads)),
			Self::TempleComplex(d) => Some((&d.plan, &mut d.pads)),
			Self::SingleHighrise(d) => Some((&d.plan, &mut d.pads)),
			Self::SuburbanHomes(d) => Some((&d.plan, &mut d.pads)),
			Self::WizardsTower(d) => Some((&d.plan, &mut d.pads)),
			Self::SkybridgeBazaar(d) => Some((&d.plan, &mut d.pads)),
			Self::Empty(_)
			| Self::Quarter { .. }
			| Self::ShepherdsVillage(_)
			| Self::ShepherdsCommune(_)
			| Self::OldCityMarket(_) => None,
		}
	}

	pub fn pad_complexes(&self) -> impl Iterator<Item = &PadComplex> {
		self.pads().iter().map(|pad| &pad.complex)
	}

	/// World-axis half extents of the yawed building confines.
	pub fn footprint_half_extents(&self) -> Option<Vec2> {
		self.terrace().map(Terrace::footprint_half_extents)
	}

	/// Replace a single-terrace pad with one axis-aligned terrace at the same
	/// height. `None` for kinds whose pads sit at several heights.
	pub fn with_courtyard(mut self, half_extents: Vec2, params: PadParams) -> Option<Self> {
		let (terrace, pads) = self.terrace_pads_mut()?;
		let courtyard =
			PadPlan::building_skirt(terrace.center_xz(), half_extents, 0.0, terrace.height, params);
		*pads = vec![DevelopmentPad::from(&courtyard)];
		Some(self)
	}

	/// The buildings fitted to a filled cell.
	pub fn built(&self) -> Option<BuiltDevelopment> {
		match self {
			Self::Empty(_) => None,
			Self::Quarter { plan, .. } => Some(BuiltDevelopment::Quarter(plan.clone())),
			Self::LesHalles(d) => d.built(),
			Self::ShepherdsVillage(d) => d.built(),
			Self::ShepherdsCommune(d) => d.built(),
			Self::RingFort(d) => d.built(),
			Self::TempleComplex(d) => d.built(),
			Self::SingleHighrise(d) => d.built(),
			Self::SuburbanHomes(d) => d.built(),
			Self::WizardsTower(d) => d.built(),
			Self::SkybridgeBazaar(d) => d.built(),
			Self::OldCityMarket(d) => d.built(),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::cell::DevelopmentExtent;
	use crate::config::DevelopmentConfig;

	#[test]
	fn quarter_recipes_fit_one_pad_and_defer_geometry() -> anyhow::Result<()> {
		use urbanization_cells::UrbanizationKind;
		use urbanization_developments::quarters::QuarterKind;
		let catalog: Vec<_> = UrbanizationKind::ALL
			.iter()
			.flat_map(|kind| kind.recipe().developments)
			.filter(|bucket| bucket.weight > 0.)
			.map(|bucket| DevelopmentKind::from(bucket.kind))
			.collect();
		for quarter in QuarterKind::ALL {
			let kind = DevelopmentKind::Quarter(quarter);
			anyhow::ensure!(catalog.contains(&kind), "{quarter:?} missing from Discovery");
			let cell = DevelopmentExtent::from_cell_index(0, 0).aabb();
			let config = DevelopmentConfig::default();
			let mut ground = crate::AuthoredDevelopment {
				cell,
				kinds: vec![kind],
				height: 16.,
				config: config.clone(),
				courtyard: None,
			};
			let site = DevelopmentSite { cell, neighborhood: None, kind, authored: None };
			let fit = RichmondDevelopment::<terrain_layer_model::OnTerrain<durham::Durham>>::fit(
				&site,
				&config,
				&mut ground,
			);
			assert_eq!(fit.kind(), kind);
			assert_eq!(fit.pads().len(), 1);
			let Some(BuiltDevelopment::Quarter(plan)) = fit.built() else {
				anyhow::bail!("missing quarter");
			};
			assert_eq!(plan.center, cell_center_xz(cell));
			assert_eq!(plan.pad.height, 16.);
			assert_eq!(plan.seed, config.seed ^ urbanization_developments::cell_salt(cell));
		}
		Ok(())
	}

	fn les_halles() -> RichmondDevelopment<()> {
		let cell = DevelopmentExtent::from_cell_index(0, 0).aabb();
		let terrace = Terrace::new::<LesHalles>(cell, 12.0, DevelopmentConfig::default().seed);
		let pads = vec![DevelopmentPad::from(&terrace.pad())];
		RichmondDevelopment::LesHalles(DevelopmentCell {
			cell,
			plan: terrace,
			pads,
			_ground: PhantomData,
		})
	}

	#[test]
	fn terrace_pad_flattens_the_building_center() {
		let development = les_halles();
		let c = cell_center_xz(development.cell());
		let pad = &development.pads()[0].complex;
		assert!((pad.modify_elevation(3.0, c.x, c.y) - 12.0).abs() < 1e-3);
		assert!((pad.modify_elevation(3.0, 400.0, 400.0) - 3.0).abs() < 1e-3);
	}

	#[test]
	fn courtyard_flattens_the_whole_arena_at_the_pad_height() -> anyhow::Result<()> {
		let development = les_halles();
		let half = development
			.footprint_half_extents()
			.ok_or_else(|| anyhow::anyhow!("terrace footprint"))?
			+ Vec2::splat(20.0);
		let walled = development
			.with_courtyard(half, PadParams { berm: 0.0, ease: 16.0, round: 0.0 })
			.ok_or_else(|| anyhow::anyhow!("terrace courtyard"))?;
		let center = cell_center_xz(walled.cell());
		anyhow::ensure!(walled.pads().len() == 1);
		let pad = &walled.pads()[0].complex;
		for corner in [Vec2::new(1.0, 1.0), Vec2::new(-1.0, 1.0), Vec2::new(1.0, -1.0)] {
			let p = center + corner * (half - Vec2::splat(0.5));
			let y = pad.modify_elevation(-30.0, p.x, p.y);
			anyhow::ensure!((y - 12.0).abs() <= 1e-3, "corner {p} at {y}, expected 12");
		}
		Ok(())
	}
}
