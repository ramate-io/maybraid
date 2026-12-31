//! The House of Measures. When water reaches a brass band in the
//! court, the keepers open the corresponding sluice to the city.

use super::*;

const CLAY: u32 = Finish::Cast.tint(0xb65434);
const OXIDE: u32 = Finish::Cast.tint(0x8e3929);
const SUN: u32 = Finish::Cast.tint(0xd77949);
const PEARL: u32 = marble(0xffefd0);
const TEAL: u32 = glaze(0x137475);
const BRONZE: u32 = brass(0xd3994b);
const BEAM: u32 = wood(0x593324);
const SHADE: u32 = matte(0x351e21);

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let h = SeededHash::new(seed);
	q.block(vec3(0., -0.17, 0.), vec3(39.6, 0.42, 18.4), stone(0xac694c));
	// The flanking reservoirs double as buttresses for the vaulted entrance.
	for (i, s) in [-1., 1.].into_iter().enumerate() {
		let wing = 10.65 + 1.15 * h.unit(81 + i as u32);
		// Hollow side reservoirs. Leave the centre of each wing open
		// from the pool to the service stair up to the aqueduct.
		for (x, z, w, d) in
			[(14., -6.85, 11.52, 0.5), (19.41, 0.9, 0.54, 16.), (8.52, 2.87, 0.6, 2.26)]
		{
			q.block(vec3(s * x, wing * 0.5, z), vec3(w, wing, d), CLAY);
		}
		for (x, w) in [(11.09, 5.32), (18.29, 3.12)] {
			q.block(vec3(s * x, wing, 0.95), vec3(w, 0.57, 14.86), PEARL);
		}
		q.batter(vec3(s * 8.75, 9.18, -4.25), vec3(7.7, 18.36, 8.), 0.76, OXIDE);
		q.batter(vec3(s * 8.8, 19.42, -4.18), vec3(5.82, 3.35, 5.73), 0.84, CLAY);
		q.batter(vec3(s * 8.8, 20.92, -4.18), vec3(5.44, 0.48, 5.38), 0.97, PEARL);
		catcher(q, vec3(s * 8.8, 21.13, -4.18), 2.14, s * 0.27);
		for j in 0..3 {
			let x = s * (6.29 + j as f32 * 2.27);
			let height = if j == 1 { 19.6 } else { 22.2 };
			rib(q, vec3(x, 0., -8.06), height, 1.17, h.unit(30 + j));
		}
		// Stepped storehouse wings with access ladders of permanent
		// hardwood pegs for the annual replastering.
		for j in 0..4 {
			let x = s * (12.91 + j as f32 * 2.19);
			let height = wing + if j == 3 { 3.45 } else { 1.2 + 1.17 * h.unit(44 + j) };
			rib(q, vec3(x, 0., -6.8), height, 1.20, h.unit(54 + j));
			if j < 3 {
				slit(q, vec3(x + s * 1.09, wing - 2.9, -6.92), 2.87);
			}
		}
		for j in 0..6 {
			let z = -5.27 + j as f32 * 2.56;
			q.section(vec3(s * 19.15, 0., z), -s * FRAC_PI_2, |q| {
				rib(q, Vec3::ZERO, wing + 0.86 + h.unit(91 + j), 1.14, h.unit(60 + j));
			});
		}
		// A continuous raised lip guides runoff along the roof.
		q.block(vec3(s * 15.25, wing, -4.65), vec3(2.84, 0.57, 3.7), PEARL);
		for x in [7.4, 9.75] {
			slit(q, vec3(s * x, 14.85, -7.65), 3.35);
		}
		q.arc_sail(
			vec3(s * 11.1, 14.53, -8.12),
			vec3(s * 18.95, 10.12, -7.42),
			1.07,
			1.75,
			cloth(0x185457),
		);
	}
	gate(q);
	tower(q, h);
	court(q);
}

fn slit(q: &mut Quarter, p: Vec3, height: f32) {
	q.block(p + Vec3::Z * 0.19, vec3(0.55, height, 0.69), SHADE);
	q.ball(p + Vec3::Y * height * 0.5, vec3(0.29, 0.47, 0.16), SHADE);
	q.block(p - Vec3::Y * height * 0.49, vec3(0.94, 0.19, 0.60), PEARL);
	for j in [-1., 1.] {
		q.block(p + vec3(j * 0.12, 0., -0.18), vec3(0.04, height, 0.07), BEAM);
	}
}

