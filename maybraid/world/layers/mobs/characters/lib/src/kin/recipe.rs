//! Saved choices are independent of mesh order, asset paths and menu positions.
use serde::{Deserialize, Serialize};

macro_rules! options {
    ($name:ident: $($variant:ident),+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $name { $($variant),+ }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub fn label(self) -> &'static str {
                match self { $(Self::$variant => stringify!($variant)),+ }
            }
            pub fn cycle(self, delta:i32) -> Self {
                let i = Self::ALL.iter().position(|v| *v == self).unwrap();
                Self::ALL[(i as i64 + i64::from(delta)).rem_euclid(Self::ALL.len() as i64) as usize]
            }
        }
    }
}

/// Quantize only the cache key. Read the four names used in older saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct Volume(u8);
impl Default for Volume {
	fn default() -> Self {
		Self(22)
	}
}
impl<'de> Deserialize<'de> for Volume {
	fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
		#[derive(Deserialize)]
		#[serde(untagged)]
		enum Saved {
			Percent(u8),
			Old(String),
		}
		Ok(match Saved::deserialize(d)? {
			Saved::Percent(n) => Self(n.min(100)),
			Saved::Old(s) => Self(match s.as_str() {
				"slim" => 0,
				"regular" => 22,
				"full" => 63,
				"large" => 100,
				_ => return Err(serde::de::Error::custom("unknown Kin size")),
			}),
		})
	}
}
impl Volume {
	pub fn fraction(self) -> f32 {
		self.0 as f32 / 100.
	}
	pub fn adjust(&mut self, by: f32) -> bool {
		if !by.is_finite() {
			return false;
		}
		let n = ((self.fraction() + by).clamp(0., 1.) * 100.).round() as u8;
		let changed = n != self.0;
		self.0 = n;
		changed
	}
	pub(super) fn amount(self) -> f32 {
		(self.0 as f32 - 22.) / 78.
	}
}

options!(Cut: Base, Vesper, Thorn, Barley, Kestrel, Reed, Cicada, Worn);
impl Cut {
	pub fn garment(mesh: character_items::ClothingMesh) -> Option<Self> {
		use character_items::ClothingMesh::*;
		match mesh {
			VesperTop | VesperBottom => Some(Self::Vesper),
			ThornTop | ThornBottom => Some(Self::Thorn),
			BarleyTop | BarleyBottom => Some(Self::Barley),
			KestrelTop | KestrelBottom => Some(Self::Kestrel),
			ReedTank | ReedShorts => Some(Self::Reed),
			CicadaWrap | CicadaPants => Some(Self::Cicada),
			_ => None,
		}
	}
}

impl Default for Cut {
	fn default() -> Self {
		Self::Base
	}
}

options!(Face: Neri, Seren, Orr);
options!(Hair: Ponytail, Bun, Swept, Braids, Afro, Puffs, Bald);
options!(Eyes: Natural, Almond, Round, Narrow);
options!(Nose: Natural, Broad, High, Short);
options!(Beard: None, Moustache, Pointed, Full);
impl Default for Eyes {
	fn default() -> Self {
		Self::Natural
	}
}
impl Default for Nose {
	fn default() -> Self {
		Self::Natural
	}
}
impl Default for Beard {
	fn default() -> Self {
		Self::None
	}
}
options!(Cape: Draped, Windblown);
options!(Clasp: River, Star, Tassel, None);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Shape {
	#[serde(default)]
	pub upper: Cut,
	#[serde(default)]
	pub lower: Cut,
	#[serde(default)]
	pub head_size: Volume,
	#[serde(default)]
	pub chest: Volume,
	#[serde(default)]
	pub belly: Volume,
	#[serde(default)]
	pub hips: Volume,
	#[serde(default)]
	pub butt: Volume,
	#[serde(default)]
	pub back: Volume,
	#[serde(default)]
	pub eyes: Eyes,
	#[serde(default)]
	pub nose: Nose,
	#[serde(default)]
	pub beard: Beard,
	pub face: Face,
	pub hair: Hair,
	pub cape: Cape,
	pub clasp: Clasp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dyes {
	pub skin: [u8; 3],
	pub hair: [u8; 3],
	pub coat: [u8; 3],
	pub cape: [u8; 3],
	pub lining: [u8; 3],
	pub trim: [u8; 3],
	pub trousers: [u8; 3],
	pub sash: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KinRecipe {
	pub shape: Shape,
	pub dyes: Dyes,
}

impl Default for KinRecipe {
	fn default() -> Self {
		Self::example(0)
	}
}
impl KinRecipe {
	pub fn dressed() -> Self {
		let mut recipe = Self::default();
		recipe.shape.upper = Cut::Worn;
		recipe.shape.lower = Cut::Worn;
		recipe
	}
	/// Resolve the visible layers independently. Explicit styling survives bag changes.
	pub fn fitted(mut self, worn: &[character_items::ClothingMesh]) -> Self {
		use character_items::{ClothingKind, ClothingMesh as Mesh};
		let mut top = Cut::Base;
		let mut bottom = Cut::Base;
		for &item in worn {
			if let Some(cut) = Cut::garment(item) {
				if item.kind() == ClothingKind::Upper {
					top = cut;
				} else {
					bottom = cut;
				}
				continue;
			}
			// Legacy saves predate modular clothing identities.
			match item.kind() {
				ClothingKind::Upper => {
					top = match item {
						Mesh::TankTop => Cut::Kestrel,
						Mesh::FittedCoat => Cut::Thorn,
						_ => Cut::Barley,
					}
				}
				ClothingKind::Lower => {
					bottom = if item == Mesh::Pants { Cut::Kestrel } else { Cut::Barley }
				}
				ClothingKind::Full => {
					top = Cut::Vesper;
					bottom = Cut::Barley;
				}
				ClothingKind::Footwear => {}
			}
		}
		if self.shape.upper == Cut::Worn {
			self.shape.upper = top;
		}
		if self.shape.lower == Cut::Worn {
			self.shape.lower = bottom;
		}
		self
	}
	pub fn example(index: u8) -> Self {
		let i = usize::from(index % 3);
		let shape = Shape {
			upper: Cut::Base,
			lower: Cut::Base,
			head_size: Volume::default(),
			chest: Volume::default(),
			belly: Volume::default(),
			hips: Volume::default(),
			butt: Volume::default(),
			back: Volume::default(),
			eyes: Eyes::default(),
			nose: Nose::default(),
			beard: if i == 2 { Beard::Pointed } else { Beard::None },
			face: Face::ALL[i],
			hair: Hair::ALL[i],
			cape: if i == 1 { Cape::Windblown } else { Cape::Draped },
			clasp: Clasp::ALL[i],
		};
		let [skin, hair, coat, cape, lining, trim, trousers, sash] = [
			[0xc8754c, 0x35273c, 0x434467, 0xce4431, 0x873547, 0xef6d3b, 0xedc7a6, 0x347787],
			[0xaa6849, 0x252338, 0x434467, 0x386a73, 0x274057, 0xc37c52, 0xedc7a6, 0x396573],
			[0x945a43, 0x726057, 0x293c49, 0x62637b, 0x473751, 0xb9916a, 0xedc7a6, 0x347787],
		][i]
			.map(|hex: u32| [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8]);
		Self { shape, dyes: Dyes { skin, hair, coat, cape, lining, trim, trousers, sash } }
	}
}
