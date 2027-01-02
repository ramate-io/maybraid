//! [`Built`]: the hosts fitted to a filled development.

use std::marker::PhantomData;

use bevy::ecs::template::template;
use bevy::prelude::{bsn, Name, Transform, Vec3, Vec3Swizzles};
use bevy::scene::Scene;
use bevy::shape::Aabb3d;
use building_components::scene_children;
use lod::gen::{Id, OriginalId};
use lod::hcsg::{self, GenerationContext};
use lod::lod_ref::LodRef;
use lod::scene::{LodScene, LodSceneLevel, LodSceneStatus};
use urbanization_developments::quarters::MarketPlot;
use urbanization_layer_model::UrbanSetting;

use crate::artifact::BuiltDevelopment;
use crate::ground::RichmondGround;
use crate::host::{DevelopmentHosts, PreparedHost};
use crate::{RichmondDevelopment, Settlement};

/// Buildings and streets of a filled [`Settlement`] over ground `G`.
pub struct Built<G> {
	pub development: BuiltDevelopment,
	/// Sibling cells. The primary development remains available to setting queries.
	cells: Vec<DistrictSite>,
	/// Where people arrive: over the cell center, at the first pad's height.
	pub setting: UrbanSetting,
	pub setting_at: Vec3,
	_ground: PhantomData<fn() -> G>,
}

impl<G> Built<G> {
	pub fn new(development: BuiltDevelopment, setting: UrbanSetting, setting_at: Vec3) -> Self {
		Self { development, cells: Vec::new(), setting, setting_at, _ground: PhantomData }
	}

	/// The buildings fitted to development `id`; `None` for an empty one.
	pub fn fit(id: Id, development: &RichmondDevelopment<G>) -> Option<Self> {
		let built = development.built()?;
		let cell = development.cell();
		let center = (Vec3::from(cell.min) + Vec3::from(cell.max)) * 0.5;
		let elevation = development.pads().first().map_or(center.y, |pad| pad.height);
		let arrival_radius =
			((cell.max.x - cell.min.x).min(cell.max.z - cell.min.z) * 0.25).clamp(8.0, 128.0);
		let setting = UrbanSetting { id, arrival_radius };
		Some(Self::new(built, setting, Vec3::new(center.x, elevation, center.z)))
	}
}

impl<G: RichmondGround> hcsg::GenerationScheme for Built<G> {
	lod::hcsg_index_scale!(crate::storage::COLUMN_INDEX_SCALE);

	/// The filled developments originating in `region`.
	fn original_ids_for(cx: &mut GenerationContext, region: Aabb3d) -> Vec<OriginalId> {
		Settlement::<G>::original_filled_site_ids(cx, region)
	}

	fn build_with_id(cx: &mut GenerationContext, id: Id) -> Option<(Self, Aabb3d)> {
		let (settlement, bounds) = cx.get_or_generate_stored::<Settlement<G>>(id)?;
		let mut built = Self::fit(id, &settlement.anchor)?;
		built.cells = settlement.cells();
		Some((built, bounds))
	}
}

/// Each cell has its own admission, collision and teardown. Batch frontage
/// sharing a local coordinate frame to bound draw calls and material catalogs.
#[derive(Clone, Debug)]
pub enum SettlementCell {
	Development,
	Liminal(Vec<MarketPlot>),
	Connectivity(Connectivity),
}
#[derive(Clone, Debug)]
pub enum Connectivity {
	Avenue { path: std::sync::Arc<[Vec3]>, half_width: f32 },
	Garth(urbanization_developments::quarters::GarthWorks),
	Footpaths(std::sync::Arc<[Vec<Vec3>]>),
	Street { path: [Vec3; 4] },
	Perimeter(urbanization_developments::quarters::Promenade),
}

#[derive(bevy::prelude::Component, Clone, Debug)]
pub struct DistrictSite(pub urbanization_developments::quarters::QuarterSite, pub SettlementCell);

