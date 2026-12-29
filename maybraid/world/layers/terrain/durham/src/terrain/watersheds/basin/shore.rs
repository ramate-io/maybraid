//! Regional bank dimensions in metres. The broad valley grade excavates the
//! floodplain. This local apron only grades the bank back into that terrain.

use bevy::prelude::*;
use procedural_common::{SeededHash, Smoothstep01};
use terrain_stamps::RegionNoise;
use terrain_watersheds::{
	nodes_from_polyline, BasinPlan, BasinReach, Ellipse, HydroBackfill, HydroElevation,
	HydroFootprint, HydroNode, HydroParams, HydroPrimitive, RadialBowl, RimBackfill,
};

pub(super) struct Shore {
	pub params: HydroParams,
	pub backfill: HydroBackfill,
}

/// End members for a continuous transition from exposed rock to deposited sediment.
#[derive(Clone, Copy)]
struct Bank {
	sediment: f32,
	rim: f32,
	apron: f32,
	gravel_band: f32,
	gravel_height: f32,
}

impl Bank {
	const ROCK: Self =
		Self { sediment: 0.0, rim: 14.0, apron: 48.0, gravel_band: 12.0, gravel_height: 1.5 };
	const ALLUVIUM: Self =
		Self { sediment: 1.0, rim: 40.0, apron: 176.0, gravel_band: 60.0, gravel_height: 4.0 };

	fn at(sediment: f32) -> Self {
		let rock = Self::ROCK;
		let fill = Self::ALLUVIUM;
		Self {
			sediment,
			rim: rock.rim.lerp(fill.rim, sediment),
			apron: rock.apron.lerp(fill.apron, sediment),
			gravel_band: rock.gravel_band.lerp(fill.gravel_band, sediment),
			gravel_height: rock.gravel_height.lerp(fill.gravel_height, sediment),
		}
	}
}

impl Shore {
	const GRAVEL_SALT: u32 = 0x5A0E;
	const WIDTH_SALT: u32 = 0xB41C;
	const SEDIMENT_SALT: u32 = 0x5ED1;
	const BANK_ROUGHNESS: f32 = 1.25;
	const MAX_BLEND: f32 = 12.0;
	const CHANNEL_CLEARANCE: f32 = 3.0;

	fn new(seed: u32, relief: f32, bank: Bank) -> Self {
		// Widths are upper limits for sediment deposition, not an
		// excavation mandate. Keep the outer reserve unchanged.
		const MIN_ROCK_FRACTION: f32 = 0.5;
		const MIN_FILL_FRACTION: f32 = 0.75;

		let low = MIN_ROCK_FRACTION.lerp(MIN_FILL_FRACTION, bank.sediment);
		let span = low.lerp(1.0, SeededHash::new(seed).unit(Self::WIDTH_SALT));
		let mut params = HydroParams::default();
		params.rim.lift *= relief;
		params.rim.width = bank.rim * span;
		params.rim.minimum_containment = true;
		params.apron.width = bank.apron * span;
		params.shore_blend = Self::MAX_BLEND.min(params.rim.width * 0.5);
		params.rim_apron_blend = params.shore_blend;
		params.rim_height =
			RegionNoise::from_seed(seed, bank.apron.recip(), Self::BANK_ROUGHNESS * relief);
		let backfill = HydroBackfill::ExposedRim(RimBackfill {
			noise: RegionNoise::from_seed(
				seed ^ Self::GRAVEL_SALT,
				bank.gravel_band.recip(),
				bank.gravel_height * relief,
			),
			band: bank.gravel_band,
			add_only: true,
		});
		Self { params, backfill }
	}

	/// All lobes share one world-space field, including the shores of dry islands.
	pub fn lake(seed: u32, key: u64) -> Self {
		const SHORE_WAVELENGTH: f32 = 250.0;
		const SHORE_WARP: f32 = 22.0;
		let seed = seed ^ key as u32;
		let sediment = SeededHash::new(seed).unit(Self::SEDIMENT_SALT);
		let mut bank = Bank::at(sediment);
		bank.gravel_height = RimBackfill::beach_amplitude(bank.gravel_band);
		let mut shore = Self::new(seed, 1.0, bank);
		shore.params.boundary_noise =
			Some(RegionNoise::from_seed(seed, SHORE_WAVELENGTH.recip(), SHORE_WARP));
		shore
	}

