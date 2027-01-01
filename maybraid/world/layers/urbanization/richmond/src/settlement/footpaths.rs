//! Translate market lots and through streets into footpath requests.
use super::lanes::FootpathPlan;
use super::*;
use urbanization_developments::quarters::{MarketPlot, Outbuilding};

impl<G: RichmondGround> Settlement<G> {
	pub(super) fn connect_yards(&mut self, pads: &PadComplex, ground: &mut impl SiteGround) {
		if self.market_enclosure() != Some(MarketEnclosure::Open) {
			return;
		}
		let RichmondDevelopment::Quarter { plan, cell, .. } = self.anchor.as_ref() else { return };
		let axis = StreetAxis::from_yaw(plan.yaw);
		let mut paths = FootpathPlan::default();
		for site in &self.outskirts {
			let lot = site.plot;
			let at = site.clearing.center();
			let radius = match lot.kind {
				Outbuilding::Tree => continue,
				Outbuilding::Shelter => 5.,
				Outbuilding::Barn => 7.6,
				Outbuilding::Cottage | Outbuilding::HillHouse => {
					let dir = axis.turn(Vec2::new(lot.yaw.sin(), lot.yaw.cos()));
					paths.destinations.push(at - dir * 7.35);
					6.95
				}
			};
			paths.avoid(at, radius);
		}
		if paths.destinations.is_empty() {
			return;
		}
		for (i, member) in self.members().enumerate() {
			let RichmondDevelopment::Quarter { plan: m, .. } = member else { continue };
			for c in self.courts.iter().filter(|c| c.member == i) {
				let MarketPlot::Court(plot) = c.plot else { continue };
				let bounds = plot.bounds();
				let sign = bounds.center().signum();
				let edge = bounds.min.abs().max(bounds.max.abs()).x;
				let gate = m.center + axis.turn(sign * Vec2::new(edge, 22.75));
				paths.exits.push((gate, axis.turn(Vec2::X * sign.x)));
			}
			// The outer through-street mouths also serve the approaches.
			for end in [-1., 1.] {
				let dir = axis.turn(Vec2::Y * end);
				if self.members().any(|dev| {
					matches!(dev, RichmondDevelopment::Quarter { plan: other, .. }
						if (other.center - m.center).dot(dir) > 1.)
				}) {
					continue;
				}
				if let Some(at) = m.kind.street_entrance(end > 0.) {
					paths.exits.push((m.center + axis.turn(at), dir));
				}
			}
		}
		let trails = paths.route(*cell, plan.center, pads, ground);
		self.outskirts.retain(|s| {
			if s.plot.kind != Outbuilding::Tree {
				return true;
			}
			let p = s.clearing.center();
			!trails.iter().flatten().any(|v| v.xz().distance_squared(p) < 3.3 * 3.3)
		});
		self.footpaths = trails.into();
	}
}
