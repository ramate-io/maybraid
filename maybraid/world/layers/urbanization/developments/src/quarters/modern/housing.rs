//! The lower gallery stays open. Above it the apartment walls thicken
//! into deep, splayed window bays between tall rain scoops.
use super::*;

pub(super) struct CourtHouse {
	pub floors: usize,
	pub accent: u32,
	pub office: Option<bool>,
	pub phase: f32,
}

// +Z is out of the wall. The rear lip sits just behind the glazing.
pub(super) fn shell(q: &mut Quarter, part: PalmSkin, p: Vec3, size: Vec3, yaw: f32, colour: u32) {
	q.instance(Form::Palm(part), p, size, Quat::from_rotation_y(yaw), cast(colour));
}

impl CourtHouse {
	pub fn build(&self, q: &mut Quarter) {
		let h = self.floors as f32 * STOREY;
		let base = self.podium(q, collection::tower);
		let height = h - base;
		q.block(
			Vec3::Y * (base + height * 0.5),
			vec3(20., height, 12.4),
			Finish::Window.tint(0x183141),
		);
		// Short ends and long sides use a different cadence. Grouping
		// storeys inside a single reveal breaks up the horizontal bands.
		for wall in 0..4 {
			let end = wall % 2 == 1;
			let (n, span, depth) = if end { (3, 12.4, 10.) } else { (5, 20., 6.2) };
			let pitch = span / n as f32;
			q.section(Vec3::ZERO, wall as f32 * FRAC_PI_2, |q| {
				for i in 0..n {
					let x = (i as f32 + 0.5) * pitch - span * 0.5;
					let odd = (i + wall) % 3 == 1;
					let reach = if odd { 2.12 } else { 1.26 };
					let colour = if odd { 0xaaa894 } else { CHALK };
					let pieces =
						if odd { 1 } else { ((height / STOREY + 1.) / 2.).floor() as usize };
					let rise = height / pieces as f32;
					for k in 0..pieces {
						let y = base + (k as f32 + 0.5) * rise;
						let shape =
							if odd || rise > 8. { PalmSkin::Lancet } else { PalmSkin::Port };
						shell(q, shape, vec3(x, y, depth), vec3(pitch, rise, reach), 0., colour);
					}
					// Accordion-folded underside to each heavy bay.
					let angle = if i % 2 == 0 { 0.26 } else { -0.26 };
					q.rot(
						vec3(x, base - 0.23, depth - 0.28),
						vec3(pitch * 1.02, 0.38, reach * 2. + 0.62),
						Quat::from_rotation_z(angle),
						cast(colour),
					);
				}
				// One diagonal buttress at the end of each wall.
				let x = span * 0.5;
				let y = base - 1.4;
				let lift = 3.1 + 2.8 * (self.phase + wall as f32 + 1.).sin();
				shell(
					q,
					PalmSkin::Keel,
					vec3(x, y, depth),
					vec3(3.12, h - y + lift, 3.05),
					PI * 0.25,
					LIME,
				);
			});
		}
		// Three open cowls rise in steps over a recessed intake.
		q.batter(Vec3::Y * (h + 0.39), vec3(20.76, 0.92, 13.19), 0.88, cast(0xc0ab91));
		q.batter(Vec3::Y * (h + 1.46), vec3(12.48, 1.49, 7.85), 0.76, alloy(SHADE));
		let side = if self.phase.sin() > 0. { 1. } else { -1. };
		for j in 0..3 {
			let lift = 10.9 - 2.72 * j as f32;
			let x = side * (6.92 - 3.57 * j as f32);
			shell(
				q,
				PalmSkin::Lancet,
				vec3(x, h + lift * 0.5, 0.82 * j as f32),
				vec3(3.52, lift, 2.6),
				side * 0.25,
				if j == 1 { self.accent } else { LIME },
			);
		}
	}

	pub(super) fn podium(&self, q: &mut Quarter, model: fn(&mut Quarter, f32)) -> f32 {
		let base = if self.office.is_some() { 2. * STOREY } else { STOREY };
		if let Some(office) = self.office {
			self.first_floor(q, office, model);
			self.garden(q);
		}
		// Fold the wall back under the upper rooms. The supports fork
		// above the footpath, clear of the stairs on the west side.
		q.block(vec3(1.03, 1.82, 0.), vec3(13.45, 3.64, 8.12), Finish::Window.tint(0x214146));
		for side in [-1., 1.] {
			for x in [-8.7, 0., 8.7] {
				let a = vec3(x, 0., side * 5.3);
				for dir in [-1., 1.] {
					let b = vec3(x + dir * 1.62, 3.72, side * 6.33);
					q.beam(a, b, 0.53, cast(LIME));
				}
				q.batter(a + Vec3::Y * 0.45, vec3(1.26, 0.9, 1.37), 0.75, basalt(INK));
			}
		}
		if self.office.is_none() {
			q.batter(Vec3::Y * (base - 0.24), vec3(21.3, 0.66, 13.7), 0.92, cast(CHALK));
		}
		base
	}

