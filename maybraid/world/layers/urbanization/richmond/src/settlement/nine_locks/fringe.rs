//! Liminal places in the spaces developments leave, and the thinning
//! edge of yards, jetties and reed beds toward open country.
use super::fabric::{fits, Street};
use super::plan::*;
use super::*;

pub(super) fn build<S: SiteGround>(plan: &Plan, land: &mut Land<S>, w: &mut Works) {
	for (fr, y, half) in std::mem::take(&mut w.pending_fill) {
		w.margin(MarginKind::Infill, fr, y, half);
	}
	banks(plan, land, w);
	let streets = std::mem::take(&mut w.streets);
	for st in &streets {
		verges(plan, land, w, st);
	}
	w.streets = streets;
}

fn banks<S: SiteGround>(plan: &Plan, land: &mut Land<S>, w: &mut Works) {
	for (ci, c) in plan.cuts.iter().enumerate() {
		for i in 0..2 {
			let h = SeededHash::new(mix(plan.seed, 3000 + ci as u32 * 2 + i as u32));
			let y = c.deck();
			let mut t = 10.;
			let mut k = 0;
			while t < c.len() - 12. - Pound::descent(c.fall) {
				k += 1;
				let roll = h.unit(k);
				let (kind, half) = match c.banks[i] {
					Use::Work if roll < 0.5 => (MarginKind::Wharf, vec2(7., 6.)),
					Use::Work => (MarginKind::DryingGreen, vec2(9., 7.)),
					Use::Trade => (MarginKind::Infill, vec2(6., 7.)),
					Use::Homes if roll < 0.3 => (MarginKind::WashHouse, vec2(7., 5.5)),
					Use::Homes if roll < 0.6 => (MarginKind::Keeper, vec2(6., 6.)),
					Use::Homes => (MarginKind::Garden, vec2(7., 7.)),
					Use::Bare => (MarginKind::Reeds, vec2(8., 5.)),
					_ if roll < 0.25 => (MarginKind::DryingGreen, vec2(8., 6.)),
					_ if roll < 0.4 => (MarginKind::Keeper, vec2(6., 6.)),
					_ => (MarginKind::Reeds, vec2(8., 5.)),
				};
				let blocked = c.crossings.iter().any(|x| (x.at - t).abs() < half.x + 6.)
					|| c.inlets[i].iter().any(|&(a, b)| t > a - half.x - 6. && t < b + half.x + 6.);
				if !blocked && t + half.x < c.len() {
					let fr = c.bank(i, t, c.quay[i].max(1.) + half.y);
					let s = fr.strip(0., 0., half);
					if kind == MarginKind::Reeds {
						if w.free(s) {
							if let Some(g) = land.height(fr.o) {
								if (g - y).abs() < 5. {
									// Root the reeds in the terrace graded behind the quay.
									w.margin(kind, fr, y - 0.8, half);
									w.taken.push(s);
								}
							}
						}
					} else {
						let keep = match c.banks[i] {
							Use::Loose => roll < 0.4,
							Use::Work => true,
							_ => h.unit(k + 200) < 0.6,
						};
						if keep && fits(w, land, s, y, 6.) {
							w.margin(kind, fr, y, half);
						}
					}
				}
				t += 2. * half.x + 2. + h.unit(k + 100) * 10.;
			}
		}
		if c.half > 20. {
			// Moorings in the wide basins.
			let fr = c.frame();
			for e in [-1., 1.] {
				let m = fr.child(e * c.half * 0.45, c.len() * 0.5, Vec2::X);
				w.margin(MarginKind::Mooring, m, c.level, vec2(2., 16.));
			}
		}
	}
	// Beyond both ends of the built reach: jetties and reeds on the natural river.
	let ends: Vec<(Vec2, f32)> = [plan.cuts.first(), plan.cuts.iter().rfind(|c| c.caps[1] == 0.)]
		.into_iter()
		.zip([-1., 1.])
		.filter_map(|(c, d)| c.map(|c| (if d < 0. { c.a } else { c.b }, d)))
		.collect();
	for (p, d) in ends {
		let d0 = plan.river.nearest(p);
		let h = SeededHash::new(mix(plan.seed, 4000 + (d as i32 + 1) as u32));
		for k in 1..9 {
			let at = d0 + d * (k as f32 * 32. + 10.);
			if at < 20. || at > plan.river.length() - 20. {
				break;
			}
			let st = plan.river.at(at);
			let dir = plan.river.dir(at, 30.);
			for e in [-1., 1.] {
				let out = dir.perp() * e;
				let roll = h.unit(k * 3 + u32::from(e > 0.));
				if roll < 0.18 && k < 6 {
					let fr = Frame { o: st.at + out * (st.half - 2.), axis: out };
					let s = fr.strip(0., 0., vec2(3., 6.));
					if w.free(s) {
						w.margin(MarginKind::Jetty, fr, st.level + FREEBOARD, s.half);
						w.taken.push(s);
					}
				} else if roll < 0.75 {
					let fr = Frame { o: st.at + out * (st.half + 4.), axis: out };
					let s = fr.strip(0., 0., vec2(9., 4.));
					if let Some(g) = land.height(fr.o) {
						if w.free(s) && g - st.level < 4. && w.terrace(fr.o, 12.).is_none() {
							w.margin(MarginKind::Reeds, fr, g, s.half);
						}
					}
				}
			}
		}
	}
}

