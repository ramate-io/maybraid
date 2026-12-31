//! One shared folded strip lattice for distant trees. The CPU supplies a
//! terrain raster per patch. WESL chooses sites, grows and shades the crowns.
use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::NoAutoAabb;
use bevy::ecs::template::template;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::scene::prelude::{bsn, Scene};

use crate::{BumpOut, BumpOutMaterial};

const SITES: u16 = 12;
const RAW_SIDE: usize = 6;
const MAX_SIDE: usize = 12;
// Integers of at most 24 bits are exactly representable in a float lane.
const MASK_BITS: usize = 24;
const MASK_WORDS: usize = MAX_SIDE * MAX_SIDE / MASK_BITS;
const RASTER_WORDS: usize = RAW_SIDE * RAW_SIDE;

/// Small patches keep exact heights. Wider patches use three unsigned
/// bytes per word, exactly representable as a finite f32 in the existing
/// material. Only the vertex stage unpacks them.
#[derive(Clone)]
pub struct StandPatch {
	wet: [u32; MASK_WORDS],
	words: [f32; MAX_SIDE * MAX_SIDE / 3],
	side: usize,
	low: f32,
	high: f32,
	width: f32,
}

impl StandPatch {
	pub fn sample(width: f32, height_at: impl Fn(f32, f32) -> f32) -> Self {
		Self::sample_with_water(width, |x, z| (height_at(x, z), false))
	}

	pub fn sample_with_water(width: f32, column: impl Fn(f32, f32) -> (f32, bool)) -> Self {
		let mut wet = [0; MASK_WORDS];
		let side = if width <= 160. {
			RAW_SIDE
		} else if width <= 320. {
			9
		} else {
			MAX_SIDE
		};
		let step = width / (side - 1) as f32;
		let mut samples = [0.; MAX_SIDE * MAX_SIDE];
		let mut low = f32::INFINITY;
		let mut high = f32::NEG_INFINITY;
		let heights = &mut samples[..side * side];
		for (i, h) in heights.iter_mut().enumerate() {
			let (bed, water) = column((i % side) as f32 * step, (i / side) as f32 * step);
			*h = bed;
			if water {
				wet[i / MASK_BITS] |= 1 << (i % MASK_BITS);
			}
			low = low.min(*h);
			high = high.max(*h);
		}
		let mut words = [0.; MAX_SIDE * MAX_SIDE / 3];
		if side == RAW_SIDE {
			words[..RASTER_WORDS].copy_from_slice(heights);
		} else if high > low {
			for (dst, triple) in words.iter_mut().zip(heights.chunks_exact(3)) {
				let byte = |v: f32| (((v - low) / (high - low)) * 255.).round() as u32;
				*dst = (byte(triple[0]) | byte(triple[1]) << 8 | byte(triple[2]) << 16) as f32;
			}
		}
		Self { wet, words, side, low, high, width }
	}

	fn material(&self, canopy: &BumpOut) -> BumpOutMaterial {
		let mut material = BumpOutMaterial::from_material_ref(&canopy.material);
		let uniform = &mut material.uniform;
		uniform.scalars[2] =
			Vec4::new(self.width, f32::from(SITES), self.low, (self.high - self.low) / 255.);
		// Heights use scalars[4..7]. The remaining lanes carry the 12x12
		// water mask without allocating another texture or changing the ABI.
		uniform.scalars[3] =
			Vec4::new(self.side as f32, self.wet[0] as f32, self.wet[1] as f32, self.wet[2] as f32);
		uniform.scalars[7] = Vec4::new(
			self.wet[3] as f32,
			self.wet[4] as f32,
			self.wet[5] as f32,
			if self.wet == [0; MASK_WORDS] { 0. } else { 1. },
		);
		for (i, &value) in self.words[..RASTER_WORDS].iter().enumerate() {
			uniform.rasters[5 + i / 12][i / 4 % 3][i % 4] = value;
		}
		for (i, &value) in self.words[RASTER_WORDS..].iter().enumerate() {
			uniform.scalars[4 + i / 4][i % 4] = value;
		}
		material
	}

	/// One short-lived material per resident patch. Never cache unique
	/// terrain heights in the global recipe cache.
	pub fn scene(&self, canopy: &BumpOut, origin: Vec2) -> impl Scene + 'static {
		let material = self.material(canopy);
		// stand_scale tops out at 1.32 times the authored height. The
		// widest folded umbrella also leans across the patch edge
		// (0.57 * 1.49 * 1.45 * 1.32 * 1.32 < 2.15).
		let pad = Vec3::new(2.15, 1.32, 2.15) * canopy.max_vertical_displacement.max(1.0);
		let bounds = Aabb::from_min_max(
			Vec3::new(0., self.low, 0.) - pad,
			Vec3::new(self.width, self.high, self.width) + pad,
		);
		let transform = Transform::from_xyz(origin.x, 0., origin.y);
		bsn! {
			template(move |_ctx| Ok(PendingStand(material.clone())))
			~{transform}
			Visibility::default()
			template(move |_ctx| Ok(bounds))
			template(|_ctx| Ok(NoAutoAabb))
			template(|_ctx| Ok(NotShadowCaster))
		}
	}

	fn template() -> Mesh {
		let mut slots = Vec::with_capacity(usize::from(SITES * SITES * 6));
		let mut indices = Vec::with_capacity(usize::from(SITES * SITES * 12));
		for z in 0..SITES {
			for x in 0..SITES {
				let first = slots.len() as u16;
				for corner in 0..6u16 {
					slots.push([f32::from(x), f32::from(corner), f32::from(z)]);
				}
				for index in [0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5] {
					indices.push(first + index);
				}
			}
		}
		let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
		mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, slots);
		mesh.insert_indices(Indices::U16(indices));
		mesh
	}
}

