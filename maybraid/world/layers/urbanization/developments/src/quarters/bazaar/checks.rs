use super::*;
use crate::quarters::walk::{spans, walk};

#[path = "streets.rs"]
mod streets;

fn check(seed: u32, report: bool) -> Result<(usize, usize), &'static str> {
	let q = Quarter::generate(QuarterKind::Exchange, seed);
	let plan = q.exchange.as_deref().ok_or("no merchant register")?;
	assert!((37..=39).contains(&plan.houses.len()));
	assert_eq!(plan.houses.iter().filter(|h| h.bridge).count(), 4);
	assert_eq!(size_of::<ShopFloor>(), 2);
	let bytes = size_of::<ExchangePlan>() + plan.houses.capacity() * size_of::<House>();
	assert!(bytes <= 1024);
	assert_eq!(plan.houses.iter().filter(|h| h.front == Front::Yard).count(), 2);
	let passages = plan.houses.iter().filter(|h| h.front == Front::Passage).count();
	assert!((6..=8).contains(&passages));
	assert_eq!(
		plan.houses
			.iter()
			.filter(|h| h.front == Front::Passage && h.at.x.abs() > 30.)
			.count(),
		2
	);
	// The yards swap ends across seeds. Follow the pavement markers
	// from the vault and check the actual merchant at the far end.
	for h in plan.houses.iter().filter(|h| {
		h.front != Front::Shop && (19.0..27.0).contains(&h.at.x.abs()) && h.at.z.abs() > 5.
	}) {
		let dye = match (h.front, h.trade) {
			(Front::Yard, 1) => INDIGO,
			(Front::Yard, 2) => MADDER,
			(Front::Passage, _) => JADE,
			_ => unreachable!(),
		};
		let strips = q.parts.iter().filter(|p| {
			p.finish == tessera(dye)
				&& p.center.x * h.at.x > 0.
				&& (p.center.z - h.at.z).abs() < 1.
				&& p.center.y < 0.05
				&& p.scale.x > 10.
		});
		assert_eq!(strips.count(), 2, "seed {seed}, lane to {h:?}");
	}
	let street = spans(&q);
	let mut ground = streets::Ground::new();
	ground.add(&q);
	let mut costs = Vec::new();
	let mut programs = std::collections::BTreeSet::new();
	walk(&street, &[vec3(0., 0., 42.), vec3(0., 0., -21.)]);
	for (lot, &h) in plan.houses.iter().enumerate() {
		if report {
			eprintln!(
				"LOT {seed} {lot} {} {} {} {} {} {} {}",
				h.at.x, h.at.z, h.yaw, h.width, h.levels, h.trade, h.bridge
			);
		}
		let yaw = Quat::from_rotation_y(h.yaw);
		let mut room = Quarter::default();
		for part in &q.parts {
			let mut p = *part;
			p.center = yaw.inverse() * (p.center - h.at);
			if p.center.x.abs() > 5.6 || p.center.z.abs() > 6.6 {
				if p.scale.x.max(p.scale.z) < 10. {
					continue;
				}
			}
			p.rotation = yaw.inverse() * p.rotation;
			// Subdivide long, oblique ramparts before taking local bounds.
			if p.form == Form::Block && p.scale.z > 10. && p.scale.x < 4. {
				let count = p.scale.z.ceil() as usize;
				p.scale.z /= count as f32;
				for i in 0..count {
					let along = (i as f32 + 0.5 - count as f32 * 0.5) * p.scale.z;
					room.parts
						.push(Instance { center: p.center + p.rotation * Vec3::Z * along, ..p });
				}
			} else {
				room.parts.push(p);
			}
		}
		for level in 0..h.levels {
			let id = ShopFloor { lot: lot as u8, level };
			programs.insert(if level == 0 { h.trade % 5 } else { 5 + h.layout(level) });
			let detail = plan.detail(id);
			assert_eq!(detail.lamps.len(), 1);
			costs.push(detail.parts.len());
			if level == 0 {
				ground.add(&detail);
			}
			for mut p in detail.parts {
				p.center = yaw.inverse() * (p.center - h.at);
				p.rotation = yaw.inverse() * p.rotation;
				room.parts.push(p);
			}
			for eye in [vec3(0., 1.5, 3.5), vec3(-2.4, 3.96, -2.35)] {
				let selected = plan.select(h.at + yaw * (eye + Vec3::Y * level as f32 * RISE), &[]);
				assert!(selected.len() <= ExchangePlan::LIMIT && selected.contains(&id));
				if level + 1 < h.levels {
					assert!(selected.contains(&ShopFloor { level: level + 1, ..id }));
				}
			}
		}
		let parts = spans(&room);
		let rim = h.width * 0.5;
		let lane = 2.34 - rim;
		let x = 1.23 - rim;
		walk(&parts, &[vec3(0., 0., 4.88), vec3(0., 0., 2.95)]);
		for level in 0..h.levels {
			let y = level as f32 * RISE;
			let p = |x, z| vec3(x, y, z);
			if h.front == Front::Yard {
				walk(&parts, &[p(0., 2.95), p(0., 0.), p(1., 0.)]);
				walk(&parts, &[p(0., 0.), p(0., -4.52)]);
			} else if h.front == Front::Passage && level == 0 {
				walk(&parts, &[p(lane, 2.95), p(0., 2.95), p(-0.44, 2.95), p(-0.44, -4.52)]);
			} else {
				walk(&parts, &[p(lane, 2.95), p(0., 2.95), p(1., 2.95), p(1., 1.84)]);
				if level > 0 && h.layout(level) >= 4 {
					walk(
						&parts,
						&[
							p(1., 1.84),
							p(0.72, 1.52),
							p(0.72, if h.layout(level) == 4 { 1.44 } else { -1.42 }),
						],
					);
				}
			}
			if level + 1 == h.levels && !h.bridge {
				continue;
			}
			walk(&parts, &[p(lane, 2.95), p(x, 2.95), p(x, 2.63)]);
			for k in 0..21 {
				let at = p(x, 2.5 - (k as f32 + 0.5) * 5.03 / 21.)
					+ Vec3::Y * (RISE * (k + 1) as f32 / 21.);
				walk(&parts, &[at, at]);
			}
			let up = |x, z| p(x, z) + Vec3::Y * RISE;
			walk(&parts, &[up(x, -2.54), up(x, -3.), up(lane, -3.), up(lane, 2.95)]);
			if level + 1 == h.levels {
				walk(&parts, &[up(lane, 2.95), up(0., 2.95), up(0., h.at.x.abs())]);
			}
		}
	}
	ground.check_access(seed, plan);
	costs.sort_unstable();
	let max = q.parts.len() + costs.iter().rev().take(ExchangePlan::LIMIT).sum::<usize>();
	let payload =
		max * size_of::<Instance>() + (q.lamps.len() + ExchangePlan::LIMIT) * size_of::<Lamp>();
	assert!(payload <= 256 * 1024, "seed {seed} uses {payload} bytes");
	if report {
		eprintln!(
			"Exchange {seed}: {} houses, {} floors, {} programs, {bytes} plan bytes, {} shell parts, {max} resident bound ({payload} bytes), {} expanded",
			plan.houses.len(),
			costs.len(),
			programs.len(),
			q.parts.len(),
			q.parts.len() + costs.iter().sum::<usize>()
		);
	}
	Ok((costs.len(), max))
}
#[test]
fn shop_routes() -> Result<(), &'static str> {
	for s in [73, 0, 114, 17, u32::MAX] {
		check(s, true)?;
	}
	Ok(())
}
#[test]
#[ignore = "sweep merchant stairs and both crossings"]
fn exchange_corpus() -> Result<(), &'static str> {
	let (mut lo, mut hi, mut max, mut total) = (usize::MAX, 0, 0, 0);
	for seed in 0..512 {
		let (n, b) = check(seed, false)?;
		total += n;
		lo = lo.min(n);
		hi = hi.max(n);
		max = max.max(b);
	}
	eprintln!("Exchange sweep {total} floors, {lo}–{hi} levels, {max} max parts");
	Ok(())
}

