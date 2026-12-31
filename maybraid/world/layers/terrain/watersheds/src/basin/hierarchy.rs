//! Coarse routing and refinement share node identities. Child surveys supply
//! potential outlets, never a pre-solved elevation that the parent must accept.
use super::*;
use procedural_common::SeededHash;

const MAX_PARENT: u32 = 4;
const SYSTEM_SALT: u32 = 0xD12A_176B;
const LAKE_SALT: u32 = 0xB0D1_45E5;
const LAKE_FREE_FRACTION: f32 = 0.13;
const MAX_SURVEY_GROUPS: f32 = 8.0;
const LIFT_COST_PER_METRE: f32 = 28.0;
const LOCAL_DIVIDE_COST: f32 = 0.55;
const NEAREST_RECEIVERS: usize = 8;
const LARGE_LAKE_FRACTION: f32 = 0.48;
const MAX_OWNER_SHARE: f32 = 0.092;
const SYSTEM_SPLIT: f32 = 0.69;
const PAIR_SPLIT: f32 = 0.48;
const UNIT_24: f32 = (1u32 << 24) as f32;

impl BasinPlanningConfig {
	/// Resolve a leaf's unique aligned ancestor without generating any siblings.
	/// Each split belongs to the parent, including at negative world coordinates.
	pub fn owner(&self, seed: u32, position: Vec2) -> Bounds2 {
		let mut scale = if self.hierarchical { MAX_PARENT } else { 1 };
		loop {
			let span = self.complex_size() * scale as f32;
			let min = (position / span).floor() * span;
			let split = match scale {
				4 => SYSTEM_SPLIT,
				2 => PAIR_SPLIT,
				_ => 0.0,
			};
			let draw = BasinPlan::spatial_key(seed ^ SYSTEM_SALT ^ scale, min);
			if scale == 1 || (draw >> 40) as f32 >= split * UNIT_24 {
				return Bounds2 { min, max: min + Vec2::splat(span) };
			}
			scale /= 2;
		}
	}

	/// The configured radius is the reference regional size. A larger parent
	/// can host an inland sea, a small receiving lake, or no lake at all.
	pub(super) fn receiving_radius(&self, plan: &BasinPlan) -> f32 {
		let span = (plan.bounds.max - plan.bounds.min).min_element();
		let regional = self.lake_radius.max(1.0).min(span * 0.06);
		if !self.hierarchical {
			return regional;
		}
		let hash = SeededHash::new((plan.hydraulic_body_key() >> 32) as u32 ^ LAKE_SALT);
		if hash.unit(1) < LAKE_FREE_FRACTION {
			return 0.0;
		}
		let scale = (span / self.complex_size()).max(1.0);
		let extent = if scale >= 2.0 && hash.unit(2) < LARGE_LAKE_FRACTION {
			scale * (0.95 + hash.unit(3) * 0.58)
		} else {
			0.40 + hash.unit(4) * 0.90
		};
		(regional * extent).min(span * MAX_OWNER_SHARE)
	}
}

impl BasinPlan {
	/// For very large catchments keep each quadrant's low outlet and two
	/// headwaters. All rainfall on discarded samples goes to the same outlet.
	pub(super) fn catchments(
		bounds: Bounds2,
		proposals: &[Self],
		config: &BasinPlanningConfig,
	) -> Vec<Self> {
		let span = (bounds.max - bounds.min).max_element();
		let pitch = (span / MAX_SURVEY_GROUPS).max(config.allocation_size());
		if !config.hierarchical || span <= config.complex_size() {
			return proposals.to_vec();
		}
		let mut regions = BTreeMap::<_, Vec<&Self>>::new();
		for p in proposals.iter().filter(|p| !p.points.is_empty()) {
			let cell = ((p.bounds.center() - bounds.min) / pitch).floor().as_ivec2();
			regions.entry((cell.x, cell.y)).or_default().push(p);
		}
		regions
			.into_values()
			.map(|mut group| {
				group.sort_by(|a, b| {
					a.points[0]
						.surface
						.total_cmp(&b.points[0].surface)
						.then(a.points[0].key.cmp(&b.points[0].key))
				});
				let mut merged = group[0].clone();
				let outlet = &merged.points[0];
				let mut candidates: Vec<_> =
					group.iter().flat_map(|p| &p.points).filter(|p| p.key != outlet.key).collect();
				// The higher source and a distant source retain distinct valleys.
				candidates.sort_by(|a, b| b.surface.total_cmp(&a.surface).then(a.key.cmp(&b.key)));
				let mut kept = vec![outlet.clone()];
				if let Some(first) = candidates.first() {
					kept.push((*first).clone());
					if group.len() > 1 {
						if let Some(second) = candidates.iter().skip(1).max_by(|a, b| {
							a.position
								.distance_squared(first.position)
								.total_cmp(&b.position.distance_squared(first.position))
						}) {
							kept.push((**second).clone());
						}
					}
				}
				let area: f32 =
					group.iter().flat_map(|p| &p.points).map(|p| p.contributing_area).sum();
				kept[0].contributing_area =
					area - kept.iter().skip(1).map(|p| p.contributing_area).sum::<f32>();
				merged.points = kept;
				merged
			})
			.collect()
	}

