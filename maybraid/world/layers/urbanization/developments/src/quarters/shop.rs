//! Small street trades. The sample table and trade seal frame the open door.
//! The same goods appear at the threshold and at the work bench inside.
use super::*;

const RICE: u32 = 0xe1cfab;
const PINE: u32 = 0x39554d;
const CLAY: u32 = 0x923f30;
const INK: u32 = 0x293c4d;
const HONEY: u32 = 0xd39558;
const OAK: u32 = wood(0x784833);
const ELM: u32 = wood(0xaf7751);
const GOLD: u32 = brass(0xb18649);
const PORCELAIN: u32 = glaze(0xe2d7be);
const CELADON: u32 = glaze(0x8cae9f);

pub(super) fn frontage(q: &mut Quarter, h: SeededHash, depth: f32, trade: u32) -> (f32, u32) {
	let side = if h.unit(57) < 0.5 { -1. } else { 1. };
	let swatches = [
		[PINE, 0x694032, 0x525842],
		[CLAY, 0x996434, 0x804532],
		[INK, 0x365c5a, 0x444355],
		[0x673e44, 0x4c3930, 0x454938],
	];
	let tint = swatches[trade as usize][(h.unit(83) * 2.99) as usize];
	let front = -depth * 0.5;
	let angle = side * (0.15 + 0.29 * h.unit(26));
	q.section(vec3(-side * 1.02, 1.96 + 0.081 * h.unit(62), front - 0.29), -angle, |q| {
		seal(q, trade, tint, h.unit(14))
	});
	q.section(vec3(side * 1.01, 0., front - 0.19), 0., |q| {
		if h.unit(34) < 0.71 {
			let x = 0.18 * side;
			let sag = 0.043 + 0.062 * h.unit(62);
			let dye = if h.unit(31) < 0.24 { 0xbfa583 } else { tint };
			q.arc_sail(vec3(x, 2.37, 0.21), vec3(x, 2.15, -0.31), 1.06, sag, cloth(dye));
			// Separate canvas panels shrink unevenly after washing.
			for i in -1..=1 {
				let len = 0.13 + 0.064 * h.unit((i + 46) as u32);
				q.rot(
					vec3(x + 0.346 * i as f32, 2.15 - len * 0.5, -0.31),
					vec3(0.339, len, 0.02),
					Quat::from_rotation_z(i as f32 * 0.018),
					cloth(dye),
				);
			}
			q.block(vec3(x, 2.15, -0.31), vec3(1.14, 0.036, 0.036), OAK);
		}
		// A trestle with a short woven cloth folded over the lip.
		let height = 0.676 + 0.137 * h.unit(73);
		for s in [-1., 1.] {
			q.rot(
				vec3(0.234 * s, height * 0.5, 0.),
				vec3(0.064, height, 0.435),
				Quat::from_rotation_z(s * 0.095),
				OAK,
			);
		}
		q.block(vec3(0., height * 0.25, 0.), vec3(0.615, 0.052, 0.074), wood(0x523527));
		q.block(vec3(0., height - 0.029, 0.), vec3(0.7, 0.058, 0.58), ELM);
		let fold = vec3(0.18 * h.unit(18) - 0.09, height, -0.297);
		q.block(fold - Vec3::Y * 0.166, vec3(0.247, 0.34, 0.017), cloth(tint));
		q.block(fold - vec3(0., 0.302, 0.011), vec3(0.248, 0.019, 0.012), RICE);
		q.block(fold + vec3(0., 0.006, 0.275), vec3(0.247, 0.012, 0.548), cloth(tint));
		stock(q, Vec3::Y * (height + 0.01), trade, h);
	});
	(side, tint)
}

