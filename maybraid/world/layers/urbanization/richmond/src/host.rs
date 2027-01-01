//! Uniform presentation descriptors for every development building host.

use std::sync::Arc;

use bevy::ecs::template::template;
use bevy::prelude::{bsn, Commands, CommandsSceneExt, Component, Entity, Transform, Visibility};
use bevy::scene::Scene;
use bevy::shape::Aabb3d;
use building_components::{
	building_bounds, building_components_host_for, BuildingComponents, FurnitureNode,
	FurnitureUsageNode,
};
use building_physics::{BuildingWalkShapes, BUILDING_FRICTION};
use buildings::wizards_tower::WizardsTower;
use buildings::{
	ConnectingStairwell, MixedUseLesHallesStorey, PitchedRoof, RectangularPitchedRoofComplex,
};
use lod::gen::Id;
use lod::lod_host_scene_pending;
use lod::lod_ref::LodRef;
use lod::scene::LodScene;
use lod::LodSceneLevel;
use urbanization_developments::{
	yaw_about_xz, CircularTower, GalleryColonnade, GalleryTerrace, LesHalles,
	MixedUseLesHallesHost, OldCityMarketTerrace, RingFort, RingFortHost, ShepherdsBuilding,
	ShepherdsCommune, ShepherdsHouse, ShepherdsHut, ShepherdsVillage, SingleHighrise, Skybridge,
	TempleSanctum, TrazaloidTower,
};

use crate::place::{DiscoverablePlace, DiscoverablePlaceLabel};
use crate::BuiltDevelopment;

#[derive(Debug, Clone)]
pub enum DevelopmentHost {
	LesHallesStorey(Arc<MixedUseLesHallesStorey>, Transform),
	LesHallesStairwell(Box<ConnectingStairwell>, Transform),
	LesHallesRoof(Box<PitchedRoof>, Transform),
	ShepherdsHouse(Arc<ShepherdsHouse>, Transform),
	ShepherdsHut(Arc<ShepherdsHut>, Transform),
	OldCityMarketTerrace(Arc<OldCityMarketTerrace>, Transform),
	RingFortCircularTower(Arc<CircularTower>, Transform),
	RingFortTrazaloidTower(Arc<TrazaloidTower>, Transform),
	RingFortGalleryTerrace(Box<GalleryTerrace>, Transform),
	RingFortGalleryColonnade(Box<GalleryColonnade>, Transform),
	RingFortGalleryRoof(Box<RectangularPitchedRoofComplex>, Transform),
	SingleHighrise(Arc<buildings::SingleHighrise>, Transform),
	TempleSanctum(Arc<TempleSanctum>, Transform),
	WizardsTower(Arc<WizardsTower>, Transform),
	SkybridgeHall(Arc<Skybridge>, Transform),
}

/// Floor authoring retained on a presented host for its streamed room labels.
#[derive(Component, Clone, Default)]
pub(crate) struct PlaceArrivalSource(pub Option<DevelopmentHost>);

impl DevelopmentHost {
	/// Always-on place pin for this host. Roofs and circulation are omitted.
	pub fn discoverable_place(&self) -> Option<DiscoverablePlace> {
		Some(
			match self {
				Self::LesHallesStorey(_, _) => DiscoverablePlace::host(
					DiscoverablePlaceLabel::Storey,
					8.0,
					DiscoverablePlaceLabel::Storey.default_salience(),
				),
				Self::ShepherdsHouse(building, _) => DiscoverablePlace::host(
					DiscoverablePlaceLabel::House,
					arrival_from_building(&**building),
					DiscoverablePlaceLabel::House.default_salience(),
				),
				Self::ShepherdsHut(building, _) => DiscoverablePlace::host(
					DiscoverablePlaceLabel::Hut,
					arrival_from_building(&**building),
					DiscoverablePlaceLabel::Hut.default_salience(),
				),
				Self::OldCityMarketTerrace(building, _) => DiscoverablePlace::host(
					DiscoverablePlaceLabel::Market,
					arrival_from_building(&**building),
					DiscoverablePlaceLabel::Market.default_salience(),
				),
				Self::RingFortCircularTower(building, _) => DiscoverablePlace::host(
					DiscoverablePlaceLabel::Tower,
					arrival_from_building(&**building),
					DiscoverablePlaceLabel::Tower.default_salience(),
				),
				Self::RingFortTrazaloidTower(building, _) => DiscoverablePlace::host(
					DiscoverablePlaceLabel::Tower,
					arrival_from_building(&**building),
					DiscoverablePlaceLabel::Tower.default_salience(),
				),
				Self::RingFortGalleryTerrace(building, _) => DiscoverablePlace::host(
					DiscoverablePlaceLabel::Storey,
					arrival_from_building(building.as_ref()),
					DiscoverablePlaceLabel::Storey.default_salience(),
				),
				Self::SingleHighrise(building, _) => DiscoverablePlace::host(
					DiscoverablePlaceLabel::Highrise,
					arrival_from_building(&**building),
					DiscoverablePlaceLabel::Highrise.default_salience(),
				),
				Self::TempleSanctum(building, _) => DiscoverablePlace::host(
					DiscoverablePlaceLabel::Sanctum,
					arrival_from_building(&**building),
					DiscoverablePlaceLabel::Sanctum.default_salience(),
				),
				Self::WizardsTower(building, _) => {
					let bounds = building.scene_bounds();
					DiscoverablePlace::host(
						DiscoverablePlaceLabel::Tower,
						arrival_from_bounds(bounds),
						DiscoverablePlaceLabel::Tower.default_salience(),
					)
				}
				Self::SkybridgeHall(building, _) => DiscoverablePlace::host(
					DiscoverablePlaceLabel::Skybridge,
					arrival_from_building(&**building),
					DiscoverablePlaceLabel::Skybridge.default_salience(),
				),
				Self::LesHallesStairwell(_, _)
				| Self::LesHallesRoof(_, _)
				| Self::RingFortGalleryColonnade(_, _)
				| Self::RingFortGalleryRoof(_, _) => return None,
			}
			.with_arrival_local(self.interior_stand_local(None)),
		)
	}

