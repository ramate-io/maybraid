//! Reserve receiving channels from the outlet upstream. No heights or catchment
//! areas are propagated until all junctions have been committed.
use super::corridors::{first_collision, CorridorCollision, CorridorExemption, PathEnd};
use super::*;
use std::collections::BTreeSet;
use std::ops::RangeInclusive;

const JOIN_LENGTH: f32 = 900.0;

pub(super) struct Corridor {
	from: BasinPointKey,
	to: BasinPointKey,
	path: Vec<Vec2>,
	bounds: Bounds2,
	width: f32,
	lake_spans: Vec<(u64, f32, RangeInclusive<f32>)>,
	crosses_lake: bool,
}

impl Corridor {
	pub(super) fn new(r: &BasinReach, path: &[Vec2], width: f32, points: &[BasinPoint]) -> Self {
		let pad = Vec2::splat(width);
		let bounds = Bounds2 {
			min: path.iter().copied().fold(Vec2::splat(f32::INFINITY), Vec2::min) - pad,
			max: path.iter().copied().fold(Vec2::splat(f32::NEG_INFINITY), Vec2::max) + pad,
		};
		let mut lake_spans = Vec::new();
		let mut crosses_lake = false;
		for lake in points.iter().filter(|p| p.radii.min_element() > 0.0) {
			// Distant lakes cannot grant a mouth exemption or block this
			// corridor. Check each lobe before walking the full path.
			let extent = Vec2::splat(lake.radii.max_element() + lake::MOUTH_PAD);
			if (lake.position + extent).cmplt(bounds.min).any()
				|| (lake.position - extent).cmpgt(bounds.max).any()
			{
				continue;
			}
			let Some(group) = lake.lake_group else { continue };
			if lake_spans.iter().any(|(g, _, _)| *g == group) {
				continue;
			}
			let on_lake = |key| points.iter().any(|p| p.key == key && p.lake_group == Some(group));
			let (start, end) = (on_lake(r.from), on_lake(r.to));
			if !start && !end {
				crosses_lake |= BasinReach::lake_interval(path, width, group, points).is_some();
				continue;
			}
			// Only grant a flat exemption inside the lake proper. Using the
			// minimum width here keeps the span valid after width allocation.
			if let Some((entry, exit)) = BasinReach::lake_interval(path, 0.0, group, points) {
				let range = if start { 0.0..=exit } else { entry..=f32::INFINITY };
				lake_spans.push((group, lake.surface, range));
			}
		}
		Self {
			from: r.from,
			to: r.to,
			path: path.to_vec(),
			bounds,
			width,
			lake_spans,
			crosses_lake,
		}
	}

	fn collision(&self, other: &Self) -> Option<CorridorCollision> {
		if self.bounds.min.cmpgt(other.bounds.max).any()
			|| other.bounds.min.cmpgt(self.bounds.max).any()
		{
			return None;
		}
		let mut exemptions = Vec::new();
		for (a, ae) in [(self.from, PathEnd::Start), (self.to, PathEnd::End)] {
			for (b, be) in [(other.from, PathEnd::Start), (other.to, PathEnd::End)] {
				if a == b {
					exemptions.extend(CorridorExemption::shared_endpoint(
						&self.path,
						ae,
						&other.path,
						be,
						JOIN_LENGTH,
					));
				}
			}
		}
		for (g, h, x) in &self.lake_spans {
			for (k, l, y) in &other.lake_spans {
				exemptions.extend(CorridorExemption::submerged(
					x.clone(),
					y.clone(),
					*g,
					*k,
					*h,
					*l,
				));
			}
		}
		first_collision(&self.path, self.width, &other.path, other.width, &exemptions)
	}
	pub(super) fn fits<'a>(&self, others: impl Iterator<Item = &'a Self>) -> bool {
		!self.crosses_lake
			&& !routing::ChannelRoute::self_crosses(&self.path)
			&& others
				.filter(|c| c.from != self.from)
				.all(|c| self.collision(c).is_none() && c.collision(self).is_none())
	}
}

impl BasinPlan {
	pub(super) fn width_cap(config: &BasinPlanningConfig) -> f32 {
		BasinPlanningConfig::MAX_CHANNEL_HALF_WIDTH.min(config.allocation_size() * 0.02)
	}

	pub(super) fn corridors_valid(&self) -> bool {
		let mut checked = Vec::new();
		for r in &self.reaches {
			let c = Corridor::new(r, &r.path, r.channel_half_width, &self.points);
			if !c.fits(checked.iter()) {
				return false;
			}
			checked.push(c);
		}
		true
	}

