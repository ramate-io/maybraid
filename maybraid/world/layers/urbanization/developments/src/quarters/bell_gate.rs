//! The Dusk Chime. Three swept roofs frame an open belfry. The casting
//! carries a tilted calendar ring with twelve enamel markers. The circular
//! aperture in its masonry plinth continues the lane at street level.
use super::*;

const PINE: u32 = 0x193c3c;
const JADE: u32 = 0x197460;
const OXBLOOD: u32 = 0x952f23;
const SUN: u32 = 0xffbb48;
const BUFF: u32 = 0xe8cc99;

pub(super) fn build(q: &mut Quarter, seed: u32) {
	tower(q, seed, false)
}

pub(super) fn walkable(q: &mut Quarter, seed: u32) {
	let hand = if SeededHash::new(seed).unit(819) < 0.5 { -1. } else { 1. };
	tower(q, seed, true);
	let h = 8.345;
	let timber = wood(0x623a29);
	let cut = stone(0x998878);
	q.block(vec3(0., 7.255, 0.), vec3(10.62, 1.57, 6.7), stone(0x9b8d78));
	q.block(vec3(0., 8.006, 0.), vec3(12.04, 0.28, 10.08), timber);
	// Four strips around the original tile dais, flush with its surface.
	for s in [-1., 1.] {
		q.block(vec3(0., h - 0.1, s * 4.115), vec3(11.9, 0.20, 1.85), wood(0xa57351));
		q.block(vec3(s * 5.145, h - 0.1, 0.), vec3(1.61, 0.2, 6.38), wood(0xa57351));
		for x in [-4.67, -2.34, 0., 2.34, 4.67] {
			q.beam(vec3(x, 6.53, s * 3.35), vec3(x, 7.91, s * 4.88), 0.24, timber);
		}
	}
	let rail = |q: &mut Quarter, a: Vec3, b: Vec3| {
		let n = (a.distance(b) / 1.23).ceil() as usize;
		for i in 0..=n {
			let p = a.lerp(b, i as f32 / n as f32);
			q.block(p + Vec3::Y * 0.49, vec3(0.103, 1., 0.103), timber);
		}
		for y in [0.35, 0.88, 1.] {
			q.beam(
				a + Vec3::Y * y,
				b + Vec3::Y * y,
				if y == 1. { 0.116 } else { 0.065 },
				if y == 1. { lacquer(0x863d2b) } else { timber },
			);
		}
	};
	let pt = |x: f32, y: f32, z: f32| vec3(hand * x, y, z);
	for (x, z, x1, z1) in [
		(-5.91, -4.97, 7.61, -4.97),
		(-5.91, 4.97, 5.91, 4.97),
		(-5.91, -4.97, -5.91, 4.97),
		(5.91, -3.32, 5.91, 4.97),
		(7.61, -4.97, 7.61, -3.36),
	] {
		rail(q, pt(x, h, z), pt(x1, h, z1));
	}
	// Two solid flights alongside a single pier. The far landing
	// turns the climb back to the open side of the bell gallery.
	for i in 0..22 {
		let z = -3.36 + (i as f32 + 0.5) * 0.36;
		for (x, j) in [(8.53, i + 1), (6.81, 44 - i)] {
			let height = h * j as f32 / 44.;
			q.block(
				pt(x, height / 2., z),
				vec3(1.72, height, 0.36),
				if j % 5 == 0 { stone(0xa99985) } else { cut },
			);
		}
	}
	q.block(pt(7.67, h * 0.25, 5.4), vec3(3.44, h / 2., 1.68), cut);
	q.block(pt(6.81, h * 0.5, -4.20), vec3(1.72, h, 1.68), stone(0x968575));
	rail(q, pt(9.32, 0., -3.36), pt(9.32, h * 0.5, 4.56));
	rail(q, pt(7.67, h, -3.36), pt(7.67, h * 0.5, 4.56));
	rail(q, pt(9.32, h * 0.5, 4.56), pt(9.32, h * 0.5, 6.17));
	rail(q, pt(9.32, h * 0.5, 6.17), pt(6.02, h * 0.5, 6.17));
	rail(q, pt(6.02, h * 0.5, 6.17), pt(6.02, h * 0.5, 4.56));
	rail(q, pt(6.02, h * 0.5, 4.56), pt(6.02, h, -3.36));
	for i in 0..6 {
		let z = -2.70 + i as f32 * 1.32;
		q.block(
			pt(9.43, (z + 3.36) * 0.251, z),
			vec3(0.19, (z + 3.36) * 0.502, 0.17),
			stone(0x786b5e),
		);
	}
	q.view("bell-foot", pt(8.53, 1.62, -4.2), pt(8.53, 4.82, 3.36), 1.24);
	q.view("bell-turn", pt(8.53, h * 0.5 + 1.62, 5.4), pt(6.81, h + 0.7, -4.), 1.42);
	q.view("bell-landing", pt(6.81, h + 1.62, -4.2), pt(0., h + 2., -0.61), 1.28);
	q.view("bell-walk", pt(0., h + 1.62, -4.2), pt(0., 12.1, 0.), 1.48);
	q.view("bell-market", pt(-2.1, h + 1.62, -4.2), pt(1.2, 3.5, -26.), 1.21);
	q.view("bell-side", pt(16., 10., -17.), pt(3.3, 7.4, 0.), 1.29);
}

