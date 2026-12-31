use super::*;

fn reach(level: u8, levels: u8) -> f32 {
	// Pinch in below a cantilevered upper fan, then draw back toward
	// the roof. Lower tiers stay close to the circulation spine.
	let t = level as f32 / (levels - 1) as f32;
	11. + 6.8 * (t.powf(1.52) * PI).sin().max(0.) + t * 0.9
}
fn turn() -> Quat {
	Quat::from_rotation_z(FRAC_PI_2) * Quat::from_rotation_y(FRAC_PI_2)
}

pub(super) fn stack(q: &mut Quarter, plan: &FoldPlan, t: u8) {
	let n = plan.heights[t as usize];
	let height = n as f32 * PITCH;
	let hash = plan.hash(t);
	let lip = if hash.unit(42) < 0.5 { JADE } else { RUST };
	for k in 0..n {
		let r = reach(k, n);
		q.section(Vec3::Y * (PITCH * k as f32), 0., |q| {
			if k > 0 {
				q.arc(v(0., -0.19, 0.), v(11.16, r + 0.47, 0.36), turn(), 180, 20, INK);
				q.block(v(-1., -0.19, 0.), v(7.2, 0.38, 21.4), SILT);
			}
			// A continuous sill stays inside the scalloped apron.
			for (y, rx, rz, d, inner, mat) in [
				(0.44, r, 10.7, 0.88, 96, Finish::Cast.tint(0xbca581)),
				(0.91, r + 0.18, 10.88, 0.084, 93, BRONZE),
				(3.49, r, 10.7, 0.47, 94, BLACK),
			] {
				q.arc(Vec3::Y * y, v(rz, rx, d), turn(), 180, inner, mat);
			}
			// Fold an outer skin around the sill. The deep keel shades the
			// level below and frames the opening between the plates.
			let skin = v(r, 1., 10.66);
			for (piece, tint) in [
				(FoldSkin::Deck, BLACK),
				(FoldSkin::Flank, if (k + t) % 3 == 0 { lip } else { SHELL }),
				(FoldSkin::Fin, BRONZE),
				(FoldSkin::Eave, JADE),
			] {
				shell(q, piece, Vec3::ZERO, skin, tint);
			}
			// Keep the occupied edge readable after the room page unloads.
			let wind = if hash.unit(450 + k as u32) < 0.5 { 1. } else { -1. };
			let dye = match (hash.unit(500 + k as u32) * 3.99) as usize {
				0 => 0x317170,
				1 => 0xac4435,
				2 => 0xd58a43,
				_ => 0xffdea5,
			};
			screen(q, r, wind, Finish::Sailcloth.tint(dye), hash.unit(600 + k as u32));
			for j in -3..=3 {
				let a = j as f32 * PI / 7.;
				let p = v(-a.cos() * (r - 0.32), 1.89, a.sin() * 10.38);
				q.rot(p, v(0.54, 3.8, 0.16), Quat::from_rotation_y(a), BLACK);
			}
			for s in [-1., 1.] {
				q.block(v(0., 1.87, s * 5.97), v(0.36, 3.74, 9.41), basalt(0x48434a));
				q.block(v(1.3, 1.37, s * 1.42), v(2.6, 2.74, 0.21), BLACK);
			}
			q.block(v(1.3, 3.22, 0.), v(2.6, 1., 3.05), BRONZE);
			// Leave the stairwell open through every slab.
			if k > 0 {
				q.block(v(6.4, -0.19, 2.75), v(7.6, 0.38, 7.5), SILT);
				q.block(v(8.7, -0.19, -3.75), v(3., 0.38, 5.5), SILT);
			}
			if k != 0 && k != plan.deck {
				q.block(v(10.04, 1.87, 0.), v(0.32, 3.74, 3.6), INK);
			} else {
				q.block(v(10.04, 3.34, 0.), v(0.32, 0.76, 3.6), JADE);
			}
			if t == 1 && k == 2 {
				q.view("loft", v(-2.39, 1.59, 3.4), v(-10., 1.57, -0.75), 1.24);
				q.view("fold-stairs", v(4.8, 1.55, 2.9), v(4.83, 2., -4.4), 1.16);
			}
		});
	}
	for s in [-1., 1.] {
		q.block(v(10.04, height * 0.5, s * 4.15), v(0.32, height, 4.7), INK);
		q.block(v(6.4, height * 0.5, s * 6.34), v(7.6, height, 0.32), BLACK);
		q.block(v(2.74, height * 0.5, s * 3.87), v(0.28, height, 5.22), INK);
		q.block(v(10.3, height * 0.5, s * 2.03), v(0.34, height, 0.22), BRONZE);
	}
	q.block(v(7.06, height * 0.5, -3.75), v(0.28, height, 5.5), INK);
	let r = reach(n - 1, n);
	q.arc(Vec3::Y * (height - 0.19), v(11.45, r + 0.8, 0.36), turn(), 180, 20, SHELL);
	q.block(v(-1., height - 0.19, 0.), v(7.2, 0.38, 21.4), SILT);
	q.block(v(6.4, height - 0.19, 0.), v(7.6, 0.38, 13.), BLACK);
	// A single eccentric collector spans the apartment and stair.
	// Its raised edge catches the wind above the service gallery.
	let center = v(-2., height - 0.04, 0.);
	let scale = v(13.6, 7.2 + 8.2 * hash.unit(64), 11.89);
	for (skin, tint) in
		[(FoldSkin::Hood, SHELL), (FoldSkin::Soffit, lip), (FoldSkin::Skylight, BRONZE)]
	{
		shell(q, skin, center, scale, tint);
	}
	q.cylinder(v(-3.9, height + 0.09, 0.), 5.66, 0.16, JADE);
	q.torus(v(-3.9, height + 0.21, 0.), 4.45, 0.12, Quat::IDENTITY, LIGHT);
}

