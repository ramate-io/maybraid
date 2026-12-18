//! One immutable pair of filterable scalar lattices for all trees and views.
//! Use the original signed hash coordinates around zero, wrapping at the
//! boundary. No per-species or per-patch textures are allocated.
use bevy::prelude::{IVec2, IVec3};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderDevice, RenderQueue};
use vegetation_shaders::wesl::hash::{hash_lattice, volume_lattice};

pub(super) struct Paint {
	pub plane: TextureView,
	pub volume: TextureView,
	pub sampler: Sampler,
}

fn lattice(side: i32, volume: bool) -> Vec<u8> {
	let depth = if volume { side } else { 1 };
	let signed = |v| if v >= side * 3 / 4 { v - side } else { v };
	let mut data = Vec::with_capacity((side * side * depth) as usize);
	for z in 0..depth {
		for y in 0..side {
			for x in 0..side {
				let value = if volume {
					volume_lattice(IVec3::new(signed(x), signed(y), signed(z)))
				} else {
					hash_lattice(IVec2::new(signed(x), signed(y)))
				};
				data.push((value * 255.).round() as u8);
			}
		}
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
		Self {
			plane: create(256, false),
			volume: create(96, true),
			sampler: device.create_sampler(&SamplerDescriptor {
				address_mode_u: AddressMode::Repeat,
				address_mode_v: AddressMode::Repeat,
				address_mode_w: AddressMode::Repeat,
				mag_filter: FilterMode::Linear,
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

pub fn core(samples: u32) -> bool {
	samples == 1 && MODE.as_str() == "core"
}

impl Stage {
	pub fn for_view(foliage: bool, samples: u32) -> Self {
		Self::choose(foliage, samples, &MODE)
	}

	fn choose(foliage: bool, samples: u32, mode: &str) -> Self {
		if !foliage {
			return Self::Wood;
		}
		match mode {
			"reference" => Self::Reference,
			"single" => Self::Single,
			"" | "depth" | "core" if samples == 1 => Self::Visible,
			_ => Self::Single,
		}
	}

	pub fn draw_count(self) -> u32 {
		super::TREE_LOD_COUNT as u32 * if self == Self::Visible { 2 } else { 1 }
	}

	pub fn configure(self, d: &mut RenderPipelineDescriptor) {
		let Some(f) = d.fragment.as_mut() else { return };
		let mask = vegetation_grass_field::GroveDrawMask::camera();
		if matches!(self, Self::BodyDepth | Self::FringeDepth | Self::CrownVisible) {
			let core = bevy::shader::ShaderDefVal::Bool("TREE_CORE".into(), true);
			d.vertex.entry_point = Some("crown_vertex".into());
			f.shader_defs.push(core);
		}
		match self {
			Self::Wood => {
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