fn tower(q: &mut Quarter, seed: u32, walkable: bool) {
	let hash = SeededHash::new(seed);
	gate(q);
	// A broad eave skirts the raised terrace. The lower frame remains
	// clear through the arch. Only the corner posts carry the belfry.
	if !walkable {
		q.giwa(vec3(0., 6.46, 0.), 13.8, 10.1, 1.72, 0x214443);
	}
	q.block(vec3(0., 7.99, 0.), vec3(8.36, 0.46, 6.1), lacquer(OXBLOOD));
	q.block(vec3(0., 8.25, 0.), vec3(8.68, 0.19, 6.38), glaze(JADE));
	pavilion(q, 3.48, 2.51, 8.34, 15.52);
	for side in [-1., 1.] {
		for j in -2..=2 {
			q.cylinder(vec3(side * 3.51, 8.82, j as f32 * 0.96), 0.091, 0.97, lacquer(OXBLOOD));
		}
		for y in [8.54, 9.28] {
			q.block(vec3(3.51 * side, y, 0.), vec3(0.18, 0.14, 5.54), lacquer(OXBLOOD));
		}
	}
	bell(q);
	q.giwa(vec3(0., 15.51, 0.), 12.8, 9.52, 2.42, 0x193e43);
	// The small lookout presents sky between the two high ridges.
	q.block(vec3(0., 17.75, 0.), vec3(4.72, 0.41, 3.55), lacquer(OXBLOOD));
	pavilion(q, 1.78, 1.18, 17.92, 19.98);
	q.giwa(vec3(0., 19.97, 0.), 7.42, 5.95, 1.83, 0x224a46);
	for (h, r) in [(21.78, 0.52), (22.31, 0.32), (22.76, 0.15)] {
		q.ball(Vec3::Y * h, Vec3::splat(r), brass(SUN));
	}
	q.cone(Vec3::Y * 22.86, 0.19, 0.012, 2.54, brass(SUN));
	garden(q, hash, -1., 1.);
	garden(q, hash, 1., 0.68);
}

