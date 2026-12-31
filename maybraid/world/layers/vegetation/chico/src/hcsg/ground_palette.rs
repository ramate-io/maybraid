//! Color the shared Durham material from the same forest selection used by
//! grove generation. The world grid is independent of the terrain mesh LOD.

use bevy::{asset::AssetId, prelude::*};
use durham::TerrainMeshAssets;
use lod::LodViewer;
use terrain_shaders::{TerrainGroundUniform, TerrainShader};

use crate::{
	ForestExtent, ForestGroveKind, ForestSelection, LayeringKind, SelectedLayers,
	DEFAULT_FOREST_EXTENT_XZ, GROVE_BLEND_INFLUENCE,
};

impl SelectedLayers {
	/// Underpaint survives grass and tree LOD cutoffs. The fourth channel
	/// controls sand independently of the arid soil shared with badlands.
	fn pigment(self) -> Vec4 {
		use LayeringKind::*;
		let tint = match self.layering {
			OwlsDesert => return Vec3::ONE.extend(1.0),
			SunsBarren => Vec3::new(1.12, 0.77, 0.64),
			OldNevada | DamasEdge => Vec3::new(1.03, 0.94, 0.88),
			OldSteppe => Vec3::new(1.20, 1.02, 0.71),
			SteppeDown => Vec3::new(0.94, 1.10, 1.09),
			MiRobles => Vec3::new(1.24, 1.03, 0.75),
			Storybook => Vec3::new(1.13, 0.83, 1.38),
			WestMaui => Vec3::new(1.29, 0.89, 1.03),
			FruitPlains | AgTown => Vec3::new(1.21, 1.09, 0.81),
			UpperPark | Meadowland => Vec3::new(1.08, 1.16, 0.88),
			Taiga => Vec3::new(0.84, 0.93, 1.03),
			Seceda => Vec3::new(1.18, 1.16, 0.95),
			LushJungle | TrapThicket => Vec3::new(0.78, 0.91, 0.75),
			Riparian => Vec3::new(0.94, 1.12, 0.92),
			OpenTropics => Vec3::new(1.21, 1.15, 0.82),
			_ => Vec3::ONE,
		};
		tint.extend(0.0)
	}

	/// Ground plants dominate the immediate surface. Repeated canopies
	/// contribute once, so a tall tree above a sapling won't double the litter.
	fn habitat_weights(self) -> Vec4 {
		use ForestGroveKind::*;
		let mut profile = Vec4::ZERO;
		for kind in [self.tufts, self.understory, self.lower_canopy, self.upper_canopy]
			.into_iter()
			.flatten()
		{
			let layer = match kind {
				BraidGrass => Vec4::X,
				TropicalTufts | TropicalUndergrowth | TropicalThicket => Vec4::Y * 0.95,
				JungleMassives | JungleLowerMassives | RiparianMix | UnendingJungle => {
					Vec4::Y * 0.55
				}
				Alpine | ChristmasTaiga | ConiferMassives | ConiferSapling => Vec4::Z * 0.95,
				AridConiferSapling => Vec4::Z * 0.25,
				TemperateMassives | TemperateLowerMassives | RollingOaks => Vec4::W * 0.68,
				HighBush | LowBush | SpottyBushes | RiverineGreen => Vec4::W * 0.36,
				Orchard | Vineyard => Vec4::W * 0.15,
				_ => Vec4::ZERO,
			};
			profile = profile.max(layer);
		}
		profile / profile.element_sum().max(1.0)
	}

