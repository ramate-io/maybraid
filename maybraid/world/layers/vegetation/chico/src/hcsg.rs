//! Chico on the shared HCSG runtime ([`lod::hcsg`]): forests and
//! groves select on the worker, and each grove grows there on the ground's
//! surface cells into a [`GrownGrove`] presented as an [`HcsgNode`] host.
//! Beyond the groves, [`BumpedOut`] canopy proxies displace the surface.
//!
//! A session starts with [`lod::hcsg::request_hcsg_session_restart`].

use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::Arc;

use bevy::ecs::system::SystemParam;
use bevy::math::DVec3;
use bevy::prelude::*;
use bevy::scene::prelude::bsn;
use bevy::shape::Aabb3d;
use durham::{TerrainCellLayout, TerrainMeshBuilder};
use lod::gen::{Id, OriginalId};
use lod::hcsg::universal_bounds;
use lod::hcsg::{
	self, register_session_seed, GenerationContext, HcsgClass, PresentationPlugin, ViewerHcsgBounds,
};
use lod::lod_ref::LodRef;
use lod::scene::{LodScene, LodSceneLevel, LodSceneStatus};
use procedural_common::union_aabb3_iter;
use render_item::mesh::{IdentifiedMesh, MeshBuilder};
use render_item::NormalizeChunk;
use richmond::{PaddedTerrain, Richmond, RichmondGround};
use terrain_chunk_ref::TerrainChunkRef;
use urbanization_layer_model::Urbanization;
use vegetation_components::scene_children;
use vegetation_grass_field::{GrassFieldSettings, GrassPatch};
use vegetation_groves::{GroveExtent, GroveWorldSample};

use crate::ground::overlay_chunk_ref;
use crate::grove::{grove_from_id, grove_id};
use crate::plugin::register_vegetation_view;
use crate::{
	ChicoForest, ChicoGrove, ChicoGroveHost, ForestExtent, ForestGroveKind, ForestGroveTile,
	ForestLayer, ForestSelection, GroveGpuVisuals, NeighborLayers, SelectedLayers,
	DEFAULT_FOREST_EXTENT_XZ, DEFAULT_FOREST_GROVE_TILE_XZ, GROVE_PRESENT_RADIUS_M,
};

mod bump_outs;
mod ground_palette;

pub use bump_outs::{BumpOutPresentationPlugin, BumpOutRing, BumpedOut, CanopyProxy};

/// The ground forests grow on: the cells that make up its whole surface.
pub trait ForestGround: Send + Sync + 'static {
	type Surface: hcsg::GenerationScheme;
	type Mesh: MeshBuilder + IdentifiedMesh + NormalizeChunk + Clone + Send + Sync + 'static;

	/// The cell's footprint.
	fn footprint(surface: &Self::Surface) -> Aabb3d;

	/// Surface height at `(x, z)` within the cell.
	fn height_at(surface: &Self::Surface, x: f32, z: f32) -> f32;

	fn reserved_for_development(_surface: &Self::Surface, _point: Vec2) -> bool {
		false
	}

	/// Query at the already-composed height so raised pads and exposed bars stay dry.
	fn submerged(_surface: &Self::Surface, _x: f32, _z: f32, _bed: f32) -> bool {
		false
	}

	/// The cell's mesh, keyed as the cell's own host presents it.
	fn chunk_ref(surface: &Self::Surface) -> TerrainChunkRef<Self::Mesh>;

	/// Surface ids that may carry proxy `cell`.
	///
	/// Defaults to the surface scheme's own discovery (the finest lattice on a
	/// streamed layout). Grounds with several cell sizes must also include each
	/// coarser lattice that covers `cell`, so a far-grid proxy can generate the
	/// 320 m surface the far ring presents.
	fn surface_ids_for(cx: &mut GenerationContext, cell: Aabb3d) -> Vec<OriginalId> {
		cx.original_ids_for::<Self::Surface>(cell)
	}

	/// Every surface cell that may carry content in `cell`, generated when missing.
	fn surfaces_at(cx: &mut GenerationContext, cell: Aabb3d) -> Vec<Arc<Self::Surface>> {
		Self::surface_ids_for(cx, cell)
			.into_iter()
			.filter_map(|OriginalId(id)| cx.get_or_generate::<Self::Surface>(id))
			.collect()
	}

	/// The surface cell overlapping `cell` most that passes `carried_by` on its width.
	fn best_surface_at(
		cx: &mut GenerationContext,
		cell: Aabb3d,
		carried_by: impl Fn(f32) -> bool,
	) -> Option<Arc<Self::Surface>> {
		Self::surfaces_at(cx, cell)
			.into_iter()
			.filter(|surface| {
				let footprint = Self::footprint(surface);
				carried_by(footprint.max.x - footprint.min.x)
					&& surface_overlap_xz(cell, footprint) > 1e-3
			})
			.max_by(|a, b| {
				surface_overlap_xz(cell, Self::footprint(a))
					.total_cmp(&surface_overlap_xz(cell, Self::footprint(b)))
			})
	}
}

fn surface_overlap_xz(cell: Aabb3d, footprint: Aabb3d) -> f32 {
	let x = (cell.max.x.min(footprint.max.x) - cell.min.x.max(footprint.min.x)).max(0.0);
	let z = (cell.max.z.min(footprint.max.z) - cell.min.z.max(footprint.min.z)).max(0.0);
	x * z
}

/// Padded terrain is the urbanized ground's whole surface.
impl<T: RichmondGround> ForestGround for Urbanization<Richmond<T>> {
	type Surface = PaddedTerrain<T>;
	type Mesh = TerrainMeshBuilder;

	fn footprint(surface: &Self::Surface) -> Aabb3d {
		surface.surface.cell
	}

	fn height_at(surface: &Self::Surface, x: f32, z: f32) -> f32 {
		surface.surface.sdf.terrain().height_at_with_all_modulations(x, z)
	}

	fn reserved_for_development(surface: &Self::Surface, point: Vec2) -> bool {
		surface.district_clearings.iter().any(|area| area.contains(point))
	}

	fn submerged(surface: &Self::Surface, x: f32, z: f32, bed: f32) -> bool {
		surface.surface.fills.iter().any(|fill| {
			fill.wet_y_span_at(x, z, bed)
				.is_some_and(|(_, top)| top.is_finite() && top > bed)
		})
	}

	fn chunk_ref(surface: &Self::Surface) -> TerrainChunkRef<TerrainMeshBuilder> {
		overlay_chunk_ref(&surface.surface)
	}