// East Ridge keeps the masonry and casting. A high, open gable vents
// the bell chamber between two lower folds that turn up over the lane.
pub(super) fn ridge(q: &mut Quarter, seed: u32) {
	let frame = alloy(0x3c515d);
	let edge = brass(0xbc8250);
	gate(q);
	q.block(Vec3::Y * 7.21, vec3(9.64, 1.47, 6.54), stone(0x978679));
	q.block(Vec3::Y * 8.10, vec3(10.44, 0.49, 7.04), frame);
	q.block(Vec3::Y * 8.31, vec3(10.57, 0.092, 7.13), edge);
	for hand in [-1., 1.] {
		for end in [-1., 1.] {
			let p = vec3(3.48 * hand, 8.34, 2.51 * end);
			q.cylinder(p + Vec3::Y * 0.15, 0.51, 0.31, stone(BUFF));
			let fork = p + Vec3::Y * 5.31;
			q.beam(p, fork, 0.55, lacquer(0x69352e));
			for dx in [-0.54, 0.98] {
				q.beam(fork, vec3((3.48 + dx) * hand, 17.33, 2.51 * end), 0.32, frame);
			}
			q.beam(fork, vec3(6.55 * hand, 15.69, 4.17 * end), 0.207, edge);
			q.block(fork, vec3(0.72, 0.41, 0.72), frame);
			q.block(fork + Vec3::Y * 0.22, vec3(0.74, 0.083, 0.74), edge);
			q.beam(
				vec3(hand * 4.7, 6.52, end * 2.89),
				vec3(hand * 6.5, 7.85, end * 3.28),
				0.23,
				frame,
			);
		}
		// A shallow returning lip above each shoulder of the stone arch.
		fold(q, vec3(hand * 4.68, 7.86, 0.), vec3(hand * 6.92, 8.16, 0.), 7.49, 0.37, 0x305358);
		q.block(vec3(0., 15.29, hand * 2.51), vec3(8.64, 0.44, 0.53), frame);
		q.block(vec3(0., 15.48, hand * 2.51), vec3(8.81, 0.084, 0.61), edge);
		let peak = vec3(0., 21.46, 0.);
		let spring = vec3(hand * 3.26, 17.05, 0.);
		let ridge = vec3(hand * 4.41, 17.83, 0.);
		let tip = vec3(hand * 8.29, 16.88, 0.);
		fold(q, peak, spring, 8.05, 0.68, 0x21515a);
		fold(q, spring, ridge, 10.21, 0.14, 0x588181);
		fold(q, ridge, tip, 10.21, 1.17, 0x264349);
		q.block(spring - Vec3::Y * 0.13, vec3(0.38, 0.23, 10.28), frame);
		q.block(ridge, vec3(0.23, 0.26, 10.58), edge);
		q.block(vec3(hand * 3.48, 15.36, 0.), vec3(0.34, 0.32, 6.74), frame);
		// Open round lights share their reveal with the residential ports.
		let eye = vec3(0., 17.39, hand * 2.51);
		q.arc(eye, vec3(1.66, 1.66, 0.45), Quat::IDENTITY, 360, 81, frame);
		q.torus(eye + Vec3::Z * hand * 0.22, 1.41, 0.075, Quat::from_rotation_x(FRAC_PI_2), edge);
		q.beam(eye + Vec3::Y * 1.58, peak + Vec3::Z * hand * 2.51, 0.25, frame);
		q.beam(eye - Vec3::Y * 1.58, eye - Vec3::Y * 2.03, 0.39, frame);
	}
	q.block(Vec3::Y * 21.46, vec3(0.29, 0.28, 8.64), edge);
	bell(q);
	let hash = SeededHash::new(seed);
	garden(q, hash, -1., 1.);
	garden(q, hash, 1., 0.68);
}

// Trace the narrowing edge of the ceramic skin with a timber beam
// under a narrow strip of metal. The two roof faces share a ridge.
fn fold(q: &mut Quarter, a: Vec3, b: Vec3, width: f32, sag: f32, tint: u32) {
	q.arc_sail(a, b, width, sag, glaze(tint));
	for side in [-1., 1.] {
		let point = |i: usize| {
			let t = i as f32 / 8.;
			let curve = (PI * t).sin();
			a.lerp(b, t) + vec3(0., -sag * curve, side * width * 0.5 * (1. - 0.13 * curve))
		};
		for i in 0..8 {
			let (p, r) = (point(i), point(i + 1));
			q.beam(p - Vec3::Y * 0.11, r - Vec3::Y * 0.11, 0.218, wood(0x4a2926));
			q.beam(p, r, 0.086, brass(0xc89351));
		}
	}
	q.block(b, vec3(0.16, 0.19, width + 0.13), alloy(0x729490));
}

