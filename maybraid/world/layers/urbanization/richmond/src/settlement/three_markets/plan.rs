//! The three anchors share a through route. The backs of the blocks open
//! onto two secondary streets so either market can draw a second center.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Route {
	Avenue,
	Street,
	Lane,
}

#[derive(Clone, Copy)]
pub(super) struct Edge {
	pub a: usize,
	pub b: usize,
	pub route: Route,
}

pub(super) struct Precinct {
	pub edge: usize,
	pub side: f32,
	pub kind: QuarterKind,
}

pub(super) struct Plan {
	pub precincts: Vec<Precinct>,
	pub nodes: Vec<Vec2>,
	pub edges: Vec<Edge>,
	pub poles: [Vec2; 3],
	pub strength: [f32; 3],
}

impl Plan {
	fn node(&mut self, at: Vec2) -> usize {
		let index = self.nodes.len();
		self.nodes.push(at);
		index
	}
	fn join(&mut self, a: usize, b: usize, route: Route) {
		self.edges.push(Edge { a, b, route });
	}
	fn branch(&mut self, from: usize, at: Vec2, route: Route) -> usize {
		let to = self.node(at);
		self.join(from, to, route);
		to
	}

	pub fn new(seed: u32) -> Self {
		use Route::*;
		let h = SeededHash::new(seed);
		let center = reservation_center();
		// Change the relative draw of the three centers independently of
		// street orientation. A strong side market can carry tall frontage
		// far past the point where the parallel street has become gardens.
		let strength = match seed % 3 {
			0 => [1., 0.66, 0.59],
			1 => [0.9, 1., 0.76],
			_ => [0.95, 0.87, 1.],
		};
		let skew = if h.unit(11) < 0.5 { 1. } else { -1. };
		let west = center + Vec2::new(-414. - h.unit(0) * 108., skew * (48. + h.unit(3) * 98.));
		let east = center + Vec2::new(390. + h.unit(1) * 112., -skew * (46. + h.unit(2) * 94.));
		let mut plan = Self {
			precincts: Vec::new(),
			nodes: Vec::new(),
			edges: Vec::new(),
			poles: [center, west, east],
			strength,
		};
		// Fixed mouths let an avenue meet each square head-on. The bend
		// beyond the landing varies with the next center's offset.
		let mut inner_nodes = [[0; 2]; 2];
		let mut outer_nodes = [[0; 2]; 2];
		for (arm, at) in [west, east].into_iter().enumerate() {
			let side = if arm == 0 { -1. } else { 1. };
			let outward = Vec2::X * side;
			let mut last = plan.node(center + outward * 46.);
			let midway = center.lerp(at, 0.5);
			last = plan.branch(last, center + outward * 104., Avenue);
			let spine = plan.branch(last, midway, Avenue);
			last = plan.branch(spine, at - outward * 104., Avenue);
			plan.branch(last, at - outward * 46., Avenue);
			let gate = plan.node(at + outward * 46.);
			let fork = plan.branch(gate, at + outward * 134., Avenue);
			let elbow = plan.branch(
				fork,
				center + outward * 736. + Vec2::Y * (at.y - center.y + side * 52.),
				Street,
			);
			plan.branch(
				elbow,
				center + outward * 891. + Vec2::Y * (at.y - center.y + side * 94.),
				Lane,
			);
			for (i, s) in [-1., 1.].into_iter().enumerate() {
				let drift = Vec2::Y * s;
				let back = plan.branch(fork, at + outward * 143. + drift * 164., Street);
				let key = (arm * 12 + i * 4) as u32;
				let knee = at + drift * (215. + 45. * h.unit(key + 41));
				// Let the north collector skirt the Palm Court boulevard. Keep
				// the seed's oblique avenue and the other three bends intact.
				let bend = if i == 0 && side == skew {
					center + outward * 252. + drift * (264. + h.unit(key + 42) * 8.)
				} else {
					midway + drift * (194. + 46. * h.unit(key + 42))
				};
				let inner = plan.branch(spine, bend, Street);
				inner_nodes[arm][i] = inner;
				let junction = plan.branch(inner, knee, Street);
				plan.join(junction, back, Street);
				let out = plan.branch(
					junction,
					knee + drift * 148. + outward * (h.unit(key + 46) * 90. - 45.),
					Street,
				);
				outer_nodes[arm][i] = out;
				let far = center
					+ Vec2::new(
						side * (318. + h.unit(key + 43) * 140.),
						s * (584. + h.unit(key + 44) * 66.),
					);
				// A short chain of outlying yards instead of an enclosing ring.
				plan.branch(out, far, Lane);
			}
		}
		for (i, s) in [-1., 1.].into_iter().enumerate() {
			let dir = Vec2::Y * s;
			let north = plan.node(center + dir * 92.);
			// The broader quadrant follows the bend of the main road.
			// The smaller hall or canal quarter faces the opposite avenue.
			plan.precincts.push(Precinct {
				edge: plan.edges.len(),
				side: -skew,
				kind: if i == 0 { QuarterKind::Raincourt } else { QuarterKind::Halles },
			});
			// Allow the full canal frontage and clearance at the oblique junction.
			let reach = if i == 0 { 260. } else { 212. };
			let cross = plan.branch(north, center + dir * reach, Avenue);
			let west_inner = inner_nodes[0][i];
			let east_inner = inner_nodes[1][i];
			plan.precincts.push(Precinct {
				edge: plan.edges.len() + usize::from(s != skew),
				side: -s,
				kind: if i == 0 { QuarterKind::PalmCourt } else { QuarterKind::Sanctuary },
			});
			plan.join(west_inner, cross, Street);
			plan.join(cross, east_inner, Street);
			let drift = (h.unit(80 + i as u32) - 0.5) * 142.;
			let outside = plan.branch(cross, center + dir * 390. + Vec2::X * drift, Street);
			let upper = plan.branch(outside, center + dir * 567. + Vec2::X * drift * 1.5, Lane);
			plan.branch(upper, center + dir * 767. + Vec2::X * (drift - 57.), Lane);
			for (arm, (side, inner)) in
				[(-1., west_inner), (1., east_inner)].into_iter().enumerate()
			{
				let corner = plan.branch(
					inner,
					center + dir * 385. + Vec2::X * (side * 202. + drift * 0.4),
					Street,
				);
				plan.join(outside, corner, Street);
				plan.join(corner, outer_nodes[arm][i], Lane);
			}
		}
		plan
	}

	pub fn influence(&self, p: Vec2) -> (MarketSquare, f32) {
		let mut best = (MarketSquare::Wholesale, f32::NEG_INFINITY);
		for ((at, strength), trade) in self.poles.into_iter().zip(self.strength).zip(TRADES) {
			let d = p - at;
			let score = strength - (d * Vec2::new(0.82, 1.)).length() / 455.;
			if score > best.1 {
				best = (trade, score);
			}
		}
		best
	}
}
