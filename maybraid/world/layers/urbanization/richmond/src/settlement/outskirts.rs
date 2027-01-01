//! Sparse groups placed on the unmodified ground. Rejected buildings leave
//! a gap, and none of these sites contributes a terrain modulation.
use super::*;
use procedural_common::SeededHash;
use urbanization_developments::quarters::{Outbuilding, Outlying};

pub(crate) struct Site {
	pub member: usize,
	pub clearing: Rect,
	pub plot: Outlying,
}

impl<G: RichmondGround> Settlement<G> {
	pub(super) fn fit_outskirts(&self, ground: &mut impl SiteGround) -> Vec<Site> {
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
				let start = dir * if end { 42. } else { 49. } + tangent * drift;
				// Start the search outside the developed footprint. Step past
				// an intervening green, garden wall or perimeter easing skirt.
				let mut edge = start;
				for k in 0..=24 {
					let p = start + dir * (k as f32 * 4.);
					let pos = world(p);
					if pads.classification_at(pos.x, pos.y).is_some() {
						edge = p;
					}
				}
				let base = edge + dir * (13. + h.unit(46) * 9.);
				let mut candidate = |local: Vec2, kind: Outbuilding, yaw: f32, salt: u32| {
					let center = world(local);
					let radius = kind.radius();
					let clearing = Rect::from_center_size(center, Vec2::splat(2. * radius));
					if !clearing.min.cmpge(Vec3::from(owner.min).xz()).all()
						|| !clearing.max.cmple(Vec3::from(owner.max).xz()).all()
						|| sites.iter().any(|s| {
							s.clearing.min.cmplt(clearing.max).all()
								&& clearing.min.cmplt(s.clearing.max).all()
						}) {
						return;
					}
					// This envelope is only a hydro query, never a foundation.
					let probe = PadPlan::building_skirt(
						center,
						Vec2::splat(radius),
						0.,
						high,
						PadParams { berm: 0., ease: 0., round: 0. },
					);
					if ground.hydro_overlaps(&probe) {
						return;
					}
					let mut low = f32::INFINITY;
					let mut top = f32::NEG_INFINITY;
					for x in -2..=2 {
						for z in -2..=2 {
							let p = center + Vec2::new(x as f32, z as f32) * (radius * 0.5);
							if pads.classification_at(p.x, p.y).is_some() {
								return;
							}
							let Some(y) = ground.height_at(p.x, p.y) else { return };
							low = low.min(y);
							top = top.max(y);
						}
					}
					let Some(y) = ground.height_at(center.x, center.y) else { return };
					if top - low > kind.relief() {
						return;
					}
					let floor = if kind == Outbuilding::Tree { y - 0.23 } else { top + 0.04 };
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
				// An orchard trails away from the work yard. Each trunk
				// samples its own elevation instead of inheriting a terrace.
				for tree in 0..9 {
					let k = tree * 3 + 140;
					let spread = 6. + tree as f32 * 3.2;
					let p = base + dir * (h.unit(k) * spread + 1.)
						- tangent * side * (11. + h.unit(k + 1) * 19.);
					candidate(p, Outbuilding::Tree, 0., k);
				}
			}
		}
		sites
	}
}
