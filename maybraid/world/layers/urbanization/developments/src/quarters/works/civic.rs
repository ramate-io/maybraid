//! The interchange, the shift market and the administrative offices.
use super::*;

const UPPER: f32 = 5.4;

pub(super) fn interchange_route() -> Vec<Vec3> {
	vec![
		v(0., 0., -27.5),
		v(0., 0., -18.),
		v(-6., 0., -18.),
		v(-6., 0., -16.2),
		v(-6., UPPER, -2.6),
		v(-10., UPPER, -2.6),
		v(-10., UPPER, 2.6),
		v(12., UPPER, 1.),
		v(12., UPPER, -1.5),
		v(6., UPPER, -1.5),
		v(6., UPPER, 2.6),
		v(6., 0., 16.2),
		v(6., 0., 18.),
		v(0., 0., 18.),
		v(0., 0., 27.5),
	]
}

/// A transfer station. Freight passes beneath a raised concourse that
/// links the two platforms. Fixed stairs work while the lifts stand idle.
pub(super) fn interchange(k: &mut Kit) {
	let (w, d, eave) = (20., 22., 14.);
	let skin = k.pick(1, &[BONE, CONCRETE, ashlar(0xb08a6a)]);
	for s in [-1., 1.] {
		k.wall_z(-d, d, s * w, 0.8, 0., eave, &[(0., 2.5, 4.)], skin);
		k.wall_x(-w, w, s * d, 0.8, 0., eave, &[(0., 5., 8.)], skin);
		// Raised platforms.
		k.slab(s * 12., s * (w - 0.4), -d + 0.4, -3., 0.9, 0.9, CONCRETE);
		k.slab(s * 12., s * (w - 0.4), 3., d - 0.4, 0.9, 0.9, CONCRETE);
		for e in [-1., 1.] {
			for i in 0..4 {
				let top = 0.18 * (i + 1) as f32;
				let z = e * (1.6 + 0.35 * i as f32);
				k.slab(s * 14., s * 18., z, z + e * 0.36, top, top, CONCRETE);
			}
			yard::wagon(k, v(s * 10., 0., e * 13.), 30 + (s + e * 2. + 4.) as u32 * 9);
			k.paint(s * 10. - 1., s * 10. - 0.8, -28., 28., 0., IRON);
			k.paint(s * 10. + 0.8, s * 10. + 1., -28., 28., 0., IRON);
		}
		for i in 0..5 {
			let z = -17.6 + i as f32 * 8.8;
			if i != 2 {
				k.b(v(s * (w + 0.42), 9., z), v(0.1, 6., 6.), GLASS);
				k.d(v(s * (w - 0.42), 9., z), v(0.1, 6., 6.), Finish::Frit.tint(0x9fb8b8));
			}
			k.b(v(s * (w + 0.8), eave * 0.5, z - 4.4), v(1.2, eave, 1.2), PLINTH);
		}
		k.b(v(s * (w + 0.8), eave * 0.5, d), v(1.2, eave, 1.2), PLINTH);
		// Portal pylons.
		for e in [-1., 1.] {
			let p = v(e * 7., 0., s * (d + 1.));
			k.q.batter(p + Vec3::Y * 12., v(3.4, 24., 3.4), 0.7, skin);
			k.b(p + Vec3::Y * 24.4, v(3., 0.8, 3.), COPPER);
			k.d(p + v(0., 14., s * 1.5), v(0.5, 14., 0.4), LAMP);
		}
		k.b(v(0., 9., s * (d + 2.5)), v(12., 0.6, 5.), TEAL);
	}
	// Roof: a sawtooth of glazed monitors.
	for i in 0..5 {
		let z = -d + 4.4 + i as f32 * 8.8;
		let pitch = Quat::from_rotation_x(-0.42);
		k.q.rot(v(0., eave + 1.9, z), v(w * 2. + 1.6, 0.4, 9.8), pitch, ROOF);
		k.b(v(0., eave + 1.9, z + 4.3), v(w * 2., 3.8, 0.2), GLASS);
		for s in [-1., 1.] {
			k.b(v(s * w, eave + 1., z + 2.), v(0.6, 2., 4.4), skin);
		}
	}
	k.b(v(0., eave, 0.), v(w * 2. + 1., 0.6, 0.6), IRON);
	for s in [-1., 1.] {
		k.b(v(0., eave, s * d), v(w * 2. + 1.6, 0.8, 1.4), COPPER);
	}

	// Upper concourse.
	k.slab(-w + 0.4, w - 0.4, -4.2, 4.2, UPPER, 0.45, STEEL);
	k.flight(v(-6., 0., -15.6), v(-6., UPPER, -4.2), 2.8, true);
	k.flight(v(6., 0., 15.6), v(6., UPPER, 4.2), 2.8, true);
	for (z, gap) in [(-4.1, -6.), (4.1, 6.)] {
		k.rail(v(-w + 0.5, UPPER, z), v(gap - 1.5, UPPER, z));
		k.rail(v(gap + 1.5, UPPER, z), v(w - 0.5, UPPER, z));
	}
	for s in [-1., 1.] {
		for e in [-1., 1.] {
			k.b(v(s * 3.6, UPPER * 0.5 - 0.2, e * 3.8), v(0.5, UPPER - 0.4, 0.5), IRON);
			k.b(v(s * 13., UPPER * 0.5, e * 3.8), v(0.5, UPPER, 0.5), IRON);
		}
		// Idle lift cage.
		let p = v(s * 16., 0., -8.);
		for (x, z) in [(-1.5, -1.5), (1.5, -1.5), (-1.5, 1.5), (1.5, 1.5)] {
			k.d(p + v(x, 5., z), v(0.25, 10., 0.25), IRON);
		}
		k.d(p + Vec3::Y * 10., v(3.6, 0.6, 3.6), SAFETY);
		k.d(p + Vec3::Y * 2.4, v(2.6, 3., 2.6), TEAL);
	}
	// Control tower.
	let t = v(-16., 0., 17.);
	let th = 34. + k.u(4) * 10.;
	k.b(t + Vec3::Y * th * 0.5, v(7., th, 7.), skin);
	k.b(t + Vec3::Y * (th + 2.), v(10., 4., 10.), GLASS);
	k.b(t + Vec3::Y * (th + 4.4), v(11.5, 0.8, 11.5), TEAL);
	k.b(t + Vec3::Y * (th + 9.), v(0.5, 9., 0.5), IRON);
	k.d(t + Vec3::Y * (th + 13.6), v(0.9, 0.9, 0.9), FORGE);
	for i in 0..4 {
		k.d(t + v(0., eave + 6. + i as f32 * 3.5, 0.), v(7.2, 1.6, 4.), GLASS);
	}
	if k.far {
		return;
	}
	for s in [-1., 1.] {
		k.bench(v(s * 15., UPPER, -3.), PI);
		k.b(v(s * 15., UPPER + 1.4, 3.6), v(4., 1.6, 0.2), IRON);
		k.b(v(s * 15., UPPER + 1.4, 3.48), v(3.4, 1., 0.05), LAMP);
		k.bench(v(s * 17., 0.9, 10.), s * FRAC_PI_2);
	}
	k.b(v(0., 10.5, 0.), v(6., 2., 0.4), IRON);
	for s in [-1., 1.] {
		k.b(v(0., 10.5, s * 0.22), v(5.2, 1.3, 0.05), OPAL);
		k.b(v(s * 2.5, 12.7, 0.), v(0.1, 2.6, 0.1), IRON);
	}
	for z in [-14., 0., 14.] {
		k.lamp(v(0., 11., z), 50000., 24.);
	}
	k.stroll(v(0., 0., -20.), v(0., 0., 20.), 1.2);
	k.stroll(v(-12., UPPER, 0.), v(12., UPPER, 0.), 0.8);
	k.q.view("works-interchange", v(0., 1.7, -21.), v(0., 6., 0.), 1.2);
}

