//! Cistern baths. The aqueduct empties into a domed cistern on the upper
//! terrace. Water falls through stepped basins to the bathing court below.
use super::*;

/// Lateral offset of the intake from the stair axis.
pub(super) const INTAKE: f32 = 11.;
/// Height of the channel bed above the upper terrace.
pub(super) const CHANNEL: f32 = 5.;

pub(super) fn build(k: &mut Kit) {
	let rise = k.block.rise();
	let mid = rise * 0.5;
	let far = k.far();
	k.terrace_with(vec2(-20., -22.), vec2(20., -2.), 0., PAVE);
	k.terrace_with(vec2(-20., -2.), vec2(20., 8.), mid, PAVE);
	k.terrace_with(vec2(-20., 8.), vec2(20., 22.), rise, PAVE);
	let r1 = run_for(mid);
	let r2 = run_for(rise - mid);
	// The stair runs on the flank opposite the water.
	let sx = -4.;
	k.flight(k.p(sx, 0., -2. - r1), k.p(sx, mid, -2.), 4.);
	k.flight(k.p(sx, mid, 8. - r2), k.p(sx, rise, 8.), 4.);
	k.route(
		"bath stair",
		false,
		&[
			v(0., 0., -22.),
			k.p(sx, 0., -18.),
			k.p(sx, 0., -2. - r1),
			k.p(sx, mid, -2.),
			k.p(sx, mid, 8. - r2),
			k.p(sx, rise, 8.),
			k.p(sx, rise, 18.),
			v(0., rise, 22.),
		],
	);
	for (z, y) in [(-2., mid), (8., rise)] {
		k.rail(k.p(-20., y, z + 0.2), k.p(sx - 2., y, z + 0.2));
		k.rail(k.p(sx + 2., y, z + 0.2), k.p(INTAKE - 1.5, y, z + 0.2));
		k.rail(k.p(INTAKE + 1.5, y, z + 0.2), k.p(20., y, z + 0.2));
	}
	// Changing rooms on the dry flank.
	k.home(k.p(-13., 0., -7.), Vec2::NEG_Y, vec2(4.2, 4.4), 1, Dress::Mixed);
	k.home(k.p(-13., rise, 13.), Vec2::Y, vec2(4.2, 4.2), 1, Dress::Townhouse);
	k.walk(k.p(-16., 0., -19.5), k.p(16., 0., -19.5), 0.6);
	k.top(rise + 14.);
	k.view("baths", k.p(-8., 1.8, -21.), k.p(INTAKE, rise + 3., 14.));
	k.tree(k.p(-17., mid, 3.));
	k.tree(k.p(-11., mid, 3.));
	k.tree(k.p(18., 0., -19.));
	if !k.drawn() {
		return;
	}
	let cx = k.x(INTAKE);
	let q = &mut *k.q;
	// Cistern drum.
	let c = v(cx, rise, 15.5);
	q.cylinder(c + Vec3::Y * 3.5, 5.5, 7., IVORY);
	q.cylinder(c + Vec3::Y * 7.1, 5.9, 0.5, TEAL);
	if far {
		q.ball(c + Vec3::Y * 7.3, v(5.2, 4.5, 5.2), 0x286865);
	} else {
		saffron_kit::cupola(q, c + Vec3::Y * 7.4, 5., 0x286865);
		for i in 0..12 {
			let a = i as f32 * TAU / 12.;
			q.section(c, a, |q| {
				q.block(v(0., 3.5, 5.5), v(0.7, 7., 0.6), COPE);
				q.block(v(1.45, 4.6, 5.35), v(0.9, 1.8, 0.3), PANE);
			});
		}
	}
	// Intake channel from the rear edge.
	let bed = rise + CHANNEL;
	q.block(v(cx, bed - 0.4, 21.), v(3., 0.8, 2.4), IVORY);
	q.block(v(cx, bed + 0.05, 21.), v(1.8, 0.1, 2.4), WATER);
	for s in [-1., 1.] {
		q.block(v(cx + s * 1.2, bed + 0.3, 21.), v(0.5, 0.6, 2.4), COPE);
	}
	// Cascade down the terraces.
	let fall = |q: &mut Quarter, top: f32, bottom: f32, z: f32| {
		q.block(v(cx, (top + bottom) * 0.5, z - 0.15), v(2.2, top - bottom, 0.2), FALL);
		q.block(v(cx, top + 0.2, z + 0.6), v(3., 0.4, 1.6), COPE);
		q.block(v(cx, top + 0.42, z + 0.5), v(2.2, 0.06, 1.6), WATER);
	};
	fall(q, rise + 2.5, mid + 0.5, 8.);
	q.block(v(cx, rise + 1.25, 9.5), v(3., 2.5, 3.), IVORY);
	pool(q, v(cx, mid, 3.), vec2(6., 3.6), far);
	fall(q, mid + 0.5, 0.5, -2.);
	q.block(v(cx, mid + 0.25, -1.3), v(3., 0.5, 1.6), COPE);
	pool(q, v(cx - k.hand * 2., 0., -9.5), vec2(8., 5.5), far);
	// Colonnade around the lower pool.
	let px = cx - k.hand * 2.;
	for i in 0..5 {
		let x = px - 8. + 4. * i as f32;
		q.cylinder(v(x, 2., -3.2), 0.35, 4., COPE);
	}
	q.block(v(px, 4.2, -3.4), v(17., 0.5, 2.4), IVORY);
	q.block(v(px, 4.55, -3.4), v(17.4, 0.2, 2.8), TEAL);
}

fn pool(q: &mut Quarter, at: Vec3, half: Vec2, far: bool) {
	q.block(at + Vec3::Y * 0.3, v(2. * half.x, 0.6, 2. * half.y), IVORY);
	q.block(at + Vec3::Y * 0.62, v(2. * half.x - 1., 0.06, 2. * half.y - 1.), WATER);
	if !far {
		q.block(
			at + Vec3::Y * 0.5,
			v(2. * half.x + 0.1, 0.12, 2. * half.y + 0.1),
			tessera(0x2a6462),
		);
	}
}
