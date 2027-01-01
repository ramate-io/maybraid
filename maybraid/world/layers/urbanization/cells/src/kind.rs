//! Urbanization kinds and per-kind development recipes.

/// Discovery parcels have one owner. Legacy kits are only available to
/// Richmond's explicitly authored and standalone lattice sites.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UrbanDevelopmentKind {
	Empty,
	Bourse,
	Halles,
	Fold,
	Choir,
	Raincourt,
	OldCity,
	LoomGate,
	BlackWeir,
	Meridian,
	Eclipse,
	PalmCourt,
	IronHall,
	SaffronExchange,
	TwoSuns,
}

/// Well-known urbanization layer for a 1600 m cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UrbanizationKind {
	None,
	MixedAgeCity,
	ModernCity,
	RuralLife,
	Townships,
	Frontier,
	Colony,
}

/// One development bucket: an [`UrbanDevelopmentKind`] plus throw weight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeightedDevelopment {
	pub kind: UrbanDevelopmentKind,
	pub weight: f32,
}

/// Bucket-Throw recipe for one urbanization kind.
#[derive(Debug, Clone, PartialEq)]
pub struct UrbanizationRecipe {
	pub kind: UrbanizationKind,
	pub developments: Vec<WeightedDevelopment>,
}

impl UrbanizationKind {
	pub const ALL: &[Self] = &[
		Self::None,
		Self::MixedAgeCity,
		Self::ModernCity,
		Self::RuralLife,
		Self::Townships,
		Self::Frontier,
		Self::Colony,
	];

	pub fn as_kebab(self) -> &'static str {
		match self {
			Self::None => "none",
			Self::MixedAgeCity => "mixed-age-city",
			Self::ModernCity => "modern-city",
			Self::RuralLife => "rural-life",
			Self::Townships => "townships",
			Self::Frontier => "frontier",
			Self::Colony => "colony",
		}
	}

	pub fn from_kebab(name: &str) -> Option<Self> {
		let key = name.trim().to_ascii_lowercase();
		Self::ALL.iter().copied().find(|kind| kind.as_kebab() == key)
	}

	/// Relative-weight recipe used when filling guillotine leaves.
	///
	/// [`UrbanizationKind::None`] returns an empty recipe (selection short-circuits
	/// before guillotine; the recipe is unused).
	pub fn recipe(self) -> UrbanizationRecipe {
		use UrbanDevelopmentKind::*;
		let developments = match self {
			Self::None => Vec::new(),
			// Keep the empty bucket first and preserve each total (including
			// Frontier's 0.98) so the same seeded parcels request construction.
			Self::RuralLife => {
				vec![w(Empty, 0.78), w(OldCity, 0.10), w(IronHall, 0.07), w(Choir, 0.05)]
			}
			Self::Townships => vec![
				w(Empty, 0.35),
				w(OldCity, 0.18),
				w(Raincourt, 0.14),
				w(SaffronExchange, 0.15),
				w(Halles, 0.10),
				w(IronHall, 0.08),
			],
			Self::Frontier => vec![
				w(Empty, 0.45),
				w(Fold, 0.14),
				w(BlackWeir, 0.16),
				w(TwoSuns, 0.12),
				w(IronHall, 0.11),
			],
			Self::Colony => vec![
				w(Empty, 0.28),
				w(Raincourt, 0.12),
				w(Meridian, 0.14),
				w(Choir, 0.10),
				w(Fold, 0.09),
				w(Bourse, 0.11),
				w(Eclipse, 0.08),
				w(Halles, 0.08),
			],
			Self::MixedAgeCity => vec![
				w(Empty, 0.18),
				w(OldCity, 0.12),
				w(SaffronExchange, 0.12),
				w(Bourse, 0.10),
				w(Halles, 0.10),
				w(Choir, 0.10),
				w(TwoSuns, 0.10),
				w(Eclipse, 0.08),
				w(IronHall, 0.10),
			],
			Self::ModernCity => vec![
				w(Empty, 0.22),
				w(LoomGate, 0.14),
				w(PalmCourt, 0.14),
				w(BlackWeir, 0.12),
				w(Meridian, 0.10),
				w(Bourse, 0.10),
				w(IronHall, 0.10),
				w(Eclipse, 0.08),
			],
		};
		UrbanizationRecipe { kind: self, developments }
	}
}

fn w(kind: UrbanDevelopmentKind, weight: f32) -> WeightedDevelopment {
	WeightedDevelopment { kind, weight }
}

#[cfg(test)]
mod tests {
	use super::*;
	use anyhow::Result;

	#[test]
	fn kebab_round_trips_every_kind() -> Result<()> {
		assert_eq!(UrbanizationKind::ALL.len(), 7);
		for kind in UrbanizationKind::ALL {
			let name = kind.as_kebab();
			assert_eq!(UrbanizationKind::from_kebab(name), Some(*kind));
		}
		assert!(UrbanizationKind::from_kebab("not-a-kind").is_none());
		Ok(())
	}

	#[test]
	fn none_recipe_is_empty() -> Result<()> {
		assert!(UrbanizationKind::None.recipe().developments.is_empty());
		Ok(())
	}

	#[test]
	fn discovery_keeps_parcel_occupancy() -> Result<()> {
		use UrbanizationKind::*;
		for (kind, empty, total) in [
			(RuralLife, 0.78, 1.),
			(Townships, 0.35, 1.),
			(Frontier, 0.45, 0.98),
			(Colony, 0.28, 1.),
			(MixedAgeCity, 0.18, 1.),
			(ModernCity, 0.22, 1.),
		] {
			let recipe = kind.recipe();
			let buckets = &recipe.developments;
			assert_eq!(buckets.first(), Some(&w(UrbanDevelopmentKind::Empty, empty)));
			assert!(buckets[1..]
				.iter()
				.all(|b| b.kind != UrbanDevelopmentKind::Empty && b.weight > 0.));
			assert!((buckets.iter().map(|b| b.weight).sum::<f32>() - total).abs() < 1e-6);
		}
		Ok(())
	}
}
