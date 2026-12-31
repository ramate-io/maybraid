//! Meridian is a shipyard cut by a deep launching vault. Eclipse is
//! approached on foot through a walled processional garden.
use super::*;
use bevy_math::vec3 as v;

const BRASS: u32 = brass(0xe19739);
const BRONZE: u32 = brass(0x985222);
const INK: u32 = alloy(0x162637);
const DAWN: u32 = 0xff982b;
const JADE: u32 = 0x365754;

mod apron;
#[cfg(test)]
mod checks;
mod gallery;
mod long;
mod marble;
mod park;
mod plan;
mod vault;
mod vessel;
mod yard;

pub use gallery::{veil as port_veil, EAVE as PORT_EAVE};
use plan::{Bay, DECK, GALLERY};
pub use plan::{MeridianPlan, PortRoom};
pub use vessel::Hull;

const LAMP: u32 = glow(0xffca7a);
const OPAL: u32 = glow(0x9cded9);
const TEAL: u32 = Finish::Slate.tint(0x225159);
const BONE: u32 = Finish::Cast.tint(0xdcc5a2);
const COPPER: u32 = brass(0xc38349);
const DARK: u32 = basalt(0x51454b);

/// The long arch adds two-storey halls inside both springings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeridianVault {
	Long,
	Marble,
	Ochre,
}

impl Quarter {
	pub fn meridian(seed: u32, vault: MeridianVault) -> Self {
		let mut q = Self::default();
		build(&mut q, seed, vault);
		q
	}
}

fn build(q: &mut Quarter, seed: u32, vault: MeridianVault) {
	let plan = MeridianPlan::new(seed, vault);
	let dx = plan.offset();
	let dz = plan.extension();
	let bays = plan.bays();
	q.section(Vec3::Y * DECK, 0., |q| {
		q.block(v(0., -7., -11. - dz * 0.5), v(96. + 2. * dx, 14., 86. + dz), basalt(0x75635c));
		vault::build(q, plan, vault);
		for side in [-1., 1.] {
			q.section(Vec3::X * (side * dx), 0., |q| gallery::customs(q, side));
		}
		for bay in bays {
			q.section(bay.at(), bay.yaw(), |q| {
				gallery::build(q, bay);
				apron::build(q, bay);
			});
		}
		apron::approach(q);
		match vault {
			MeridianVault::Long => long::streets(q, plan.crossings()),
			MeridianVault::Marble => marble::galleries(q, plan.crossings()[0]),
			MeridianVault::Ochre => (),
		}
		park::build(q);
		yard::build(q, plan);
	});
	q.section(v(-8., 13., 16.), -0.45, |q| vessel::build(q, vessel::Class::Courier, 0));
	q.view("meridian-length", v(153., 103., 145.), v(0., 36., -26.), 0.84);
	q.view("meridian-axis", v(-8., 6., 27.), v(0., 41., -29.), 1.41);
	q.view("meridian-valley", v(83., 75., 153.), v(0., 48., -12.), 0.91);
	q.view("meridian-rise", v(-6., 6., 94.), v(0., 44., 0.), 1.14);
	q.view("meridian-sun", v(12., 5., 18.), v(-3., 55., -17.), 1.34);
	q.view("port", v(81., 62., 118.), v(0., 22., -8.), 0.99);
	q.view("span", v(-3.8, 5., 47.), v(0., 24., -8.), 1.17);
	q.view("flight", v(-19., 17., 28.), v(-5., 13., 11.), 0.98);
	q.view("slip", v(54. + dx, 5.1, 32.), v(43. + dx, 5., 11.), 1.18);
	q.view("meridian-map", v(0., 154. + dz * 1.8, 0.1 - dz * 0.5), v(0., 0., -dz * 0.5), 0.88);
	q.view("meridian-approach", v(2.2, 3.63, 61.), v(0., 19., 1.), 1.15);
	q.view("meridian-face", v(27., 23., 63.), v(-1., 23., -5.), 1.15);
	q.view("meridian-customs", v(22.8 + dx, 3.62, 25.9), v(25.85 + dx, 3.55, 17.), 1.25);
	q.view("meridian-watch", v(17.9 + dx, 8.69, 1.), v(-3., 13., -26.), 1.29);
	let through = plan.crossings()[1];
	q.view(
		"meridian-portal",
		v(13. + dx, 3.62, through - 1.),
		v(36. + dx, 4.4, through + 0.5),
		1.2,
	);
	for (i, bay) in bays.iter().copied().enumerate() {
		q.section(bay.at() + Vec3::Y * DECK, bay.yaw(), |q| {
			if i == 2 {
				q.view(
					"meridian-broadside",
					v(26.3, 5.8, bay.shift - 2.8),
					v(12.5, 2.08, bay.shift),
					1.01,
				);
				q.view("meridian-gallery", v(5., 6.67, 9.), v(9., 6.2, -9.), 1.26);
				q.view("meridian-floor", v(4.8, 1.63, 9.), v(5.5, 2.8, -12.), 1.29);
				q.view("meridian-shop", v(1.5, 1.62, 5.8), v(-0.57, 1.37, -2.), 1.32);
				q.view("meridian-loft", v(1.7, 6.66, 5.9), v(-0.28, 6.45, -2.), 1.28);
				q.view(
					"meridian-steps",
					v(-3., 1.61, -9. * bay.turn),
					v(-2.95, 4.8, 4. * bay.turn),
					1.25,
				);
				q.view(
					"meridian-board",
					v(5.39, 1.62, -2. + bay.shift),
					v(12., 2.73, bay.shift - 1.83),
					1.21,
				);
			}
			if Some(i) == bays.iter().position(|b| b.ship.is_some()) {
				// Keep the camera inside the new outer line of piers.
				let eye_x = if vault == MeridianVault::Marble { 21. } else { 22.4 };
				q.view("meridian-hull", v(eye_x, 5.7, -13.), v(11., 2., 0.), 1.07);
			}
			if bay.ship.is_none() && i < 3 {
				q.view("meridian-pit", v(12.5, -1.61, 7.5 + bay.shift), v(12.55, -0.3, -5.), 1.29);
				q.view("meridian-cradle", v(6., 3.2, 11.), v(12.5, 0., -2.), 1.17);
			}
		});
	}
	q.ports = Some(Box::new(plan));
}