	/// World transform of the development host (building-local furniture composes under this).
	pub fn transform(&self) -> Transform {
		match self {
			Self::LesHallesStorey(_, transform)
			| Self::LesHallesStairwell(_, transform)
			| Self::LesHallesRoof(_, transform)
			| Self::ShepherdsHouse(_, transform)
			| Self::ShepherdsHut(_, transform)
			| Self::OldCityMarketTerrace(_, transform)
			| Self::RingFortCircularTower(_, transform)
			| Self::RingFortTrazaloidTower(_, transform)
			| Self::RingFortGalleryTerrace(_, transform)
			| Self::RingFortGalleryColonnade(_, transform)
			| Self::RingFortGalleryRoof(_, transform)
			| Self::SingleHighrise(_, transform)
			| Self::TempleSanctum(_, transform)
			| Self::WizardsTower(_, transform)
			| Self::SkybridgeHall(_, transform) => *transform,
		}
	}

	/// Building-local bounds; compose with [`Self::transform`] for world space.
	pub fn local_bounds(&self) -> Aabb3d {
		match self {
			Self::LesHallesStorey(building, _) => building_bounds(building.as_ref()),
			Self::LesHallesStairwell(building, _) => building_bounds(building.as_ref()),
			Self::LesHallesRoof(building, _) => building_bounds(building.as_ref()),
			Self::ShepherdsHouse(building, _) => building_bounds(building.as_ref()),
			Self::ShepherdsHut(building, _) => building_bounds(building.as_ref()),
			Self::OldCityMarketTerrace(building, _) => building_bounds(building.as_ref()),
			Self::RingFortCircularTower(building, _) => building_bounds(building.as_ref()),
			Self::RingFortTrazaloidTower(building, _) => building_bounds(building.as_ref()),
			Self::RingFortGalleryTerrace(building, _) => building_bounds(building.as_ref()),
			Self::RingFortGalleryColonnade(building, _) => building_bounds(building.as_ref()),
			Self::RingFortGalleryRoof(building, _) => building_bounds(building.as_ref()),
			Self::SingleHighrise(building, _) => building_bounds(building.as_ref()),
			Self::TempleSanctum(building, _) => building_bounds(building.as_ref()),
			Self::WizardsTower(building, _) => building.scene_bounds(),
			Self::SkybridgeHall(building, _) => building_bounds(building.as_ref()),
		}
	}

	/// An authored floor point in host-local space, optionally chosen near an
	/// authored room label. The building collider remains responsible for
	/// validating capsule clearance at placement time.
	pub fn interior_stand_local(&self, near: Option<bevy::math::Vec3>) -> Option<bevy::math::Vec3> {
		fn nearest_floor(
			building: &impl BuildingComponents,
			near: Option<bevy::math::Vec3>,
		) -> Option<bevy::math::Vec3> {
			nearest_floor_point(
				building
					.floor_nodes_for_level(LodSceneLevel::High)
					.flatten()
					.into_iter()
					.filter_map(|floor| floor.walk_on_point())
					.chain(
						building
							.panel_nodes_for_level(LodSceneLevel::High)
							.flatten()
							.into_iter()
							.filter_map(|panel| panel.horizontal_walk_point()),
					)
					.filter(|point| point.is_finite()),
				near,
			)
		}
		match self {
			Self::LesHallesStorey(building, _) => nearest_floor(building.as_ref(), near)
				.or_else(|| les_halles_gallery_stand(building.floor_plan(), near)),
			Self::LesHallesStairwell(building, _) => nearest_floor(building.as_ref(), near),
			Self::LesHallesRoof(building, _) => nearest_floor(building.as_ref(), near),
			Self::ShepherdsHouse(building, _) => nearest_floor(building.as_ref(), near),
			Self::ShepherdsHut(building, _) => nearest_floor(building.as_ref(), near),
			Self::OldCityMarketTerrace(building, _) => nearest_floor(building.as_ref(), near),
			Self::RingFortCircularTower(building, _) => nearest_floor(building.as_ref(), near),
			Self::RingFortTrazaloidTower(building, _) => nearest_floor(building.as_ref(), near),
			Self::RingFortGalleryTerrace(building, _) => nearest_floor(building.as_ref(), near),
			Self::RingFortGalleryColonnade(building, _) => nearest_floor(building.as_ref(), near),
			Self::RingFortGalleryRoof(building, _) => nearest_floor(building.as_ref(), near),
			Self::SingleHighrise(building, _) => nearest_floor(building.as_ref(), near),
			Self::TempleSanctum(building, _) => nearest_floor(building.as_ref(), near),
			Self::WizardsTower(building, _) => nearest_floor(building.as_ref(), near),
			Self::SkybridgeHall(building, _) => nearest_floor(building.as_ref(), near),
		}
	}

