//! Standalone canopy demos displace the shared terrain mesh. Playable
//! streams sample the same ground but present only GPU-grown stands.
//! [`BumpOutRing`] re-levels each band as the viewer moves.

use std::marker::PhantomData;
use std::ops::RangeInclusive;
use std::sync::Arc;

use bevy::math::DVec3;
use bevy::prelude::*;
use bevy::shape::Aabb3d;
use durham::{TerrainCellLayout, TerrainCellRing, TerrainStream};
use lod::gen::{Id, OriginalId};
use lod::hcsg::{
	self, GenerationContext, HcsgClass, HcsgNode, PresentationPlugin, ViewerHcsgBounds,
};
use lod::lod_ref::LodRef;
use lod::scene::{LodRefreshRegions, LodRefreshRegionsStatus};
use lod::scene::{LodScene, LodSceneLevel, LodSceneStatus};
use lod::{LodSceneRefreshRegionPlugin, LodViewer};
use lod_gimme::GimmeLodSceneRefreshPlugin;
use terrain_chunk_ref::{TerrainChunkRef, TerrainChunkRefPlugin};
use vegetation_bumpout::{
	BumpOut, BumpOutPlugin, StandPatch, RASTER_BITE_SIZE, RASTER_BITE_SIZE_DEVIATION,
};
use vegetation_components::scene_children;

use super::{ForestGround, GROVE_COLUMN_Y};
use crate::bump_out::{
	bump_out_cell_bounds, bump_out_cells_overlapping, bump_out_chebyshev_xz, CanopyBumpOut,
	MediumCanopyBumpOut, BUMP_OUT_CELL_XZ, BUMP_OUT_INNER_RADIUS_M, BUMP_OUT_OUTER_RADIUS_M,
	MEDIUM_BUMP_OUT_ANCHOR_STEP_M, MEDIUM_BUMP_OUT_CELL_XZ, MEDIUM_BUMP_OUT_INNER_RADIUS_M,
	MEDIUM_BUMP_OUT_OUTER_RADIUS_M,
};
use crate::bump_out::{bump_out_from_cell, bump_out_noise};
use crate::material::VegetationOnTerrainMaterialRefPlugin;
use crate::{BumpOutSelectionSample, ForestSelection, GROVE_PRESENT_RADIUS_M};

/// One canopy proxy grid: [`CanopyBumpOut`] on 160 m cells, or
/// [`MediumCanopyBumpOut`] on the 320 m terrain grid.
pub trait CanopyProxy: Send + Sync + 'static {
	/// Playable stands follow the corresponding terrain lattice exactly.
	const STREAM: Option<TerrainCellRing> = None;
	const CLASS: HcsgClass = HcsgClass::Near;

	/// Spatial index scale for [`BumpedOut`] cells of this proxy.
	const INDEX_SCALE: DVec3;

	/// Chebyshev distances from the viewer to a cell's center at which the
	/// cell shows.
	const BAND: RangeInclusive<f32>;

	/// Step the viewer snaps to for the proxy's neighborhood.
	const STEP: f32;

	fn cells_overlapping(region: Aabb3d) -> Vec<Aabb3d>;

	fn select(selection: ForestSelection, cell: Aabb3d) -> Option<CanopyBumpOut>;

	/// Whether a surface cell `width` wide carries this proxy.
	fn carried_by(width: f32) -> bool;
}

impl CanopyProxy for CanopyBumpOut {
	const INDEX_SCALE: DVec3 = DVec3::new(BUMP_OUT_CELL_XZ as f64, 1.0, BUMP_OUT_CELL_XZ as f64);
	const BAND: RangeInclusive<f32> = BUMP_OUT_INNER_RADIUS_M..=BUMP_OUT_OUTER_RADIUS_M;
	const STEP: f32 = BUMP_OUT_CELL_XZ;

	fn cells_overlapping(region: Aabb3d) -> Vec<Aabb3d> {
		bump_out_cells_overlapping(region)
			.map(|(ix, iz)| bump_out_cell_bounds(ix, iz))
			.collect()
	}

	fn select(selection: ForestSelection, cell: Aabb3d) -> Option<CanopyBumpOut> {
		CanopyBumpOut::select(selection, cell)
	}

	/// Fine bump-outs take a surface cell of any size.
	fn carried_by(_width: f32) -> bool {
		true
	}
}