fn gate(q: &mut Quarter) {
	// Granite piers step back at every course. A 4.8 metre passage is
	// maintained beneath the spring of the vault, facing down negative Z.
	let granite = [0x827b70, 0xb5a897, 0x938574, 0xaba69a];
	for side in [-1., 1.] {
		for row in 0..7 {
			let y = (row as f32 + 0.5) * 0.8;
			let w = 3.21 - 0.085 * row as f32;
			let inner = if row < 4 { 2.4 } else { 2.17 };
			q.block(
				vec3(side * (inner + w * 0.5), y, 0.),
				vec3(w, 0.8, 6.34 - 0.16 * row as f32),
				stone(granite[row % 4]),
			);
		}
	}
	let center = Vec3::Y * 2.72;
	for j in 0..19 {
		let t = (j as f32 + 0.5) * PI / 19.;
		let dir = vec3(t.cos(), t.sin(), 0.);
		let key = j == 9;
		q.rot(
			center + dir * 2.69,
			vec3(if key { 0.76 } else { 0.58 }, 0.5, if key { 6.72 } else { 6.52 }),
			Quat::from_rotation_z(t),
			stone(if key { BUFF } else { granite[(j + 1) % 4] }),
		);
	}
	// Recess the haunches so the darker ring stands proud of the wall.
	for j in -5..=5 {
		let x = 0.4 * j as f32;
		let y = 2.72 + (2.85_f32.powi(2) - x * x).sqrt();
		q.block(vec3(x, (y + 5.66) / 2., 0.), vec3(0.4, 5.66 - y, 5.21), stone(0xaca394));
	}
	for (y, w, h, d, c) in [
		(5.69, 10.35, 0.22, 6.5, stone(BUFF)),
		(5.96, 10.66, 0.34, 6.73, lacquer(OXBLOOD)),
		(6.22, 11.17, 0.18, 7.04, glaze(JADE)),
		(6.4, 11.66, 0.18, 7.41, wood(PINE)),
	] {
		q.block(Vec3::Y * y, vec3(w, h, d), c);
	}
}

// Vermilion trunks rise into interlocking, flared green bracket sets.
fn pavilion(q: &mut Quarter, x: f32, z: f32, low: f32, high: f32) {
	let h = high - low;
	let k = if h > 3. { 1. } else { 0.62 };
	for sx in [-1., 1.] {
		for sz in [-1., 1.] {
			let axis = vec3(sx * x, 0., sz * z);
			q.cone(axis + Vec3::Y * (low + h / 2.), 0.34 * k, 0.24 * k, h, lacquer(OXBLOOD));
			q.cylinder(axis + Vec3::Y * (low + 0.145 * k), 0.48 * k, 0.29 * k, stone(BUFF));
			for (drop, r, c) in [(1.19, 0.34, glaze(JADE)), (1.04, 0.38, brass(SUN))] {
				q.cylinder(axis + Vec3::Y * (high - drop * k), r * k, 0.16 * k, c);
			}
			for (i, c) in [lacquer(OXBLOOD), glaze(JADE), lacquer(OXBLOOD)].into_iter().enumerate()
			{
				let w = 1.03 + i as f32 * 0.51;
				let p = axis + Vec3::Y * (high - (0.86 - i as f32 * 0.24) * k);
				q.block(p, vec3(w, 0.25, 0.48) * k, c);
				q.block(p, vec3(0.46, 0.24, w) * k, c);
			}
		}
		q.block(
			vec3(0., high - 0.16 * k, sx * z),
			vec3(x * 2. + 2.7 * k, 0.36 * k, 0.48 * k),
			lacquer(PINE),
		);
		q.block(
			vec3(sx * x, high - 0.16 * k, 0.),
			vec3(0.49 * k, 0.36 * k, z * 2. + 2.7 * k),
			lacquer(PINE),
		);
	}
}