	pub(super) fn garden(&self, q: &mut Quarter) {
		let y = Vec3::Y * STOREY;
		for (part, tint) in [
			(PalmSkin::Landing, cast(CHALK)),
			(PalmSkin::Parapet, cast(0x898578)),
			(PalmSkin::Shutter, glass(0x203c49)),
			(PalmSkin::Rail, alloy(0x374540)),
		] {
			q.instance(Form::Palm(part), y, Vec3::ONE, Quat::IDENTITY, tint);
		}
		for side in [0., PI] {
			for i in 0..21 {
				let a = side + 0.22 + i as f32 * 0.049;
				let at = terrace(a);
				let out = at.normalize();
				let wave = (self.phase + 3.7 * i as f32).sin();
				q.foliage(
					y + at - out * 0.61 + Vec3::Y * 0.94,
					vec3(0.74, 0.54 + 0.2 * wave, 0.72),
					Quat::from_rotation_y(a),
					if i % 3 == 0 { 0x717d42 } else { 0x245349 },
				);
				if i % 4 != 1 {
					q.foliage(
						y + at + out * 0.16 + Vec3::Y * 0.85,
						vec3(0.3, 0.76 + 0.52 * wave, 0.24),
						Quat::from_rotation_y(a) * Quat::from_rotation_z(3.1 + 0.41 * wave),
						0x456e48,
					);
				}
			}
		}
	}

	fn first_floor(&self, q: &mut Quarter, office: bool, model: fn(&mut Quarter, f32)) {
		for k in 0..21 {
			let y = STOREY * (k + 1) as f32 / 21.;
			q.block(vec3(-8., y * 0.5, 3. - k as f32 * 0.3), vec3(1.95, y, 0.301), cast(LIME));
		}
		// Follow the stair pitch with a slim handrail and a low stringer.
		let step = |k: f32| vec3(-8.94, STOREY * (k + 1.) / 21., 3. - k * 0.3);
		for k in [0., 5., 10., 15., 20.] {
			let p = step(k);
			q.beam(p - Vec3::Y * 0.10, p + Vec3::Y * 0.91, 0.064, alloy(INK));
		}
		for (rise, width, finish) in [(0.91, 0.094, brass(BRASS)), (-0.1, 0.22, cast(SHADE))] {
			q.beam(step(0.) + Vec3::Y * rise, step(20.) + Vec3::Y * rise, width, finish);
		}
		for (x, z, dx, dz) in [
			(-9.48, 0., 0.96, 12.42),
			(1.61, 0., 17.22, 12.42),
			(-8., -4.68, 2., 3.06),
			(-8., 4.68, 2., 3.06),
		] {
			q.block(vec3(x, STOREY - 0.19, z), vec3(dx, 0.36, dz), cast(LIME));
		}
		q.block(vec3(0., STOREY * 1.5, -5.57), vec3(18.5, STOREY, 0.32), cast(self.accent));
		q.block(vec3(0., STOREY * 2. - 0.4, 0.), vec3(18.9, 0.08, 11.11), wood(0x905b40));
		for side in [-1., 1.] {
			for i in 0..15 {
				let z = -5.24 + 0.39 * i as f32;
				q.rot(
					vec3(side * 10., 1.5 * STOREY, z),
					vec3(0.38, STOREY, 0.08),
					Quat::from_rotation_y(0.52 * side),
					wood(0x684332),
				);
			}
		}
		for i in -5..=5 {
			q.block(
				vec3(i as f32 * 1.73, STOREY * 1.5, 5.67),
				vec3(0.105, STOREY, 0.18),
				brass(BRASS),
			);
		}
		q.section(Vec3::Y * STOREY, 0., |q| {
			suite(q, office, model);
		});
	}
}

/// A broad, folded windbreak at the outside of the court. One tall
/// opening spans the stair core, with smaller paired windows alongside.
pub(super) fn tenement(q: &mut Quarter, floors: usize, hue: u32) {
	let h = floors as f32 * STOREY;
	q.block(Vec3::Y * (h * 0.5), vec3(23.85, h, 11.72), Finish::Window.tint(0x1c3645));
	folded_facade(q, floors, hue);
}