impl CanopyProxy for MediumCanopyBumpOut {
	const INDEX_SCALE: DVec3 =
		DVec3::new(MEDIUM_BUMP_OUT_CELL_XZ as f64, 1.0, MEDIUM_BUMP_OUT_CELL_XZ as f64);
	const BAND: RangeInclusive<f32> =
		MEDIUM_BUMP_OUT_INNER_RADIUS_M..=MEDIUM_BUMP_OUT_OUTER_RADIUS_M;
	const STEP: f32 = MEDIUM_BUMP_OUT_ANCHOR_STEP_M;

	fn cells_overlapping(region: Aabb3d) -> Vec<Aabb3d> {
		MediumCanopyBumpOut::cells_overlapping(region)
			.map(|(ix, iz)| MediumCanopyBumpOut::cell_bounds(ix, iz))
			.collect()
	}

	fn select(selection: ForestSelection, cell: Aabb3d) -> Option<CanopyBumpOut> {
		MediumCanopyBumpOut::select(selection, cell).map(|medium| medium.0)
	}

	fn carried_by(width: f32) -> bool {
		(width - MEDIUM_BUMP_OUT_CELL_XZ).abs() <= 1e-2
	}
}

// Terrain overlaps adjacent meshes for seam coverage. Canopy instead
// partitions the horizon at each finer ring's outer edge. The near mesh
// can itself be distant in 3D on cliffs, so let its vertices do the fade.
impl<R: TerrainStream> CanopyProxy for R {
	const STREAM: Option<TerrainCellRing> = Some(TerrainCellRing {
		high_inner_radius: if R::RING.high_inner_radius == 0.0 {
			0.0
		} else {
			R::RING.high_inner_radius + R::RING.anchor_step
		},
		..R::RING
	});
	const CLASS: HcsgClass =
		if R::RING.high_inner_radius == 0.0 { HcsgClass::Far } else { HcsgClass::Background };
	const INDEX_SCALE: DVec3 = DVec3::new(
		R::RING.cell_size as f64,
		durham::terrain::index::DURHAM_INDEX_SCALE.y,
		R::RING.cell_size as f64,
	);
	const BAND: RangeInclusive<f32> = R::RING.high_inner_radius..=R::RING.high_outer_radius;
	const STEP: f32 = R::RING.anchor_step;

	fn cells_overlapping(region: Aabb3d) -> Vec<Aabb3d> {
		R::RING
			.cell_ids(region, 1.0)
			.into_iter()
			.filter_map(|id| id.0.origin_cell_bounds())
			.collect()
	}

	fn select(selection: ForestSelection, bounds: Aabb3d) -> Option<CanopyBumpOut> {
		let samples = crate::blend_selection_neighborhood(selection, bounds)
			.map(BumpOutSelectionSample::stand_sample);
		let cell = CanopyBumpOut { bounds, samples };
		cell.samples.iter().any(|s| s.stand_species() != 0).then_some(cell)
	}

	fn carried_by(width: f32) -> bool {
		(width - R::RING.cell_size).abs() < 0.01
	}
}

// Palette indices double as crown shapes in stand_vertex. Zero marks a
// treeless sample, leaving its color slot available to orchard blossoms.
const STAND_PALETTE: [&str; 8] = [
	"pale_blossom",
	"broadleaf_green",
	"cold_green",
	"fresh_green",
	"deep_teal",
	"palm_green",
	"dry_yellow_green",
	"emerald_green",
];

// Family 8 shares the broadleaf base, with a stable per-site accent
// selected from the same palette as the close Storytellers grove.
const STORYBOOK: usize = 8;
const STORY_ACCENTS: [&str; 6] =
	["rose_leaf", "gold_leaf", "copper_leaf", "violet_leaf", "blue_leaf", "cyan_leaf"];

// StandPatch writes the ground heights and water mask into scalar rows
// 2 through 7. Stands never need the bite deviation raster, so store
// one linear RGB8 colour per sample there. All 24-bit words fit in f32.
fn story_accents() -> [f32; 9] {
	let mut samples = [0.; 9];
	for (slot, name) in samples.iter_mut().zip(STORY_ACCENTS) {
		let color = vegetation_groves::resolve_palette_color(name).expect("Storytellers palette");
		let c = LinearRgba::from(color);
		let byte = |x: f32| (x.clamp(0., 1.) * 255.).round() as u32;
		*slot = (byte(c.red) | byte(c.green) << 8 | byte(c.blue) << 16) as f32;
	}
	samples
}

impl BumpOutSelectionSample {
	// The overlay averages heights. A stand chooses a whole tree at each
	// site, so retain the selected species' dimensions even on mixed cells.
	// Otherwise a tuft beside a massive can become a 70 m broadleaf.
	fn stand_sample(self) -> Self {
		let Some(kind) = self.kind else { return Self::empty() };
		Self { density: self.density, ..Self::from_kind(kind) }
	}