fn verges<S: SiteGround>(plan: &Plan, land: &mut Land<S>, w: &mut Works, st: &Street) {
	let seed = w.next();
	let h = SeededHash::new(seed);
	let origin = st.path[0];
	let mut yards = vec![];
	let mut k = 0;
	for pair in st.path.windows(2) {
		let (a, b) = (pair[0], pair[1]);
		let len = a.xz().distance(b.xz());
		if len < 14. {
			continue;
		}
		let dir = (b.xz() - a.xz()) / len;
		let mut t = 8.;
		while t < len - 6. {
			for e in [-1., 1.] {
				k += 1;
				let on = a.lerp(b, t / len);
				let inward = dir.perp() * e;
				let inten = plan.intensity(on.xz());
				let roll = h.unit(k);
				if inten > 0.3 && plan.inside(on.xz()) {
					let (kind, half) = match (k + seed) % 4 {
						0 => (MarginKind::Keeper, vec2(5.5, 5.5)),
						1 => (MarginKind::Infill, vec2(5., 5.)),
						2 => (MarginKind::Garden, vec2(6., 6.)),
						_ if inten > 0.6 => (MarginKind::WashHouse, vec2(6.5, 5.)),
						_ => (MarginKind::DryingGreen, vec2(7., 5.)),
					};
					let fr = Frame { o: on.xz() + inward * (st.half + 0.8 + half.y), axis: inward };
					if roll < 0.5 && fits(w, land, fr.strip(0., 0., half), on.y, 5.) {
						w.margin(kind, fr, on.y, half);
					}
				} else if roll < 0.35 {
					let kind = match (k + seed) % 6 {
						0 | 1 => Outbuilding::Cottage,
						2 => Outbuilding::HillHouse,
						3 => Outbuilding::Barn,
						4 => Outbuilding::Shelter,
						_ => Outbuilding::Tree,
					};
					let r = kind.radius();
					let p = on.xz() + inward * (st.half + r + 2. + h.unit(k + 500) * 14.);
					let s = Strip { p, dir, half: Vec2::splat(r) };
					// Yards sit on natural ground, clear of the graded banks.
					if !w.free(s) || w.terrace(p, r + 6.).is_some() {
						continue;
					}
					let Some((lo, hi, None)) = land.survey(grow(s, -r * 0.4)) else { continue };
					let kind = if hi - lo > kind.relief() {
						if hi - lo <= Outbuilding::HillHouse.relief() {
							Outbuilding::HillHouse
						} else {
							continue;
						}
					} else {
						kind
					};
					let fr = Frame { o: p, axis: inward };
					let floor = if kind == Outbuilding::Tree {
						land.height(p).unwrap_or(hi)
					} else {
						hi - 0.1
					};
					w.taken.push(s);
					w.clearings.push(bounds(s));
					w.mark(Role::Liminal, format!("{kind:?}"), s, floor);
					yards.push(MarketPlot::Outlying(Outlying {
						at: point(p, floor) - origin,
						yaw: fr.yaw(),
						kind,
						seed: mix(seed, k),
					}));
				}
			}
			t += 14. + h.unit(k + 900) * 10.;
		}
	}
	if !yards.is_empty() {
		w.cells
			.push(DistrictSite(datum(origin.xz(), origin.y, seed), SettlementCell::Liminal(yards)));
	}
}
