//! A single ellipse spanning two banks of occupied piers. The rooms
//! and the quays keep human dimensions as the clear span grows.
use super::*;

const WHITE: u32 = marble(0xfffefa);
const SHADE: u32 = marble(0xd5dce0);
const RIB: u32 = basalt(0x394354);

pub(super) fn station(q: &mut Quarter, i: usize, z: f32, crossings: [f32; 3]) {
	// A hall takes three consecutive stations, including all their inner skins.
	let cut = if crossings.iter().any(|&c| (c - z).abs() <= 5.) { 162 } else { 180 };
	let end = i == 0 || i == 18;
	let radius = if end || i % 3 == 0 { 60. } else { 58.5 };
	let ratio = if radius == 60. { 80 } else { 82 };
	q.arc(
		v(0., 0., z),
		v(radius, 108. * radius / 60., 5.),
		Quat::IDENTITY,
		cut,
		ratio,
		if end { WHITE } else { SHADE },
	);
	// Alternating wide and narrow reveals keep the long view legible.
	let depth = if i % 2 == 0 { 1.6 } else { 0.74 };
	for (r, d, inner, mat) in [
		(48.2, depth, 97, RIB),
		(46.84, depth * 0.6, 99, COPPER),
		(46.51, 0.17, 99, if i % 2 == 0 { LAMP } else { INK }),
	] {
		q.arc(v(0., 0., z + 2.49 - d * 0.5), v(r, r * 1.8, d), Quat::IDENTITY, cut, inner, mat);
	}
	if end {
		let sign = if i == 0 { 1. } else { -1. };
		for (r, d, inner, mat) in [
			(60., 0.43, 99, SHADE),
			(50., 0.55, 96, RIB),
			(49., 0.67, 99, COPPER),
			(48., 0.7, 99, LAMP),
		] {
			q.arc(
				v(0., 0., z + sign * (2.5 + 0.5 * d)),
				v(r, r * 1.8, d),
				Quat::IDENTITY,
				180,
				inner,
				mat,
			);
		}
		// The cut lines land exactly on the five degree mesh stations.
		q.group(Detail::Structure, |q| {
			for step in -17..=17 {
				let angle = step as f32 * PI / 36.;
				let at = |r: f32| v(angle.sin() * r, angle.cos() * r * 1.8, z + sign * 2.54);
				q.beam(
					at(50.),
					at(59.45),
					if step % 3 == 0 { 0.24 } else { 0.126 },
					if step % 3 == 0 { COPPER } else { RIB },
				);
			}
		});
	}
	// Tapered shoulders follow the old row of copper points. A solid
	// backing at the outer edge leaves the hall doors clear underneath.
	if i % 3 == 0 {
		for side in [-1., 1.] {
			let h = 58. - i as f32 * 1.26;
			let p = v(side * 56.4, 0., z);
			q.batter(p + Vec3::Y * (h + 12.) * 0.5, v(8.6, h - 12., 4.5), 0.57, WHITE);
			q.instance(
				Form::Shard,
				p + Vec3::Y * h,
				v(3.32, 18., 3.58),
				Quat::from_rotation_z(-0.18 * side),
				COPPER,
			);
		}
	}
}

// The surrounding section has already moved the walk and doorways out
// 27 m. The local Z axis through the room runs from one gallery to the other.
pub(super) fn hall(q: &mut Quarter, side: f32, z: f32) {
	q.section(v(side * 27., 0., z), FRAC_PI_2, |q| {
		q.block(v(0., GALLERY - 0.23, 0.), v(15., 0.46, 16.6), TEAL);
		q.block(v(0., 13.9, 0.), v(14.99, 8.6, 13.6), SHADE);
		for s in [-1., 1.] {
			q.block(v(s * 7.16, 4.83, 0.), v(0.66, 9.66, 14.54), RIB);
			for y in [0., GALLERY] {
				// Open door in the middle, flanked by deep window seats.
				for edge in [-1., 1.] {
					let x = edge * 4.64;
					q.block(v(edge * 6.34, y + 2.28, s * 6.64), v(1.29, 4.56, 0.97), WHITE);
					q.block(v(x, y + 0.52, s * 6.64), v(4.69, 1.04, 0.92), SHADE);
					q.block(v(x, y + 1.06, s * 6.64), v(4.69, 0.12, 1.16), COPPER);
					q.block(v(x, y + 4.13, s * 6.64), v(4.69, 0.87, 0.94), TEAL);
					q.block(v(edge * 2.42, y + 2.28, s * 6.64), v(0.57, 4.56, 1.12), WHITE);
				}
				q.arc(
					v(0., y + 1.85, s * 6.64),
					v(2.53, 2.71, 1.01),
					Quat::IDENTITY,
					180,
					84,
					TEAL,
				);
				q.arc(
					v(0., y + 1.85, s * 7.16),
					v(2.23, 2.37, 0.064),
					Quat::IDENTITY,
					180,
					96,
					COPPER,
				);
				q.block(v(s * 1.82, y + 0.02, 0.), v(0.12, 0.045, 14.), tessera(0x39857a));
			}
		}
		for y in [0., GALLERY] {
			let dye = if (side > 0.) == (y == 0.) { 0x94482f } else { 0x277070 };
			q.instance(
				Form::Runner,
				v(0., y + 0.059, 0.),
				v(2.05, 0.045, 13.33),
				Quat::IDENTITY,
				Finish::Sailcloth.tint(dye),
			);
			for s in [-1., 1.] {
				q.block(v(0., y + 4.41, s * 6.64), v(13.66, 0.32, 1.17), TEAL);
				// Cushioned window benches in the light on either side of the aisle.
				for edge in [-1., 1.] {
					let at = v(edge * 4.37, y, s * 5.55);
					q.block(at + Vec3::Y * 0.168, v(3.14, 0.336, 0.71), wood(0x814733));
					q.instance(
						Form::Palm(PalmSkin::Cushion),
						at + Vec3::Y * 0.409,
						v(3.15, 0.165, 0.75),
						Quat::IDENTITY,
						Finish::Linen.tint(dye),
					);
				}
			}
			q.block(v(0., y + 0.016, 0.), v(3.5, 0.034, 13.78), flagstone(0xd6bea0));
			for x in [-5.6, 0., 5.6] {
				q.block(v(x, y + 4.4, 0.), v(0.28, 0.32, 12.45), wood(0x805237));
				q.block(v(x, y + 4.219, 0.), v(0.094, 0.044, 11.65), LAMP);
			}
		}
	});
}

pub(super) fn streets(q: &mut Quarter, [a, b, c]: [f32; 3]) {
	// A continuous paved path from each doorway to the launch lane.
	for s in [-1., 1.] {
		for street in [a, b, c] {
			q.block(v(s * 25.14, 0.009, street), v(43.6, 0.018, 3.76), flagstone(0xb8ae9d));
			for edge in [-1., 1.] {
				q.block(v(s * 25.14, 0.018, street + edge * 1.83), v(43.6, 0.018, 0.1), COPPER);
			}
		}
	}
	q.view("meridian-wing", v(59.48, 1.62, b - 1.32), v(53.5, 1.5, b + 0.88), 1.35);
	q.view(
		"meridian-upper",
		v(-59., GALLERY + 1.62, b + 0.74),
		v(-53., GALLERY + 1.63, b - 1.62),
		1.39,
	);
}
