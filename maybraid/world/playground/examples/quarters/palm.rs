//! Ruled surfaces for Palm Court. Batch the interlaced strands into a
//! single mesh per metal, retaining sharp folds and smooth long edges.
use bevy::{
	asset::RenderAssetUsages,
	mesh::{Indices, PrimitiveTopology},
	prelude::*,
};
use std::f32::consts::TAU;
use urbanization_developments::quarters::{collector, terrace, PalmSkin};

#[derive(Default)]
struct Sweep {
	points: Vec<[f32; 3]>,
	indices: Vec<u32>,
}

impl Sweep {
	fn rail<const N: usize>(&mut self, n: usize, closed: bool, profile: impl Fn(f32) -> [Vec3; N]) {
		let count = if closed { n } else { n + 1 };
		let rings: Vec<_> = (0..count).map(|i| profile(i as f32 / n as f32)).collect();
		for side in 0..N {
			let base = self.points.len() as u32;
			for (i, r) in rings.iter().enumerate() {
				self.points.extend([r[side].to_array(), r[(side + 1) % N].to_array()]);
				if i < n {
					let a = base + (i * 2) as u32;
					let b = base + ((i + 1) % count * 2) as u32;
					self.indices.extend([a, b, a + 1, b, b + 1, a + 1]);
				}
			}
		}
		if !closed {
			assert_eq!(N, 4, "only square-ended profiles need caps");
			for i in [0, n] {
				let a = self.points.len() as u32;
				self.points.extend(rings[i].map(|p| p.to_array()));
				let mut cap = [a, a + 1, a + 2, a, a + 2, a + 3];
				if i == n {
					cap.reverse();
				}
				self.indices.extend(cap);
			}
		}
	}

	fn finish(self) -> Mesh {
		let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
		mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; self.points.len()]);
		mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.points);
		mesh.insert_indices(Indices::U32(self.indices));
		mesh.compute_smooth_normals();
		mesh
	}
}

fn band(p: Vec3, edge: Vec3, height: Vec3) -> [Vec3; 4] {
	[p + edge - height, p + edge + height, p - edge + height, p - edge - height]
}

