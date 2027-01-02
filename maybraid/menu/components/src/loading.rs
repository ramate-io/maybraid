//! Centered loading stack: spinning mark, thin bar, explainer.

pub mod bar;
pub mod explainer;

pub use bar::{loading_bar_scene, set_loading_progress, sync_loading_bar_fill, LoadingBarFill};
pub use explainer::{set_loading_explainer, LoadingExplainer};

use bevy::prelude::*;
use bevy::scene::prelude::{bsn, Scene};

use crate::icons::maybraid::SpinningIcon;
use crate::theme::{LOADING_STACK_GAP, RIVER_GOLD, RIVER_PAPER, RIVER_TITLE};
use bevy::text::FontSourceTemplate;

/// Marker on the stacked loading chrome.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct LoadingPanel;

/// Spinning Maybraid mark, fillable bar, and explainer line.
pub struct LoadingStack {
	pub progress: f32,
	pub explainer: String,
}

impl LoadingStack {
	pub fn new(progress: f32, explainer: impl Into<String>) -> Self {
		Self { progress, explainer: explainer.into() }
	}

	pub fn scene(self) -> impl Scene + 'static {
		let children: Vec<Box<dyn Scene>> = vec![
			Box::new(bsn! {
				ImageNode {image: "menu/sun.png"}
				Node {
					width: vmin(44), height: vmin(44),
					justify_content: JustifyContent::Center, align_items: AlignItems::Center,
				}
				Pickable::IGNORE
				Children [
					~{SpinningIcon {radians_per_sec: 0.22}}
					ImageNode { image: "menu/inventory/sunmark.png", color: RIVER_GOLD }
					Node {width: percent(18),height: percent(18)}
					Pickable::IGNORE
				]
			}),
			Box::new(bsn! {
				~{Text::new("Maybraid")}
				TextFont {font: FontSourceTemplate::Handle(RIVER_TITLE),font_size: vmin(6)}
				TextColor(RIVER_PAPER)
				Pickable::IGNORE
			}),
			Box::new(loading_bar_scene(self.progress)),
			Box::new(LoadingExplainer::scene(self.explainer)),
		];
		bsn! {
			LoadingPanel
			Node {
				flex_direction: FlexDirection::Column,
				align_items: AlignItems::Center,
				row_gap: px(LOADING_STACK_GAP),
			}
			Pickable::IGNORE
			Children [ {children} ]
		}
	}
}
