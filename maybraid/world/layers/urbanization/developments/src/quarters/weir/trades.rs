//! The service streets supply the six waterfront houses. Keep each
//! installation within the two aisles around the workroom screen.
use super::*;
use rooms::{benches, berth, meal, model, rack, scrolls, shelves, table, Trade, Trade::*};

pub(super) fn workshop(q: &mut Quarter, trade: Trade) {
	let dye = trade.pigment();
	match trade {
		Signal | Glass => {
			// Lamp tests at three heights. The glassworks displays the
			// same lenses on a turning bench before they are hung.
			rack(q, dye);
			if matches!(trade, Glass) {
				table(q);
			}
			for i in -2..=2 {
				let x = i as f32 * 0.92;
				let hanging = matches!(trade, Signal);
				let y = if hanging { 1.28 + x.abs() * 0.49 } else { 1.34 };
				let at = vec3(x, y, if hanging { -0.96 } else { 0. });
				if hanging {
					q.beam(at, at.with_y(3.36), 0.04, brass(GILT));
				}
				for sign in [-1., 1.] {
					q.cylinder(at + Vec3::Y * sign * 0.36, 0.24, 0.1, alloy(IRON));
				}
				q.cone(
					at,
					0.32,
					0.2,
					0.7,
					if hanging {
						glow(EMBER)
					} else {
						glaze(if i % 2 == 0 { 0x3e978e } else { 0xb65a3a })
					},
				);
			}
		}
		Survey => {
			table(q);
			model(q);
			for i in -3..=3 {
				let x = i as f32 * 0.79;
				let h = 1.8 + 0.75 * (x * 1.8).sin();
				q.block(vec3(x, h * 0.5, -5.66), vec3(0.27, h, 0.2), brass(GILT));
				q.block(vec3(x, h, -5.66), vec3(0.38, 0.12, 0.29), glow(EMBER));
			}
		}
		Foundry | Pottery => {
			// Open kiln mouth and a rack of finished sections.
			q.block(vec3(0., 1.55, -5.01), vec3(4.25, 3.1, 1.7), basalt(IRON));
			q.block(vec3(0., 1.33, -4.14), vec3(2.52, 1.96, 0.12), alloy(INK));
			for i in -3..=3 {
				q.block(vec3(i as f32 * 0.33, 0.93, -4.04), vec3(0.24, 0.98, 0.08), glow(0xf47539));
			}
			table(q);
			for i in -2..=2 {
				let p = vec3(i as f32 * 0.65, 0.93, 0.);
				if matches!(trade, Pottery) {
					let h = 0.39 + 0.17 * (i as f32).cos();
					q.cone(p + Vec3::Y * h * 0.5, 0.17, 0.29, h, glaze(dye));
					q.cone(p + Vec3::Y * (h + 0.1), 0.29, 0.11, 0.2, glaze(MALACHITE));
				} else {
					cut(q, p, vec3(0.43, 0.64, 1.), -0.11, 0., alloy(0xac6249));
				}
			}
		}
		Clock => {
			let hub = vec3(0., 1.78, -1.1);
			q.torus(hub, 1.44, 0.079, Quat::from_rotation_x(FRAC_PI_2), brass(GILT));
			for i in 0..12 {
				let turn = Quat::from_rotation_z(i as f32 * TAU / 12.);
				q.rot(hub + turn * Vec3::Y * 1.22, vec3(0.077, 0.39, 0.12), turn, glow(EMBER));
			}
			q.beam(hub - Vec3::Y * 1.78, hub, 0.18, alloy(IRON));
			for end in [vec3(0.69, 0.86, 0.), vec3(-0.52, 0.21, 0.)] {
				q.beam(hub, hub + end, 0.09, brass(GILT));
			}
			shelves(q, dye);
		}
		School => {
			q.block(vec3(0., 1.67, -5.72), vec3(5.21, 2.35, 0.11), matte(MALACHITE));
			for i in 0..4 {
				q.block(
					vec3(-0.65, 2.4 - i as f32 * 0.35, -5.64),
					vec3(3.2 - i as f32 * 0.46, 0.05, 0.03),
					matte(0xeacfa1),
				);
			}
			table(q);
			scrolls(q);
			benches(q);
		}
		Joiner => {
			table(q);
			for i in 0..5 {
				let x = i as f32 * 0.54 - 1.08;
				q.block(vec3(x, 1.01, 0.), vec3(0.42, 0.14, 1.9), wood(0xb96b3f));
				q.block(vec3(x, 1.44, -5.39), vec3(0.48, 2.88, 0.26), wood(0x875637));
			}
			q.block(vec3(0., 1.34, -5.21), vec3(3.46, 0.11, 0.14), brass(GILT));
		}
		Clinic | Hostel => {
			berth(q);
			if matches!(trade, Clinic) {
				for x in [-1.76, 1.76] {
					q.beam(vec3(x, 3.38, -2.17), vec3(x, 2., -2.17), 0.06, alloy(IRON));
					q.cone(vec3(x, 1.99, -2.17), 0.4, 0.16, 0.22, glow(0x98ebdc));
				}
			}
		}
		Loom | Tailor => {
			rack(q, dye);
			if matches!(trade, Loom) {
				for x in [-1.94, 1.94] {
					q.block(vec3(x, 1.47, 0.), vec3(0.23, 2.94, 0.41), wood(0x875637));
				}
				for y in [0.46, 1.26, 2.74] {
					q.block(vec3(0., y, 0.), vec3(4.34, 0.17, 0.23), brass(GILT));
				}
				for i in -8..=8 {
					q.block(
						vec3(i as f32 * 0.21, 1.61, 0.),
						vec3(0.08, 2.24, 0.06),
						cloth(if i % 3 == 0 { 0xeabc71 } else { 0x59adac }),
					);
				}
				q.block(vec3(0., 0.83, 0.1), vec3(3.5, 0.72, 0.06), cloth(dye));
			} else {
				table(q);
				for i in -2..=2 {
					q.rot(
						vec3(i as f32 * 0.65, 1.18, 0.),
						vec3(0.24, 1.34, 0.24),
						Quat::from_rotation_x(FRAC_PI_2),
						cloth(if i % 2 == 0 { dye } else { RUST }),
					);
				}
			}
		}
		Bindery => {
			table(q);
			scrolls(q);
			shelves(q, dye);
		}
		Kitchen => {
			table(q);
			meal(q);
			for x in [-1.84, 0., 1.84] {
				q.block(vec3(x, 0.42, -5.14), vec3(1.52, 0.84, 1.39), basalt(IRON));
				q.cylinder(vec3(x, 0.89, -5.14), 0.49, 0.09, glow(EMBER));
				q.cone(vec3(x, 1.28, -5.14), 0.5, 0.67, 0.68, alloy(0xaa6c3b));
			}
		}
		Pump | Archive | Market | Exchange | Dye | Inn => unreachable!("waterfront trade"),
	}
}

// The stair hall also serves as a public waiting room, a second
// teaching bay or a receiving area depending on the trade.
pub(super) fn alcove(q: &mut Quarter, trade: Trade) {
	q.section(vec3(-7.38, 0., 2.55), FRAC_PI_2, |q| match trade {
		School | Kitchen | Hostel => {
			table(q);
			benches(q);
			if matches!(trade, School) {
				scrolls(q);
			} else {
				meal(q);
			}
		}
		Signal | Survey | Bindery | Clock => {
			table(q);
			scrolls(q);
		}
		Joiner | Glass | Foundry | Pottery => {
			for i in 0..3 {
				for k in 0..=i {
					let at = vec3(i as f32 * 1.08 - 1.08, 0.36 + k as f32 * 0.72, -0.57);
					q.block(at, vec3(1., 0.72, 1.52), wood(0x87543b));
					q.block(at, vec3(0.1, 0.74, 1.54), alloy(IRON));
				}
			}
		}
		Clinic | Tailor | Loom => {
			benches(q);
			q.block(vec3(0., 1.14, -1.69), vec3(3.35, 2.28, 0.1), cloth(trade.pigment()));
		}
		_ => {}
	});
}