	/// Derive the ordered authored walk points once for several local room queries.
	/// Keep this snapshot only for the current host iteration.
	pub fn interior_stand_points(&self) -> InteriorStandPoints<'_> {
		match self {
			Self::LesHallesStorey(building, _) => {
				let mut points = InteriorStandPoints::of(building.as_ref());
				points.gallery = Some(building.floor_plan());
				points
			}
			Self::LesHallesStairwell(building, _) => InteriorStandPoints::of(building.as_ref()),
			Self::LesHallesRoof(building, _) => InteriorStandPoints::of(building.as_ref()),
			Self::ShepherdsHouse(building, _) => InteriorStandPoints::of(building.as_ref()),
			Self::ShepherdsHut(building, _) => InteriorStandPoints::of(building.as_ref()),
			Self::OldCityMarketTerrace(building, _) => InteriorStandPoints::of(building.as_ref()),
			Self::RingFortCircularTower(building, _) => InteriorStandPoints::of(building.as_ref()),
			Self::RingFortTrazaloidTower(building, _) => InteriorStandPoints::of(building.as_ref()),
			Self::RingFortGalleryTerrace(building, _) => InteriorStandPoints::of(building.as_ref()),
			Self::RingFortGalleryColonnade(building, _) => {
				InteriorStandPoints::of(building.as_ref())
			}
			Self::RingFortGalleryRoof(building, _) => InteriorStandPoints::of(building.as_ref()),
			Self::SingleHighrise(building, _) => InteriorStandPoints::of(building.as_ref()),
			Self::TempleSanctum(building, _) => InteriorStandPoints::of(building.as_ref()),
			Self::WizardsTower(building, _) => InteriorStandPoints::of(building.as_ref()),
			Self::SkybridgeHall(building, _) => InteriorStandPoints::of(building.as_ref()),
		}
	}

	/// High-LOD furniture slots on this host (Richmond packer IR).
	pub fn furniture_nodes(&self) -> Vec<FurnitureNode> {
		match self {
			Self::LesHallesStorey(building, _) => furniture_of(building.as_ref()),
			Self::LesHallesStairwell(building, _) => furniture_of(building.as_ref()),
			Self::LesHallesRoof(building, _) => furniture_of(building.as_ref()),
			Self::ShepherdsHouse(building, _) => furniture_of(building.as_ref()),
			Self::ShepherdsHut(building, _) => furniture_of(building.as_ref()),
			Self::OldCityMarketTerrace(building, _) => furniture_of(building.as_ref()),
			Self::RingFortCircularTower(building, _) => furniture_of(building.as_ref()),
			Self::RingFortTrazaloidTower(building, _) => furniture_of(building.as_ref()),
			Self::RingFortGalleryTerrace(building, _) => furniture_of(building.as_ref()),
			Self::RingFortGalleryColonnade(building, _) => furniture_of(building.as_ref()),
			Self::RingFortGalleryRoof(building, _) => furniture_of(building.as_ref()),
			Self::SingleHighrise(building, _) => furniture_of(building.as_ref()),
			Self::TempleSanctum(building, _) => furniture_of(building.as_ref()),
			Self::WizardsTower(building, _) => furniture_of(building.as_ref()),
			Self::SkybridgeHall(building, _) => furniture_of(building.as_ref()),
		}
	}

	/// High-LOD usage regions on this host (expanded by furniture-usage-areas).
	pub fn furniture_usage_nodes(&self) -> Vec<FurnitureUsageNode> {
		match self {
			Self::LesHallesStorey(building, _) => furniture_usage_of(building.as_ref()),
			Self::LesHallesStairwell(building, _) => furniture_usage_of(building.as_ref()),
			Self::LesHallesRoof(building, _) => furniture_usage_of(building.as_ref()),
			Self::ShepherdsHouse(building, _) => furniture_usage_of(building.as_ref()),
			Self::ShepherdsHut(building, _) => furniture_usage_of(building.as_ref()),
			Self::OldCityMarketTerrace(building, _) => furniture_usage_of(building.as_ref()),
			Self::RingFortCircularTower(building, _) => furniture_usage_of(building.as_ref()),
			Self::RingFortTrazaloidTower(building, _) => furniture_usage_of(building.as_ref()),
			Self::RingFortGalleryTerrace(building, _) => furniture_usage_of(building.as_ref()),
			Self::RingFortGalleryColonnade(building, _) => furniture_usage_of(building.as_ref()),
			Self::RingFortGalleryRoof(building, _) => furniture_usage_of(building.as_ref()),
			Self::SingleHighrise(building, _) => furniture_usage_of(building.as_ref()),
			Self::TempleSanctum(building, _) => furniture_usage_of(building.as_ref()),
			Self::WizardsTower(building, _) => furniture_usage_of(building.as_ref()),
			Self::SkybridgeHall(building, _) => furniture_usage_of(building.as_ref()),
		}
	}

	pub fn place_local_id(&self) -> u32 {
		match self {
			Self::LesHallesStorey(_, _) => 1,
			Self::LesHallesStairwell(_, _) => 2,
			Self::LesHallesRoof(_, _) => 3,
			Self::ShepherdsHouse(_, _) => 4,
			Self::ShepherdsHut(_, _) => 5,
			Self::OldCityMarketTerrace(_, _) => 6,
			Self::RingFortCircularTower(_, _) => 7,
			Self::RingFortTrazaloidTower(_, _) => 8,
			Self::RingFortGalleryTerrace(_, _) => 9,
			Self::RingFortGalleryColonnade(_, _) => 10,
			Self::RingFortGalleryRoof(_, _) => 11,
			Self::SingleHighrise(_, _) => 12,
			Self::TempleSanctum(_, _) => 13,
			Self::WizardsTower(_, _) => 14,
			Self::SkybridgeHall(_, _) => 15,
		}
	}

	pub fn spawn(
		&self,
		commands: &mut Commands,
		host_id: Option<Id>,
		lod_ref: &LodRef,
	) -> Vec<Entity> {
		vec![commands.spawn_scene(self.scene(host_id, lod_ref)).id()]
	}

	/// The pending LOD host for this building, with its walk colliders and
	/// place pin; it streams its own levels wherever it is spawned.
	///
	/// `lod_ref` is the world-space viewer so the first pending band matches
	/// the host pose, not the world origin.
	pub fn scene(&self, host_id: Option<Id>, lod_ref: &LodRef) -> Box<dyn Scene> {
		self.prepare(host_id).scene(lod_ref)
	}

	/// Snapshot only viewer-independent work. Re-evaluate the initial pending
	/// band each time a development re-enters the presentation region.
	pub(crate) fn prepare(&self, host_id: Option<Id>) -> PreparedHost {
		let make_host = match self {
			Self::LesHallesStorey(building, transform) => host(building, *transform),
			Self::LesHallesStairwell(building, transform) => host(building.as_ref(), *transform),
			Self::LesHallesRoof(building, transform) => host(building.as_ref(), *transform),
			Self::ShepherdsHouse(building, transform) => host(building, *transform),
			Self::ShepherdsHut(building, transform) => host(building, *transform),
			Self::OldCityMarketTerrace(building, transform) => host(building, *transform),
			Self::RingFortCircularTower(building, transform) => host(building, *transform),
			Self::RingFortTrazaloidTower(building, transform) => host(building, *transform),
			Self::RingFortGalleryTerrace(building, transform) => {
				host(building.as_ref(), *transform)
			}
			Self::RingFortGalleryColonnade(building, transform) => {
				host(building.as_ref(), *transform)
			}
			Self::RingFortGalleryRoof(building, transform) => host(building.as_ref(), *transform),
			Self::SingleHighrise(building, transform) => host(building, *transform),
			Self::TempleSanctum(building, transform) => host(building, *transform),
			Self::WizardsTower(building, transform) => wizards_tower_host(building, *transform),
			Self::SkybridgeHall(building, transform) => host(building, *transform),
		};
		let pin = self.discoverable_place().map(|place| {
			let place = match host_id {
				Some(id) => place.with_identity(id, self.place_local_id()),
				None => place,
			};
			(place, PlaceArrivalSource(Some(self.clone())))
		});
		PreparedHost { make_host, pin }
	}
}

