//! Wind-aligned, walkable sand relief. One indexed surface per detail owner,
//! shared by terrain presentation, fixed colliders and distant queries.
use super::*;
use bevy::{
	asset::RenderAssetUsages,
	mesh::{Indices, PrimitiveTopology},
};
use durham::TerrainMeshAssets;
use lod::hcsg::HcsgStorage;
use std::{collections::BTreeSet, sync::Arc};

/// World integration supplies the fraction of open sand at a patch center.
#[derive(Resource)]
pub struct SandCover(pub fn(&HcsgStorage, Vec2) -> Result<f32, Pending>);

#[derive(Debug, Clone, PartialEq)]
pub struct Dunes {
	pub id: FeatureId,
	pub(crate) root: Vec3,
	pub(crate) vertices: Vec<Vec3>,
	pub(crate) triangles: Vec<[u32; 3]>,
}

// Uneven spacing sharpens the crest while leaving a long windward ramp.
const PROFILE: [(f32, f32); 11] = [
	(-1., 0.),
	(-0.80, 0.05),
	(-0.54, 0.22),
	(-0.24, 0.51),
	(0.05, 0.82),
	(0.22, 0.97),
	(0.29, 1.),
	(0.35, 0.95),
	(0.67, 0.36),
	(0.84, 0.10),
	(1., 0.),
];
const ROWS: usize = 25;

// A local minimum keeps the broad crests one owner apart. Use a separate
// candidate so the lottery doesn't select for a particular ridge shape.
pub(crate) fn ridge_site(world: u32, owner: Owner) -> bool {
	let rank = |owner| FeatureId { world, owner, recipe: Recipe::Dune, candidate: 4 }.seed();
	let score = rank(owner);
	for x in -1..=1 {
		for z in -1..=1 {
			if (x, z) != (0, 0) && rank((owner.0 + x, owner.1 + z)) <= score {
				return false;
			}
		}
	}
	true
}

// The farthest bed tap is within hypot(88, 52 * 1.1) m of the centre.
pub(crate) const RIDGE_APRON: f32 = 60.;

