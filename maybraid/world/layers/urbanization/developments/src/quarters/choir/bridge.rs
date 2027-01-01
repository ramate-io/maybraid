use super::*;

// Close the edges between actual bridge mouths. Split the wraparound
// gap in angular space so a street crossing north never grows a fence.
pub(super) fn parapet(q: &mut Quarter, l: &Layout, id: usize) {
	let pod = l.pods[id];
	let mut exits = Vec::new();
	for (a, b) in l.edges() {
		if a == id || b == id {
			let other = l.pods[if a == id { b } else { a }];
			exits.push(angle(other.at - pod.at).rem_euclid(TAU));
		}
	}
	if id == 0 {
		exits.push(PI);
	}
	exits.sort_unstable_by(f32::total_cmp);
	let r = pod.r - 0.13;
	let clearance = (1.68 / r).asin();
	q.section(pod.at, 0., |q| {
		for i in 0..exits.len() {
			let from = exits[i] + clearance;
			let to = if i + 1 == exits.len() { exits[0] + TAU } else { exits[i + 1] } - clearance;
			let deg = (to - from).to_degrees().floor() as u16;
			if deg < 3 {
				continue;
			}
			let a = (from + to) * 0.5;
			arc(q, 0.23, r, 0.46, a, deg, 96, JADE);
			q.group(Detail::Facade, |q| {
				arc(q, 1.03, r, 0.13, a, deg, 98, AMBER);
				let n = ((to - from) * r / 1.65).ceil() as usize;
				for j in 0..=n {
					let t = from + (to - from) * j as f32 / n as f32;
					q.rot(
						ray(t) * (r - 0.09) + Vec3::Y * 0.64,
						v(0.14, 0.79, 0.16),
						Quat::from_rotation_y(t),
						INK,
					);
				}
			});
		}
	});
}

pub(super) fn approach(q: &mut Quarter, p: Pod) {
	let start = p.at - Vec3::Z * (p.r - 0.54);
	for i in 0..66 {
		let foot = start - v(0., i as f32 * 0.17, (i as f32 + 0.5) * 0.34);
		q.block(foot - Vec3::Y * 0.22, v(3.12, 0.44, 0.346), basalt(0xac896b));
	}
	for s in [-1., 1.] {
		let top = start + v(1.49 * s, 1., 0.);
		q.beam(top, top - v(0., 11.22, 22.44), 0.17, AMBER);
		for i in 0..11 {
			q.batter(
				top - v(0., 0.67 + i as f32 * 1.02, i as f32 * 2.04),
				v(0.27, 1.44, 0.34),
				0.61,
				INK,
			);
		}
	}
}

pub(super) fn ends(a: Pod, b: Pod) -> (Vec3, Vec3) {
	let d = (b.at - a.at).with_y(0.).normalize();
	(a.at + d * (a.r - 0.7), b.at - d * (b.r - 0.7))
}

pub(super) fn span(q: &mut Quarter, a: Pod, b: Pod) {
	let (p, end) = ends(a, b);
	let run = end - p;
	let l = run.length();
	q.section(p, angle(run), |q| {
		q.rotation *= Quat::from_rotation_x(-(run.y / l).asin());
		let mid = l * 0.5;
		q.block(v(0., -0.16, mid), v(3., 0.32, l), wood(0x996141));
		q.instance(
			Form::Runner,
			v(0., 0.012, mid),
			v(1.56, 0.024, l),
			Quat::IDENTITY,
			Finish::Sailcloth.tint(a.dye),
		);
		for s in [-1., 1.] {
			let x = s * 1.41;
			q.block(v(x, -0.33, mid), v(0.34, 0.61, l), INK);
			q.block(v(x, 0.21, mid), v(0.19, 0.42, l), JADE);
			q.block(v(x, 1.05, mid), v(0.17, 0.14, l), AMBER);
			q.block(v(s * 0.84, 0.018, mid), v(0.069, 0.036, l), AMBER);
			for z in [0.36, l - 0.36] {
				let shoe = v(x, 0., z);
				q.batter(shoe, v(0.53, 2.32, 0.68), 0.66, basalt(0x6a5049));
				q.block(shoe + Vec3::Y * 1.17, v(0.44, 0.11, 0.51), AMBER);
				q.ball(shoe + Vec3::Y * 1.29, v(0.106, 0.148, 0.106), PEARL);
				q.block(v(0.76 * s, 0.021, z), v(1.49, 0.04, 0.68), tessera(0x275b59));
			}
			let n = (l / 1.64).ceil() as usize;
			let droop = (l * 0.134).min(2.78);
			let cable = |i: usize| {
				let t = i as f32 / n as f32;
				v(x, -0.32 - 4. * t * (1. - t) * droop, t * l)
			};
			q.group(Detail::Facade, |q| {
				for i in 1..=n {
					q.beam(cable(i - 1), cable(i), 0.19, AMBER);
					if i == n {
						continue;
					}
					q.beam(cable(i), cable(i).with_y(1.07), 0.124, INK);
					let k = if i % 2 == 0 { 1. } else { -1. };
					q.beam(
						cable(i).with_y(0.42),
						cable(i).with_y(1.03) + Vec3::Z * k * 0.49,
						0.081,
						AMBER,
					);
				}
			});
		}
	});
}
