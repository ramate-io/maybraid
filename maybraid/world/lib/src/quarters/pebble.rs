//! A surface net for the one irregular shell in the market. Build two
//! reusable templates in local space. No voxel data lives on the houses.
use super::*;
use bevy::{
	asset::RenderAssetUsages,
	mesh::{Indices, PrimitiveTopology},
};
use urbanization_developments::quarters::RiverHouse;

pub(super) fn mesh(coarse: bool) -> Mesh {
	let n = if coarse { 40 } else { 58 };
	let row = n + 1;
	let stride = [1, row, row * row];
	let len = row * row * row;
	let point = |i: usize| {
		let xyz = vec3((i % row) as f32, ((i / row) % row) as f32, (i / (row * row)) as f32);
		xyz * (2. / n as f32) - Vec3::ONE
	};
	let field: Vec<_> = (0..len)
		.map(|i| RiverHouse::field(RiverHouse::OFFSET + point(i) * RiverHouse::HALF))
		.collect();
	let mut ids = vec![u32::MAX; len];
	let mut positions = Vec::new();
	let mut indices = Vec::new();
	for z in 0..n {
		for y in 0..n {
			for x in 0..n {
				let cell = x + y * row + z * row * row;
				let corners = [
					0,
					1,
					row,
					row + 1,
					row * row,
					row * row + 1,
					row * row + row,
					row * row + row + 1,
				]
				.map(|d| cell + d);
				let solid = |i: usize| field[i] < 0.;
				if corners.iter().all(|&i| solid(i) == solid(cell)) {
					continue;
				}
				// Place one vertex at the mean of the crossings on
				// the twelve edges of this cell.
				let mut sum = Vec3::ZERO;
				let mut count = 0.;
				for (axis, step) in stride.into_iter().enumerate() {
					for (k, &a) in corners.iter().enumerate() {
						if k & (1 << axis) != 0 {
							continue;
						}
						let b = a + step;
						if solid(a) != solid(b) {
							let t = field[a] / (field[a] - field[b]);
							sum += point(a).lerp(point(b), t);
							count += 1.;
						}
					}
				}
				ids[cell] = positions.len() as u32;
				positions.push(sum / count);
				// The other three cells touching each outgoing edge
				// precede this one in X/Y/Z order. Wind towards the air.
				for (axis, step) in stride.into_iter().enumerate() {
					if solid(cell) == solid(cell + step) {
						continue;
					}
					let a = stride[(axis + 1) % 3];
					let b = stride[(axis + 2) % 3];
					let [i, j, k, l] = [cell, cell - a, cell - a - b, cell - b].map(|v| ids[v]);
					if solid(cell) {
						indices.extend([i, j, k, i, k, l]);
					} else {
						indices.extend([i, k, j, i, l, k]);
					}
				}
			}
		}
	}
	let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
	mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; positions.len()]);
	mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
	mesh.insert_indices(Indices::U32(indices));
	mesh.compute_smooth_normals();
	mesh
}

#[test]
fn stone_is_one_closed_shell_with_three_openings_at_both_resolutions() {
	use bevy::mesh::VertexAttributeValues;
	use std::collections::HashMap;
	for coarse in [false, true] {
		let mesh = mesh(coarse);
		let Some(VertexAttributeValues::Float32x3(points)) =
			mesh.attribute(Mesh::ATTRIBUTE_POSITION)
		else {
			panic!("missing positions")
		};
		let Some(Indices::U32(indices)) = mesh.indices() else { panic!("missing triangles") };
		let mut edges = HashMap::new();
		let mut links = vec![vec![]; points.len()];
		for tri in indices.chunks_exact(3) {
			let [a, b, c] = [0, 1, 2].map(|j| Vec3::from(points[tri[j] as usize]));
			assert!((b - a).cross(c - a).length_squared() > 1e-15);
			for j in 0..3 {
				let (a, b) = (tri[j], tri[(j + 1) % 3]);
				links[a as usize].push(b as usize);
				let entry = edges.entry((a.min(b), a.max(b))).or_insert((0, 0));
				entry.0 += 1;
				entry.1 += if a < b { 1 } else { -1 };
			}
		}
		let mut stack = vec![0];
		let mut visited = vec![false; points.len()];
		while let Some(i) = stack.pop() {
			if !visited[i] {
				visited[i] = true;
				stack.extend(links[i].iter().copied());
			}
		}
		assert!(visited.iter().all(|&hit| hit));
		assert!(
			edges.values().all(|&e| e == (2, 0)),
			"open or non-manifold edge at coarse={coarse}"
		);
		// Two independent tunnels between three outside openings.
		let faces = indices.len() / 3;
		eprintln!("River boulder coarse={coarse}: {} vertices, {faces} triangles", points.len());
		assert_eq!(points.len() + faces + 2, edges.len());
	}
}
