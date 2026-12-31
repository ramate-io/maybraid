//! One immutable pair of filterable scalar lattices for all trees and views.
//! Use the original signed hash coordinates around zero, wrapping at the
//! boundary. No per-species or per-patch textures are allocated.
use bevy::prelude::Vec2;
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderDevice, RenderQueue};
use vegetation_shaders::wesl::hash::lattice;
#[cfg(test)]
use {
	bevy::prelude::{IVec2, IVec3},
	vegetation_shaders::wesl::hash::{hash_lattice, volume_lattice},
};

pub(super) struct Paint {
	pub plane: TextureView,
	pub atlas: TextureView,
	pub volume: TextureView,
	pub sampler: Sampler,
}

pub(super) static ATLAS: std::sync::LazyLock<bool> =
	std::sync::LazyLock::new(|| std::env::var("MAYBRAID_CROWN_BRUSH").as_deref() == Ok("atlas"));

const TILE: usize = 64;
const SIDE: usize = TILE * 4;
const LEVELS: u32 = 3;

/// Build one RG8 atlas per device, independent of catalog size. Downsample
/// signed coverage before thresholding so tiny fans keep a coherent edge.
fn brush_atlas() -> Vec<u8> {
	use vegetation_shaders::wesl::canopy::brush_sample;
	let mut data = Vec::with_capacity(2 * (SIDE * SIDE) * 21 / 16);
	for y in 0..SIDE {
		for x in 0..SIDE {
			let variant = (y / TILE) * 4 + x / TILE;
			let phase = (variant as f32 + 0.5) / 16.;
			let uv =
				(Vec2::new((x % TILE) as f32, (y % TILE) as f32) + Vec2::splat(0.5)) / TILE as f32;
			let brush = brush_sample(
				uv + Vec2::new(phase * 23., phase * 59.),
				Vec2::new(2. * uv.x - 1., uv.y),
				7. + 5. * phase,
				phase,
				1.,
			);
			data.extend([
				(brush.x.clamp(-0.5, 0.5) * 255. + 127.5).round() as u8,
				(brush.y * 255.).round() as u8,
			]);
		}
	}
	let mut offset = 0;
	for level in 1..LEVELS {
		let prev = SIDE >> (level - 1);
		for y in (0..prev).step_by(2) {
			for x in (0..prev).step_by(2) {
				for channel in 0..2 {
					let at = offset + (y * prev + x) * 2 + channel;
					let sum: u16 =
						[0, 2, prev * 2, prev * 2 + 2].iter().map(|i| data[at + i] as u16).sum();
					data.push(((sum + 2) / 4) as u8);
				}
			}
		}
		offset += prev * prev * 2;
	}
	data
}

impl Paint {
	pub fn new(device: &RenderDevice, queue: &RenderQueue) -> Self {
		let create = |side: u32, volume: bool| {
			device
				.create_texture_with_data(
					queue,
					&TextureDescriptor {
						label: Some(if volume { "tree/crown" } else { "tree/brush" }),
						size: Extent3d {
							width: side,
							height: side,
							depth_or_array_layers: if volume { side } else { 1 },
						},
						mip_level_count: 1,
						sample_count: 1,
						dimension: if volume { TextureDimension::D3 } else { TextureDimension::D2 },
						format: TextureFormat::R8Unorm,
						usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
						view_formats: &[],
					},
					TextureDataOrder::default(),
					&lattice(side as i32, volume),
				)
				.create_view(&TextureViewDescriptor::default())
		};
		let plane = create(256, false);
		let atlas = if *ATLAS {
			device
				.create_texture_with_data(
					queue,
					&TextureDescriptor {
						label: Some("tree/fan_atlas"),
						size: Extent3d {
							width: SIDE as u32,
							height: SIDE as u32,
							depth_or_array_layers: 1,
						},
						mip_level_count: LEVELS,
						sample_count: 1,
						dimension: TextureDimension::D2,
						format: TextureFormat::Rg8Unorm,
						usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
						view_formats: &[],
					},
					TextureDataOrder::default(),
					&brush_atlas(),
				)
				.create_view(&TextureViewDescriptor::default())
		} else {
			plane.clone()
		};
		Self {
			plane,
			atlas,
			volume: create(96, true),
			sampler: device.create_sampler(&SamplerDescriptor {
				address_mode_u: AddressMode::Repeat,
				address_mode_v: AddressMode::Repeat,
				address_mode_w: AddressMode::Repeat,
				mag_filter: FilterMode::Linear,
				mipmap_filter: MipmapFilterMode::Linear,
				min_filter: FilterMode::Linear,
				..Default::default()
			}),
		}
	}
}

