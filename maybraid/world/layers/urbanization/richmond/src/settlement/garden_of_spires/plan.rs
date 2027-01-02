//! Choose the centers of the city from the lie of the land. The fringe is
//! budgeted first, so no center can crowd out its own countryside.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layout {
	/// One concentrated crown of spires over a dense downtown.
	Crown,
	/// Several temple hills separated by inhabited garden valleys.
	Hills,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Charge {
	Principal,
	Temple,
	/// A satellite quarter of the crown.
	Annex,
	Pilgrims,
	Gardens,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Seat {
	pub at: Vec2,
	pub yaw: f32,
	pub charge: Charge,
	pub half: Vec2,
	/// Reach of the surrounding fabric.
	pub reach: f32,
}

pub(super) struct Plan {
	pub seed: u32,
	pub layout: Layout,
	pub seats: Vec<Seat>,
	/// Pairs of seats joined by roads.
	pub links: Vec<(usize, usize)>,
	/// Outline of the built city, as radii around the reservation center.
	pub outline: [f32; 16],
}

/// Depth kept for orchards and open country inside the reservation.
pub(super) const FRINGE: f32 = 170.;

impl Layout {
	pub fn of(seed: u32) -> Self {
		if seed.is_multiple_of(2) {
			Self::Crown
		} else {
			Self::Hills
		}
	}
}

struct Survey {
	n: usize,
	step: f32,
	h: Vec<f32>,
	wet: Vec<bool>,
}

impl Survey {
	fn new(ground: &mut impl SiteGround) -> Self {
		let (n, step) = (41, 48.);
		let mut h = Vec::with_capacity(n * n);
		let mut wet = Vec::with_capacity(n * n);
		for j in 0..n {
			for i in 0..n {
				let p = center() + Vec2::new(i as f32 - 20., j as f32 - 20.) * step;
				h.push(ground.height_at(p.x, p.y).unwrap_or(f32::NAN));
				wet.push(ground.hydro_overlaps(&PadPlan::building_skirt(
					p,
					Vec2::splat(step / 2.),
					0.,
					0.,
					TIGHT,
				)));
			}
		}
		Self { n, step, h, wet }
	}
	/// Mean height and relief around `p`, or `None` over water or cliffs.
	fn around(&self, p: Vec2, r: f32) -> Option<(f32, f32)> {
		let (mut lo, mut hi, mut sum, mut k) = (f32::INFINITY, f32::NEG_INFINITY, 0., 0.);
		let c = (p - center()) / self.step + Vec2::splat(20.);
		let m = (r / self.step).ceil() as i32;
		for j in -m..=m {
			for i in -m..=m {
				let (x, z) = (c.x.round() as i32 + i, c.y.round() as i32 + j);
				if x < 0 || z < 0 || x >= self.n as i32 || z >= self.n as i32 {
					return None;
				}
				let id = z as usize * self.n + x as usize;
				let y = self.h[id];
				if self.wet[id] || !y.is_finite() {
					return None;
				}
				lo = lo.min(y);
				hi = hi.max(y);
				sum += y;
				k += 1.;
			}
		}
		Some((sum / k, hi - lo))
	}
}

impl Plan {
	pub fn new(seed: u32, ground: &mut impl SiteGround) -> Option<Self> {
		let h = SeededHash::new(seed.wrapping_mul(747_796_405).wrapping_add(28));
		let layout = Layout::of(seed);
		let survey = Survey::new(ground);
		let mut outline = [0.; 16];
		let phase = h.unit(1) * TAU;
		for (i, r) in outline.iter_mut().enumerate() {
			let a = i as f32 / 16. * TAU;
			let d = Vec2::from_angle(a);
			let mut reach: f32 =
				980. - FRINGE - 40. + 60. * (a * 2. + phase).sin() + 40. * h.unit(10 + i as u32);
			// Pull the outline in from water and steep ground.
			let base = survey.around(center(), 50.).map_or(0., |s| s.0);
			let mut t = 200.;
			while t < reach + FRINGE {
				match survey.around(center() + d * t, 30.) {
					Some((y, rel)) if rel < 30. && (y - base).abs() < 110. => t += 40.,
					_ => break,
				}
			}
			reach = reach.min(t - FRINGE * 0.6).max(260.);
			*r = reach;
		}
		let mut plan = Self { seed, layout, seats: vec![], links: vec![], outline };

		let score = |p: Vec2, r: f32, lift: f32| -> Option<f32> {
			let (y, rel) = survey.around(p, r)?;
			let (wide, _) = survey.around(p, r * 2.).unwrap_or((y, 0.));
			(rel < r * 0.16).then_some(lift * (y - wide) - rel * 0.8)
		};
		let best = |plan: &Self,
		            want: Vec2,
		            spread: f32,
		            r: f32,
		            lift: f32,
		            gap: f32,
		            k: u32|
		 -> Option<Vec2> {
			let mut pick: Option<(f32, Vec2)> = None;
			for i in 0..40 {
				let a = h.unit(k + i * 2) * TAU;
				let d = h.unit(k + i * 2 + 1).sqrt() * spread;
				let p = want + Vec2::from_angle(a) * d;
				if (p - center()).length() + r > plan.limit(p - center()) + 60. {
					continue;
				}
				if plan.seats.iter().any(|s| s.at.distance(p) < gap + s.half.max_element()) {
					continue;
				}
				let Some(s) = score(p, r, lift) else { continue };
				let s = s - d * 0.02;
				if pick.is_none_or(|b| s > b.0) {
					pick = Some((s, p));
				}
			}
			pick.map(|b| b.1)
		};
		// Face each ward downhill so its back receives the aqueduct.
		let facing = |p: Vec2, k: u32| -> f32 {
			let mut low = (f32::INFINITY, Vec2::Y);
			for i in 0..16 {
				let d = Vec2::from_angle(i as f32 / 16. * TAU);
				let y = survey.around(p + d * 150., 30.).map_or(f32::INFINITY, |s| s.0);
				if y < low.0 {
					low = (y, d);
				}
			}
			yaw_to(low.1) + (h.unit(k) - 0.5) * 0.7
		};

		let spin = h.unit(2) * TAU;
		match layout {
			Layout::Crown => {
				let half = ward::extent(Charge::Principal, true);
				let want = center() + Vec2::from_angle(spin) * 60.;
				let at = best(&plan, want, 160., 120., 0.3, 0., 100).unwrap_or(center());
				let yaw = facing(at, 3);
				plan.seats.push(Seat { at, yaw, charge: Charge::Principal, half, reach: 520. });
				// Annexes cluster around the core, each turned off its axis.
				// The northern side stays open for the aqueduct.
				let ah = ward::extent(Charge::Annex, false);
				let skew = if h.unit(7) < 0.5 { 1. } else { -1. };
				for (i, (ox, oz, tw)) in
					[(-1., 0.25, 0.35), (1., 0.35, -0.3), (0.15, 1., 0.45)].into_iter().enumerate()
				{
					let k = 70 + i as u32 * 5;
					let tw = tw * skew + (h.unit(k) - 0.5) * 0.3;
					let gap = 30. + 12. * h.unit(k + 1);
					let local = if oz >= 1. {
						Vec2::new(
							ox * half.x * skew + (h.unit(k + 2) - 0.5) * 60.,
							half.y + ah.y + gap + 22.,
						)
					} else {
						Vec2::new(
							ox * (half.x + ah.x + gap + 22.),
							oz * half.y + (h.unit(k + 2) - 0.5) * 40.,
						)
					};
					let p = at + turn(yaw, local);
					if survey.around(p, 70.).is_some_and(|s| s.1 < 16.) {
						plan.seats.push(Seat {
							at: p,
							yaw: yaw + tw,
							charge: Charge::Annex,
							half: ah,
							reach: 260.,
						});
						plan.links.push((0, plan.seats.len() - 1));
					}
				}
				let charges = [Charge::Pilgrims, Charge::Gardens, Charge::Temple];
				let count = 2 + usize::from(h.unit(4) < 0.6);
				for (i, &charge) in charges.iter().take(count).enumerate() {
					let half = ward::extent(charge, false);
					for tries in 0..4 {
						let a = spin
							+ 1. + (i as f32 + tries as f32 * 0.37) * TAU / count as f32
							+ h.unit(20 + i as u32) * 0.6;
						let want = at + Vec2::from_angle(a) * (500. + 60. * h.unit(30 + i as u32));
						if let Some(p) = best(
							&plan,
							want,
							130.,
							70.,
							0.5,
							110.,
							300 + i as u32 * 400 + tries * 90,
						) {
							let near = (0..plan.seats.len())
								.min_by(|&x, &y| {
									plan.seats[x]
										.at
										.distance(p)
										.total_cmp(&plan.seats[y].at.distance(p))
								})
								.unwrap_or(0);
							plan.seats.push(Seat {
								at: p,
								yaw: facing(p, 40 + i as u32),
								charge,
								half,
								reach: 260.,
							});
							plan.links.push((near, plan.seats.len() - 1));
							break;
						}
					}
				}
			}
			Layout::Hills => {
				let count = 3 + usize::from(h.unit(5) < 0.5);
				for i in 0..count {
					let charge = if i == 0 { Charge::Principal } else { Charge::Temple };
					let half = ward::extent(charge, false);
					let mut found = None;
					for tries in 0..6 {
						let a = spin + (i as f32 + tries as f32 * 0.21) * TAU / count as f32;
						let want =
							center() + Vec2::from_angle(a) * (330. + 90. * h.unit(50 + i as u32));
						found = best(
							&plan,
							want,
							150.,
							80.,
							1.5,
							260.,
							2000 + i as u32 * 600 + tries * 90,
						);
						if found.is_some() {
							break;
						}
					}
					if let Some(p) = found {
						let reach = if i == 0 { 340. } else { 290. };
						plan.seats.push(Seat {
							at: p,
							yaw: facing(p, 60 + i as u32),
							charge,
							half,
							reach,
						});
					}
				}
				if plan.seats.is_empty() {
					return None;
				}
				// A ring of valley roads, with one crossing on some seeds.
				let n = plan.seats.len();
				for i in 0..n {
					if n > 1 && !(n == 2 && i == 1) {
						plan.links.push((i, (i + 1) % n));
					}
				}
				if n == 4 && h.unit(6) < 0.5 {
					plan.links.push((0, 2));
				}
			}
		}
		Some(plan)
	}

	/// Distance from the reservation center to the built edge.
	pub fn limit(&self, d: Vec2) -> f32 {
		let a = d.y.atan2(d.x).rem_euclid(TAU) / TAU * 16.;
		let i = a.floor() as usize % 16;
		let t = a.fract();
		self.outline[i] * (1. - t) + self.outline[(i + 1) % 16] * t
	}

	/// 1 at a center, falling to 0 at the edge of its fabric.
	pub fn density(&self, p: Vec2) -> (f32, Charge) {
		let mut best = (f32::NEG_INFINITY, Charge::Gardens);
		for s in &self.seats {
			let d = 1. - p.distance(s.at) / s.reach;
			if d > best.0 {
				best = (d, s.charge);
			}
		}
		let edge = (self.limit(p - center()) - (p - center()).length()) / 120.;
		(best.0.min(edge), best.1)
	}
}
