//! The opaque pressure hulls share indirect templates. The transparent
//! sails need ordinary depth-sorted draws, one per berth.
use super::*;
use bevy::{
	asset::RenderAssetUsages,
	light::NotShadowCaster,
	mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
};
use urbanization_developments::quarters::{port_veil, Hull, PORT_EAVE};

pub(super) fn hull(kind: Hull, coarse: bool) -> Mesh {
	let (n, m) = if coarse { (12, 8) } else { (24, 16) };
	let mut mesh = earth::sweep(
		n,
		m,
		|i, j| kind.point(j as f32 / m as f32, -(i as f32) * std::f32::consts::TAU / n as f32),
		&[kind.point(0., 0.).with_x(0.), kind.point(1., 0.).with_x(0.)],
	);
	let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
	else {
		unreachable!()
	};
	let paint = points.iter().map(|&[x, y, z]| [x, y, z + 0.5, 1.]).collect::<Vec<_>>();
	mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, paint);
	mesh
}

fn membrane() -> Mesh {
	let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
	let mut points = Vec::new();
	let mut paint = Vec::new();
	let mut indices = Vec::new();
	for j in 0..=16 {
		for i in 0..=16 {
			points.push(port_veil(i as f32 / 16., j as f32 / 16.).to_array());
			let seam = i % 4 == 0;
			paint.push(if seam { [0.78f32, 0.66, 0.49, 0.86] } else { [0.39, 0.84, 0.77, 0.57] });
			if i < 16 && j < 16 {
				let a = j * 17 + i;
				indices.extend([a, a + 17, a + 1, a + 1, a + 17, a + 18]);
			}
		}
	}
	mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, points);
	mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, paint);
	mesh.insert_indices(Indices::U32(indices));
	mesh.compute_smooth_normals();
	mesh
}
pub(super) fn cover(commands: &mut Commands, kit: &mut Kit<'_>, root: Entity, plan: MeridianPlan) {
	let mesh = kit.meshes.add(membrane());
	let skin = kit.smooth.add(StandardMaterial {
		alpha_mode: AlphaMode::Blend,
		double_sided: true,
		cull_mode: None,
		perceptual_roughness: 0.39,
		..default()
	});
	for (base, yaw, scale) in plan.canopies() {
		let rotation = Quat::from_rotation_y(yaw);
		commands.spawn((
			ChildOf(root),
			Mesh3d(mesh.clone()),
			MeshMaterial3d(skin.clone()),
			Transform { translation: base + rotation * PORT_EAVE, rotation, scale },
			NotShadowCaster,
		));
	}
}