type MakeHost = Box<dyn Fn(&LodRef) -> Box<dyn Scene> + Send + Sync>;

pub(crate) struct PreparedHost {
	make_host: MakeHost,
	pin: Option<(DiscoverablePlace, PlaceArrivalSource)>,
}

impl PreparedHost {
	pub(crate) fn scene(&self, lod_ref: &LodRef) -> Box<dyn Scene> {
		let host = (self.make_host)(lod_ref);
		let Some((place, source)) = self.pin.clone() else {
			return host;
		};
		Box::new((host, bsn! { place source }))
	}
}

/// Ephemeral authored floor/panel points, preserving their original candidate order.
/// The optional gallery plan is borrowed from the same host for fallback queries.
pub struct InteriorStandPoints<'a> {
	points: Vec<bevy::math::Vec3>,
	gallery: Option<&'a buildings::storeys::les_halles::LesHallesFloorPlan>,
}

impl InteriorStandPoints<'_> {
	fn of(building: &impl BuildingComponents) -> Self {
		let points = building
			.floor_nodes_for_level(LodSceneLevel::High)
			.flatten()
			.into_iter()
			.filter_map(|floor| floor.walk_on_point())
			.chain(
				building
					.panel_nodes_for_level(LodSceneLevel::High)
					.flatten()
					.into_iter()
					.filter_map(|panel| panel.horizontal_walk_point()),
			)
			.filter(|point| point.is_finite())
			.collect();
		Self { points, gallery: None }
	}

	/// Select a stand using the same storey cutoff, distance and stable ties as
	/// a single host query; use the authored gallery only when no floor qualifies.
	pub fn nearest(&self, near: Option<bevy::math::Vec3>) -> Option<bevy::math::Vec3> {
		nearest_floor_point(self.points.iter().copied(), near)
			.or_else(|| self.gallery.and_then(|plan| les_halles_gallery_stand(plan, near)))
	}
}

fn nearest_floor_point(
	points: impl IntoIterator<Item = bevy::math::Vec3>,
	near: Option<bevy::math::Vec3>,
) -> Option<bevy::math::Vec3> {
	points
		.into_iter()
		.min_by(|a, b| {
			let score = |point: bevy::math::Vec3| match near {
				Some(anchor) if point.y <= anchor.y + 0.75 => {
					((point.y - anchor.y).abs(), (point.x - anchor.x).hypot(point.z - anchor.z))
				}
				Some(_) => (f32::INFINITY, f32::INFINITY),
				None => (point.y, 0.0),
			};
			let a_score = score(*a);
			let b_score = score(*b);
			a_score.0.total_cmp(&b_score.0).then_with(|| a_score.1.total_cmp(&b_score.1))
		})
		.filter(|point| near.is_none_or(|anchor| point.y <= anchor.y + 0.75))
}

fn les_halles_gallery_stand(
	plan: &buildings::storeys::les_halles::LesHallesFloorPlan,
	near: Option<bevy::math::Vec3>,
) -> Option<bevy::math::Vec3> {
	let y = plan.center_xz.y;
	if near.is_some_and(|anchor| y > anchor.y + 0.75) || !plan.gallery.has_floor() {
		return None;
	}
	let center = plan.center_xz;
	let gap_x = ((plan.outer.x + plan.gallery_inner.x) * 0.25).max(0.5);
	let gap_z = ((plan.outer.y + plan.gallery_inner.y) * 0.25).max(0.5);
	let mut candidates = vec![
		bevy::math::Vec3::new(center.x, y, center.z - gap_z),
		bevy::math::Vec3::new(center.x, y, center.z + gap_z),
		bevy::math::Vec3::new(center.x - gap_x, y, center.z),
		bevy::math::Vec3::new(center.x + gap_x, y, center.z),
	];
	if let Some(anchor) = near {
		candidates.push(bevy::math::Vec3::new(anchor.x, y, anchor.z));
	}
	candidates
		.into_iter()
		.filter(|point| {
			plan.gallery.floor_covers_xz(point.x, point.z)
				&& !plan.shaft_bounds.iter().any(|shaft| {
					point.x >= shaft.min.x
						&& point.x <= shaft.max.x
						&& point.z >= shaft.min.z
						&& point.z <= shaft.max.z
				})
		})
		.min_by(|a, b| match near {
			Some(anchor) => {
				let da = (a.x - anchor.x).hypot(a.z - anchor.z);
				let db = (b.x - anchor.x).hypot(b.z - anchor.z);
				da.total_cmp(&db)
			}
			None => a.x.total_cmp(&b.x).then_with(|| a.z.total_cmp(&b.z)),
		})
}

fn furniture_of(building: &impl BuildingComponents) -> Vec<FurnitureNode> {
	building.furniture_nodes_for_level(LodSceneLevel::High).flatten()
}

fn furniture_usage_of(building: &impl BuildingComponents) -> Vec<FurnitureUsageNode> {
	building.furniture_usage_nodes_for_level(LodSceneLevel::High).flatten()
}

fn arrival_from_building(building: &impl BuildingComponents) -> f32 {
	arrival_from_bounds(building_bounds(building))
}

