//! The compact Old City fits shops to a walking line. Terraces take the
//! grade as masonry so adjacent terrain stamps cannot erase the steps.
use super::*;
use std::f32::consts::FRAC_PI_2;

const ROWS: usize = 7;
const WIDTH: f32 = 51.;
const BAY: f32 = 9.9;
const LANDING: f32 = 7.8;
const PITCH: f32 = 15.1;
const RISER: f32 = 0.17;
const STEPS: usize = 6;
const RISE: f32 = RISER * STEPS as f32;
const RUN: f32 = (BAY - LANDING) / STEPS as f32;

pub(super) fn plan(
	ground: &mut impl SiteGround,
	cell: Aabb3d,
	seed: u32,
	compact: bool,
) -> Option<(OldCityMarket, Vec<PadPlan>)> {
	let center = Vec2::new(cell.min.x + cell.max.x, cell.min.z + cell.max.z) * 0.5;
	let half = Vec2::new(WIDTH, BAY * ROWS as f32) * 0.5;
	let params = PadParams::market();
	let influence = params.influence_half(half);
	if cell.max.x - cell.min.x < influence.x * 2. || cell.max.z - cell.min.z < influence.y * 2. {
		return None;
	}
	// A grade through the back edge of every landing passes beneath
	// every tread. The rectangular compact fallback also fits plots
	// too short to contain the rounded ends of a full-width grade.
	let (base, pad) = if compact {
		let base = ground.height_upper_on_rect(center, influence, 0.)?;
		(base, PadPlan::building_skirt(center, half, 0., base, params))
	} else {
		let run = BAY * (ROWS - 1) as f32;
		let rise = RISE * (ROWS - 1) as f32;
		let a = center + Vec2::Y * (LANDING - half.y);
		let b = a + Vec2::Y * run;
		let slope = ground.height_at(b.x, b.y)? - ground.height_at(a.x, a.y)?;
		if !(0.5 * rise..=1.5 * rise).contains(&slope) {
			return None;
		}
		let mut base = f32::NEG_INFINITY;
		for i in 0..ROWS {
			let row = a + Vec2::Y * (i as f32 * BAY - LANDING * 0.5);
			let high = ground.height_upper_on_rect(row, Vec2::new(half.x, BAY * 0.5), 0.)?;
			base = base.max(high - RISE * i as f32);
		}
		(base, PadPlan::graded_polyline(&[a, b], &[base, base + rise], half.x, params))
	};
	if ground.hydro_overlaps(&pad) {
		return None;
	}
	let bounds = Aabb3d::from_min_max(
		Vec3::new(center.x - half.x, base, center.y - half.y),
		Vec3::new(center.x + half.x, base + RISE * (ROWS - 1) as f32 + 8., center.y + half.y),
	);
	Some((layout(bounds, seed)?, vec![pad]))
}

/// Same planning path as the catalog with a local origin at street level.
pub(crate) fn local(seed: u32) -> Option<OldCityMarket> {
	let half = Vec3::new(WIDTH * 0.5, 0., BAY * ROWS as f32 * 0.5);
	layout(
		Aabb3d::from_min_max(-half - Vec3::Y * MARKET_PLATFORM_HEIGHT, half + Vec3::Y * 15.),
		seed,
	)
}

