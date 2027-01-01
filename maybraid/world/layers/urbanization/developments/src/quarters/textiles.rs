//! Reusable textile tools, in local workbench coordinates.
use super::*;
const GILT: u32 = 0xcd8b4c;
pub(super) fn rack(q: &mut Quarter, dye: u32) {
	q.beam(vec3(-2.88, 2.81, -4.62), vec3(2.88, 2.81, -4.62), 0.12, brass(GILT));
	for x in [-2.86, 2.86] {
		q.block(vec3(x, 1.44, -4.62), vec3(0.14, 2.88, 0.14), alloy(0x683933));
	}
	for i in -2..=2 {
		let x = i as f32 * 1.06;
		let h = 2.05 + 0.33 * (x * 2.).cos();
		q.block(
			vec3(x, 2.8 - h * 0.5, -4.63),
			vec3(0.96, h, 0.07),
			cloth(if i % 2 == 0 { dye } else { 0xab5632 }),
		);
		q.block(vec3(x, 2.93 - h, -4.58), vec3(0.96, 0.057, 0.05), brass(GILT));
	}
}

pub(super) fn loom(q: &mut Quarter, dye: u32, warp: u32) {
	for x in [-1.94, 1.94] {
		q.block(vec3(x, 1.47, 0.), vec3(0.23, 2.94, 0.41), wood(0x875637));
	}
	for y in [0.46, 1.26, 2.74] {
		q.block(vec3(0., y, 0.), vec3(4.34, 0.17, 0.23), brass(GILT));
	}
	for i in -8..=8 {
		q.block(
			vec3(i as f32 * 0.21, 1.61, 0.),
			vec3(0.08, 2.24, 0.06),
			cloth(if i % 3 == 0 { 0xeabc71 } else { warp }),
		);
	}
	q.block(vec3(0., 0.83, 0.1), vec3(3.5, 0.72, 0.06), cloth(dye));
}