fn arrival_from_bounds(bounds: bevy::shape::Aabb3d) -> f32 {
	let xz = (bounds.max.x - bounds.min.x).max(bounds.max.z - bounds.min.z);
	(xz * 0.35).clamp(6.0, 24.0)
}

pub trait DevelopmentHosts {
	fn hosts(&self) -> Vec<DevelopmentHost>;
}

impl DevelopmentHosts for BuiltDevelopment {
	fn hosts(&self) -> Vec<DevelopmentHost> {
		match self {
			// Quarters carry a single retained district instead of kit buildings.
			Self::Quarter(_) => Vec::new(),
			Self::LesHalles(development) => development.hosts(),
			Self::ShepherdsVillage(development) => development.hosts(),
			Self::ShepherdsCommune(development) => development.hosts(),
			Self::RingFort(development) => development.hosts(),
			Self::TempleComplex(development) => {
				let mut hosts = shepherd_building_hosts(&development.halls);
				hosts.push(DevelopmentHost::TempleSanctum(
					Arc::new(development.sanctum.building.clone()),
					yaw_about_xz(development.sanctum.center_xz, development.sanctum.yaw),
				));
				hosts
			}
			Self::SingleHighrise(development) => vec![single_highrise_host(development)],
			Self::SuburbanHomes(development) => shepherd_building_hosts(development.buildings()),
			Self::WizardsTower(development) => vec![DevelopmentHost::WizardsTower(
				Arc::new(development.building.tower.clone()),
				yaw_about_xz(development.center_xz, development.yaw),
			)],
			Self::SkybridgeBazaar(development) => {
				let mut hosts = shepherd_building_hosts(&development.market);
				hosts.extend(development.towers.iter().map(single_highrise_host));
				hosts.extend(development.bridges.iter().map(|placed| {
					DevelopmentHost::SkybridgeHall(
						Arc::new(placed.building.clone()),
						yaw_about_xz(placed.center_xz, placed.yaw),
					)
				}));
				hosts
			}
			Self::OldCityMarket(development) => {
				let mut hosts = shepherd_building_hosts(development.buildings());
				hosts.extend(development.terraces().map(|terrace| {
					DevelopmentHost::OldCityMarketTerrace(
						Arc::new(terrace.building.clone()),
						yaw_about_xz(terrace.center_xz, terrace.yaw),
					)
				}));
				// Append, preserving the stable host indices used by Maputo for stalls.
				hosts.extend(development.halls().flat_map(DevelopmentHosts::hosts));
				hosts
			}
		}
	}
}

impl DevelopmentHosts for LesHalles {
	fn hosts(&self) -> Vec<DevelopmentHost> {
		let transform = yaw_about_xz(self.center_xz, self.yaw);
		self.building
			.hosts()
			.into_iter()
			.map(|host| match host {
				MixedUseLesHallesHost::Storey(storey) => {
					DevelopmentHost::LesHallesStorey(Arc::new(storey), transform)
				}
				MixedUseLesHallesHost::Stairwell(stairwell) => {
					DevelopmentHost::LesHallesStairwell(Box::new(stairwell), transform)
				}
				MixedUseLesHallesHost::Roof(roof) => {
					DevelopmentHost::LesHallesRoof(Box::new(roof), transform)
				}
			})
			.collect()
	}
}

impl DevelopmentHosts for ShepherdsVillage {
	fn hosts(&self) -> Vec<DevelopmentHost> {
		shepherd_building_hosts(&self.buildings)
	}
}

impl DevelopmentHosts for ShepherdsCommune {
	fn hosts(&self) -> Vec<DevelopmentHost> {
		shepherd_building_hosts(self.buildings())
	}
}

impl DevelopmentHosts for RingFort {
	fn hosts(&self) -> Vec<DevelopmentHost> {
		let transform = yaw_about_xz(self.center_xz, self.yaw);
		self.building
			.hosts()
			.into_iter()
			.filter_map(|host| match host {
				RingFortHost::Ring(host) => match *host {
					MixedUseLesHallesHost::Storey(storey) => {
						Some(DevelopmentHost::LesHallesStorey(Arc::new(storey), transform))
					}
					MixedUseLesHallesHost::Stairwell(stairwell) => {
						Some(DevelopmentHost::LesHallesStairwell(Box::new(stairwell), transform))
					}
					MixedUseLesHallesHost::Roof(_) => None,
				},
				RingFortHost::Circular(tower) => {
					Some(DevelopmentHost::RingFortCircularTower(tower, transform))
				}
				RingFortHost::Trazaloid(tower) => {
					Some(DevelopmentHost::RingFortTrazaloidTower(tower, transform))
				}
				RingFortHost::Terrace(terrace) => {
					Some(DevelopmentHost::RingFortGalleryTerrace(Box::new(terrace), transform))
				}
				RingFortHost::TerraceStairwell(stairwell)
				| RingFortHost::KeepStairwell(stairwell) => {
					Some(DevelopmentHost::LesHallesStairwell(Box::new(stairwell), transform))
				}
				RingFortHost::GalleryColonnade(colonnade) => {
					Some(DevelopmentHost::RingFortGalleryColonnade(Box::new(colonnade), transform))
				}
				RingFortHost::GalleryRoof(roof) => {
					Some(DevelopmentHost::RingFortGalleryRoof(Box::new(roof), transform))
				}
			})
			.collect()
	}
}

fn shepherd_building_hosts<'a>(
	buildings: impl IntoIterator<Item = &'a urbanization_developments::ShepherdsVillageBuilding>,
) -> Vec<DevelopmentHost> {
	buildings
		.into_iter()
		.map(|placed| {
			let transform = yaw_about_xz(placed.center_xz, placed.yaw);
			match &placed.building {
				ShepherdsBuilding::House(house) => {
					DevelopmentHost::ShepherdsHouse(house.clone(), transform)
				}
				ShepherdsBuilding::Hut(hut) => {
					DevelopmentHost::ShepherdsHut(hut.clone(), transform)
				}
			}
		})
		.collect()
}