	/// Pick one low pour point per child. Solve those trunks first, then
	/// admit tributaries to earlier receivers, including direct lake entries.
	pub(super) fn connect_regions(
		sinks: &[BasinPoint],
		bounds: Bounds2,
		config: &BasinPlanningConfig,
		height: &impl Fn(Vec2) -> f32,
	) -> Vec<(BasinPointKey, BasinPointKey)> {
		let root = &sinks[0];
		let region =
			|p: &BasinPoint| ((p.position - bounds.min) / config.complex_size()).floor().as_ivec2();
		let mut groups = BTreeMap::new();
		for p in sinks {
			let k = region(p);
			let group = groups.entry((k.x, k.y)).or_insert_with(Vec::new);
			group.push(p);
		}
		let mut hubs: Vec<_> = groups
			.values()
			.filter_map(|g| {
				g.iter().copied().min_by(|a, b| {
					let cost = |p: &BasinPoint| {
						if p.key == root.key {
							f32::NEG_INFINITY
						} else {
							p.surface + p.position.distance(root.position) * config.min_grade
						}
					};
					cost(a).total_cmp(&cost(b)).then(a.key.cmp(&b.key))
				})
			})
			.collect();
		hubs.sort_by(|a, b| {
			a.position
				.distance_squared(root.position)
				.total_cmp(&b.position.distance_squared(root.position))
				.then(a.key.cmp(&b.key))
		});
		let mut order = hubs.clone();
		order.extend(sinks.iter().filter(|p| !hubs.iter().any(|q| q.key == p.key)));
		let mut accepted = Vec::new();
		for (i, &p) in order.iter().enumerate().skip(1) {
			let mut receivers: Vec<_> = order[..i].iter().copied().collect();
			receivers.sort_by(|a, b| {
				a.position
					.distance_squared(p.position)
					.total_cmp(&b.position.distance_squared(p.position))
			});
			let cost = |q: &BasinPoint| {
				let divide = if i >= hubs.len() && region(p) != region(q) && q.lake_group.is_none()
				{
					config.allocation_size() * LOCAL_DIVIDE_COST
				} else {
					0.0
				};
				let lift = (q.surface - p.surface).max(0.0);
				Self::outlet_cost(p, q, &accepted, height) + divide + lift * LIFT_COST_PER_METRE
			};
			let receiver = receivers
				.into_iter()
				.take(NEAREST_RECEIVERS)
				.map(|q| (cost(q), q))
				.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.key.cmp(&b.1.key)))
				.map_or(root, |(_, q)| q);
			accepted.push((p, receiver));
		}
		accepted.into_iter().map(|(a, b)| (a.key, b.key)).collect()
	}
}

