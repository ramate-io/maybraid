//! Structural roles keyed by source node ID. Use the growth phase and the
//! original High sampling grid before any empty phase transitions are elided.
//! No posed kit, material, collider, or geometric matching pass is needed.
use bevy::math::Vec3;
use sbs_geometry::{
	sample_max_horizontal_radius_by_azimuth_height, AzimuthHeightBands, BallStickChain,
	BallStickSegment, Hysteresis,
};
use vegetation_components::VegetationComponents;

use crate::{northern_conifer, torch_tree};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WoodRole {
	Trunk,
	Support,
	Branch,
	/// Order within the High branch grid breaks ties in the fallback gate.
	SampledBranch(u16),
	Understory,
	Visual,
}

#[derive(Default)]
pub struct WoodProfile {
	pub roles: Vec<WoodRole>,
	/// Tree-local transverse offset at t=0.5, empty for straight species.
	pub bends: Vec<Vec3>,
}

pub trait GroveWood: VegetationComponents {
	fn wood_profile(&self) -> WoodProfile;
}

impl WoodProfile {
	fn uniform(count: usize, role: WoodRole) -> Self {
		Self { roles: vec![role; count], bends: Vec::new() }
	}

	fn banded<H: Hysteresis>(
		chain: &BallStickChain<H>,
		is_stalk: fn(&H) -> bool,
		bands: AzimuthHeightBands,
	) -> Self {
		let mut profile = Self::uniform(chain.nodes.len(), WoodRole::Visual);
		let mut candidates = Vec::new();
		for (parent, children) in chain.children.iter().enumerate() {
			for &child in children {
				if is_stalk(&chain.hysteresis[parent]) {
					profile.roles[child] = WoodRole::Trunk;
				} else {
					let sample = torch_tree::stick::outermost_horizontal_point(
						chain.nodes[parent].position,
						chain.nodes[child].position,
					);
					candidates.push((child, sample));
				}
			}
		}
		for (index, winner) in
			sample_max_horizontal_radius_by_azimuth_height(&candidates, |c| c.1, bands)
				.into_iter()
				.enumerate()
		{
			profile.roles[winner.item.0] = WoodRole::SampledBranch(index as u16);
		}
		profile
	}
}

macro_rules! banded_wood {
	($module:ident, $($species:ident),+) => {
		$(impl GroveWood for crate::$species {
			fn wood_profile(&self) -> WoodProfile {
				WoodProfile::banded(&self.chain, $module::stick::is_stalk, $module::stick::HIGH_STICK_BANDS)
			}
		})+
	};
}
banded_wood!(
	torch_tree,
	StorybookTree,
	JungleStorybookTree,
	VaseTree,
	RorysHeadTrained,
	PenmarchTorch,
	KamakuraTorch
);
banded_wood!(northern_conifer, FriendsConifer, NorthernConifer, LiamsConifer, TemperateConifer);

impl GroveWood for crate::BraidOakTree {
	fn wood_profile(&self) -> WoodProfile {
		let chain = &self.chain;
		let mut profile =
			WoodProfile::banded(chain, torch_tree::stick::is_stalk, torch_tree::HIGH_STICK_BANDS);
		profile.bends = vec![Vec3::ZERO; chain.nodes.len()];
		for (parent, children) in chain.children.iter().enumerate() {
			for &child in children {
				if profile.roles[child] == WoodRole::Visual {
					continue;
				}
				let segment =
					BallStickSegment { start: &chain.nodes[parent], end: &chain.nodes[child] };
				profile.bends[child] = crate::braid_oak_tree::stick::midpoint_bend(
					&segment,
					&chain.hysteresis[parent],
					self.stick_surface_noise,
				);
			}
		}
		profile
	}
}

macro_rules! banyan_wood {
	($species:ident, $module:ident) => {
		impl GroveWood for crate::$species {
			fn wood_profile(&self) -> WoodProfile {
				use crate::$module::stick::StickLodRole;
				let mut profile = WoodProfile::uniform(self.chain.nodes.len(), WoodRole::Branch);
				for (parent, children) in self.chain.children.iter().enumerate() {
					let role =
						StickLodRole::from_parent_phase(&self.chain.hysteresis[parent].phase);
					for &child in children {
						profile.roles[child] = match role {
							StickLodRole::Trunk => WoodRole::Trunk,
							StickLodRole::Descender => WoodRole::Support,
							StickLodRole::BetweenNodes => WoodRole::Branch,
						};
					}
				}
				profile
			}
		}
	};
}
banyan_wood!(HonuBanyan, honu_banyan);
banyan_wood!(SopesBanyan, sopes_banyan);

impl GroveWood for crate::DatePalm {
	fn wood_profile(&self) -> WoodProfile {
		WoodProfile::uniform(self.chain.nodes.len(), WoodRole::Trunk)
	}
}
impl GroveWood for crate::WaialeaPalm {
	fn wood_profile(&self) -> WoodProfile {
		WoodProfile::uniform(self.chain.nodes.len(), WoodRole::Trunk)
	}
}
impl GroveWood for crate::HighBushShoots {
	fn wood_profile(&self) -> WoodProfile {
		WoodProfile::uniform(self.chain.nodes.len(), WoodRole::Understory)
	}
}
impl GroveWood for crate::SimplemansHedge {
	fn wood_profile(&self) -> WoodProfile {
		WoodProfile::default()
	}
}
impl GroveWood for crate::PalmBush {
	fn wood_profile(&self) -> WoodProfile {
		WoodProfile::default()
	}
}
