//! Stair market. The lane climbs one way, folds back beneath a bridge,
//! forks around an acute corner and turns through a covered joint.
use super::*;

const S: f32 = CROWN_STOREY;
const JOINT: f32 = 15.;

pub(super) fn front(seed: u32) -> f32 {
	-18. + 3. * SeededHash::new(seed).unit(61)
}
pub(super) fn rear(_seed: u32) -> f32 {
	JOINT
}

/// Fill a run of frontage with attached homes, closing any remainder.
#[allow(clippy::too_many_arguments)]
fn row(k: &mut Kit, x0: f32, x1: f32, y: f32, z: f32, out: f32, depth: f32, salt: u32) {
	let len = x1 - x0;
	if len < 0.4 {
		return;
	}
	let count =
		if len < 7. { 0 } else { (len / 7.6).round().max(1.).min((len / 7.).floor()) as u32 };
	if count == 0 {
		let tone = TONES[(salt % 6) as usize];
		k.massing(
			k.p(x0, y, z - depth),
			k.p(x1, y + 6. + (salt % 3) as f32, z + depth),
			tone,
			Roof::Flat,
		);
		return;
	}
	let w = (len / count as f32).min(8.6);
	let used = w * count as f32;
	if len - used > 0.4 {
		let tone = TONES[(salt % 6) as usize];
		k.massing(k.p(x0 + used, y, z - depth), k.p(x1, y + 6., z + depth), tone, Roof::Flat);
	}
	for i in 0..count {
		let r = k.h.unit(salt * 13 + i);
		let n = (1 + k.block.rank.min(2) + u8::from(r < 0.45)).min(4);
		let dress = if r > 0.7 { Dress::Townhouse } else { Dress::Tenement };
		let at = k.p(x0 + w * (i as f32 + 0.5), y, z);
		k.home(at, vec2(0., out), vec2(w * 0.5, depth), n, dress);
	}
}

