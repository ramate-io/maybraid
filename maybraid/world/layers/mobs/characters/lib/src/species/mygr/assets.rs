//! Mygr asset catalog.

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::species::common::assets::{HEAD_ORTHO_BEAR, MOUTH_CANINE_SNOUT};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum MygrHeadMesh {
	#[default]
	OrthoBear,
}

impl MygrHeadMesh {
	pub const VALUES: &'static [Self] = &[Self::OrthoBear];

	pub const fn label(self) -> &'static str {
		"ortho-bear"
	}

	pub const fn path(self) -> crate::assets::AssetPath {
		HEAD_ORTHO_BEAR
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum MygrMouthMesh {
	#[default]
	CanineSnout,
	Igny,
}

impl MygrMouthMesh {
	pub const VALUES: &'static [Self] = &[Self::CanineSnout, Self::Igny];

	pub const fn label(self) -> &'static str {
		match self {
			Self::CanineSnout => "canine-snout",
			Self::Igny => "igny",
		}
	}

	pub const fn path(self) -> crate::assets::AssetPath {
		match self {
			Self::CanineSnout => MOUTH_CANINE_SNOUT,
			Self::Igny => crate::assets::AssetPath::new("characters/snouts/igny_snout.glb"),
		}
	}
}