fn rib(q: &mut Quarter, p: Vec3, h: f32, w: f32, age: f32) {
	let clay = if age > 0.6 { Finish::Cast.tint(0xc9673a) } else { SUN };
	q.batter(p + Vec3::Y * h * 0.5, vec3(w * 1.51, h, w * 1.96), 0.49, clay);
	q.cone(p + Vec3::Y * (h - 0.37), w * 0.46, w * 0.24, 1.58, clay);
	q.cone(p + Vec3::Y * (h + 0.50), w * 0.26, w * 0.11, 0.68, PEARL);
	q.ball(p + Vec3::Y * (h + 0.84), Vec3::splat(0.16), glaze(PEARL));
	// The pegs diminish with the lean of the pier.
	q.group(Detail::Facade, |q| {
		for level in 1..=(h / 2.16) as u32 {
			let y = level as f32 * 2.03 + age * 0.28;
			let nose = w * (0.96 - 0.47 * y / h);
			let pin = p + vec3(0., y, -nose);
			q.block(pin, vec3(0.23, 0.22, 1.44), BEAM);
			if level % 3 == 1 {
				q.block(pin - Vec3::Z * 0.67, vec3(0.24, 0.23, 0.075), BRONZE);
			}
		}
	});
}

// Consecutive chords follow a tall half ellipse. The vault is hollow
// through its full depth. The open rim carries a veined marble gauge.
fn gate(q: &mut Quarter) {
	let spring = 5.66;
	let point = |j: usize| {
		let t = j as f32 * PI / 24.;
		vec3(5.44 * t.cos(), spring + 7.27 * t.sin(), -5.47)
	};
	for j in 0..24 {
		let a = point(j);
		let b = point(j + 1);
		let d = b - a;
		let turn = Quat::from_rotation_z(d.y.atan2(d.x));
		let out = turn * Vec3::NEG_Y;
		let p = a.midpoint(b);
		q.rot(p, vec3(d.length() + 0.20, 1.28, 6.12), turn, marble(0xe3cdb1));
		for (r, width, paint) in
			[(-0.48, 0.24, tessera(0x236961)), (0.06, 0.97, PEARL), (0.65, 0.4, SUN)]
		{
			q.rot(
				p + out * r - Vec3::Z * 3.24,
				vec3(d.length() + 0.2, width, 0.55 + r * 0.14),
				turn,
				paint,
			);
		}
		q.group(Detail::Facade, |q| {
			q.rot(
				p + out * 0.08 - Vec3::Z * 3.54,
				vec3(0.27, 0.27, 0.12),
				turn * Quat::from_rotation_z(PI * 0.25),
				BRONZE,
			);
		});
		q.rot(p + out * (-0.57), vec3(0.17, 0.27, 6.18), turn, BEAM);
	}
	for s in [-1., 1.] {
		// Blue inlays show where each covered mill race passes below
		// the threshold, leaving the centre clear for processions.
		let line = vec3(s * 3.89, 0.043, -5.36);
		q.block(line, vec3(0.58, 0.028, 7.68), TEAL);
		for edge in [-1., 1.] {
			q.block(line + vec3(edge * 0.31, 0., 0.), vec3(0.055, 0.043, 7.68), BRONZE);
		}
		for j in 0..7 {
			let p = line + vec3(0., 0.025, j as f32 * 1.12 - 3.34);
			q.rot(p, vec3(0.23, 0.025, 0.23), Quat::from_rotation_y(0.25 * PI), PEARL);
		}
		for (x, width, c) in [(5.01, 0.26, TEAL), (5.56, 0.84, PEARL)] {
			q.block(vec3(s * x, spring * 0.5, -8.65), vec3(width, spring, 0.61), c);
		}
		for z in [-8.42, -5.49, -2.55] {
			q.cone(vec3(s * 5.14, spring * 0.5, z), 0.55, 0.37, spring, PEARL);
			for y in [0.5, 5.3] {
				q.cylinder(vec3(s * 5.14, y, z), 0.6, 0.52, TEAL);
			}
		}
	}
	// A plumb line above the hanging measures.
	q.group(Detail::Facade, |q| {
		let needle = vec3(0., 10.47, -8.49);
		q.beam(needle, vec3(0., 12.84, -8.49), 0.12, BRONZE);
		q.cone(needle - Vec3::Y * 0.62, 0.038, 0.3, 1.33, BRONZE);
		for s in [-1., 1.] {
			q.beam(needle, needle + vec3(1.13 * s, 0., 0.), 0.085, BRONZE);
			for j in 0..3 {
				let x = (j as f32 + 1.) * 0.31;
				let p = needle + vec3(s * x, -1.42 + x * 0.65, 0.);
				q.beam(p, p + Vec3::Y * 0.5, 0.036, BRONZE);
				q.cone(p, 0.123, 0.058, 0.23, BRONZE);
			}
		}
	});
	// The two curb lights tell arriving carriers where to set down jars.
	for s in [-1., 1.] {
		let lamp = vec3(s * 4.24, 2.69, -7.8);
		q.beam(lamp, lamp + vec3(s * 0.96, 1., 0.), 0.13, BRONZE);
		q.ball(lamp, vec3(0.32, 0.49, 0.32), glow(0xffbd68));
		q.torus(lamp, 0.34, 0.045, Quat::IDENTITY, BRONZE);
		q.light(lamp, 0xffb573, 2200., 5.7);
	}
}

