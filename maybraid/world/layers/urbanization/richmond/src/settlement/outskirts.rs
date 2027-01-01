//! Buildings sit on raw ground. Trees can also grow on an open market’s
//! existing banks. None of these sites contributes a terrain modulation.
use super::*;
use crate::pad::PadStage;
use procedural_common::SeededHash;
use urbanization_developments::quarters::{Outbuilding, Outlying};

pub(crate) struct Site {
	pub member: usize,
	pub clearing: Rect,
	pub plot: Outlying,
}

impl<G: RichmondGround> Settlement<G> {
	pub(super) fn fit_outskirts(&self, ground: &mut impl SiteGround) -> Vec<Site> {
		let open = self.market_enclosure() == Some(MarketEnclosure::Open);
		let owner = self.anchor.cell();
		let pads = Self::merge_pads(owner, [self]);
		let mut sites: Vec<Site> = Vec::new();
		for (member, dev) in self.members().enumerate() {
			let RichmondDevelopment::Quarter { plan, .. } = dev else { continue };
			if !matches!(plan.kind, QuarterKind::Bourse | QuarterKind::IronHall) {
				continue;
			}
			let axis = StreetAxis::from_yaw(plan.yaw);
			let offset = plan.center - cell_center_xz(owner);
			let world = |u: Vec2| plan.center + axis.turn(u);
			let high = plan.pad.height;
			for (i, dir) in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().enumerate() {
				let end = i >= 2;
				if end && (member == 0 || offset.dot(axis.turn(dir)) <= 0.) {
					continue;
				}
				let seed = plan.seed.wrapping_add(0x1f71 * (i as u32 + 1));
				let h = SeededHash::new(seed);
				let tangent = dir.perp();
				let side = if h.unit(12) < 0.5 { -1. } else { 1. };
				let drift =
					if end { side * (20. + h.unit(10) * 21.) } else { h.unit(13) * 48. - 24. };
				// Probe each flank separately. A round green can push one group
				// outward while its neighbors tuck against the market lane.
				let edge = |across: f32| {
					let start = dir * if end { 42. } else { 49. } + tangent * across;
					(0..=24)
						.rev()
						.map(|k| start + dir * (k as f32 * 4.))
						.find(|&p| {
							let pos = world(p);
							pads.classification_at(pos.x, pos.y).is_some()
						})
						.unwrap_or(start)
				};
				let base = edge(drift) + dir * (13. + h.unit(46) * 9.);
				let mut candidate = |local: Vec2, kind: Outbuilding, yaw: f32, salt: u32| -> bool {
					let center = world(local);
					let radius = kind.radius();
					let clearing = Rect::from_center_size(center, Vec2::splat(2. * radius));
					if !clearing.min.cmpge(Vec3::from(owner.min).xz()).all()
						|| !clearing.max.cmple(Vec3::from(owner.max).xz()).all()
						|| sites.iter().any(|s| {
							s.clearing.min.cmplt(clearing.max).all()
								&& clearing.min.cmplt(s.clearing.max).all()
						}) {
						return false;
					}
					let Some((floor, yaw)) =
						fit_lot(ground, axis, &pads, clearing, kind, yaw, open)
					else {
						return false;
					};
					sites.push(Site {
						member,
						clearing,
						plot: Outlying {
							at: vec3(local.x, floor - high, local.y),
							yaw,
							kind,
							seed: seed.wrapping_add(salt),
						},
					});
					true
				};
				let facing = dir.x.atan2(dir.y);
				let main = if end {
					Outbuilding::Shelter
				} else if h.unit(20) < 0.68 {
					Outbuilding::Cottage
				} else {
					Outbuilding::Barn
				};
				candidate(base, main, facing + h.unit(33) * 0.94 - 0.47, 0);
				if end || h.unit(31) > 0.24 {
					candidate(
						base + tangent * side * 17. + dir * (4. + 9. * h.unit(96)),
						if end { Outbuilding::Cottage } else { Outbuilding::Shelter },
						facing + side * 1.14,
						1,
					);
				}
				if !end && h.unit(41) < 0.72 {
					candidate(
						base + dir * (26. + h.unit(38) * 12.) - tangent * side * 12.,
						Outbuilding::Barn,
						facing - 0.7 * side,
						2,
					);
				}
				if open {
					// Gather homes around small yards. Try a second cluster on
					// broad flanks, leaving gaps between different groups.
					let first = if end {
						-side
					} else if drift >= 0. {
						-1.
					} else {
						1.
					};
					for pocket in 0..2 {
						let k = 300 + 100 * pocket;
						if pocket == 1 && (end || h.unit(k) < 0.31) {
							break;
						}
						let hand = if pocket == 0 { first } else { -first };
						let across = hand * (20. + 19. * h.unit(k + 1));
						let yard = edge(across) + dir * (19. + 11. * h.unit(k + 2));
						let angle = facing + (h.unit(k + 3) - 0.5) * 0.94;
						open_yard(yard, angle, h, k, |p, kind, yaw, salt| {
							// Keep the main street's continuation open.
							(!end || p.dot(tangent).abs() > 6. + kind.radius())
								&& candidate(p, kind, yaw, salt)
						});
					}
				}
				// An orchard trails away from the work yard. Each trunk
				// samples its own elevation instead of inheriting a terrace.
				for tree in 0..9 {
					let k = tree * 3 + 140;
					let spread = 6. + tree as f32 * 3.2;
					let p = base + dir * (h.unit(k) * spread + 1.)
						- tangent * side * (11. + h.unit(k + 1) * 19.);
					candidate(p, Outbuilding::Tree, 0., k);
				}
				if open {
					// Plant in groups partway down the bank. Use more of the
					// frontage at a street end but leave the approach clear.
					let span = if end { 70. } else { 40. };
					for n in 0..5 {
						let k = 600 + n * 24;
						if h.unit(k) < 0.19 {
							continue;
						}
						let mid = span * ((n as f32 + h.unit(k + 1)) * 0.4 - 1.);
						for j in 0..4 {
							let salt = k + 2 + j * 3;
							let across = mid + h.unit(salt) * 21. - 10.5;
							if end && across.abs() < 10. {
								continue;
							}
							let at = edge(across) - dir * (h.unit(salt + 1) * 8.);
							let p = world(at);
							if pads.classification_at(p.x, p.y) == Some(PadStage::Ease) {
								candidate(at, Outbuilding::Tree, 0., salt);
							}
						}
					}
				}
			}
		}
		sites
	}
}