fn layout(bounds: Aabb3d, seed: u32) -> Option<OldCityMarket> {
	let h = SeededHash::new(seed);
	let mut nodes = Vec::<OldCityMarketSite>::new();
	let mut edges = Vec::new();
	let center = (bounds.min.x + bounds.max.x) * 0.5;
	let phase = h.unit(41) * 1.6;
	let amplitude = 1.78 + 0.62 * h.unit(42);
	let sway = |i: f32| amplitude * (i * 1.26 + phase).sin();
	let mut previous = [Vec2::ZERO; 3];
	for i in 0..ROWS {
		let f = i as f32;
		let z = bounds.min.z + LANDING * 0.5 + f * BAY;
		let position = Vec2::new(center, z);
		let elevation = bounds.min.y + RISE * f;
		let street = elevation + MARKET_PLATFORM_HEIGHT;
		let footprint = Vec2::new(WIDTH, LANDING);
		let mut platform = OldCityMarketTerrace::new(position, footprint, elevation);
		// Separate the three stairways with retaining walls. Only the
		// landing is continuous, keeping the cross passages on level ground.
		let mut left = bounds.min.x;
		let wall = |x0: f32, x1: f32| {
			Aabb3d::from_min_max(
				Vec3::new(x0, bounds.min.y, z - LANDING * 0.5 - (BAY - LANDING)),
				Vec3::new(x1, street + 0.42, z - LANDING * 0.5),
			)
		};
		platform.base = bounds.min.y;
		let mut buildings = Vec::new();
		for (lane, last) in previous.iter_mut().enumerate() {
			let salt = (i * 3 + lane) as u32 * 13;
			let x =
				center + (lane as f32 - 1.) * PITCH + sway(f) + (h.unit(salt + 201) - 0.5) * 0.52;
			let at = Vec2::new(x, z);
			if i > 0 {
				let lower = &mut nodes[i - 1].terrace.building;
				let x0 = x.min(last.x) - 1.67;
				let x1 = x.max(last.x) + 1.67;
				lower.retaining_walls.push(wall(left, x0));
				left = x1;
				let start = last.y + LANDING * 0.5;
				for j in 0..STEPS {
					let a = Vec3::new(x0, bounds.min.y, start + RUN * j as f32);
					let b = Vec3::new(x1, street - RISE + RISER * (j + 1) as f32, a.z + RUN);
					lower.steps.push(Aabb3d::from_min_max(a, b));
				}
				// Keep the walking line inside the door jambs until the
				// cross street, then turn on the broad flight.
				let path = vec![
					*last,
					*last + Vec2::Y * (LANDING * 0.5),
					at - Vec2::Y * (LANDING * 0.5),
					at,
				];
				let levels = vec![street - RISE, street - RISE, street, street];
				edges.push(DevelopmentEdge::new(
					i - 1,
					i,
					OldCityMarketCorridor { path, levels, half_width: 0.82 },
				));
			}
			*last = at;
			for (side, sign) in [-1., 1.].into_iter().enumerate() {
				let pick = SeededHash::new(
					seed.wrapping_add((salt + side as u32 + 1).wrapping_mul(0x51ed270b)),
				);
				let footprint = Vec2::new(4.62 + pick.unit(1) * 0.66, 4.06 + pick.unit(2) * 0.25);
				let angle = (sway(f + 0.5) - sway(f - 0.5)) * 0.052 + (pick.unit(3) - 0.5) * 0.085;
				let setback = 1.62 + pick.unit(4) * 0.35;
				let center = at
					+ Vec2::new(sign * (setback + footprint.y * 0.5), (pick.unit(5) - 0.5) * 0.22);
				buildings.push(fit_shepherds_building_for_role(
					ShepherdsBuildingKind::Hut,
					center,
					sign * FRAC_PI_2 + angle,
					footprint,
					street,
					pick,
					NoiseParams { seed: pick.seed as i32, ..NoiseParams::default() },
					DevelopmentFinishRole::OldCityMarket,
				)?);
			}
		}
		if i > 0 {
			nodes[i - 1].terrace.building.retaining_walls.push(wall(left, bounds.max.x));
		}
		let terrace = PlacedBuilding {
			center_xz: position,
			yaw: 0.,
			footprint,
			ground_height: elevation,
			building: platform,
		};
		nodes.push(OldCityMarketSite {
			position,
			elevation,
			tier: OldCityMarketTier::Sparse,
			terrace,
			buildings,
			hall: None,
			lot: None,
		});
	}
	Some(OldCityMarket::new(bounds, nodes, edges))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::ground::tests::FlatGround;
	#[test]
	fn rising_world_cell_gets_a_graded_market() -> anyhow::Result<()> {
		struct Hillside;
		impl SiteGround for Hillside {
			fn height_at(&mut self, _: f32, z: f32) -> Option<f32> {
				Some(z * 0.1)
			}
			fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
				false
			}
		}
		let cell = Aabb3d::from_min_max(Vec3::ZERO, Vec3::splat(300.));
		let (market, pads) = OldCityMarket::plan(&mut Hillside, cell, 73)
			.ok_or_else(|| anyhow::anyhow!("no hillside market"))?;
		let [crate::PadForm::Grade { a, b, height_a, height_b, .. }] = pads[0].forms.as_slice()
		else {
			anyhow::bail!("missing grade")
		};
		for node in &market.nodes {
			let z = node.terrace.building.bounds.max.z;
			let t = (z - a.y) / (b.y - a.y);
			assert!((node.elevation - (height_a + t * (height_b - height_a))).abs() < 1e-4);
		}
		Ok(())
	}

	#[test]
	fn terrace_hosts_cover_the_planned_treads() -> anyhow::Result<()> {
		use building_components::{panels::rectangle_kit_hull, BuildingComponents};
		use lod::scene::LodSceneLevel;
		let market = local(73).ok_or_else(|| anyhow::anyhow!("no market"))?;
		for site in &market.nodes {
			let terrace = &site.terrace.building;
			let panels = terrace.panel_nodes_for_level(LodSceneLevel::High).flatten();
			for step in terrace.steps.iter().chain(&terrace.retaining_walls) {
				let expected = Vec3::new(step.min.x, step.max.y, step.min.z);
				assert!(
					panels.iter().any(|panel| {
						let pose = panel.placement;
						rectangle_kit_hull(pose.scale).into_iter().any(|p| {
							(pose.translation + pose.rotation() * p).distance(expected) < 1e-4
						})
					}),
					"no panel at {expected:?}"
				);
			}
		}
		Ok(())
	}

	#[test]
	fn steps_link_the_three_bending_streets() -> anyhow::Result<()> {
		let cell = Aabb3d::from_min_max(Vec3::ZERO, Vec3::splat(108.));
		let mut ground = FlatGround { height: 13., wet: true };
		assert!(OldCityMarket::plan(&mut ground, cell, 73).is_none());
		ground.wet = false;
		for seed in [0, 1, 11, 73, 95, u32::MAX] {
			let (market, pads) = OldCityMarket::plan(&mut ground, cell, seed)
				.ok_or_else(|| anyhow::anyhow!("no market"))?;
			assert_eq!(pads.len(), 1);
			assert_eq!(market.stall_count(), ROWS * 6);
			assert_eq!(market.edges.len(), 3 * (ROWS - 1));
			for edge in &market.edges {
				let (a, b) = market
					.edge_endpoints(edge)
					.ok_or_else(|| anyhow::anyhow!("missing stair landing"))?;
				let steps = a
					.terrace
					.building
					.steps
					.chunks_exact(STEPS)
					.find(|flight| {
						edge.payload.path.iter().all(|p| {
							p.x - edge.payload.half_width > flight[0].min.x
								&& p.x + edge.payload.half_width < flight[0].max.x
						})
					})
					.ok_or_else(|| anyhow::anyhow!("route misses its staircase"))?;
				assert_eq!(a.terrace.building.retaining_walls.len(), 4);
				for wall in &a.terrace.building.retaining_walls {
					assert!(wall.max.x > wall.min.x);
				}
				assert_eq!(steps.len(), STEPS);
				let mut y = a.elevation + MARKET_PLATFORM_HEIGHT;
				let mut z = a.position.y + LANDING * 0.5;
				for step in steps {
					assert!((step.min.z - z).abs() < 1e-4);
					assert!((step.max.y - y - RISER).abs() < 1e-4);
					z = step.max.z;
					y = step.max.y;
				}
				assert!((y - b.elevation - MARKET_PLATFORM_HEIGHT).abs() < 1e-4);
				assert!((z - b.position.y + LANDING * 0.5).abs() < 1e-4);
				for site in [a, b] {
					for shop in &site.buildings {
						let half = crate::yawed_plan_aabb_extent(
							shop.footprint.x,
							shop.footprint.y,
							shop.yaw,
						) * 0.5;
						let wall =
							Bounds2 { min: shop.center_xz - half, max: shop.center_xz + half };
						assert!(
							(shop.center_xz.y - site.position.y).abs() + half.y <= LANDING * 0.5
						);
						for pair in edge.payload.path.windows(2) {
							assert!(!cuts_strip(wall, pair[0], pair[1], edge.payload.half_width));
						}
					}
				}
			}
		}
		Ok(())
	}
}