	fn stand_species(&self) -> usize {
		use crate::ForestGroveKind::*;
		if self.height_m < 8.0 || self.density <= 0.001 {
			return 0;
		}
		match self.kind {
			None => 0,
			Some(
				Alpine | ChristmasTaiga | ConiferMassives | AridConiferSapling | ConiferSapling,
			) => 2,
			Some(Orchard) => 3,
			Some(Storytellers) => STORYBOOK,
			Some(RiparianGeneral | RiparianMix | RiverineGreen | Shamanhome) => 4,
			Some(DateGrove | Leeward | PalmShade | StrangeOasis) => 5,
			Some(Dryland | ForlornSavanna | WanderingAcacia) => 6,
			Some(
				JungleLowerMassives | JungleMassives | TradeWinds | TropicalThicket
				| UnendingJungle,
			) => 7,
			Some(_) => 1,
		}
	}
}

/// Proxy `P`'s bump-out over one cell of ground `G`'s surface.
pub struct BumpedOut<P, G: ForestGround> {
	/// The proxy cell.
	pub cell: Aabb3d,
	pub bump_out: BumpOut,
	pub terrain: TerrainChunkRef<G::Mesh>,
	stand: Option<StandPatch>,
	_proxy: PhantomData<fn() -> P>,
}

impl<P: CanopyProxy, G: ForestGround> BumpedOut<P, G> {
	/// The surface cell carrying `cell` that overlaps it most.
	fn surface(cx: &mut GenerationContext, cell: Aabb3d) -> Option<Arc<G::Surface>> {
		if P::STREAM.is_some() {
			// Playable IDs already identify an exact terrain chunk. Looking up
			// all overlapping surfaces here would also generate finer lattices.
			return cx.get_or_generate::<G::Surface>(Id::from_cell(cell));
		}
		G::best_surface_at(cx, cell, P::carried_by)
	}

	/// Low inside the band, High in the hole within it, UltraLow beyond it.
	fn level_at(&self, viewer: &Transform) -> LodSceneLevel {
		if let Some(ring) = P::STREAM {
			let center = Vec3::from((self.cell.min + self.cell.max) * 0.5);
			return match ring.level_for(center, viewer.translation) {
				level if ring.draws_level(level) => LodSceneLevel::Low,
				LodSceneLevel::High => LodSceneLevel::High,
				_ => LodSceneLevel::UltraLow,
			};
		}
		let distance = bump_out_chebyshev_xz(self.cell, viewer.translation);
		if distance < *P::BAND.start() {
			LodSceneLevel::High
		} else if distance <= *P::BAND.end() {
			LodSceneLevel::Low
		} else {
			LodSceneLevel::UltraLow
		}
	}
}

impl<P: CanopyProxy, G: ForestGround> hcsg::GenerationScheme for BumpedOut<P, G> {
	const INDEX_SCALE: DVec3 = P::INDEX_SCALE;
	const RETENTION_MARGIN: DVec3 = P::INDEX_SCALE;

	fn original_ids_for(cx: &mut GenerationContext, region: Aabb3d) -> Vec<OriginalId> {
		if let Some(ring) = P::STREAM {
			let Some(layout) = cx.get_or_generate::<TerrainCellLayout>(Id::Universal) else {
				return Vec::new();
			};
			return ring.cell_ids(region, layout.vertical_half_extent);
		}
		P::cells_overlapping(region)
			.into_iter()
			.map(|cell| OriginalId(Id::from_cell(cell)))
			.collect()
	}

