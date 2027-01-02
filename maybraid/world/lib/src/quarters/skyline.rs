//! Distant housing uses one vertex-coloured mesh per development. A shared
//! material avoids building a district atlas or physics bodies at this tier.
use super::*;
use bevy::{
	asset::RenderAssetUsages,
	mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
};

pub(super) fn mesh(q: Quarter) -> Mesh {
	let n = q.parts.len() * 24;
	let mut positions = Vec::with_capacity(n);
	let mut normals = Vec::with_capacity(n);
	let mut colors = Vec::with_capacity(n);
	let mut indices = Vec::with_capacity(n / 2 * 3);
	let mut templates = HashMap::new();
	for part in q.parts {
		let color = rgb(part.finish).to_linear().to_f32_array();
		let template = templates.entry(part.form).or_insert_with(|| match part.form {
			Form::Palm(skin) => palm::profile(skin, true),
			Form::Frustum(top) => {
				ConicalFrustum { radius_top: top as f32 / 1000., radius_bottom: 1., height: 1. }
					.mesh()
					.resolution(8)
					.build()
			}
			Form::Ellipsoid => Sphere::new(1.).mesh().uv(7, 4),
			Form::Batter(top) => {
				earth::batter_profile(top as f32 / 100., 6, &[(0., 1.), (1., 0.96)])
			}
			form => shape(form),
		});
		let Some(VertexAttributeValues::Float32x3(points)) =
			template.attribute(Mesh::ATTRIBUTE_POSITION)
		else {
			unreachable!()
		};
		let Some(VertexAttributeValues::Float32x3(directions)) =
			template.attribute(Mesh::ATTRIBUTE_NORMAL)
		else {
			unreachable!()
		};
		let base = positions.len() as u32;
		for (p, n) in points.iter().zip(directions) {
			positions
				.push((part.center + part.rotation * (Vec3::from(*p) * part.scale)).to_array());
			// Axis-aligned unit normals survive positive box scaling.
			let normal = if part.form == Form::Block {
				Vec3::from(*n)
			} else {
				(Vec3::from(*n) / part.scale).normalize_or_zero()
			};
			normals.push((part.rotation * normal).to_array());
			colors.push(color);
		}
		if let Some(order) = template.indices() {
			indices.extend(order.iter().map(|i| base + i as u32));
		} else {
			indices.extend(base..positions.len() as u32);
		}
	}
	Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
		.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
		.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
		.with_inserted_indices(Indices::U32(indices))
}