	fn surface_ids_for(cx: &mut GenerationContext, cell: Aabb3d) -> Vec<OriginalId> {
		let mut ids = cx.original_ids_for::<Self::Surface>(cell);
		let Some(layout) = cx.get_or_generate::<TerrainCellLayout>(Id::Universal) else {
			return ids;
		};
		// Finest-lattice ids already come from `original_ids_for`. Adding them
		// again would invent unbounded fine cells outside a windowed layout.
		let finest = layout
			.stream_rings
			.iter()
			.map(|ring| ring.cell_size)
			.min_by(|a, b| a.total_cmp(b))
			.unwrap_or(layout.cell_size);
		let center = (Vec3::from(cell.min) + Vec3::from(cell.max)) * 0.5;
		for id in layout.origin_ids_covering_xz(center.x, center.z) {
			let Some(width) = id.0.origin_cell_bounds().map(|bounds| bounds.max.x - bounds.min.x)
			else {
				continue;
			};
			if width <= finest + 1e-2 || ids.contains(&id) {
				continue;
			}
			ids.push(id);
		}
		ids
	}
}

impl hcsg::GenerationScheme for ChicoForest {
	lod::hcsg_index_scale!(FOREST_SCALE);

	fn original_ids_for(_cx: &mut GenerationContext, region: Aabb3d) -> Vec<OriginalId> {
		ForestExtent::original_ids_overlapping(region)
	}

	fn build_with_id(cx: &mut GenerationContext, id: Id) -> Option<(Self, Aabb3d)> {
		let extent = ForestExtent::from_id(id)?;
		let selection = cx.get::<ForestSelection>(Id::Universal)?;
		Some((Self { extent, layers: selection.layers_for(extent) }, extent.aabb()))
	}
}

/// The forest cell holding `tile`.
fn forest_of(tile: GroveExtent) -> ForestExtent {
	let (ix, iz) = ForestExtent::cell_index_containing((tile.min() + tile.max()) * 0.5);
	ForestExtent::from_cell_index(ix, iz)
}

/// The producing 1600 m forests, indexed with X fastest and increasing Z.
/// Resolve forest ids directly so the result is independent of streamed groves.
struct ForestSources([Option<SelectedLayers>; 9]);

impl ForestSources {
	fn cardinal(&self) -> NeighborLayers {
		NeighborLayers { north: self.0[7], east: self.0[5], south: self.0[1], west: self.0[3] }
	}

	/// Adjacent 100 m groves usually share their producer. Only cross a forest
	/// boundary when the *neighbor's center* belongs to the next forest.
	fn kinds(&self, tile: GroveExtent, layer: ForestLayer) -> [Option<ForestGroveKind>; 9] {
		let center = crate::blend::tile_center_xz(tile);
		let (ix, iz) = ForestExtent::cell_index_containing(center);
		std::array::from_fn(|i| {
			let step = Vec3::new((i % 3) as f32 - 1.0, 0.0, (i / 3) as f32 - 1.0);
			let (x, z) =
				ForestExtent::cell_index_containing(center + step * DEFAULT_FOREST_GROVE_TILE_XZ);
			self.0[((z - iz + 1) * 3 + (x - ix + 1)) as usize].and_then(|layers| layer.kind(layers))
		})
	}
}

fn push_grove_ids_for_tile(
	ids: &mut Vec<OriginalId>,
	tile: GroveExtent,
	forest: &ChicoForest,
	neighbors: &ForestSources,
) {
	for layer in ForestLayer::ALL {
		if layer.kind(forest.layers).is_some()
			|| neighbors.cardinal().any_kind(layer)
			|| neighbors
				.kinds(tile, layer)
				.into_iter()
				.flatten()
				.any(ForestGroveKind::has_grass)
		{
			ids.push(OriginalId(grove_id(tile, layer)));
		}
	}
}

fn forest_with_neighbors(
	cx: &mut GenerationContext,
	forest: ForestExtent,
) -> Option<(Arc<ChicoForest>, ForestSources)> {
	let selected = cx.get_or_generate::<ChicoForest>(forest.id())?;
	let (ix, iz) = ForestExtent::cell_index_containing(forest.center());
	let neighbors = ForestSources(std::array::from_fn(|i| {
		if i == 4 {
			return Some(selected.layers);
		}
		let x = ix + (i % 3) as i32 - 1;
		let z = iz + (i / 3) as i32 - 1;
		cx.get_or_generate::<ChicoForest>(ForestExtent::from_cell_index(x, z).id())
			.map(|neighbor| neighbor.layers)
	}));
	Some((selected, neighbors))
}

impl hcsg::GenerationScheme for ChicoGrove {
	lod::hcsg_index_scale!(GROVE_SCALE);

	/// One grove per tile and layer that the tile's forest or a neighbor
	/// selects, so blends reach across forest faces.
	fn original_ids_for(cx: &mut GenerationContext, region: Aabb3d) -> Vec<OriginalId> {
		let mut ids = Vec::new();
		let mut tiles_by_forest: HashMap<Id, Vec<GroveExtent>> = HashMap::new();
		for tile in ForestExtent::grove_tiles_overlapping(region) {
			tiles_by_forest.entry(forest_of(tile).id()).or_default().push(tile);
		}
		for tiles in tiles_by_forest.values() {
			let forest_extent = forest_of(tiles[0]);
			let Some((forest, neighbors)) = forest_with_neighbors(cx, forest_extent) else {
				continue;
			};
			for &tile in tiles {
				push_grove_ids_for_tile(&mut ids, tile, &forest, &neighbors);
			}
		}
		ids
	}

	fn build_with_id(cx: &mut GenerationContext, id: Id) -> Option<(Self, Aabb3d)> {
		let (extent, layer) = grove_from_id(id)?;
		let forest_extent = forest_of(extent);
		let (forest, neighbors) = forest_with_neighbors(cx, forest_extent)?;
		let kind = layer.kind(forest.layers);
		let slots = crate::assemble::blend_sources(
			extent,
			forest_extent,
			kind,
			&neighbors.cardinal(),
			layer,
		);
		let seed = cx.get::<ForestSelection>(Id::Universal)?.noise.seed as u32;
		let mut grove = Self::streamed(extent, layer, neighbors.kinds(extent, layer), seed, slots);
		if let Some(grass) = &mut grove.grass {
			// Use the already resolved neighborhood. No additional forest
			// generation or CPU blade placement at the edge of a biome.
			let (x, z) = ForestExtent::cell_index_containing(forest_extent.center());
			grass.climate = std::array::from_fn(|i| {
				let min = extent.min().xz();
				let max = extent.max().xz();
				let at = Vec2::new(
					if i & 1 == 0 { min.x } else { max.x },
					if i & 2 == 0 { min.y } else { max.y },
				);
				terrain_shaders::TerrainGroundUniform::interpolate(
					at,
					DEFAULT_FOREST_EXTENT_XZ,
					crate::GROVE_BLEND_INFLUENCE,
					|idx| {
						let local = idx - IVec2::new(x, z) + IVec2::ONE;
						neighbors.0[(local.y * 3 + local.x) as usize]
							.unwrap_or(forest.layers)
							.ground_weights()
					},
				)
			});
		}
		let bounds = grove.aabb();
		Some((grove, bounds))
	}
}

/// Authored horizontal reservations, seeded once per session before groves
/// grow. Affects both the visual population and the source of tree physics.
#[derive(Resource, Clone, Default)]
pub struct ForestClearings(pub Vec<Rect>);

