//! Bound a shared terrace by its occupied plots. Intersect offset support
//! lines to cut off empty corners while allowing a round common to project.
use super::*;
use urbanization_developments::quarters::{MarketPlot, Promenade};

pub(crate) struct Perimeter {
	pub walk: Promenade,
	pub pad: DevelopmentPad,
	pub clearings: Vec<Rect>,
}

fn outline(plots: &[(Vec2, Vec2, f32)]) -> Vec<Vec2> {
	let mut vertices = Vec::new();
	// Each support sums the projection of a rectangle and a rounding disk.
	let lines: Vec<_> = (0..16)
		.map(|i| {
			let normal = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.);
			let far = plots
				.iter()
				.map(|(at, half, r)| normal.dot(*at) + normal.abs().dot(*half) + r)
				.fold(f32::NEG_INFINITY, f32::max);
			(normal, far + 9.)
		})
		.collect();
	for i in 0..lines.len() {
		let (n, h) = lines[i];
		let (m, k) = lines[(i + 1) % lines.len()];
		let p = (n.perp() * k - m.perp() * h) / n.perp_dot(m);
		if vertices.last().is_none_or(|q: &Vec2| q.distance(p) > 2.) {
			vertices.push(p);
		}
	}
	if vertices.len() > 2 && vertices[0].distance(*vertices.last().unwrap()) < 2. {
		vertices.pop();
	}
	vertices
}

impl<G> Settlement<G> {
	pub(super) fn fit_perimeter(&self, ground: &mut impl SiteGround) -> Option<Perimeter> {
		if self.links.is_empty()
			|| self.links.iter().any(|l| l.grade.is_some())
			|| self.courts.is_empty()
		{
			return None;
		}
		let RichmondDevelopment::Quarter { plan, cell, .. } = self.anchor.as_ref() else {
			return None;
		};
		if MarketEnclosure::preferred(plan.seed) == MarketEnclosure::Open {
			return None;
		}
		let axis = StreetAxis::from_yaw(plan.yaw);
		let mut plots = Vec::new();
		let mut portals = Vec::new();
		let local = |p: Vec2| {
			let d = p - plan.center;
			match axis {
				StreetAxis::NorthSouth => d,
				StreetAxis::EastWest => Vec2::new(-d.y, d.x),
			}
		};
		for member in self.members() {
			let RichmondDevelopment::Quarter { plan: m, .. } = member else { return None };
			if !matches!(m.kind, QuarterKind::Bourse | QuarterKind::IronHall) {
				return None;
			}
			let center = local(m.center);
			plots.push((center, m.kind.reservation(), 0.));
			portals.push(center + m.kind.street_entrance(true)?);
			portals.push(center + m.kind.street_entrance(false)?);
		}
		for c in &self.courts {
			let center = local(c.clearing.center());
			let half = axis.extent(c.clearing.half_size()) - Vec2::splat(PadParams::market().berm);
			let (half, radius) = match c.plot {
				MarketPlot::Green(_) => (Vec2::ZERO, half.x),
				_ => (half, 0.),
			};
			plots.push((center, half, radius));
		}
		let mut corners = outline(&plots);
		if corners.len() < 4 {
			return None;
		}
		corners.push(corners[0]);
		let mut clearings = Vec::new();
		let mut roads = Vec::new();
		let world = |p: Vec2| plan.center + axis.turn(p);
		let height = plan.pad.height;
		let params = PadParams { berm: 3.2, ease: 5., round: 1. };
		let mut reserve = |a: Vec2, b: Vec2, width: f32| -> Option<()> {
			let (a, b) = (world(a), world(b));
			let padding = width + params.berm + params.ease;
			let bounds = Rect::from_corners(a, b).inflate(padding);
			if !bounds.min.cmpge(Vec3::from(cell.min).xz()).all()
				|| !bounds.max.cmple(Vec3::from(cell.max).xz()).all()
			{
				return None;
			}
			// One rectangle covers a straight run along a world axis. Only
			// subdivide diagonal runs, so their corners can keep their trees.
			let d = b - a;
			let aligned = d.abs().min_element() < 0.01;
			if aligned {
				clearings.push(Rect::from_corners(a, b).inflate(width + params.berm));
			}
			let normal = d.normalize().perp();
			let steps = (a.distance(b) / 3.).ceil().max(1.) as usize;
			for i in 0..=steps {
				let p = a.lerp(b, i as f32 / steps as f32);
				for offset in [-width, 0., width] {
					let q = p + normal * offset;
					let fill = height - ground.height_at(q.x, q.y)?;
					if !(-3.0..=16.).contains(&fill) {
						return None;
					}
				}
				if !aligned && i > 0 {
					clearings.push(
						Rect::from_corners(a.lerp(b, (i - 1) as f32 / steps as f32), p)
							.inflate(width + params.berm),
					);
				}
			}
			// These horizontal lanes need a cut as well as fill. Grade
			// modulation is raise-only on high ground.
			let pad = PadPlan::building_skirt(
				(a + b) * 0.5,
				Vec2::new(width, d.length() * 0.5),
				d.x.atan2(d.y),
				height,
				params,
			);
			if ground.hydro_overlaps(&pad) {
				return None;
			}
			roads.extend(pad.forms);
			Some(())
		};
		for pair in corners.windows(2) {
			reserve(pair[0], pair[1], 4.)?;
		}
		// Cut the two end gates on the actual street axis, including Iron
		// Hall's off-center aisle. Extend the paving through the gate.
		let mut entrances = Vec::new();
		for sign in [-1., 1.] {
			let from = *portals.iter().max_by(|a, b| (sign * a.y).total_cmp(&(sign * b.y)))?;
			let end = corners.iter().map(|p| sign * p.y).fold(f32::NEG_INFINITY, f32::max);
			let gate = Vec2::new(from.x, sign * end);
			if !corners.windows(2).any(|w| {
				(w[0].y - gate.y).abs() < 0.02
					&& (w[1].y - gate.y).abs() < 0.02
					&& w[0].x.min(w[1].x) < gate.x - 8.
					&& w[0].x.max(w[1].x) > gate.x + 8.
			}) {
				return None;
			}
			let to = gate + Vec2::Y * sign * 5.;
			reserve(from, to, 3.2)?;
			entrances.push((from, gate));
		}
		let pad = DevelopmentPad::from(&PadPlan { height, forms: roads });
		Some(Perimeter { walk: Promenade { corners, entrances }, pad, clearings })
	}
}