// Split vanes direct a storm down to the trough. The gaps form
// a forked tally, repeated in miniature at the sluice houses.
fn catcher(q: &mut Quarter, at: Vec3, r: f32, yaw: f32) {
	q.section(at, yaw, |q| {
		q.batter(Vec3::Y * r * 0.22, vec3(1.96, 0.54, 1.17) * r, 0.87, OXIDE);
		for s in [-1., 1.] {
			for j in 0..3 {
				let k = j as f32;
				let x = s * (0.23 + k * 0.257);
				let h = 1.72 + 0.49 * k + s * 0.14;
				let rot = Quat::from_rotation_z(-s * (0.12 + k * 0.048));
				let foot = vec3(x, 0.28, k * 0.14) * r;
				q.instance(
					Form::Batter(40),
					foot + rot * Vec3::Y * (h * r * 0.5),
					vec3(0.4, h, 0.6) * r,
					rot,
					if j == 2 { OXIDE } else { CLAY },
				);
				q.beam(
					foot + vec3(0., 0., -0.31) * r,
					foot + rot * vec3(0., h, -0.14) * r,
					r * 0.066,
					BRONZE,
				);
				q.blade(foot + rot * Vec3::Y * h * r, vec3(0.101, 0.48, 0.146) * r, rot, BRONZE);
			}
		}
		for j in 0..3 {
			let p = vec3(0., 0.83 + 0.39 * j as f32, -0.16) * r;
			q.rot(
				p,
				vec3(0.32, 0.32, 0.21) * r,
				Quat::from_rotation_z(PI * 0.25),
				if j == 2 { TEAL } else { BRONZE },
			);
		}
		q.beam(Vec3::ZERO, Vec3::Y * r * 1.65, 0.17, BEAM);
	});
}

fn tower(q: &mut Quarter, h: SeededHash) {
	// Raised on the far reservoir, seen through the open roof of the court.
	let base = vec3(0., 0., 6.75);
	q.batter(base + Vec3::Y * 12.35, vec3(13.88, 24.7, 6.40), 0.69, CLAY);
	q.batter(base + Vec3::Y * 26., vec3(9.68, 4.09, 4.39), 0.87, SUN);
	q.batter(base + Vec3::Y * 28., vec3(8.98, 0.68, 4.94), 0.94, PEARL);
	for s in [-1., 1.] {
		q.batter(vec3(s * 7.28, 7.23, 6.62), vec3(4.95, 14.46, 5.91), 0.91, OXIDE);
		for i in 0..3 {
			let x = s * (1.36 + 1.96 * i as f32);
			rib(
				q,
				vec3(x, 0., 4.36),
				26.36 + i as f32 * 1.47 + h.unit(i + 61),
				1.22,
				h.unit(i + 51),
			);
			slit(q, vec3(x - s * 0.96, 20.94, 4.22), 4.94);
		}
		// Bridge the high masonry ribs with a line of cantilevered
		// timber braces that also fasten the storm cloth.
		for y in [11.41, 17.76, 24.43] {
			q.beam(vec3(s * 5.4, y, 4.25), vec3(s * 4.81, y, 6.28), 0.47, BEAM);
		}
		q.batter(vec3(s * 5.12, 12.64, 7.09), vec3(2.65, 25.28, 5.21), 0.68, SUN);
		q.arc_sail(
			vec3(s * 5.31, 24.9, 4.31),
			vec3(s * 8.81, 20.65, -4.17),
			1.38,
			1.78,
			cloth(0xd29644),
		);
	}
	catcher(q, base + vec3(0., 28.22, -1.17), 3.74, (h.unit(121) - 0.5) * 0.34);
}

