//! Shared 2D tile [`Material2d`]: subdivided quad, world-space shade, thematic marks.

use bevy::{
	asset::{embedded_asset, RenderAssetUsages},
	mesh::Indices,
	prelude::*,
	reflect::TypePath,
	render::render_resource::{AsBindGroup, PrimitiveTopology, ShaderType},
	shader::ShaderRef,
	sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
};

use crate::map::SkillKind;
use crate::tiles::TileKind;

pub const TILE_KIND_LAND: f32 = 0.0;
pub const TILE_KIND_WATER: f32 = 1.0;
pub const TILE_KIND_FIRE: f32 = 2.0;
pub const TILE_KIND_WAVE: f32 = 3.0;
pub const TILE_KIND_CURSOR: f32 = 4.0;
pub const TILE_KIND_LAND_WAVE: f32 = 5.0;
pub const TILE_KIND_LAND_ROCK: f32 = 6.0;
pub const TILE_KIND_LAND_COSMO: f32 = 7.0;
pub const TILE_KIND_ROCK: f32 = 8.0;
pub const TILE_KIND_COSMO: f32 = 9.0;
const TILE_DIVISIONS: u32 = 12;
/// Keep in sync with `tile_material.wesl` overlay alpha mix (land/mosaic only).
/// Was `0.28` / `0.05` on 913ff6fe4 (~0.33 tile α, ~0.34 pane).
pub const TILE_OVERLAY_ALPHA_SCALE: f32 = 0.23;
pub const TILE_OVERLAY_ALPHA_BIAS: f32 = 0.04;
pub const TILE_OVERLAY_ALPHA_MIX_GAIN: f32 = 1.85;

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct TileParams {
	pub tint: Vec4,
	/// `x` kind, `y` intensity, `z` seed, `w` overlay amount.
	pub style: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct SkillMapTileMaterial {
	#[uniform(0)]
	pub params: TileParams,
}

impl SkillKind {
	fn land_tile_shader(self) -> f32 {
		match self {
			Self::Fireball => TILE_KIND_LAND,
			Self::Dumbwave => TILE_KIND_LAND_WAVE,
			Self::Rockadder => TILE_KIND_LAND_ROCK,
			Self::Cosimo => TILE_KIND_LAND_COSMO,
		}
	}

	pub(crate) fn power_tile_shader(self) -> f32 {
		match self {
			Self::Fireball => TILE_KIND_FIRE,
			Self::Dumbwave => TILE_KIND_WAVE,
			Self::Rockadder => TILE_KIND_ROCK,
			Self::Cosimo => TILE_KIND_COSMO,
		}
	}
}

impl SkillMapTileMaterial {
	pub fn for_kind(kind: TileKind, seed: u32) -> Self {
		let code = match kind {
			TileKind::Land => TILE_KIND_LAND,
			TileKind::Water => TILE_KIND_WATER,
			TileKind::Power(skill) => skill.power_tile_shader(),
		};
		Self {
			params: TileParams { tint: Vec4::ONE, style: Vec4::new(code, 1.0, seed as f32, 0.0) },
		}
	}

	pub fn land(map: SkillKind) -> Self {
		Self {
			params: TileParams {
				tint: Vec4::ONE,
				style: Vec4::new(map.land_tile_shader(), 1.0, 1.0, 0.0),
			},
		}
	}

	pub fn cursor() -> Self {
		Self {
			params: TileParams {
				tint: Vec4::ONE,
				style: Vec4::new(TILE_KIND_CURSOR, 1.0, 0.0, 0.0),
			},
		}
	}

	pub fn overlay_amount(&self) -> f32 {
		self.params.style.w
	}

	pub fn set_overlay_amount(&mut self, amount: f32) {
		self.params.style.w = amount.clamp(0.0, 1.0);
	}

	/// CPU mirror of `tile_material.wesl` overlay alpha. `amount` blends *toward*
	/// translucency (`OVERLAY_ALPHA_SCALE` / `BIAS`); lowering it raises coverage.
	pub fn overlay_alpha(base_alpha: f32, amount: f32) -> f32 {
		let glass = amount.clamp(0.0, 1.0);
		let glass_mix = (glass * TILE_OVERLAY_ALPHA_MIX_GAIN).clamp(0.0, 1.0);
		let treated = base_alpha * TILE_OVERLAY_ALPHA_SCALE + TILE_OVERLAY_ALPHA_BIAS;
		base_alpha * (1.0 - glass_mix) + treated * glass_mix
	}

	/// Power marks, water (debraid), and the cursor keep full alpha in overlay mode.
	pub fn overlay_veils_kind(kind: f32) -> bool {
		kind < 0.5 || (kind > 4.5 && kind < 7.5)
	}

	pub fn overlay_alpha_for_kind(base_alpha: f32, amount: f32, kind: f32) -> f32 {
		if Self::overlay_veils_kind(kind) {
			Self::overlay_alpha(base_alpha, amount)
		} else {
			base_alpha
		}
	}
}

impl Material2d for SkillMapTileMaterial {
	fn vertex_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/", "tile_material.wesl").into()
	}

	fn fragment_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/", "tile_material.wesl").into()
	}

	fn alpha_mode(&self) -> AlphaMode2d {
		AlphaMode2d::Blend
	}
}