fn single_highrise_host(placed: &SingleHighrise) -> DevelopmentHost {
	DevelopmentHost::SingleHighrise(
		Arc::new(placed.building.clone()),
		yaw_about_xz(placed.center_xz, placed.yaw),
	)
}

fn wizards_tower_host(building: &Arc<WizardsTower>, transform: Transform) -> MakeHost {
	let bounds = building.scene_bounds();
	let mut tower = building.as_ref().clone();
	tower.host_transform = transform;
	let shapes = BuildingWalkShapes::of(building.as_ref(), BUILDING_FRICTION).map(Arc::new);
	Box::new(move |lod_ref| {
		let level = tower.scene_lod_level(lod_ref);
		let tower = tower.clone();
		let host = (
			lod_host_scene_pending(level, bounds),
			bsn! {
				~{transform}
				Visibility::default()
				template(move |_ctx| Ok(tower.clone()))
			},
		);
		with_walk_colliders(host, shapes.clone())
	})
}

fn host<T>(building: &T, transform: Transform) -> MakeHost
where
	T: BuildingComponents + Clone + Send + Sync + 'static,
{
	let bounds = building_bounds(building);
	let shapes = BuildingWalkShapes::of(building, BUILDING_FRICTION).map(Arc::new);
	let building = building.clone();
	Box::new(move |lod_ref| {
		let host = building_components_host_for(&building, transform, bounds, Some(lod_ref));
		with_walk_colliders(host, shapes.clone())
	})
}

fn with_walk_colliders(
	host: impl Scene + 'static,
	shapes: Option<Arc<BuildingWalkShapes>>,
) -> Box<dyn Scene> {
	match shapes {
		Some(shapes) => Box::new((host, bsn! { template(move |_ctx| Ok((*shapes).clone())) })),
		None => Box::new(host),
	}
}

#[cfg(test)]
mod tests {
	use bevy::math::{Vec2, Vec3};
	use bevy::shape::Aabb3d;
	use buildings::{Confines, Fit};
	use procedural_common::NoiseParams;
	use urbanization_developments::{
		Development, OldCityMarket, PadPlan, PlacedBuilding, SiteGround, SkybridgeBazaar,
		SuburbanHomes,
	};

	use super::{les_halles_gallery_stand, nearest_floor_point, DevelopmentHost, DevelopmentHosts};
	use crate::cell::DevelopmentExtent;
	use crate::place::DiscoverablePlaceLabel;
	use crate::BuiltDevelopment;

	struct DryFlat;

	#[test]
	fn les_halles_gallery_arrivals_avoid_the_courtyard_and_shafts() -> anyhow::Result<()> {
		use buildings::storeys::les_halles::{LesHallesFloorPlan, LesHallesParameterized};
		let bounds =
			Aabb3d::from_min_max(Vec3::new(-30.0, 12.0, -30.0), Vec3::new(30.0, 18.0, 30.0));
		let confines = Confines::from_bounds(bounds);
		let parameters = LesHallesParameterized::sample(&confines, NoiseParams::default())?;
		let (mut plan, _) = LesHallesFloorPlan::from_parameterized(parameters, &confines)?;
		let first = les_halles_gallery_stand(&plan, None)
			.ok_or_else(|| anyhow::anyhow!("gallery should author a floor arrival"))?;
		assert_eq!(first.y, 12.0);
		assert!(plan.gallery.floor_covers_xz(first.x, first.z));
		assert!(first.x.abs() > plan.courtyard.x * 0.5 || first.z.abs() > plan.courtyard.y * 0.5);
		plan.shaft_bounds
			.push(Aabb3d::from_min_max(first - Vec3::splat(1.0), first + Vec3::splat(1.0)));
		let second = les_halles_gallery_stand(&plan, Some(first))
			.ok_or_else(|| anyhow::anyhow!("another gallery band should remain"))?;
		assert_ne!(first, second);
		assert!(plan.gallery.floor_covers_xz(second.x, second.z));
		assert!(les_halles_gallery_stand(&plan, Some(Vec3::ZERO)).is_none());
		Ok(())
	}

	#[test]
	fn room_stand_selection_uses_the_label_storey_before_xz_distance() {
		let lower = Vec3::new(4.0, 4.0, 0.0);
		let upper = Vec3::new(0.0, 12.0, 0.0);
		assert_eq!(
			nearest_floor_point([lower, upper], Some(Vec3::new(0.0, 12.0, 0.0))),
			Some(upper)
		);
	}

	#[test]
	fn interior_snapshot_collects_finite_floor_then_panel_points_once() {
		use super::InteriorStandPoints;
		use building_components::floors::geometry::FloorGeometry;
		use building_components::{
			BuildingComponents, FloorNode, Layers, PanelGeometry, PanelNode, Placement,
		};
		struct Authored {
			floors: std::cell::Cell<usize>,
			panels: std::cell::Cell<usize>,
		}
		impl BuildingComponents for Authored {
			fn floor_nodes_for_level(&self, level: lod::LodSceneLevel) -> Layers<FloorNode> {
				assert_eq!(level, lod::LodSceneLevel::High);
				self.floors.set(self.floors.get() + 1);
				Layers::from_free(
					[Vec3::ZERO, Vec3::splat(f32::NAN), Vec3::X * 4.0]
						.into_iter()
						.map(|at| {
							FloorNode::rough_stone(
								FloorGeometry::rectangle(),
								Placement::new(at, 0.0),
							)
						})
						.collect(),
				)
			}
			fn panel_nodes_for_level(&self, level: lod::LodSceneLevel) -> Layers<PanelNode> {
				assert_eq!(level, lod::LodSceneLevel::High);
				self.panels.set(self.panels.get() + 1);
				Layers::from_free(vec![PanelNode::rough_stone(
					PanelGeometry::rectangle(),
					Placement::new(Vec3::X * 8.0, 0.0),
				)])
			}
		}
		let authored =
			Authored { floors: std::cell::Cell::new(0), panels: std::cell::Cell::new(0) };
		let expected = vec![
			FloorNode::rough_stone(FloorGeometry::rectangle(), Placement::new(Vec3::ZERO, 0.0))
				.walk_on_point(),
			FloorNode::rough_stone(FloorGeometry::rectangle(), Placement::new(Vec3::X * 4.0, 0.0))
				.walk_on_point(),
			PanelNode::rough_stone(PanelGeometry::rectangle(), Placement::new(Vec3::X * 8.0, 0.0))
				.horizontal_walk_point(),
		]
		.into_iter()
		.flatten()
		.collect::<Vec<_>>();
		let snapshot = InteriorStandPoints::of(&authored);
		assert_eq!(snapshot.points, expected);
		assert_eq!(snapshot.points.len(), 3);
		for near in [None, Some(Vec3::ZERO), Some(Vec3::new(8.0, 1.0, 0.0))] {
			assert_eq!(snapshot.nearest(near), nearest_floor_point(expected.iter().copied(), near));
		}
		assert_eq!(authored.floors.get(), 1);
		assert_eq!(authored.panels.get(), 1);
	}

