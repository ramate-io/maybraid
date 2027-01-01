//! Shared swept silhouettes. A profile is swept through rings, keeping
//! the cap vertices separate so the rim does not smooth into the wall.
use bevy::{
	asset::RenderAssetUsages,
	mesh::{Indices, PrimitiveTopology},
	prelude::*,
};
use std::f32::consts::PI;
use urbanization_developments::quarters::HornSkin;

/// The front (+Z) breaks into two unequal facets with a narrow polished
/// arris. Intersect the rising edges with one oblique plane, keeping the
/// walls planar even when a deep stone tapers to a scalpel-thin end.
pub(super) fn shard() -> Mesh {
	let foot = [
		(-0.44, -0.5),
		(0.42, -0.5),
		(0.5, -0.39),
		(0.5, 0.14),
		(0.29, 0.46),
		(0.22, 0.5),
		(-0.43, 0.21),
		(-0.5, 0.1),
		(-0.5, -0.37),
	]
	.map(|(x, z)| vec3(x, -0.5, z));
	let crown = foot.map(|p| {
		let h = 0.72 + 0.43 * p.x + 0.18 * p.z;
		let t = h / (1. + 0.16 * (h - 0.72));
		vec3(p.x * (1. - 0.16 * t), t - 0.5, p.z * (1. - 0.16 * t))
	});
	let mut xyz = Vec::new();
	for i in 0..foot.len() {
		let j = (i + 1) % foot.len();
		xyz.extend([foot[i], crown[i], foot[j], foot[j], crown[i], crown[j]]);
		if i > 0 && j != 0 {
			xyz.extend([foot[0], foot[i], foot[j], crown[0], crown[j], crown[i]]);
		}
	}
	let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
	mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; xyz.len()]);
	mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, xyz);
	mesh.compute_flat_normals();
	mesh
}

/// A single, fractured sandstone bed. Long facets on the front and
/// shorter planes on its broken edge. All points stay inside +/-1.
pub(super) fn ledge() -> Mesh {
	let foot: [(f32, f32); 10] = [
		(-0.98, -0.32),
		(-0.76, -0.95),
		(-0.28, -0.89),
		(0.36, -1.),
		(0.71, -0.92),
		(0.99, -0.52),
		(0.88, 0.51),
		(0.66, 0.97),
		(-0.42, 0.89),
		(-1., 0.46),
	];
	let rings = [
		(-0.93, 0.72, -0.06),
		(-0.67, 0.96, -0.033),
		(-0.16, 0.91, 0.03),
		(0.03, 1., 0.),
		(0.68, 0.93, 0.052),
		(0.95, 0.72, 0.17),
	];
	let layers = rings.map(|(y, r, shift)| {
		foot.map(|(x, z)| {
			let cut: f32 = 0.077 * x + 0.048 * z;
			vec3(x * r + shift, y + cut * (1. - y * y) + 0.036 * (8.1 * x - 3.7 * z).sin(), z * r)
		})
	});
	let mut xyz = Vec::new();
	for i in 0..foot.len() {
		let j = (i + 1) % foot.len();
		for pair in layers.windows(2) {
			let (a, b) = (&pair[0], &pair[1]);
			xyz.extend([a[i], b[i], a[j], a[j], b[i], b[j]]);
		}
		let (a, b) = (layers.first().unwrap(), layers.last().unwrap());
		xyz.extend([-Vec3::Y, a[i], a[j], Vec3::Y, b[j], b[i]]);
	}
	let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
	mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; xyz.len()]);
	mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, xyz);
	mesh.compute_flat_normals();
	mesh
}

// Sweep a hollow segment. Four strips keep the arrises hard and the
// cylindrical walls smooth. The two end faces close the cut.
pub(super) fn arc(degrees: u16, inner: u8) -> Mesh {
	let n = (degrees as usize).div_ceil(5);
	let ring = |i: usize| {
		let a = (i as f32 / n as f32 - 0.5) * (degrees as f32).to_radians();
		let (x, y) = a.sin_cos();
		let p = Vec3::new(x, y, 0.);
		let b = p * inner as f32 * 0.01;
		let z = Vec3::Z * 0.5;
		[p + z, p - z, b - z, b + z]
	};
	let mut xyz = Vec::new();
	let mut ix = Vec::new();
	for k in 0..4 {
		let start = xyz.len() as u32;
		for i in 0..=n {
			let r = ring(i);
			xyz.extend([r[k].to_array(), r[(k + 1) % 4].to_array()]);
			if i < n {
				let a = start + i as u32 * 2;
				ix.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
			}
		}
	}
	for i in [0, n] {
		let a = xyz.len() as u32;
		xyz.extend(ring(i).map(|p| p.to_array()));
		let mut cap = [a, a + 1, a + 2, a, a + 2, a + 3];
		if i == n {
			cap.reverse();
		}
		ix.extend(cap);
	}
	let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
	mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; xyz.len()]);
	mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, xyz);
	mesh.insert_indices(Indices::U32(ix));
	mesh.compute_smooth_normals();
	mesh
}