/// Shared subdivided quad plus one material per tile class.
#[derive(Resource, Clone)]
pub struct SkillMapTileAssets {
	pub mesh: Handle<Mesh>,
	pub cursor_mesh: Handle<Mesh>,
	pub bead_mesh: Handle<Mesh>,
	pub land_fire: Handle<SkillMapTileMaterial>,
	pub land_wave: Handle<SkillMapTileMaterial>,
	pub land_rock: Handle<SkillMapTileMaterial>,
	pub land_cosmo: Handle<SkillMapTileMaterial>,
	pub water: Handle<SkillMapTileMaterial>,
	pub fireball: Handle<SkillMapTileMaterial>,
	pub dumbwave: Handle<SkillMapTileMaterial>,
	pub rockadder: Handle<SkillMapTileMaterial>,
	pub cosimo: Handle<SkillMapTileMaterial>,
	pub cursor: Handle<SkillMapTileMaterial>,
}

impl SkillMapTileAssets {
	pub fn material(&self, kind: TileKind, map: SkillKind) -> Handle<SkillMapTileMaterial> {
		match kind {
			TileKind::Land => self.land_material(map).clone(),
			TileKind::Water => self.water.clone(),
			TileKind::Power(skill) => self.power_material(skill).clone(),
		}
	}

	fn land_material(&self, kind: SkillKind) -> &Handle<SkillMapTileMaterial> {
		match kind {
			SkillKind::Fireball => &self.land_fire,
			SkillKind::Dumbwave => &self.land_wave,
			SkillKind::Rockadder => &self.land_rock,
			SkillKind::Cosimo => &self.land_cosmo,
		}
	}

	fn power_material(&self, kind: SkillKind) -> &Handle<SkillMapTileMaterial> {
		match kind {
			SkillKind::Fireball => &self.fireball,
			SkillKind::Dumbwave => &self.dumbwave,
			SkillKind::Rockadder => &self.rockadder,
			SkillKind::Cosimo => &self.cosimo,
		}
	}
}

pub struct SkillMapTileMaterialPlugin;

impl Plugin for SkillMapTileMaterialPlugin {
	fn build(&self, app: &mut App) {
		bevy::shader::load_shader_library!(app, "runes.wesl");
		bevy::shader::load_shader_library!(app, "pigment.wesl");
		embedded_asset!(app, "tile_material.wesl");
		app.add_plugins(Material2dPlugin::<SkillMapTileMaterial>::default())
			.add_systems(Startup, setup_tile_assets);
	}
}

fn setup_tile_assets(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<SkillMapTileMaterial>>,
) {
	let mesh = meshes.add(subdivided_quad(16.0, 16.0, TILE_DIVISIONS));
	let cursor_mesh = meshes.add(Circle::new(4.6).mesh().resolution(28).build());
	let bead_mesh = meshes.add(Circle::new(1.6).mesh().resolution(20).build());
	commands.insert_resource(SkillMapTileAssets {
		mesh,
		cursor_mesh,
		bead_mesh,
		land_fire: materials.add(SkillMapTileMaterial::land(SkillKind::Fireball)),
		land_wave: materials.add(SkillMapTileMaterial::land(SkillKind::Dumbwave)),
		land_rock: materials.add(SkillMapTileMaterial::land(SkillKind::Rockadder)),
		land_cosmo: materials.add(SkillMapTileMaterial::land(SkillKind::Cosimo)),
		water: materials.add(SkillMapTileMaterial::for_kind(TileKind::Water, 2)),
		fireball: materials
			.add(SkillMapTileMaterial::for_kind(TileKind::Power(SkillKind::Fireball), 3)),
		dumbwave: materials
			.add(SkillMapTileMaterial::for_kind(TileKind::Power(SkillKind::Dumbwave), 4)),
		rockadder: materials
			.add(SkillMapTileMaterial::for_kind(TileKind::Power(SkillKind::Rockadder), 5)),
		cosimo: materials
			.add(SkillMapTileMaterial::for_kind(TileKind::Power(SkillKind::Cosimo), 6)),
		cursor: materials.add(SkillMapTileMaterial::cursor()),
	});
}