	/// Narrow, fast reaches expose rock. A wide, gently falling channel has
	/// more room for point bars. Use one recipe over the whole reach so changes
	/// in tessellation never reset the gravel field.
	fn river(seed: u32, reach: &BasinReach) -> Self {
		const ROCK_GRADE: f32 = 0.025;
		const MATURE_HALF_WIDTH: f32 = 100.0;
		let length: f32 = reach.path.windows(2).map(|p| p[0].distance(p[1])).sum();
		let drop = reach.levels.first().zip(reach.levels.last()).map_or(0.0, |(a, b)| a - b);
		let gentle = 1.0 - Smoothstep01::eval(drop / (length.max(1.0) * ROCK_GRADE));
		let size = Smoothstep01::eval(reach.channel_half_width / MATURE_HALF_WIDTH);
		let available = 0.35 + 0.65 * reach.sediment;
		let supply = gentle * size * available;
		// Keep a low creek bank while allowing existing cliffs to satisfy
		// the rim. Avoid metre-scale gravel ridges across narrow channels.
		const MAX_BLEND_SHARE: f32 = 0.45;
		const CREEK_RADIUS_M: f32 = 18.0;
		const CREEK_ROUGHNESS: f32 = 0.24;
		let size = Smoothstep01::eval(reach.channel_half_width / CREEK_RADIUS_M);
		let relief = CREEK_ROUGHNESS.lerp(1.0, size);
		let mut shore = Self::new(seed, relief, Bank::at(supply));
		shore.params.shore_blend =
			shore.params.shore_blend.min(reach.channel_half_width * MAX_BLEND_SHARE);
		shore
	}

	pub fn river_nodes(plan: &BasinPlan, reach: &BasinReach) -> Vec<HydroNode> {
		const FULL_SCOUR_TRIBUTARIES: f32 = 2.0;
		let junction = |key| {
			let incoming = plan.reaches.iter().filter(|r| r.to == key).count();
			(incoming.saturating_sub(1) as f32 / FULL_SCOUR_TRIBUTARIES).min(1.0)
		};
		let seed = plan.seed ^ reach.key as u32;
		let shore = Self::river(seed, reach);
		const BANK_INSET_SHARE: f32 = 0.24;
		const BAR_RADIUS_M: f32 = 50.0;
		const BAR_PROBABILITY: f32 = 0.15;
		const BAR_SALT: u32 = 0xbada;
		let bars = reach.channel_half_width >= BAR_RADIUS_M
			&& SeededHash::new(seed).unit(BAR_SALT) < BAR_PROBABILITY;
		let mut nodes = nodes_from_polyline(
			&reach.path,
			&reach.levels,
			reach.channel_half_width,
			reach.depth,
			&shore.params,
			0.0,
			Some(&shore.backfill),
		);
		HydroNode::apply_river_sections(
			&mut nodes,
			&reach.path,
			reach.contributing_area,
			Vec2::new(junction(reach.from), junction(reach.to)),
			seed,
		);
		HydroNode::apply_river_topology(&mut nodes, reach.key, reach.from.0, reach.to.0);
		let body = plan.hydraulic_body_key();
		nodes
			.into_iter()
			.map(|node| {
				let axis = match &node.primitive.footprint {
					HydroFootprint::Reach(r) => r.b - r.a,
					_ => Vec2::ZERO,
				};
				node.with_body_key(body)
					.with_downstream(axis, reach.contributing_area)
					.with_bank_inset(BANK_INSET_SHARE)
					.with_bank_fill(reach.sediment)
					.with_sediment(if bars { reach.sediment } else { 0.0 })
					.with_reserved_clearance(Self::CHANNEL_CLEARANCE)
			})
			.collect()
	}

	/// Child channels also retain the exposed rock of their parent island.
	pub fn island_nodes(child: &BasinPlan, parent: u64) -> Vec<HydroNode> {
		const POND_NOISE: f32 = 0.26;
		let mut nodes = Vec::new();
		for pond in child.points.iter().filter(|p| p.lake_group.is_some()) {
			let mut shore = Self::new(child.seed, 1.0, Bank::ROCK);
			shore.params.boundary_noise = Some(RegionNoise::from_seed(
				child.seed,
				pond.radii.x.recip(),
				pond.radii.y * POND_NOISE,
			));
			nodes.push(
				HydroNode::new(
					HydroPrimitive {
						footprint: HydroFootprint::Ellipse(Ellipse {
							center: pond.position,
							radii: pond.radii,
							rotation: pond.rotation,
						}),
						elevation: HydroElevation::Radial(RadialBowl {
							surface: pond.surface,
							center_depth: pond.depth,
						}),
						influence_pad: 0.0,
					},
					shore.params,
					0.0,
				)
				.with_body_key(child.hydraulic_body_key())
				.with_backfill(shore.backfill)
				.with_reserved_clearance(Self::CHANNEL_CLEARANCE),
			);
		}
		for r in &child.reaches {
			nodes.extend(Self::river_nodes(child, r));
		}
		for node in &mut nodes {
			node.receiving_body = Some(parent);
		}
		nodes
	}
}