pub(super) fn skin(kind: PalmSkin) -> Mesh {
	use PalmSkin::*;
	let mut mesh = Sweep::default();
	match kind {
		// Each pleated sunshade drops to a long central point.
		// The brass return follows the same hem as the ceramic.
		Vane | Selvedge => {
			if kind == Selvedge {
				// Return into the edge of the slab even at the curved bays.
				mesh.rail(2, false, |t| {
					let fold = 1. - (2. * t - 1.).abs();
					band(vec3(t - 0.5, 0., 0.12 * fold - 0.18), Vec3::Z * 0.25, Vec3::Y * 0.022)
				});
			}
			mesh.rail(4, false, |t| {
				let x = t - 0.5;
				let fold = 1. - 2. * x.abs();
				let head = vec3(x, 0., 0.12 * fold);
				let hem = vec3(x * 0.91, -0.62 - 0.38 * fold, 0.53 + 0.29 * fold);
				let lip = Vec3::Z * 0.047;
				if kind == Vane {
					[hem + lip, head + lip, head - lip, hem - lip]
				} else {
					band(hem, Vec3::Z * 0.063, Vec3::Y * 0.016)
				}
			});
		}
		Ribs | Runoff | Warp | Weft => {
			let ribs = matches!(kind, Ribs | Runoff);
			let count = if ribs { 16 } else { 40 };
			for i in 0..count {
				let start = (i as f32 + 0.5) * TAU / count as f32;
				mesh.rail(52, false, |u| {
					let t = if ribs { u } else { 0.43 + 0.57 * u };
					let twist = match kind {
						Warp => 1.,
						Weft => -1.,
						_ => 0.,
					};
					let a = start + twist * u * 1.37;
					let (p, out) = collector(t, a);
					let tangent = Vec3::Y.cross(out);
					if ribs {
						let foot = (1. - u).powi(10);
						let face = out * (0.34 + 0.46 * foot + 0.36 * u.powi(5));
						if kind == Runoff {
							band(p + face, out * 0.032, -tangent * (0.054 + 0.21 * foot))
						} else {
							band(p, face, -tangent * (0.145 + 0.57 * foot + 0.12 * u.powi(6)))
						}
					} else {
						// Half a pitch between crossings. Offset the two
						// tapes in opposite directions at each intersection.
						let weave = (u * 1.37 * count as f32).cos();
						band(p + out * (0.12 * weave * twist), out * 0.065, -tangent * 0.108)
					}
				});
			}
		}
		Rim | Gutter | Basin => {
			mesh.rail(160, true, |u| {
				let (p, out) = collector(1., u * TAU);
				match kind {
					Rim => band(p, out * 0.84, Vec3::Y * 0.61),
					Gutter => band(p + out * 0.875 + Vec3::Y * 0.28, out * 0.086, Vec3::Y * 0.11),
					_ => {
						let (q, _) = collector(0.961, u * TAU);
						[p - Vec3::Y * 0.2, p + Vec3::Y * 0.2, q + Vec3::Y * 0.2, q - Vec3::Y * 0.2]
					}
				}
			});
		}
		Soffit => {
			// Nested bronze and timber fillets catch light on the underside.
			for k in 0..4 {
				mesh.rail(84, true, |u| {
					let p = terrace(u * TAU);
					let x = 0.959 - 0.043 * k as f32;
					band(p * x - 0.38 * Vec3::Y, p.normalize() * 0.058, 0.052 * Vec3::Y)
				});
			}
		}
		Rail => {
			// 12 mm rolled edges. Spend the strips saved on the thin
			// underside fillets on the hand-height silhouette instead.
			mesh.rail(112, true, |u| {
				let p = terrace(u * TAU);
				let r = p.normalize();
				let c = p - r * 0.127 + Vec3::Y * 1.07;
				[
					(0.126, -0.036),
					(0.126, 0.036),
					(0.114, 0.048),
					(-0.114, 0.048),
					(-0.126, 0.036),
					(-0.126, -0.036),
					(-0.114, -0.048),
					(0.114, -0.048),
				]
				.map(|(x, y)| c + r * x + Vec3::Y * y)
			});
		}
		Balcony | Landing | Parapet | Shutter => {
			mesh.rail(112, true, |u| {
				let p = terrace(u * TAU);
				let r = p.normalize();
				let y = Vec3::Y;
				match kind {
					Balcony | Landing => {
						// The landing returns to the edges of the floor
						// plates, leaving the entire stairwell open.
						let inner = if kind == Landing {
							p / (p.x.abs() / 9.42).max(p.z.abs() / 5.85)
						} else {
							p * 0.45
						};
						[p * 0.972 - 0.36 * y, p, inner, inner - 0.36 * y]
					}
					Parapet => [
						p - 0.08 * r,
						p - 0.025 * r + 0.61 * y,
						p - 0.27 * r + 0.61 * y,
						p - 0.29 * r,
					],
					_ => band(p - 0.135 * r + 0.82 * y, 0.039 * r, 0.239 * y),
				}
			});
		}
		Cushion => return upholstery(),
	}
	mesh.finish()
}

// Rounded rectangular upholstery with a pulled-in seam below the welt.
// A single vertex at either pole avoids triangles of zero area.
fn upholstery() -> Mesh {
	let mut mesh = Sweep::default();
	let n = 48u32;
	let profile = [
		(-0.5, 0.59),
		(-0.47, 0.86),
		(-0.37, 0.96),
		(-0.18, 1.),
		(0.05, 0.98),
		(0.11, 1.),
		(0.16, 1.),
		(0.19, 0.983),
		(0.32, 0.95),
		(0.43, 0.86),
		(0.49, 0.64),
	];
	for (row, (y, width)) in profile.into_iter().enumerate() {
		for i in 0..n {
			let (s, c) = (TAU * i as f32 / n as f32).sin_cos();
			let r = 0.5 * width * (s.powi(5).abs() + c.powi(5).abs()).powf(-0.2);
			mesh.points.push([s * r, y, c * r]);
			let a = row as u32 * n + i;
			let b = row as u32 * n + (i + 1) % n;
			if row > 0 {
				mesh.indices.extend([a - n, b - n, a, b - n, b, a]);
			}
		}
	}
	for (y, offset) in [(-0.5, 0), (0.5, mesh.points.len() as u32 - n)] {
		let pole = mesh.points.len() as u32;
		mesh.points.push([0., y, 0.]);
		for i in 0..n {
			let mut end = [pole, offset + i, offset + (i + 1) % n];
			if offset == 0 {
				end.reverse();
			}
			mesh.indices.extend(end);
		}
	}
	mesh.finish()
}