impl Dunes {
	pub(crate) fn generate(
		world: u32,
		owner: Owner,
		cover: f32,
		broad: bool,
		mut sample: impl FnMut(Vec2) -> Samples,
		exclusions: &[RockExclusion],
	) -> Result<Option<Self>, Pending> {
		let id = FeatureId { world, owner, recipe: Recipe::Dune, candidate: 0 };
		let p = origin(owner);
		let mut field = Self { id, root: Vec3::ZERO, vertices: Vec::new(), triangles: Vec::new() };
		// Some owners carry a single long sinuous ridge in place of two
		// isolated crescents. Stagger the crests along the wind, leaving
		// broad corridors and smaller drifts in their lee.
		let ridge_lane = crate::recipe::rand(id.seed(), 11);
		let side = u32::from(ridge_lane > 0.5);
		for candidate in 0..(if broad { 1 } else { 4 }) {
			let ridge = broad || (ridge_lane - 0.5).abs() > 0.14 && candidate % 2 == side;
			if ridge && candidate >= 2 {
				continue;
			}
			let site = FeatureId { candidate, ..id };
			let r = |lane| crate::recipe::rand(site.seed(), lane);
			if !broad && r(0) >= cover * if ridge { 1. } else { 0.76 } {
				continue;
			}
			let (depth, width, height, yaw) = if broad {
				let depth = 46. + 6. * r(3);
				(depth, 77. + 11. * r(4), depth * (0.255 + 0.03 * r(5)), 0.20 + 0.15 * r(6))
			} else {
				let depth = if ridge { 15. + 7. * r(3) } else { 6. + 11. * r(3) };
				let width = if ridge { 35. + 11. * r(4) } else { 10. + 18. * r(4) };
				(depth, width, depth * (0.17 + 0.10 * r(5)), 0.35 + 0.48 * (r(6) - 0.5))
			};
			let axis = Vec2::from_angle(yaw);
			let center = p + SIDE * 0.5;
			let center = if broad {
				center
			} else {
				let lane = if ridge { 0.5 } else { (candidate / 2) as f32 };
				let quadrant = Vec2::new((candidate % 2) as f32, lane);
				let offset = (quadrant - 0.5) * (SIDE * 0.5) + (Vec2::new(r(1), r(2)) - 0.5) * 30.;
				// Include all bed taps in the owner's 10 m apron, even on a
				// diagonal ridge. The distant query uses the same padded bounds.
				let limit = Vec2::splat(SIDE * 0.5 + 9.)
					- axis.abs() * (depth * 1.1)
					- axis.perp().abs() * width;
				center + offset.clamp(-limit, limit)
			};
			// A conservative footprint for development and graded-skirt clearance.
			let bounds = Block {
				id: site,
				center: Vec3::new(center.x, 0., center.y),
				half: Vec3::new(depth * 1.12, height, width),
				yaw,
				dip: 0.,
				tone: 0.,
				water_level: None,
				support: 0.,
			};
			if exclusions.iter().any(|exclude| exclude(&bounds)) {
				continue;
			}
			// Sample the bed on the worker, before adding any faces. Discard the
			// whole crescent at water, cliffs or a sharp break in the substrate.
			let Some(bed) = Bed::gather(center, axis, depth, width, &mut sample)? else {
				continue;
			};
			if field.vertices.is_empty() {
				field.root = Vec3::new(p.x, bed.0[2][2], p.y);
			}
			let start = field.vertices.len() as u32;
			let stride = PROFILE.len() as u32;
			let bend = 0.63 + 0.18 * r(7);
			let phase = r(8) * std::f32::consts::TAU;
			let skew = (r(9) - 0.5) * 0.62;
			for row in 0..ROWS {
				let v = 2. * row as f32 / (ROWS - 1) as f32 - 1.;
				let taper = 1. - v * v;
				let wave = (v * 5.4 + phase).sin();
				let (shift, breadth, rise) = if ridge {
					(
						if broad { 0.15 * wave + 0.05 * v } else { 0.27 * wave + 0.10 * v },
						if broad { 0.85 - 0.06 * wave.abs() } else { 0.72 - 0.12 * wave.abs() },
						(1. - v.powi(4)) * (0.78 + 0.22 * (v * 6.8 + phase).cos()),
					)
				} else {
					(
						bend * v * v + 0.18 * wave * taper,
						0.24 + 0.66 * taper,
						taper * (1. + skew * v),
					)
				};
				for (column, (u, h)) in PROFILE.into_iter().enumerate() {
					// Taper both horns and sweep them downwind. Keep a nonzero
					// width at the buried tips so every triangle is well formed.
					let along = u * breadth + shift;
					let xz = center + axis * (depth * along) + axis.perp() * (width * v);
					let skirt = 0.07 + 0.28 * (1. - taper * (1. - u * u)).powi(4);
					let y = bed.height(along / 1.1, v) + height * h * rise - skirt;
					field.vertices.push(Vec3::new(xz.x, y, xz.y) - field.root);
					if row > 0 && column > 0 {
						let i = start + row as u32 * stride + column as u32;
						field
							.triangles
							.extend([[i - stride - 1, i - 1, i], [i - stride - 1, i, i - stride]]);
					}
				}
			}
		}
		Ok((!field.vertices.is_empty()).then_some(field))
	}

	fn mesh(&self) -> Mesh {
		let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
			.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.vertices.clone())
			.with_inserted_attribute(
				Mesh::ATTRIBUTE_UV_0,
				self.vertices.iter().map(|v| v.xz().to_array()).collect::<Vec<_>>(),
			)
			.with_inserted_indices(Indices::U32(
				self.triangles.iter().flatten().copied().collect(),
			));
		mesh.compute_smooth_normals();
		mesh
	}
}

struct Bed([[f32; 5]; 5]);
impl Bed {
	fn gather(
		center: Vec2,
		axis: Vec2,
		depth: f32,
		width: f32,
		sample: &mut impl FnMut(Vec2) -> Samples,
	) -> Result<Option<Self>, Pending> {
		let mut heights = [[0.; 5]; 5];
		for z in 0..5 {
			for x in 0..5 {
				let dx = depth * 0.55;
				let dz = width * 0.5;
				let p =
					center + axis * (dx * (x as f32 - 2.)) + axis.perp() * (dz * (z as f32 - 2.));
				let s = sample(p)?;
				if s.water.is_some()
					|| (x > 0 && (s.bed - heights[z][x - 1]).abs() > dx * 0.29)
					|| (z > 0 && (s.bed - heights[z - 1][x]).abs() > dz * 0.29)
				{
					return Ok(None);
				}
				heights[z][x] = s.bed;
			}
		}
		Ok(Some(Self(heights)))
	}