/// Food stalls under iron trusses, with long mess tables for the shift.
pub(super) fn market(k: &mut Kit) {
	let (w, d, eave) = (17., 19., 6.5);
	let roof = k.pick(2, &[TEAL, alloy(0x587968), RUST]);
	for i in 0..=6 {
		let z = -d + i as f32 * (2. * d / 6.);
		for s in [-1., 1.] {
			k.b(v(s * w, eave * 0.5, z), v(0.5, eave, 0.5), IRON);
			k.b(v(s * 8., (eave + 2.) * 0.5, z), v(0.4, eave + 2., 0.4), IRON);
		}
		if !k.far {
			k.q.arc(v(0., eave + 2., z), v(8., 5., 0.4), Quat::IDENTITY, 180, 95, IRON);
		}
	}
	for s in [-1., 1.] {
		k.q.rot(
			v(s * 12.8, eave + 1., 0.),
			v(11., 0.3, d * 2. + 2.),
			Quat::from_rotation_z(-s * 0.2),
			roof,
		);
		k.b(v(s * 8., eave + 2., 0.), v(0.4, 0.5, d * 2.), COPPER);
		// Glazed clerestory with open gaps for daylight and smoke.
		for i in 0..6 {
			let z = -d + (i as f32 + 0.5) * (2. * d / 6.);
			let c = if i % 2 == 0 { roof } else { GLASS };
			k.q.arc(
				v(0., eave + 2., z),
				v(8.2, 5.2, 2. * d / 6. - 0.6),
				Quat::from_rotation_z(s * 0.85),
				70,
				96,
				c,
			);
		}
	}
	k.b(v(0., eave + 7.4, 0.), v(3., 0.4, d * 2.), roof);
	for e in [-1., 1.] {
		k.q.arc(v(0., eave + 2., e * d), v(8.3, 5.3, 0.6), Quat::IDENTITY, 180, 88, COPPER);
		k.b(v(0., eave + 1.4, e * d), v(10., 1.4, 0.4), RUST);
		k.d(v(0., eave + 1.4, e * (d + 0.22)), v(8., 0.5, 0.06), LAMP);
	}
	// Bell turret.
	k.b(v(0., eave + 9., 0.), v(2.6, 3.4, 2.6), BONE);
	k.q.cone(v(0., eave + 12., 0.), 2.2, 0.2, 2.8, roof);
	for s in [-1., 1.] {
		for i in 0..6 {
			let z = -d + (i as f32 + 0.5) * (2. * d / 6.);
			let id = i + if s > 0. { 6 } else { 0 };
			if k.far {
				k.b(v(s * 14.5, 1.5, z), v(2.6, 3., 4.), [0x984026, 0x2c7063, 0xc9963c][id % 3]);
				continue;
			}
			let h = SeededHash::new(k.seed.wrapping_add(id as u32 * 311));
			k.q.section(v(s * 14.5, 0., z), -s * FRAC_PI_2, |q| {
				bazaar::booth_front(q, h, id);
				q.group(Detail::Fittings, |q| bazaar::booth_shelves(q, h, id));
			});
			if i % 3 != 1 {
				k.q.section(v(s * 5.2, 0., z), FRAC_PI_2, |q| {
					furniture::table(q);
					furniture::benches(q);
					furniture::meal(q);
				});
			}
			if i % 2 == 0 {
				k.lamp(v(s * 6., 5.5, z), 9000., 14.);
				k.b(v(s * 6., 6., z), v(0.6, 0.4, 0.6), LAMP);
			}
		}
		for e in [-1., 1.] {
			k.planter(v(s * 20.5, 0., e * 21.), 1.6);
			k.post_lamp(v(s * 4., 0., e * 22.));
		}
		k.bench(v(s * 21., 0., 0.), s * FRAC_PI_2);
	}
	k.stroll(v(0., 0., -21.), v(0., 0., 21.), 1.3);
	k.q.view("works-market", v(0., 1.7, -22.), v(0., 4., 0.), 1.2);
}

