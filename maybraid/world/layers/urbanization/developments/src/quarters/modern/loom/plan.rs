//! Pair a shop on the palm walk with a bath and an optional drying yard
//! in the next street. The two rows have different pitches. Reserve the
//! corresponding plots together before choosing any of the facades.
use super::*;

pub(super) const PLOTS: [(f32, f32); 9] = [
	(22., -27.),
	(26., -58.),
	(24., 31.),
	(22., 62.),
	(56., -56.),
	(56., -23.),
	(57., 8.),
	(56., 38.),
	(54., 66.),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::quarters) struct Plan {
	pub bank: f32,
	pub shop: usize,
	pub bath: f32,
	pub yard: Option<usize>,
	pub office: f32,
	pub setback: f32,
}

impl Plan {
	pub fn new(h: &SeededHash) -> Self {
		// The bay beside the gate abutment has no transverse route.
		let (shop, rear, bath) = match (h.unit(206) * 3.) as usize {
			0 => (3, 8, 58.8),
			1 => (2, 7, 29.4),
			_ => (0, 5, -20.),
		};
		let setback = match (h.unit(215) * 3.) as usize {
			0 => -4.,
			1 => 0.,
			_ => 6.,
		};
		Self {
			bank: if h.unit(201) < 0.5 { 1. } else { -1. },
			shop,
			bath,
			setback,
			yard: (h.unit(202) >= 0.25).then_some(rear),
			office: if h.unit(211) > 0.5 { 1. } else { -1. },
		}
	}
	pub fn position(self, side: f32, i: usize) -> Vec3 {
		let (x, z) = PLOTS[i];
		let shift = if i >= 4 { self.setback } else { 0. };
		vec3(side * (x + shift), 0., z)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn yard_and_bath_follow_the_workshop() {
		let original = Plan::new(&SeededHash::new(73));
		assert_eq!(original.position(original.bank, original.shop), vec3(-22., 0., -27.));
		assert_eq!(
			(original.office, original.bath, original.setback, original.yard),
			(-1., -20., 0., None)
		);
		let mut doors = std::collections::HashSet::new();
		for seed in 0..512 {
			let plan = Plan::new(&SeededHash::new(seed));
			let shop = plan.position(plan.bank, plan.shop);
			doors.insert((plan.bank as i8, plan.shop));
			assert!((plan.bath - shop.z).abs() < 8.);
			// A straight path from the hall door through the break between
			// planters ends at the bath. The bath leaves a bypass on each side.
			let q = Quarter::loom_shell(seed);
			for p in &q.trees {
				assert!(p.x.signum() != plan.bank || (p.z - shop.z).abs() >= 5.2);
			}
			if let Some(i) = plan.yard {
				let yard = plan.position(plan.bank, i);
				assert!((yard.z - shop.z).abs() < 8.);
				assert!((yard.x - shop.x).abs() >= 26.);
				assert!(yard.x.abs() + 10. < 83. && yard.z.abs() + 10. < 83.);
			}
			assert_eq!(q.views.iter().any(|v| v.name == "loom-yard"), plan.yard.is_some());
		}
		assert_eq!(doors.len(), 6);
	}
}
