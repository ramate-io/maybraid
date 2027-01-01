//! Paired relics share their geometry and dimensions across combat and item captures.
mod forge;
use serde::{Deserialize, Serialize};

/// Historical set names for the art gallery and pre-v7 saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MeleePair {
	Tidebreakers,
	RedCourt,
	NightOrchard,
}

impl MeleePair {
	pub const ALL: [Self; 3] = [Self::Tidebreakers, Self::RedCourt, Self::NightOrchard];

	pub const fn name(self) -> &'static str {
		match self {
			Self::Tidebreakers => "Tidebreakers",
			Self::RedCourt => "Red Court",
			Self::NightOrchard => "Night Orchard",
		}
	}

	pub const fn label(self) -> &'static str {
		match self {
			Self::Tidebreakers => "tidebreakers",
			Self::RedCourt => "red-court",
			Self::NightOrchard => "night-orchard",
		}
	}

	pub const fn blades(self) -> [Relic; 2] {
		use Relic::*;
		match self {
			Self::Tidebreakers => [Bellwake, Skate],
			Self::RedCourt => [Kestrel, Regent],
			Self::NightOrchard => [Lantern, Thorn],
		}
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BladeHand {
	Left,
	#[default]
	Right,
}

impl BladeHand {
	pub const fn opposite(self) -> Self {
		match self {
			Self::Left => Self::Right,
			Self::Right => Self::Left,
		}
	}
	pub const fn name(self) -> &'static str {
		match self {
			Self::Left => "Left",
			Self::Right => "Right",
		}
	}
}

/// Resolved at equipment boundaries. The left stick always owns index zero.
pub type BladeHands = [Option<Relic>; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Relic {
	Sickle,
	Spire,
	Bellwake,
	Skate,
	Kestrel,
	Regent,
	Lantern,
	Thorn,
}

#[derive(Clone, Copy, Debug)]
pub struct BladeProfile {
	/// Distances in world metres from the grip. Time in seconds after a hit.
	pub length: f32,
	pub radius: f32,
	pub recovery: f32,
}

impl Relic {
	pub const ALL: [Self; 8] = [
		Self::Bellwake,
		Self::Skate,
		Self::Kestrel,
		Self::Regent,
		Self::Lantern,
		Self::Thorn,
		Self::Sickle,
		Self::Spire,
	];
	pub const fn label(self) -> &'static str {
		match self {
			Self::Sickle => "sickle",
			Self::Spire => "spire",
			Self::Bellwake => "bellwake",
			Self::Skate => "skate",
			Self::Kestrel => "kestrel",
			Self::Regent => "regent",
			Self::Lantern => "lantern",
			Self::Thorn => "thorn",
		}
	}
	pub const ORIGINAL: [Self; 2] = [Self::Sickle, Self::Spire];
	pub const fn name(self) -> &'static str {
		match self {
			Self::Sickle => "Ochre Moon",
			Self::Spire => "Tideglass",
			Self::Bellwake => "Bellwake",
			Self::Skate => "Skate",
			Self::Kestrel => "Kestrel",
			Self::Regent => "Regent",
			Self::Lantern => "Lantern",
			Self::Thorn => "Thorn",
		}
	}
	pub const fn profile(self) -> BladeProfile {
		let (length, radius, recovery) = match self {
			Self::Sickle => (0.98, 0.104, 0.20),
			Self::Spire => (1.26, 0.104, 0.20),
			Self::Bellwake => (0.95, 0.147, 0.29),
			Self::Skate => (1.14, 0.123, 0.25),
			Self::Kestrel => (0.84, 0.108, 0.16),
			Self::Regent => (1.19, 0.071, 0.19),
			Self::Lantern => (1.03, 0.143, 0.24),
			Self::Thorn => (0.92, 0.061, 0.12),
		};
		BladeProfile { length, radius, recovery }
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy::mesh::{Mesh, VertexAttributeValues};

	#[test]
	fn blade_profiles_fit_the_rendered_geometry() {
		let mut seen = std::collections::HashSet::new();
		for blade in Relic::ORIGINAL
			.into_iter()
			.chain(MeleePair::ALL.into_iter().flat_map(MeleePair::blades))
		{
			assert!(seen.insert(blade));
			let mesh = blade.mesh();
			let VertexAttributeValues::Float32x3(points) =
				mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap()
			else {
				panic!("missing position")
			};
			let tip = points.iter().map(|p| p[1]).fold(0_f32, f32::max);
			assert!((tip - blade.profile().length).abs() < 0.001, "{blade:?}");
			assert!(points.iter().flatten().all(|n| n.is_finite()));
			assert!(points.len() < 3000);
		}
	}
}