// Each screen spans two mullions. The outer cords pull down beyond
// the lip, with the flower box clipped to the opposite sill.
fn screen(q: &mut Quarter, r: f32, wind: f32, dye: u32, open: f32) {
	let post = |j: f32| {
		let a = j * wind * PI / 7.;
		v(-a.cos() * (r + 0.52), 3.14, a.sin() * 11.12)
	};
	let a = post(0.);
	let b = post(1.);
	let c = post(2.);
	q.arc_sail(a, b, 1.99, 0.55 + open * 0.85, dye);
	q.arc_sail(b, c, 1.99, 1.51 - open * 0.81, dye);
	for p in [a, b, c] {
		let arm = v(p.x / (r + 0.52), 0., p.z / 11.12);
		q.beam(p - arm * 1.18, p + arm * 1.12, 0.096, BRONZE);
	}
	let j = -wind * PI / 7.;
	let out = v(-j.cos() * (r + 0.96), 1.18, j.sin() * 11.04);
	let yaw = (r * j.sin()).atan2(10.7 * j.cos());
	q.section(out, yaw, |q| {
		q.batter(Vec3::ZERO, v(0.87, 0.54, 3.64), 0.88, JADE);
		q.block(v(0., 0.26, 0.), v(0.87, 0.065, 3.58), BRONZE);
		for s in [-1., 1.] {
			q.foliage(
				v(-0.08, 0.66, s * 0.77),
				v(1.03, 0.83, 1.14),
				Quat::IDENTITY,
				if s < 0. { 0x568371 } else { 0x94a86c },
			);
		}
	});
}

