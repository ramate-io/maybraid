//! The herders' houses keep the terrace, work aisle and sleeping loft.
//! Use a projecting gable where it can stand alone, a shorter one cut
//! under a hanging rock on the heavier houses.
use super::*;
const SEAM: u32 = alloy(0x39716e);
const SLATE: u32 = Finish::Slate.tint(0x384651);
const REVEAL: u32 = wood(0x4b3026);
const STAVES: u32 = wood(0xa06a44);

fn embedded(k: SeededHash) -> bool {
	k.unit(730) < 0.48
}

pub(super) fn select(q: &mut Quarter, p: &HollowPlan) -> Vec<HollowRoom> {
	// Never sacrifice a bridge door for a lookout. Keep the quieter
	// forms in between, even on a street with no upper crossings.
	let sites: Vec<_> = p
		.rooms()
		.filter(|&id| {
			let h = p.home(id);
			h.bridge.is_none() && p.hash(id).unit(731) < 0.53
		})
		.collect();
	for inset in [true, false] {
		// Pick a facade with a long view across the street. These poses
		// are also installed in the all-vaults study for matched frames.
		let best =
			sites
				.iter()
				.copied()
				.filter(|&id| embedded(p.hash(id)) == inset)
				.max_by(|&l, &r| {
					let score = |id| {
						let h = p.home(id);
						let a = h.world(0., 0., -h.b - 5.4).xz();
						p.homes
							.iter()
							.filter(|g| g.at != h.at)
							.map(|g| g.at.xz().distance(a))
							.fold(9., f32::min) + 0.4 * h.a
					};
					score(l).total_cmp(&score(r))
				});
		let Some(id) = best else { continue };
		let h = p.home(id);
		let eye = |x, y, d| h.world(x, y, -h.b - d);
		q.view(
			if inset { "shelter" } else { "lodge" },
			eye(-1.15, 2.65, 5.85),
			eye(0., 3.31, 0.),
			1.27,
		);
		q.view(
			if inset { "overlook" } else { "gable" },
			eye(2.48, 5.84, 5.67),
			eye(0., 4.16, 0.),
			1.12,
		);
		q.view(
			if inset { "cleft" } else { "stonework" },
			eye(-0.58, 1.62, 2.12),
			eye(1.58, 1.51, 0.),
			1.23,
		);
		q.view(
			if inset { "shelter-room" } else { "lodge-room" },
			h.world(-0.65, FLOOR + 1.54, -h.b + 0.48),
			h.world(-1.14, FLOOR + 1.12, h.b - 0.48),
			1.35,
		);
		if inset {
			q.view("rock-lane", eye(0., 1.65, 1.86), eye(5.2, 2.14, 1.26), 1.3);
			q.view("rock-roofs", eye(-7., 14., 14.), h.at + Vec3::Y * 2.2, 1.19);
		}
	}
	sites
}