	/// A tributary may split an outlet between two fixed lake levels. The
	/// reverse solve cannot lift the source lake if the routed spillway needs
	/// more drop than is available. Divide its actual drop along the route
	/// before solving any channel profiles. Tributaries can only get steeper.
	pub(super) fn fit_spillway_junctions(&mut self, index: &BTreeMap<BasinPointKey, usize>) {
		let downstream: BTreeMap<_, _> = self.reaches.iter().map(|r| (r.from, r)).collect();
		for start in self.reaches.iter().map(|r| r.from) {
			let source = &self.points[index[&start]];
			if source.lake_group.is_none() {
				continue;
			}
			let upper = source.surface;
			let mut distance = 0.0;
			let mut junctions: Vec<(usize, f32)> = Vec::new();
			let mut key = start;
			while let Some(reach) = downstream.get(&key) {
				key = reach.to;
				let next = &self.points[index[&key]];
				distance += reach.path.windows(2).map(|p| p[0].distance(p[1])).sum::<f32>();
				if next.lake_group.is_some() {
					let lower = next.surface;
					if distance > 0.0 && lower <= upper {
						for (i, station) in junctions {
							let level = upper + (lower - upper) * (station / distance);
							let point = &mut self.points[i];
							point.surface = point.surface.min(level.clamp(lower, upper));
						}
					}
					break;
				}
				junctions.push((index[&key], distance));
			}
		}
	}

	pub(super) fn reserve_network(
		&mut self,
		config: &BasinPlanningConfig,
		height: &impl Fn(Vec2) -> f32,
	) -> Option<()> {
		let width = Self::width_cap(config);
		let mut pending = std::mem::take(&mut self.reaches);
		let mut upstream: BTreeSet<_> = pending.iter().map(|r| r.from).collect();
		let mut reserved: Vec<Corridor> = Vec::new();
		while !pending.is_empty() {
			// The input is a DAG. Only attach to already connected nodes,
			// preferring trunks over local springs, with a stable key tie-break.
			let i = pending
				.iter()
				.enumerate()
				.filter(|(_, r)| !upstream.contains(&r.to))
				.min_by_key(|(_, r)| (r.key & 255 != 0, r.key))
				.map(|(i, _)| i)?;
			let mut r = pending.remove(i);
			upstream.remove(&r.from);
			let candidate = Corridor::new(&r, &r.path, width, &self.points);
			let hit = reserved
				.iter()
				.enumerate()
				.filter_map(|(j, c)| candidate.collision(c).map(|h| (j, h)))
				.min_by(|a, b| a.1.candidate_arc.total_cmp(&b.1.candidate_arc));
			if hit.is_none()
				&& !candidate.crosses_lake
				&& !routing::ChannelRoute::self_crosses(&r.path)
				&& reserved.iter().all(|other| other.collision(&candidate).is_none())
			{
				self.reaches.push(r);
				reserved.push(candidate);
				continue;
			}
			if let Some((j, contact)) = hit {
				if self.join_receiver(&r, j, contact, &mut reserved, width, height) {
					continue;
				}
			}
			// A short receiver or crowded junction may not have room for a
			// split. Try connecting to an existing downstream node instead.
			let source = self.points.iter().find(|p| p.key == r.from)?;
			let mut targets: Vec<_> = self
				.points
				.iter()
				.filter(|p| {
					(p.key == r.to || reserved.iter().any(|c| c.from == p.key || c.to == p.key))
						&& (source.lake_group.is_none() || source.lake_group == p.lake_group)
				})
				.collect();
			targets.sort_by(|a, b| {
				let cost = |p: &BasinPoint| (p.key != r.to, p.surface > source.surface);
				cost(a).cmp(&cost(b)).then_with(|| {
					source
						.position
						.distance_squared(a.position)
						.total_cmp(&source.position.distance_squared(b.position))
				})
			});
			let mut routed = false;
			let original = r.to;
			let mut surveys = 0;
			for target in &targets {
				if source.position.distance(target.position) <= 1.0 {
					continue;
				}
				r.to = target.key;
				// Preserve local relief on detours. Keep survey costs bounded
				// even for an occupied source in a dense confluence.
				if r.to != original && surveys < 2 {
					surveys += 1;
					let path =
						Self::route(source.position, target.position, self.bounds, config, height);
					let c = Corridor::new(&r, &path, width, &self.points);
					if c.fits(reserved.iter()) {
						r.path = path;
						reserved.push(c);
						routed = true;
						break;
					}
				}
				let path = vec![source.position, target.position];
				let c = Corridor::new(&r, &path, width, &self.points);
				if c.fits(reserved.iter()) {
					r.path = path;
					reserved.push(c);
					routed = true;
					break;
				}
			}
			if routed {
				self.reaches.push(r);
				continue;
			}
			// A survey point inside an occupied corridor has no independent
			// channel. Fold its rainfall and all tributaries into the network.
			let target = targets.iter().min_by(|a, b| {
				source
					.position
					.distance_squared(a.position)
					.total_cmp(&source.position.distance_squared(b.position))
			})?;
			let (to, position, area) = (target.key, target.position, source.contributing_area);
			self.points.iter_mut().find(|p| p.key == to)?.contributing_area += area;
			self.points.retain(|p| p.key != r.from);
			for tributary in pending.iter_mut().filter(|t| t.to == r.from) {
				tributary.to = to;
				*tributary.path.last_mut()? = position;
			}
		}
		self.reaches.sort_by_key(|r| r.key);
		self.points.sort_by_key(|p| p.key);
		Some(())
	}