pub(super) fn sweep(
	count: u32,
	rings: u32,
	mut point: impl FnMut(u32, u32) -> Vec3,
	ends: &[Vec3],
) -> Mesh {
	let mut pos = Vec::new();
	let mut indices = Vec::new();
	for j in 0..=rings {
		for i in 0..count {
			pos.push(point(i, j).to_array());
			if j == rings {
				continue;
			}
			let a = j * count + i;
			let b = j * count + (i + 1) % count;
			indices.extend([a, a + count, b, b, a + count, b + count]);
		}
	}
	for (side, center) in ends.iter().enumerate() {
		let c = pos.len() as u32;
		pos.push(center.to_array());
		for i in 0..count {
			pos.push(point(i, rings * side as u32).to_array());
			let a = c + 1 + i;
			let b = c + 1 + (i + 1) % count;
			indices.extend(if side == 0 { [c, a, b] } else { [c, b, a] });
		}
	}
	let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
	mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; pos.len()]);
	mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
	mesh.insert_indices(Indices::U32(indices));
	mesh.compute_smooth_normals();
	mesh
}

pub(super) fn batter(ratio: f32) -> Mesh {
	// A square with hand-rounded corners. Reserve a flat part on every
	// side for recessed openings. Shrink the lip of the last two courses.
	batter_profile(
		ratio,
		32,
		&[(0., 0.99), (0.035, 1.), (0.34, 1.), (0.68, 1.), (0.955, 1.), (0.991, 0.973), (1., 0.89)],
	)
}
pub(super) fn batter_profile(ratio: f32, n: u32, profile: &[(f32, f32)]) -> Mesh {
	sweep(
		n,
		profile.len() as u32 - 1,
		|i, j| {
			let (t, r) = profile[j as usize];
			let a = 2. * PI * i as f32 / n as f32;
			let (s, c) = a.sin_cos();
			let w = 1. + 0.014 * (a * 3. + 4. * t).sin() + 0.008 * (a * 7. - t * 9.).cos();
			let extent =
				0.5 * r * w * (1. - t * (1. - ratio)) / (s.powi(8) + c.powi(8)).powf(0.125);
			Vec3::new(c * extent, t - 0.5, s * extent)
		},
		&[-Vec3::Y * 0.5, Vec3::Y * 0.5],
	)
}

pub(super) fn vault() -> Mesh {
	// A half ellipse swept along Z. Close the underside with a floor.
	const N: u32 = 24;
	sweep(
		N + 1,
		1,
		|i, j| {
			let (s, c) = (PI * i as f32 / N as f32).sin_cos();
			Vec3::new(-0.5 * c, s.max(0.), j as f32 - 0.5)
		},
		&[Vec3::new(0., 0.33, -0.5), Vec3::new(0., 0.33, 0.5)],
	)
}