pub(super) fn fit(q: &mut Quarter, h: SeededHash, width: f32, depth: f32, trade: u32) {
	let (side, tint) = frontage(q, h, depth, trade);
	let back = depth * 0.5;
	let edge = side * (width * 0.5 - 0.72);
	// A full-depth approach leads to the service counter. A recessed band
	// of warm paper above the worktop keeps the goods legible from the lane.
	let span = width - 0.52;
	let z = back - 0.52;
	q.block(vec3(0., 0.432, z), vec3(span, 0.864, 0.63), wood(0x462b21));
	// Inset doors have paired drop pulls near the meeting stiles.
	let bay = (span - 0.12) * 0.25;
	for i in 0..4 {
		let p = vec3((i as f32 - 1.5) * bay, 0.503, z - 0.334);
		let face = if i % 2 == 0 { lacquer(tint) } else { matte(tint) };
		q.block(p, vec3(bay - 0.03, 0.60, 0.045), face);
		let hand = if i % 2 == 0 { 1. } else { -1. };
		q.torus(
			p + vec3(hand * (bay * 0.5 - 0.13), 0.158, -0.029),
			0.049,
			0.012,
			Quat::from_rotation_x(FRAC_PI_2),
			GOLD,
		);
	}
	// A woven threshold mat with rice-straw selvedges.
	let mat = vec3(0., 0.092, -0.48);
	q.block(mat, vec3(1.22, 0.017, 1.89), cloth(if trade == 2 { 0x794837 } else { 0x435059 }));
	for s in [-1., 1.] {
		q.block(mat + vec3(0., 0.01, 0.83 * s), vec3(1.22, 0.006, 0.031), matte(0xbd9f6b));
	}
	q.block(vec3(0., 0.91, z), vec3(span + 0.08, 0.092, 0.76), ELM);
	q.block(vec3(0., 0.17, z - 0.324), vec3(span, 0.052, 0.03), GOLD);
	q.block(vec3(0., 1.64, back - 0.2), vec3(span, 1.38, 0.08), wood(0x59331e));
	q.block(vec3(0., 2.33, z + 0.1), vec3(span + 0.08, 0.08, 0.58), OAK);
	q.block(vec3(0., 2.275, z + 0.12), vec3(span - 0.18, 0.039, 0.095), glow(0xffb76e));
	for x in [-1., 1.] {
		q.block(vec3(x * (span * 0.5 - 0.04), 1.63, z + 0.08), vec3(0.082, 1.36, 0.53), OAK);
	}
	q.section(vec3(0., 0.956, z), 0., |q| match trade {
		0 => coffee(q, span, h),
		1 => oven(q, span, h),
		2 => kiln(q, span, h),
		_ => dispensary(q, span, h),
	});
	// Mirrored side furnishings stay outside the 1.2 m central aisle.
	let station = vec3(edge, 0., -0.49 + 0.14 * h.unit(81));
	match trade {
		0 => {
			for (idx, p) in [station, vec3(-edge, 0., -0.06)].into_iter().enumerate() {
				q.cone(p + Vec3::Y * 0.124, 0.222, 0.114, 0.096, brass(0x836038));
				q.cylinder(p + Vec3::Y * 0.37, 0.074, 0.74, GOLD);
				q.cylinder(p + Vec3::Y * 0.75, 0.39, 0.062, OAK);
				let dx = h.unit(65 + idx as u32) * 0.231 - 0.124;
				cup(q, p + vec3(dx, 0.781, 0.084), if idx == 0 { CELADON } else { PORCELAIN });
				if idx == 1 {
					let napkin = p + vec3(-0.066, 0.789, -0.176);
					q.rot(
						napkin,
						vec3(0.24, 0.015, 0.137),
						Quat::from_rotation_y(0.36),
						cloth(0xb4a178),
					);
					q.beam(
						napkin + vec3(-0.088, 0.013, 0.032),
						napkin + vec3(0.094, 0.013, -0.034),
						0.016,
						GOLD,
					);
				}
				for d in [-1., 1.] {
					stool(q, p + vec3(dx * 0.67, 0., (0.658 + dx * 0.39) * d));
				}
			}
		}
		1 => {
			for x in [-0.32, 0.32] {
				for z in [-0.685, 0.685] {
					q.block(station + vec3(x, 0.66, z), vec3(0.042, 1.32, 0.056), OAK);
				}
			}
			for y in [0.51, 0.88, 1.25] {
				q.block(station + Vec3::Y * y, vec3(0.62, 0.053, 1.45), ELM);
				let count = if y > 1. { 1 } else { 2 };
				for k in -count..=count {
					let u = h.unit((k + 5) as u32 + ((y * 100.) as u32));
					let p = station + vec3((u - 0.5) * 0.091, y + 0.105, 0.282 * k as f32);
					q.rock(
						p,
						vec3(0.161 + 0.097 * u, 0.087, 0.109),
						Quat::from_rotation_y((0.5 - u) * 0.16),
						matte(if u < 0.35 {
							HONEY
						} else if u < 0.7 {
							0xb36835
						} else {
							0x95512a
						}),
					);
					if y > 1. {
						q.beam(
							p + vec3(-0.061, 0.086, -0.048),
							p + vec3(0.012, 0.084, 0.049),
							0.022,
							matte(0xe4bc80),
						);
					}
				}
			}
		}
		2 => {
			for (i, r) in [0.23, 0.16, 0.27].into_iter().enumerate() {
				let h = [0.56, 0.82, 0.37][i] + 0.086 * h.unit(42 + i as u32);
				let base = station + vec3(0., 0., i as f32 * 0.62 - 0.63);
				q.cone(
					base + Vec3::Y * (h * 0.5),
					0.201,
					0.285,
					h,
					if i == 1 { wood(0x5f4939) } else { OAK },
				);
				jar(q, base + Vec3::Y * h, r, [PORCELAIN, CELADON, glaze(INK)][i]);
			}
			let wheel = vec3(-edge, 0., -0.38);
			q.cone(wheel + Vec3::Y * 0.25, 0.31, 0.15, 0.5, stone(0xa5896a));
			q.cylinder(wheel + Vec3::Y * 0.53, 0.39, 0.06, OAK);
			jar(q, wheel + Vec3::Y * 0.56, 0.18, matte(0xa56647));
			stool(q, wheel + Vec3::Z * 0.69);
		}
		_ => {
			q.block(station + Vec3::Y * 0.46, vec3(0.59, 0.92, 1.42), OAK);
			q.block(station + Vec3::Y * 0.95, vec3(0.69, 0.06, 1.52), stone(RICE));
			// Mortar, pestle and a row of labelled tinctures.
			q.cone(station + vec3(0., 1.11, -0.39), 0.13, 0.223, 0.26, stone(0x998677));
			q.beam(station + vec3(0., 1.21, -0.39), station + vec3(-0.16, 1.46, -0.3), 0.066, OAK);
			for k in 0..3 {
				bottle(
					q,
					station + Vec3::Y * 0.98 + Vec3::Z * 0.26 * k as f32,
					0.32 - k as f32 * 0.054,
					glaze(PINE),
				);
			}
		}
	}
}

