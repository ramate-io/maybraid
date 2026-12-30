//! Shared swept silhouettes. A profile is swept through rings, keeping
//! the cap vertices separate so the rim does not smooth into the wall.
use bevy::{
	asset::RenderAssetUsages,
	mesh::{Indices, PrimitiveTopology},
	prelude::*,
};
use std::f32::consts::PI;
use urbanization_developments::quarters::HornSkin;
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

fn sweep(count: u32, rings: u32, point: impl Fn(u32, u32) -> Vec3, ends: &[Vec3]) -> Mesh {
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
	const N: u32 = 32;
	let profile =
		[(0., 0.99), (0.035, 1.), (0.34, 1.), (0.68, 1.), (0.955, 1.), (0.991, 0.973), (1., 0.89)];
	sweep(
		N,
		profile.len() as u32 - 1,
		|i, j| {
			let (t, r) = profile[j as usize];
			let a = 2. * PI * i as f32 / N as f32;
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
pub(super) fn horn(skin: HornSkin) -> Mesh {
	const N: u32 = 108;
	let rows = if skin == HornSkin::Lip { 1 } else { 30 };
	sweep(N, rows, |i, j| skin.point(i as f32 * 2. * PI / N as f32, j as f32 / rows as f32), &[])
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy::mesh::VertexAttributeValues;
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
			let mesh = horn(skin);
			let Some(VertexAttributeValues::Float32x3(normals)) =
				mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
			else {
				panic!("missing normals")
			};
			assert!(normals.iter().all(|&n| Vec3::from(n).is_normalized()));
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
