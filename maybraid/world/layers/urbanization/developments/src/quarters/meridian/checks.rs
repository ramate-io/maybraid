use super::*;

// Index even the furnishings. A route tested against an unfurnished shell
// alone could put a table through a doorway when the page becomes resident.
struct Survey {
	parts: Vec<Instance>,
	bins: Vec<Vec<usize>>,
}
const R: f32 = 0.34;
impl Survey {
	fn cell(d: f32) -> usize {
		((d + 100.) / 4.).clamp(0., 49.) as usize
	}
	fn new(parts: Vec<Instance>) -> Self {
		let mut bins = vec![Vec::new(); 2500];
		for (i, p) in parts.iter().enumerate() {
			let s = p.scale;
			let half = match p.form {
				Form::Block | Form::Palm(PalmSkin::Cushion) => s * 0.5,
				Form::Batter(_) => s * 0.52,
				Form::Arc { .. } => s * v(1., 1., 0.5),
				Form::Frustum(top) => s * v(1., 0.5, 1.) * (top as f32 / 1000.).max(1.),
				Form::Ellipsoid => s,
				Form::Ware(_) => s,
				_ => continue,
			};
			let extent = (p.rotation * Vec3::X).abs() * half.x
				+ (p.rotation * Vec3::Y).abs() * half.y
				+ (p.rotation * Vec3::Z).abs() * half.z
				+ Vec3::splat(R);
			let (lo, hi) = (p.center - extent, p.center + extent);
			for ix in Self::cell(lo.x)..=Self::cell(hi.x) {
				for iz in Self::cell(lo.z)..=Self::cell(hi.z) {
					bins[ix + 50 * iz].push(i);
				}
			}
		}
		Self { parts, bins }
	}
	fn probe(&self, at: Vec3) {
		let mut supported = false;
		for &i in &self.bins[Self::cell(at.x) + 50 * Self::cell(at.z)] {
			let p = &self.parts[i];
			let d = p.rotation.inverse() * (at - p.center);
			let s = p.scale;
			let up = p.rotation.inverse() * Vec3::Y;
			let half = match p.form {
				Form::Arc { degrees, inner } => {
					// Horizontal garden terraces have their height along
					// local Z. Test the walker's full height against each rim.
					if up.z.abs() > 0.999 {
						let floor = -d.z * up.z;
						let radius = d.truncate().length();
						supported |= (floor + s.z * 0.5).abs() < 0.004
							&& radius >= s.x * inner as f32 * 0.01
							&& radius <= s.x && d.x.atan2(d.y).abs()
							<= (degrees as f32 * 0.5).to_radians();
						if floor + s.z * 0.5 >= 0.201 && floor - s.z * 0.5 <= 1.81 {
							let r = d.truncate().length();
							assert!(
								r < s.x * inner as f32 * 0.01 - R
									|| r > s.x + R || d.x.atan2(d.y).abs()
									> (degrees as f32 * 0.5).to_radians() + (R / r).asin(),
								"{at:?} hits terrace {p:?}"
							);
						}
						continue;
					}
					// Test vertical arch sectors in their own plane. A box
					// around the vault would falsely block the whole nave.
					if d.z.abs() > s.z * 0.5 + R {
						continue;
					}
					for rise in [0.24, 0.72, 1.2, 1.81] {
						let h = (d + up * rise) / s;
						let r = h.truncate().length();
						let angle = h.x.atan2(h.y).abs();
						assert!(
							r < inner as f32 * 0.01 - R / s.x
								|| r > 1. + R / s.x || angle
								> (degrees as f32 * 0.5).to_radians() + R / s.y,
							"{at:?} under {p:?}"
						);
					}
					continue;
				}
				Form::Block => {
					if up.y > 0.99999
						&& d.x.abs() < s.x * 0.5 + 0.002
						&& d.z.abs() < s.z * 0.5 + 0.002
						&& (d.y - s.y * 0.5).abs() < 0.004
					{
						supported = true;
					}
					s * 0.5
				}
				Form::Frustum(1000) if up.y > 0.99999 => {
					let r = d.x.hypot(d.z);
					if r > s.x + R {
						continue;
					}
					supported |= r <= s.x && (d.y - s.y * 0.5).abs() < 0.004;
					s * v(1., 0.5, 1.)
				}
				Form::Frustum(t) => s * v(1., 0.5, 1.) * (t as f32 / 1000.).max(1.),
				Form::Ellipsoid | Form::Ware(_) => s,
				_ => s * 0.5,
			};
			let (mut lo, mut hi) = (0.201_f32, 1.81_f32);
			for k in 0..3 {
				let r = half[k] + R * (1. - up[k] * up[k]).max(0.).sqrt();
				if up[k].abs() < 0.00001 {
					if d[k].abs() > r {
						hi = 0.;
						break;
					}
				} else {
					let mid = -d[k] / up[k];
					let spread = r / up[k].abs();
					lo = lo.max(mid - spread);
					hi = hi.min(mid + spread);
				}
			}
			assert!(lo > hi, "{at:?} hits {p:?}");
		}
		assert!(supported, "no support at {at:?}");
	}
	fn line(&self, a: Vec3, b: Vec3) {
		let n = (a.distance(b) / 0.41).ceil().max(1.);
		for j in 0..=n as usize {
			self.probe(a.lerp(b, j as f32 / n));
		}
	}
}