pub(super) fn build(q: &mut Quarter, h: Home, k: SeededHash, trade: u32) {
	let (a, b, s) = (h.a, h.b, h.side);
	let tucked = embedded(k);
	let rock = Finish::RiverRock.tint([0xc9b18e, 0xa3907a, 0xd6c5aa, 0xbe9d7b][trade as usize]);
	let small = Finish::RiverGravel.tint(0xb0a18b);
	let lime = Finish::WornLime.tint(if k.unit(732) < 0.5 { 0xe6d4b6 } else { 0xd8b184 });
	let bed = Finish::Outcrop.tint(if k.unit(733) < 0.5 { 0x958272 } else { 0xb59876 });
	let eave = FLOOR + 2.57;
	q.block(v(0., 0.017, 0.), v(2. * a, 0.034, 2. * b), Finish::Pavers.tint(0xa07b5c));
	house::stair(q, h, FLOOR, true);
	if h.court > 0. {
		house::court(q, h, SEAM);
	}
	for hand in [-1., 1.] {
		let x = hand * (a - 0.054);
		q.block(v(x, 1.46, 0.), v(0.135, 2.92, 2. * b), rock);
		q.block(v(x, FLOOR + 0.29, 0.), v(0.135, 0.58, 2. * b), small);
		q.block(v(x, FLOOR + 1.56, 0.), v(0.135, 2., 2. * b), lime);
		// Continuous stone bearing wall on the service side, with the
		// exact offset exit used by the rear deck planner.
		let edge = -0.67 * s + hand * if h.court > 0. { 0.63 } else { 0. };
		q.block(
			v((edge + hand * a) * 0.5, 1.19, b - 0.055),
			v((hand * a - edge).abs(), 2.38, 0.11),
			rock,
		);
		let bay = (a + 1.06) * hand * 0.5;
		let width = a - 1.06;
		q.block(v(bay, 1.42, -b), v(width, 2.84, 0.18), rock);
		q.block(v(bay, 0.5, -b - 0.28), v(width - 0.08, 1., 0.55), small);
		q.block(v(bay, 1.03, -b - 0.32), v(width - 0.02, 0.08, 0.61), STAVES);
		let jamb = hand * 1.06;
		q.block(v(jamb, 1.17, -b - 0.088), v(0.15, 2.34, 0.27), REVEAL);
		q.block(v(jamb, 1.16, -b - 0.236), v(0.049, 2.32, 0.042), SEAM);
		q.block(v(hand * (a - 0.105), 1.45, -b - 0.12), v(0.18, 2.9, 0.26), REVEAL);
		// A boulder replaces one end of the counter. Keep its inner
		// surface outside the stair, even when the house is mirrored.
		if tucked && hand == -s {
			let foot = v(hand * (a - 0.42), 1.52, -b - 0.31);
			q.instance(
				Form::Ledge,
				foot,
				v(0.68, 1.86, 0.41),
				Quat::from_rotation_z(0.049 * hand),
				bed,
			);
			q.instance(
				Form::Ledge,
				v(hand * (a - 0.22), 0.43, -b - 0.32),
				v(0.63, 0.78, 0.48),
				Quat::IDENTITY,
				bed,
			);
		} else {
			q.block(v(bay, 1.84, -b - 0.11), v(0.48, 0.65, 0.066), DARK);
			q.block(v(bay, 1.84, -b - 0.15), v(0.27, 0.43, 0.043), AMBER);
			q.block(v(bay, 1.85, -b - 0.19), v(0.027, 0.47, 0.035), BRONZE);
			q.block(v(bay, 2.09, -b - 0.21), v(0.43, 0.08, 0.27), SEAM);
		}
	}
	q.block(v(0., (2.38 + eave) * 0.5, b - 0.055), v(2. * a, eave - 2.38, 0.11), lime);
	q.block(v(0., 2.55, -b), v(2.12, 0.54, 0.2), rock);
	q.block(v(0., 2.31, -b - 0.14), v(2.39, 0.17, 0.32), REVEAL);
	q.block(v(0., 2.26, -b - 0.312), v(1.85, 0.044, 0.04), GOLD);
	q.block(v(0., FLOOR - 0.11, -b - 0.18), v(2. * a + 0.12, 0.24, 0.5), DARK);
	q.block(v(0., FLOOR + 0.36, -b), v(2. * a, 0.72, 0.18), small);
	q.block(v(0., FLOOR + 0.74, -b - 0.08), v(2. * a, 0.12, 0.34), STAVES);
	roof(q, h, k, bed, tucked);
}