/// Camera-only specialization. Shadow pipelines are constructed separately.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Stage {
	Wood,
	WoodDepth,
	LeafDepth,
	Reference,
	Single,
	Coverage,
	Visible,
	BodyDepth,
	FringeDepth,
	CrownVisible,
}

static MODE: std::sync::LazyLock<String> =
	std::sync::LazyLock::new(|| std::env::var("MAYBRAID_FOLIAGE_PATH").unwrap_or_default());

/// Camera-only secondary range at the far end of each compacted leaf list.
/// The two experiments are mutually exclusive and share counter slots 12..15.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Partition {
	None,
	Crowns,
	Fronds,
}

impl Partition {
	pub fn requested(samples: u32) -> Self {
		Self::choose(samples, &MODE, cfg!(all(target_os = "macos", target_arch = "aarch64")))
	}

	fn choose(samples: u32, mode: &str, apple_silicon: bool) -> Self {
		match (samples, mode) {
			(1, "core") => Self::Crowns,
			(1, "fronds") => Self::Fronds,
			(1, "") if apple_silicon => Self::Fronds,
			_ => Self::None,
		}
	}

	pub fn camera(samples: u32, gpu_driven: bool) -> Self {
		if gpu_driven {
			Self::requested(samples)
		} else {
			Self::None
		}
	}

	pub fn indirect_slots(self) -> u64 {
		match self {
			Self::None => 6,
			Self::Fronds => 9,
			Self::Crowns => 15,
		}
	}
}

impl Stage {
	pub fn for_view(foliage: bool, samples: u32, partition: Partition) -> Self {
		if foliage && partition == Partition::Fronds {
			return Self::Single;
		}
		Self::choose(foliage, samples, &MODE)
	}

	fn choose(foliage: bool, samples: u32, mode: &str) -> Self {
		if !foliage {
			return Self::Wood;
		}
		match mode {
			"reference" => Self::Reference,
			"single" | "fronds" => Self::Single,
			"" | "depth" | "core" if samples == 1 => Self::Visible,
			_ => Self::Single,
		}
	}

	pub fn draw_count(self) -> u32 {
		super::TREE_LOD_COUNT as u32 * if self == Self::Visible { 2 } else { 1 }
	}

