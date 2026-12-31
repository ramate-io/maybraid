use super::super::survey::Survey;
use super::*;
use bevy_math::Vec3Swizzles;
use EclipseHall::*;

// Probe the furnished geometry. On representative sites also take short
// preview strides, so a plausible set of landing points can't hide a gap.
struct Route<'a> {
	survey: &'a Survey,
	foot: Vec3,
	continuous: bool,
}
impl<'a> Route<'a> {
	fn start(survey: &'a Survey, at: Vec3, continuous: bool) -> Self {
		survey.probe(ORIGIN + at);
		Self { survey, foot: at, continuous }
	}
	fn to(&mut self, at: Vec3) {
		let n = (self.foot.xz().distance(at.xz()) / if self.continuous { 0.062 } else { 0.41 })
			.ceil()
			.max(1.) as usize;
		let start = self.foot;
		if self.continuous {
			let mut p = ORIGIN + start;
			for i in 1..=n {
				let target = (ORIGIN + start.lerp(at, i as f32 / n as f32)).with_y(p.y);
				p = self.survey.step(target).unwrap_or_else(|| {
					self.survey.probe(target);
					panic!("blocked at {:?} en route from {start:?} to {at:?}", target - ORIGIN)
				});
			}
			assert!((p.y - ORIGIN.y - at.y).abs() < 0.11, "wrong floor at {at:?} {p:?}");
		} else if (start.y - at.y).abs() < 0.001 {
			self.survey.line(ORIGIN + start, ORIGIN + at);
		} else {
			self.survey.probe(ORIGIN + at);
		}
		self.foot = at;
	}
}