/// Four Loom Gate towers around a public concourse, crowned with
/// industrial plant and linked by an enclosed skybridge.
pub(super) fn offices(k: &mut Kit, floors: u8) {
	let floors = floors.clamp(4, 14);
	let mut towers = Vec::new();
	for (i, (s, e)) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)].into_iter().enumerate() {
		let key = i as u32 * 17;
		let levels = (i32::from(floors) + (k.u(key) * 4.) as i32 - 1 - if e < 0. { 2 } else { 0 })
			.clamp(3, 15) as u8;
		let dye = k.pick(key + 1, &[0x8a4a38, 0x3f5f66, 0x6a6670, 0xa0703e, 0x4a5a4a]);
		towers.push((
			v(s * 14.5, 0.02, e * 11.2),
			-s * FRAC_PI_2,
			levels,
			dye,
			k.u(key + 2),
			i as u8,
		));
	}
	let low = towers.iter().map(|t| t.2).min().unwrap_or(3);
	if k.far {
		for &(at, yaw, levels, dye, ..) in &towers {
			let h = 3.8 * f32::from(levels);
			k.at(at, yaw, |k| {
				k.b(Vec3::Y * h * 0.5, v(20., h, 12.4), 0xc8b49a);
				for j in 1..levels {
					k.b(v(0., j as f32 * 3.8 + 2., 6.25), v(18., 1.8, 0.2), 0x2c3c48);
				}
				k.b(v(0., h * 0.5, -6.25), v(8., h, 0.3), dye);
				k.b(v(0., h, 0.), v(20.4, 0.6, 12.8), dye);
			});
		}
	} else {
		modern::loom::works_towers(k.q, &towers);
	}
	// Rooftop plant and masts.
	for &(at, _, levels, _, phase, _) in &towers {
		let h = 3.8 * f32::from(levels);
		k.b(at + v(0., h + 1.5, 3.), v(6., 3., 6.), CONCRETE);
		k.q.cylinder(at + v(0., h + 2.5, -4.), 2., 5., TEAL);
		if phase > 0.5 {
			k.b(at + v(0., h + 8., 3.), v(0.5, 10., 0.5), IRON);
		}
	}
	// Enclosed skybridge, a sealed link above the concourse.
	let y = 3.8 * f32::from(low.saturating_sub(1).max(2)) + 1.8;
	k.b(v(0., y, 11.2), v(16., 3.2, 4.), GLASS);
	for e in [-1.7, 1.7] {
		k.b(v(0., y + e, 11.2), v(16., 0.4, 4.6), IRON);
	}
	for e in [-1., 1.] {
		for s in [-1., 1.] {
			k.planter(v(s * 5., 0., e * 22.8), 1.);
		}
	}
	k.stroll(v(0., 0., -20.), v(0., 0., 20.), 1.4);
	k.q.view("works-offices", v(0., 1.7, -23.), v(0., 12., 10.), 1.2);
}
