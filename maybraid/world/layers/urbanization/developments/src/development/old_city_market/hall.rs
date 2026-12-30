//! A single covered market hall on the edge of a square. Plan its earthwork
//! alongside the stalls, but defer the expensive mixed-use fit until build.

use bevy_math::{Vec2, Vec3};
use bevy_shape::Aabb3d;
use buildings::{Confines, Fit, LesHallesParameterized};
use procedural_common::{Bounds2, NoiseParams, SeededHash};

use super::{bounds_contains, cuts_strip, OldCityMarket, OldCityMarketTier};
use crate::{
	bounds_intersect, yawed_plan_aabb_extent, DevelopmentFinish, DevelopmentFinishRole, LesHalles,
	PadParams, PadPlan, SiteGround,
};

const HALF_SIDE: f32 = 18.;
const FORECOURT: f32 = 6.;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct HallLot {
	center: Vec2,
	seed: u32,
}

impl OldCityMarket {
	pub fn halls(&self) -> impl Iterator<Item = &LesHalles> {
		self.nodes.iter().filter_map(|site| site.hall.as_ref())
	}

	pub(super) fn plan_hall(&mut self, ground: &mut impl SiteGround, seed: u32) -> Option<PadPlan> {
		// Prefer the busiest square. Try the quieter ones only if every
		// street out of it is already occupied, wet, or too steep.
		let core = self.nodes.iter().position(|site| site.tier == OldCityMarketTier::Dense)?;
		let bounds = Bounds2::from_xz(
			self.bounds.min.x,
			self.bounds.min.z,
			self.bounds.max.x,
			self.bounds.max.z,
		);
		let half = Vec2::splat(HALF_SIDE);
		let params = PadParams::market();
		let reserve = params.flatten_half(half);
		for index in std::iter::once(core).chain((0..self.nodes.len()).filter(|&i| i != core)) {
			let site = &self.nodes[index];
			for direction in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
				let offset = site.terrace.footprint.x * 0.5 + FORECOURT + HALF_SIDE;
				let center = site.position + direction * offset;
				let lot = Bounds2 { min: center - reserve, max: center + reserve };
				if !bounds_contains(bounds, lot)
					|| self.terraces().any(|terrace| {
						let half = terrace.footprint * 0.5;
						bounds_intersect(
							lot,
							Bounds2 {
								min: terrace.center_xz - half,
								max: terrace.center_xz + half,
							},
						)
					}) || self.corridors().any(|lane| {
					lane.path
						.windows(2)
						.any(|pair| cuts_strip(lot, pair[0], pair[1], lane.half_width))
				}) {
					continue;
				}
				// An uninterrupted footway runs down the middle of two rows
				// to the open arcade. The apron meets the terrace berm.
				if site.buildings.iter().any(|shop| {
					let half =
						yawed_plan_aabb_extent(shop.footprint.x, shop.footprint.y, shop.yaw) * 0.5;
					cuts_strip(
						Bounds2 { min: shop.center_xz - half, max: shop.center_xz + half },
						site.position,
						center,
						0.8,
					)
				}) {
					continue;
				}
				let pad = PadPlan::building_skirt(center, half, 0., site.elevation, params);
				if ground.hydro_overlaps(&pad)
					|| !ground
						.height_upper_on_rect(center, params.influence_half(half), 0.)
						.is_some_and(|height| (height - site.elevation).abs() <= 2.)
				{
					continue;
				}
				self.nodes[index].lot = Some(HallLot { center, seed });
				return Some(pad);
			}
		}
		None
	}
}

impl HallLot {
	pub(super) fn build(self, elevation: f32) -> Option<LesHalles> {
		let base = Vec3::new(self.center.x, elevation, self.center.y);
		let radius = Vec3::new(HALF_SIDE, 0., HALF_SIDE);
		let confines = Confines::from_bounds(Aabb3d::from_min_max(
			base - radius,
			base + radius + Vec3::Y * 18.,
		));
		// Reserve corner stairs to leave each central arcade free. Shops
		// above the arcade and a residence require three floors. Fit once.
		let noise = (0..12)
			.map(|i| NoiseParams {
				seed: (self.seed as i32).wrapping_add(97 * i),
				..NoiseParams::default()
			})
			.find(|&noise| {
				(3..=4).contains(&LesHallesParameterized::sample_monotower_storey_count(
					&confines, noise,
				)) && LesHallesParameterized::sample_monotower(&confines, noise).is_ok_and(
					|shell| shell.shaft_placement == buildings::LesHallesShaftPlacement::Corners,
				)
			})?;
		let (hall, _) = LesHalles::fit_to_confines(&confines, noise).ok()?;
		let finish = DevelopmentFinish::pick_for_role(
			SeededHash::new(self.seed),
			DevelopmentFinishRole::OldCityMarket,
			false,
		);
		Some(hall.map(|building| building.with_finish(finish.wall, finish.roof)))
	}
}

/// Shopkeepers rent the covered edge of the square. Its trim is attached
/// to the market's shared platform and follows the built hall's levels and
/// mapped ground-floor passages. Neither is inferred from the lot.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Arcade {
	center: Vec3,
	half: f32,
	height: f32,
	floors: usize,
	doors: Vec<buildings::MappedOpening>,
}