pub(super) fn build(k: &mut Kit) {
	let rise = k.block.rise().max(2. * S);
	let fx = front(k.seed);
	let y1 = rise * 0.2;
	let y2 = rise - (rise * 0.58).min(5.4);
	let y3 = rise;
	let bx = 4.;

	// Low street frontage, broken by the entry and the bridge bastion.
	k.deck(-26., 26., -22., -10., 0.);
	row(k, -26., fx - 2.5, 0., -14., -1., 3.9, 1);
	row(k, fx + 2.5, bx - 3., 0., -14., -1., 3.9, 2);
	row(k, bx + 3., 26., 0., -14., -1., 3.9, 3);
	k.deck(bx - 3., bx + 3., -17., -10., y3);
	k.rail(k.p(bx - 2.9, y3, -16.9), k.p(bx + 2.9, y3, -16.9));
	for e in [-2.9, 2.9] {
		k.rail(k.p(bx + e, y3, -17.), k.p(bx + e, y3, -10.));
		k.rail(k.p(bx + e, y3, -10.1), k.p(bx + e * 0.6, y3, -10.1));
	}
	if k.drawn() {
		let far = k.far();
		let at = k.p(bx, y3, -14.);
		pergola(k.q, at, vec2(2.2, 2.2), DYES[0], far);
	}

	// The fold: up toward +X, then back toward -X beneath the bridge.
	let (f0, f1, r1) = (fx + 2.5, 15., -8.);
	k.deck(-26., f0, -10., -5.6, 0.);
	k.flight(k.p(f0, 0., -7.8), k.p(f1, y1, -7.8), 4.4);
	k.deck(f1, 26., -10., -1.2, y1);
	k.flight(k.p(f1, y1, -3.4), k.p(r1, y2, -3.4), 4.4);
	k.deck(-26., r1, -5.6, -1.2, y2);
	k.rail(k.p(r1, y2, -5.6), k.p(f1, y1, -5.6));
	k.rail(k.p(-26., y2, -5.7), k.p(r1, y2, -5.7));
	k.stall(k.p(23.5, y1, -5.6), -k.hand * FRAC_PI_2, 0);
	k.stall(k.p(-24.3, 0., -7.8), k.hand * FRAC_PI_2, 1);

	// Plaza at the fork and the upper terrace that receives the bridge.
	let edge = 1.;
	let back = 10.;
	k.deck(-26., edge, -1.2, back, y2);
	k.deck(edge, 26., -1.2, back, y3);
	k.deck(-26., 26., back, 22., y3);

	k.slab(bx - 1.8, bx + 1.8, y3 - 0.4, y3, -10., -1.2, COPE);
	for e in [-1.7, 1.7] {
		k.rail(k.p(bx + e, y3, -10.), k.p(bx + e, y3, -1.2));
	}
	k.slab(bx - 1.4, bx + 1.4, 0., y3 - 0.4, -5.95, -5.25, WALL);
	if k.near() {
		for z in [-7.95, -3.25] {
			let p = k.p(bx, y3 - 1.3, z);
			k.q.arc(p, v(2.05, 0.95, 3.4), Quat::from_rotation_y(FRAC_PI_2), 180, 82, IVORY);
		}
	}
	k.rail(k.p(edge, y3, -1.), k.p(bx - 1.8, y3, -1.));
	k.rail(k.p(bx + 1.8, y3, -1.), k.p(26., y3, -1.));
	k.rail(k.p(edge + 0.2, y3, -1.2), k.p(edge + 0.2, y3, 6.));

	// Acute fork. The wedge points back at the junction.
	let fork = (-14.5, -3.6);
	wedge(k, [(-15.6, 1.6), (-20.5, back), (-14.4, back)], y2, 8.);

	// Main branch bears right, then climbs beside the retaining wall.
	let c0 = -11.;
	k.flight(k.p(c0, y2, 8.), k.p(edge, y3, 8.), 4.);
	k.rail(k.p(c0 + 3., y2 + (y3 - y2) * 0.25, 6.1), k.p(edge, y3, 6.1));
	// Side branch bears left into a well court.
	k.prop(k.p(-23.6, y2, 7.6), 0., furniture_kit::basin);
	k.stall(k.p(-24.3, y2, 0.5), k.hand * FRAC_PI_2, 2);
	k.stall(k.p(-4.5, y2, 3.6), PI, 3);
	k.rail(k.p(-26., y3, back + 0.2), k.p(-20.5, y3, back + 0.2));
	k.rail(k.p(-14.4, y3, back + 0.2), k.p(-2., y3, back + 0.2));

	// Upper row faces the high street. The covered joint turns through it.
	row(k, -26., JOINT - 4.4, y3, 14.2, 1., 3.8, 4);
	k.massing(k.p(JOINT - 4.4, y3, 10.6), k.p(JOINT - 3.2, y3 + 6., 17.8), TONES[4], Roof::Flat);
	k.massing(k.p(JOINT + 3.2, y3, 10.6), k.p(JOINT + 4.4, y3 + 6., 17.8), TONES[4], Roof::Flat);
	row(k, JOINT + 4.4, 26., y3, 14.2, 1., 3.8, 5);
	if k.drawn() {
		let far = k.far();
		let at = k.p(JOINT, y3, 14.2);
		k.q.section(at, 0., |q| gateway(q, 2.4, 3.6, 7.4, TONES[1], far));
	}
	// Stalls on the upper terrace.
	k.stall(k.p(11., y3, 1.2), 0., 4);
	k.home(k.p(22.2, y3, 4.6), vec2(-k.hand, 0.), vec2(4.2, 3.7), 2, Dress::Townhouse);

	let main = [
		k.p(fx, 0., -22.),
		k.p(fx, 0., -7.8),
		k.p(f0, 0., -7.8),
		k.p(f1, y1, -7.8),
		k.p(18., y1, -7.8),
		k.p(18., y1, -3.4),
		k.p(f1, y1, -3.4),
		k.p(r1, y2, -3.4),
		k.p(fork.0, y2, fork.1),
		k.p(-12.6, y2, 3.),
		k.p(-12.6, y2, 8.),
		k.p(c0, y2, 8.),
		k.p(edge, y3, 8.),
		k.p(JOINT, y3, 8.),
		k.p(JOINT, y3, 22.),
	];
	k.route("stair market", false, &main);
	k.route("fork", false, &[k.p(fork.0, y2, fork.1), k.p(-18.5, y2, 2.), k.p(-21.5, y2, 5.)]);
	k.route("bridge", false, &[k.p(bx, y3, 8.), k.p(bx, y3, -13.)]);
	k.walk(k.p(-22., 0., -20.2), k.p(22., 0., -20.2), 0.6);
	k.walk(k.p(-22., y3, 20.2), k.p(22., y3, 20.2), 0.6);
	k.view("under the bridge", k.p(-8., 2.2, -8.), k.p(bx, 3.2, -7.4));
	k.view("fork", k.p(-11.5, y2 + 1.7, -5.), k.p(-16., y2 + 2.6, 6.));
	k.view("covered joint", k.p(JOINT - 7., y3 + 1.7, 5.5), k.p(JOINT, y3 + 3., 13.));
	k.view("market above", k.p(-34., y3 + 28., -44.), k.p(0., y2, 0.));
	k.lamp(k.p(20., y1, -9.4));
	k.lamp(k.p(8., y3, 0.));
	k.lamp(k.p(-1., y2, 0.));
	k.light(k.p(JOINT, y3 + 3., 14.2));
}

