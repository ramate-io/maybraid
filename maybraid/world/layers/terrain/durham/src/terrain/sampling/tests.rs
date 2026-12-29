use super::*;
use sdf::{Ellipse3d, TubeSdf};

#[test]
fn certificate_is_local_and_conservative() {
	let terrain = ComposedTerrain::from_terrain(TerrainSdf::new(1, 500.));
	let near = Aabb3d::from_min_max(Vec3::splat(-2.), Vec3::splat(2.));
	let far = Aabb3d::from_min_max(Vec3::splat(100.), Vec3::splat(105.));
	assert_eq!(terrain.topology(near), SurfaceTopology::Heightfield);
	let bottom = Aabb3d::from_min_max(Vec3::splat(-2100.), Vec3::ZERO);
	assert_eq!(terrain.topology(bottom), SurfaceTopology::Volumetric);
	let tube = TubeSdf::new(
		Vec3::NEG_X * 50.,
		Vec3::X * 50.,
		Ellipse3d { center: Vec3::ZERO, axes: [Vec3::Y, Vec3::Z], radii: Vec2::splat(5.) },
	);
	let carved = terrain.clone().with_tube(tube.clone());
	assert_eq!(carved.topology(near), SurfaceTopology::Volumetric);
	assert_eq!(carved.topology(far), SurfaceTopology::Heightfield);
	let invalid = terrain.with_tube(TubeSdf { ray_end: tube.ray_start, ..tube });
	assert_eq!(invalid.topology(far), SurfaceTopology::Unknown);
}

#[test]
fn hints_respect_world_scale_and_reach_across_the_query_boundary() {
	let domain = SamplingDomain::for_chunk(&CascadeChunk {
		size: 160.,
		res_2: 5,
		..CascadeChunk::unit_chunk()
	});
	let p = Vec2::new(164., 80.);
	assert!(domain.accepts(RefinementHint::point(p, 1., 2.)));
	assert!(!domain.accepts(RefinementHint::point(p, 1., 6.)));
	assert!(!domain.accepts(RefinementHint::point(p * 10., 1., 2.)));
	let rect = RefinementHint::rectangle(Vec2::ONE, Vec2::splat(-1.), 1.);
	assert_eq!(rect.distance(Vec2::ZERO), 0.);
	let ellipse =
		RefinementHint::ellipse(p, Vec2::new(10., 3.), std::f32::consts::FRAC_PI_2, 1., 2.);
	assert_eq!(ellipse.distance(p + Vec2::Y * 10.), 0.);
	assert!((ellipse.distance(p) - 2.).abs() < 0.001);
	assert!(domain.accepts(ellipse));
}

#[test]
fn arbitrary_elevation_producer_can_request_refinement() {
	#[derive(Debug, Clone)]
	struct Peak;
	impl crate::terrain::ElevationModulation for Peak {
		fn modify_elevation(&self, _: &TerrainSdf, h: f32, x: f32, z: f32, _: usize) -> f32 {
			h + (1. - Vec2::new(x, z).length()).max(0.)
		}
		fn refinement_hints(&self, _: SamplingDomain, emit: &mut dyn FnMut(RefinementHint)) {
			emit(RefinementHint::point(Vec2::ZERO, 1., 0.25));
		}
	}
	let mut terrain = TerrainSdf::new(23, 500.);
	terrain.add_elevation_modulation(Box::new(Peak));
	let model = ComposedTerrain::from_terrain(terrain);
	let query = SamplingDomain::for_chunk(&CascadeChunk::unit_chunk());
	assert_eq!(model.refinement_hints(query).len(), 1);
}