fn routes(seed: u32, continuous: bool) -> usize {
	let mut q = Quarter::generate(QuarterKind::Eclipse, seed);
	let recipe = q.eclipse.unwrap();
	let plan = Plan::from(recipe);
	let count = q.parts.len();
	assert!(count * size_of::<Instance>() < 384 * 1024);
	for room in recipe.rooms() {
		let page = recipe.detail(room);
		assert!(!page.parts.is_empty());
		assert!(recipe.select(recipe.position(room), &[]).contains(&room));
		q.parts.extend(page.parts);
	}
	// Check conservative boxes around the split spires and their
	// plinths against the shell, including the raised mosaic seams.
	let shell = q.parts.iter().find(|p| p.form == Form::Firmament).unwrap();
	for p in &q.parts {
		if matches!(p.form, Form::Shard | Form::Batter(_))
			&& p.scale.y > 8.
			&& p.center.x.abs() > 9.
		{
			let local = p.rotation.inverse() * (shell.center - p.center);
			let distance = (local.abs() - p.scale * 0.5).max(Vec3::ZERO).length();
			assert!(
				distance > shell.scale.x + 0.38,
				"spire touches mosaic in seed {seed}: {p:?} {distance}"
			);
		}
	}
	let survey = Survey::new(q.parts);
	let route = |x, y, z| Route::start(&survey, v(x, y, z), continuous);
	for i in 0..34 {
		survey.probe(ORIGIN + v(0., -0.18 * i as f32, 68.175 + 0.35 * i as f32));
	}
	let mut nave = route(0., 0., 12.5);
	if plan.hall == Reliquary {
		for (i, z) in [11.61, 7.43, 3.1].into_iter().enumerate() {
			let (x, gate) = halls::gate(plan, i);
			nave.to(v(nave.foot.x, 0., z));
			nave.to(v(x, 0., z));
			nave.to(v(x, 0., gate - 0.84));
		}
	} else {
		nave.to(v(0., 0., 3.1));
		if plan.hall == Assembly {
			nave.to(Vec3::ZERO);
			for i in 0..12 {
				nave.to(v(0., -0.18 * (i + 1) as f32, -0.18 - i as f32 * 0.36));
			}
			nave.to(v(0., -2.16, -8.56));
		} else if plan.hall == Repository {
			nave.to(v(0., 0., -7.3));
		} else if plan.hall == Sanctum {
			nave.to(v(0., 0., -1.25));
		}
	}
	for wing in plan.wings {
		let s = if wing.west { -1. } else { 1. };
		let p = |x, z| v(s * x, 0., z);
		let mut bridge = route(0., 0., 68.);
		bridge.to(p(0., 52.));
		bridge.to(p(if plan.split { 3.3 } else { 0. }, 52.));
		bridge.to(p(if plan.split { 3.3 } else { 0. }, 30.));
		bridge.to(p(0., 30.));
		bridge.to(p(0., 12.5));
		let mut street = route(0., 0., 3.1);
		street.to(p(9., 3.1));
		street.to(p(9., 0.));
		street.to(p(35.85, 0.));
		let rear = if wing.kiln { -24.44 } else { -24.55 };
		street.to(p(35.85, rear));
		street.to(p(wing.x + if wing.kiln { 1.5 } else { 0. }, rear));
		let mut rooms = route(s * wing.x, 0., wing.courts[0]);
		rooms.to(p(wing.x, wing.courts[1]));
		rooms.to(p(35.85, wing.courts[1]));
		rooms.to(p(35.85, wing.courts[0]));
		rooms.to(p(wing.x, wing.courts[0]));

		let mut stair = route(0., 0., 12.5);
		for i in 1..=76 {
			let h = ((2. * i as f32 - 26.) / 2.).clamp(0., 54.) * 0.18;
			stair.to(polar(s * 2. * i as f32, 12.5, h));
		}
		stair.to(polar(s * 152., 9.4, ABOVE));
		let mut gallery = route(0., ABOVE, 9.4);
		for i in 1..=90 {
			gallery.to(polar(2. * i as f32 * s, 9.4, ABOVE));
		}

		// Go under the gallery, enter the spire, climb both flights and cross back.
		let mut sp = route(s * 20., 0., 0.);
		let a = s * spire::TURN;
		let tower = |x, y, z| {
			polar(a, spire::RADIUS + z, y) + Quat::from_rotation_y(a.to_radians()) * Vec3::X * x
		};
		sp.to(p(20., -12.));
		sp.to(polar(a, 18.26, 0.));
		sp.to(tower(0., 0., -6.));
		sp.to(tower(1.32, 0., -6.));
		for side in [1., -1.] {
			let start = if side > 0. { 0. } else { 4.86 };
			sp.to(tower(1.32 * side, start, -5.88 * side));
			for i in 0..27 {
				sp.to(tower(
					1.32 * side,
					start + 0.18 * (i + 1) as f32,
					(-4.68 + i as f32 * 0.36) * side,
				));
			}
			sp.to(tower(1.32 * side, start + 4.86, 5.88 * side));
		}
		sp.to(tower(1.32, ABOVE, -5.88));
		sp.to(tower(1.32, ABOVE, 4.48));
		sp.to(tower(1.32, ABOVE, -5.88));
		sp.to(tower(0., ABOVE, -5.88));
		sp.to(polar(a, 9.4, ABOVE));

		let mut low = route(8.54 * s, 0., 67.);
		for i in 0..28 {
			low.to(v(8.54 * s, -0.18 * i as f32, 65.9 - 0.36 * i as f32));
		}
		let y = lower::FLOOR;
		for (x, z) in
			[(8.54, 54.), (0., 54.), (0., 20.), (0., 18.), (5., 18.), (5., 15.6), (20., 15.6)]
		{
			low.to(v(x * s, y, z));
		}
		for i in 0..28 {
			low.to(v(20. * s, y + 0.18 * i as f32, 12.9 - 0.36 * i as f32));
		}
		low.to(p(20., 0.));
		if matches!(plan.hall, Repository | Garden | Assembly) {
			let x = if plan.hall == Assembly { 9.11 } else { 4.32 };
			let mut levels = route(s * x, 0., 3.1);
			let n = if plan.hall == Assembly { 12 } else { 24 };
			let t = |i| {
				if i >= 12 && plan.hall == Garden {
					2.08 + 0.36 * i as f32
				} else {
					0.36 * i as f32
				}
			};
			for i in 0..n {
				if i == 12 && plan.hall == Garden {
					levels.to(v(s * x, 2.16, -2.96));
					levels.to(v(0., 2.16, -2.96));
					levels.to(v(s * x, 2.16, -2.96));
				}
				levels.to(v(
					s * x,
					0.18 * (i + 1) as f32,
					2.22 - t(i) - if plan.hall == Assembly { 3.72 } else { 0. },
				));
			}
			match plan.hall {
				Repository => {
					levels.to(v(s * x, 4.32, -7.49));
					levels.to(v(0., 4.32, -7.49));
				}
				Garden => {
					levels.to(v(s * x, 4.32, -9.23));
					levels.to(v(s * x, 4.32, -8.85));
					levels.to(v(0., 4.32, -8.85));
				}
				Assembly => {
					levels.to(v(s * x, 2.16, -7.6));
					let mut exit = route(0., -2.16, -8.56);
					for i in 0..12 {
						exit.to(v(s * (1.36 + i as f32 * 0.36), -2.16 + 0.18 * i as f32, -8.56));
					}
					exit.to(p(7.67, -8.56));
					exit.to(p(7.67, 0.));
				}
				_ => unreachable!(),
			}
		}
	}
	count
}

#[test]
fn eclipse_routes() {
	for seed in [73, 0, 114, 4, 6, 1, 17, u32::MAX] {
		routes(seed, true);
	}
}
#[test]
#[ignore = "All five Eclipse halls, towers and undercrofts across 512 sites"]
fn eclipse_corpus() {
	let mut counts = [0; 5];
	let strides = std::env::var_os("MAYBRAID_ECLIPSE_STRIDES").is_some();
	let mut bounds = (usize::MAX, 0);
	for seed in 0..512 {
		let n = routes(seed, strides);
		counts[EclipsePlan::new(seed).hall as usize] += 1;
		bounds = (bounds.0.min(n), bounds.1.max(n));
	}
	assert!(counts.iter().all(|&n| n > 0));
	eprintln!("512 sites, {:?}, shell {:?}", counts, bounds);
}