#[test]
fn gate_and_paving_are_independent_of_the_market() {
	let base = Quarter::generate(QuarterKind::Exchange, 73);
	assert_eq!(base, Quarter::exchange(73, ExchangePaving::Flagstone));
	for gate in [ExchangeGate::Cone, ExchangeGate::Round, ExchangeGate::Gallery] {
		let standard = Quarter::exchange_with_gate(73, ExchangePaving::Flagstone, gate);
		assert_eq!(standard.parts == base.parts, gate == ExchangeGate::Cone);
		// The ramparts precede the road. Everything from the road onward
		// must agree, including the north passage and the market piers.
		let street = |q: &Quarter| {
			q.parts.iter().position(|p| p.finish_kind() == Finish::MarketFlags).unwrap()
		};
		assert_eq!(standard.parts[street(&standard)..], base.parts[street(&base)..]);
		assert_eq!(standard.exchange, base.exchange);
		assert_eq!(standard.views, base.views);
		let mut variant = Quarter::exchange_with_gate(73, ExchangePaving::Inlaid, gate);
		let road = variant.parts.iter_mut().find(|p| p.finish_kind() == Finish::Pavers).unwrap();
		assert_eq!(road.center, vec3(0., -2., 0.));
		road.finish = Finish::MarketFlags.tint(0xcfac80);
		assert_eq!(variant, standard);
	}
}

#[test]
fn causeways_clear_all_gate_styles() {
	for gate in [ExchangeGate::Cone, ExchangeGate::Round, ExchangeGate::Gallery] {
		let q = Quarter::exchange_with_gate(73, ExchangePaving::Flagstone, gate);
		let parts = spans(&q);
		for end in [-1., 1.] {
			let inside = if end < 0. { -27. } else { 35.8 };
			for x in [-1.7, 0., 1.7] {
				walk(&parts, &[vec3(x, 0., end * 46.8), vec3(x, 0., inside)]);
			}
		}
	}
}
