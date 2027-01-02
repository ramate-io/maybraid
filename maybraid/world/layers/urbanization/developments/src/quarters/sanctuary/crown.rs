//! Stone drums, spires and colonnades borrowed by the Crown of the Ridge.
use super::*;

pub(in crate::quarters) const DRUM_STOREY: f32 = 3.6;

/// Climbable stone drum of radius 4.6 with its door on local +Z.
/// Secondary drums open a second door at `gallery_level`.
pub(in crate::quarters) fn drum(
	q: &mut Quarter,
	at: Vec3,
	yaw: f32,
	levels: u32,
	vanes: bool,
	main: bool,
	hash: SeededHash,
	distant: bool,
) {
	let crown = if vanes { SunCrown::Vanes } else { SunCrown::Domes };
	q.section(at, yaw, |q| {
		let high = DRUM_STOREY * levels as f32;
		if !distant {
			let first = q.parts.len();
			drums::lone(q, levels, crown, main, hash);
			// Keep the lantern columns with the crown they carry.
			let top = q.origin.y + high + 0.3;
			let mut start = q.parts.len();
			while start > first && q.parts[start - 1].center.y > top {
				start -= 1;
			}
			let start = start.max(q.details.last().map_or(0, |d| d.parts.end));
			q.details
				.push(DetailRange { parts: start..q.parts.len(), layer: Detail::Structure });
			return;
		}
		let skin = if vanes { 0xd8b48c } else { 0xb98760 };
		q.cone(Vec3::Y * high * 0.5, 4.56, 4.22, high, skin);
		for i in 0..levels {
			let y = i as f32 * DRUM_STOREY;
			let r = 4.56 - 0.34 * y / high;
			// Slender windows around the drum.
			for j in 0..4 {
				let a = (j as f32 + 0.5 * (i % 2) as f32) * TAU / 8.;
				q.rot(
					Vec3::Y * (y + 1.9),
					v(2. * r + 0.12, 1.5, 0.9),
					Quat::from_rotation_y(a),
					0x4a3c3a,
				);
			}
			if i % 3 == 2 {
				q.cylinder(Vec3::Y * (y + DRUM_STOREY - 0.15), r + 0.45, 0.4, 0x2a4a5c);
			}
		}
		q.section(Vec3::Y * high, 0., |q| {
			if vanes && levels >= 6 {
				let r = if main { 6.6 } else { 4.87 };
				q.cylinder(Vec3::Y * 2., 3.8, 4., IVORY);
				q.cone(Vec3::Y * 4.28, 4.26, r, 1.06, 0x194958);
				q.section(Vec3::Y * 4.89, 0., |q| {
					drums::aperture(q, r, if main { 18.6 } else { 9.4 }, 0.18)
				});
			} else {
				far_shrine(q, 4.24 / 5.);
			}
		});
	});
}

fn far_shrine(q: &mut Quarter, k: f32) {
	for (y, h, a, b, c) in [
		(0., 6.4, 4.2, 4.2, IVORY),
		(6.4, 2.4, 5.75, 4.25, JADE),
		(8.8, 3.3, 4.2, 3.62, 0x2163a0),
		(12.1, 3.4, 3.62, 0.47, 0x2163a0),
		(15.5, 4.2, 0.6, 0.06, GOLD),
	] {
		q.cone(v(0., y + h / 2., 0.) * k, a * k, b * k, h * k, c);
	}
}

/// Ribbed bell crown, 10 m wide and 20 m tall at unit scale.
pub(in crate::quarters) fn crown(q: &mut Quarter, at: Vec3, k: f32, distant: bool) {
	q.section(at, 0., |q| {
		if distant {
			far_shrine(q, k);
		} else {
			q.group(Detail::Structure, |q| shrine(q, k));
		}
	});
}

/// The open lapis hall, 28 by 34 m on a 1.2 m stylobate. Steps face +Z.
pub(in crate::quarters) fn temple(q: &mut Quarter, at: Vec3, yaw: f32, distant: bool) {
	q.section(at, yaw, |q| {
		if !distant {
			hall(q);
			return;
		}
		q.block(v(0., 0.6, 0.), v(28., 1.2, 34.), 0xe6c192);
		q.block(v(0., 10.2, 0.), v(26., 0.9, 32.), JADE);
		q.block(v(0., 11.6, 0.), v(9., 2.4, 31.), COBALT);
		q.block(v(0., 5.5, -15.), v(23., 8.6, 0.7), COBALT);
		for s in [-1., 1.] {
			for i in 0..6 {
				for x in [4., 12.] {
					q.block(v(s * x, 5.5, 15. - 6. * i as f32), v(1.1, 8.6, 1.1), IVORY);
				}
			}
			q.section(v(s * 9.5, 10.6, 12.), 0., |q| far_shrine(q, 0.39));
			q.section(v(s * 9.5, 10.6, -12.), 0., |q| far_shrine(q, 0.39));
		}
		q.section(v(0., 12.85, 4.), 0., |q| far_shrine(q, 0.77));
	});
}

pub(in crate::quarters) fn sun_disc(q: &mut Quarter, at: Vec3, r: f32) {
	sun(q, at, r);
}

pub(in crate::quarters) fn urn_tree(q: &mut Quarter, at: Vec3) {
	q.section(at, 0., orchard_tree);
}