pub(super) fn stock(q: &mut Quarter, top: Vec3, trade: u32, h: SeededHash) {
	match trade {
		0 => {
			cup(q, top + vec3(0.142, 0., -0.041), PORCELAIN);
			let p = top + vec3(-0.147, 0., 0.058);
			q.cone(p + Vec3::Y * 0.121, 0.099, 0.072, 0.242, brass(0xa66445));
			q.ball(p + Vec3::Y * 0.24, vec3(0.081, 0.041, 0.081), GOLD);
			q.beam(p + vec3(0.064, 0.073, 0.), p + vec3(0.152, 0.202, -0.034), 0.029, GOLD);
			q.torus(
				p + vec3(-0.095, 0.139, 0.),
				0.065,
				0.012,
				Quat::from_rotation_x(FRAC_PI_2),
				OAK,
			);
		}
		1 => {
			q.block(top + Vec3::Y * 0.016, vec3(0.635, 0.032, 0.50), wood(0x613a25));
			for i in 0..5 {
				let x = if i < 3 { i as f32 - 1. } else { i as f32 - 3.57 };
				let z = if i < 3 { -0.129 } else { 0.098 };
				let hgt = 0.067 + 0.028 * h.unit(i + 120);
				let p = top + vec3(x * 0.196, hgt + 0.027, z);
				q.rock(
					p,
					vec3(0.09, hgt, 0.102),
					Quat::from_rotation_y(h.unit(138 + i) * PI),
					matte([0xb86e32, HONEY, 0xcc853f][i as usize % 3]),
				);
			}
			for sign in [-1., 1.] {
				q.block(top + vec3(0., 0.053, sign * 0.241), vec3(0.635, 0.061, 0.018), OAK);
			}
		}
		2 => {
			jar(q, top + vec3(-0.148, 0., 0.065), 0.147, CELADON);
			bowl(q, top + vec3(0.134, 0., -0.09), 0.141, PORCELAIN);
			q.cone(top + vec3(0.127, 0.108, -0.083), 0.070, 0.112, 0.118, glaze(INK));
		}
		_ => {
			bottle(q, top + vec3(-0.135, 0., 0.055), 0.289, glaze(0x75401f));
			bottle(q, top + vec3(0.132, 0., -0.076), 0.205, glaze(PINE));
		}
	}
}