const BRONZE: u32 = brass(0xb78750);
fn roof(q: &mut Quarter, h: Home, k: SeededHash, bed: u32, tucked: bool) {
	let (a, b) = (h.a, h.b);
	let base = FLOOR + 0.78;
	let shoulder = FLOOR + 2.55;
	let rise = if tucked { 1.29 } else { 1.6 + 0.72 * k.unit(734) };
	let peak = shoulder + rise;
	let reach = a + 0.22;
	let pitch = rise / reach;
	// Recess the fine copper ribs behind the lip of the gable. The
	// triangular clerestory is built from vertical lights of unequal height.
	let pane = Finish::Window.tint(0x35575a);
	for i in -6i32..=6 {
		let x = i as f32 * (2. * a / 13.);
		let top = peak - pitch * x.abs();
		let w = 2. * a / 13.;
		q.block(
			v(x, (base + top) * 0.5, -b),
			v(w, top - base, 0.084),
			if i.abs() >= 5 { STAVES } else { pane },
		);
		q.block(v(x, (FLOOR + 2.54 + top) * 0.5, b - 0.05), v(w, top - FLOOR - 2.54, 0.12), REVEAL);
	}
	q.block(v(0., shoulder - 0.09, -b - 0.11), v(2. * a, 0.16, 0.21), REVEAL);
	for i in -4..=4 {
		let x = i as f32 * (2. * a / 9.);
		let top = peak - pitch * x.abs();
		q.block(v(x, (base + top) * 0.5, -b - 0.09), v(0.089, top - base, 0.12), REVEAL);
		q.block(v(x, (base + top) * 0.5, -b - 0.163), v(0.024, top - base, 0.03), BRONZE);
	}
	let end = -b - if tucked { 0.55 } else { 0.77 };
	for s in [-1., 1.] {
		let rot = Quat::from_rotation_z(-s * pitch.atan());
		let half = v(s * reach * 0.5, (peak + shoulder) * 0.5, 0.);
		let len = reach.hypot(rise);
		q.rot(
			half + Vec3::Z * (end + b + 0.18) * 0.5,
			v(len + 0.14, 0.24, b + 0.18 - end),
			rot,
			SLATE,
		);
		q.rot(half + Vec3::Z * end, v(len + 0.11, 0.3, 0.17), rot, SEAM);
		q.rot(half + v(0., -0.12, end - 0.09), v(len, 0.042, 0.043), rot, GOLD);
		q.beam(v(s * (a - 0.12), base, -b - 0.09), v(s * 0.52, shoulder, -b - 0.11), 0.155, REVEAL);
		if !tucked {
			for j in 0..=4 {
				let z = end + (b - end) * j as f32 / 4.5;
				q.rot(half + v(0., 0.16, z), v(len, 0.055, 0.064), rot, SEAM);
			}
		}
	}
	q.block(v(0., peak + 0.12, 0.5 * (end + b)), v(0.27, 0.22, b - end + 0.52), BRONZE);
	if tucked {
		// Continue the bearing shoulder up the outside wall into a
		// tilted shelf. Its broken end projects beyond the metal eave.
		let s = -h.side;
		let tip = 0.07 + 0.14 * k.unit(735);
		let mut layer = |x, y, z, dx, dy, dz, tilt| {
			q.instance(
				Form::Ledge,
				v(s * x, y, z),
				v(dx, dy, dz),
				Quat::from_rotation_z(tilt * s),
				bed,
			)
		};
		layer(a + 0.085, 2.19, -0.33, 0.195, 2.55, b * 0.91, 0.);
		layer(a + 0.075, 4.37, 0., 0.205, 1.79, b, 0.);
		layer(a - 0.29, 4.27, -b - 0.36, 0.66, 1.89, 0.43, -0.09);
		layer(a - 0.61, 5.75, -b - 0.39, 0.86, 0.79, 0.54, -0.27);
		layer(a - 0.29, 6.21, 0., 0.79, 1.08, b * 1.07, 0.06);
		layer(-a + 0.22, 5.98, 0., 0.6, 0.84, b, 0.);
		layer(-a + 0.25, 5.53, -b - 0.24, 0.49, 0.59, 0.39, 0.34);
		layer(0.18, 7.13, -0.28, a + 0.19, 0.91, b + 0.61, -tip);
		layer(0.27, 7.94, 0.04, a * 0.97, 0.63, b * 0.94, -tip * 0.89);
		layer(0.06, 8.46, 0.23, a * 0.69, 0.41, b * 0.64, -tip * 0.84);
	}
}