	fn height(&self, u: f32, v: f32) -> f32 {
		let p = Vec2::new(u, v) * 2. + 2.;
		let x = (p.x as usize).min(3);
		let z = (p.y as usize).min(3);
		let row = |i: usize| self.0[i][x].lerp(self.0[i][x + 1], p.x - x as f32);
		row(z).lerp(row(z + 1), p.y - z as f32)
	}
}

#[derive(Component)]
pub(crate) struct DuneMesh(Arc<Patch>);

pub(crate) fn present(
	mut commands: Commands,
	field: Res<RockField>,
	terrain: Option<Res<TerrainMeshAssets>>,
	meshes: Option<ResMut<Assets<Mesh>>>,
	existing: Query<(Entity, &DuneMesh)>,
	mut revision: Local<Option<u64>>,
) {
	let (Some(terrain), Some(mut meshes)) = (terrain, meshes) else { return };
	if *revision == Some(field.revision) && !terrain.is_changed() {
		return;
	}
	let mut kept = BTreeSet::new();
	for (entity, DuneMesh(patch)) in existing.iter() {
		if field.patches.get(&patch.owner).is_some_and(|p| Arc::ptr_eq(p, patch)) {
			kept.insert(patch.owner);
			if terrain.is_changed() {
				commands.entity(entity).insert(MeshMaterial3d(terrain.material.clone()));
			}
		} else {
			commands.entity(entity).try_despawn();
		}
	}
	for (key, patch) in &field.patches {
		let Some(dunes) = &patch.dunes else { continue };
		if !kept.contains(key) {
			commands.spawn((
				DuneMesh(patch.clone()),
				Mesh3d(meshes.add(dunes.mesh())),
				MeshMaterial3d(terrain.material.clone()),
				Transform::from_translation(dunes.root),
			));
		}
	}
	*revision = Some(field.revision);
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn dry_slopes_have_repeatable_upward_faces_and_buried_edges() -> anyhow::Result<()> {
		let key = (-12, 32);
		let bed = |p: Vec2| 620. + (p - origin(key)).dot(Vec2::new(0.03, -0.04));
		let generate = || {
			Dunes::generate(42, key, 1., false, |p| Ok(Surface { bed: bed(p), water: None }), &[])
		};
		let sand = generate()
			.map_err(|e| anyhow::anyhow!("{e:?}"))?
			.ok_or_else(|| anyhow::anyhow!("expected sand on a gentle slope"))?;
		assert_eq!(generate(), Ok(Some(sand.clone())));
		assert_eq!(sand.mesh().count_vertices(), sand.vertices.len());
		for [a, b, c] in &sand.triangles {
			let p = |i: &u32| sand.vertices[*i as usize];
			assert!((p(b) - p(a)).cross(p(c) - p(a)).y > 0.);
		}
		let stride = PROFILE.len();
		for (i, local) in sand.vertices.iter().enumerate() {
			let p = sand.root + *local;
			let row = (i / stride) % ROWS;
			let column = i % stride;
			if row == 0 || row == ROWS - 1 || column == 0 || column == stride - 1 {
				assert!(p.y < bed(p.xz()));
			}
			assert!((p.xz() - origin(key) - SIDE * 0.5).abs().max_element() < SIDE * 0.5 + 10.);
		}
		Ok(())
	}

	#[test]
	fn reject_flooded_steep_and_reserved_sites_and_defer_missing_beds() {
		let dry = Surface { bed: 0., water: None };
		let place =
			|sample: fn(Vec2) -> Samples| Dunes::generate(42, (-12, 32), 1., false, sample, &[]);
		assert_eq!(place(|_| Err(Pending::Busy)), Err(Pending::Busy));
		assert_eq!(place(|_| Ok(Surface { bed: 0., water: Some(1.) })), Ok(None));
		assert_eq!(place(|p| Ok(Surface { bed: p.x, water: None })), Ok(None));
		assert_eq!(
			Dunes::generate(42, (-12, 32), 1., false, |_| Ok(dry), &[Box::new(|_| true)]),
			Ok(None)
		);
	}
}