pub(super) fn eclipse(q: &mut Quarter, seed: u32) {
	let h = SeededHash::new(seed);

	q.section(v(0., 2., -5.), 0., |q| {
		q.batter(v(0., -5., -5.), v(68., 10., 58.), 0.94, ashlar(0xa47254));
		// The hill grows into two uneven flanks. Broken walls screen
		// the garden walks without blocking the processional axis.
		for s in [-1., 1.] {
			for i in 0..6 {
				let z = 17. - i as f32 * 8.;
				let y = 4. + h.unit(400 + i + if s > 0. { 8 } else { 0 }) * 15.;
				let p = v(s * (26. - 0.035 * z * z), 0., z);
				q.batter(p + Vec3::Y * (y * 0.5 - 2.), v(7.4, y + 4., 8.4), 0.6, basalt(0x594a44));
				q.blade(
					p + Vec3::Y * y,
					v(2.3, y * 0.56, 3.2),
					Quat::from_rotation_z(-s * 0.21),
					alloy(JADE),
				);
				let bed = v(28. * s, 0., z);
				q.cylinder(bed, 1.76, 1.2, marble(0xdbab83));
				q.trees.push(q.point(bed + Vec3::Y * 0.6));
			}
		}
		relic(q);
	});
	bridge(q, v(0., 2., 16.), v(0., 2., 52.), 8., DAWN);
	q.view("eclipse", v(-39., 39., 86.), v(0., 20., -5.), 0.94);
	q.view("relic", v(4., 4.1, 34.), v(0., 18., -5.), 1.23);
	q.view("apse", v(-0.8, 3.73, 5.9), v(0., 5., -12.), 1.21);
	q.view("portal", v(1.2, 3.76, 15.), v(0., 5.4, -3.), 1.1);

	q.batter(v(0., -2., 57.), v(14., 8., 14.), 0.94, ashlar(0x896b50));
	for i in 0..30 {
		let y = 2. - i as f32 * 0.18;
		q.block(v(0., y - 0.17, 63. + i as f32 * 0.35), v(7., 0.34, 0.39), flagstone(0xb99970));
	}
}