impl BasinPlan {
	/// Promote an existing confluence to a lake after its grade budget has
	/// been solved, before grading the incident reaches. Keep the centre key,
	/// tributaries, outflow and elevation. The extra lobes carry no rainfall.
	pub(super) fn tributary_lakes(
		&mut self,
		config: &BasinPlanningConfig,
		height: &impl Fn(Vec2) -> f32,
	) -> BTreeMap<u64, BasinLakeGrade> {
		const MAX_LAKES: usize = 8;
		const MIN_RADIUS: f32 = 450.0;
		const MAX_RADIUS: f32 = 2100.0;
		// Ellipse::aabb encloses the *rotated rectangle*, so include
		// both half axes when bounding the furthest arm of a lake.
		let lobe_extent = BasinLakeGrade::allocation_radius();
		let mut grades = BTreeMap::new();
		if !config.hierarchical || !self.points.iter().any(|p| p.lake_group.is_some()) {
			return grades;
		}
		let mut sites: Vec<_> = self
			.points
			.iter()
			.enumerate()
			.filter(|(_, p)| {
				p.key.0 & 255 == 0
					&& p.lake_group.is_none()
					&& self.reaches.iter().any(|r| r.to == p.key)
					&& self.reaches.iter().any(|r| r.from == p.key)
			})
			.map(|(i, p)| (Self::spatial_key(self.seed ^ LAKE_SALT, p.position), i))
			.collect();
		sites.sort();
		// Shared propensity controls lake districts. The safety budget is
		// independent of how many confluences happened to be admitted.
		const DISTRICT_SALT: u32 = 0x5A04;
		const INCISION_SCALE_M: f32 = 150.0;
		const BASE_LAKE_CHANCE: f32 = 0.025;
		const DISTRICT_BOOST: f32 = 0.32;
		const DEEP_VALLEY_PENALTY: f32 = 0.55;
		let propensity =
			SeededHash::new((self.hydraulic_body_key() >> 32) as u32).unit(DISTRICT_SALT);
		let likelihood = BASE_LAKE_CHANCE + DISTRICT_BOOST * propensity * propensity;
		for (key, i) in sites {
			if grades.len() >= MAX_LAKES {
				break;
			}
			let p = &self.points[i];
			let hash = SeededHash::new((key >> 32) as u32);
			let incision = ((height(p.position) - p.surface).abs() / INCISION_SCALE_M).min(1.0);
			if hash.unit(1) > likelihood * (1.0 - DEEP_VALLEY_PENALTY * incision) {
				continue;
			}
			// Cap the whole survey by the nearest unrelated segment, lake
			// shoulder and owner edge. Leave enough run for both mouth cuts.
			let mut space =
				(p.position - self.bounds.min).min(self.bounds.max - p.position).min_element()
					- config.reserve();
			for q in &self.points {
				if q.key == p.key {
					continue;
				}
				let gap = p.position.distance(q.position)
					- q.radii.max_element()
					- 2.0 * (Self::width_cap(config) + lake::MOUTH_PAD);
				space = space.min(gap);
			}
			for reach in &self.reaches {
				if reach.to == p.key || reach.from == p.key {
					continue;
				}
				for edge in reach.path.windows(2) {
					let d = edge[1] - edge[0];
					let t = ((p.position - edge[0]).dot(d) / d.length_squared().max(1.0))
						.clamp(0.0, 1.0);
					space = space.min(p.position.distance(edge[0] + t * d) - config.route_margin());
				}
			}
			let radius =
				(MIN_RADIUS + (MAX_RADIUS - MIN_RADIUS) * hash.unit(2)).min(space / lobe_extent);
			if radius < MIN_RADIUS {
				continue;
			}
			let group = key | lake::GROUP_SLOT;
			let (root, level) = (p.key, p.surface);
			if let Some(grade) = self.survey_lake(root, group, level, radius, height) {
				grades.insert(group, grade);
			}
		}
		grades
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_child_agrees_on_the_full_parent_including_negative_coordinates() {
		let config = BasinPlanningConfig::default();
		let regional = config.complex_size();
		let mut sizes = std::collections::BTreeSet::new();
		for seed in 0..8 {
			for x in -12..12 {
				for y in -12..12 {
					let p = (Vec2::new(x as f32, y as f32) + Vec2::splat(0.5)) * regional;
					let owner = config.owner(seed, p);
					assert!(owner.contains(p));
					let side = (owner.extent().x / regional) as usize;
					sizes.insert(side);
					for i in 0..side {
						for j in 0..side {
							let child = owner.min
								+ (Vec2::new(i as f32, j as f32) + Vec2::splat(0.5)) * regional;
							let other = config.owner(seed, child);
							assert_eq!((owner.min, owner.max), (other.min, other.max));
						}
					}
				}
			}
		}
		assert_eq!(sizes.into_iter().collect::<Vec<_>>(), [1, 2, 4]);
	}

	#[test]
	fn confluences_mix_load_and_lakes_trap_sediment() {
		let mountain = BasinPlan::sediment_supply(0.0, 80.0, 80.0, 0.07, false);
		let plain = BasinPlan::sediment_supply(0.0, 20.0, 20.0, 0.0, false);
		let load = mountain * 80.0 + plain * 20.0;
		let channel = BasinPlan::sediment_supply(load, 0.0, 100.0, 0.0, false);
		let below_lake = BasinPlan::sediment_supply(load, 0.0, 100.0, 0.0, true);
		assert!(mountain > channel && channel > plain && plain > below_lake);
		assert!(below_lake > 0.0);
	}
}
