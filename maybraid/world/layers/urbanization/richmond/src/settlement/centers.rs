//! Compare fitted candidates across cell seams. Querying candidates instead
//! of accepted settlements avoids recursion and makes discovery order immaterial.
use super::*;
use urbanization_cells::UrbanizationExtent;
use urbanization_developments::cell_salt;

const CENTER_DISTANCE: f32 = 900.;

struct Candidate<G>(Settlement<G>);

impl<G> Candidate<G> {
	// A complete market block beats a solitary development. Use a stable
	// spatial tie break, including the ID in case two salts coincide.
	fn rank(&self, id: Id) -> impl Ord {
		(self.0.compactness(), cell_salt(self.0.anchor.cell()), id)
	}
}

impl<G: RichmondGround> hcsg::GenerationScheme for Candidate<G> {
	lod::hcsg_index_scale!(crate::storage::COLUMN_INDEX_SCALE);

	fn original_ids_for(cx: &mut GenerationContext, region: Aabb3d) -> Vec<OriginalId> {
		cx.original_ids_for::<DevelopmentSite>(region)
	}

	/// An authored site plans on its own level, dry ground; a procedural one
	/// on `G`, and has no development without ground under its center.
	fn build_with_id(cx: &mut GenerationContext, id: Id) -> Option<(Self, Aabb3d)> {
		let (site, bounds) = cx.get_or_generate_stored::<DevelopmentSite>(id)?;
		if !site.is_filled() {
			return Some((Self(Settlement::single(RichmondDevelopment::Empty(site.cell))), bounds));
		}
		if let Some(authored) = &site.authored {
			let fitted = Settlement::fit(&site, &authored.config, &mut authored.clone());
			return Some((Self(fitted), bounds));
		}
		let config = cx.get::<DevelopmentConfig>(Id::Universal)?;
		let mut ground = GroundCells::<G>::generate(cx, bounds);
		let center = cell_center_xz(site.cell);
		ground.height_at(center.x, center.y)?;
		Some((Self(Settlement::fit(&site, &config, &mut ground)), bounds))
	}
}

impl<G: RichmondGround> hcsg::GenerationScheme for Settlement<G> {
	lod::hcsg_index_scale!(crate::storage::COLUMN_INDEX_SCALE);

	fn original_ids_for(cx: &mut GenerationContext, region: Aabb3d) -> Vec<OriginalId> {
		cx.original_ids_for::<DevelopmentSite>(region)
	}

	fn build_with_id(cx: &mut GenerationContext, id: Id) -> Option<(Self, Aabb3d)> {
		if id == Id::from_cell(nine_locks::reservation()) {
			let config = cx.get::<DevelopmentConfig>(Id::Universal)?;
			let authored = cx.get::<crate::AuthoredDevelopments>(Id::Universal).unwrap_or_default();
			if let Some((cell, seed)) = crate::developments::site::city_site(&config, &authored)
				.filter(|(cell, _)| *cell == nine_locks::reservation())
			{
				let bounds = crate::column_bounds(cell);
				let mut ground = GroundCells::<G>::generate(cx, bounds);
				return nine_locks::fit(seed, &mut ground).map(|city| (city, bounds));
			}
		}
		if id == Id::from_cell(three_markets::reservation()) {
			let config = cx.get::<DevelopmentConfig>(Id::Universal)?;
			let authored = cx.get::<crate::AuthoredDevelopments>(Id::Universal).unwrap_or_default();
			if let Some((cell, seed)) = crate::developments::site::city_site(&config, &authored) {
				let bounds = crate::column_bounds(cell);
				let mut ground = GroundCells::<G>::generate(cx, bounds);
				return three_markets::fit(seed, &mut ground).map(|city| (city, bounds));
			}
		}
		let (candidate, bounds) = cx.get_or_generate_stored::<Candidate<G>>(id)?;
		let site = cx.get_or_generate::<DevelopmentSite>(id)?;
		if site.neighborhood.is_some() && candidate.0.anchor.is_filled() {
			let at = cell_center_xz(site.cell);
			let region = UrbanizationExtent::xz_radius_aabb(vec3(at.x, 0., at.y), CENTER_DISTANCE);
			for OriginalId(other) in cx.original_ids_for::<DevelopmentSite>(region) {
				if other == id {
					continue;
				}
				let Some(rival) = cx.get_or_generate::<DevelopmentSite>(other) else { continue };
				if rival.neighborhood.is_none()
					|| !rival.is_filled()
					|| at.distance_squared(cell_center_xz(rival.cell))
						>= CENTER_DISTANCE * CENTER_DISTANCE
				{
					continue;
				}
				let Some(rival) = cx.get_or_generate::<Candidate<G>>(other) else { continue };
				if rival.0.anchor.is_filled() && rival.rank(other) > candidate.rank(id) {
					return Some((Self::single(RichmondDevelopment::Empty(site.cell)), bounds));
				}
			}
		}
		// Only the winning settlement needs detailed ground samples for housing.
		let mut result = Self {
			city: None,
			anchor: candidate.0.anchor.clone(),
			links: candidate.0.links.clone(),
			courts: Vec::new(),
			outskirts: Vec::new(),
			footpaths: Arc::default(),
			perimeter: None,
		};
		if !result.links.is_empty() {
			let mut ground = GroundCells::<G>::generate(cx, bounds);
			result.courts = result.fit_courts(&mut ground);
			result.perimeter = result.fit_perimeter(&mut ground);
			// Houses and paths both follow the same finished terrain.
			let pads = Self::merge_pads(result.anchor.cell(), [&result]);
			result.outskirts = result.fit_outskirts(&pads, &mut ground);
			result.connect_yards(&pads, &mut ground);
		}
		Some((result, bounds))
	}
}