impl<G> Settlement<G> {
	/// Resolve sibling cells from the settlement plan without expanding geometry.
	pub fn cells(&self) -> Vec<DistrictSite> {
		let mut sites = Vec::new();
		if let Some(city) = &self.city {
			sites.extend(city.streets.iter().cloned());
		}
		for (index, member) in self.members().enumerate() {
			let RichmondDevelopment::Quarter { plan, .. } = member else { continue };
			sites.push(DistrictSite((**plan).clone(), SettlementCell::Development));
			let plots: Vec<_> = self
				.courts
				.iter()
				.filter(|c| c.member == index)
				.map(|c| c.plot)
				.chain(
					self.outskirts
						.iter()
						.filter(|c| c.member == index)
						.map(|c| MarketPlot::Outlying(c.plot)),
				)
				.collect();
			if !plots.is_empty() {
				sites.push(DistrictSite((**plan).clone(), SettlementCell::Liminal(plots)));
			}
		}
		for link in self.links.iter() {
			// Express all slabs above the collision cutoff in the lower frame.
			// This borrows a datum only. The street never needs that market loaded.
			let lower = if link.path[0].y <= link.path[3].y {
				self.anchor.as_ref()
			} else {
				&link.development
			};
			let RichmondDevelopment::Quarter { plan, .. } = lower else { continue };
			sites.push(DistrictSite(
				(**plan).clone(),
				SettlementCell::Connectivity(Connectivity::Street { path: link.path }),
			));
		}
		if !self.footpaths.is_empty() {
			if let RichmondDevelopment::Quarter { plan, .. } = self.anchor.as_ref() {
				sites.push(DistrictSite(
					(**plan).clone(),
					SettlementCell::Connectivity(Connectivity::Footpaths(self.footpaths.clone())),
				));
			}
		}
		if let (Some(perimeter), RichmondDevelopment::Quarter { plan, .. }) =
			(&self.perimeter, self.anchor.as_ref())
		{
			sites.push(DistrictSite(
				(**plan).clone(),
				SettlementCell::Connectivity(Connectivity::Perimeter(perimeter.walk.clone())),
			));
		}
		sites
	}
}

impl DistrictSite {
	pub fn generate(&self) -> urbanization_developments::quarters::Quarter {
		use urbanization_developments::quarters::{Quarter, QuarterKind};
		let mut q = Quarter::default();
		match &self.1 {
			SettlementCell::Connectivity(Connectivity::Avenue { path, half_width }) => {
				let origin = self.transform().translation - Vec3::Y * 0.12;
				let local: Vec<_> = path.iter().map(|p| *p - origin).collect();
				q.pave_avenue(&local, *half_width);
			}
			SettlementCell::Connectivity(Connectivity::Perimeter(walk)) => walk.build(&mut q),
			SettlementCell::Connectivity(Connectivity::Garth(works)) => works.build(&mut q),
			SettlementCell::Connectivity(Connectivity::Footpaths(trails)) => {
				let origin = Vec3::new(self.0.center.x, self.0.pad.height, self.0.center.y);
				let inverse = self.transform().rotation.inverse();
				for trail in trails.iter() {
					let path: Vec<_> = trail.iter().map(|p| inverse * (*p - origin)).collect();
					q.pave_footpath(&path);
				}
			}
			SettlementCell::Development => return Quarter::generate(self.0.kind, self.0.seed),
			SettlementCell::Liminal(plots) => {
				for plot in plots {
					plot.build(&mut q, self.0.kind == QuarterKind::IronHall);
				}
			}
			SettlementCell::Connectivity(Connectivity::Street { path }) => {
				let origin = Vec3::new(self.0.center.x, self.0.pad.height, self.0.center.y);
				let inverse = self.transform().rotation.inverse();
				q.pave_street(
					path.map(|point| inverse * (point - origin)),
					crate::settlement::HALF_WIDTH,
				);
			}
		}
		q
	}

	/// Only developments swap to a distant silhouette.
	pub fn skyline_reach(&self) -> Option<f32> {
		match self.1 {
			SettlementCell::Development => self.0.kind.skyline_reach(),
			_ => None,
		}
	}