fn bridge(q: &mut Quarter, a: Vec3, b: Vec3, w: f32, light: u32) {
	let d = b - a;
	let l = d.length();
	q.section(a, d.x.atan2(d.z), |q| {
		q.block(v(0., -0.45, l * 0.5), v(w, 0.86, l), stone(0xdbc498));
		for side in [-1., 1.] {
			let x = side * (w * 0.5 - 0.18);
			// Carry the springings of the arch down to ground at both rims.
			for z in [0., l] {
				q.cone(v(x, -10., z), 1.27, 0.65, 19., stone(0x77604a));
				q.cylinder(v(x, -1.23, z), 0.84, 0.38, BRASS);
			}
			q.block(v(x, 0.32, l * 0.5), v(0.36, 0.71, l), INK);
			q.block(v(x, 0.98, l * 0.5), v(0.26, 0.13, l), BRASS);
			q.block(v(x - side * 0.4, 0., l * 0.5), v(0.08, 0.025, l), glow(light));
			let n = (l / 2.).ceil() as i32;
			let foot = |i: i32| {
				let t = i as f32 / n as f32;
				v(x, -0.92 - 4.8 * (2. * t - 1.).powi(2), t * l)
			};
			for i in 0..n {
				q.beam(foot(i), foot(i + 1), 0.56, stone(0x935732));
				q.beam(foot(i), v(x, 1., foot(i).z), 0.21, BRONZE);
				q.ball(v(x, 1.07, foot(i).z), Vec3::splat(0.13), glow(light));
			}
		}
	});
}

// Docked and airborne craft share a long spine, recessed cabin,
// canted instrument racks and paired heat shields.
pub(super) fn ship(q: &mut Quarter, hull: u32) {
	let nose = Quat::from_rotation_x(-FRAC_PI_2);
	q.instance(Form::Batter(40), v(0., 0., -1.), v(2.37, 13., 1.26), nose, hull);
	q.instance(Form::Batter(57), v(0., 0.66, -0.55), v(1.46, 4.9, 0.85), nose, glaze(0x142731));
	q.beam(v(0., 0.75, -3.), v(0., 1.25, 2.), 0.098, INK);
	for side in [-1., 1.] {
		q.beam(v(side * 0.55, 0., -1.), v(side * 4.72, -0.49, 4.3), 0.37, INK);
		q.rot(
			v(side * 2.41, -0.12, 1.99),
			v(1.26, 0.24, 6.2),
			Quat::from_rotation_y(side * 0.65),
			hull,
		);
		let p = v(1.77 * side, 0., 1.8);
		q.instance(Form::Batter(62), p, v(1.14, 7.2, 1.33), nose, INK);
		q.instance(Form::Batter(77), p + v(0., 0.28, -1.1), v(1.17, 3.98, 1.12), nose, hull);
		for i in 0..8 {
			q.block(p + v(0., 0.65, 1.29 + i as f32 * 0.23), v(1.23, 0.14, 0.11), alloy(0x66564c));
		}
		q.blade(
			p + v(0., 1.34, 2.45),
			v(0.17, 1.79, 0.76),
			Quat::from_rotation_z(-0.33 * side) * Quat::from_rotation_x(0.49),
			hull,
		);
		q.block(p + Vec3::Z * 3.65, v(1.06, 0.41, 0.24), glow(0xf49749));
		q.beam(v(0.38 * side, 0., -6.), v(0.48 * side, 0., -9.45), 0.083, BRONZE);
	}
}