fn seal(q: &mut Quarter, trade: u32, tint: u32, variation: f32) {
	let face = Quat::from_rotation_x(FRAC_PI_2);
	q.block(vec3(0., 0.52, 0.14), vec3(0.435, 0.039, 0.38), OAK);
	for x in [-0.133, 0.133] {
		q.cylinder(vec3(x, 0.37, 0.), 0.009, 0.284, brass(0x815d35));
		q.torus(vec3(x, 0.275, -0.013), 0.036, 0.009, face, GOLD);
	}
	// Two local joiners use a cut tablet or a turned wooden roundel.
	if variation < 0.48 {
		q.block(Vec3::ZERO, vec3(0.58, 0.608, 0.063), OAK);
		q.block(-Vec3::Z * 0.034, vec3(0.531, 0.552, 0.018), lacquer(tint));
		for y in [-0.24, 0.24] {
			q.block(vec3(0., y, -0.046), vec3(0.465, 0.012, 0.009), GOLD);
		}
	} else {
		q.ball(Vec3::ZERO, vec3(0.308, 0.308, 0.049), lacquer(tint));
		q.torus(Vec3::ZERO, 0.306, 0.022, face, OAK);
		q.torus(-Vec3::Z * 0.031, 0.262, 0.008, face, GOLD);
	}
	let ivory = matte(0xf3deaa);
	match trade {
		0 => {
			q.ball(vec3(0., -0.015, -0.05), vec3(0.133, 0.091, 0.013), ivory);
			q.torus(vec3(-0.123, 0., -0.051), 0.053, 0.014, face, ivory);
			q.block(vec3(0., -0.135, -0.051), vec3(0.326, 0.021, 0.014), ivory);
			q.beam(vec3(0., 0.112, -0.049), vec3(0.04, 0.198, -0.049), 0.022, ivory);
		}
		1 => {
			q.ball(vec3(0., 0., -0.051), vec3(0.213, 0.103, 0.013), ivory);
			for x in [-0.079, 0., 0.079] {
				q.beam(vec3(x, 0., -0.066), vec3(x + 0.04, 0.1, -0.066), 0.019, tint);
			}
		}
		2 => {
			q.ball(vec3(0., -0.036, -0.05), vec3(0.151, 0.137, 0.013), ivory);
			q.block(vec3(0., 0.11, -0.05), vec3(0.104, 0.11, 0.016), ivory);
			q.block(vec3(0., 0.161, -0.05), vec3(0.156, 0.025, 0.018), ivory);
			q.torus(vec3(0., -0.04, -0.066), 0.069, 0.008, face, tint);
		}
		_ => {
			q.ball(vec3(0., -0.039, -0.052), vec3(0.154, 0.099, 0.013), ivory);
			q.block(vec3(0., 0.041, -0.054), vec3(0.342, 0.043, 0.015), ivory);
			q.beam(vec3(0., 0., -0.052), vec3(0.148, 0.191, -0.052), 0.043, ivory);
			q.block(vec3(0., -0.127, -0.054), vec3(0.155, 0.026, 0.018), ivory);
		}
	}
}

// Counter-local coordinates. The back rail is 28 cm behind its centre.
pub(super) fn coffee(q: &mut Quarter, span: f32, h: SeededHash) {
	// Copper group head, porcelain drip tray and the grinder beside it.
	q.block(vec3(0., 0.34, 0.105), vec3(1.17, 0.68, 0.21), lacquer(CLAY));
	q.block(vec3(0., 0.58, -0.06), vec3(1.22, 0.21, 0.49), brass(0xb36432));
	q.block(vec3(0., 0.04, -0.15), vec3(1.14, 0.08, 0.39), PORCELAIN);
	for x in [-0.303, 0.303] {
		q.cylinder(vec3(x, 0.422, -0.18), 0.074, 0.11, GOLD);
		q.cone(vec3(x, 0.159, -0.18), 0.069, 0.108, 0.158, CELADON);
	}
	let gx = span * 0.25;
	q.cylinder(vec3(gx, 0.198, 0.), 0.126, 0.397, glaze(INK));
	q.cone(vec3(gx, 0.538, 0.), 0.074, 0.206, 0.301, glaze(0x8c4929));
	q.cylinder(vec3(gx, 0.695, 0.), 0.21, 0.041, GOLD);
	q.block(vec3(0., 0.885, 0.09), vec3(span - 0.19, 0.053, 0.38), ELM);
	for i in -2..=2 {
		let rise = 0.18 + 0.12 * h.unit((i + 41) as u32);
		q.cone(
			vec3(i as f32 * 0.53, 0.9115 + rise * 0.5, 0.09),
			0.119,
			0.08,
			rise,
			[PORCELAIN, glaze(INK), CELADON, PORCELAIN, glaze(CLAY)][(i + 2) as usize],
		);
	}
	// Enamel pressure gauge and the steam wand.
	let dial = vec3(0., 0.58, -0.315);
	q.ball(dial, vec3(0.083, 0.083, 0.021), PORCELAIN);
	q.beam(dial - Vec3::Z * 0.024, dial + vec3(-0.034, 0.04, -0.024), 0.011, INK);
	q.beam(vec3(-0.55, 0.51, -0.06), vec3(-0.68, 0.38, -0.17), 0.029, GOLD);
	q.beam(vec3(-0.68, 0.38, -0.17), vec3(-0.68, 0.21, -0.17), 0.029, GOLD);
}