	/// Distance to the circulation corridor, even if its origin lies outside
	/// the viewing radius. Smaller housing groups fade before major landmarks.
	pub fn demand(&self, eye: Vec3) -> (f32, f32) {
		let p = eye.xz();
		match &self.1 {
			SettlementCell::Connectivity(Connectivity::Avenue { path, .. }) => {
				let distance = path
					.array_windows()
					.map(|[a, b]| {
						let d = b.xz() - a.xz();
						let t = ((p - a.xz()).dot(d) / d.length_squared().max(0.001)).clamp(0., 1.);
						p.distance_squared(a.xz() + d * t)
					})
					.fold(f32::INFINITY, f32::min);
				(distance.sqrt(), 700.)
			}
			SettlementCell::Connectivity(
				Connectivity::Perimeter(_) | Connectivity::Footpaths(_),
			) => (p.distance(self.0.center), 700.),
			SettlementCell::Connectivity(Connectivity::Garth(works)) => {
				let path = works.path();
				let local = p - self.0.center;
				let mut distance = path.first().map_or(f32::INFINITY, |a| a.xz().distance(local));
				for [a, b] in path.array_windows() {
					let d = b.xz() - a.xz();
					let t = ((local - a.xz()).dot(d) / d.length_squared().max(0.001)).clamp(0., 1.);
					distance = distance.min(local.distance(a.xz() + d * t));
				}
				(distance, works.horizon())
			}
			SettlementCell::Development => {
				(p.distance(self.0.center), self.0.kind.skyline_horizon())
			}
			SettlementCell::Liminal(_) => (p.distance(self.0.center), 530.),
			SettlementCell::Connectivity(Connectivity::Street { path }) => {
				let a = path[0].xz();
				let d = path[3].xz() - a;
				let t = ((p - a).dot(d) / d.length_squared().max(0.001)).clamp(0., 1.);
				(p.distance(a + d * t), 700.)
			}
		}
	}

	/// Keep the street and its collision a small step above the triangulated
	/// pad. Identical heights let the ground material break through paving.
	pub fn transform(&self) -> Transform {
		let plan = &self.0;
		Transform::from_xyz(plan.center.x, plan.pad.height + 0.12, plan.center.y)
			.with_rotation(bevy::math::Quat::from_rotation_y(plan.yaw))
	}
}

/// Separate presentation demand keeps expensive collision geometry out of
/// distant POI, language and furnishing queries for the same development.
pub struct PreparedBuilt<G> {
	districts: Vec<DistrictSite>,
	hosts: Vec<PreparedHost>,
	setting: UrbanSetting,
	setting_at: Vec3,
	_ground: PhantomData<fn() -> G>,
}

impl<G> PreparedBuilt<G> {
	fn new(built: &Built<G>) -> Self {
		let hosts = built
			.development
			.hosts()
			.iter()
			.map(|host| host.prepare(Some(built.setting.id)))
			.collect();
		let mut districts = built.cells.clone();
		if districts.is_empty() {
			if let BuiltDevelopment::Quarter(site) = &built.development {
				districts.push(DistrictSite((**site).clone(), SettlementCell::Development));
			}
		}
		Self {
			districts,
			hosts,
			setting: built.setting,
			setting_at: built.setting_at,
			_ground: PhantomData,
		}
	}
}

impl<G: RichmondGround> hcsg::GenerationScheme for PreparedBuilt<G> {
	lod::hcsg_index_scale!(crate::storage::COLUMN_INDEX_SCALE);

	fn original_ids_for(cx: &mut GenerationContext, region: Aabb3d) -> Vec<OriginalId> {
		cx.original_ids_for::<Built<G>>(region)
	}

	fn build_with_id(cx: &mut GenerationContext, id: Id) -> Option<(Self, Aabb3d)> {
		let (built, bounds) = cx.get_or_generate_stored::<Built<G>>(id)?;
		Some((Self::new(&built), bounds))
	}
}

// Preserve direct use outside the HCSG presenter.
impl<G: RichmondGround> LodScene for Built<G> {
	fn scene_lod_status(&self, _lod_ref: &LodRef) -> LodSceneStatus {
		LodSceneStatus::Unchanged
	}

	fn scene_with_level(&self, lod_ref: &LodRef, _level: LodSceneLevel) -> impl Scene + 'static {
		PreparedBuilt::new(self).scene(lod_ref)
	}
}

/// One setting and its nested building hosts. Each streams its own levels.
impl<G: RichmondGround> LodScene for PreparedBuilt<G> {
	fn scene_lod_status(&self, _lod_ref: &LodRef) -> LodSceneStatus {
		LodSceneStatus::Unchanged
	}

	fn scene_with_level(&self, lod_ref: &LodRef, _level: LodSceneLevel) -> impl Scene + 'static {
		self.scene(lod_ref)
	}
}

