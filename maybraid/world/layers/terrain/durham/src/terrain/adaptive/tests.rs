use super::*;
use crate::water::mesh::WaterMesh;
use bevy::mesh::VertexAttributeValues;
use procedural_common::Bounds2;
use terrain_shaders::ATTRIBUTE_WATER_REST;
use terrain_watersheds::{nodes_from_polyline, HydroComplex, HydroNode, HydroParams};

fn tile(size: f32) -> CascadeChunk {
	CascadeChunk { size, res_2: 5, ..CascadeChunk::unit_chunk() }
}

#[test]
fn far_creek_between_grid_rows_has_wet_vertices_and_finite_normals() -> anyhow::Result<()> {
	let chunk = CascadeChunk { origin: Vec3::NEG_Y * 100., ..tile(2560.) };
	// The entire 12 m channel sits midway between rows on an 80 m grid.
	let z = 1240.;
	let path = [Vec2::new(-200., z), Vec2::new(2760., z)];
	let mut nodes =
		nodes_from_polyline(&path, &[10., 10.], 6., 4., &HydroParams::default(), 0., None);
	HydroNode::apply_river_sections(&mut nodes, &path, 1.0e6, Vec2::ZERO, 42);
	let complex =
		HydroComplex::new(Bounds2::from_xz(0., 0., chunk.size, chunk.size), 1).with_hydro(nodes);
	let mut terrain = TerrainSdf::new(1, 50.);
	let original = terrain.clone();
	let fill = complex.water_fill();
	terrain.add_elevation_modulation(Box::new(complex));
	let grid = terrain.grid(&chunk).ok_or_else(|| anyhow::anyhow!("far grid"))?;
	assert!(Arc::ptr_eq(
		&grid,
		&terrain.clone().grid(&chunk).ok_or_else(|| anyhow::anyhow!("reused"))?
	));
	assert!(!Arc::ptr_eq(
		&grid,
		&original.grid(&chunk).ok_or_else(|| anyhow::anyhow!("original"))?
	));
	// Bound the cost relative to refining the entire tile to 2.5 m.
	assert!(grid.points.len() < (chunk.resolution() * 32).pow(2) / 32);
	let ground = grid.ground(&chunk, WallFaces::ALL);
	let Some(VertexAttributeValues::Float32x3(normals)) = ground.attribute(Mesh::ATTRIBUTE_NORMAL)
	else {
		anyhow::bail!("missing normals");
	};
	for (i, n) in normals.iter().enumerate() {
		assert!(Vec3::from_array(*n).is_normalized(), "normal {i} = {n:?}");
	}
	let water = WaterMesh::new(ComposedWater::compose(terrain, vec![fill]));
	let mesh = water.build_mesh_impl(&chunk).ok_or_else(|| anyhow::anyhow!("water mesh"))?;
	let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
	else {
		anyhow::bail!("missing points");
	};
	let Some(VertexAttributeValues::Float32x4(rest)) = mesh.attribute(ATTRIBUTE_WATER_REST) else {
		anyhow::bail!("missing rest attributes");
	};
	let mut wet = vec![false; chunk.resolution() + 1];
	for (p, r) in points.iter().zip(rest) {
		if r[3] > 0. {
			let column = water
				.water
				.column_at(p[0], p[2])
				.ok_or_else(|| anyhow::anyhow!("dry column under free water"))?;
			assert!((column.surface - (p[1] + chunk.origin.y)).abs() < 0.001);
			assert!((column.depth() - r[3]).abs() < 0.001);
			wet[(p[0] / 80.).round() as usize] = true;
		}
	}
	assert!(wet.into_iter().all(|v| v));
	Ok(())
}

#[test]
fn tube_carve_keeps_cpu_volume_geometry() -> anyhow::Result<()> {
	use sdf::{Ellipse3d, TubeSdf};
	let chunk = CascadeChunk { origin: Vec3::splat(-32.), ..tile(64.) };
	let tube = TubeSdf::new(
		Vec3::NEG_X * 50.,
		Vec3::X * 50.,
		Ellipse3d { center: Vec3::ZERO, axes: [Vec3::Y, Vec3::Z], radii: Vec2::splat(5.) },
	);
	let terrain = Arc::new(ComposedTerrain::from_terrain(TerrainSdf::new(1, 10.)).with_tube(tube));
	let fallback = CpuShotBuilder::new(terrain.clone())
		.build_mesh_impl(&chunk)
		.ok_or_else(|| anyhow::anyhow!("missing reference geometry"))?;
	let actual = TerrainMeshBuilder::new(terrain)
		.build_mesh_impl(&chunk)
		.ok_or_else(|| anyhow::anyhow!("missing carved geometry"))?;
	assert_eq!(
		actual.attribute(Mesh::ATTRIBUTE_POSITION),
		fallback.attribute(Mesh::ATTRIBUTE_POSITION)
	);
	assert_eq!(
		actual.indices().map(|i| i.iter().collect::<Vec<_>>()),
		fallback.indices().map(|i| i.iter().collect::<Vec<_>>())
	);
	Ok(())
}