pub(super) fn oven(q: &mut Quarter, span: f32, h: SeededHash) {
	q.ball(vec3(0., 0.22, 0.), vec3(0.83, 0.91, 0.28), stone(0xd79453));
	q.ball(vec3(0., 0., -0.13), vec3(0.589, 0.734, 0.23), 0x36211a);
	q.ball(vec3(0., 0.102, -0.25), vec3(0.428, 0.247, 0.145), glow(0xe67a33));
	for i in 0..8 {
		let theta = PI * (i as f32 + 0.5) / 8.;
		let tint = if i % 3 == 1 { 0x8e4a32 } else { 0xb16542 };
		q.rot(
			vec3(0.61 * theta.cos(), 0.696 * theta.sin(), -0.22),
			vec3(0.212, 0.249, 0.126),
			Quat::from_rotation_z(theta),
			stone(tint),
		);
	}
	for i in -1..=1 {
		let p = vec3(i as f32 * 0.197, 0.202, -0.363);
		q.beam(p - vec3(0.116, 0.038, 0.), p + vec3(0.135, 0.044, 0.), 0.044, wood(0x512e22));
	}
	for side in [-1., 1.] {
		let x = side * span * 0.343;
		q.block(vec3(x, 0.056, 0.), vec3(0.85, 0.11, 0.49), OAK);
		for j in -1..=1 {
			let rise = 0.238 + 0.101 * h.unit((j + 14) as u32 + u32::from(side > 0.) * 7);
			q.rock(
				vec3(x + j as f32 * 0.213, rise + 0.099, 0.),
				vec3(0.099, rise, 0.12),
				Quat::from_rotation_z(-0.073 * j as f32),
				matte(HONEY),
			);
		}
	}
	q.block(vec3(0., 0.093, -0.468), vec3(1.08, 0.109, 0.38), stone(0x603421));
	for x in [-0.255, 0.255] {
		q.ball(vec3(x, 0.25, -0.456), vec3(0.209, 0.119, 0.166), HONEY);
	}
}

pub(super) fn kiln(q: &mut Quarter, span: f32, h: SeededHash) {
	// Moon jar on a low walnut stand. An ochre sun sets behind its
	// shoulder, beside a mixed stack of small bowls and a tall bottle.
	let moon = vec3(-0.168 * span, 0.129, -0.080);
	q.cylinder(moon - Vec3::Y * 0.065, 0.308, 0.13, wood(0x4f3025));
	let panel = vec3(moon.x, 0.65, 0.257);
	q.block(panel, vec3(1.24, 1.19, 0.048), cloth(0xcdaf83));
	q.ball(panel + vec3(0.192, 0.234, -0.031), vec3(0.239, 0.239, 0.017), matte(0xa3482c));
	q.block(panel - vec3(0., 0.557, 0.034), vec3(1.32, 0.052, 0.061), OAK);
	jar(q, moon, 0.321, if h.unit(19) < 0.5 { PORCELAIN } else { CELADON });
	q.torus(moon + Vec3::Y * 0.604, 0.129, 0.012, Quat::IDENTITY, glaze(0x425951));
	let shelf = vec3(span * 0.229, 0.523, 0.032);
	q.block(shelf, vec3(span * 0.417, 0.058, 0.531), ELM);
	for side in [-1., 1.] {
		q.block(shelf + vec3(span * 0.197 * side, 0.122, 0.), vec3(0.053, 1.291, 0.512), OAK);
	}
	let upper = shelf + Vec3::Y * 0.03;
	bowl(q, upper - Vec3::X * 0.393, 0.211, glaze(INK));
	q.cone(upper + vec3(-0.402, 0.209, 0.), 0.08, 0.17, 0.122, PORCELAIN);
	jar(q, upper + Vec3::X * 0.226, 0.21, glaze(0x8c5132));
	for i in 0..3 {
		let p = vec3(span * 0.229 + (i as f32 - 1.) * 0.417, 0., -0.05);
		q.cone(p + Vec3::Y * 0.098, 0.083, 0.157, 0.196, [CELADON, glaze(INK), PORCELAIN][i]);
	}
	// Folded paper tag beside the stand.
	q.rot(
		moon + vec3(0.359, -0.072, -0.209),
		vec3(0.162, 0.117, 0.016),
		Quat::from_rotation_x(0.295),
		matte(RICE),
	);
}