	#[test]
	fn interior_snapshot_preserves_order_ties_and_cutoff() {
		use super::InteriorStandPoints;
		let first = Vec3::new(-2.0, 4.0, 0.0);
		let tied = Vec3::new(2.0, 4.0, 0.0);
		let upper = Vec3::new(0.0, 12.0, 0.0);
		let points = InteriorStandPoints { points: vec![first, tied, upper], gallery: None };
		assert_eq!(points.nearest(None), Some(first));
		assert_eq!(points.nearest(Some(Vec3::new(0.0, 4.0, 0.0))), Some(first));
		assert_eq!(points.nearest(Some(Vec3::new(0.0, 11.25, 0.0))), Some(upper));
		assert_eq!(points.nearest(Some(Vec3::new(0.0, 11.24, 0.0))), Some(first));
		assert_eq!(points.nearest(Some(Vec3::new(0.0, 3.24, 0.0))), None);
	}

	#[test]
	fn interior_snapshot_gallery_fallback_matches_direct_query() -> anyhow::Result<()> {
		use super::InteriorStandPoints;
		use buildings::storeys::les_halles::{LesHallesFloorPlan, LesHallesParameterized};
		let bounds =
			Aabb3d::from_min_max(Vec3::new(-30.0, 12.0, -30.0), Vec3::new(30.0, 18.0, 30.0));
		let confines = Confines::from_bounds(bounds);
		let parameters = LesHallesParameterized::sample(&confines, NoiseParams::default())?;
		let (plan, _) = LesHallesFloorPlan::from_parameterized(parameters, &confines)?;
		let points = InteriorStandPoints { points: Vec::new(), gallery: Some(&plan) };
		for near in [None, Some(Vec3::ZERO), Some(Vec3::new(20.0, 12.0, 0.0))] {
			assert_eq!(points.nearest(near), les_halles_gallery_stand(&plan, near));
		}
		let floor = Vec3::new(7.0, 12.0, 9.0);
		let points = InteriorStandPoints { points: vec![floor], gallery: Some(&plan) };
		assert_eq!(points.nearest(None), Some(floor));
		Ok(())
	}

	impl SiteGround for DryFlat {
		fn height_at(&mut self, _x: f32, _z: f32) -> Option<f32> {
			Some(12.0)
		}

		fn hydro_overlaps(&mut self, _pad: &PadPlan) -> bool {
			false
		}
	}

	#[test]
	fn market_hosts_every_stall_and_terrace() -> anyhow::Result<()> {
		let cell = DevelopmentExtent::from_cell_index(0, 0).aabb();
		let market = (0..16)
			.find_map(|seed| OldCityMarket::plan(&mut DryFlat, cell, seed))
			.map(|(market, _)| market)
			.ok_or_else(|| anyhow::anyhow!("a market should fit on flat dry ground"))?;
		let market = OldCityMarket::build(&market)
			.ok_or_else(|| anyhow::anyhow!("expected a built market"))?;
		let hall_hosts = market.halls().flat_map(DevelopmentHosts::hosts).count();
		let hosts = BuiltDevelopment::OldCityMarket(Box::new(market.clone())).hosts();
		assert_eq!(hosts.len(), market.stall_count() + market.nodes.len() + hall_hosts);
		if hall_hosts > 0 {
			assert!(hosts.iter().any(|h| matches!(h, DevelopmentHost::LesHallesStairwell(..))));
			assert!(hosts.iter().any(|h| matches!(h, DevelopmentHost::LesHallesStorey(..))));
		}
		Ok(())
	}

	#[test]
	fn placed_single_highrise_emits_exactly_one_host() -> anyhow::Result<()> {
		let cell = Aabb3d::from_min_max(Vec3::new(-30.0, 0.0, -30.0), Vec3::new(30.0, 64.0, 30.0));
		let confines = Confines::from_bounds(cell);
		let (building, _) =
			buildings::SingleHighrise::fit_to_confines(&confines, NoiseParams::default())?;
		let development = BuiltDevelopment::SingleHighrise(Box::new(PlacedBuilding {
			center_xz: Vec2::ZERO,
			yaw: 0.0,
			footprint: Vec2::splat(60.0),
			ground_height: 0.0,
			building,
		}));
		let hosts = development.hosts();
		assert_eq!(hosts.len(), 1);
		assert!(matches!(hosts[0], DevelopmentHost::SingleHighrise(..)));
		let place = hosts[0]
			.discoverable_place()
			.ok_or_else(|| anyhow::anyhow!("highrise should emit a place"))?;
		assert_eq!(place.label, DiscoverablePlaceLabel::Highrise);
		assert!(place.persistent);
		Ok(())
	}