/// A closed building on a triangular plan, its sharp corner to the fork.
fn wedge(k: &mut Kit, c: [(f32, f32); 3], y: f32, h: f32) {
	k.top(y + h + 3.);
	if !k.drawn() {
		return;
	}
	let far = k.far();
	let pts = c.map(|(x, z)| k.p(x, y, z));
	let tone = Finish::WornLime.tint(0xc98f68);
	// Fill the triangle with slices parallel to its base.
	let n = 16;
	for i in 0..n {
		let t = (i as f32 + 0.5) / n as f32;
		let a = pts[0].lerp(pts[1], t);
		let b = pts[0].lerp(pts[2], t);
		let d = (pts[1].z - pts[0].z).abs() / n as f32;
		k.q.block(
			a.midpoint(b) + Vec3::Y * h * 0.5,
			v((b.x - a.x).abs().max(0.3), h, d + 0.02),
			tone,
		);
		k.q.block(
			a.midpoint(b) + Vec3::Y * (h + 0.15),
			v((b.x - a.x).abs() + 0.5, 0.3, d + 0.1),
			CLAY,
		);
	}
	for (a, b) in [(pts[0], pts[1]), (pts[0], pts[2])] {
		let d = b - a;
		let len = d.length();
		let yaw = d.x.atan2(d.z);
		k.q.section(a.midpoint(b), yaw, |q| {
			q.block(Vec3::Y * h * 0.5, v(0.3, h, len), tone);
			for f in 0..2 {
				let fy = 1.6 + 3.3 * f as f32;
				q.block(Vec3::Y * fy, v(0.42, 1.5, len * 0.7), PANE);
				if !far {
					q.block(Vec3::Y * (fy + 1.3), v(0.5, 0.2, len), TIMBER);
					for j in -2..=2 {
						q.block(v(0., fy, j as f32 * len * 0.14), v(0.5, 1.6, 0.14), OAK);
					}
				}
			}
			q.block(Vec3::Y * (h + 0.15), v(0.7, 0.3, len + 0.3), CLAY);
		});
	}
	k.q.cylinder(pts[0] + Vec3::Y * (h * 0.5 + 1.), 0.7, h + 2., IVORY);
	k.q.cone(pts[0] + Vec3::Y * (h + 3.2), 1.1, 0.05, 2.4, TEAL);
}