/// Adjacent materials share positions, with a hard edge at the rolled lip.
pub(super) fn horn(skin: HornSkin, coarse: bool) -> Mesh {
	let n = if coarse { 54 } else { 108 };
	let rows = if skin == HornSkin::Lip {
		1
	} else if coarse {
		15
	} else {
		30
	};
	let mut wash = Vec::new();
	let mut mesh = sweep(
		n,
		rows,
		|i, j| {
			let a = i as f32 * 2. * PI / n as f32;
			let t = j as f32 / rows as f32;
			let h = if skin == HornSkin::Lining { 1. - t } else { t };
			let flute = 9. * a - 3.8 * h;
			wash.push([h, flute.cos(), flute.sin(), 1.]);
			skin.point(a, t)
		},
		&[],
	);
	mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, wash);
	mesh
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy::mesh::VertexAttributeValues;
	#[test]
	fn shard_is_closed_outward_and_inside_its_footprint() {
		check_rock(shard(), 0.5, Vec3::NEG_Y * 0.25);
	}
	#[test]
	fn ledge_is_closed_outward_and_fits_its_survey_box() {
		check_rock(ledge(), 1., Vec3::ZERO);
	}

	fn check_rock(mesh: Mesh, radius: f32, inside: Vec3) {
		use std::collections::HashSet;
		let Some(VertexAttributeValues::Float32x3(points)) =
			mesh.attribute(Mesh::ATTRIBUTE_POSITION)
		else {
			panic!("missing rock positions")
		};
		let mut edges = HashSet::new();
		for tri in points.chunks_exact(3) {
			let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(tri[i]));
			assert!((b - a).cross(c - a).dot(a - inside) > 0.);
			for i in 0..3 {
				assert!(Vec3::from(tri[i]).abs().max_element() <= radius);
				let a = tri[i].map(f32::to_bits);
				let b = tri[(i + 1) % 3].map(f32::to_bits);
				if !edges.remove(&(b, a)) {
					assert!(edges.insert((a, b)));
				}
			}
		}
		assert!(edges.is_empty());
	}
	#[test]
	fn arc_has_an_open_throat_and_outward_cut_faces() {
		for degrees in [15, 164, 180, 221] {
			let mesh = arc(degrees, 82);
			let Some(VertexAttributeValues::Float32x3(p)) =
				mesh.attribute(Mesh::ATTRIBUTE_POSITION)
			else {
				panic!("missing positions")
			};
			let Some(Indices::U32(ix)) = mesh.indices() else { panic!("missing triangles") };
			let n = (degrees as usize).div_ceil(5);
			assert_eq!(ix.len(), (8 * n + 4) * 3);
			for (i, t) in ix.chunks_exact(3).enumerate() {
				let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(p[t[k] as usize]));
				let normal = (b - a).cross(c - a);
				let radial = a.with_z(0.);
				assert!(radial.length() > 0.81);
				let outward = match i / (2 * n) {
					0 => radial,
					1 => Vec3::NEG_Z,
					2 => -radial,
					3 => Vec3::Z,
					_ if i < 8 * n + 2 => Vec3::Z.cross(radial),
					_ => radial.cross(Vec3::Z),
				};
				assert!(normal.dot(outward) > 0., "inverted face at {a:?}");
			}
		}
	}
	#[test]
	fn horn_seams_match_and_normals_are_finite() {
		use HornSkin::*;
		for i in 0..108 {
			let a = i as f32 * 2. * PI / 108.;
			assert_eq!(Shell.point(a, 1.), Lip.point(a, 0.));
			assert_eq!(Lip.point(a, 1.), Lining.point(a, 0.));
		}
		for skin in [Shell, Lip, Lining] {
			for coarse in [true, false] {
				let mesh = horn(skin, coarse);
				let Some(VertexAttributeValues::Float32x4(wash)) =
					mesh.attribute(Mesh::ATTRIBUTE_COLOR)
				else {
					panic!("missing flute coordinates")
				};
				assert_eq!(wash.len(), mesh.count_vertices());
				assert!(wash.iter().flatten().all(|x| x.is_finite()));
				let Some(VertexAttributeValues::Float32x3(normals)) =
					mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
				else {
					panic!("missing normals")
				};
				assert!(normals.iter().all(|&n| Vec3::from(n).is_normalized()));
			}
		}
	}

	#[test]
	fn closed_profiles_face_outwards() {
		for (mesh, inside) in
			[(vault(), Vec3::Y * 0.33), (batter(0.4), Vec3::ZERO), (batter(1.), Vec3::ZERO)]
		{
			let Some(VertexAttributeValues::Float32x3(p)) =
				mesh.attribute(Mesh::ATTRIBUTE_POSITION)
			else {
				panic!("missing vertices")
			};
			let Some(Indices::U32(ix)) = mesh.indices() else { panic!("missing indices") };
			for tri in ix.chunks_exact(3) {
				let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(p[tri[i] as usize]));
				assert!((b - a).cross(c - a).dot(a - inside) > 0., "inverted face at {a:?}");
			}
		}
	}
}

// A single open-ended shell behind the relief tiles. Turn under the
// crown, return down the inside and close at the foot of the sphere.
pub(super) fn firmament() -> Mesh {
	const N: u32 = 32;
	sweep(
		72,
		2 * N + 2,
		|i, j| {
			let a = 2. * PI * i as f32 / 72.;
			let inner = j > N && j <= 2 * N + 1;
			let k = if inner {
				2 * N + 1 - j
			} else if j == 2 * N + 2 {
				0
			} else {
				j
			};
			let (r, y) = urbanization_developments::quarters::sky_profile(k as f32 / N as f32);
			Vec3::new(r * a.cos(), y, r * a.sin()) * if inner { 0.982 } else { 1. }
		},
		&[],
	)
}