	pub fn configure(self, d: &mut RenderPipelineDescriptor) {
		if matches!(self, Self::WoodDepth | Self::LeafDepth) {
			d.layout.truncate(1);
			if self == Self::WoodDepth {
				d.label = Some("tree_wood_prepass".into());
				d.fragment = None;
				return;
			}
		}
		let Some(f) = d.fragment.as_mut() else { return };
		let mask = vegetation_grass_field::GroveDrawMask::camera();
		if matches!(self, Self::Coverage | Self::LeafDepth) {
			f.shader_defs
				.push(bevy::shader::ShaderDefVal::Bool("TREE_COVERAGE_ONLY".into(), true));
		}
		if *ATLAS && !matches!(self, Self::Wood | Self::Reference) {
			f.shader_defs
				.push(bevy::shader::ShaderDefVal::Bool("TREE_BRUSH_ATLAS".into(), true));
		}
		if matches!(self, Self::BodyDepth | Self::FringeDepth | Self::CrownVisible) {
			let core = bevy::shader::ShaderDefVal::Bool("TREE_CORE".into(), true);
			d.vertex.entry_point = Some("crown_vertex".into());
			f.shader_defs.push(core);
		}
		match self {
			Self::LeafDepth => {
				d.label = Some("tree_leaf_prepass".into());
				f.entry_point = Some("prepass_fragment".into());
				f.targets.clear();
			}
			Self::Wood | Self::WoodDepth => {
				if std::env::var("MAYBRAID_SKIP_CAMERA_DRAWS")
					.is_ok_and(|s| s.split(',').any(|v| v.trim() == "bark-pom"))
				{
					f.shader_defs
						.push(bevy::shader::ShaderDefVal::Bool("SKIP_BARK_POM".into(), true));
				}
			}
			Self::Reference => {
				d.label = Some("tree_foliage_reference".into());
				f.shader_defs
					.push(bevy::shader::ShaderDefVal::Bool("TREE_HASH_PAINT".into(), true));
			}
			Self::Single => d.label = Some("tree_foliage_single".into()),
			Self::Coverage | Self::BodyDepth | Self::FringeDepth => {
				let (label, entry) = match self {
					Self::BodyDepth => ("tree_crown_body", "solid_fragment"),
					Self::FringeDepth => ("tree_crown_fringe", "fringe_fragment"),
					_ => ("tree_foliage_coverage", "coverage_fragment"),
				};
				d.label = Some(label.into());
				f.entry_point = Some(if mask.coverage { "solid_fragment" } else { entry }.into());
				for target in f.targets.iter_mut().flatten() {
					target.write_mask = ColorWrites::empty();
				}
			}
			Self::Visible | Self::CrownVisible => {
				d.label = Some(
					if self == Self::Visible {
						"tree_foliage_visible"
					} else {
						"tree_crown_visible"
					}
					.into(),
				);
				if self == Self::CrownVisible {
					f.entry_point = Some("crown_fragment".into());
				}
				if mask.lighting {
					f.entry_point = Some("flat_fragment".into());
				}
				f.shader_defs
					.push(bevy::shader::ShaderDefVal::Bool("TREE_SHADE_VISIBLE".into(), true));
				if let Some(depth) = d.depth_stencil.as_mut() {
					depth.depth_compare = Some(CompareFunction::Equal);
					depth.depth_write_enabled = Some(false);
				}
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn fan_mips_keep_open_edges_and_occupied_interiors() {
		let data = brush_atlas();
		let mut offset = 0;
		for level in 0..LEVELS {
			let side = SIDE >> level;
			let tile = TILE >> level;
			for id in 0..16 {
				let mut covered = 0;
				for y in 0..tile {
					for x in 0..tile {
						let pixel = (y + id / 4 * tile) * side + x + id % 4 * tile;
						covered += usize::from(data[offset + 2 * pixel] >= 128);
					}
				}
				let fraction = covered as f32 / (tile * tile) as f32;
				assert!((0.1..0.8).contains(&fraction), "variant {id} mip {level}: {fraction}");
			}
			offset += 2 * side * side;
		}
		assert_eq!(offset, data.len());
	}

	#[test]
	fn wrapping_preserves_signed_hashes_to_half_a_quantization_step() {
		for volume in [false, true] {
			let data = lattice(8, volume);
			for z in 0..if volume { 8 } else { 1 } {
				for y in -2..6 {
					for x in -2..6 {
						let expected = if volume {
							volume_lattice(IVec3::new(x, y, if z < 6 { z } else { z - 8 }))
						} else {
							hash_lattice(IVec2::new(x, y))
						};
						let index = 64 * z + 8 * y.rem_euclid(8) + x.rem_euclid(8);
						assert!((data[index as usize] as f32 - expected * 255.).abs() <= 0.501);
					}
				}
			}
		}
	}

	#[test]
	fn fronds_only_partition_single_sample_camera_draws() {
		assert_eq!(Partition::choose(1, "", true), Partition::Fronds);
		assert_eq!(Partition::choose(1, "", false), Partition::None);
		assert_eq!(Partition::choose(1, "depth", true), Partition::None);
		assert_eq!(Partition::choose(1, "core", true), Partition::Crowns);
		assert_eq!(Partition::camera(1, false), Partition::None);
		for apple in [false, true] {
			assert_eq!(Partition::choose(1, "fronds", apple), Partition::Fronds);
			for mode in ["", "core", "fronds", "depth", "single"] {
				assert_eq!(Partition::choose(4, mode, apple), Partition::None);
			}
		}
		assert_eq!(Partition::Fronds.indirect_slots(), 3 * super::super::TREE_LOD_COUNT as u64);
		assert_eq!(Stage::for_view(true, 1, Partition::Fronds), Stage::Single);
		assert_eq!(Stage::for_view(false, 1, Partition::Fronds), Stage::Wood);
	}

	#[test]
	fn split_path_preserves_multisample_and_wood_draws() {
		for mode in ["", "depth", "single", "reference", "core"] {
			assert_eq!(Stage::choose(false, 1, mode), Stage::Wood);
			assert_ne!(Stage::choose(true, 4, mode), Stage::Visible);
		}
		assert_eq!(Stage::choose(true, 1, "depth"), Stage::Visible);
		assert_eq!(Stage::choose(true, 1, "core"), Stage::Visible);
		assert_eq!(Stage::choose(true, 1, ""), Stage::Visible);
		assert_eq!(Stage::Wood.draw_count() + Stage::Visible.draw_count(), 9);
		assert_eq!(Stage::Wood.draw_count() + Stage::Single.draw_count(), 6);
		assert_eq!(Stage::choose(true, 1, "single"), Stage::Single);
		assert_eq!(Stage::choose(true, 1, "reference"), Stage::Reference);
	}

	#[test]
	fn coverage_writes_only_depth_and_visible_writes_only_color() {
		let mut coverage = super::super::opaque_descriptor("test", Default::default(), vec![]);
		let mut visible = coverage.clone();
		Stage::Coverage.configure(&mut coverage);
		Stage::Visible.configure(&mut visible);
		let depth = coverage.depth_stencil.unwrap();
		assert_eq!(depth.depth_write_enabled, Some(true));
		assert_eq!(depth.depth_compare, Some(CompareFunction::GreaterEqual));
		let mask = coverage.fragment.unwrap();
		assert_eq!(mask.entry_point.as_deref(), Some("coverage_fragment"));
		assert!(mask.targets[0].as_ref().unwrap().write_mask.is_empty());
		let depth = visible.depth_stencil.unwrap();
		assert_eq!(depth.depth_write_enabled, Some(false));
		assert_eq!(depth.depth_compare, Some(CompareFunction::Equal));
		assert_eq!(
			visible.fragment.unwrap().targets[0].as_ref().unwrap().write_mask,
			ColorWrites::ALL
		);
	}
	#[test]
	fn prepass_keeps_camera_depth_and_drops_color_and_receivers() {
		for stage in [Stage::LeafDepth, Stage::WoodDepth] {
			let mut d = super::super::opaque_descriptor(
				"test",
				Default::default(),
				vec![
					BindGroupLayoutDescriptor::new("camera", &[]),
					BindGroupLayoutDescriptor::new("receiver", &[]),
				],
			);
			let vertex = d.vertex.entry_point.clone();
			stage.configure(&mut d);
			assert_eq!(d.layout.len(), 1);
			assert_eq!(d.vertex.entry_point, vertex);
			let z = d.depth_stencil.unwrap();
			assert_eq!(z.depth_compare, Some(CompareFunction::GreaterEqual));
			assert_eq!(z.depth_write_enabled, Some(true));
			assert_eq!(z.format, super::super::CORE_3D_DEPTH_FORMAT);
			if stage == Stage::WoodDepth {
				assert!(d.fragment.is_none());
			} else {
				let cutout = d.fragment.unwrap();
				assert!(cutout.targets.is_empty());
				assert_eq!(cutout.entry_point.as_deref(), Some("prepass_fragment"));
			}
		}
	}

	#[test]
	fn crown_depth_and_color_share_vertex_specialization() {
		let pipeline = |stage: Stage| {
			let mut d = super::super::opaque_descriptor("test", Default::default(), vec![]);
			stage.configure(&mut d);
			d
		};
		let color = pipeline(Stage::CrownVisible);
		assert_eq!(color.vertex.entry_point.as_deref(), Some("crown_vertex"));
		for (stage, entry) in
			[(Stage::BodyDepth, "solid_fragment"), (Stage::FringeDepth, "fringe_fragment")]
		{
			let depth = pipeline(stage);
			assert_eq!(depth.vertex.entry_point, color.vertex.entry_point);
			let f = depth.fragment.unwrap();
			assert_eq!(f.entry_point.as_deref(), Some(entry));
			assert!(f.targets[0].as_ref().unwrap().write_mask.is_empty());
			assert_eq!(depth.depth_stencil.unwrap().depth_write_enabled, Some(true));
		}
		assert_eq!(color.depth_stencil.unwrap().depth_compare, Some(CompareFunction::Equal));
	}
}