/// The surface cells of ground `G` over a region, finest first. Groves place
/// plants only where a cell covers them.
pub struct GroundSurface<G: ForestGround> {
	cells: Vec<Arc<G::Surface>>,
	clearings: Option<Arc<ForestClearings>>,
}

impl<G: ForestGround> GroundSurface<G> {
	pub fn generate(cx: &mut GenerationContext, region: Aabb3d) -> Self {
		let cells = cx.get_or_generate_in_finest_first::<G::Surface>(region, G::footprint);
		Self { cells, clearings: cx.get::<ForestClearings>(Id::Universal) }
	}

	pub fn is_empty(&self) -> bool {
		self.cells.is_empty()
	}

	/// The union of the cells' footprints.
	pub fn footprint(&self) -> Option<Aabb3d> {
		union_aabb3_iter(self.cells.iter().map(|cell| G::footprint(cell)))
	}

	/// Surface height at `(x, z)`; `None` off the surface.
	pub fn height(&self, x: f32, z: f32) -> Option<f32> {
		self.cell_at(x, z).map(|cell| G::height_at(cell, x, z))
	}

	fn reserved(&self, p: Vec2) -> bool {
		self.clearings
			.as_ref()
			.is_some_and(|areas| areas.0.iter().any(|area| area.contains(p)))
	}
	fn column(&self, x: f32, z: f32) -> Option<(f32, bool)> {
		if self.reserved(Vec2::new(x, z)) {
			return None;
		}
		let cell = self.cell_at(x, z)?;
		if G::reserved_for_development(cell, Vec2::new(x, z)) {
			return None;
		}
		let bed = G::height_at(cell, x, z);
		Some((bed, G::submerged(cell, x, z, bed)))
	}

	fn cell_at(&self, x: f32, z: f32) -> Option<&G::Surface> {
		self.cells.iter().map(Arc::as_ref).find(|cell| {
			let bounds = G::footprint(cell);
			x >= bounds.min.x && x <= bounds.max.x && z >= bounds.min.z && z <= bounds.max.z
		})
	}
}

/// Steepness is a 1 m forward difference, as on the legacy ground sample; a
/// neighbor off the surface reads level.
impl<G: ForestGround> GroveWorldSample for GroundSurface<G> {
	fn height_at(&self, position: Vec3) -> f32 {
		self.height(position.x, position.z).unwrap_or(0.0)
	}

	fn steepness_at(&self, position: Vec3) -> f32 {
		const EPS: f32 = 1.0;
		let h = self.height_at(position);
		let hx = self.height(position.x + EPS, position.z).unwrap_or(h);
		let hz = self.height(position.x, position.z + EPS).unwrap_or(h);
		let (dx, dz) = ((hx - h) / EPS, (hz - h) / EPS);
		(dx * dx + dz * dz).sqrt()
	}

	fn allows_placement_at(&self, position: Vec3) -> bool {
		if self.reserved(position.xz()) {
			return false;
		}
		// Placement has just evaluated height_at on this same surface.
		self.cell_at(position.x, position.z).is_some_and(|cell| {
			!G::reserved_for_development(cell, position.xz())
				&& !G::submerged(cell, position.x, position.z, position.y)
		})
	}
}

/// A [`ChicoGrove`] grown on ground `G`'s surface, under the grove's id.
pub struct GrownGrove<G: ForestGround> {
	pub(crate) id: Id,
	// One realization per generated value, shared even when physics arrives first.
	plants: std::sync::OnceLock<Arc<[vegetation_groves::AuthoredGrovePlant]>>,
	pub layer: ForestLayer,
	pub tiles: Vec<ForestGroveTile>,
	population: Option<PopulationSource<G>>,
}

/// The cache holds source data only. GPU leases belong to the presenting host.
/// Keep the original terrain for exact legacy growth if admission later fails.
struct PopulationSource<G: ForestGround> {
	grove: Arc<ChicoGrove>,
	surface: GroundSurface<G>,
	patch: Option<GrassPatch>,
}

impl<G: ForestGround> hcsg::GenerationScheme for GrownGrove<G> {
	lod::hcsg_index_scale!(GROWN_SCALE);

	fn original_ids_for(cx: &mut GenerationContext, region: Aabb3d) -> Vec<OriginalId> {
		cx.original_ids_for::<ChicoGrove>(region)
	}

	/// `None` off the ground or where nothing grows.
	fn build_with_id(cx: &mut GenerationContext, id: Id) -> Option<(Self, Aabb3d)> {
		let (grove, extent) = cx.get_or_generate_stored::<ChicoGrove>(id)?;
		let surface = GroundSurface::<G>::generate(cx, extent);
		if surface.is_empty() {
			return None;
		}
		let layer = grove.layer;
		let (tiles, population) = if let Some(grass) =
			grove.grass.as_ref().filter(|_| GroveGpuVisuals::population_requested())
		{
			let patch = grass.patch(grove.extent, |p| surface.column(p.x, p.y));
			let tiles = grove.grow_wood(&surface);
			(tiles, Some(PopulationSource { grove, surface, patch }))
		} else {
			(grove.grow(&surface), None)
		};
		let grass_bounds =
			population.as_ref().and_then(|source| source.patch.as_ref()).and_then(|patch| {
				let b = patch.bounds(&GrassFieldSettings::default());
				(!b.is_empty()).then(|| Aabb3d::from_min_max(b.min, b.max))
			});
		let bounds = union_aabb3_iter(
			tiles
				.iter()
				.map(ForestGroveTile::scene_bounds)
				.chain(grass_bounds)
				.filter(|bounds| bounds.min.is_finite() && bounds.max.is_finite()),
		)?;
		let value = Self { id, layer, tiles, population, plants: Default::default() };
		if GroveGpuVisuals::admitted() {
			// Run the expensive generator on the HCSG worker.
			value.plants();
		}
		Some((value, bounds))
	}
}

impl<G: ForestGround> GrownGrove<G> {
	pub(crate) fn plants(&self) -> &Arc<[vegetation_groves::AuthoredGrovePlant]> {
		self.plants.get_or_init(|| {
			let _span = bevy::log::info_span!("grove grow skeletons").entered();
			crate::AuthoredGroveCatalog::grow(&self.tiles)
		})
	}

	fn hosts(&self) -> Vec<ChicoGroveHost> {
		if !GroveGpuVisuals::admitted() && self.population.is_none() {
			return ChicoGroveHost::legacy_tiles(&self.tiles, self.layer);
		}
		let Some(source) = &self.population else {
			return ChicoGroveHost::with_plants(&self.tiles, self.layer, self.plants().clone());
		};
		if !GroveGpuVisuals::population_admitted() {
			// A CPU-select device needs the authored sites. Preserve that
			// route even if generation preceded capability detection.
			return ChicoGroveHost::for_tiles(&source.grove.grow(&source.surface), self.layer);
		}
		if let Some(host) = ChicoGroveHost::for_population(
			&self.tiles,
			&source.grove,
			source.patch.as_ref(),
			self.plants().clone(),
		) {
			return vec![host];
		}
		ChicoGroveHost::legacy_tiles(&source.grove.grow(&source.surface), self.layer)
	}
}

