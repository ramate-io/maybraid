//! Geometry probes shared by the walkable quarters.
use super::*;
#[derive(Clone, Copy)]
pub(super) struct Bounds {
	pub(super) lo: Vec3,
	pub(super) hi: Vec3,
	pub(super) floor: bool,
}

pub(super) fn spans(q: &Quarter) -> Vec<Bounds> {
	parts_with_bounds(q).map(|(_, bounds)| bounds).collect()
}

pub(super) fn parts_with_bounds(q: &Quarter) -> impl Iterator<Item = (&Instance, Bounds)> {
	let simple = q.parts.iter().filter_map(|p| {
		let mut center = p.center;
		let radius = match p.form {
			Form::Rain(_) | Form::Fold(_) => return None, // bounded per section below
			Form::Boulder => p.scale * 1.17,
			Form::Blade => p.scale * vec3(3.5, 1., 1.5),
			Form::Ware(_) => {
				center.y += p.scale.y * 0.54;
				p.scale * vec3(1.18, 0.54, 1.18)
			}
			Form::Awning => {
				center += p.rotation * vec3(0., -0.565, 0.25);
				vec3(2.02, 0.565, 1.57)
			}
			Form::Arcade(Arcade::Ribs) => {
				center += p.rotation * Vec3::Y * (p.scale.y * 0.72);
				p.scale * vec3(1.03, 0.59, 1.03)
			}
			Form::Arcade(_) | Form::Block | Form::Shard | Form::Palm(PalmSkin::Cushion) => {
				p.scale * 0.5
			}
			Form::Arc { degrees: 1..=180, .. } => {
				center += p.rotation * Vec3::Y * (0.5 * p.scale.y);
				p.scale * vec3(1., 0.5, 0.5)
			}
			Form::Arc { .. } => p.scale * vec3(1., 1., 0.5),
			Form::Batter(_) => p.scale * 0.52,
			Form::Frustum(top) => p.scale * vec3(1., 0.5, 1.) * (top as f32 / 1000.).max(1.),
			Form::Ring(tube) => {
				let tube = tube as f32 / 1000.;
				p.scale * vec3(1. + tube, tube, 1. + tube)
			}
			Form::Ellipsoid | Form::Crown => p.scale * 1.15,
			// Runners hang between the deck and the open water.
			Form::Sail(_) => return None,
			_ => panic!("unbounded form {:?}", p.form),
		};
		let half = (p.rotation * Vec3::X).abs() * radius.x
			+ (p.rotation * Vec3::Y).abs() * radius.y
			+ (p.rotation * Vec3::Z).abs() * radius.z;
		Some((
			p,
			Bounds {
				lo: center - half,
				hi: center + half,
				floor: p.form == Form::Block && (p.rotation * Vec3::Y).y > 0.999,
			},
		))
	});
	// Use the actual sweep sections. One box around a curved blade
	// would fill the gap between the vanes and close the flight line.
	let swept = q
		.parts
		.iter()
		.filter_map(|p| match p.form {
			Form::Fold(skin) => Some((p, skin.steps(false))),
			Form::Rain(skin) => Some((p, skin.steps(false))),
			_ => None,
		})
		.flat_map(|(p, n)| {
			let ring = move |i| {
				let t = i as f32 / n as f32;
				match p.form {
					Form::Fold(skin) => skin.section(t),
					Form::Rain(skin) => skin.section(t),
					_ => unreachable!(),
				}
				.map(|v| p.center + p.rotation * (p.scale * v))
			};
			let mut previous = ring(0);
			(1..=n).map(move |i| {
				let next = ring(i);
				let mut lo = previous[0];
				let mut hi = lo;
				for v in previous.into_iter().chain(next) {
					lo = lo.min(v);
					hi = hi.max(v);
				}
				previous = next;
				(p, Bounds { lo, hi, floor: false })
			})
		});
	simple.chain(swept)
}

// A 70 cm wide, 1.8 m tall walker. Sample flat runs every 15 cm,
// allowing for hairline plank seams and one riser at the next tread.
pub(super) fn walk(parts: &[Bounds], path: &[Vec3]) {
	for segment in path.windows(2) {
		let (a, b) = (segment[0], segment[1]);
		let steps = (a.distance(b) / 0.15).ceil().max(1.) as usize;
		let mut supported = vec![false; steps + 1];
		let low = a.min(b) - vec3(0.35, 0.01, 0.35);
		let high = a.max(b) + vec3(0.35, 1.8, 0.35);
		for part in parts {
			if part.lo.cmpgt(high).any() || part.hi.cmplt(low).any() {
				continue;
			}
			for (j, ok) in supported.iter_mut().enumerate() {
				let p = a.lerp(b, j as f32 / steps as f32);
				let d = (part.lo - p).max(p - part.hi);
				let edge = d.x.max(d.z);
				if part.floor && edge <= 0.005 && (part.hi.y - p.y).abs() < 0.005 {
					*ok = true;
				}
				assert!(
					edge >= 0.35 - 1e-4 || part.hi.y <= p.y + 0.19 || part.lo.y >= p.y + 1.8,
					"blocked at {p:?} by {:?}..{:?}",
					part.lo,
					part.hi
				);
			}
		}
		assert!(supported.iter().all(|s| *s), "missing floor from {a:?} to {b:?}");
	}
}

pub(super) fn check_hall(
	parts: &[Bounds],
	origin: Vec3,
	facing: f32,
	mirror: f32,
	top: u8,
	rise: f32,
	steps: u32,
) {
	let parts: Vec<_> = parts
		.iter()
		.copied()
		.filter(|b| {
			b.lo.x < origin.x + 7.
				&& b.hi.x > origin.x - 7.
				&& b.lo.z < origin.z + 10.
				&& b.hi.z > origin.z - 10.
		})
		.collect();
	for level in 0..=top {
		let p =
			|x: f32, z: f32| origin + vec3(facing * z, level as f32 * rise, -facing * x * mirror);
		walk(&parts, &[p(0., 0.), p(-4.7, 0.), p(-4.7, -2.4)]);
		walk(&parts, &[p(0., 0.), p(0., 4.), p(6., 4.), p(6., 2.4)]);
		walk(&parts, &[p(0., 0.), p(2.37, 0.), p(2.37, -3.56), p(5.4, -3.56)]);
		if level == top {
			continue;
		}
		walk(&parts, &[p(-4.7, -2.4), p(-3.55, -2.4)]);
		let turn = -3.4 + 0.3 * steps as f32;
		let half = |x, z| p(x, z) + Vec3::Y * (rise * 0.5);
		walk(
			&parts,
			&[half(turn + 0.05, -2.4), half(0.65, -2.4), half(0.65, -4.6), half(turn + 0.05, -4.6)],
		);
		for j in 0..steps {
			let d = (j as f32 + 0.5) * 0.3;
			for (x, z, h) in [(-3.4 + d, -2.4, 0.), (turn - d, -4.6, rise * 0.5)] {
				let foot = p(x, z) + Vec3::Y * (h + (j + 1) as f32 * rise / (2 * steps) as f32);
				walk(&parts, &[foot, foot]);
			}
		}
		let up = |x, z| p(x, z) + Vec3::Y * rise;
		walk(&parts, &[up(-3.45, -4.6), up(-4.7, -4.6), up(-4.7, -2.4)]);
	}
}