impl Arcade {
	pub(super) fn from_hall(hall: &LesHalles) -> Option<Self> {
		use buildings::{MapsOpenings, OpeningLabel};
		let floors = &hall.building.tower.floors;
		let ground = floors.first()?.floor_plan();
		let mut doors: Vec<_> = ground
			.openings
			.iter()
			.filter(|(_, opening)| opening.label == OpeningLabel::Passage)
			.filter_map(|(id, _)| ground.gallery.mapped_opening(id).copied())
			.collect();
		doors.sort_by(|a, b| {
			a.face
				.lower_left
				.x
				.total_cmp(&b.face.lower_left.x)
				.then_with(|| a.face.lower_left.z.total_cmp(&b.face.lower_left.z))
		});
		Some(Self {
			center: ground.center_xz,
			half: ground.outer.x * 0.5,
			height: ground.storey_height,
			floors: floors.len(),
			doors,
		})
	}
}

impl building_components::BuildingComponents for Arcade {
	fn panel_nodes_for_level(
		&self,
		_level: lod::scene::LodSceneLevel,
	) -> building_components::Layers<building_components::PanelNode> {
		use bevy::prelude::Color;
		use bevy_math::Quat;
		use building_components::{Layers, PanelGeometry, PanelNode, PanelStyle, Placement};
		use building_shaders::{RECIPE_FABRIC, RECIPE_TERRACOTTA, RECIPE_WOOD};
		use material_ref::MaterialRef;
		use std::f32::consts::FRAC_PI_2;
		let chestnut = MaterialRef::named(RECIPE_WOOD)
			.with_palette([Color::srgb_u8(105, 58, 37), Color::srgb_u8(58, 33, 26)]);
		let tiles = MaterialRef::named(RECIPE_TERRACOTTA)
			.with_palette([Color::srgb_u8(175, 64, 35), Color::srgb_u8(122, 49, 28)]);
		let cloth = MaterialRef::named(RECIPE_FABRIC)
			.with_palette([Color::srgb_u8(162, 31, 51), Color::srgb_u8(247, 178, 65)]);
		let mut out = Layers::new();
		let mut add = |placement, finish: &MaterialRef| {
			out.push_free(
				PanelNode::new(PanelStyle::Flat, PanelGeometry::rectangle(), placement)
					.with_material(finish.clone()),
			);
		};
		let top = self.height * self.floors as f32;
		for side in 0..4 {
			let yaw = side as f32 * FRAC_PI_2;
			let face = |x, y, projection| {
				Placement::new(
					self.center
						+ Quat::from_rotation_y(yaw) * Vec3::new(x, y, -self.half - projection),
					yaw,
				)
			};
			// A broad tiled shade at the arcade, then thinner projecting
			// bands at each upper floor. No posts along the walking line.
			for floor in 1..self.floors {
				let y = self.height * floor as f32;
				let (run, fall) = if floor == 1 { (1.65_f32, 0.45_f32) } else { (0.55, 0.15) };
				add(
					face(-self.half, y + 0.10, 0.)
						.with_pitch(-fall.atan2(run))
						.with_scale(Vec3::new(2. * self.half, 0.25, run.hypot(fall))),
					&tiles,
				);
				add(
					face(-self.half, y - fall - 0.10, run)
						.with_pitch(FRAC_PI_2)
						.with_scale(Vec3::new(2. * self.half, 0.36, 0.20)),
					&chestnut,
				);
			}
			for sign in [-1., 1.] {
				let x = sign * (self.half - 0.25);
				add(
					face(x - 0.22, 0., 0.14)
						.with_pitch(FRAC_PI_2)
						.with_scale(Vec3::new(0.44, 0.8, top)),
					&chestnut,
				);
				add(
					face(x - 0.58, self.height + 0.55, 0.70)
						.with_pitch(FRAC_PI_2)
						.with_scale(Vec3::new(1.16, 0.1, top - self.height - 1.1)),
					&cloth,
				);
				add(
					face(x - 0.63, top - 0.52, 0.).with_scale(Vec3::new(1.26, 0.36, 0.82)),
					&chestnut,
				);
			}
		}
		// Frame real passages with projecting valances and paired jambs.
		for opening in &self.doors {
			let (left, right, ..) = opening.endpoint_corners();
			let normal = Vec3::new(opening.orientation.x, 0., opening.orientation.y);
			let tangent = normal.cross(Vec3::Y);
			let yaw = (-normal.x).atan2(-normal.z);
			let center = left.midpoint(right);
			let half = left.distance(right) * 0.5;
			let y = self.height - 0.38;
			for x in [-half - 0.37, half + 0.13] {
				add(
					Placement::new(center + tangent * x + normal * 0.24, yaw)
						.with_pitch(FRAC_PI_2)
						.with_scale(Vec3::new(0.24, 0.8, y)),
					&chestnut,
				);
			}
			let span = 2. * half + 1.3;
			let root = center - tangent * (span * 0.5) + normal * 1.62 + Vec3::Y * y;
			add(
				Placement::new(root, yaw)
					.with_pitch(-0.12)
					.with_scale(Vec3::new(span, 0.12, 1.1)),
				&cloth,
			);
			add(
				Placement::new(root + normal * 1.09 - Vec3::Y * 0.31, yaw)
					.with_pitch(FRAC_PI_2)
					.with_scale(Vec3::new(span, 0.12, 0.18)),
				&cloth,
			);
		}
		out
	}
}