	/// `None` off the ground or where nothing is selected.
	fn build_with_id(cx: &mut GenerationContext, id: Id) -> Option<(Self, Aabb3d)> {
		let cell = id.origin_cell_bounds()?;
		let selection = cx.get::<ForestSelection>(Id::Universal)?;
		let proxy = P::select(*selection, cell)?;
		let surface = Self::surface(cx, cell)?;
		let mut bump_out = bump_out_from_cell(&proxy, bump_out_noise(&selection.noise))?;
		let stand = if P::STREAM.is_some() {
			// Stands have no bite mask. Reuse its nine samples to keep each
			// crown's habit, pigment and height together across forest edges.
			let style = bump_out.style().as_values();
			let palette = STAND_PALETTE.map(|name| {
				vegetation_groves::resolve_palette_color(name)
					.unwrap_or(proxy.samples[4].palette[1])
			});
			let families = proxy.samples.map(|s| s.stand_species());
			bump_out.material = bump_out
				.material
				.with_palette(palette)
				.with_raster(RASTER_BITE_SIZE, families.map(|family| family as f32))
				.with_scalars(style.into_iter().chain([GROVE_PRESENT_RADIUS_M]));
			if families.contains(&STORYBOOK) {
				bump_out.material =
					bump_out.material.with_raster(RASTER_BITE_SIZE_DEVIATION, story_accents());
			}
			Some(StandPatch::sample_with_water(cell.max.x - cell.min.x, |x, z| {
				let (x, z) = (cell.min.x + x, cell.min.z + z);
				let bed = G::height_at(&surface, x, z);
				(bed, G::submerged(&surface, x, z, bed))
			}))
		} else {
			None
		};
		let footprint = G::footprint(&surface);
		let bounds = Aabb3d::from_min_max(
			Vec3::new(cell.min.x, footprint.min.y, cell.min.z),
			Vec3::new(cell.max.x, footprint.max.y + bump_out.max_vertical_displacement, cell.max.z),
		);
		let terrain = G::chunk_ref(&surface);
		Some((Self { cell, bump_out, terrain, stand, _proxy: PhantomData }, bounds))
	}
}

impl<P: CanopyProxy, G: ForestGround> LodScene for BumpedOut<P, G> {
	fn scene_lod_level(&self, lod_ref: &LodRef) -> LodSceneLevel {
		self.level_at(lod_ref.current_transform)
	}

	fn scene_lod_status(&self, lod_ref: &LodRef) -> LodSceneStatus {
		let current = self.level_at(lod_ref.current_transform);
		if self.level_at(lod_ref.previous_transform) == current {
			LodSceneStatus::Unchanged
		} else {
			LodSceneStatus::Changed(current)
		}
	}

	fn scene_with_level(&self, _lod_ref: &LodRef, level: LodSceneLevel) -> impl Scene + 'static {
		let mut children: Vec<Box<dyn Scene>> = Vec::new();
		if level == LodSceneLevel::Low {
			if let Some(stand) = &self.stand {
				children.push(Box::new(stand.scene(&self.bump_out, self.cell.min.xz())));
			} else {
				children.push(Box::new(self.bump_out.clone().scene(self.terrain.clone())));
			}
		}
		scene_children(children)
	}
}

/// Proxy `P`'s band around the [`LodViewer`]: the cells presented within it
/// and kept one step beyond, re-leveled whenever the viewer crosses a step.
#[derive(Resource)]
pub struct BumpOutRing<P>(PhantomData<fn() -> P>);

impl<P> Default for BumpOutRing<P> {
	fn default() -> Self {
		Self(PhantomData)
	}
}

impl<P: CanopyProxy> BumpOutRing<P> {
	fn step(viewer: Vec3) -> (i32, i32) {
		((viewer.x / P::STEP).round() as i32, (viewer.z / P::STEP).round() as i32)
	}

	fn around(viewer: Vec3, radius: f32) -> Aabb3d {
		let (ix, iz) = Self::step(viewer);
		let (x, z) = (ix as f32 * P::STEP, iz as f32 * P::STEP);
		Aabb3d::from_min_max(
			Vec3::new(x - radius, -GROVE_COLUMN_Y, z - radius),
			Vec3::new(x + radius, GROVE_COLUMN_Y, z + radius),
		)
	}
}

impl<P: CanopyProxy> ViewerHcsgBounds for BumpOutRing<P> {
	const CLASS: HcsgClass = P::CLASS;

	fn regions_around(viewer: Vec3) -> Vec<Aabb3d> {
		if let Some(ring) = P::STREAM {
			return ring.regions_around(viewer);
		}
		vec![Self::around(viewer, *P::BAND.end())]
	}
}

impl<P: CanopyProxy> LodRefreshRegions for BumpOutRing<P> {
	fn lod_refresh_regions(&self, lod_ref: &LodRef) -> LodRefreshRegionsStatus {
		let current = lod_ref.current_transform.translation;
		if Self::step(lod_ref.previous_transform.translation) == Self::step(current) {
			return LodRefreshRegionsStatus::Unchanged;
		}
		LodRefreshRegionsStatus::Changed(Self::around(current, *P::BAND.end() + P::STEP))
	}
}

/// Presents proxy `P`'s bump-outs over ground `G` within channel `C`'s
/// regions from the shared storage.
pub struct BumpOutPresentationPlugin<C, P, G>(PhantomData<fn() -> (C, P, G)>);

impl<C, P, G> Default for BumpOutPresentationPlugin<C, P, G> {
	fn default() -> Self {
		Self(PhantomData)
	}
}