fn routes(seed: u32, vault: MeridianVault) {
	let mut q = Quarter::meridian(seed, vault);
	let plan = *q.ports.as_deref().unwrap();
	let bays = plan.bays();
	let base = q.parts.len();
	let dx = plan.offset();
	let dz = plan.extension();
	let mut counts = Vec::new();
	for id in plan.rooms() {
		let floor = plan.detail(id);
		let lamp = floor.lamps[0].at;
		let loaded = plan.select(lamp, &[]);
		assert!(loaded.contains(&id) && loaded.len() <= MeridianPlan::LIMIT);
		assert_eq!(loaded, plan.select(lamp, &loaded));
		counts.push(floor.parts.len());
		q.parts.extend(floor.parts);
	}
	assert_eq!(
		counts.len(),
		match vault {
			MeridianVault::Marble => 20,
			MeridianVault::Ochre => 16,
			MeridianVault::Long => 28,
		}
	);
	counts.sort_unstable();
	let bound = base + counts.iter().rev().take(MeridianPlan::LIMIT).sum::<usize>();
	assert!(
		bound * size_of::<Instance>() < 384 * 1024,
		"{bound} instances, {} bytes",
		bound * size_of::<Instance>()
	);
	let survey = Survey::new(q.parts);
	let at = |x, y, z| v(x, y + DECK, z);
	let [a, b, c] = plan.crossings();
	if vault == MeridianVault::Marble {
		let hull = q.views.iter().find(|v| v.name == "meridian-hull").unwrap();
		assert!(hull.eye.x.abs() + R < 63.2);
		for side in [-1., 1.] {
			let pos = |x, y, z| at(x * side, y, z);
			survey.line(pos(26.4, GALLERY, a), pos(26.4, GALLERY, -7.47));
			for f in 0..marble::FLIGHTS {
				for k in 0..marble::TREADS {
					let p = marble::stair(side, f, k as f32 + 0.5);
					survey.probe(p + Vec3::Y * (DECK + marble::RISE * 0.5));
				}
				let end = marble::stair(side, f, marble::TREADS as f32);
				let z = if f % 2 == 0 { -16.6 } else { -5. };
				let edge = if f % 2 == 0 { -15.84 } else { -7.47 };
				for x in [26.4, 30.5] {
					if f + 1 == marble::FLIGHTS && x == 26.4 {
						continue;
					}
					survey.line(pos(x, end.y, edge), pos(x, end.y, z));
				}
				survey.line(pos(26.4, end.y, z), pos(30.5, end.y, z));
			}
			let high = |x, z| pos(x, marble::LEVEL, z);
			survey.line(high(30.5, -5.), high(38.6, -5.));
			survey.line(high(38.6, 5.), high(38.6, -46.));
			for z in [4., -44.] {
				survey.line(high(38.6, z), high(57., z));
				for x in [44., 55.2] {
					survey.line(high(x, z), high(x, if z > 0. { 1.1 } else { -41.1 }));
				}
				survey.line(high(48.48, z), high(48.48, if z > 0. { 6.6 } else { -46.6 }));
			}
		}
	}
	assert!(q.trees.iter().all(|p| p.z > 8.));
	assert_eq!(q.trees.iter().filter(|p| p.z > 32.).count(), 12);
	let court = |x, y, z| at(park::X + x, y, park::Z + z);
	survey.line(at(0., 0., park::Z), court(-15.45, 0., 0.));
	survey.line(at(park::X, 0., 28.), court(0., 0., -14.75));
	for side in [-1., 1.] {
		for i in 0..18 {
			survey.probe(court(
				0.,
				park::LOW + 0.18 * (i + 1) as f32,
				side * (5. + (i as f32 + 0.5) * 1.6 / 3.),
			));
		}
		survey.line(court(0., park::LOW, 3.94 * side), court(0., park::LOW, 4.83 * side));
		survey.line(court(0., 0., 14.65 * side), court(0., 0., 15.5 * side));
		let lane = if plan.is_long() { 17. } else { 5. };
		survey.line(at(side * lane, 0., a), at(side * lane, 0., c));
	}
	for j in 0..256 {
		let angle = TAU * j as f32 / 256.;
		survey.probe(court(15.45 * angle.sin(), 0., 15.45 * angle.cos()));
		survey.probe(court(3.94 * angle.sin(), park::LOW, 3.94 * angle.cos()));
	}
	if plan.is_long() {
		for side in [-1., 1.] {
			survey.line(at(5. * side, 0., 15.), at(42. * side, 0., 15.));
			survey.line(at(42. * side, 0., 15.), at(42. * side, 0., c));
		}
		survey.line(at(-10., 0., b), at(-10., 0., c));
		// Leave the centre line in each wing to reach both tables.
		for z in plan.crossings() {
			for x in [-54., 54.] {
				for y in [0., GALLERY] {
					for sign in [-1., 1.] {
						survey.line(at(x, y, z), at(x, y, z + sign * 1.84));
						survey.line(at(x - 4., y, z + sign * 1.84), at(x + 4., y, z + sign * 1.84));
						for end in [-4.3, 4.3] {
							survey.line(at(x + end, y, z), at(x + end, y, z + sign * 4.37));
						}
					}
				}
			}
		}
	}
	survey.line(at(0., 0., 63.), at(0., 0., -52. - dz));
	for j in 0..30 {
		survey.probe(at(0., -0.18 * j as f32, 63.175 + 0.35 * j as f32));
	}
	for s in [-1., 1.] {
		survey.line(at(0., 0., 28.), at((45.6 + dx) * s, 0., 28.));
		survey.line(at((25. + dx) * s, 0., 28.), at((25. + dx) * s, 0., 10.97));
		for y in [0., GALLERY] {
			let path = |x, z| at((x + dx) * s, y, z);
			survey.line(path(25., 11.), path(25., 24.4));
			survey.line(path(25., 11.), path(35.62, 11.));
			survey.line(path(35.62, 28.), path(35.62, -46. - dz));
			survey.line(path(45.62, 28.), path(45.62, -46. - dz));
			for z in plan.crossings() {
				survey.line(path(if y == 0. { -dx } else { 17.9 }, z), path(35.62, z));
			}
		}
		survey.line(at((17.9 + dx) * s, GALLERY, -46. - dz), at((17.9 + dx) * s, GALLERY, 11.));
		survey.line(at((17.9 + dx) * s, GALLERY, 11.), at((25. + dx) * s, GALLERY, 11.));
	}
	for b in bays {
		let pos = |x, y, z| b.at() + v(x * b.side, y + DECK, z * b.side);
		for y in [0., GALLERY] {
			survey.line(pos(1.61, y, -8.), pos(1.61, y, 8.));
			survey.line(pos(1.61, y, 0.), pos(4.62, y, 0.));
			for z in [-8., 8.] {
				survey.line(pos(-5.38, y, z), pos(4.62, y, z));
			}
		}
		survey.line(pos(-3., 0., -8. * b.turn), pos(-3., 0., -6.03 * b.turn));
		for i in 1..=28 {
			survey.probe(pos(-3., 0.18 * i as f32, (-6. + (i as f32 - 0.5) * 0.34) * b.turn));
		}
		survey.line(pos(-3., GALLERY, 3.59 * b.turn), pos(-3., GALLERY, 8. * b.turn));
		let pit = |x, y, z| pos(x, y, z + b.shift);
		survey.line(pos(4.62, 0., -b.half + 0.82), pos(15.9, 0., -b.half + 0.82));
		survey.line(pos(15.9, 0., -b.half + 0.82), pit(15.9, 0., -9.02));
		for i in 1..=18 {
			survey.probe(pit(15.9, -0.18 * i as f32, -9. + (i as f32 - 0.5) * 0.34));
		}
		survey.line(pit(15.9, -3.24, -2.84), pit(15.9, -3.24, -2.));
		survey.line(pit(15.9, -3.24, -2.), pit(12.5, -3.24, -2.));
		survey.line(pit(12.5, -3.24, -8.), pit(12.5, -3.24, 8.));
		if b.ship.is_some() {
			survey.line(pit(4.62, 0., -2.), pit(5.71, 0., -2.));
			for i in 1..=8 {
				survey.probe(pit(5.72 + (i as f32 - 0.5) * 0.34, 0.18 * i as f32, -2.));
			}
			survey.line(pit(8.48, 1.44, -2.), pit(9.83, 1.44, -2.));
		}
	}
}