fn court(q: &mut Quarter) {
	let pool = vec3(0., 0., 0.30);
	q.cylinder(pool + Vec3::Y * 0.17, 3.41, 0.30, stone(0xebba80));
	q.cylinder(pool + Vec3::Y * 0.39, 3.06, 0.33, TEAL);
	q.cylinder(pool + Vec3::Y * 0.57, 2.97, 0.09, glaze(0x208f94));
	q.torus(pool + Vec3::Y * 0.59, 3., 0.134, Quat::IDENTITY, PEARL);
	for i in 0..36 {
		let t = TAU * i as f32 / 36.;
		q.rot(
			pool + vec3(t.cos() * 3.63, 0.065, t.sin() * 3.63),
			vec3(0.43, 0.08, 0.32),
			Quat::from_rotation_y(-t),
			if i % 3 == 0 { PEARL } else { TEAL },
		);
	}
	// A chain brings the overflow into the centre without splashing
	// the measured steps. The pool and the gate share the same gauge.
	q.beam(pool + Vec3::Y * 10.49, vec3(0., 10.49, 4.61), 0.58, BEAM);
	q.group(Detail::Facade, |q| {
		q.cone(pool + Vec3::Y * 10., 0.31, 0.68, 0.81, BRONZE);
		for i in 0..23 {
			let p = pool + Vec3::Y * (9.51 - i as f32 * 0.39);
			q.torus(
				p,
				0.241,
				0.056,
				Quat::from_rotation_y(i as f32 * FRAC_PI_2) * Quat::from_rotation_x(FRAC_PI_2),
				BRONZE,
			);
			if i % 5 == 4 {
				q.cone(p, 0.15, 0.56, 0.48, TEAL);
				q.torus(p + Vec3::Y * 0.23, 0.55, 0.054, Quat::IDENTITY, BRONZE);
			}
		}
	});
	for r in [0.32, 0.68, 1.12, 1.75] {
		q.torus(pool + Vec3::Y * 0.615, r, 0.021, Quat::IDENTITY, glaze(0x82dace));
	}
	for s in [-1., 1.] {
		// Matching tally rods on the reservoir face. Small white
		// washers count a ration, turquoise discs mark a full cistern.
		let foot = vec3(s * 2.35, 0., 3.22);
		q.block(foot + vec3(0., 4.81, 0.36), vec3(0.98, 9.62, 1.26), OXIDE);
		q.group(Detail::Facade, |q| {
			q.block(foot + vec3(0., 4.61, -0.29), vec3(0.23, 9.22, 0.15), BRONZE);
			for j in 1..21 {
				let at = foot + vec3(0., j as f32 * 0.43, -0.37);
				if j % 5 == 0 {
					q.torus(at, 0.34, 0.064, Quat::from_rotation_x(FRAC_PI_2), BRONZE);
					q.ball(at, vec3(0.26, 0.26, 0.13), TEAL);
				} else {
					q.block(at, vec3(0.37 + 0.11 * (j % 2) as f32, 0.09, 0.076), PEARL);
				}
			}
		});
		for z in [-1.81, 2.69] {
			let p = vec3(s * 5.67, 0., z);
			q.cone(p + Vec3::Y * 3.65, 0.63, 0.36, 7.3, PEARL);
			q.cone(p + Vec3::Y * 7.44, 0.36, 0.92, 0.77, OXIDE);
			q.block(p + Vec3::Y * 7.89, vec3(5.42, 0.36, 0.35), BEAM);
			let urn = p + Vec3::X * s * 1.01;
			q.torus(urn + Vec3::Y * 0.63, 0.395, 0.04, Quat::IDENTITY, TEAL);
			q.torus(urn + Vec3::Y * 1.21, 0.27, 0.035, Quat::IDENTITY, PEARL);
			q.ball(urn + Vec3::Y * 0.58, vec3(0.39, 0.57, 0.39), SUN);
			q.cone(urn + Vec3::Y * 1.09, 0.15, 0.27, 0.25, OXIDE);
		}
		q.block(vec3(s * 6.16, 8.21, 0.46), vec3(4.55, 0.31, 6.92), BEAM);
		let lamp = vec3(3.32 * s, 3.58, 2.84);
		q.beam(lamp, vec3(4.21 * s, 8.13, 2.97), 0.044, BRONZE);
		q.ball(lamp, vec3(0.34, 0.67, 0.34), glow(0xffc377));
		q.torus(lamp, 0.52, 0.055, Quat::from_rotation_z(0.48 * s), BRONZE);
		q.cone(lamp + Vec3::Y * 0.62, 0.33, 0.08, 0.31, TEAL);
		q.light(lamp, 0xffca82, 3800., 6.24);
	}
	q.view("well", vec3(-1.94, 2.18, -6.99), vec3(0., 3.19, 0.87), 1.21);
}