#[derive(Component)]
struct PendingStand(BumpOutMaterial);

pub(super) fn install(app: &mut App) {
	app.add_systems(Update, resolve_stands);
}

fn resolve_stands(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<BumpOutMaterial>>,
	mut shared: Local<Option<Handle<Mesh>>>,
	patches: Query<(Entity, &PendingStand)>,
) {
	// Stand meshes are already non-casters. Hide only these instances,
	// preserving patch selection, ground sampling and material allocation.
	static HIDE: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
		std::env::var("MAYBRAID_SKIP_CAMERA_DRAWS")
			.is_ok_and(|value| value.split(',').any(|name| name.trim() == "stands"))
	});
	for (entity, patch) in &patches {
		if *HIDE {
			commands.entity(entity).try_insert(Visibility::Hidden);
		}
		let mesh = shared.get_or_insert_with(|| meshes.add(StandPatch::template()));
		commands
			.entity(entity)
			.try_remove::<PendingStand>()
			.try_insert((Mesh3d(mesh.clone()), MeshMaterial3d(materials.add(patch.0.clone()))));
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::BumpOutNeighborhood;

	#[test]
	fn wet_columns_pack_exactly_even_in_the_last_far_cell() {
		let canopy = BumpOut::from_neighborhood(
			BumpOutNeighborhood::uniform(0.31, 9., 0.6, 23., 8.),
			[Color::WHITE],
			Default::default(),
		);
		for width in [160., 320., 640.] {
			let patch = StandPatch::sample_with_water(width, |x, z| (x - z, z > 0.));
			let u = patch.material(&canopy).uniform;
			assert_eq!(u.scalars[7].w, 1.);
			for i in 0..patch.side * patch.side {
				let word = i / MASK_BITS;
				let value = if word < 3 { u.scalars[3][word + 1] } else { u.scalars[7][word - 3] };
				assert_eq!((value as u32 >> (i % MASK_BITS)) & 1, u32::from(i >= patch.side));
			}
		}
	}

	#[test]
	fn terrain_raster_preserves_profile_and_shared_edges() {
		let canopy = BumpOut::from_neighborhood(
			BumpOutNeighborhood::uniform(0.31, 9., 0.6, 23., 8.),
			[Color::WHITE],
			Default::default(),
		);
		let left = StandPatch::sample(160., |x, z| x + z * 2.);
		let right = StandPatch::sample(160., |x, z| x + 160. + z * 2.);
		let l = left.material(&canopy).uniform;
		let r = right.material(&canopy).uniform;
		let original = BumpOutMaterial::from_material_ref(&canopy.material).uniform;
		assert_eq!(l.rasters[..5], original.rasters[..5]);
		assert_eq!(l.scalars[..2], original.scalars[..2]);
		for row in 0..6 {
			let channel = 5 + row / 2;
			let offset = row % 2 * 6;
			assert_eq!(
				l.rasters[channel][(offset + 5) / 4][(offset + 5) % 4],
				r.rasters[channel][offset / 4][offset % 4]
			);
		}
	}

	#[test]
	fn wide_patch_heights_round_trip_through_the_material() {
		let canopy = BumpOut::from_neighborhood(
			BumpOutNeighborhood::uniform(0.31, 9., 0.6, 23., 8.),
			[Color::WHITE],
			Default::default(),
		);
		for (width, side) in [(320., 9usize), (640., 12)] {
			for slope in [0., 0.33] {
				let height = |x: f32, z: f32| -500. + slope * (x + z);
				let patch = StandPatch::sample(width, height);
				let u = patch.material(&canopy).uniform;
				assert_eq!(u.scalars[3].x as usize, side);
				let step = width / (side - 1) as f32;
				for i in 0..side * side {
					let word = i / 3;
					let value = if word < 36 {
						u.rasters[5 + word / 12][word / 4 % 3][word % 4]
					} else {
						u.scalars[4 + (word - 36) / 4][word % 4]
					};
					let byte = (value as u32 >> (8 * (i % 3))) & 255;
					let decoded = u.scalars[2].z + u.scalars[2].w * byte as f32;
					let expected = height((i % side) as f32 * step, (i / side) as f32 * step);
					assert!((decoded - expected).abs() <= u.scalars[2].w * 0.5 + 1e-4);
				}
			}
		}
	}

	#[test]
	fn patches_share_one_template_and_release_pending_components() {
		let mut app = App::new();
		app.init_resource::<Assets<Mesh>>().init_resource::<Assets<BumpOutMaterial>>();
		install(&mut app);
		let a = app.world_mut().spawn(PendingStand(Default::default())).id();
		app.update();
		let b = app.world_mut().spawn(PendingStand(Default::default())).id();
		app.update();
		assert!(!app.world().entity(a).contains::<PendingStand>());
		assert!(app.world().entity(b).contains::<Mesh3d>());
		assert_eq!(app.world().get::<Mesh3d>(a), app.world().get::<Mesh3d>(b));
		assert_eq!(app.world().resource::<Assets<Mesh>>().len(), 1);
		assert_eq!(StandPatch::template().count_vertices(), 12 * 12 * 6);
	}
}