#[test]
fn meridian_routes() {
	assert_eq!(size_of::<MeridianPlan>(), 8);
	assert_eq!(size_of::<PortRoom>(), 1);
	for seed in [0, 17, 73, 114, u32::MAX] {
		routes(seed, MeridianVault::Long);
		routes(seed, MeridianVault::Marble);
	}
}

#[test]
fn meridian_vaults_share_the_port() {
	for seed in [0, 73, 114] {
		let long = Quarter::generate(QuarterKind::Meridian, seed);
		let marble = Quarter::meridian(seed, MeridianVault::Marble);
		let ochre = Quarter::meridian(seed, MeridianVault::Ochre);
		assert_eq!(
			marble.ports.as_ref().unwrap().canopies().collect::<Vec<_>>(),
			ochre.ports.as_ref().unwrap().canopies().collect::<Vec<_>>()
		);
		assert_eq!(marble.trees, ochre.trees);
		let arch = |q: &Quarter| {
			q.parts
				.iter()
				.filter(|p| matches!(p.form, Form::Arc { .. }))
				.map(|p| p.center.y + p.scale.y - DECK)
				.fold(0., f32::max)
		};
		assert_eq!(arch(&ochre), 58.);
		assert_eq!(arch(&marble), 114.);
		assert_eq!(arch(&long), 108.);
		assert_eq!(long.ports.as_ref().unwrap().rooms().count(), 28);
		let ribs = long
			.parts
			.iter()
			.filter(|p| matches!(p.form, Form::Arc { inner: 80 | 82, .. }) && p.scale.x > 58.)
			.collect::<Vec<_>>();
		assert_eq!(ribs.len(), 19);
		assert_eq!(ribs.first().unwrap().center.z - ribs.last().unwrap().center.z + 5., 95.);
		routes(seed, MeridianVault::Ochre);
	}
}

#[test]
#[ignore = "all Meridian crossings, berths, stairs and furnished rooms"]
fn meridian_corpus() {
	let mut variants = std::collections::BTreeSet::new();
	for seed in 0..512 {
		let plan = MeridianPlan::new(seed, MeridianVault::Long);
		let bays = plan.bays();
		assert_eq!(bays.iter().filter(|b| b.ship.is_some()).count(), 4);
		variants.insert(bays.map(|b| (b.turn > 0., b.ship.map(|c| c as u8))));
		routes(seed, MeridianVault::Long);
	}
	eprintln!(
		"Meridian 512 seeds, {} stair and vessel layouts, 14336 furnished floors",
		variants.len()
	);
	assert!(variants.len() > 400);
}

#[test]
#[ignore = "the two shorter Meridian variants"]
fn meridian_short_corpus() {
	for seed in 0..512 {
		routes(seed, MeridianVault::Marble);
		routes(seed, MeridianVault::Ochre);
	}
}
