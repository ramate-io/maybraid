//! Seeded architectural studies. Local coordinates in metres, with the
//! finished street at y=0. A section can be repeated, turned and nested
//! without changing its own geometry, lights or camera positions.
use bevy_math::{vec3, Quat, Vec3};
use procedural_common::SeededHash;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

mod bazaar;
mod meridian;
mod modern;
mod sanctuary;
mod site;
pub use site::QuarterSite;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuarterKind {
	Exchange,
	Sanctuary,
	PalmCourt,
	Meridian,
	Eclipse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Form {
	Block,
	Ellipsoid,
	Boulder,
	Blade,
	/// Relative minor radius, thousandths of the major radius.
	Ring(u16),
	/// End-to-end rise in hundredths of a sag depth.
	Sail(i16),
	/// Top radius relative to the bottom radius, in thousandths.
	Frustum(u16),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instance {
	pub form: Form,
	pub center: Vec3,
	pub scale: Vec3,
	pub rotation: Quat,
	pub finish: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamp {
	pub at: Vec3,
	pub color: u32,
	pub intensity: f32,
	pub range: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
	pub name: &'static str,
	pub eye: Vec3,
	pub target: Vec3,
	pub fov: f32,
}

#[derive(Debug, Default, PartialEq)]
pub struct Quarter {
	pub parts: Vec<Instance>,
	pub lamps: Vec<Lamp>,
	pub views: Vec<View>,
	origin: Vec3,
	rotation: Quat,
}

// Low three bytes are sRGB. Bare colors use lime plaster.
const fn stone(rgb: u32) -> u32 {
	(1 << 24) | rgb
}
const fn wood(rgb: u32) -> u32 {
	(2 << 24) | rgb
}
const fn tile(rgb: u32) -> u32 {
	(3 << 24) | rgb
}
const fn cloth(rgb: u32) -> u32 {
	(4 << 24) | rgb
}
const fn glow(rgb: u32) -> u32 {
	(5 << 24) | rgb
}

impl Quarter {
	pub fn generate(kind: QuarterKind, seed: u32) -> Self {
		let mut q = Self::default();
		match kind {
			QuarterKind::Exchange => bazaar::build(&mut q, seed),
			QuarterKind::Sanctuary => sanctuary::build(&mut q, seed),
			QuarterKind::PalmCourt => modern::build(&mut q, seed),
			QuarterKind::Meridian => meridian::build(&mut q, seed, false),
			QuarterKind::Eclipse => meridian::build(&mut q, seed, true),
		}
		q
	}

	fn point(&self, local: Vec3) -> Vec3 {
		self.origin + self.rotation * local
	}
	fn section(&mut self, origin: Vec3, yaw: f32, build: impl FnOnce(&mut Self)) {
		let parent = (self.origin, self.rotation);
		self.origin = self.point(origin);
		self.rotation *= Quat::from_rotation_y(yaw);
		build(self);
		(self.origin, self.rotation) = parent;
	}
	fn instance(&mut self, form: Form, center: Vec3, scale: Vec3, rotation: Quat, finish: u32) {
		self.parts.push(Instance {
			form,
			center: self.point(center),
			scale,
			rotation: self.rotation * rotation,
			finish,
		});
	}
	fn block(&mut self, p: Vec3, size: Vec3, c: u32) {
		self.rot(p, size, Quat::IDENTITY, c);
	}
	fn rot(&mut self, p: Vec3, size: Vec3, r: Quat, c: u32) {
		self.instance(Form::Block, p, size, r, c);
	}
	fn beam(&mut self, a: Vec3, b: Vec3, width: f32, c: u32) {
		let d = b - a;
		self.rot(
			(a + b) * 0.5,
			vec3(width, d.length(), width),
			Quat::from_rotation_arc(Vec3::Y, d.normalize()),
			c,
		);
	}
	fn cylinder(&mut self, p: Vec3, r: f32, h: f32, c: u32) {
		self.cone(p, r, r, h, c);
	}
	fn cone(&mut self, p: Vec3, r: f32, top: f32, h: f32, c: u32) {
		let ratio = (1000. * top / r).round() as u16;
		self.instance(Form::Frustum(ratio), p, vec3(r, h, r), Quat::IDENTITY, c);
	}
	fn ball(&mut self, p: Vec3, r: Vec3, c: u32) {
		self.instance(Form::Ellipsoid, p, r, Quat::IDENTITY, c);
	}
	fn rock(&mut self, at: Vec3, radii: Vec3, rotation: Quat, c: u32) {
		self.instance(Form::Boulder, at, radii, rotation, c);
	}
	fn blade(&mut self, at: Vec3, radii: Vec3, rotation: Quat, c: u32) {
		self.instance(Form::Blade, at, radii, rotation, c);
	}
	fn torus(&mut self, at: Vec3, r: f32, tube: f32, rotation: Quat, c: u32) {
		let ratio = (tube * 1000. / r).round().clamp(1., 999.) as u16;
		self.instance(Form::Ring(ratio), at, Vec3::splat(r), rotation, c);
	}
	fn arc_sail(&mut self, a: Vec3, b: Vec3, width: f32, sag: f32, c: u32) {
		let d = b - a;
		let reach = d.x.hypot(d.z);
		let sag = sag.max(0.01);
		let rise = (d.y * 100. / sag).round() as i16;
		self.instance(
			Form::Sail(rise),
			a.midpoint(b),
			vec3(width, sag, reach),
			Quat::from_rotation_y(d.x.atan2(d.z)),
			c,
		);
	}
	fn light(&mut self, p: Vec3, color: u32, intensity: f32, range: f32) {
		self.lamps.push(Lamp { at: self.point(p), color, intensity, range });
	}
	fn view(&mut self, name: &'static str, eye: Vec3, target: Vec3, fov: f32) {
		self.views
			.push(View { name, eye: self.point(eye), target: self.point(target), fov });
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn section_poses_geometry_lights_and_cameras_together() {
		let mut q = Quarter::default();
		q.section(Vec3::X * 10., FRAC_PI_2, |q| {
			q.section(Vec3::Z * 3., 0., |q| {
				q.ball(Vec3::ZERO, Vec3::ONE, glow(0xff8833));
				q.light(Vec3::ZERO, 0xff8833, 100., 3.);
				q.view("lantern", Vec3::Z, Vec3::ZERO, 0.78);
			});
		});
		assert!(q.parts[0].center.distance(Vec3::X * 13.) < 1e-4);
		assert_eq!(q.parts[0].center, q.lamps[0].at);
		assert_eq!(q.views[0].target, q.lamps[0].at);
		assert!(q.views[0].eye.distance(Vec3::X * 14.) < 1e-4);
		assert_eq!(q.point(Vec3::ONE), Vec3::ONE);
	}
	#[test]
	fn repeatable_assemblies() {
		for kind in [
			QuarterKind::Exchange,
			QuarterKind::Sanctuary,
			QuarterKind::PalmCourt,
			QuarterKind::Meridian,
			QuarterKind::Eclipse,
		] {
			let baseline = Quarter::generate(kind, 73);
			assert_eq!(baseline, Quarter::generate(kind, 73));
			assert_ne!(baseline.parts, Quarter::generate(kind, 74).parts);
			for seed in [0, 1, 17, 73, 127, u32::MAX] {
				let q = Quarter::generate(kind, seed);
				assert!(q.views.len() >= 2);
				let names: std::collections::HashSet<_> = q.views.iter().map(|v| v.name).collect();
				assert_eq!(names.len(), q.views.len());
				for light in &q.lamps {
					assert!(light.intensity > 0. && light.range > 0. && light.at.is_finite());
				}
				assert!(q.parts.len() < 20000);
				for p in q.parts {
					assert!(
						p.center.is_finite()
							&& p.rotation.is_normalized()
							&& p.scale.is_finite()
							&& p.scale.min_element() > 0.,
						"{kind:?} {p:?}"
					);
				}
				for v in q.views {
					assert!(v.eye.distance(v.target) > 0.1 && (0.1..PI).contains(&v.fov));
				}
			}
		}
	}
}