	#[test]
	fn suburban_and_skybridge_hosts_stay_bounded_and_include_new_buildings() -> anyhow::Result<()> {
		let cell = Aabb3d::from_min_max(Vec3::ZERO, Vec3::new(300.0, 1.0, 300.0));
		let suburban_confines = Confines::from_bounds(Aabb3d::from_min_max(
			Vec3::new(45.0, 10.0, 45.0),
			Vec3::new(255.0, 26.0, 255.0),
		));
		let suburban = SuburbanHomes::fit(
			cell,
			&suburban_confines,
			NoiseParams { seed: 29, ..NoiseParams::default() },
		)
		.ok_or_else(|| anyhow::anyhow!("suburban neighborhood did not fit"))?;
		let expected = suburban.buildings().count();
		let hosts = BuiltDevelopment::SuburbanHomes(Box::new(suburban)).hosts();
		assert_eq!(hosts.len(), expected);
		assert!(hosts.len() <= 13);
		assert!(hosts.iter().all(|host| matches!(
			host,
			DevelopmentHost::ShepherdsHouse(..) | DevelopmentHost::ShepherdsHut(..)
		)));
		assert!(hosts.iter().all(|host| {
			host.discoverable_place().is_some_and(|place| {
				place.persistent
					&& matches!(
						place.label,
						DiscoverablePlaceLabel::House | DiscoverablePlaceLabel::Hut
					)
			})
		}));

		let bazaar_confines = Confines::from_bounds(Aabb3d::from_min_max(
			Vec3::new(50.0, 10.0, 50.0),
			Vec3::new(250.0, 90.0, 250.0),
		));
		let bazaar = SkybridgeBazaar::fit(cell, &bazaar_confines, NoiseParams::default())
			.ok_or_else(|| anyhow::anyhow!("skybridge bazaar did not fit"))?;
		let expected = bazaar.market.len() + bazaar.towers.len() + bazaar.bridges.len();
		let hosts = BuiltDevelopment::SkybridgeBazaar(Box::new(bazaar)).hosts();
		assert_eq!(hosts.len(), expected);
		assert!(hosts.len() <= 21);
		assert_eq!(
			hosts
				.iter()
				.filter(|host| matches!(host, DevelopmentHost::SkybridgeHall(..)))
				.count(),
			2
		);
		assert!(hosts.iter().any(|host| {
			host.discoverable_place()
				.is_some_and(|place| place.label == DiscoverablePlaceLabel::Skybridge)
		}));
		Ok(())
	}

	#[test]
	fn house_and_market_hosts_emit_persistent_places() -> anyhow::Result<()> {
		use bevy::prelude::Transform;
		use urbanization_developments::{OldCityMarketTerrace, ShepherdsHouse};

		let house_confines =
			Confines::from_bounds(Aabb3d::from_min_max(Vec3::ZERO, Vec3::new(16.0, 8.0, 16.0)));
		let (house, _) = ShepherdsHouse::fit_to_confines(
			&house_confines,
			NoiseParams { seed: 7, ..NoiseParams::default() },
		)?;
		let house_host =
			DevelopmentHost::ShepherdsHouse(std::sync::Arc::new(house), Transform::IDENTITY);
		let house_place = house_host
			.discoverable_place()
			.ok_or_else(|| anyhow::anyhow!("house should emit a place"))?;
		assert_eq!(house_place.label, DiscoverablePlaceLabel::House);
		assert!(house_place.persistent);

		let terrace = OldCityMarketTerrace::new(Vec2::ZERO, Vec2::splat(24.0), 0.0);
		let market_host = DevelopmentHost::OldCityMarketTerrace(
			std::sync::Arc::new(terrace),
			Transform::IDENTITY,
		);
		let market_place = market_host
			.discoverable_place()
			.ok_or_else(|| anyhow::anyhow!("market terrace should emit a place"))?;
		assert_eq!(market_place.label, DiscoverablePlaceLabel::Market);
		assert!(market_place.persistent);
		Ok(())
	}

	#[test]
	fn les_halles_storey_hosts_fixed_walk_colliders() -> anyhow::Result<()> {
		use bevy::prelude::Transform;
		use urbanization_developments::MixedUseLesHallesDevelopment;

		let bounds =
			Aabb3d::from_min_max(Vec3::new(-18.0, 0.0, -18.0), Vec3::new(18.0, 10.0, 18.0));
		let confines = Confines::from_bounds(bounds);
		let (dev, _) = MixedUseLesHallesDevelopment::fit_to_confines(
			&confines,
			NoiseParams { seed: 1337, ..NoiseParams::default() },
		)?;
		let storey = dev
			.tower
			.floors
			.first()
			.ok_or_else(|| anyhow::anyhow!("expected a Les Halles storey"))?;

		let mut app = bevy::app::App::new();
		app.add_plugins((bevy::asset::AssetPlugin::default(), bevy::scene::ScenePlugin));
		let host = DevelopmentHost::LesHallesStorey(
			std::sync::Arc::new(storey.clone()),
			Transform::IDENTITY,
		);
		let identity = Transform::IDENTITY;
		let bounds = host.local_bounds();
		let lod_ref = lod::lod_ref::LodRef {
			entity: bevy::prelude::Entity::PLACEHOLDER,
			previous_transform: &identity,
			current_transform: &identity,
			bounds: &bounds,
		};
		use bevy::prelude::CommandsSceneExt;
		let prepared = host.prepare(None);
		let far = Transform::from_xyz(10_000., 0., 0.);
		let far_ref = lod::lod_ref::LodRef { current_transform: &far, ..lod_ref };
		let entity = app.world_mut().commands().spawn_scene(prepared.scene(&lod_ref)).id();
		let distant = app.world_mut().commands().spawn_scene(prepared.scene(&far_ref)).id();
		app.update();

		let n = app
			.world()
			.get::<super::BuildingWalkShapes>(entity)
			.map(|spec| spec.shapes.len())
			.unwrap_or(0);
		assert!(n > 0, "Les Halles storey should queue Fixed walk shapes, got {n}");
		assert_eq!(app.world().get::<super::BuildingWalkShapes>(distant).unwrap().shapes.len(), n);
		let band = |e| *app.world().get::<lod::LodSceneLevel>(e).unwrap();
		assert_ne!(band(entity), band(distant), "pending band must follow the current viewer");
		for e in [entity, distant] {
			assert_eq!(
				app.world().get::<super::DiscoverablePlace>(e),
				host.discoverable_place().as_ref()
			);
		}
		Ok(())
	}
}