impl<G> PreparedBuilt<G> {
	fn scene(&self, lod_ref: &LodRef) -> impl Scene + 'static {
		let setting = self.setting;
		let at = Transform::from_translation(self.setting_at);
		let mut children: Vec<Box<dyn Scene>> = vec![Box::new(bsn! {
			~{Name::new("urban-setting")}
			template(move |_ctx| Ok(setting))
			~{at}
		})];
		for site in &self.districts {
			let site = site.clone();
			children.push(Box::new(bsn! {
				~{Name::new("district-site")}
				template(move |_ctx| Ok(site.clone()))
				~{Transform::IDENTITY}
				~{bevy::prelude::Visibility::default()}
			}));
		}
		children.extend(self.hosts.iter().map(|host| host.scene(lod_ref)));
		scene_children(children)
	}
}

#[cfg(test)]
mod scheme_perf_tests {
	use super::*;
	use durham::Durham;
	use lod::hcsg::{universal_bounds, GenerationContext, HcsgStorage};
	use terrain_layer_model::OnTerrain;
	use urbanization_cells::{UrbanizationKind, UrbanizationSelection};

	type Ground = OnTerrain<Durham>;

	fn naive_built_ids(cx: &mut GenerationContext, region: Aabb3d) -> Vec<OriginalId> {
		cx.original_ids_for::<Settlement<Ground>>(region)
			.into_iter()
			.filter(|OriginalId(id)| {
				cx.get_or_generate::<Settlement<Ground>>(*id)
					.is_some_and(|development| development.anchor.is_filled())
			})
			.collect()
	}

	fn discovery_storage() -> HcsgStorage {
		use durham::{
			mesh_assets, playable_world_cell_layout, terrain::host::TerrainCoverage, TerrainConfig,
			TerrainStampConfigs, WatershedConfigs, WORLD_FINE_HALF_EXTENT_CELLS,
		};

		let world = crate::RichmondConfig::world_defaults();
		let storage = HcsgStorage::default();
		storage.seed(playable_world_cell_layout(), universal_bounds());
		storage.seed(TerrainStampConfigs::default(), universal_bounds());
		storage.seed(WatershedConfigs::default(), universal_bounds());
		storage.seed(
			mesh_assets(
				TerrainConfig::new(42),
				bevy::asset::Handle::default(),
				TerrainCoverage::PlayableWorld,
				WORLD_FINE_HALF_EXTENT_CELLS,
			),
			universal_bounds(),
		);
		storage.seed(world.development_config(), universal_bounds());
		storage.seed(world.urbanization_selection(), universal_bounds());
		storage.seed(crate::AuthoredDevelopments::default(), universal_bounds());
		storage
	}

	/// Exercise the same unpinned parcel selection and water checks as play.
	/// An authored quarter would bypass both, hiding regressions in the recipes.
	#[test]
	fn discovery_parcels_have_an_anchor_and_no_kit_hosts() -> anyhow::Result<()> {
		use urbanization_cells::UrbanizationExtent;
		let storage = discovery_storage();
		let mut cx = GenerationContext::new(&storage);
		// The unpinned modern neighborhood used for the Loom Gate playtest.
		let region = UrbanizationExtent::from_cell_index(1, -4).aabb();
		let ids = cx.original_ids_for::<PreparedBuilt<Ground>>(region);
		anyhow::ensure!(!ids.is_empty(), "no occupied Discovery parcels");
		for OriginalId(id) in ids {
			let built = cx
				.get_or_generate::<PreparedBuilt<Ground>>(id)
				.ok_or_else(|| anyhow::anyhow!("missing presentation for {id:?}"))?;
			anyhow::ensure!(built.hosts.is_empty(), "legacy kit on {id:?}");
			let site = built
				.districts
				.first()
				.ok_or_else(|| anyhow::anyhow!("missing district on {id:?}"))?;
			assert_eq!(built.setting.id, id);
			assert_eq!(built.setting_at.y, site.0.pad.height);
			assert_eq!(built.setting_at.x, site.0.center.x);
			assert_eq!(built.setting_at.z, site.0.center.y);
		}
		Ok(())
	}