pub(super) fn dispensary(q: &mut Quarter, span: f32, h: SeededHash) {
	// Lacquer drawer fronts and a brass pull for each blend.
	let w = (span - 0.26) / 4.;
	for i in 0..4 {
		for y in [0.536, 0.98] {
			let p =
				vec3((i as f32 - 1.5) * w, y, 0.18 - 0.036 * h.unit(12 + i + (y * 100.) as u32));
			q.block(
				p,
				vec3(w - 0.029, 0.412, 0.192),
				if i % 2 == 0 { OAK } else { wood(0x763e2a) },
			);
			q.block(p + vec3(0., 0.123, -0.102), vec3(0.221, 0.069, 0.015), matte(RICE));
			q.torus(p - Vec3::Z * 0.106, 0.059, 0.016, Quat::from_rotation_x(FRAC_PI_2), GOLD);
		}
	}
	for x in [-0.88, 0.88] {
		bottle(q, vec3(x, 0., -0.14), 0.373, glaze(0x96421d));
	}
}

fn cup(q: &mut Quarter, p: Vec3, c: u32) {
	q.cylinder(p + Vec3::Y * 0.014, 0.15, 0.028, PORCELAIN);
	q.cone(p + Vec3::Y * 0.094, 0.065, 0.104, 0.134, c);
	q.cylinder(p + Vec3::Y * 0.164, 0.09, 0.009, glaze(0x432516));
	q.torus(p + vec3(0.103, 0.102, 0.), 0.038, 0.009, Quat::from_rotation_x(FRAC_PI_2), c);
}

fn jar(q: &mut Quarter, p: Vec3, r: f32, c: u32) {
	q.cone(p + Vec3::Y * (0.108 * r), r * 0.46, r * 0.57, r * 0.216, c);
	q.ball(p + Vec3::Y * (r * 0.99), vec3(r, r * 0.926, r * 0.9), c);
	q.cone(p + Vec3::Y * (r * 1.855), 0.48 * r, 0.35 * r, 0.49 * r, c);
	q.torus(p + Vec3::Y * (2.1 * r), r * 0.39, r * 0.064, Quat::IDENTITY, c);
}

fn bowl(q: &mut Quarter, p: Vec3, r: f32, c: u32) {
	q.cone(p + Vec3::Y * (r * 0.44), 0.45 * r, r, 0.88 * r, c);
	q.torus(p + Vec3::Y * (r * 0.876), r * 0.97, r * 0.056, Quat::IDENTITY, GOLD);
	q.cylinder(p + Vec3::Y * (r * 0.889), r * 0.91, 0.014, glaze(0x49443e));
}

fn bottle(q: &mut Quarter, p: Vec3, h: f32, c: u32) {
	let r = h * 0.377;
	q.cylinder(p + Vec3::Y * (h * 0.409), r, h * 0.82, c);
	q.cone(p + Vec3::Y * (h * 0.914), r, r * 0.56, h * 0.196, c);
	q.cylinder(p + Vec3::Y * (h * 1.06), r * 0.63, h * 0.12, GOLD);
	q.block(p + vec3(0., h * 0.49, -r), vec3(r, 0.63 * h, 0.016), RICE);
}

fn stool(q: &mut Quarter, p: Vec3) {
	q.cone(p + Vec3::Y * 0.211, 0.149, 0.075, 0.422, OAK);
	q.cylinder(p + Vec3::Y * 0.442, 0.204, 0.068, lacquer(0x823c2c));
	q.torus(p + Vec3::Y * 0.18, 0.125, 0.013, Quat::IDENTITY, GOLD);
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn compact_shop_fittings_stay_within_the_instance_budget() {
		for seed in 0..32 {
			for trade in 0..4 {
				let mut q = Quarter::default();
				fit(&mut q, SeededHash::new(seed), 4.62, 4.06, trade);
				assert!(
					q.parts.len() <= 100,
					"trade {trade}, seed {seed}: {} parts",
					q.parts.len()
				);
				assert!(q.lamps.is_empty());
			}
		}
	}
}
