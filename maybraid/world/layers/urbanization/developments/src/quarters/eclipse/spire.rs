//! Two turning stairs in the rear spires. Their outer slits face the
//! gardens and the lower and upper thresholds share a bearing.
use super::*;
use lower::rail;
pub(super) const RADIUS: f32 = 26.;
pub(super) const TURN: f32 = 155.;
pub(super) fn build(q: &mut Quarter, plan: Plan) {
	for side in [-1., 1.] {
		let a = TURN * side;
		q.section(polar(a, RADIUS, 0.), a.to_radians(), |q| tower(q, plan, side));
	}
}

fn tower(q: &mut Quarter, plan: Plan, side: f32) {
	let dye = if plan.dark { basalt(0x544247) } else { WHITE };
	let floor = |q: &mut Quarter, z, y, d| q.block(v(0., y - 0.18, z), v(5.58, 0.36, d), dye);
	floor(q, 5.94, ABOVE / 2., 2.16);
	floor(q, -5.94, ABOVE, 2.16);
	// The upper flight ends on a balcony. Leave a turning space
	// at the back for the crossing between the two flights.
	for s in [-1., 1.] {
		for i in 0..27 {
			let y = (i + 1) as f32 * 0.18 + if s > 0. { 0. } else { ABOVE / 2. };
			let z = s * (-4.68 + i as f32 * 0.36);
			q.block(
				v(1.32 * s, y - 0.17, z),
				v(2.64, 0.34, 0.36),
				if i % 6 == 0 { CHALK } else { flagstone(0xbfa383) },
			);
			q.block(v(2.47 * s, y - 0.14, z), v(0.26, 0.29, 0.36), JADE);
		}
		for j in -3..=3 {
			q.block(v(s * 2.79, 7.23, j as f32 * 2.), v(0.43, 14.46, 0.58), dye);
			q.block(v(s * 2.58, 7.23, j as f32 * 2.), v(0.09, 14.46, 0.11), COPPER);
		}
		for y in [1.04, 5.81, 10.72, 13.92] {
			q.block(v(s * 2.77, y, 0.), v(0.39, 0.31, 13.81), INK);
		}
		q.block(v(s * 2.76, 7.02, 6.66), v(0.39, 14.04, 1.), INK);
	}
	// A thin spine keeps the low and high handrails apart.
	q.block(v(0., 5.34, 0.), v(0.19, 10.68, 9.72), INK);
	rail(q, v(0.13, 0., -4.86), v(0.13, 4.86, 4.86));
	rail(q, v(-0.13, 4.86, 4.86), v(-0.13, ABOVE, -4.86));
	q.block(v(0., 7.21, 7.), v(5.81, 14.42, 0.32), INK);
	q.block(v(0., 14.41, 0.), v(5.93, 0.46, 14.34), dye);
	// Split the high fin above an inhabited lantern instead of driving
	// a solid blade through the stair. Both blades sit outside the shell.
	let h = 22. + SeededHash::new(plan.seed).unit(if side < 0. { 150 } else { 151 }) * 19.;
	for i in [-1., 1.] {
		let rot = Quat::from_rotation_x(0.12 + i * 0.055);
		let p = v(i * 1.29, 14.59, 1.) + rot * Vec3::Y * h * 0.5;
		q.instance(Form::Shard, p, v(2.49, h, 8.49), rot, if i == side { INK } else { dye });
		q.instance(Form::Shard, p + rot * v(-i, 0., -3.82), v(0.31, h, 1.1), rot, GOLD);
	}
	// Connect to the rear gallery through the gaps in its cornice.
	q.block(v(0., ABOVE - 0.19, -9.34), v(2.65, 0.38, 4.84), dye);
	for s in [-1., 1.] {
		rail(q, v(1.27 * s, ABOVE, -11.42), v(1.27 * s, ABOVE, -7.));
		rail(q, v(1.27 * s, ABOVE, -7.), v(2.74 * s, ABOVE, -7.));
		q.block(v(s * 1.53, ABOVE + 1.37, -9.56), v(0.23, 2.74, 0.42), COPPER);
		q.block(v(s * 1.54, ABOVE + 2.16, -9.31), v(0.13, 0.82, 0.09), LIGHT);
	}
	q.block(v(0., ABOVE + 2.77, -9.56), v(3.41, 0.12, 0.43), INK);
	// The study projects over the stair turn. Keep the descending flight open.
	q.block(v(1.31, ABOVE - 0.19, 0.), v(2.58, 0.38, 9.72), dye);
	floor(q, 5.94, ABOVE, 2.16);
	rail(q, v(0.05, ABOVE, -4.86), v(0.05, ABOVE, 4.86));
	rail(q, v(-2.71, ABOVE, 4.86), v(0.05, ABOVE, 4.86));
	if side > 0. {
		q.view("eclipse-turn", v(1.34, 1.61, -5.93), v(1.27, 5.81, 4.72), 1.34);
		q.view("eclipse-crossing", v(0., ABOVE + 1.63, -5.98), v(0., 12.21, -18.), 1.28);
		q.view("eclipse-study", v(1.21, ABOVE + 1.62, 2.81), v(0., ABOVE + 1.29, 6.45), 1.41);
	}
}