fn open_bay(s: f32, use_id: u8) -> bool {
	(s > 0. && use_id == 1) || (s < 0. && use_id == 2)
}
pub(super) fn fit(q: &mut Quarter, plan: &FoldPlan, id: FoldRoom) {
	let n = plan.heights[id.tower as usize];
	let r = reach(id.level, n);
	let h = plan.hash(id.tower);
	let use_id = (h.unit(90 + id.level as u32) * 3.99) as u8;
	let accent = [0xa24738, 0x355c6b, 0x967337, 0x553d51][use_id as usize];
	if id.level + 1 < n {
		q.group(Detail::Circulation, stairs);
	} else {
		q.group(Detail::Circulation, |q| q.block(v(3.91, 0.54, -1.), v(1.96, 1.08, 0.14), BLACK));
	}
	q.group(Detail::Hall, |q| {
		for s in [-1., 1.] {
			if open_bay(s, use_id) {
				continue;
			}
			let outer = (r - 0.31) * (1. - (4.46f32 / 10.7).powi(2)).sqrt();
			q.block(
				v(-(4. + outer) * 0.5, 1.83, 4.46 * s),
				v(outer - 4., 3.66, 0.19),
				wood(0x714632),
			);
			q.block(v(-4.03, 1.84, 4.46 * s), v(0.15, 3.68, 0.28), BRONZE);
		}
	});
	q.group(Detail::Workroom, |q| {
		for s in [-1., 1.] {
			if open_bay(s, use_id) {
				q.block(v(-4.6, 0.48, 7. * s), v(4., 0.96, 1.26), wood(0x684433));
				q.block(v(-4.6, 1.44, 7.54 * s), v(3.51, 0.96, 0.1), glaze(0x225151));
			} else {
				q.batter(v(-5., 0.26, 7. * s), v(3.17, 0.52, 1.96), 0.87, wood(0x603526));
				q.instance(
					Form::Palm(PalmSkin::Cushion),
					v(-5., 0.62, 7. * s),
					v(3.22, 0.34, 1.92),
					Quat::IDENTITY,
					cloth(accent),
				);
				q.block(v(-3.95, 0.84, 7. * s), v(0.61, 0.17, 1.49), cloth(0xeacfa7));
			}
			q.arc(
				v(-6.5, 0.35, s * 1.95),
				v(1.83, 0.88, 0.7),
				Quat::from_rotation_x(s * FRAC_PI_2),
				155,
				47,
				cloth(accent),
			);
		}
		q.block(v(-6.5, 0.018, 0.), v(5.1, 0.036, 6.4), cloth(accent));
		for s in [-1., 1.] {
			q.block(v(-6.5, 0.042, s * 3.), v(5., 0.015, 0.09), cloth(0xe4b66d));
			if !open_bay(s, use_id) {
				q.block(
					v(-7.08, 1.95, s * 4.29),
					v(3.26, 2.59, 0.09),
					Finish::Brocade.tint(accent),
				);
				q.block(v(-7.08, 3.28, s * 4.29), v(3.73, 0.074, 0.12), BRONZE);
			}
		}
		q.cone(v(-6.5, 0.43, 0.), 0.59, 0.23, 0.86, BLACK);
		q.cylinder(v(-6.5, 0.9, 0.), 1.64, 0.13, marble(0xe5ca9f));
		q.light(v(-6.5, 2.25, 0.), 0xffdbad, 5300., 7.);
		q.light(v(4.9, 2.91, 0.), 0xffcd91, 3700., 6.);
		q.cylinder(v(4.9, 3.56, 0.), 0.58, 0.17, LIGHT);
		q.torus(v(-6.5, 2.66, 0.), 0.82, 0.06, Quat::IDENTITY, BRONZE);
		q.cylinder(v(-6.5, 2.74, 0.), 0.53, 0.17, LIGHT);
		q.cylinder(v(-6.5, 3.27, 0.), 0.043, 0.94, BRONZE);
	});
	q.group(Detail::Fittings, |q| {
		if use_id == 3 {
			q.section(v(-6.8, 0.02, 0.), 0., furniture::scrolls)
		} else {
			q.section(v(-6.5, 0.02, 0.), 0., furniture::meal)
		}
	});
}

const STEPS: usize = 11;
fn stairs(q: &mut Quarter) {
	q.block(v(4.9, PITCH * 0.5 - 0.12, -5.15), v(4., 0.24, 1.7), SILT);
	for (leg, x) in [(0, 3.91), (1, 5.89)] {
		let point = |j: usize| {
			let i = if leg == 0 { j } else { STEPS - 1 - j };
			v(
				x,
				PITCH * (leg * STEPS + j + 1) as f32 / (2 * STEPS) as f32,
				-1. - (i as f32 + 0.5) * 0.3,
			)
		};
		for j in 0..STEPS {
			q.block(
				point(j) - Vec3::Y * 0.11,
				v(1.96, 0.22, 0.3),
				if j == 0 || j == 10 { BRONZE } else { SHELL },
			);
		}
		let end = |j| point(j) + Vec3::X * (4.9 - x) * 0.91;
		for j in [0, STEPS - 1] {
			q.beam(end(j), end(j) + Vec3::Y, 0.075, BLACK);
		}
		q.beam(end(0) + Vec3::Y, end(STEPS - 1) + Vec3::Y, 0.09, BRONZE);
	}
}