pub(super) fn folded_facade(q: &mut Quarter, floors: usize, hue: u32) {
	let h = floors as f32 * STOREY;
	let foot = STOREY;
	let face = h - foot;
	q.batter(Vec3::Y * (h + 0.24), vec3(24.07, 0.66, 12.42), 0.93, cast(hue));
	for side in [0., PI] {
		q.section(Vec3::ZERO, side, |q| {
			let high = if floors % 2 == 0 { 1.8 } else { 4.8 };
			let y = foot + face * 0.5;
			// Each fold leans over the arcade. A narrow strip of exposed
			// glass separates the stair from the next pair of rooms.
			shell(
				q,
				PalmSkin::Lancet,
				vec3(-7.52, y + 0.5 * high, 5.79),
				vec3(8.96, face + high, 2.54),
				0.,
				hue,
			);
			for i in 0..2 {
				let x = 3.33 + 5.76 * i as f32;
				let n = (floors / 3).max(1);
				let pitch = face / n as f32;
				for j in 0..n {
					shell(
						q,
						PalmSkin::Port,
						vec3(x, foot + pitch * (j as f32 + 0.5), 5.79),
						vec3(5.76, pitch, 1.18),
						0.,
						0xc2b5a1,
					);
				}
			}
			shell(
				q,
				PalmSkin::Keel,
				vec3(10.51, 0., 5.28),
				vec3(3.98, h + high * 0.5, 3.54),
				-0.28,
				hue,
			);
			q.block(vec3(-1.27, foot - 0.27, 6.32), vec3(4.77, 0.65, 2.92), alloy(SHADE));
			q.block(vec3(-1.27, h - 0.54, 6.27), vec3(4.67, 1.19, 1.41), alloy(SHADE));
			for k in 1..floors {
				let y = k as f32 * STOREY;
				q.block(vec3(-1.27, y, 6.16), vec3(3.62, 0.23, 0.66), alloy(0x764638));
			}
			for x in [-10., -4., 2., 8.] {
				q.beam(vec3(x, 0., 5.71), vec3(x, foot + 0.57, 7.63), 0.91, cast(hue));
			}
		});
	}
}

/// A ring of narrow rooms opens above the concourse. Each segment
/// spans several storeys and terminates at a different elevation.
pub(super) fn fan(q: &mut Quarter, side: f32, n: usize) {
	let h = n as f32 * STOREY;
	let accent = if side < 0. { 0x27606a } else { 0x79404a };
	q.cone(Vec3::Y * (h * 0.5), 8.3, 8.3, h, Finish::Window.tint(0x123242));
	q.cone(Vec3::Y * (h + 0.6), 8.54, 6.15, 1.46, alloy(SHADE));
	for i in 0..14 {
		let a = i as f32 * TAU / 14.;
		let crest = 0.5 + 0.5 * (a + side * 1.31).cos();
		let peak = h + 3. + crest.powi(3) * 12.;
		q.section(Vec3::ZERO, a, |q| {
			let cheek = i % 3 == 0;
			let front = vec3(0., 0., 7.96);
			let stride = if cheek { 3 } else { (n - 1) / 2 };
			let rise = (h - STOREY) / stride as f32;
			for k in 0..stride {
				let y = STOREY + rise * (k as f32 + 0.5);
				let skin = if cheek { PalmSkin::Lancet } else { PalmSkin::Port };
				shell(
					q,
					skin,
					front + Vec3::Y * y,
					vec3(4.44, rise, if cheek { 2.6 } else { 1.65 }),
					0.,
					if cheek { 0xbcb198 } else { 0xe6d8bc },
				);
			}
			let depth = if cheek { 4.19 } else { 3.01 };
			shell(
				q,
				PalmSkin::Keel,
				vec3(1.93, 0., 7.94),
				vec3(1.94, peak, depth),
				0.2,
				if cheek { accent } else { CHALK },
			);
			if crest > 0.42 {
				shell(
					q,
					PalmSkin::Lancet,
					front + Vec3::Y * ((h + peak) * 0.5 - 0.17),
					vec3(3.87, peak - h, 1.6),
					0.,
					if cheek { accent } else { LIME },
				);
			}
			q.beam(vec3(0., 3.6, 7.84), vec3(0., 5., 10.07), 0.78, cast(LIME));
		});
	}
}
