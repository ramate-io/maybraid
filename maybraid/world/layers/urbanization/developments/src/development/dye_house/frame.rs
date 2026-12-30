//! Local carpentry. Panel kits start at the lower left and run down -Z.
use bevy_math::{vec3, Vec3};
use building_components::{Layers, PanelGeometry, PanelNode, PanelStyle, Placement};
use lod::scene::LodSceneLevel;
use material_ref::MaterialRef;

#[derive(Default)]
pub(super) struct Frame {
	pub shell: Vec<PanelNode>,
	pub trim: Vec<PanelNode>,
}

impl Frame {
	pub fn layers(self, level: LodSceneLevel) -> Layers<PanelNode> {
		let mut layers = Layers::from_labeled("structure", self.shell);
		if level == LodSceneLevel::High {
			layers.extend(Layers::from_labeled("joinery", self.trim));
		}
		layers
	}

	fn member(
		at: Vec3,
		size: Vec3,
		yaw: f32,
		pitch: f32,
		roll: f32,
		mat: &MaterialRef,
	) -> PanelNode {
		let mut p = Placement::new(at, yaw).with_pitch(pitch).with_roll(roll).with_scale(vec3(
			size.x,
			size.y / 0.4,
			size.z,
		));
		p.translation += p.rotation() * vec3(-size.x * 0.5, 0., size.z * 0.5);
		PanelNode::new(PanelStyle::Flat, PanelGeometry::rectangle(), p).with_material(mat.clone())
	}

	pub fn block(&mut self, at: Vec3, size: Vec3, mat: &MaterialRef) {
		self.shell.push(Self::member(at, size, 0., 0., 0., mat));
	}

	pub fn band(&mut self, at: Vec3, size: Vec3, mat: &MaterialRef) {
		self.trim.push(Self::member(at, size, 0., 0., 0., mat));
	}

	pub fn radial(&mut self, at: Vec3, size: Vec3, angle: f32, mat: &MaterialRef) {
		self.shell.push(Self::member(at, size, 0., 0., angle, mat));
	}

	pub fn beam(&mut self, a: Vec3, b: Vec3, width: f32, mat: &MaterialRef) {
		let axis = b - a;
		self.shell.push(Self::member(
			a.midpoint(b),
			vec3(axis.length(), width, width),
			(-axis.z).atan2(axis.x),
			0.,
			axis.y.atan2(axis.x.hypot(axis.z)),
			mat,
		));
	}

	pub fn stave(&mut self, at: Vec3, yaw: f32, mat: &MaterialRef) {
		self.shell.push(Self::member(at, vec3(0.1, 1.04, 0.46), yaw, 0., 0., mat));
	}
	pub fn drape(&mut self, at: Vec3, size: Vec3, tilt: f32, mat: &MaterialRef) {
		self.shell.push(Self::member(at, size, 0., tilt, 0., mat));
	}
}
