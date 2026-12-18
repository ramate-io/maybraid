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
const HEIGHT_SIDE: usize = 6;

/// World-space terrain samples in the last three unused raster channels.
#[derive(Clone)]
pub struct StandPatch {
	height: [f32; HEIGHT_SIDE * HEIGHT_SIDE],
	width: f32,
}

impl StandPatch {
	pub fn sample(width: f32, height_at: impl Fn(f32, f32) -> f32) -> Self {
		let step = width / (HEIGHT_SIDE - 1) as f32;
		let height = std::array::from_fn(|i| {
			height_at((i % HEIGHT_SIDE) as f32 * step, (i / HEIGHT_SIDE) as f32 * step)
		});
		Self { height, width }
	}

	fn material(&self, canopy: &BumpOut) -> BumpOutMaterial {
		let mut material = BumpOutMaterial::from_material_ref(&canopy.material);
		let uniform = &mut material.uniform;
		uniform.scalars[2] = Vec4::new(self.width, f32::from(SITES), 0., 0.);
		for (i, h) in self.height.iter().enumerate() {
			uniform.rasters[5 + i / 12][i / 4 % 3][i % 4] = *h;
		}
		material
	}

	/// One short-lived material per resident patch. Never cache unique
	/// terrain heights in the global recipe cache.
	pub fn scene(&self, canopy: &BumpOut, origin: Vec2) -> impl Scene + 'static {
		let material = self.material(canopy);
		let low = self.height.iter().copied().fold(f32::INFINITY, f32::min);
		let high = self.height.iter().copied().fold(f32::NEG_INFINITY, f32::max);
		let pad = Vec3::splat(canopy.max_vertical_displacement.max(1.0));
		let bounds = Aabb::from_min_max(
			Vec3::new(0., low, 0.) - pad,
			Vec3::new(self.width, high, self.width) + pad,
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