/// One High-only GPU owner combines all admitted recipe contributions.
/// Active native roots use compact coverage while full detail is pending.
impl<G: ForestGround> LodScene for GrownGrove<G> {
	fn scene_lod_status(&self, _lod_ref: &LodRef) -> LodSceneStatus {
		LodSceneStatus::Unchanged
	}

	fn scene_with_level(&self, lod_ref: &LodRef, _level: LodSceneLevel) -> impl Scene + 'static {
		let hosts = self.hosts();
		let gpu = hosts.iter().any(|host| host.gpu_visuals().replaces_kits());
		debug_assert!(!gpu || hosts.len() == 1, "mixed GPU and legacy ownership");
		let owner = crate::tree_field::ownership::GroveOwner { id: self.id, gpu };
		(
			bsn! {~{owner}},
			scene_children(
				hosts
					.into_iter()
					.map(|host| Box::new(host.scene(lod_ref)) as Box<dyn Scene>)
					.collect(),
			),
		)
	}
}

/// Half-height of a grove neighborhood: every surface a grove grows on.
const GROVE_COLUMN_Y: f32 = 10_000.0;

/// The groves around the [`LodViewer`]: within [`GROVE_PRESENT_RADIUS_M`] of
/// its grove tile.
pub struct GroveNeighborhood;

impl GroveNeighborhood {
	fn around(viewer: Vec3, radius: f32) -> Aabb3d {
		let s = DEFAULT_FOREST_GROVE_TILE_XZ;
		let origin = -DEFAULT_FOREST_EXTENT_XZ * 0.5;
		let snap = |v: f32| origin + (((v - origin) / s).floor() + 0.5) * s;
		let center = Vec3::new(snap(viewer.x), 0.0, snap(viewer.z));
		Aabb3d::from_min_max(
			Vec3::new(center.x - radius, -GROVE_COLUMN_Y, center.z - radius),
			Vec3::new(center.x + radius, GROVE_COLUMN_Y, center.z + radius),
		)
	}
}

impl ViewerHcsgBounds for GroveNeighborhood {
	const CLASS: HcsgClass = HcsgClass::Near;

	fn regions_around(viewer: Vec3) -> Vec<Aabb3d> {
		vec![Self::around(viewer, GROVE_PRESENT_RADIUS_M)]
	}
}

const FOREST_SCALE: DVec3 =
	DVec3::new(DEFAULT_FOREST_EXTENT_XZ as f64, 1.0, DEFAULT_FOREST_EXTENT_XZ as f64);

/// Grove ids stack the four layers on Y.
const GROVE_SCALE: DVec3 =
	DVec3::new(DEFAULT_FOREST_GROVE_TILE_XZ as f64, 4.0, DEFAULT_FOREST_GROVE_TILE_XZ as f64);

const GROWN_SCALE: DVec3 =
	DVec3::new(DEFAULT_FOREST_GROVE_TILE_XZ as f64, 256.0, DEFAULT_FOREST_GROVE_TILE_XZ as f64);

/// Chico's root resource: the forest selection.
#[derive(SystemParam)]
pub struct ChicoRoots<'w> {
	selection: Res<'w, ForestSelection>,
	clearings: Option<Res<'w, ForestClearings>>,
}

impl ChicoRoots<'_> {
	/// Seeds Chico's forest selection root over ground `G`.
	pub fn seed<G: ForestGround>(&self, storage: &hcsg::HcsgStorage) {
		storage.seed(*self.selection, universal_bounds());
		if let Some(clearings) = &self.clearings {
			storage.seed((**clearings).clone(), universal_bounds());
		}
	}
}

/// Seeds [`ChicoRoots`] during an HCSG session restart.
pub fn seed_chico_hcsg_roots<G: ForestGround>(roots: ChicoRoots, storage: Res<hcsg::HcsgStorage>) {
	roots.seed::<G>(storage.as_ref());
}

/// Presents groves grown on ground `G` within channel `C`'s regions from the
/// shared storage.
pub struct ChicoPresentationPlugin<C, G>(PhantomData<fn() -> (C, G)>);

impl<C, G> Default for ChicoPresentationPlugin<C, G> {
	fn default() -> Self {
		Self(PhantomData)
	}
}

impl<C: Send + Sync + 'static, G: ForestGround> Plugin for ChicoPresentationPlugin<C, G> {
	fn build(&self, app: &mut App) {
		register_vegetation_view(app);
		app.init_resource::<ForestSelection>();
		register_session_seed(app, seed_chico_hcsg_roots::<G>);
		if !app.is_plugin_added::<ground_palette::GroundPalettePlugin>() {
			app.add_plugins(ground_palette::GroundPalettePlugin);
		}
		app.add_plugins(PresentationPlugin::<C, GrownGrove<G>>::default());
		if app.is_plugin_added::<vegetation_tree_field::TreeFieldPlugin>() {
			crate::grove_physics::install::<G>(app);
		}
	}
}

#[cfg(test)]
mod tests {
	use std::collections::{BTreeMap, BTreeSet};
	use std::time::Duration;

	use bevy::ecs::entity_disabling::Disabled;
	use bevy::scene::ScenePlugin;
	use bevy::state::app::StatesPlugin;
	use durham::{
		fine_patch_cell_layout, mesh_assets, playable_world_cell_layout, Durham, DurhamWindow,
		TerrainConfig, TerrainCoverage, TerrainMeshAssets, TerrainMeshLodBand, TerrainStampConfigs,
		WaterMeshAssets, WaterPresentationPlugin, WatershedConfigs, WORLD_FINE_HALF_EXTENT_CELLS,
	};
	use lod::gen::Version;
	use lod::hcsg::{
		settle_presentation, GenerationScheme, HcsgClass, HcsgNode, HcsgRestartRequest,
		RetiredHost, SettlePresentation, ViewerHcsgBounds,
	};
	use lod::lod_ref::LodNodePose;
	use lod::LodViewer;
	use richmond::BuiltPresentationPlugin;
	use richmond::{AuthoredDevelopments, DevelopmentConfig, DevelopmentSites, PaddedTerrain};
	use terrain_layer_model::OnTerrain;
	use urbanization_cells::UrbanizationSelection;

	use super::*;
	use crate::{
		CanopyBumpOut, LayeringKind, MediumCanopyBumpOut, BUMP_OUT_CELL_XZ, MEDIUM_BUMP_OUT_CELL_XZ,
	};

	type Ground = OnTerrain<Durham>;
	type Urban = Urbanization<Richmond<Ground>>;

	const IDLE: Duration = Duration::from_secs(300);

	/// The 2×2 fine patch's footprint.
	const PATCH: f32 = 160.0;

