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
fn shared_edges_match_and_every_interior_edge_is_paired() {
	let reach = ReachSegment { a: Vec2::new(0., 38.), b: Vec2::new(890., 352.), half_width: 6. };
	let west = tile(445.);
	let east = CascadeChunk { origin: Vec3::X * west.size, ..west };
	let border = |tile: &CascadeChunk, x: f32| {
		let grid = Grid::for_reaches(tile, std::iter::once(&reach)).unwrap();
		let mut edges = HashMap::new();
		for [a, b, c] in grid.triangles {
			let [u, v, w] = [a, b, c].map(|i| grid.points[i as usize]);
			assert!((v - u).perp_dot(w - u) < 0.);
			for (i, j) in [(a, b), (b, c), (c, a)] {
				*edges.entry((i.min(j), i.max(j))).or_insert(0) += 1;
			}
		}
		for ((i, j), n) in edges {
			let [a, b] = [i, j].map(|k| grid.points[k as usize]);
			let boundary = (a.x == b.x && (a.x == 0. || a.x == tile.size))
				|| (a.y == b.y && (a.y == 0. || a.y == tile.size));
			assert_eq!(n, if boundary { 1 } else { 2 }, "{a:?} to {b:?}");
		}
		let mut values: Vec<_> = grid.points.iter().filter(|p| p.x == x).map(|p| p.y).collect();
		values.sort_by(f32::total_cmp);
		assert!(values.len() > tile.resolution() + 1);
		values
	};
	assert_eq!(border(&west, west.size), border(&east, 0.));
}

#[test]
fn far_creek_between_grid_rows_has_wet_vertices_and_finite_normals() {
	let chunk = tile(2560.);
	// The entire 12 m channel sits midway between rows on an 80 m grid.
	let z = 1240.;
	let path = [Vec2::new(-200., z), Vec2::new(2760., z)];
	let mut nodes =
		nodes_from_polyline(&path, &[10., 10.], 6., 4., &HydroParams::default(), 0., None);
	HydroNode::apply_river_sections(&mut nodes, &path, 1.0e6, Vec2::ZERO, 42);
	let complex =
		HydroComplex::new(Bounds2::from_xz(0., 0., chunk.size, chunk.size), 1).with_hydro(nodes);
	let mut terrain = TerrainSdf::new(1, 1.);
	assert!(Grid::new(&terrain, &chunk).is_none());
	let fill = complex.water_fill();
	terrain.add_elevation_modulation(Box::new(complex));
	let grid = Grid::new(&terrain, &chunk).unwrap();
	// Bound the cost relative to refining the entire tile to 2.5 m.
	assert!(grid.points.len() < (chunk.resolution() * DIVISIONS as usize).pow(2) / 32);
	let ground = grid.ground(&terrain, &chunk, WallFaces::ALL);
	let Some(VertexAttributeValues::Float32x3(normals)) = ground.attribute(Mesh::ATTRIBUTE_NORMAL)
	else {
		panic!("missing normals");
	};
	for (i, n) in normals.iter().enumerate() {
		assert!(Vec3::from_array(*n).is_normalized(), "normal {i} = {n:?}");
	}
	let water = WaterMesh::new(ComposedWater::compose(terrain, vec![fill]));
	let mesh = water.build_mesh_impl(&chunk).unwrap();
	let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
	else {
		panic!("missing points");
	};
	let Some(VertexAttributeValues::Float32x4(rest)) = mesh.attribute(ATTRIBUTE_WATER_REST) else {
		panic!("missing rest attributes");
	};
	let mut wet = vec![false; chunk.resolution() + 1];
	for (p, r) in points.iter().zip(rest) {
		if r[3] > 0. {
			wet[(p[0] / 80.).round() as usize] = true;
		}
	}
	assert!(wet.into_iter().all(|v| v));
}
