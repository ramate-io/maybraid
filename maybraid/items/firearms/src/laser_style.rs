//! Visual identity on a laser's weapon. Independent of the collision and damage spec.

use bevy::prelude::*;

/// Discriminants are shared with the ribbon shader.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum LaserFamily {
	Needle = 0,
	Braid = 1,
	Flame = 2,
	Arc = 3,
	Spectral = 4,
	Filigree = 5,
}

impl LaserFamily {
	pub const ALL: [Self; 6] =
		[Self::Needle, Self::Braid, Self::Flame, Self::Arc, Self::Spectral, Self::Filigree];
}

/// Solid keeps a single pigment, with the same highlights and motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum LaserPalette {
	Solid,
	Multicolor,
}

/// Insert alongside [`crate::Weapon`] to override the beam's appearance at ignition.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct LaserStyle {
	pub family: LaserFamily,
	pub palette: LaserPalette,
	pub color: Color,
	pub accent: Color,
	/// Multiplier on the visual radius.
	pub width: f32,
	/// Secondary ribbons (1–3), separate from the straight firing line.
	pub strands: u32,
	/// Turns per metre.
	pub winding: f32,
	pub turbulence: f32,
	/// Pulse frequency in Hz.
	pub rate: f32,
	/// Wake and release lifetime in seconds.
	pub persistence: f32,
	/// Stable phase variation in `0..=100`.
	pub seed: f32,
}

impl Default for LaserStyle {
	fn default() -> Self {
		Self::preset(LaserFamily::Needle)
	}
}

impl LaserStyle {
	pub const fn with_palette(mut self, palette: LaserPalette) -> Self {
		self.palette = palette;
		self
	}

	pub const fn authored(family: LaserFamily, color: Color) -> Self {
		Self { color, ..Self::preset(family) }
	}

	/// Reference looks shared by the firing range and the catalog generator.
	pub const fn preset(family: LaserFamily) -> Self {
		let (color, accent, width, strands, winding, rate, persistence) = match family {
			LaserFamily::Needle => {
				(Color::hsl(351., 1., 0.56), Color::hsl(30., 1., 0.67), 0.75, 1, 0.20, 2.8, 0.11)
			}
			LaserFamily::Braid => {
				(Color::hsl(178., 1., 0.46), Color::hsl(230., 1., 0.65), 1., 3, 0.35, 1.4, 0.20)
			}
			LaserFamily::Flame => {
				(Color::hsl(22., 1., 0.52), Color::hsl(50., 1., 0.62), 1.1, 3, 0.29, 1.9, 0.24)
			}
			LaserFamily::Arc => {
				(Color::hsl(220., 1., 0.59), Color::hsl(185., 1., 0.65), 0.9, 2, 0.38, 3.1, 0.13)
			}
			LaserFamily::Filigree => {
				(Color::hsl(43., 1., 0.56), Color::hsl(319., 1., 0.55), 0.94, 3, 0.44, 1.15, 0.22)
			}
			LaserFamily::Spectral => {
				(Color::hsl(274., 1., 0.63), Color::hsl(327., 1., 0.71), 1., 3, 0.14, 0.8, 0.32)
			}
		};
		Self {
			family,
			palette: LaserPalette::Multicolor,
			color,
			accent,
			width,
			strands,
			winding,
			turbulence: 1.0,
			rate,
			persistence,
			seed: 0.0,
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn authored_color_keeps_the_family_motion() {
		for (index, family) in LaserFamily::ALL.into_iter().enumerate() {
			let preset = LaserStyle::preset(family);
			assert_eq!(preset.family as usize, index);
			let color = Color::srgb(0.8, 0.9, 0.2);
			assert_eq!(LaserStyle::authored(family, color), LaserStyle { color, ..preset });
		}
	}
}
