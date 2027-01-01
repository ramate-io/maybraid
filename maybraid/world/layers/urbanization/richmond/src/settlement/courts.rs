//! Fit one half-block at a time. The local cross streets meet on the seam
//! between two markets. A bad hillside can lose a back row or one corner.
use super::*;
use urbanization_developments::quarters::{MarketCourt, MarketPlot};

pub(crate) struct FittedCourt {
	pub member: usize,
	pub plot: MarketPlot,
	pub pad: DevelopmentPad,
	pub clearing: Rect,
}

impl<G> Settlement<G> {
	pub(super) fn fit_courts(&self, ground: &mut impl SiteGround) -> Vec<FittedCourt> {
		let mut courts = Vec::new();
		let owner = self.anchor.cell();
		for (member, development) in self.members().enumerate() {
			let RichmondDevelopment::Quarter { plan, .. } = development else { continue };
			if !matches!(plan.kind, QuarterKind::Bourse | QuarterKind::IronHall) {
				continue;
			}
			let axis = StreetAxis::from_yaw(plan.yaw);
			let mut best = None;
			for side in [-1., 1.] {
				for end in [-1., 1.] {
					let signs = Vec2::new(side, end);
					// Keep a compact shoulder on the exposed ends. The long inner
					// streets still get first choice of a second row of housing.
					let outside = member != 0
						&& (plan.center - cell_center_xz(owner)).dot(axis.turn(Vec2::Y * end)) > 0.;
					let taper = outside && (side > 0.) == (plan.seed & 1 == 0);
					for deep in [true, false] {
						if deep && taper {
							continue;
						}
						let plot = MarketCourt::new(signs, deep, plan.seed);
						if let Some((pad, clearing)) = fit(plan, owner, plot, ground) {
							courts.push(FittedCourt {
								member,
								plot: MarketPlot::Court(plot),
								pad,
								clearing,
							});
							// Compete for one round green per market using the earthwork
							// needed on this flank. A failed fit never removes a lane.
							let center = plan.center + axis.turn(plot.green_center());
							let radius = MarketCourt::GREEN_RADIUS;
							let params = PadParams { round: radius + 3., ..PadParams::market() };
							if let Some((pad, clearing, cost)) = support(
								owner,
								center,
								Vec2::splat(radius),
								plan.pad.height,
								params,
								ground,
							) {
								if best.as_ref().is_none_or(|(score, _)| cost < *score) {
									best = Some((
										cost,
										FittedCourt {
											member,
											plot: MarketPlot::Green(plot),
											pad,
											clearing,
										},
									));
								}
							}
							break;
						}
					}
				}
			}
			if let Some((_, green)) = best {
				courts.push(green);
			}
		}
		for (index, link) in self.links.iter().enumerate() {
			let [p, a, b, q] = link.path;
			if link.grade.is_none() {
				continue;
			}
			let member = if p.y <= q.y { 0 } else { index + 1 };
			let lower = if member == 0 { self.anchor.as_ref() } else { &link.development };
			let RichmondDevelopment::Quarter { plan, .. } = lower else { continue };
			let axis = StreetAxis::from_yaw(plan.yaw);
			let length = a.xz().distance(b.xz());
			let lots = (length / 12.).floor() as usize;
			for i in 0..lots {
				for side in [-1., 1.] {
					let t = (i as f32 + 0.5) / lots as f32;
					let turn = a.lerp(b, t);
					let center = turn.xz() + axis.turn(Vec2::X * side * 12.7);
					let half = axis.extent(Vec2::new(5.9, 5.1));
					let params = PadParams { berm: 0.5, ease: 3., round: 0.5 };
					let Some((pad, clearing, _)) =
						support(owner, center, half, turn.y, params, ground)
					else {
						continue;
					};
					let off = center - plan.center;
					let local = match axis {
						StreetAxis::NorthSouth => off,
						StreetAxis::EastWest => Vec2::new(-off.y, off.x),
					};
					let porch = vec3(local.x, turn.y - plan.pad.height, local.y);
					let seed = plan
						.seed
						.wrapping_add(3529 * (index * 32 + i * 2 + usize::from(side > 0.)) as u32);
					courts.push(FittedCourt {
						member,
						plot: MarketPlot::Landing { porch, side, seed },
						pad,
						clearing,
					});
				}
			}
		}
		courts
	}
}

fn fit(
	plan: &urbanization_developments::quarters::QuarterSite,
	owner: Aabb3d,
	plot: MarketCourt,
	ground: &mut impl SiteGround,
) -> Option<(DevelopmentPad, Rect)> {
	let axis = StreetAxis::from_yaw(plan.yaw);
	let bounds = plot.bounds();
	let center = plan.center + axis.turn(bounds.center());
	let half = axis.extent(bounds.half_size());
	support(owner, center, half, plan.pad.height, PadParams::market(), ground)
		.map(|(pad, clearing, _)| (pad, clearing))
}

fn support(
	owner: Aabb3d,
	center: Vec2,
	half: Vec2,
	height: f32,
	params: PadParams,
	ground: &mut impl SiteGround,
) -> Option<(DevelopmentPad, Rect, f32)> {
	// A level court shares the existing datum. Keep the entire ease skirt in
	// the original leaf, even on a companion's much smaller reservation.
	let outer = params.influence_half(half);
	if !(center - outer).cmpge(Vec3::from(owner.min).xz()).all()
		|| !(center + outer).cmple(Vec3::from(owner.max).xz()).all()
	{
		return None;
	}
	let pad = PadPlan::building_skirt(center, half, 0., height, params);
	if ground.hydro_overlaps(&pad) {
		return None;
	}
	let mut cost = 0.;
	for u in -4..=4 {
		for v in -4..=4 {
			let mut offset = Vec2::new(u as f32, v as f32) * 0.25;
			if params.round >= half.max_element() {
				// Map concentric squares to rings. Sample the whole curved
				// perimeter without vetoing a green for a ridge in an empty corner.
				offset = offset.normalize_or_zero() * offset.abs().max_element();
			}
			let p = center + half * offset;
			let fill = height - ground.height_at(p.x, p.y)?;
			cost += fill.abs();
			if !(-3.0..=16.0).contains(&fill) {
				return None;
			}
		}
	}
	Some((
		DevelopmentPad::from(&pad),
		Rect::from_center_size(center, 2. * params.flatten_half(half)),
		cost,
	))
}