fn fit_lot(
	ground: &mut impl SiteGround,
	axis: StreetAxis,
	pads: &PadComplex,
	clearing: Rect,
	kind: Outbuilding,
	yaw: f32,
	open: bool,
) -> Option<(f32, f32)> {
	let center = clearing.center();
	let radius = kind.radius();
	let bank = open
		&& kind == Outbuilding::Tree
		&& pads.classification_at(center.x, center.y) == Some(PadStage::Ease);
	let floor = if bank {
		let raw = ground.height_at(center.x, center.y)?;
		pads.modify_elevation(raw, center.x, center.y) - 0.45
	} else {
		let mut low = f32::INFINITY;
		let mut top = f32::NEG_INFINITY;
		for x in -2..=2 {
			for z in -2..=2 {
				let p = center + Vec2::new(x as f32, z as f32) * (radius * 0.5);
				if pads.classification_at(p.x, p.y).is_some() {
					return None;
				}
				let y = ground.height_at(p.x, p.y)?;
				low = low.min(y);
				top = top.max(y);
				if top - low > kind.relief() {
					return None;
				}
			}
		}
		if kind == Outbuilding::Tree {
			ground.height_at(center.x, center.y)? - 0.23
		} else {
			top + 0.04
		}
	};
	// This envelope is only a hydro query, never a foundation.
	let probe = PadPlan::building_skirt(
		center,
		Vec2::splat(radius),
		0.,
		floor,
		PadParams { berm: 0., ease: 0., round: 0. },
	);
	if ground.hydro_overlaps(&probe) {
		return None;
	}
	let yaw = if kind == Outbuilding::HillHouse {
		porch_angle(ground, center, axis, floor, yaw)?
	} else {
		yaw
	};
	Some((floor, yaw))
}

/// Local -Z faces the door. Stay as close to the courtyard bearing as
/// possible while landing both sides of the stair on the high ground.
fn porch_angle(
	ground: &mut impl SiteGround,
	center: Vec2,
	axis: StreetAxis,
	floor: f32,
	preferred: f32,
) -> Option<f32> {
	for turn in [0., 1., -1., 2., -2., 3., -3., 4.] {
		let yaw = preferred + turn * std::f32::consts::FRAC_PI_4;
		let front = -axis.turn(Vec2::new(yaw.sin(), yaw.cos()));
		if [-1.1, 0., 1.1].into_iter().all(|x| {
			let p = center + front * 6.9 + front.perp() * x;
			ground.height_at(p.x, p.y).is_some_and(|h| (0.0..=1.40).contains(&(floor - h)))
		}) {
			return Some(yaw);
		}
	}
	None
}

/// The bare ground between porches serves as a common. No shared floor.
fn open_yard(
	yard: Vec2,
	angle: f32,
	h: SeededHash,
	k: u32,
	mut candidate: impl FnMut(Vec2, Outbuilding, f32, u32) -> bool,
) {
	use std::f32::consts::{FRAC_PI_2, PI, TAU};
	let count = 2 + (h.unit(k + 4) * 2.99) as u32;
	for n in 0..count {
		let salt = k + 5 + n * 12;
		// Face the shared yard. Try nearby positions on the same
		// spoke before dropping a house on unsuitable terrain.
		let yaw = angle + [0., FRAC_PI_2, -FRAC_PI_2, PI][n as usize] + 0.46 * (h.unit(salt) - 0.5);
		let spoke = Vec2::new(yaw.sin(), yaw.cos());
		for step in [0., 6., -4.] {
			let p = yard + spoke * (17. + step + 4. * h.unit(salt + 1));
			if candidate(p, Outbuilding::HillHouse, yaw, salt) {
				break;
			}
		}
	}
	candidate(yard, Outbuilding::Shelter, angle, k + 70);
	for n in 0..5 {
		let salt = k + 72 + 3 * n;
		let a = h.unit(salt) * TAU;
		candidate(
			yard + Vec2::from_angle(a) * (8. + h.unit(salt + 1) * 7.),
			Outbuilding::Tree,
			0.,
			salt,
		);
	}
}