/// A single shared spray of folded leaves for the planter boxes. Both
/// windings are explicit so a hanging spray is visible from the street.
/// Vertex tint darkens the sheltered roots without a texture or light.
pub(super) fn spray() -> Mesh {
	let mut mesh = Sweep::default();
	let mut colours = Vec::new();
	const LEAVES: usize = 26;
	for i in 0..LEAVES {
		let a = i as f32 * 2.399963;
		let outward = vec3(a.cos(), 0., a.sin());
		let height = i as f32 / (LEAVES - 1) as f32;
		let cross = Vec3::Y.cross(outward);
		let reach = 1.05 - 0.68 * height * height + 0.13 * (3.1 * a).sin();
		let y = 1.69 * height - 0.69;
		let root = outward * 0.06 - Vec3::Y * 0.38;
		let tip = outward * reach + Vec3::Y * y;
		let ridge = tip * 0.66 + Vec3::Y * (0.38 - 0.18 * height);
		let side = 0.262 + 0.045 * (7.2 * a).cos();
		let mid = ridge - Vec3::Y * 0.091 + outward * 0.066;
		let colour = 0.67 + 0.42 * height + 0.17 * (3.1 * a).cos();
		for flip in [false, true] {
			let base = mesh.points.len() as u32;
			mesh.points.extend(
				[root, mid + cross * side, ridge, mid - cross * side, tip].map(|p| p.to_array()),
			);
			for w in [0.19, 0.68, 1.06, 0.85, 1.42] {
				let v = w * colour;
				colours.push([v * (0.79 + 0.25 * w), v, v * 0.87, 1.]);
			}
			let mut ix = [0, 2, 1, 0, 3, 2, 2, 4, 1, 2, 3, 4];
			if flip {
				ix.reverse();
			}
			mesh.indices.extend(ix.map(|j| j + base));
		}
	}
	let mut leaves = mesh.finish();
	leaves.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
	leaves
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy::mesh::VertexAttributeValues;

	#[test]
	fn palm_court_triangle_budget() {
		use std::collections::HashMap;
		use urbanization_developments::quarters::{Form, Quarter, QuarterKind};
		let q = Quarter::generate(QuarterKind::PalmCourt, 73);
		let mut counts = HashMap::new();
		let mut triangles = 0;
		for part in &q.parts {
			let cost = counts.entry(part.form).or_insert_with(|| {
				let m =
					if part.form == Form::Crown { spray() } else { super::super::shape(part.form) };
				m.indices().map_or(m.count_vertices(), |i| i.len()) / 3
			});
			triangles += *cost;
		}
		// Sum all instances, before culling. Chico supplies its own palm trees.
		// The material pass used 977,816 triangles for these assemblies.
		assert!(triangles <= 977_816, "{triangles} triangles");
		assert!(q.parts.len() <= 7200, "{} parts", q.parts.len());
	}

	#[test]
	fn detail_stays_within_the_previous_mesh_budget() {
		let triangles = |m: Mesh| m.indices().unwrap().len() / 3;
		assert!(triangles(spray()) <= triangles(super::super::shells::crown()));
		assert_eq!(
			triangles(skin(PalmSkin::Rail)) + triangles(skin(PalmSkin::Soffit)),
			5 * 112 * 8
		);
	}
	#[test]
	fn palm_surfaces_have_complete_finite_normals() {
		use PalmSkin::*;
		for kind in [
			Runoff, Vane, Selvedge, Ribs, Warp, Weft, Rim, Gutter, Basin, Balcony, Landing,
			Parapet, Rail, Shutter, Soffit, Cushion,
		] {
			let mesh = skin(kind);
			let Some(VertexAttributeValues::Float32x3(normals)) =
				mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
			else {
				panic!("missing normals for {kind:?}")
			};
			assert_eq!(normals.len(), mesh.count_vertices());
			assert!(normals.iter().all(|p| Vec3::from(*p).is_normalized()), "{kind:?}");
		}
	}

	#[test]
	fn first_floor_returns_around_stair_opening() {
		let mesh = skin(PalmSkin::Landing);
		let Some(VertexAttributeValues::Float32x3(coords)) =
			mesh.attribute(Mesh::ATTRIBUTE_POSITION)
		else {
			panic!("missing positions")
		};
		for [x, _, z] in coords {
			assert!(x.abs() > 9.1 || z.abs() > 3.3);
		}
	}
}