	fn select(app: &mut App, layering: LayeringKind) {
		app.insert_resource(ForestSelection {
			layering: Some(layering),
			..ForestSelection::default()
		})
		.world_mut()
		.resource_mut::<HcsgRestartRequest>()
		.request();
	}

	/// Groves on a 2×2 fine patch at the origin, viewed from `at`.
	fn app(at: Vec3) -> (App, std::sync::MutexGuard<'static, ()>) {
		let lock = crate::GroveGpuVisuals::lock_admission();
		crate::GroveGpuVisuals::admit(false);
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, StatesPlugin))
			.add_plugins((AssetPlugin::default(), ScenePlugin))
			.init_asset::<Mesh>()
			.init_asset::<StandardMaterial>()
			.init_asset::<bevy::world_serialization::WorldAsset>()
			.insert_resource(fine_patch_cell_layout(1, IVec2::new(-1, -1)))
			.insert_resource(TerrainStampConfigs::from_world_seed(1))
			.insert_resource(WatershedConfigs::default().with_seed(1))
			.insert_resource(TerrainMeshAssets {
				config: TerrainConfig::new(1),
				material: Handle::default(),
				lod_bands: vec![TerrainMeshLodBand { max_radius_cells: 1, res_2: 2 }],
				outer_add_walls: false,
				fine_grid_max_radius: Some(1),
				macro_seam_half_extents: Vec::new(),
				macro_cell_min_size: None,
				macro_res_2: None,
			})
			.insert_resource(WaterMeshAssets { material: Handle::default() })
			.insert_resource(DevelopmentConfig {
				sites: DevelopmentSites::Authored,
				..DevelopmentConfig::default()
			})
			.init_resource::<AuthoredDevelopments>()
			.init_resource::<UrbanizationSelection>()
			.insert_resource(HcsgRestartRequest::queued())
			.add_plugins((
				hcsg::HcsgBoundsPlugin::<GroveNeighborhood>::default(),
				hcsg::HcsgBoundsPlugin::<BumpOutRing<CanopyBumpOut>>::default(),
				WaterPresentationPlugin::<DurhamWindow>::default(),
				BuiltPresentationPlugin::<GroveNeighborhood, Ground>::default(),
			))
			.add_plugins(ChicoPresentationPlugin::<GroveNeighborhood, Urban>::default())
			.add_plugins(BumpOutPresentationPlugin::<
				BumpOutRing<CanopyBumpOut>,
				CanopyBumpOut,
				Urban,
			>::default());
		select(&mut app, LayeringKind::LushJungle);
		durham::register_durham_hcsg_session(&mut app);
		app.finish();
		app.cleanup();
		let at = Transform::from_translation(at);
		app.world_mut()
			.spawn((LodViewer, at, LodNodePose { previous: at, current: at }));
		(app, lock)
	}

	fn settle(app: &mut App) -> anyhow::Result<()> {
		settle_presentation(app, SettlePresentation::layer_integration(IDLE)).map_err(Into::into)
	}

	// Under contention the worker can idle before all four covered tiles
	// reach presentation. Wait for the actual fixture before inspecting it.
	fn settle_origin(app: &mut App, layering: LayeringKind) -> anyhow::Result<()> {
		settle(app)?;
		let expected = selected_layers(layering);
		SettlePresentation::layer_integration(IDLE).wait_until(app, 64, |app| {
			covered_layers(app).is_ok_and(|tiles| {
				tiles.len() == 4 && tiles.values().all(|layers| layers == &expected)
			})
		})?;
		Ok(())
	}

	fn wait_for_grove_state(
		app: &mut App,
		ready: impl FnMut(&mut App) -> bool,
	) -> anyhow::Result<()> {
		SettlePresentation::layer_integration(IDLE).wait_until(app, 200, ready)?;
		Ok(())
	}

	fn nested_hosts(app: &mut App) -> usize {
		app.world_mut()
			.query_filtered::<(), (With<ChicoGroveHost>, Allow<Disabled>)>()
			.iter(app.world())
			.count()
	}

	fn grown(app: &mut App) -> Vec<HcsgNode<GrownGrove<Urban>>> {
		let mut hosts: Vec<_> = app
			.world_mut()
			.query_filtered::<&HcsgNode<GrownGrove<Urban>>, Without<RetiredHost>>()
			.iter(app.world())
			.cloned()
			.collect();
		hosts.sort_by_key(|node| node.id);
		hosts
	}

	fn versions(app: &mut App) -> Vec<(Id, Version)> {
		grown(app).iter().map(|node| (node.id, node.version)).collect()
	}

	fn within_patch(tile: GroveExtent) -> bool {
		tile.min().x >= -PATCH
			&& tile.max().x <= PATCH
			&& tile.min().z >= -PATCH
			&& tile.max().z <= PATCH
	}

	/// The layers grown on each tile the patch wholly covers.
	fn covered_layers(app: &mut App) -> anyhow::Result<BTreeMap<Id, BTreeSet<u8>>> {
		let mut tiles = BTreeMap::<Id, BTreeSet<u8>>::new();
		for node in grown(app) {
			let (tile, layer) =
				grove_from_id(node.id).ok_or_else(|| anyhow::anyhow!("grove id"))?;
			if within_patch(tile) {
				let key = grove_id(tile, ForestLayer::Tufts);
				tiles.entry(key).or_default().insert(layer.id_y() as u8);
			}
		}
		Ok(tiles)
	}

	fn selected_layers(layering: LayeringKind) -> BTreeSet<u8> {
		let layers = layering.layering().typical_layers();
		ForestLayer::ALL
			.into_iter()
			.filter(|layer| layer.kind(layers).is_some())
			.map(|layer| layer.id_y() as u8)
			.collect()
	}

	#[test]
	fn the_neighborhood_grows_the_selected_layers_on_the_ground() -> anyhow::Result<()> {
		let (mut app, _lock) = app(Vec3::ZERO);
		settle_origin(&mut app, LayeringKind::LushJungle)?;

		let expected_layers = selected_layers(LayeringKind::LushJungle);
		wait_for_grove_state(&mut app, |app| {
			let covered = covered_layers(app).is_ok_and(|covered| {
				covered.len() == 4 && covered.values().all(|layers| *layers == expected_layers)
			});
			covered && grown_tiles_are_nested(app)
		})?;

		let hosts = grown(&mut app);
		assert!(!hosts.is_empty(), "the patch grows groves");
		for node in &hosts {
			let (tile, _) = grove_from_id(node.id).ok_or_else(|| anyhow::anyhow!("grove id"))?;
			assert!(
				tile.min().x < PATCH
					&& tile.max().x > -PATCH
					&& tile.min().z < PATCH
					&& tile.max().z > -PATCH,
				"{tile:?} grew off the ground"
			);
		}

		let covered = covered_layers(&mut app)?;
		assert_eq!(covered.len(), 4, "every tile the patch covers grows");
		for layers in covered.values() {
			assert_eq!(*layers, expected_layers);
		}

		let tiles: usize = hosts.iter().map(|node| node.value.tiles.len()).sum();
		assert_eq!(nested_hosts(&mut app), tiles, "one nested host per grown tile");
		Ok(())
	}

	#[test]
	fn groves_stand_on_the_surface() -> anyhow::Result<()> {
		let (mut app, _lock) = app(Vec3::ZERO);
		settle_origin(&mut app, LayeringKind::LushJungle)?;

		let storage = app.world().resource::<hcsg::HcsgStorage>().clone();
		let mut checked = 0;
		for node in grown(&mut app) {
			let mut cx = GenerationContext::new(&storage);
			let (tile, _) = grove_from_id(node.id).ok_or_else(|| anyhow::anyhow!("grove id"))?;
			let region = Aabb3d::from_min_max(tile.min(), tile.max());
			let surface = GroundSurface::<Urban>::generate(&mut cx, region);
			for grown in &node.value.tiles {
				let ForestGroveTile::PalmShade(grove) = grown else {
					continue;
				};
				for plant in grove.plants.iter() {
					let at = plant.placement.translation;
					let ground = surface
						.height(at.x, at.z)
						.ok_or_else(|| anyhow::anyhow!("{at} grew off the ground"))?;
					assert!((at.y - ground).abs() < 0.5, "{at} stands off the ground at {ground}");
					checked += 1;
				}
			}
		}
		assert!(checked > 0, "the jungle upper canopy grows palms");
		Ok(())
	}

	fn grown_tiles_are_nested(app: &mut App) -> bool {
		let tiles: usize = grown(app).iter().map(|node| node.value.tiles.len()).sum();
		tiles > 0 && nested_hosts(app) >= tiles
	}

	fn stick_compounds(app: &mut App) -> usize {
		app.world_mut()
			.query::<&crate::stick_physics::StickPhysicsCompound>()
			.iter(app.world())
			.count()
	}

	fn cheap_ball_canopies(app: &mut App) -> (usize, usize) {
		let mut high_canopy = 0;
		let mut thinned_canopy = 0;
		for merge in app.world_mut().query::<&scene_ref::MultiSceneMergeRoot>().iter(app.world()) {
			let Some(path) = merge.0.parts.first().map(|part| part.scene.path.as_str()) else {
				continue;
			};
			if !path.contains("cheap_ball") {
				continue;
			}
			if path.contains("high_res") {
				high_canopy += 1;
			} else {
				thinned_canopy += 1;
			}
		}
		(high_canopy, thinned_canopy)
	}

	/// Grove High is hundreds of metres; plant High is ~10× tree radius. Fulfill
	/// at the tile High edge must still pose High canopy kits — colliders already
	/// stamp High IR from the ancestor grove band.
	#[test]
	fn high_band_trees_present_full_canopy() -> anyhow::Result<()> {
		let at = Vec3::new(280.0, 20.0, 0.0);
		let (mut app, _lock) = app(at);
		settle(&mut app)?;
		wait_for_grove_state(&mut app, |app| {
			grown_tiles_are_nested(app)
				&& stick_compounds(app) > 0
				&& cheap_ball_canopies(app).0 > 0
		})?;

		assert!(nested_hosts(&mut app) > 0, "the patch presents grove hosts");
		assert!(stick_compounds(&mut app) > 0, "High/Medium groves still stamp stick colliders");
		let (high_canopy, thinned_canopy) = cheap_ball_canopies(&mut app);
		assert!(
			high_canopy > 0,
			"High-band trees should pose High cheap-ball canopy kits; got {high_canopy} high / {thinned_canopy} thinned"
		);
		Ok(())
	}

	#[test]
	fn leaving_the_neighborhood_retires_its_hosts() -> anyhow::Result<()> {
		let (mut app, _lock) = app(Vec3::ZERO);
		settle(&mut app)?;
		wait_for_grove_state(&mut app, |app| !grown(app).is_empty())?;
		assert!(!grown(&mut app).is_empty());

		let away = Transform::from_xyz(5_000.0, 0.0, 5_000.0);
		let mut viewers = app.world_mut().query_filtered::<&mut Transform, With<LodViewer>>();
		*viewers.single_mut(app.world_mut())? = away;
		settle(&mut app)?;
		wait_for_grove_state(&mut app, |app| grown(app).is_empty())?;
		assert!(grown(&mut app).is_empty());
		Ok(())
	}

	#[test]
	fn a_restart_reselects_every_grove() -> anyhow::Result<()> {
		let (mut app, _lock) = app(Vec3::ZERO);
		settle_origin(&mut app, LayeringKind::LushJungle)?;
		let before: BTreeMap<Id, Version> = versions(&mut app).into_iter().collect();

		select(&mut app, LayeringKind::Meadowland);
		settle_origin(&mut app, LayeringKind::Meadowland)?;

		for layers in covered_layers(&mut app)?.values() {
			assert_eq!(*layers, selected_layers(LayeringKind::Meadowland));
		}
		for (id, version) in versions(&mut app) {
			if let Some(old) = before.get(&id) {
				assert!(version > *old, "{id:?} still shows the previous session");
			}
		}
		Ok(())
	}

	type Fine = BumpedOut<CanopyBumpOut, Urban>;

	/// Beyond the grove hole, east of the patch.
	const BEYOND: Vec3 = Vec3::new(1_500.0, 0.0, 0.0);

	fn bumped_out(app: &mut App) -> Vec<HcsgNode<Fine>> {
		app.world_mut().query::<&HcsgNode<Fine>>().iter(app.world()).cloned().collect()
	}

	/// Shown bump-outs whose surface mesh has resolved.
	fn shown_bump_outs(app: &mut App) -> usize {
		app.world_mut()
			.query_filtered::<(), (With<vegetation_bumpout::BumpOut>, With<terrain_chunk_ref::TerrainChunkRefResolved>)>()
			.iter(app.world())
			.count()
	}

	fn update_until(app: &mut App, done: impl Fn(&mut App) -> bool) {
		for _ in 0..200 {
			if done(app) {
				return;
			}
			app.update();
		}
	}

	fn move_viewer(app: &mut App, to: Vec3) -> anyhow::Result<()> {
		let mut viewers = app.world_mut().query_filtered::<&mut Transform, With<LodViewer>>();
		*viewers.single_mut(app.world_mut())? = Transform::from_translation(to);
		Ok(())
	}

	#[test]
	fn bump_outs_beyond_the_groves_displace_the_surface_mesh() -> anyhow::Result<()> {
		let (mut app, _lock) = app(BEYOND);
		settle(&mut app)?;
		wait_for_grove_state(&mut app, |app| bumped_out(app).len() >= 4)?;

		let nodes = bumped_out(&mut app);
		assert_eq!(nodes.len(), 4, "one bump-out per fine cell on the patch");
		let storage = app.world().resource::<hcsg::HcsgStorage>().clone();
		for node in &nodes {
			let mut cx = GenerationContext::new(&storage);
			let cell = node.value.cell;
			let surface = Urban::best_surface_at(&mut cx, cell, |_| true)
				.ok_or_else(|| anyhow::anyhow!("{cell:?} lies on no surface cell"))?;
			let footprint = Urban::footprint(&surface);
			assert_eq!(footprint.min.xz(), cell.min.xz());
			assert_eq!(footprint.max.xz(), cell.max.xz());
			assert_eq!(node.value.terrain.key(), Urban::chunk_ref(&surface).key());
		}

		update_until(&mut app, |app| shown_bump_outs(app) >= 4);
		assert_eq!(shown_bump_outs(&mut app), 4, "every bump-out resolves its surface");
		Ok(())
	}

	#[test]
	fn the_grove_hole_hides_bump_outs() -> anyhow::Result<()> {
		let (mut app, _lock) = app(Vec3::ZERO);
		settle(&mut app)?;
		wait_for_grove_state(&mut app, |app| bumped_out(app).len() >= 4)?;
		assert_eq!(bumped_out(&mut app).len(), 4, "the hole keeps its bump-outs warm");
		assert_eq!(shown_bump_outs(&mut app), 0);

		move_viewer(&mut app, BEYOND)?;
		settle(&mut app)?;
		update_until(&mut app, |app| shown_bump_outs(app) >= 4);
		assert_eq!(shown_bump_outs(&mut app), 4);

		move_viewer(&mut app, Vec3::ZERO)?;
		settle(&mut app)?;
		update_until(&mut app, |app| shown_bump_outs(app) == 0);
		assert_eq!(shown_bump_outs(&mut app), 0);
		Ok(())
	}

	type Medium = BumpedOut<MediumCanopyBumpOut, Urban>;

	/// One 320 m far-ring cell, 1.6–1.92 km east of the origin.
	fn far_grid_cell() -> Aabb3d {
		MediumCanopyBumpOut::cell_bounds(5, 0)
	}

	/// Discover only [`far_grid_cell`] so the worker generates one far bump-out.
	struct FarRingBumpOutProbe;

	impl ViewerHcsgBounds for FarRingBumpOutProbe {
		const CLASS: HcsgClass = HcsgClass::Near;

		fn regions_around(_viewer: Vec3) -> Vec<Aabb3d> {
			let cell = far_grid_cell();
			vec![Aabb3d::from_min_max(
				Vec3::new(cell.min.x + 1.0, -10.0, cell.min.z + 1.0),
				Vec3::new(cell.max.x - 1.0, 10.0, cell.max.z - 1.0),
			)]
		}
	}

	fn seed_playable_bump_out_storage() -> HcsgStorage {
		let storage = HcsgStorage::default();
		storage.seed(playable_world_cell_layout(), universal_bounds());
		storage.seed(TerrainStampConfigs::from_world_seed(42), universal_bounds());
		storage.seed(WatershedConfigs::default().with_seed(42), universal_bounds());
		storage.seed(
			mesh_assets(
				TerrainConfig::new(42),
				Handle::default(),
				TerrainCoverage::PlayableWorld,
				WORLD_FINE_HALF_EXTENT_CELLS,
			),
			universal_bounds(),
		);
		storage.seed(
			ForestSelection {
				layering: Some(LayeringKind::LushJungle),
				..ForestSelection::default()
			},
			universal_bounds(),
		);
		storage
	}

	fn playable_far_bump_out_app(at: Vec3) -> App {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, StatesPlugin))
			.add_plugins((AssetPlugin::default(), ScenePlugin))
			.init_asset::<Mesh>()
			.init_asset::<StandardMaterial>()
			.init_asset::<bevy::world_serialization::WorldAsset>()
			.insert_resource(playable_world_cell_layout())
			.insert_resource(TerrainStampConfigs::from_world_seed(1))
			.insert_resource(WatershedConfigs::default().with_seed(1))
			.insert_resource(mesh_assets(
				TerrainConfig::new(1),
				Handle::default(),
				TerrainCoverage::PlayableWorld,
				WORLD_FINE_HALF_EXTENT_CELLS,
			))
			.insert_resource(WaterMeshAssets { material: Handle::default() })
			.insert_resource(DevelopmentConfig {
				sites: DevelopmentSites::Authored,
				..DevelopmentConfig::default()
			})
			.init_resource::<AuthoredDevelopments>()
			.init_resource::<UrbanizationSelection>()
			.insert_resource(HcsgRestartRequest::queued());
		register_vegetation_view(&mut app);
		register_session_seed(&mut app, seed_chico_hcsg_roots::<Urban>);
		app.add_plugins((
			hcsg::HcsgBoundsPlugin::<FarRingBumpOutProbe>::default(),
			BumpOutPresentationPlugin::<FarRingBumpOutProbe, MediumCanopyBumpOut, Urban>::default(),
		));
		select(&mut app, LayeringKind::LushJungle);
		durham::register_durham_hcsg_session(&mut app);
		app.finish();
		app.cleanup();
		let at = Transform::from_translation(at);
		app.world_mut()
			.spawn((LodViewer, at, LodNodePose { previous: at, current: at }));
		app
	}

	fn medium_bumped_out(app: &mut App) -> Vec<HcsgNode<Medium>> {
		app.world_mut()
			.query::<&HcsgNode<Medium>>()
			.iter(app.world())
			.cloned()
			.collect()
	}

	/// Finest-lattice `original_ids_for` never yields the 320 m far cell.
	#[test]
	fn finest_lattice_discovery_misses_far_grid_surfaces() -> anyhow::Result<()> {
		let storage = seed_playable_bump_out_storage();
		let mut cx = GenerationContext::new(&storage);
		let cell = far_grid_cell();
		let finest = cx.original_ids_for::<PaddedTerrain<Ground>>(cell);
		let covering = Urban::surface_ids_for(&mut cx, cell);
		let width_of = |id: Id| id.origin_cell_bounds().map(|bounds| bounds.max.x - bounds.min.x);
		assert!(
			finest.iter().all(|OriginalId(id)| {
				width_of(*id).is_some_and(|width| (width - BUMP_OUT_CELL_XZ).abs() < 1e-2)
			}),
			"Terrain origin_ids stay on the near lattice"
		);
		assert!(
			covering.iter().any(|OriginalId(id)| {
				width_of(*id).is_some_and(|width| (width - MEDIUM_BUMP_OUT_CELL_XZ).abs() < 1e-2)
			}),
			"surface_ids_for must include the 320 m far cell"
		);
		Ok(())
	}

	#[test]
	fn far_grid_bump_outs_generate_on_320m_surfaces() -> anyhow::Result<()> {
		let storage = seed_playable_bump_out_storage();
		let mut cx = GenerationContext::new(&storage);
		let cell = far_grid_cell();
		let id = Id::from_cell(cell);
		let (built, bounds) = Medium::build_with_id(&mut cx, id)
			.ok_or_else(|| anyhow::anyhow!("far-grid bump-out at {cell:?}"))?;
		assert_eq!(built.cell.min.xz(), cell.min.xz());
		assert_eq!(built.cell.max.xz(), cell.max.xz());
		assert!(
			(bounds.max.x - bounds.min.x - MEDIUM_BUMP_OUT_CELL_XZ).abs() < 1e-2,
			"attached surface must be the 320 m far cell, got width {}",
			bounds.max.x - bounds.min.x
		);
		Ok(())
	}

	#[test]
	fn far_ring_bump_outs_are_presented_at_far_ring_distance() -> anyhow::Result<()> {
		let mut app = playable_far_bump_out_app(Vec3::ZERO);
		settle(&mut app)?;
		wait_for_grove_state(&mut app, |app| medium_bumped_out(app).len() >= 1)?;

		let nodes = medium_bumped_out(&mut app);
		assert_eq!(nodes.len(), 1, "the far-ring probe presents its 320 m bump-out");
		update_until(&mut app, |app| shown_bump_outs(app) >= 1);
		assert_eq!(shown_bump_outs(&mut app), 1, "the far-ring bump-out shows at 1.76 km");
		Ok(())
	}

	use lod::gen::OriginalId;
	use lod::hcsg::{universal_bounds, GenerationContext, HcsgStorage};

	use super::{
		forest_of, forest_with_neighbors, push_grove_ids_for_tile, ChicoGrove, ForestSelection,
		GroveNeighborhood, GROVE_PRESENT_RADIUS_M,
	};

	/// Per-tile `forest_with_neighbors` (pre-optimization discovery).
	fn naive_grove_original_ids_for(cx: &mut GenerationContext, region: Aabb3d) -> Vec<OriginalId> {
		let mut ids = Vec::new();
		for tile in ForestExtent::grove_tiles_overlapping(region) {
			let Some((forest, neighbors)) = forest_with_neighbors(cx, forest_of(tile)) else {
				continue;
			};
			push_grove_ids_for_tile(&mut ids, tile, &forest, &neighbors);
		}
		ids
	}

	#[test]
	fn grove_neighborhood_streams_origin_tile_out_beyond_present_radius() {
		let origin = Vec3::new(50.0, 0.0, 50.0);
		let far = Vec3::new(50.0, 0.0, GROVE_PRESENT_RADIUS_M + 500.0);
		let near_region = GroveNeighborhood::around(origin, GROVE_PRESENT_RADIUS_M);
		let far_region = GroveNeighborhood::around(far, GROVE_PRESENT_RADIUS_M);
		assert!(origin.x >= near_region.min.x && origin.x <= near_region.max.x);
		assert!(origin.z >= near_region.min.z && origin.z <= near_region.max.z);
		assert!(origin.z < far_region.min.z || origin.z > far_region.max.z);
	}

	#[test]
	fn diagonal_only_grass_discovers_just_the_corner_without_resident_groves() -> anyhow::Result<()>
	{
		let storage = HcsgStorage::default();
		storage.seed(ForestSelection::default(), universal_bounds());
		for (x, z) in ForestExtent::cell_ring((0, 0), 1) {
			let extent = ForestExtent::from_cell_index(x, z);
			let layers = SelectedLayers {
				layering: LayeringKind::SunsBarren,
				tufts: ((x, z) == (1, -1)).then_some(ForestGroveKind::WildGrass),
				understory: None,
				lower_canopy: None,
				upper_canopy: None,
			};
			storage.publish(extent.id(), Arc::new(ChicoForest { extent, layers }), extent.aabb());
		}
		let mut cx = GenerationContext::new(&storage);
		let forest = ForestExtent::default_cell();
		let tile = GroveExtent::new(Vec3::new(700.0, 0.0, -800.0), Vec3::new(800.0, 1.0, -700.0));
		let id = grove_id(tile, ForestLayer::Tufts);
		let ids = cx.original_ids_for::<ChicoGrove>(forest.aabb());
		assert_eq!(ids, vec![OriginalId(id)]);
		let (_, sources) =
			forest_with_neighbors(&mut cx, forest).ok_or_else(|| anyhow::anyhow!("forest"))?;
		let mut expected = [None; 9];
		expected[2] = Some(ForestGroveKind::WildGrass);
		assert_eq!(sources.kinds(tile, ForestLayer::Tufts), expected);
		let grove =
			cx.get_or_generate::<ChicoGrove>(id).ok_or_else(|| anyhow::anyhow!("corner"))?;
		assert!(grove.grow_wood(&crate::grove::forest_world_sample()).is_empty());
		assert!(grove
			.grass
			.as_ref()
			.and_then(|grass| grass.patch(tile, |_| Some((0.0, false))))
			.is_some());
		Ok(())
	}

	#[test]
	fn grove_discovery_matches_per_tile_forest_lookup() {
		let region = GroveNeighborhood::around(Vec3::ZERO, GROVE_PRESENT_RADIUS_M);
		let selection = ForestSelection {
			layering: Some(LayeringKind::LushJungle),
			..ForestSelection::default()
		};
		let storage = HcsgStorage::default();
		storage.seed(selection, universal_bounds());
		let mut naive_cx = GenerationContext::new(&storage);
		let mut grouped_cx = GenerationContext::new(&storage);
		let mut naive = naive_grove_original_ids_for(&mut naive_cx, region);
		let mut grouped = grouped_cx.original_ids_for::<ChicoGrove>(region);
		naive.sort();
		grouped.sort();
		naive.dedup();
		grouped.dedup();
		assert_eq!(naive, grouped);
		assert!(!grouped.is_empty());
	}

	/// `cargo test -p chico chico_grove_discovery_microbench --release -- --ignored --nocapture`
	#[test]
	#[ignore]
	fn chico_grove_discovery_microbench() {
		use std::time::Instant;

		let region = GroveNeighborhood::around(Vec3::ZERO, GROVE_PRESENT_RADIUS_M);
		let selection = ForestSelection {
			layering: Some(LayeringKind::LushJungle),
			..ForestSelection::default()
		};
		let runs = 30;

		let bench = |naive: bool| -> std::time::Duration {
			let start = Instant::now();
			for _ in 0..runs {
				let storage = HcsgStorage::default();
				storage.seed(selection, universal_bounds());
				let mut cx = GenerationContext::new(&storage);
				if naive {
					naive_grove_original_ids_for(&mut cx, region);
				} else {
					cx.original_ids_for::<ChicoGrove>(region);
				}
			}
			start.elapsed()
		};

		let naive = bench(true);
		let grouped = bench(false);
		let naive_ms = naive.as_secs_f64() * 1000.0 / runs as f64;
		let grouped_ms = grouped.as_secs_f64() * 1000.0 / runs as f64;
		eprintln!(
			"chico_grove_discovery_microbench (GroveNeighborhood, cold storage, seed=LushJungle): \
			 naive={naive_ms:.2} ms/discover grouped={grouped_ms:.2} ms/discover \
			 ({:.2}×)",
			naive_ms / grouped_ms
		);
		assert!(grouped < naive, "grouped discovery should beat per-tile forest lookups");
	}
}