	/// Linear mixture of arid soil, meadow, understory and cool woodland.
	/// The layering carries climate even when every bucket selected None.
	/// Low vegetation has more influence on the floor than isolated trees.
	pub fn ground_weights(self) -> Vec4 {
		use LayeringKind::*;
		let climate = match self.layering {
			SunsBarren | OwlsDesert | OldNevada => Vec4::X,
			OldSteppe | SteppeDown | DamasEdge => Vec4::new(0.58, 0.42, 0.0, 0.0),
			Meadowland | FruitPlains | AgTown | Storybook => Vec4::Y,
			LushJungle | Riparian | Kumulipo | OpenTropics | TrapThicket | WestMaui => Vec4::Z,
			Taiga | Seceda | LiamsSummer => Vec4::W,
			MiRobles => Vec4::new(0.52, 0.32, 0.16, 0.0),
			UpperPark | Bush | Waiguo | TemperateHoly => Vec4::new(0.0, 0.38, 0.48, 0.14),
		};
		// A rare tuft in Sun's Barren should still sit on exposed soil.
		let mut total = if self.layering == SunsBarren { 12.0 } else { 2.0 };
		let mut mixture = climate * total;
		for (kind, weight) in [
			(self.tufts, 1.0),
			(self.understory, 0.85),
			(self.lower_canopy, 0.60),
			(self.upper_canopy, 0.45),
		] {
			let Some(kind) = kind else { continue };
			use ForestGroveKind::*;
			let ground = match kind {
				AridConiferSapling | Dryland | LevantineScrub | JerrysChaparral | BushScrub
				| ForlornSavanna | WanderingAcacia => Vec4::X,
				StrangeOasis | DateGrove | Leeward => Vec4::new(0.65, 0.0, 0.35, 0.0),
				CommonTufts | BraidGrass | MonsterGrass | TallGrass | WildGrass | Orchard
				| Storytellers | Vineyard | GoettingenFollow => Vec4::Y,
				Alpine | ChristmasTaiga | ConiferMassives | ConiferSapling => Vec4::W,
				TemperateMassives
				| TemperateLowerMassives
				| RollingOaks
				| HighBush
				| LowBush
				| SpottyBushes => Vec4::new(0.0, 0.30, 0.50, 0.20),
				JungleLowerMassives | JungleMassives | PalmShade | RiparianGeneral
				| RiparianMix | RiverineGreen | Shamanhome | TradeWinds | TropicalThicket
				| TropicalTufts | TropicalUndergrowth | UnendingJungle => Vec4::Z,
			};
			mixture += ground * weight;
			total += weight;
		}
		mixture / total
	}
}

impl ForestSelection {
	/// Reserve open sand for relief. Keep planted desert and its transition
	/// zone clear so that groves stay rooted on the original heightfield.
	pub fn open_sand_at(self, position: Vec2) -> f32 {
		TerrainGroundUniform::interpolate(
			position,
			DEFAULT_FOREST_EXTENT_XZ,
			GROVE_BLEND_INFLUENCE,
			|p| {
				let layers = self.layers_for(ForestExtent::from_cell_index(p.x, p.y));
				if [layers.tufts, layers.understory, layers.lower_canopy, layers.upper_canopy]
					.iter()
					.all(Option::is_none)
				{
					layers.pigment()
				} else {
					Vec4::ZERO
				}
			},
		)
		.w
	}

	fn ground_sample(self, index: IVec2) -> Vec4 {
		self.layers_for(ForestExtent::from_cell_index(index.x, index.y))
			.ground_weights()
	}

	/// World-space sample for other ground consumers, e.g. a grass patch.
	pub fn ground_weights_at(self, xz: Vec2) -> Vec4 {
		if let Some(kind) = self.layering {
			return kind.layering().typical_layers().ground_weights();
		}
		TerrainGroundUniform::interpolate(
			xz,
			DEFAULT_FOREST_EXTENT_XZ,
			GROVE_BLEND_INFLUENCE,
			|p| self.ground_sample(p),
		)
	}
}

pub(super) struct GroundPalettePlugin;

impl Plugin for GroundPalettePlugin {
	fn build(&self, app: &mut App) {
		app.add_systems(Update, update_ground_palette);
	}
}