	/// Same naturally selected parcel as discovery-market-row.jsonl. The
	/// center is higher than one companion and lower than the other.
	#[test]
	fn discovery_market_row_owns_each_graded_path_once() -> anyhow::Result<()> {
		let storage = discovery_storage();
		let mut cx = GenerationContext::new(&storage);
		let region = urbanization_cells::UrbanizationExtent::from_cell_index(2, -5).aabb();
		let mut rows = 0;
		for OriginalId(id) in cx.original_ids_for::<PreparedBuilt<Ground>>(region) {
			let built = cx
				.get_or_generate::<PreparedBuilt<Ground>>(id)
				.ok_or_else(|| anyhow::anyhow!("missing presentation for {id:?}"))?;
			if built.districts.first().is_none_or(|site| site.0.seed != 273685412) {
				continue;
			}
			rows += 1;
			assert!(built.hosts.is_empty());
			assert_eq!(built.setting.id, id);
			assert_eq!(built.districts.len(), 9);
			assert!(built.districts.iter().any(|s| matches!(&s.1, SettlementCell::Connectivity(Connectivity::Footpaths(paths)) if !paths.is_empty())));
			let paths: Vec<_> = built
				.districts
				.iter()
				.filter_map(|site| match &site.1 {
					SettlementCell::Connectivity(Connectivity::Street { path }) => Some(path),
					_ => None,
				})
				.collect();
			assert_eq!(paths.len(), 2);
			assert_ne!(paths[0], paths[1]);
			for site in &built.districts {
				if let SettlementCell::Connectivity(Connectivity::Street { path }) = &site.1 {
					assert_eq!(site.0.pad.height, path[0].y.min(path[3].y));
				}
				let q = site.generate();
				if !matches!(site.1, SettlementCell::Development) {
					assert!(q.public_walk.is_none());
					assert!(!q.parts.is_empty());
					continue;
				}
				let walk = q.public_walk.ok_or_else(|| anyhow::anyhow!("no public street"))?;
				assert!((walk[0].x + site.0.center.x - 2553.946).abs() < 0.01);
			}
		}
		assert_eq!(rows, 1);
		Ok(())
	}

	#[test]
	fn settlement_centers_are_stable_across_cell_seams() -> anyhow::Result<()> {
		use urbanization_cells::UrbanizationExtent;
		let gather = |order: [i32; 2]| -> anyhow::Result<_> {
			let storage = discovery_storage();
			let mut cx = GenerationContext::new(&storage);
			let mut centers = std::collections::BTreeMap::new();
			for x in order {
				let bounds = UrbanizationExtent::from_cell_index(x, 12).aabb();
				for OriginalId(id) in cx.original_ids_for::<PreparedBuilt<Ground>>(bounds) {
					let built = cx
						.get_or_generate::<PreparedBuilt<Ground>>(id)
						.ok_or_else(|| anyhow::anyhow!("missing center {id:?}"))?;
					centers.insert(id, built.setting_at);
					if built.districts[0].0.seed == 3530093340 {
						assert_eq!(built.districts.len(), 9);
						for site in &built.districts {
							assert_eq!(site.0.pad.height, built.setting_at.y);
						}
					}
				}
			}
			Ok(centers)
		};
		let centers = gather([-6, -5])?;
		assert_eq!(centers, gather([-5, -6])?);
		assert!(centers.values().any(|p| (p.x + 9485.659).abs() < 0.01));
		assert!(centers.len() > 1);
		for (id, a) in &centers {
			for (other, b) in &centers {
				if id != other {
					assert!((a.x - b.x).hypot(a.z - b.z) >= 900.);
				}
			}
		}
		Ok(())
	}

	#[test]
	fn built_discovery_matches_materializing_every_development() -> anyhow::Result<()> {
		let storage = HcsgStorage::default();
		storage.seed(
			crate::DevelopmentConfig {
				sites: crate::DevelopmentSites::Urbanization,
				..crate::DevelopmentConfig::default()
			},
			universal_bounds(),
		);
		storage.seed(
			UrbanizationSelection {
				kind: Some(UrbanizationKind::Frontier),
				..UrbanizationSelection::default()
			},
			universal_bounds(),
		);
		let region = urbanization_cells::UrbanizationExtent::xz_radius_aabb(
			Vec3::ZERO,
			urbanization_cells::DEVELOPMENT_GENERATE_RADIUS_M,
		);
		let mut naive_cx = GenerationContext::new(&storage);
		let mut optimized_cx = GenerationContext::new(&storage);
		let naive = naive_built_ids(&mut naive_cx, region);
		let optimized = optimized_cx.original_ids_for::<Built<Ground>>(region);
		assert_eq!(naive, optimized);
		Ok(())
	}
}