/// Grid of quads in XY, UV 0..1, centered on the origin.
pub fn subdivided_quad(width: f32, height: f32, divisions: u32) -> Mesh {
	let divisions = divisions.max(1);
	let cols = divisions + 1;
	let hw = width * 0.5;
	let hh = height * 0.5;
	let mut positions = Vec::with_capacity((cols * cols) as usize);
	let mut normals = Vec::with_capacity((cols * cols) as usize);
	let mut uvs = Vec::with_capacity((cols * cols) as usize);
	for y in 0..cols {
		let v = y as f32 / divisions as f32;
		for x in 0..cols {
			let u = x as f32 / divisions as f32;
			positions.push([u * width - hw, v * height - hh, 0.0]);
			normals.push([0.0, 0.0, 1.0]);
			uvs.push([u, 1.0 - v]);
		}
	}
	let mut indices = Vec::with_capacity((divisions * divisions * 6) as usize);
	for y in 0..divisions {
		for x in 0..divisions {
			let i = y * cols + x;
			indices.extend([i, i + 1, i + cols, i + 1, i + cols + 1, i + cols]);
		}
	}
	Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
		.with_inserted_indices(Indices::U32(indices))
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
		.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
		.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn subdivided_quad_has_more_than_a_sprite() {
		let mesh = subdivided_quad(16.0, 16.0, 12);
		assert_eq!(mesh.count_vertices(), 169);
	}

	#[test]
	fn power_kinds_use_thematic_codes() {
		let fire = SkillMapTileMaterial::for_kind(TileKind::Power(SkillKind::Fireball), 0);
		let wave = SkillMapTileMaterial::for_kind(TileKind::Power(SkillKind::Dumbwave), 0);
		assert_eq!(fire.params.style.x, TILE_KIND_FIRE);
		assert_eq!(wave.params.style.x, TILE_KIND_WAVE);
		assert_eq!(SkillMapTileMaterial::cursor().params.style.x, TILE_KIND_CURSOR);
		assert_eq!(SkillMapTileMaterial::land(SkillKind::Fireball).params.style.x, TILE_KIND_LAND);
		assert_eq!(
			SkillMapTileMaterial::land(SkillKind::Dumbwave).params.style.x,
			TILE_KIND_LAND_WAVE
		);
		assert_eq!(
			SkillMapTileMaterial::land(SkillKind::Rockadder).params.style.x,
			TILE_KIND_LAND_ROCK
		);
		assert_eq!(
			SkillMapTileMaterial::land(SkillKind::Cosimo).params.style.x,
			TILE_KIND_LAND_COSMO
		);
		let rock = SkillMapTileMaterial::for_kind(TileKind::Power(SkillKind::Rockadder), 0);
		let cosmos = SkillMapTileMaterial::for_kind(TileKind::Power(SkillKind::Cosimo), 0);
		assert_eq!(rock.params.style.x, TILE_KIND_ROCK);
		assert_eq!(cosmos.params.style.x, TILE_KIND_COSMO);
	}

	#[test]
	fn overlay_amount_lives_on_the_unused_style_channel() {
		let mut land = SkillMapTileMaterial::land(SkillKind::Fireball);
		assert_eq!(land.overlay_amount(), 0.0);
		land.set_overlay_amount(1.0);
		assert_eq!(land.overlay_amount(), 1.0);
		assert_eq!(land.alpha_mode(), AlphaMode2d::Blend);
		assert!(
			SkillMapTileMaterial::overlay_alpha(1.0, 1.0)
				< SkillMapTileMaterial::overlay_alpha(1.0, 0.0)
		);
		assert_eq!(SkillMapTileMaterial::overlay_alpha_for_kind(1.0, 1.0, TILE_KIND_FIRE), 1.0);
		assert!(SkillMapTileMaterial::overlay_alpha_for_kind(1.0, 1.0, TILE_KIND_LAND_ROCK) < 0.32);
	}
}