impl<C: Send + Sync + 'static, P: CanopyProxy, G: ForestGround> Plugin
	for BumpOutPresentationPlugin<C, P, G>
{
	fn build(&self, app: &mut App) {
		if !app.is_plugin_added::<BumpOutPlugin>() {
			app.add_plugins(BumpOutPlugin);
		}
		if !app.is_plugin_added::<VegetationOnTerrainMaterialRefPlugin>() {
			app.add_plugins(VegetationOnTerrainMaterialRefPlugin);
		}
		if !app.is_plugin_added::<TerrainChunkRefPlugin<G::Mesh>>() {
			app.add_plugins(TerrainChunkRefPlugin::<G::Mesh>::default());
		}
		app.init_resource::<ForestSelection>();
		app.add_plugins(PresentationPlugin::<C, BumpedOut<P, G>>::without_chunk_refresh());
		if !app
			.is_plugin_added::<LodSceneRefreshRegionPlugin<BumpOutRing<P>, With<LodViewer>, BumpOutRing<P>>>(
			) {
			app.add_plugins(LodSceneRefreshRegionPlugin::<
				BumpOutRing<P>,
				With<LodViewer>,
				BumpOutRing<P>,
			>::default());
		}
		app.add_plugins(
			GimmeLodSceneRefreshPlugin::<HcsgNode<BumpedOut<P, G>>, BumpOutRing<P>>::default(),
		);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use durham::{BackgroundStream, FarStream, NearStream};
	use std::collections::HashSet;

	#[test]
	fn story_accents_round_trip_as_linear_rgb() {
		for (sample, name) in story_accents().into_iter().zip(STORY_ACCENTS) {
			let color = LinearRgba::from(vegetation_groves::resolve_palette_color(name).unwrap());
			let bytes = (sample as u32).to_le_bytes();
			for (byte, value) in bytes.into_iter().zip([color.red, color.green, color.blue]) {
				assert!((f32::from(byte) / 255. - value).abs() <= 0.5 / 255.);
			}
		}
	}

	#[test]
	fn playable_stands_skip_ground_cover_and_keep_grove_identity() {
		use crate::ForestGroveKind::*;
		let species = |kind| BumpOutSelectionSample::from_kind(kind).stand_species();
		let mixed = BumpOutSelectionSample {
			height_m: 70.0,
			density: 0.22,
			..BumpOutSelectionSample::from_kind(WildGrass)
		};
		assert_eq!(mixed.stand_sample().stand_species(), 0);
		let orchard = BumpOutSelectionSample { kind: Some(Orchard), ..mixed }.stand_sample();
		assert_eq!(orchard.height_m, 8.0);
		assert_eq!(orchard.density, mixed.density);
		assert_eq!(species(WildGrass), 0);
		assert_eq!(species(LowBush), 0);
		assert_eq!(species(ConiferMassives), species(Alpine));
		assert_eq!(STAND_PALETTE[species(Orchard)], "fresh_green");
		assert_eq!(STAND_PALETTE[species(RiparianMix)], "deep_teal");
		assert_ne!(species(JungleMassives), species(TemperateMassives));
		assert_eq!(species(Storytellers), STORYBOOK);
		assert_ne!(species(Storytellers), species(RollingOaks));
		assert!(STORY_ACCENTS
			.iter()
			.all(|name| vegetation_groves::resolve_palette_color(name).is_some()));
		assert!(STAND_PALETTE
			.iter()
			.all(|name| vegetation_groves::resolve_palette_color(name).is_some()));
	}

	#[test]
	fn playable_proxy_strips_partition_the_terrain_without_duplicate_meshes() {
		for viewer in [Vec3::ZERO, Vec3::new(-321.0, 0.0, 967.0)] {
			let mut fine_sites = HashSet::new();
			let mut meshes = 0;
			for ring in [NearStream::STREAM, FarStream::STREAM, BackgroundStream::STREAM]
				.into_iter()
				.flatten()
			{
				for region in ring.regions_around(viewer) {
					for OriginalId(id) in ring.cell_ids(region, 1.0) {
						let Some(cell) = id.origin_cell_bounds() else { continue };
						meshes += 1;
						assert!(ring.draws_level(
							ring.level_for(Vec3::from((cell.min + cell.max) * 0.5), viewer)
						));
						for site in bump_out_cells_overlapping(cell) {
							assert!(fine_sites.insert(site), "double canopy at {site:?}");
						}
					}
				}
			}
			// 160 m disk (16²), 320 m strips (16² - 8²), 640 m strips (12² - 8²).
			assert_eq!(meshes, 528);
			assert_eq!(fine_sites.len(), 48 * 48);
		}
	}
}