fn bell(q: &mut Quarter) {
	// The bell hangs from a transverse oak yoke, free of the gallery floor.
	q.block(Vec3::Y * 15.16, vec3(0.54, 0.58, 5.43), wood(0x4a2926));
	q.torus(Vec3::Y * 14.57, 0.56, 0.135, Quat::from_rotation_x(FRAC_PI_2), brass(0xcd792e));
	let bronze = brass(0xe19b3e);
	q.ball(Vec3::Y * 13.48, vec3(1.24, 0.67, 1.24), bronze);
	for (y, h, bottom, top, c) in [
		(13.17, 0.81, 1.45, 1.23, bronze),
		(11.72, 2.11, 1.61, 1.45, brass(SUN)),
		(10.36, 0.64, 1.74, 1.61, bronze),
		(9.91, 0.29, 1.92, 1.74, brass(SUN)),
	] {
		q.cone(Vec3::Y * y, bottom, top, h, c);
	}
	for (y, r, c) in [
		(13.42, 1.31, brass(SUN)),
		(12.81, 1.45, glaze(JADE)),
		(10.66, 1.61, glaze(JADE)),
		(10.11, 1.74, brass(SUN)),
		(9.77, 1.92, bronze),
	] {
		q.torus(Vec3::Y * y, r, 0.08, Quat::IDENTITY, c);
	}
	q.cylinder(Vec3::Y * 9.76, 1.83, 0.035, wood(0x4b2926));
	q.ball(Vec3::Y * 9.57, vec3(0.24, 0.39, 0.24), brass(SUN));
	// Round enamel strike pads surrounded by raised bronze rims.
	for j in 0..6 {
		q.section(Vec3::ZERO, j as f32 * TAU / 6., |q| {
			let p = vec3(0., 11.34, -1.548);
			q.ball(p, vec3(0.41, 0.41, 0.09), glaze(PINE));
			q.torus(p, 0.42, 0.056, Quat::from_rotation_x(FRAC_PI_2), brass(0xffda74));
			q.ball(p - Vec3::Z * 0.1, Vec3::splat(0.17), brass(SUN));
		});
	}
	let tilt = Quat::from_rotation_z(-0.35) * Quat::from_rotation_x(1.21);
	let center = Vec3::Y * 11.83;
	q.torus(center, 2.96, 0.12, tilt, brass(SUN));
	q.torus(center, 2.79, 0.05, tilt, glaze(0x3bb7a8));
	for j in 0..12 {
		let a = TAU * j as f32 / 12.;
		let p = center + tilt * vec3(2.96 * a.cos(), 0., 2.96 * a.sin());
		q.ball(p, Vec3::splat(if j % 3 == 0 { 0.25 } else { 0.17 }), glaze(JADE));
	}
	q.light(vec3(0., 12., -3.14), 0xffb44d, 3400., 5.7);
}

fn garden(q: &mut Quarter, hash: SeededHash, side: f32, k: f32) {
	let salt = if side < 0. { 0 } else { 160 };
	let t = |i: u32| hash.unit(salt + i);
	let stone_color = [0x746e64, 0x635f59, 0xa6a491];
	let foot = vec3(4.45 * side, 0., -4.23);
	for i in 0..9 {
		let a = TAU * i as f32 / 9.;
		let p = foot + vec3(1.48 * a.cos(), 0.17, 1.04 * a.sin());
		q.rock(
			p,
			vec3(0.49, 0.33 + 0.7 * t(i), 0.56),
			Quat::from_rotation_y(a),
			stone(stone_color[i as usize % 3]),
		);
	}
	if k < 0.8 {
		q.saplings.push(q.point(foot));
	} else {
		q.trees.push(q.point(foot));
	}
}