	fn join_receiver(
		&mut self,
		inlet: &BasinReach,
		j: usize,
		hit: CorridorCollision,
		reserved: &mut Vec<Corridor>,
		width: f32,
		height: &impl Fn(Vec2) -> f32,
	) -> bool {
		let receiver = &self.reaches[j];
		let length: f32 = receiver.path.windows(2).map(|p| p[0].distance(p[1])).sum();
		if hit.other_arc.min(length - hit.other_arc) < JOIN_LENGTH + 2.0 * width
			|| hit.candidate_arc < 1.0
			|| self.points.iter().any(|p| p.key == inlet.from && p.lake_group.is_some())
		{
			return false;
		}
		let position = hit.other_point;
		let key = BasinPointKey(Self::spatial_key(self.seed, position) | 0x80);
		if self.points.iter().any(|p| p.key == key) {
			return false;
		}
		let mut upper = receiver.clone();
		let mut lower = receiver.clone();
		upper.to = key;
		upper.path.truncate(hit.other_segment + 1);
		upper.path.push(position);
		lower.from = key;
		lower.key = key.0;
		lower.path.drain(..hit.other_segment);
		lower.path[0] = position;
		let mut branch = inlet.clone();
		branch.to = key;
		branch.path.truncate(hit.candidate_segment + 1);
		branch.path.push(position);
		let mut pieces = Vec::new();
		for reach in [&mut upper, &mut lower, &mut branch] {
			reach.path.dedup();
			let c = Corridor::new(reach, &reach.path, width, &self.points);
			if !c.fits(
				reserved
					.iter()
					.enumerate()
					.filter_map(|(i, c)| (i != j).then_some(c))
					.chain(pieces.iter()),
			) {
				return false;
			}
			pieces.push(c);
		}
		// A new junction contributes no rainfall of its own. Its minimum
		// level follows the receiving valley and is finalized in the solve.
		let level = |key| self.points.iter().find(|p| p.key == key).map(|p| p.surface);
		let (Some(a), Some(b)) = (level(receiver.from), level(receiver.to)) else {
			return false;
		};
		let surface = (height(position) - 6.0).min(a).max(b);
		self.points.push(BasinPoint {
			key,
			position,
			surface,
			radii: Vec2::ZERO,
			rotation: 0.0,
			depth: 8.0,
			contributing_area: 0.0,
			lake_group: None,
		});
		self.reaches.swap_remove(j);
		reserved.swap_remove(j);
		self.reaches.extend([upper, lower, branch]);
		reserved.extend(pieces);
		true
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn a_crossing_becomes_one_solved_confluence_before_accumulation() {
		let config = BasinPlanningConfig::default();
		let mut plan = BasinPlan::empty(Bounds2::from_xz(-16000.0, -16000.0, 16000.0, 16000.0), 7);
		let point = |key, position, surface| BasinPoint {
			key: BasinPointKey(key),
			position,
			surface,
			radii: Vec2::ZERO,
			rotation: 0.,
			depth: 8.,
			contributing_area: 1000.,
			lake_group: None,
		};
		let left = point(256, Vec2::new(-5000., 0.), 130.);
		let right = point(512, Vec2::new(5000., 0.), 10.);
		let spring = point(257, Vec2::new(0., 4500.), 140.);
		plan.reaches = vec![
			BasinReach::proposed(
				spring.key,
				right.key,
				vec![spring.position, Vec2::new(0., -2200.), right.position],
			),
			BasinReach::proposed(left.key, right.key, vec![left.position, right.position]),
		];
		plan.points = vec![left, right, spring];
		assert!(!plan.corridors_valid());
		let height = |p: Vec2| 80. - 0.01 * p.x;
		assert!(plan.reserve_network(&config, &height).is_some());
		assert!(plan.corridors_valid());
		assert_eq!(plan.reaches.len(), 3);
		assert_eq!(plan.points.len(), 4);
		let confluence = plan.points.iter().find(|p| p.position == Vec2::ZERO).map(|p| p.key);
		assert!(confluence.is_some());
		assert_eq!(plan.reaches.iter().filter(|r| Some(r.to) == confluence).count(), 2);
		plan.solve(&config, &height);
		assert!(plan.is_valid());
		assert!(plan
			.reaches
			.iter()
			.any(|r| Some(r.from) == confluence && r.contributing_area == 2000.));
		assert!(plan
			.points
			.iter()
			.any(|p| p.key == BasinPointKey(512) && p.contributing_area == 3000.));
	}
}
