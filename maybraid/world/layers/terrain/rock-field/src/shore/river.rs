//! Survey the dry lip of the actual passage. Deposits can bring that lip far
//! inside the surveyed capsule, especially at a bend on a mature river.
use crate::recipe::{rand, Site};
use crate::{origin, owner, FeatureId, Patch, Pending, Recipe, Samples, SIDE};
use bevy::prelude::{Vec2, Vec3};
use terrain_watersheds::{
	primitive::channel::RiverJunction, HydroFootprint, HydroNode, WaterFill, WaterSurface,
};
use vegetation_shaders::wesl::hash::value_noise_2;

const PROBE: f32 = 8.; // Inside Ground's ten metre dependency halo.
const GRID: u32 = 12;

pub(crate) fn dress_banks<'a>(
	patch: &mut Patch,
	world: u32,
	fills: impl Iterator<Item = &'a WaterFill>,
	sample: impl FnMut(Vec2) -> Samples,
) -> Result<(), Pending> {
	let center = origin(patch.owner) + SIDE * 0.5;
	let mut rivers = Vec::new();
	for fill in fills {
		let WaterSurface::Hydro { complex } = &fill.surface else { continue };
		for node in &complex.hydrology {
			// Cheap conservative rejection before any composed height queries.
			if node.river_section.is_some()
				&& node.river_topology.is_some()
				&& node.primitive.phi(center) <= SIDE * std::f32::consts::FRAC_1_SQRT_2 + PROBE
			{
				rivers.push(node);
			}
		}
	}
	// Adjacent Durham cells publish copies of the same reach. Stable topology
	// also breaks ties between equidistant segments at a bend.
	let address = |n: &&HydroNode| n.river_topology.map(|t| (n.body_key, t.reach, t.endpoints));
	rivers.sort_unstable_by_key(address);
	rivers.dedup_by_key(|n| address(n));
	survey(patch, world, &rivers, sample)
}

/// Look along the local bank normal. Skip confluences, caps and the central
/// passage. The footprint margin includes the entire candidate block.
fn bank_normal(rivers: &[&HydroNode], p: Vec2, margin: f32) -> Option<Vec2> {
	let mut selected = None;
	let mut nearest = f32::INFINITY;
	let mut reach = None;
	for node in rivers {
		let HydroFootprint::Reach(segment) = &node.primitive.footprint else { continue };
		let Some(topology) = node.river_topology else { continue };
		if node.phi(p) > PROBE {
			continue;
		}
		if reach.is_some_and(|id| id != topology.reach) {
			return None;
		}
		reach = Some(topology.reach);
		let (t, cross) = segment.frame(p);
		let length = segment.a.distance(segment.b);
		for (end, distance) in topology.endpoints.iter().zip([t * length, (1. - t) * length]) {
			if matches!(end, RiverJunction::Graph(_)) && distance < 16. {
				return None;
			}
		}
		if t <= 0. || t >= 1. || cross.abs() >= nearest {
			continue;
		}
		nearest = cross.abs();
		let radius = node.reach_half_width(p);
		let axis = (segment.b - segment.a).normalize_or_zero();
		selected =
			(nearest > (0.2 * radius).max(3.) + margin).then_some(axis.perp() * cross.signum());
	}
	selected
}

fn survey(
	patch: &mut Patch,
	world: u32,
	rivers: &[&HydroNode],
	mut sample: impl FnMut(Vec2) -> Samples,
) -> Result<(), Pending> {
	if rivers.is_empty() {
		return Ok(());
	}
	// Address by owner and subcell, never by fill index, segment or survivor count.
	let base = origin(patch.owner);
	let offset = Vec2::new(rand(world, 43), rand(world, 44)) * 512.;
	for i in 0..GRID * GRID {
		let mut id = FeatureId {
			world,
			owner: patch.owner,
			recipe: Recipe::Shore,
			candidate: 0x8000_0000 | i,
		};
		let seed = id.seed();
		let grid = Vec2::new((i % GRID) as f32, (i / GRID) as f32);
		let jitter = Vec2::new(rand(seed, 1), rand(seed, 2));
		let mut dry = base + (grid + 0.13 + jitter * 0.74) * (SIDE / GRID as f32);
		let Some(out) = bank_normal(rivers, dry, 0.) else { continue };
		// A continuous field leaves open runs between deposits. Thin the
		// survey before probing terrain, retaining each surviving site's
		// address and the same support checks on both sides of a seam.
		let deposit = value_noise_2(dry / 33. + offset);
		if rand(seed, 8) > ((deposit - 0.27) * 2.3).clamp(0.09, 0.95) {
			continue;
		}
		if sample(dry)?.water.is_some() {
			continue;
		}
		let mut wet = dry - PROBE * out;
		let Some(mut level) = sample(wet)?.water else { continue };
		// Refine to a metre, keeping the wet sample's actual (possibly
		// negative, sloping or blended) resting level for the shader.
		for _ in 0..3 {
			let mid = dry.lerp(wet, 0.5);
			if let Some(w) = sample(mid)?.water {
				(wet, level) = (mid, w);
			} else {
				dry = mid;
			}
		}
		let size = 0.69 + 0.61 * rand(seed, 3);
		let half = if rand(seed, 4) < 0.34 {
			id.recipe = Recipe::Shelf;
			Vec3::new(3.7, 1.15, 1.47)
		} else {
			Vec3::new(1.5, 0.84 + 0.69 * rand(seed, 5), 1.15)
		} * size;
		let point = dry + out * half.z;
		if owner(point) != patch.owner
			|| bank_normal(rivers, point, half.length()).is_none()
			|| patch.blocks.iter().any(|b| b.contains_xz(point, half.z))
		{
			continue;
		}
		let site = Site {
			id,
			point,
			half,
			yaw: out.perp().to_angle() + 0.24 * (rand(seed, 6) - 0.5),
			dip: 0.12 * (rand(seed, 7) - 0.5),
			tone: crate::formation::lithology(world, point),
		};
		// The same dry center, four dry supports, burial and slope checks as
		// inland blocks. Rejected or overflowing sites leave prior blocks alone.
		let count = patch.blocks.len();
		patch.plant(site, &mut sample)?;
		if let Some(rock) = patch.blocks.get_mut(count) {
			rock.water_level = Some(level);
		}
	}
	Ok(())
}

#[cfg(test)]
mod tests;