fn update_ground_palette(
	selection: Res<ForestSelection>,
	terrain: Option<Res<TerrainMeshAssets>>,
	materials: Option<ResMut<Assets<TerrainShader>>>,
	viewers: Query<&Transform, With<LodViewer>>,
	mut previous: Local<Option<(AssetId<TerrainShader>, ForestSelection, IVec2)>>,
) {
	let (Some(terrain), Some(mut materials), Some(viewer)) =
		(terrain, materials, viewers.iter().next())
	else {
		return;
	};
	let (x, z) = ForestExtent::cell_index_containing(viewer.translation);
	let anchor = IVec2::new(x, z);
	let key = (terrain.material.id(), *selection, anchor);
	if *previous == Some(key) {
		return;
	}
	let Some(mut material) = materials.get_mut(&terrain.material) else { return };
	// Pinned layering trials are spatially uniform. Natural selection only
	// runs when entering another 1600 m forest or changing the world seed.
	let pinned = selection.layering.map(|kind| kind.layering().typical_layers());
	material.ground = TerrainGroundUniform::around_pigments(
		anchor,
		DEFAULT_FOREST_EXTENT_XZ,
		GROVE_BLEND_INFLUENCE,
		|p| {
			let layers = pinned
				.unwrap_or_else(|| selection.layers_for(ForestExtent::from_cell_index(p.x, p.y)));
			(layers.ground_weights(), layers.habitat_weights(), layers.pigment())
		},
	);
	*previous = Some(key);
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_unplanted_desert_receives_dune_relief() {
		let position = Vec2::new(102400., 68800.);
		let natural = ForestSelection::default();
		assert!(natural.open_sand_at(position) > 0.99);
		// The pinned desert includes oasis palms and scrub.
		let oasis = ForestSelection { layering: Some(LayeringKind::OwlsDesert), ..natural };
		assert_eq!(oasis.open_sand_at(position), 0.);
		assert_eq!(LayeringKind::OwlsDesert.layering().typical_layers().pigment().w, 1.);
		assert_eq!(LayeringKind::SunsBarren.layering().typical_layers().pigment().w, 0.);
	}

	#[test]
	fn forest_climate_and_realized_lower_layers_both_color_the_ground() {
		for &kind in LayeringKind::ALL {
			let profile = kind.layering().typical_layers().habitat_weights();
			assert!(profile.min_element() >= 0.0 && profile.element_sum() <= 1.00001);
			let weights = kind.layering().typical_layers().ground_weights();
			assert!((weights.element_sum() - 1.0).abs() < 1e-5 && weights.min_element() >= 0.0);
		}
		let mut bare = LayeringKind::SunsBarren.layering().typical_layers();
		assert!(bare.ground_weights().x > 0.9);
		bare.tufts = None;
		assert_eq!(bare.ground_weights(), Vec4::X);
		let meadow = LayeringKind::Meadowland.layering().typical_layers().ground_weights();
		let jungle = LayeringKind::LushJungle.layering().typical_layers().ground_weights();
		assert!(meadow.y > 0.65 && jungle.z > 0.5);
		bare.understory = Some(ForestGroveKind::TropicalUndergrowth);
		assert!(bare.ground_weights().z > 0.0);
	}

	#[test]
	fn surface_species_survive_layering() {
		use ForestGroveKind::*;
		let mut layers = LayeringKind::Meadowland.layering().typical_layers();
		layers.tufts = Some(BraidGrass);
		layers.understory = None;
		layers.lower_canopy = Some(Orchard);
		layers.upper_canopy = None;
		assert!(layers.habitat_weights().x > 0.85);
		layers.tufts = None;
		layers.lower_canopy = Some(ConiferSapling);
		layers.upper_canopy = Some(ConiferMassives);
		assert_eq!(layers.habitat_weights(), Vec4::Z * 0.95);
	}

	#[test]
	fn ground_is_continuous_across_the_negative_forest_face() {
		let selection = ForestSelection::default();
		let seam = -DEFAULT_FOREST_EXTENT_XZ * 0.5;
		let sample = |x| selection.ground_weights_at(Vec2::new(x, 0.0));
		let expected = selection
			.ground_sample(-IVec2::X)
			.lerp(selection.ground_sample(IVec2::ZERO), 0.5);
		assert!(sample(seam).abs_diff_eq(expected, 1e-5));
		assert!(sample(seam - 0.01).abs_diff_eq(sample(seam + 0.01), 1e-4));
	}
}
