//! A hipped roof with a break in pitch. Each side is a series of overlapping tile courses
//! terminating in a raised hip beam which also hides the panel seam.
use super::{frame::Frame, Palette};
use bevy_math::{vec3, Quat, Vec2, Vec2Swizzles, Vec3};
use building_components::{PanelGeometry, PanelNode, PanelStyle, Placement};
use std::f32::consts::FRAC_PI_2;

impl Frame {
	pub fn hip(&mut self, c: &Palette, base: Vec3, half: Vec2, rise: f32) {
		let shoulder = base + Vec3::Y * rise * 0.19;
		let inset = half.min_element() * 0.38;
		let crown = base + Vec3::Y * rise;
		let ridge = half - Vec2::splat(half.min_element());
		for (low, high, outer, inner) in
			[(base, shoulder, half, half - inset), (shoulder, crown, half - inset, ridge)]
		{
			for i in 0..4 {
				let (a, b) = if i % 2 == 0 { (outer, inner) } else { (outer.yx(), inner.yx()) };
				let yaw = i as f32 * FRAC_PI_2;
				let turn = Quat::from_rotation_y(yaw);
				let h = high.y - low.y;
				let run = a.y - b.y;
				let length = h.hypot(run);
				// Cut the raked ends at the course midpoint. The cap beam
				// covers the half-course steps on either side of the hip.
				let rows = (length / 0.235).ceil() as usize;
				let pitch = h.atan2(run);
				let step = length / rows as f32;
				let slope = turn * Quat::from_rotation_x(pitch);
				let foot = low + turn * Vec3::Z * a.y;
				for row in 0..rows {
					let t = (row as f32 + 0.5) / rows as f32;
					let width = (a.x + (b.x - a.x) * t).max(0.045);
					let root = foot + slope * vec3(-width, 0., -step * row as f32);
					let p = Placement::new(root, yaw).with_pitch(pitch - 0.095).with_scale(vec3(
						2. * width,
						0.38,
						step + 0.022,
					));
					self.shell.push(
						PanelNode::new(PanelStyle::Flat, PanelGeometry::rectangle(), p)
							.with_material(c.tile.clone()),
					);
				}
				let start = low + turn * vec3(a.x, 0.1, a.y);
				let end = high + turn * vec3(b.x, 0.1, b.y);
				self.beam(start, end, 0.26, &c.oak);
				if low == base {
					let lip = low + turn * vec3(0., -0.1, a.y);
					let span = turn * Vec3::X * a.x;
					self.beam(lip - span, lip + span, 0.19, &c.vermilion);
					self.beam(
						lip + span * 0.89,
						lip + span * 1.05 + turn * vec3(0., 0.34, 0.27),
						0.16,
						&c.gilt,
					);
				}
			}
		}
		self.block(crown, vec3(2. * ridge.x + 0.36, 0.34, 0.36), &c.oak);
		self.band(crown + Vec3::Y * 0.18, vec3(2. * ridge.x + 0.37, 0.07, 0.37), &c.gilt);
	}

	pub fn wind_tower(&mut self, c: &Palette, tower: f32) {
		let x = tower * 4.65;
		self.block(vec3(x, 8.5, 0.), vec3(3.9, 3.6, 3.9), &c.lime);
		for y in [9.5, 10.35, 12.38] {
			self.block(vec3(x, y, 0.), vec3(4.38, 0.23, 4.38), &c.oak);
			self.band(vec3(x, y + 0.12, 0.), vec3(4.39, 0.06, 4.39), &c.gilt);
		}
		for side in [-1., 1.] {
			for a in [-1.92, 0., 1.92] {
				self.block(vec3(x + a, 10.25, 1.92 * side), vec3(0.2, 4.5, 0.2), &c.vermilion);
				if a == 0. {
					self.block(vec3(x + 1.92 * side, 10.25, 0.), vec3(0.2, 4.5, 0.2), &c.vermilion);
				}
			}
			for j in 0..5 {
				let y = 10.7 + j as f32 * 0.32;
				self.band(vec3(x, y, 1.91 * side), vec3(3.87, 0.11, 0.14), &c.cedar);
				self.band(vec3(x + 1.91 * side, y, 0.), vec3(0.14, 0.11, 3.87), &c.cedar);
			}
		}
		self.hip(c, vec3(x, 12.58, 0.), Vec2::splat(2.98), 2.65);
		self.block(vec3(x, 15.87, 0.), vec3(0.11, 1.46, 0.11), &c.gilt);
		self.radial(vec3(x, 15.67, 0.), Vec3::splat(0.43), 0.785, &c.gilt);
		self.block(vec3(x + 0.85, 16.23, 0.), vec3(1.66, 0.48, 0.046), &c.cloth[0]);
		self.block(vec3(x + 1.96, 16.32, 0.), vec3(0.6, 0.13, 0.046), &c.cloth[0]);
	}
}
