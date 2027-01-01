//! Ruled surfaces for Palm Court. Batch the interlaced strands into a
//! single mesh per metal, retaining sharp folds and smooth long edges.
use bevy::{
	asset::RenderAssetUsages,
	mesh::{Indices, PrimitiveTopology},
	prelude::*,
};
use std::f32::consts::TAU;
use urbanization_developments::quarters::{collector, terrace, Drape, PalmSkin};

#[derive(Default)]
pub(super) struct Sweep {
	points: Vec<[f32; 3]>,
	indices: Vec<u32>,
}

impl Sweep {
	pub(super) fn rail<const N: usize>(
		&mut self,
		n: usize,
		closed: bool,
		profile: impl Fn(f32) -> [Vec3; N],
	) {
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

	pub(super) fn finish(self) -> Mesh {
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
	profile(kind, false)
}
pub(super) fn profile(kind: PalmSkin, coarse: bool) -> Mesh {
	use PalmSkin::*;
	let mut mesh = Sweep::default();
	match kind {
		// Wind a closed moulding clockwise around a tapered, rounded
		// opening. The bevel catches light, the deep return meets the glass.
		Port | Lancet => {
			let tall = kind == Lancet;
			let steps = if coarse { 2 } else { 5 };
			let count = 4 * steps;
			mesh.rail(count, true, |t| {
				let i = (t * count as f32).round() as usize;
				let a = ((i / steps) as f32 + (i % steps) as f32 / (steps - 1) as f32) * TAU / 4.;
				let (s, c) = a.sin_cos();
				let sx = if i / steps < 2 { 1. } else { -1. };
				let sy = if matches!(i / steps, 0 | 3) { 1. } else { -1. };
				let rim = |w: f32, h: f32, r: f32, depth: f32| {
					let y = sy * (h - r) + c * r;
					let x = sx * (w - r) + s * r;
					vec3(x * (1. + (0.44 - w).max(0.) * y * 2.4), y, depth)
				};
				let (w, h, r) = if tall { (0.225, 0.416, 0.115) } else { (0.389, 0.318, 0.114) };
				[
					rim(w - 0.036, h - 0.055, r, -0.12),
					rim(w - 0.036, h - 0.055, r, 0.18),
					rim(w, h, r + 0.012, 0.92),
					rim(w + 0.022, h + 0.022, r + 0.026, 1.),
					rim(0.497, 0.499, 0.022, 1.),
					rim(0.497, 0.499, 0.022, -0.12),
				]
			});
		}
		// Rake the face over the pavement, then cut it back to a narrow
		// peak. A long straight section breaks up the rounded apertures.
		Keel => {
			mesh.rail(if coarse { 5 } else { 10 }, false, |u| {
				let shoulder = ((1. - u) * 4.).min(1.);
				let foot = (u * 6.).min(1.);
				let w = 0.084 + (0.22 + 0.23 * u) * foot * shoulder;
				let prow = 0.25 + 0.32 * foot + 0.56 * u - 0.45 * (1. - shoulder);
				[
					vec3(-w, u, -0.24),
					vec3(w, u, -0.24),
					vec3(w * 0.34, u, prow),
					vec3(-w * 0.34, u, prow),
				]
			});
		}
		// A hollow shuttle, pointed at the poles. The sloping lips
		// of the nested rings take different amounts of sky light.
		Eye => {
			mesh.rail(if coarse { 24 } else { 72 }, true, |t| {
				let (s, c) = (TAU * t).sin_cos();
				let x = s * (0.47 + 0.53 * s.abs());
				let rim = |r: f32, z: f32| vec3(x * r, c * r, z);
				[rim(0.68, -0.6), rim(0.68, 0.52), rim(0.79, 1.), rim(1., 0.16), rim(1., -0.6)]
			});
		}
		Mantle(drape) => return mantle(drape, false),
		Border(drape) => return mantle(drape, true),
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
		Rail => {
			// A single rolled cap at hand height on the inhabited terrace.
			mesh.rail(if coarse { 40 } else { 112 }, true, |u| {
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
		Landing | Parapet | Shutter => {
			mesh.rail(if coarse { 40 } else { 112 }, true, |u| {
				let p = terrace(u * TAU);
				let r = p.normalize();
				let y = Vec3::Y;
				match kind {
					Landing => {
						// The landing returns to the edges of the floor
						// plates, leaving the entire stairwell open.
						let inner = p / (p.x.abs() / 9.42).max(p.z.abs() / 5.85);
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
		Deck(deck) => {
			// The same four strips drive the floor probes in the generator.
			for [x0, x1, z0, z1] in deck.panels() {
				mesh.rail(1, false, |u| {
					let x = if u == 0. { x0 } else { x1 };
					[vec3(x, 0., z1), vec3(x, 0., z0), vec3(x, -0.24, z0), vec3(x, -0.24, z1)]
				});
			}
		}
		Cushion => return upholstery(),
	}
	mesh.finish()
}

// Opposite high corners take the tension. Both faces share the same
// catenary-like dip, scalloped edges and shallow folds. Split off the
// woven border at the same grid lines so the hems never float.
fn mantle(drape: Drape, border: bool) -> Mesh {
	const N: usize = 24;
	const M: usize = 32;
	let mut m = Sweep::default();
	let mut uv = Vec::new();
	for underside in [false, true] {
		// Duplicate only the vertices used by this strip of cloth.
		let mut vertices = [[None; M + 1]; N + 1];
		for i in 0..N {
			for j in 0..M {
				if (i == 0 || i == N - 1 || j == 0 || j == M - 1 || j == 3 || j == M - 4) != border
				{
					continue;
				}
				let mut vertex = |x: usize, z: usize| {
					*vertices[x][z].get_or_insert_with(|| {
						let u = x as f32 / N as f32;
						let v = z as f32 / M as f32;
						let lift = if underside { -0.002 } else { 0.002 };
						let p = drape.point(u, v) + Vec3::Y * lift;
						uv.push([u, v, 0., 1.]);
						m.points.push(p.to_array());
						m.points.len() as u32 - 1
					})
				};
				let (a, b, c, d) =
					(vertex(i, j), vertex(i, j + 1), vertex(i + 1, j + 1), vertex(i + 1, j));
				let mut quad = [a, b, c, a, c, d];
				if underside {
					quad.reverse();
				}
				m.indices.extend(quad);
			}
		}
	}
	let mut cloth = m.finish();
	// The opaque urban pipeline drops UV0. Pass the warp and weft
	// coordinates in the red and green channels of the vertex colour.
	cloth.remove_attribute(Mesh::ATTRIBUTE_UV_0);
	cloth.insert_attribute(Mesh::ATTRIBUTE_COLOR, uv);
	cloth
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
	fn mapped_district_triangle_budgets() {
		use std::collections::HashMap;
		use urbanization_developments::quarters::{Form, Quarter, QuarterKind};
		for kind in [QuarterKind::PalmCourt, QuarterKind::LoomGate, QuarterKind::BlackWeir] {
			let q = Quarter::generate(kind, 73);
			let mut counts = HashMap::new();
			let mut cost = |district: &Quarter| {
				district
					.parts
					.iter()
					.map(|part| {
						*counts.entry(part.form).or_insert_with(|| {
							let m = if part.form == Form::Crown {
								spray()
							} else {
								super::super::shape(part.form)
							};
							m.indices().map_or(m.count_vertices(), |i| i.len()) / 3
						})
					})
					.sum::<usize>()
			};
			let mut triangles = cost(&q);
			let mut parts = q.parts.len();
			if let Some(plan) = &q.court {
				use urbanization_developments::quarters::{CourtPlan, Instance, Lamp};
				let mut sizes = Vec::new();
				let mut costs = Vec::new();
				let mut payloads = Vec::new();
				for id in plan.floors() {
					let room = plan.detail(id);
					sizes.push(room.parts.len());
					costs.push(cost(&room));
					payloads.push(
						room.parts.len() * size_of::<Instance>()
							+ room.lamps.len() * size_of::<Lamp>(),
					);
				}
				eprintln!("Loom Gate shell {parts} parts {triangles} triangles. Fully expanded {} parts {} triangles",parts+sizes.iter().sum::<usize>(),triangles+costs.iter().sum::<usize>());
				let upper = |mut values: Vec<usize>| {
					values.sort_unstable();
					values.iter().rev().take(CourtPlan::LIMIT).sum::<usize>()
				};
				let bytes = parts * size_of::<Instance>() + upper(payloads);
				parts += upper(sizes);
				triangles += upper(costs);
				eprintln!(
					"Loom Gate upper bound {parts} parts {triangles} triangles {bytes} bytes"
				);
				assert!(bytes <= 256 * 1024, "{bytes} bytes");
			}
			if let Some(plan) = &q.weir {
				use urbanization_developments::quarters::{Instance, Lamp, WeirPlan};
				// Independent upper bounds over every possible selection, even
				// if the heaviest rooms could never be visible together.
				eprintln!("Black Weir base: {parts} parts, {triangles} triangles");
				let (mut sizes, mut costs): (Vec<_>, Vec<_>) = plan
					.floors()
					.map(|id| {
						let floor = plan.detail(id);
						assert_eq!(floor.lamps.len(), 2);
						(floor.parts.len(), cost(&floor))
					})
					.unzip();
				eprintln!(
					"All floors: {} parts, {} triangles",
					parts + sizes.iter().sum::<usize>(),
					triangles + costs.iter().sum::<usize>()
				);
				sizes.sort_unstable();
				costs.sort_unstable();
				parts += sizes.iter().rev().take(WeirPlan::LIMIT).sum::<usize>();
				triangles += costs.iter().rev().take(WeirPlan::LIMIT).sum::<usize>();
				// Logical input records only. Bevy entities, spare vector
				// capacity, shared assets and GPU allocations are separate.
				let bytes = parts * size_of::<Instance>()
					+ (q.lamps.len() + 2 * WeirPlan::LIMIT) * size_of::<Lamp>();
				eprintln!("Black Weir instance and lamp payload: {bytes} bytes");
				assert!(bytes <= 256 * 1024, "{bytes} bytes");
			}
			// Sum all instances, before culling. Chico supplies its own palm trees.
			// Each district should fit the original watercolor study budget.
			eprintln!("{kind:?}: {parts} parts, {triangles} triangles");
			assert!(triangles <= 930_552, "{triangles} triangles");
			assert!(parts <= 7117, "{parts} parts");
		}
	}

	#[test]
	fn spray_and_cloth_stay_within_their_mesh_budgets() {
		let triangles = |m: Mesh| m.indices().unwrap().len() / 3;
		assert!(triangles(spray()) <= triangles(super::super::shells::crown()));
		for drape in [Drape::Loose, Drape::Taut, Drape::Runner] {
			assert_eq!(
				triangles(skin(PalmSkin::Mantle(drape))) + triangles(skin(PalmSkin::Border(drape))),
				24 * 32 * 4
			);
		}
	}

	#[test]
	fn sail_and_hem_share_edges_and_pattern_coordinates() {
		for drape in [Drape::Loose, Drape::Taut, Drape::Runner] {
			let mut edges = std::collections::HashMap::new();
			let mut shared = 0;
			for kind in [PalmSkin::Mantle(drape), PalmSkin::Border(drape)] {
				let mesh = skin(kind);
				let Some(VertexAttributeValues::Float32x3(points)) =
					mesh.attribute(Mesh::ATTRIBUTE_POSITION)
				else {
					panic!("missing positions")
				};
				let Some(VertexAttributeValues::Float32x4(uv)) =
					mesh.attribute(Mesh::ATTRIBUTE_COLOR)
				else {
					panic!("missing sail coordinates")
				};
				assert_eq!(points.len(), uv.len());
				for (point, st) in points.iter().zip(uv) {
					assert!(st.iter().all(|u| (0.0..=1.0).contains(u)));
					let key = point.map(f32::to_bits);
					if kind == PalmSkin::Mantle(drape) {
						edges.insert(key, *st);
					} else if let Some(other) = edges.get(&key) {
						assert_eq!(st, other);
						shared += 1;
					}
				}
			}
			// Both sides of each of the two inset stripes meet the field.
			assert!(shared >= 2 * 2 * 2 * 23);
		}
	}

	#[test]
	fn window_reveals_clear_the_glass_and_stay_inside_one_bay() {
		for kind in [PalmSkin::Port, PalmSkin::Lancet] {
			let mesh = skin(kind);
			let Some(VertexAttributeValues::Float32x3(points)) =
				mesh.attribute(Mesh::ATTRIBUTE_POSITION)
			else {
				panic!("missing positions")
			};
			for [x, y, _] in points {
				assert!(x.abs() <= 0.5 && y.abs() <= 0.5);
				assert!(x.abs() > 0.14 || y.abs() > 0.21);
			}
		}
	}

	#[test]
	fn palm_surfaces_have_complete_finite_normals() {
		use PalmSkin::*;
		for kind in [
			Runoff,
			Port,
			Lancet,
			Keel,
			Eye,
			Mantle(Drape::Runner),
			Border(Drape::Runner),
			Mantle(Drape::Taut),
			Border(Drape::Taut),
			Mantle(Drape::Loose),
			Border(Drape::Loose),
			Ribs,
			Warp,
			Weft,
			Rim,
			Gutter,
			Basin,
			Landing,
			Parapet,
			Rail,
			Shutter,
			Cushion,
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
	fn deck_mesh_has_a_walkable_face_above_each_probe_panel() -> Result<(), &'static str> {
		use urbanization_developments::quarters::CourtDeck::*;
		for deck in [Return, Gallery, Fold, Pylon, Fan] {
			let mesh = skin(PalmSkin::Deck(deck));
			let Some(VertexAttributeValues::Float32x3(positions)) =
				mesh.attribute(Mesh::ATTRIBUTE_POSITION)
			else {
				return Err("missing deck positions");
			};
			let Some(VertexAttributeValues::Float32x3(normals)) =
				mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
			else {
				return Err("missing deck normals");
			};
			assert!(normals.iter().all(|n| Vec3::from(*n).is_normalized()));
			let mut top: Vec<_> = positions
				.iter()
				.zip(normals)
				.filter(|(_, n)| n[1] > 0.99)
				.map(|(p, _)| *p)
				.collect();
			assert_eq!(top.len(), 16);
			for [a, b, c, d] in deck.panels() {
				for x in [a, b] {
					for z in [c, d] {
						let i = top
							.iter()
							.position(|&p| p == [x, 0., z])
							.ok_or("probe and mesh disagree")?;
						top.swap_remove(i);
					}
				}
			}
		}
		Ok(())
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
