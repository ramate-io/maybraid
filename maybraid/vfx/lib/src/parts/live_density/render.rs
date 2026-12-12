//! Live spatial binning and one integrated density field per effect layer.
use crate::parts::packaged::StaticVolume;
use bevy::{
	mesh::MeshVertexBufferLayoutRef,
	pbr::{MaterialPipeline, MaterialPipelineKey},
	prelude::*,
	render::{
		render_resource::{
			AsBindGroup, CompareFunction, RenderPipelineDescriptor, SpecializedMeshPipelineError,
		},
		storage::ShaderBuffer,
	},
	shader::ShaderRef,
};

const GRID: UVec3 = UVec3::new(16, 8, 16);
const CELLS: usize = 16 * 8 * 16;
pub const MAX_PRIMITIVES: usize = 512;
pub const MAX_PAYLOAD_BYTES: u64 = ((22
	+ MAX_PRIMITIVES * 7
	+ (CELLS + 1).div_ceil(4)
	+ CELLS.div_ceil(4)
	+ (MAX_PRIMITIVES * CELLS).div_ceil(4))
	* 16) as u64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CombinedQuality {
	#[default]
	Default,
	Low,
}
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Style {
	pub color_linear_rgb: [f32; 3],
	pub extinction_per_m: f32,
	pub concentration_variation: f32,
	pub ramp_end_density: f32,
	pub overlap_cap: f32,
	pub offline_light_contrast: f32,
}
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct CombinedMaterial {
	#[texture(0, dimension = "3d")]
	#[sampler(7)]
	pub shoulder: Handle<Image>,
	#[texture(1, dimension = "3d")]
	pub column: Handle<Image>,
	#[texture(2, dimension = "3d")]
	pub swept: Handle<Image>,
	#[texture(3, dimension = "3d")]
	pub billow: Handle<Image>,
	#[texture(4, dimension = "3d")]
	pub curl: Handle<Image>,
	#[texture(5, dimension = "3d")]
	pub trail: Handle<Image>,
	#[texture(6, dimension = "3d")]
	pub cluster: Handle<Image>,
	#[storage(8, read_only)]
	pub payload: Handle<ShaderBuffer>,
	#[texture(9, dimension = "3d")]
	pub field: Handle<Image>,
}
impl Material for CombinedMaterial {
	fn vertex_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/parts/live_density/volume.wesl").into()
	}
	fn fragment_shader() -> ShaderRef {
		Self::vertex_shader()
	}
	fn alpha_mode(&self) -> AlphaMode {
		AlphaMode::Blend
	}
	fn enable_prepass() -> bool {
		false
	}
	fn enable_shadows() -> bool {
		false
	}
	fn specialize(
		_: &MaterialPipeline,
		p: &mut RenderPipelineDescriptor,
		_: &MeshVertexBufferLayoutRef,
		_: MaterialPipelineKey<Self>,
	) -> Result<(), SpecializedMeshPipelineError> {
		p.primitive.cull_mode = None;
		if let Some(depth) = p.depth_stencil.as_mut() {
			depth.depth_write_enabled = Some(false);
			depth.depth_compare = Some(CompareFunction::Always);
		}
		Ok(())
	}
}
#[derive(Clone, Copy, Debug)]
pub struct Primitive {
	pub inverse: Mat4,
	pub masked: bool,
	pub coefficients: Vec4,
	pub parameters: Vec4,
	pub min: Vec3,
	pub max: Vec3,
}
impl Primitive {
	pub fn placed(mut self, placement: Mat4) -> Self {
		self.inverse *= placement.inverse();
		(self.min, self.max) = Self::transformed_bounds(placement, self.min, self.max);
		self
	}
	pub fn rows(self) -> [Vec4; 7] {
		[
			self.inverse.row(0),
			self.inverse.row(1),
			self.inverse.row(2),
			self.coefficients,
			self.parameters,
			self.min.extend(if self.masked { 1. } else { 0. }),
			self.max.extend(0.),
		]
	}
	pub fn transformed_bounds(model: Mat4, min: Vec3, max: Vec3) -> (Vec3, Vec3) {
		let mut a = Vec3::splat(f32::INFINITY);
		let mut b = -a;
		for i in 0..8 {
			let p = Vec3::new(
				if i & 1 == 0 { min.x } else { max.x },
				if i & 2 == 0 { min.y } else { max.y },
				if i & 4 == 0 { min.z } else { max.z },
			);
			let p = model.transform_point3(p);
			a = a.min(p);
			b = b.max(p);
		}
		(a, b)
	}
}
#[derive(Default)]
pub struct Payload {
	pub values: Vec<Vec4>,
	pub references: usize,
	pub max_bin: usize,
}
impl Payload {
	pub fn build(
		&mut self,
		primitives: &[Primitive],
		volumes: [&StaticVolume; 7],
		style: &Style,
		quality: CombinedQuality,
	) {
		self.values.clear();
		self.references = 0;
		self.max_bin = 0;
		let mut min = Vec3::splat(f32::INFINITY);
		let mut max = -min;
		for p in primitives {
			min = min.min(p.min);
			max = max.max(p.max);
		}
		if primitives.is_empty() {
			min = Vec3::ZERO;
			max = Vec3::ONE;
		}
		min -= Vec3::splat(0.12);
		max += Vec3::splat(0.12);
		let extent = (max - min).max(Vec3::splat(0.001));
		max = min + extent;
		self.values.resize(22, Vec4::ZERO);
		self.values[0] = Vec4::new(primitives.len() as f32, 22., 0., 0.);
		self.values[1] = min.extend(if quality == CombinedQuality::Low { 0.06 } else { 0.03 });
		self.values[2] = max.extend(if quality == CombinedQuality::Low { 1. } else { 3. });
		self.values[3] = GRID.as_vec3().extend(0.);
		self.values[4] = Vec3::from_array(style.color_linear_rgb).extend(style.extinction_per_m);
		self.values[5] = Vec4::new(
			style.concentration_variation,
			style.overlap_cap,
			style.ramp_end_density,
			style.offline_light_contrast,
		);
		let cache_size = if quality == CombinedQuality::Low {
			crate::parts::live_density::cache::LOW_SIZE
		} else {
			crate::parts::live_density::cache::MAX_SIZE
		};
		self.values[6] =
			Vec4::new(512., cache_size.x as f32, cache_size.y as f32, cache_size.z as f32);
		for (i, v) in volumes.iter().enumerate() {
			let lo = Vec3::from_array(v.manifest.bounds.min);
			let hi = Vec3::from_array(v.manifest.bounds.max);
			self.values[7 + 2 * i] = lo.extend(v.manifest.density_scale);
			self.values[8 + 2 * i] = (hi - lo).recip().extend(0.);
		}
		for p in primitives {
			self.values.extend(p.rows());
		}
		let mut bins = vec![Vec::new(); CELLS];
		for (index, p) in primitives.iter().enumerate() {
			let lo = (((p.min - min) / extent) * GRID.as_vec3())
				.floor()
				.max(Vec3::ZERO)
				.as_uvec3()
				.min(GRID - UVec3::ONE);
			let hi = (((p.max - min) / extent) * GRID.as_vec3())
				.floor()
				.max(Vec3::ZERO)
				.as_uvec3()
				.min(GRID - UVec3::ONE);
			for z in lo.z..=hi.z {
				for y in lo.y..=hi.y {
					for x in lo.x..=hi.x {
						bins[(x + GRID.x * (y + GRID.y * z)) as usize].push(index as u32);
					}
				}
			}
		}
		let mut offsets = Vec::with_capacity(CELLS + 1);
		let mut indices = Vec::new();
		offsets.push(0);
		let mut grain_starts = Vec::with_capacity(CELLS);
		for mut bin in bins {
			bin.sort_by_key(|&i| primitives[i as usize].parameters.w > 1.5);
			grain_starts.push(
				(indices.len()
					+ bin
						.iter()
						.take_while(|&&i| primitives[i as usize].parameters.w < 1.5)
						.count()) as u32,
			);
			self.max_bin = self.max_bin.max(bin.len());
			indices.extend(bin);
			offsets.push(indices.len() as u32);
		}
		self.references = indices.len();
		let offsets_base = self.values.len();
		Self::pack(&mut self.values, &offsets);
		let grain_base = self.values.len();
		Self::pack(&mut self.values, &grain_starts);
		self.values[3].w = grain_base as f32;
		let indices_base = self.values.len();
		Self::pack(&mut self.values, &indices);
		self.values[0].z = offsets_base as f32;
		self.values[0].w = indices_base as f32;
	}
	fn pack(out: &mut Vec<Vec4>, values: &[u32]) {
		for chunk in values.chunks(4) {
			let mut a = [0.; 4];
			for (i, &v) in chunk.iter().enumerate() {
				a[i] = v as f32;
			}
			out.push(Vec4::from_array(a));
		}
	}
}
