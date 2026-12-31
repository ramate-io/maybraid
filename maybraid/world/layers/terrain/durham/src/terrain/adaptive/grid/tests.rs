use super::*;

fn tile(size: f32) -> CascadeChunk {
	CascadeChunk { size, res_2: 5, ..CascadeChunk::unit_chunk() }
}

fn assert_conforming(grid: &Grid, size: f32) {
	let mut edges = HashMap::new();
	for &[a, b, c] in &grid.triangles {
		let [u, v, w] = [a, b, c].map(|i| grid.points[i as usize]);
		assert!((v - u).perp_dot(w - u) < 0.);
		for (i, j) in [(a, b), (b, c), (c, a)] {
			*edges.entry((i.min(j), i.max(j))).or_insert(0) += 1;
		}
	}
	for ((i, j), n) in edges {
		let [a, b] = [i, j].map(|k| grid.points[k as usize]);
		let boundary = (a.x == b.x && (a.x == 0. || a.x == size))
			|| (a.y == b.y && (a.y == 0. || a.y == size));
		assert_eq!(n, if boundary { 1 } else { 2 }, "{a:?} to {b:?}");
	}
}

#[test]
fn unhinted_plane_keeps_base_resolution_and_samples_once() -> anyhow::Result<()> {
	let chunk = CascadeChunk { origin: Vec3::new(-64., 100., 32.), ..tile(64.) };
	let height = |p: Vec2| p.x * 3. - p.y;
	let calls = std::cell::Cell::new(0);
	let grid = Grid::build(&chunk, &[], |p| {
		assert!(chunk.column_contains_point(p.extend(0.).xzy()));
		calls.set(calls.get() + 1);
		height(p)
	})
	.ok_or_else(|| anyhow::anyhow!("square chunk"))?;
	let n = chunk.resolution();
	assert_eq!(grid.points.len(), (n + 1).pow(2));
	assert_eq!(grid.heights.len(), grid.points.len());
	assert_eq!(grid.triangles.len(), 2 * n * n);
	assert!(calls.get() <= (2 * n + 1).pow(2));
	for (&point, &actual) in grid.points.iter().zip(&grid.heights) {
		assert_eq!(actual, height(chunk.origin.xz() + point));
	}
	Ok(())
}

#[test]
fn isolated_unhinted_peak_refines_only_its_square() -> anyhow::Result<()> {
	let chunk = tile(320.);
	let peak = Vec2::new(25., 75.);
	let grid = Grid::build(&chunk, &[], |p| (12. - 3. * p.distance(peak)).max(0.))
		.ok_or_else(|| anyhow::anyhow!("square chunk"))?;
	assert!(grid.points.contains(&peak));
	assert_eq!(grid.points.len(), (chunk.resolution() + 1).pow(2) + 1);
	assert_conforming(&grid, chunk.size);
	Ok(())
}

#[test]
fn neighboring_tiles_agree_on_hinted_and_unhinted_edges() -> anyhow::Result<()> {
	let west = tile(448.);
	let east = CascadeChunk { origin: Vec3::X * west.size, ..west };
	let hint = RefinementHint::segment(Vec2::new(0., 38.), Vec2::new(896., 352.), 6., 2., 1.5);
	// A spike on the shared edge has zero error at both adjacent
	// diagonals. Another touches only the western tile's interior.
	let spikes = [Vec2::new(448., 7.), Vec2::new(441., 49.)];
	let border = |tile: &CascadeChunk, x: f32| -> anyhow::Result<Vec<f32>> {
		let grid = Grid::build(tile, &[hint], |p| if spikes.contains(&p) { 20. } else { 0. })
			.ok_or_else(|| anyhow::anyhow!("square chunk"))?;
		assert_conforming(&grid, tile.size);
		let mut values: Vec<_> = grid.points.iter().filter(|p| p.x == x).map(|p| p.y).collect();
		values.sort_by(f32::total_cmp);
		assert!(values.contains(&7.));
		assert!(!values.contains(&49.));
		assert!(values.len() > tile.resolution() + 2);
		Ok(values)
	};
	assert_eq!(border(&west, west.size)?, border(&east, 0.)?);
	Ok(())
}

#[test]
fn narrow_band_between_base_rows_gets_local_detail() -> anyhow::Result<()> {
	let chunk = tile(2560.);
	// The whole band lies between two rows of the flat 80 m grid.
	let hint =
		RefinementHint::segment(Vec2::new(-80., 1240.), Vec2::new(2640., 1240.), 6., 2., 2.5);
	let grid =
		Grid::build(&chunk, &[hint], |_| 0.).ok_or_else(|| anyhow::anyhow!("square chunk"))?;
	let width = chunk.resolution() * DIVISIONS as usize;
	assert_eq!(grid.points.iter().filter(|p| p.y == 1235.).count(), width + 1);
	assert!(grid.points.len() < width.pow(2) / 32);
	assert_conforming(&grid, chunk.size);
	Ok(())
}
