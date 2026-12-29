//! Optional visual cover for the graded centerline. The terrain pad still owns
//! support. A scene child (generational Entity) owns each resident transform.
use crate::OldCityMarketCorridor;
use bevy::prelude::*;
use building_components::panels::{roll_along_slope, yaw_along_xz};
use building_shaders::{
	paving::{PavingMaterial, PavingPatch, PavingPlugin},
	UrbanSurfaceUniform, RECIPE_STONE,
};
use material_ref::MaterialRef;

impl OldCityMarketCorridor {
	/// Segment order, then increasing distance from its start. Each top face
	/// lies 12 mm above the surveyed grade. Share the cross slope with the pad.
	pub fn paving(&self) -> Vec<PavingPatch> {
		if self.path.len() != self.levels.len()
			|| !self.half_width.is_finite()
			|| self.half_width <= 0.
		{
			return vec![];
		}
		let mut patches = Vec::new();
		for (pair, heights) in self.path.windows(2).zip(self.levels.windows(2)) {
			let start = Vec3::new(pair[0].x, heights[0], pair[0].y);
			let end = Vec3::new(pair[1].x, heights[1], pair[1].y);
			let d = end - start;
			let run = (pair[1] - pair[0]).length();
			if !d.is_finite() || !(0.1..=512.).contains(&run) || d.y.abs() > run * 0.121 {
				continue;
			}
			let rotation = Quat::from_rotation_y(yaw_along_xz(d.x, d.z))
				* Quat::from_rotation_z(roll_along_slope(d.x, d.y, d.z));
			let n = (run / 5.).round().max(1.) as usize;
			for i in 0..n {
				let surface = start.lerp(end, (i as f32 + 0.5) / n as f32) + Vec3::Y * 0.012;
				patches.push(PavingPatch(Transform {
					translation: surface - rotation * Vec3::Y * 0.055,
					rotation,
					scale: Vec3::new(d.length() / n as f32, 0.11, self.half_width * 2.),
				}));
			}
		}
		patches
	}
}

pub fn dressed_stone() -> MaterialRef {
	MaterialRef::named(RECIPE_STONE)
		.with_palette([Color::srgb(0.69, 0.57, 0.44), Color::srgb(0.49, 0.42, 0.34)])
}

#[derive(Component, Clone, Copy)]
pub struct MarketPaving;

pub struct MarketPavingPlugin;
impl Plugin for MarketPavingPlugin {
	fn build(&self, app: &mut App) {
		app.add_plugins(PavingPlugin).add_systems(Update, admit);
	}
}

type SharedPaving = (Handle<Mesh>, Handle<PavingMaterial>);

fn admit(
	mut commands: Commands,
	patches: Query<Entity, Added<MarketPaving>>,
	mut shared: Local<Option<SharedPaving>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<PavingMaterial>>,
) -> Result {
	if patches.is_empty() {
		return Ok(());
	}
	if shared.is_none() {
		let params = UrbanSurfaceUniform::from_material_ref(&dressed_stone());
		*shared =
			Some((meshes.add(PavingPatch::mesh()?), materials.add(PavingMaterial { params })));
	}
	if let Some((mesh, material)) = shared.as_ref() {
		for entity in &patches {
			commands
				.entity(entity)
				.try_insert((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
		}
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn top_faces_follow_grade_in_both_directions() {
		for sign in [-1., 1.] {
			let lane = OldCityMarketCorridor {
				path: vec![Vec2::ZERO, Vec2::new(24., 32.) * sign],
				levels: vec![4., 4. + 3. * sign],
				half_width: 3.5,
			};
			let patches = lane.paving();
			assert_eq!(patches.len(), 8);
			for (i, patch) in patches.iter().enumerate() {
				for offset in [0., 1.] {
					let point = patch.0.transform_point(Vec3::new(offset - 0.5, 0.5, 0.));
					let expected = Vec3::Y * 4.012
						+ Vec3::new(24., 3., 32.) * sign * ((i as f32 + offset) / 8.);
					assert!(point.distance(expected) < 1e-4);
				}
			}
		}
	}

	#[test]
	fn an_ungraded_gap_gets_no_visual_cover() {
		let mut lane = OldCityMarketCorridor {
			path: vec![Vec2::ZERO, Vec2::X],
			levels: vec![0.],
			half_width: 1.,
		};
		assert!(lane.paving().is_empty());
		lane.levels.push(3.);
		assert!(lane.paving().is_empty());
	}

	#[test]
	fn patch_retirement_preserves_neighbors_and_reuses_assets() -> anyhow::Result<()> {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, AssetPlugin::default()))
			.init_asset::<Mesh>()
			.init_asset::<PavingMaterial>()
			.add_systems(Update, admit);
		let a = app.world_mut().spawn((MarketPaving, Transform::IDENTITY)).id();
		let b = app.world_mut().spawn((MarketPaving, Transform::from_xyz(5., 0., 0.))).id();
		app.update();
		let handles = |app: &App, entity: Entity| -> anyhow::Result<_> {
			let e = app.world().get_entity(entity)?;
			let mesh = e.get::<Mesh3d>().ok_or_else(|| anyhow::anyhow!("no mesh"))?;
			let mat = e
				.get::<MeshMaterial3d<PavingMaterial>>()
				.ok_or_else(|| anyhow::anyhow!("no material"))?;
			Ok((mesh.id(), mat.id()))
		};
		let initial = handles(&app, b)?;
		assert_eq!(handles(&app, a)?, initial);
		app.world_mut().entity_mut(a).insert(Visibility::Hidden);
		app.update();
		assert_eq!(handles(&app, a)?, initial);
		app.world_mut().despawn(a);
		let c = app.world_mut().spawn((MarketPaving, Transform::IDENTITY)).id();
		app.update();
		assert!(app.world().get_entity(a).is_err());
		assert_ne!(a, c);
		assert_eq!(handles(&app, b)?, initial);
		assert_eq!(handles(&app, c)?, initial);
		Ok(())
	}
}