fn relic(q: &mut Quarter) {
	// The blind meridian. Inlaid stone follows latitude on a black
	// basalt globe. A bare polar cap is visible above the woven courses.
	// The front 36 degrees are entirely open. A pair of folded
	// bronze leaves frames the nave. Side aisles run behind the piers.
	let hub = Vec3::Y * 23.7;
	q.cylinder(Vec3::Y * 8.12, 13.32, 1.08, ashlar(0x604f44));
	q.arc(
		Vec3::Y * 3.8,
		v(13., 13., 7.6),
		Quat::from_rotation_x(-FRAC_PI_2),
		324,
		89,
		ashlar(0x875c47),
	);
	q.cylinder(Vec3::Y * 0.035, 12.91, 0.07, marble(0xe4c592));
	for s in [-1., 1.] {
		q.section(v(s * 3.86, 0., 11.7), s * 0.43, |q| {
			q.block(v(0., 3.64, -1.69), v(0.34, 7.28, 3.44), alloy(JADE));
			for i in 0..9 {
				q.block(v(-s * 0.195, 3.61, -0.33 * i as f32 - 0.2), v(0.11, 6.66, 0.069), BRASS);
			}
		});
		q.block(v(s * 1.64, 0.084, 1.7), v(0.53, 0.035, 19.8), tessera(0x193947));
		for i in 0..4 {
			let p = v(5.24 * s, 0., 7.5 - 5. * i as f32);
			q.cone(p + Vec3::Y * 3.77, 0.81, 0.48, 7.54, marble(0xf4dbac));
			q.cone(p + Vec3::Y * 7., 0.56, 1.42, 1.18, BRASS);
			q.block(p + Vec3::Y * 1.01, v(1.7, 0.29, 1.7), tessera(JADE));
			q.batter(p + v(s * 2., 0.41, 0.), v(1.58, 0.79, 3.38), 0.87, basalt(0x896c57));
			if i < 3 {
				q.arc(
					p + v(0., 4.9, -2.5),
					v(2.88, 2.81, 0.58),
					Quat::from_rotation_y(FRAC_PI_2),
					180,
					83,
					tessera(0x1e484c),
				);
			}
		}
	}
	for i in 0..3 {
		q.cylinder(
			v(0., 0.16 + i as f32 * 0.22, -8.5),
			3.2 - 0.47 * i as f32,
			0.26,
			marble(0xeac092),
		);
	}
	for i in -3..=3 {
		let y = 4.91 - (i as f32).abs() * 0.72;
		q.batter(
			v(i as f32 * 0.62, 0.76 + y * 0.5, -8.8),
			v(0.43, y, 0.56),
			0.44,
			if i == 0 { glow(0xffce7a) } else { BRASS },
		);
	}
	q.light(v(0., 4., -7.5), 0xffae56, 51000., 13.);
	q.light(v(0., 6., 5.), 0xfed69d, 32000., 12.);
	q.ball(hub, Vec3::splat(15.35), 0x202a31);
	let colors = [0x2b555a, 0xa77842, 0x384958, 0x173539, 0x155968, 0x2e404a];
	for j in -15i32..=15 {
		let lat = j as f32 * 0.072;
		let cs = lat.cos();
		for i in 0..96 {
			let a = TAU * (i as f32 + 0.5 * (j % 2) as f32) / 96.;
			let rot = Quat::from_rotation_y(a) * Quat::from_rotation_x(-lat);
			let d = (i % 12i32 - 6).abs();
			let seam = (j.abs() - d) % 9 == 0 || j.abs() == 15;
			let c = if seam { BRASS } else { tile(colors[((j + 16) * 11 + i * 7) as usize % 6]) };
			q.rot(hub + rot * Vec3::Z * 15.33, v(cs * 0.97, 1.064, 0.23), rot, c);
		}
	}
	for s in [-1., 1.] {
		for i in 0..4 {
			let p = v(s * (12.7 + 0.92 * i as f32), 0., 10. - 5.7 * i as f32);
			let h = 15. + i as f32 * 8.;
			q.batter(p + Vec3::Y * h * 0.5, v(3.1, h, 4.88), 0.43, basalt(0x58493d));
			q.blade(p + Vec3::Y * h, v(0.84, 6., 1.16), Quat::from_rotation_z(s * 0.09), BRONZE);
		}
	}
	q.arc(v(0., 0., 12.4), v(5., 8.35, 4.3), Quat::IDENTITY, 180, 64, marble(0xe3bb86));
	q.arc(v(0., 0., 14.59), v(4.5, 7.57, 0.14), Quat::IDENTITY, 180, 95, BRASS);
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn processional_route_reaches_the_dais() {
		let mut q = Quarter::default();
		relic(&mut q);
		// The curved enclosure leaves 36 degrees clear at the entrance.
		// A 2.4 m lane passes below the arch and between the open doors.
		let mut shell = false;
		for part in q.parts {
			let p = part.center;
			if let Form::Arc { degrees: 324, inner } = part.form {
				assert!(part.scale.x * inner as f32 * 0.01 * 18f32.to_radians().sin() > 1.2);
				shell = true;
				continue;
			}
			let radius = match part.form {
				Form::Block | Form::Batter(_) => part.scale * 0.53,
				Form::Arc { inner, .. } if p.z > 12. => {
					assert!(part.scale.x * inner as f32 * 0.01 > 2.4);
					continue;
				}
				Form::Frustum(_) => part.scale * v(1., 0.5, 1.),
				_ => part.scale,
			};
			let half = (part.rotation * Vec3::X).abs() * radius.x
				+ (part.rotation * Vec3::Y).abs() * radius.y
				+ (part.rotation * Vec3::Z).abs() * radius.z;
			if p.y - half.y > 2.4 || p.y + half.y < 0.14 || p.z + half.z < -5. {
				continue;
			}
			assert!(p.x.abs() - half.x > 1.2, "obstruction {part:?}");
		}
		assert!(shell);
	}
}
