//! The room probes start outside each doorway. This survey checks that
//! the player can actually get there from the south gate, with *all*
//! the ground floor furniture present, irrespective of rendering LOD.
use super::*;
use crate::quarters::walk::parts_with_bounds;

// A 100 m square around the exchange. One cell every 12.5 cm.
const SCALE: f32 = 8.;
const N: usize = 800;
const RADIUS: f32 = 0.35;
const FLOOR: u8 = 1;
const BLOCKED: u8 = 2;
const VISITED: u8 = 4;

pub(super) struct Ground(Vec<u8>);

fn cell(m: f32) -> f32 {
	m * SCALE + (N / 2) as f32
}

fn index(p: Vec3) -> usize {
	let x = cell(p.x).round() as usize;
	let z = cell(p.z).round() as usize;
	assert!(x < N && z < N);
	z * N + x
}

impl Ground {
	pub(super) fn new() -> Self {
		Self(vec![0; N * N])
	}

	pub(super) fn add(&mut self, q: &Quarter) {
		for (p, b) in parts_with_bounds(q) {
			let floor = b.floor && b.hi.y.abs() < 0.005;
			if !floor && (b.hi.y <= 0.19 || b.lo.y >= 1.8) {
				continue;
			}
			let mid = b.lo.midpoint(b.hi);
			let half = (b.hi - b.lo) * 0.5;
			let axis = p.rotation * Vec3::X;
			// A rotated box around the berm seals the side gates. Use the
			// largest horizontal section of the rock above step height.
			let circle = match p.form {
				Form::Boulder => {
					let y = (0.19 - p.center.y).max(0.) / p.scale.y;
					Some(p.scale.x.max(p.scale.z) * (1.17_f32.powi(2) - y * y).max(0.).sqrt())
				}
				Form::Frustum(t) => Some(p.scale.x * (t as f32 / 1000.).max(1.)),
				_ => None,
			};
			// Test leaning rows of shops in their own frames. A world
			// bounding box alone can erase the clear aisle between them.
			let (c, s, w, d) = match p.form {
				Form::Block | Form::Batter(_) | Form::Arcade(_)
					if (p.rotation * Vec3::Y).y > 0.9999 =>
				{
					(axis.x, axis.z, p.scale.x * 0.5, p.scale.z * 0.5)
				}
				_ => (1., 0., half.x, half.z),
			};
			let range = |lo, hi| {
				cell(lo - RADIUS).ceil().max(0.) as usize
					..=cell(hi + RADIUS).floor().min((N - 1) as f32) as usize
			};
			for z in range(b.lo.z, b.hi.z) {
				let dz = (z as f32 - cell(mid.z)) / SCALE;
				for x in range(b.lo.x, b.hi.x) {
					let dx = (x as f32 - cell(mid.x)) / SCALE;
					let state = &mut self.0[z * N + x];
					if let Some(r) = circle {
						if dx * dx + dz * dz < (r + RADIUS).powi(2) {
							*state |= BLOCKED;
						}
						continue;
					}
					let u = (dx * c + dz * s).abs() - w;
					let v = (dz * c - dx * s).abs() - d;
					if floor {
						if u.max(v) <= 0.001 {
							*state |= FLOOR;
						}
					} else if u.max(0.).powi(2) + v.max(0.).powi(2) < RADIUS * RADIUS {
						*state |= BLOCKED;
					}
				}
			}
		}
	}

	pub(super) fn check_access(mut self, seed: u32, plan: &ExchangePlan) {
		let mut stack = vec![index(vec3(0., 0., 42.))];
		while let Some(i) = stack.pop() {
			if self.0[i] != FLOOR {
				continue;
			}
			self.0[i] = VISITED;
			assert!((N..N * (N - 1)).contains(&i) && (1..N - 1).contains(&(i % N)));
			stack.extend([i - N, i + N, i - 1, i + 1]);
		}
		let check = |p| assert_eq!(self.0[index(p)], VISITED, "seed {seed} cannot reach {p:?}");
		check(vec3(0., 0., -42.));
		for side in [-1., 1.] {
			check(vec3(43. * side, 0., 0.));
			for end in [-1., 1.] {
				check(vec3(10.4 * side, 0., 36.9 * end));
			}
		}
		for h in &plan.houses {
			check(h.at + Quat::from_rotation_y(h.yaw) * vec3(0., 0., 2.95));
		}
	}
}
