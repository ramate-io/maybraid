//! Text menu whose active row inverts to an ink-on-gold tag.

use bevy::math::Rot2;
use bevy::prelude::*;
use bevy::scene::prelude::{bsn, Scene};
use bevy::text::{FontSourceTemplate, Justify};
use bevy::ui::Checked;
use bevy::ui_widgets::{Button, Checkbox};

use super::text_menu::{
	MenuItemLocked, MenuStepper, TextColumnAlign, TextColumnAnchor, TextMenu, TextMenuHeader,
	TextMenuItem, TextMenuItemLabel,
};
use crate::controls::focus::FocusTag;
use crate::controls::rotary::{
	RotaryCaption, RotaryCaptionGroup, RotaryCaptionText, RotaryCard, RotaryLayout, RotaryMotion,
	RotaryPortrait,
};
use crate::controls::scroll::{entity_is_under, reveal_item_in_viewport};
use crate::controls::section::CursorRow;
use crate::info::description::TextMenuDescription;
use crate::theme::{
	BARLOW_REGULAR, BARLOW_SEMIBOLD, COLUMN_BOTTOM, COLUMN_INSET, CORNER_BOTTOM, CORNER_INSET,
	DESCRIPTION_FONT_SIZE, DESCRIPTION_PANE_LEFT_PERCENT, FOCUS_TAG_GAP, FOCUS_TAG_PAD_X,
	FOCUS_TAG_PAD_Y, FOCUS_TAG_RADIUS, ITEM_FONT_SIZE, ITEM_ROW_GAP, OBJECTIVE_MARKER_BORDER,
	OBJECTIVE_MARKER_FONT_SIZE, OBJECTIVE_MARKER_OFFSET_Y, OBJECTIVE_MARKER_PAD_X,
	OBJECTIVE_MARKER_PAD_Y, OBJECTIVE_MARKER_RADIUS, RIVER_GOLD, RIVER_MIST, RIVER_PAPER,
	RIVER_RULE, RIVER_TITLE, TEXT_DEEP_BLUE, TEXT_YELLOW, TILE_FOCUS_PAD,
};

/// Marker on a text-cursor column. Shares [`TextMenu`] selection with the plain column.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct TextCursorMenu;

/// Scroll viewport under a sticky [`TextCursorColumn`] header.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct TextCursorScroll;

/// Onboarding / availability badge copy and color. Screens set a kind rather
/// than free-stringing the strings.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuObjectiveKind {
	#[default]
	ComingSoon,
	TemporarilyRemoved,
	StartHere,
	NeedsCharacter,
	Selected,
}

impl MenuObjectiveKind {
	pub fn label(self) -> &'static str {
		match self {
			Self::ComingSoon => "Coming Soon",
			Self::TemporarilyRemoved => "Rebuilding",
			Self::StartHere => "Start Here",
			Self::NeedsCharacter => "Create a character",
			Self::Selected => "Selected",
		}
	}

	pub fn color(self) -> Color {
		match self {
			Self::ComingSoon | Self::TemporarilyRemoved => RIVER_MIST,
			Self::StartHere | Self::Selected | Self::NeedsCharacter => RIVER_GOLD,
		}
	}

	pub fn marker(self) -> MenuObjectiveMarker {
		MenuObjectiveMarker { label: String::from(self.label()), color: self.color() }
	}
}

/// Badge beside a text-cursor title. Lives on the pickable row, not in subtext.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct MenuObjectiveMarker {
	pub label: String,
	pub color: Color,
}

/// One labeled action, optionally with a caption under the title.
pub struct TextCursorRow<E> {
	pub label: String,
	pub subtext: Option<String>,
	pub action: E,
	pub objective: Option<MenuObjectiveKind>,
	/// When `false`, the badge node is still spawned so a screen can show it later.
	pub objective_visible: bool,
	pub locked: bool,
	/// Left/right change this row's value instead of moving the cursor.
	pub stepper: bool,
	checked: Option<bool>,
}

impl<E> TextCursorRow<E> {
	pub fn new(label: impl Into<String>, action: E) -> Self {
		Self {
			label: label.into(),
			subtext: None,
			action,
			objective: None,
			objective_visible: true,
			locked: false,
			stepper: false,
			checked: None,
		}
	}

	pub fn with_subtext(mut self, subtext: impl Into<String>) -> Self {
		let subtext = subtext.into();
		self.subtext = (!subtext.is_empty()).then_some(subtext);
		self
	}

	/// Present this action as a checkbox with the given state.
	pub fn with_checkbox(mut self, checked: bool) -> Self {
		self.checked = Some(checked);
		self
	}

	pub fn with_objective(mut self, kind: MenuObjectiveKind) -> Self {
		self.objective = Some(kind);
		self.objective_visible = true;
		self
	}

	/// Same badge as [`Self::with_objective`], hidden until a system reveals it.
	pub fn with_hidden_objective(mut self, kind: MenuObjectiveKind) -> Self {
		self.objective = Some(kind);
		self.objective_visible = false;
		self
	}

	pub fn locked(mut self) -> Self {
		self.locked = true;
		self
	}

	pub fn stepper(mut self) -> Self {
		self.stepper = true;
		self
	}
}

/// Header plus labeled actions, with an inverted tag on the active row.
pub struct TextCursorColumn<E> {
	pub header: Option<String>,
	pub items: Vec<TextCursorRow<E>>,
	pub anchor: TextColumnAnchor,
	pub align: TextColumnAlign,
	pub selected: usize,
	pub description: Option<String>,
	pub scrollable: bool,
}

impl<E: Component + Copy + Default + Unpin + Send + Sync + 'static> TextCursorColumn<E> {
	pub fn new(
		header: impl Into<String>,
		items: impl IntoIterator<Item = (impl Into<String>, E)>,
	) -> Self {
		Self {
			header: Some(header.into()),
			items: items
				.into_iter()
				.map(|(label, action)| TextCursorRow::new(label, action))
				.collect(),
			anchor: TextColumnAnchor::TopLeft,
			align: TextColumnAlign::Start,
			selected: 0,
			description: None,
			scrollable: false,
		}
	}

	/// Column of actions with no title above the first row.
	pub fn untitled(items: impl IntoIterator<Item = (impl Into<String>, E)>) -> Self {
		Self {
			header: None,
			items: items
				.into_iter()
				.map(|(label, action)| TextCursorRow::new(label, action))
				.collect(),
			anchor: TextColumnAnchor::TopLeft,
			align: TextColumnAlign::Start,
			selected: 0,
			description: None,
			scrollable: false,
		}
	}

	pub fn rows(
		header: impl Into<String>,
		items: impl IntoIterator<Item = TextCursorRow<E>>,
	) -> Self {
		Self { header: Some(header.into()), ..Self::untitled_rows(items) }
	}

	/// [`Self::rows`] with no title above the first row.
	pub fn untitled_rows(items: impl IntoIterator<Item = TextCursorRow<E>>) -> Self {
		Self {
			header: None,
			items: items.into_iter().collect(),
			anchor: TextColumnAnchor::TopLeft,
			align: TextColumnAlign::Start,
			selected: 0,
			description: None,
			scrollable: false,
		}
	}

	pub fn anchored(mut self, anchor: TextColumnAnchor) -> Self {
		self.anchor = anchor;
		self
	}

	pub fn aligned(mut self, align: TextColumnAlign) -> Self {
		self.align = align;
		self
	}

	pub fn with_selected(mut self, selected: usize) -> Self {
		self.selected = selected;
		self
	}

	pub fn with_description(mut self, description: impl Into<String>) -> Self {
		self.description = Some(description.into());
		self
	}

	/// Scroll the rows below the header so every focused item stays reachable.
	/// A centered column takes its height limit from its parent panel.
	pub fn scrollable(mut self) -> Self {
		self.scrollable = true;
		self
	}

	pub fn scene(self) -> impl Scene + 'static {
		let item_count = self.items.len();
		let selected = if item_count == 0 { 0 } else { self.selected.min(item_count - 1) };
		let mut children: Vec<Box<dyn Scene>> = Vec::with_capacity(
			item_count
				+ usize::from(self.header.is_some())
				+ usize::from(self.description.is_some()),
		);
		if let Some(header) = self.header {
			children.push(Box::new(TextMenuHeader::new(header).scene()));
		}
		let mut rows: Vec<Box<dyn Scene>> = Vec::with_capacity(item_count);
		for (index, row) in self.items.into_iter().enumerate() {
			let item = if row.locked {
				TextMenuItem::faint_yellow(index)
			} else {
				TextMenuItem::yellow(index)
			};
			rows.push(Box::new(cursor_row_scene(item, row, self.align, selected)));
		}
		let mut node = self.anchor.node(self.align);
		if self.scrollable {
			if self.anchor != TextColumnAnchor::Center {
				node.bottom = Val::Px(COLUMN_BOTTOM);
				node.max_width = Val::Percent(DESCRIPTION_PANE_LEFT_PERCENT);
			}
			node.min_height = Val::Px(0.0);
			let scroll_node = Node {
				align_self: AlignSelf::Stretch,
				flex_grow: 1.0,
				flex_shrink: 1.0,
				min_height: Val::Px(0.0),
				flex_direction: FlexDirection::Column,
				align_items: self.align.items(),
				row_gap: Val::Px(ITEM_ROW_GAP),
				overflow: Overflow::scroll_y(),
				..default()
			};
			children.push(Box::new(bsn! {
				TextCursorScroll
				~{scroll_node}
				ScrollPosition::default()
				Children [ {rows} ]
			}));
		} else {
			children.extend(rows);
		}
		if let Some(description) = self.description {
			children.push(Box::new(TextMenuDescription::under_column(description)));
		}
		bsn! {
			TextCursorMenu
			~{TextMenu::with_selected(item_count, selected)}
			~{node}
			Children [ {children} ]
		}
	}
}

/// Full-screen rotary wheel of [`TextCursorRow`]s. Stick / d-pad wrap the ring.
pub struct RotaryMenu<E> {
	pub header: Option<String>,
	pub items: Vec<TextCursorRow<E>>,
	pub selected: usize,
	pub layout: RotaryLayout,
}

impl<E> RotaryMenu<E> {
	pub fn rows(
		header: impl Into<String>,
		items: impl IntoIterator<Item = TextCursorRow<E>>,
	) -> Self {
		Self {
			header: Some(header.into()),
			items: items.into_iter().collect(),
			selected: 0,
			layout: RotaryLayout::INVENTORY,
		}
	}

	pub fn with_selected(mut self, selected: usize) -> Self {
		self.selected = selected;
		self
	}

	pub fn with_layout(mut self, layout: RotaryLayout) -> Self {
		self.layout = layout;
		self
	}
}

impl<E: Component + Copy + Default + Unpin + Send + Sync + 'static> RotaryMenu<E> {
	pub fn scene(self) -> impl Scene + 'static {
		let item_count = self.items.len();
		let selected = if item_count == 0 { 0 } else { self.selected.min(item_count - 1) };
		let layout = self.layout;
		let mut children: Vec<Box<dyn Scene>> = Vec::with_capacity(item_count + 1);
		if let Some(header) = self.header {
			children.push(Box::new(rotary_header_scene(header)));
		}
		for (ordinal, row) in self.items.into_iter().enumerate() {
			children.push(Box::new(rotary_card_scene(layout, ordinal, selected, item_count, row)));
		}
		bsn! {
			TextCursorMenu
			~{TextMenu::with_selected(item_count, selected)}
			~{layout}
			~{layout.overlay_node()}
			Pickable::IGNORE
			Children [ {children} ]
		}
	}
}

fn rotary_header_scene(header: String) -> impl Scene + 'static {
	bsn! {
		~{Text::new(header)}
		TextFont { font: FontSourceTemplate::Handle(RIVER_TITLE), font_size: px(32) }
		TextColor(RIVER_PAPER)
		Node {
			position_type: PositionType::Absolute,
			left: px(COLUMN_INSET),
			top: px(32),
		}
		ZIndex(200)
		Pickable::IGNORE
	}
}

fn rotary_card_scene<E>(
	layout: RotaryLayout,
	ordinal: usize,
	selected: usize,
	count: usize,
	row: TextCursorRow<E>,
) -> impl Scene + 'static
where
	E: Component + Copy + Default + Unpin + Send + Sync + 'static,
{
	let motion = RotaryMotion::at(layout, ordinal, selected, count);
	let item = if row.locked {
		TextMenuItem::faint_yellow(ordinal)
	} else {
		TextMenuItem::yellow(ordinal)
	};
	let children: Vec<Box<dyn Scene>> = vec![rotary_tile_scene(item, row)];
	bsn! {
		~{RotaryCard::unresolved(ordinal, count)}
		~{motion}
		~{layout.card_node()}
		~{layout.card_transform(motion.angle, motion.scale)}
		~{layout.z_index(motion.angle)}
		Pickable::IGNORE
		Children [ {children} ]
	}
}

/// Tagged action plus a separate caption under it (e.g. Next + progress).
///
/// The tag lives on the label row only, same as [`TextCursorColumn`]. Subtext is
/// its own node, indented to line up with the title.
pub struct ButtonWithSubtext<E> {
	pub label: String,
	pub subtext: String,
	pub action: E,
	pub anchor: TextColumnAnchor,
}

impl<E: Component + Copy + Default + Unpin + Send + Sync + 'static> ButtonWithSubtext<E> {
	pub fn new(label: impl Into<String>, subtext: impl Into<String>, action: E) -> Self {
		Self {
			label: label.into(),
			subtext: subtext.into(),
			action,
			anchor: TextColumnAnchor::BottomRight,
		}
	}

	pub fn anchored(mut self, anchor: TextColumnAnchor) -> Self {
		self.anchor = anchor;
		self
	}

	pub fn scene(self) -> impl Scene + 'static {
		let children: Vec<Box<dyn Scene>> = vec![
			cursor_item_scene(
				TextMenuItem::yellow(0),
				TextCursorRow::new(self.label, self.action),
				TextColumnAlign::Start,
				0,
			),
			Box::new(subtext_caption_scene(self.subtext, TextColumnAlign::Start)),
		];
		let node = self.anchor.node(TextColumnAlign::Start);
		bsn! {
			TextCursorMenu
			~{TextMenu::new(1)}
			~{node}
			Children [ {children} ]
		}
	}
}

/// Lower-left screen chrome. Click (and host `B` / Escape) leave the screen.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct ScreenBack;

/// One-shot leave request from [`ScreenBack`].
#[derive(Message, Debug, Default, Clone, Copy)]
pub struct ScreenBackPressed;

/// Bottom-left Back control. Not part of the screen's [`TextMenu`] so Enter
/// on the main list cannot fire it.
pub fn screen_back_scene() -> impl Scene + 'static {
	let children: Vec<Box<dyn Scene>> = vec![Box::new(focus_tag_scene(
		cursor_label_scene(String::from("Back"), TextColumnAlign::Start, RIVER_PAPER),
		RIVER_PAPER,
		false,
		false,
	))];
	bsn! {
		Button
		~{bevy::picking::hover::Hovered::default()}
		ScreenBack
		CursorRow
		Node {
			position_type: PositionType::Absolute,
			left: px(CORNER_INSET),
			bottom: px(CORNER_BOTTOM),
			flex_direction: FlexDirection::Row,
			align_items: AlignItems::Center,
			padding: UiRect::axes(px(0.0), px(2.0)),
		}
		BackgroundColor(Color::NONE)
		Children [ {children} ]
	}
}

pub fn emit_screen_back_on_click(
	click: On<PointerClick>,
	backs: Query<(), With<ScreenBack>>,
	mut pressed: MessageWriter<ScreenBackPressed>,
	mut commands: Commands,
) {
	if backs.contains(click.entity) {
		pressed.write(ScreenBackPressed);
		commands.trigger(crate::MenuBackRequested::new(click.entity, None));
	}
}

/// Lower-right screen chrome. Click opens the active character in the editor.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct ScreenEdit;

#[derive(Message, Debug, Default, Clone, Copy)]
pub struct ScreenEditPressed;

pub fn screen_edit_scene() -> impl Scene + 'static {
	let children: Vec<Box<dyn Scene>> = vec![Box::new(focus_tag_scene(
		cursor_label_scene(String::from("Edit"), TextColumnAlign::Start, RIVER_PAPER),
		RIVER_PAPER,
		false,
		false,
	))];
	bsn! {
		Button
		~{bevy::picking::hover::Hovered::default()}
		ScreenEdit
		CursorRow
		Node {
			position_type: PositionType::Absolute,
			right: px(CORNER_INSET),
			bottom: px(CORNER_BOTTOM),
			flex_direction: FlexDirection::Row,
			align_items: AlignItems::Center,
			padding: UiRect::axes(px(0.0), px(2.0)),
		}
		BackgroundColor(Color::NONE)
		Children [ {children} ]
	}
}

pub fn emit_screen_edit_on_click(
	click: On<PointerClick>,
	edits: Query<(), With<ScreenEdit>>,
	mut pressed: MessageWriter<ScreenEditPressed>,
) {
	if edits.contains(click.entity) {
		pressed.write(ScreenEditPressed);
	}
}

fn cursor_row_scene<E>(
	item: TextMenuItem,
	row: TextCursorRow<E>,
	align: TextColumnAlign,
	selected: usize,
) -> impl Scene + 'static
where
	E: Component + Copy + Default + Unpin + Send + Sync + 'static,
{
	let mut row = row;
	let subtext = row.subtext.take();
	let mut children = vec![cursor_item_scene(item, row, align, selected)];
	if let Some(subtext) = subtext {
		children.push(Box::new(subtext_caption_scene(subtext, align)));
	}
	let align_items = align.items();
	bsn! {
		Node {
			flex_direction: FlexDirection::Column,
			align_items: align_items,
		}
		Pickable::IGNORE
		Children [ {children} ]
	}
}

fn rotary_tile_scene<E>(item: TextMenuItem, row: TextCursorRow<E>) -> Box<dyn Scene>
where
	E: Component + Copy + Default + Unpin + Send + Sync + 'static,
{
	let ordinal = item.index;
	let children: Vec<Box<dyn Scene>> = vec![
		Box::new(rotary_portrait_scene(ordinal)),
		Box::new(rotary_caption_scene(
			ordinal,
			row.label,
			row.subtext,
			row.objective,
			row.objective_visible,
		)),
	];
	let action = row.action;
	let node = Node {
		width: Val::Percent(100.0),
		height: Val::Percent(100.0),
		padding: UiRect::all(Val::Px(6.0)),
		flex_direction: FlexDirection::Column,
		justify_content: JustifyContent::FlexEnd,
		align_items: AlignItems::Center,
		row_gap: Val::Px(6.0),
		..default()
	};
	if row.locked {
		Box::new(bsn! {
			Button
			~{bevy::picking::hover::Hovered::default()}
			~{item}
			~{action}
			MenuItemLocked
			~{node}
			BackgroundColor(Color::NONE)
			Children [ {children} ]
		}) as Box<dyn Scene>
	} else {
		Box::new(bsn! {
			Button
			~{bevy::picking::hover::Hovered::default()}
			~{item}
			~{action}
			~{node}
			BackgroundColor(Color::NONE)
			Children [ {children} ]
		})
	}
}

fn rotary_portrait_scene(ordinal: usize) -> impl Scene + 'static {
	bsn! {
		~{RotaryPortrait { ordinal }}
		Node {
			width: percent(100),
			flex_grow: 1.0,
			min_height: px(0.0),
			justify_content: JustifyContent::Center,
			align_items: AlignItems::Center,
			overflow: Overflow::clip(),
		}
		Pickable::IGNORE
	}
}

fn rotary_caption_scene(
	ordinal: usize,
	label: String,
	subtext: Option<String>,
	objective: Option<MenuObjectiveKind>,
	objective_visible: bool,
) -> impl Scene + 'static {
	let name_size = RotaryLayout::LABEL_PX;
	let detail_size = RotaryLayout::SUBTEXT_PX;
	let mut details: Vec<Box<dyn Scene>> = Vec::new();
	if let Some(species) = subtext {
		details.push(Box::new(bsn! {
			~{Text::new(species)}
			TextFont {
				font: FontSourceTemplate::Handle(BARLOW_REGULAR),
				font_size: px(detail_size),
			}
			TextColor(RIVER_MIST)
			Pickable::IGNORE
		}));
	}
	if let Some(kind) = objective {
		let visibility = if objective_visible { Visibility::Inherited } else { Visibility::Hidden };
		let display = if objective_visible { Display::Flex } else { Display::None };
		let marker = kind.marker();
		let status = marker.label.clone();
		let color = marker.color;
		details.push(Box::new(bsn! {
			~{kind}
			~{marker}
			~{visibility}
			Node {
				display: display,
				border: UiRect::left(px(1)),
				padding: UiRect::left(px(10)),
			}
			BorderColor::all(RIVER_RULE)
			Pickable::IGNORE
			Children [
				~{Text::new(status)}
				TextFont {
					font: FontSourceTemplate::Handle(BARLOW_REGULAR),
					font_size: px(detail_size),
				}
				TextColor(color)
				Pickable::IGNORE
			]
		}));
	}
	let children: Vec<Box<dyn Scene>> = vec![
		Box::new(bsn! {
			RotaryCaptionText
			~{Text::new(label)}
			TextFont {
				font: FontSourceTemplate::Handle(RIVER_TITLE),
				font_size: px(name_size),
			}
			TextColor(RIVER_PAPER)
			TextLayout::new(Justify::Center, bevy::text::LineBreak::WordOrCharacter)
			Pickable::IGNORE
		}),
		Box::new(bsn! {
			Node { column_gap: px(10), align_items: AlignItems::Center }
			Pickable::IGNORE
			Children [ {details} ]
		}),
	];
	bsn! {
		~{RotaryCaption { menu: Entity::PLACEHOLDER, ordinal }}
		Node {
			width: percent(100),
			justify_content: JustifyContent::Center,
			flex_shrink: 0.0,
		}
		BackgroundColor(Color::NONE)
		Pickable::IGNORE
		Children [
			RotaryCaptionGroup
			Node {
				width: percent(100),
				flex_direction: FlexDirection::Column,
				align_items: AlignItems::Center,
				row_gap: px(3),
			}
			Pickable::IGNORE
			Children [ {children} ]
		]
	}
}

/// Under a Start title the caption lines up with the tag's inner text; a
/// centered title keeps the caption centered with no indent.
fn subtext_caption_scene(subtext: String, align: TextColumnAlign) -> impl Scene + 'static {
	let margin = match align {
		TextColumnAlign::Start => UiRect { left: Val::Px(FOCUS_TAG_PAD_X), ..default() },
		TextColumnAlign::Center => UiRect::default(),
	};
	let justify = align.text_justify();
	bsn! {
		Node {
			margin: margin,
		}
		Pickable::IGNORE
		Children [
			~{Text::new(subtext)}
			TextFont {
				font: FontSourceTemplate::Handle(BARLOW_SEMIBOLD),
				font_size: px(DESCRIPTION_FONT_SIZE),
			}
			TextColor(RIVER_MIST)
			TextLayout::new(justify, bevy::text::LineBreak::NoWrap)
			Pickable::IGNORE
		]
	}
}

fn cursor_item_scene<E>(
	item: TextMenuItem,
	row: TextCursorRow<E>,
	align: TextColumnAlign,
	selected: usize,
) -> Box<dyn Scene>
where
	E: Component + Copy + Default + Unpin + Send + Sync + 'static,
{
	let TextCursorRow {
		label, action, locked, stepper, objective, objective_visible, checked, ..
	} = row;
	let focused = item.index == selected;
	let face = FocusTag::text(focused, locked, item.idle);
	let mut children: Vec<Box<dyn Scene>> = vec![Box::new(focus_tag_scene(
		cursor_label_scene(label, align, face),
		item.idle,
		focused,
		locked,
	))];
	if let Some(checked) = checked {
		children.insert(0, Box::new(checkbox_scene(checked)));
	}
	if let Some(kind) = objective {
		let marker_visibility =
			if objective_visible { Visibility::Inherited } else { Visibility::Hidden };
		children.push(Box::new(objective_marker_scene(kind, marker_visibility)));
	}
	let column_gap = Val::Px(FOCUS_TAG_GAP);
	let justify_content = align.justify_content();
	let button = checked.is_none().then(|| bsn! { Button });
	let checkbox = checked.is_some().then(|| bsn! { Checkbox });
	let checked = (checked == Some(true)).then(|| bsn! { Checked });
	let locked = locked.then(|| bsn! { MenuItemLocked });
	let stepper = stepper.then(|| bsn! { MenuStepper });
	Box::new(bsn! {
		@{button}
		@{checkbox}
		@{checked}
		~{bevy::picking::hover::Hovered::default()}
		~{item}
		~{action}
		@{locked}
		@{stepper}
		Node {
			padding: UiRect::axes(px(0.0), px(2.0)),
			flex_direction: FlexDirection::Row,
			justify_content: justify_content,
			align_items: AlignItems::Center,
			column_gap: column_gap,
		}
		BackgroundColor(Color::NONE)
		Children [ {children} ]
	})
}

fn checkbox_scene(checked: bool) -> impl Scene + 'static {
	let fill = if checked { TEXT_YELLOW } else { Color::NONE };
	let mark: Vec<Box<dyn Scene>> = checked
		.then(|| {
			Box::new(bsn! {
				Node {
					width: px(15.0),
					height: px(8.0),
					border: UiRect {
						left: px(3.0),
						bottom: px(3.0),
						..UiRect::default()
					},
				}
				BorderColor::all(TEXT_DEEP_BLUE)
				UiTransform {
					rotation: Rot2::radians(-std::f32::consts::FRAC_PI_4),
					..UiTransform::default()
				}
				Pickable::IGNORE
			}) as Box<dyn Scene>
		})
		.into_iter()
		.collect();
	bsn! {
		Node {
			width: px(26.0),
			height: px(26.0),
			border: UiRect::all(px(2.0)),
			border_radius: BorderRadius::all(px(4.0)),
			justify_content: JustifyContent::Center,
			align_items: AlignItems::Center,
			flex_shrink: 0.0,
		}
		BorderColor::all(TEXT_YELLOW)
		BackgroundColor(fill)
		Pickable::IGNORE
		Children [ {mark} ]
	}
}

fn objective_marker_scene(kind: MenuObjectiveKind, visibility: Visibility) -> impl Scene + 'static {
	let marker = kind.marker();
	let label = marker.label.clone();
	let color = marker.color;
	let fill = if kind == MenuObjectiveKind::Selected {
		crate::theme::RIVER_INK
	} else {
		color.with_alpha(0.14)
	};
	let children: Vec<Box<dyn Scene>> = vec![Box::new(bsn! {
		~{Text::new(label)}
		TextFont {
			font: FontSourceTemplate::Handle(BARLOW_SEMIBOLD),
			font_size: px(OBJECTIVE_MARKER_FONT_SIZE),
		}
		TextColor(color)
		TextLayout::new(Justify::Center, bevy::text::LineBreak::NoWrap)
		Pickable::IGNORE
	})];
	bsn! {
		~{kind}
		~{marker}
		~{visibility}
		Node {
			padding: UiRect::axes(px(OBJECTIVE_MARKER_PAD_X), px(OBJECTIVE_MARKER_PAD_Y)),
			border: UiRect::all(px(OBJECTIVE_MARKER_BORDER)),
			border_radius: BorderRadius::all(px(OBJECTIVE_MARKER_RADIUS)),
			margin: UiRect::top(px(OBJECTIVE_MARKER_OFFSET_Y)),
			justify_content: JustifyContent::Center,
			align_items: AlignItems::Center,
			flex_shrink: 0.0,
		}
		BorderColor::all(color)
		BackgroundColor(fill)
		Pickable::IGNORE
		Children [ {children} ]
	}
}

fn focus_tag_scene(
	label: impl Scene + 'static,
	idle: Color,
	focused: bool,
	locked: bool,
) -> impl Scene + 'static {
	let children: Vec<Box<dyn Scene>> = vec![Box::new(label)];
	let tag = FocusTag::new(idle);
	let fill = FocusTag::fill(focused, locked);
	bsn! {
		~{tag}
		Node {
			padding: UiRect::axes(px(FOCUS_TAG_PAD_X), px(FOCUS_TAG_PAD_Y)),
			border_radius: BorderRadius::all(px(FOCUS_TAG_RADIUS)),
			justify_content: JustifyContent::Center,
			align_items: AlignItems::Center,
			flex_shrink: 0.0,
		}
		BackgroundColor(fill)
		Pickable::IGNORE
		Children [ {children} ]
	}
}

fn cursor_label_scene(label: String, align: TextColumnAlign, color: Color) -> impl Scene {
	let text_justify = align.text_justify();
	bsn! {
		~{Text::new(label)}
		TextFont {
			font: FontSourceTemplate::Handle(BARLOW_SEMIBOLD),
			font_size: px(ITEM_FONT_SIZE),
		}
		TextColor(color)
		TextLayout::new(text_justify, bevy::text::LineBreak::NoWrap)
		TextMenuItemLabel
		Pickable::IGNORE
	}
}

/// Follow the selected roster row so a long gallery stays on-screen.
pub fn scroll_text_cursor_selection_into_view(
	menus: Query<(&TextMenu, &Children), With<TextCursorMenu>>,
	mut scrolls: Query<(Entity, &ComputedNode, &mut ScrollPosition), With<TextCursorScroll>>,
	items: Query<(Entity, &TextMenuItem, &ComputedNode, &bevy::ui::UiGlobalTransform)>,
	transforms: Query<&bevy::ui::UiGlobalTransform>,
	child_of: Query<&ChildOf>,
) {
	for (menu, menu_children) in &menus {
		if menu.item_count == 0 {
			continue;
		}
		let Some(scroll_entity) = menu_children.iter().find(|child| scrolls.contains(*child))
		else {
			continue;
		};
		let Ok((_, viewport, mut scroll)) = scrolls.get_mut(scroll_entity) else {
			continue;
		};
		let Ok(view_tf) = transforms.get(scroll_entity) else {
			continue;
		};
		let Some((_, _, item_node, item_tf)) = items.iter().find(|(entity, item, _, _)| {
			item.index == menu.selected && entity_is_under(*entity, scroll_entity, &child_of)
		}) else {
			continue;
		};
		reveal_item_in_viewport(viewport, view_tf, item_node, item_tf, TILE_FOCUS_PAD, &mut scroll);
	}
}

#[cfg(test)]
mod tests {
	use super::{MenuObjectiveKind, RotaryMenu, TextCursorColumn, TextCursorRow};
	use crate::controls::rotary::RotaryLayout;
	use crate::single_select::{TextColumnAlign, TextColumnAnchor};
	use crate::theme::{OBJECTIVE_MARKER_FONT_SIZE, RIVER_GOLD, RIVER_MIST};
	use crate::ITEM_FONT_SIZE;

	#[derive(Clone, Copy)]
	enum RowAction {
		Go,
	}

	#[test]
	fn objective_kind_copy_and_color() {
		assert_eq!(MenuObjectiveKind::ComingSoon.label(), "Coming Soon");
		assert_eq!(MenuObjectiveKind::TemporarilyRemoved.label(), "Rebuilding");
		assert_eq!(MenuObjectiveKind::StartHere.label(), "Start Here");
		assert_eq!(MenuObjectiveKind::NeedsCharacter.label(), "Create a character");
		assert_eq!(MenuObjectiveKind::Selected.label(), "Selected");
		assert_eq!(MenuObjectiveKind::ComingSoon.color(), RIVER_MIST);
		assert_eq!(MenuObjectiveKind::TemporarilyRemoved.color(), RIVER_MIST);
		assert_eq!(MenuObjectiveKind::StartHere.color(), RIVER_GOLD);
		assert_eq!(MenuObjectiveKind::NeedsCharacter.color(), RIVER_GOLD);
		assert_eq!(MenuObjectiveKind::Selected.color(), RIVER_GOLD);
	}

	#[test]
	fn hidden_objective_keeps_the_badge_kind() {
		let row = TextCursorRow::new("Jeff", RowAction::Go)
			.with_hidden_objective(MenuObjectiveKind::Selected);
		assert_eq!(row.objective, Some(MenuObjectiveKind::Selected));
		assert!(!row.objective_visible);
	}

	#[test]
	fn marker_is_beside_the_title_not_subtext() {
		let row = TextCursorRow::new("Reliquary", RowAction::Go)
			.with_objective(MenuObjectiveKind::ComingSoon)
			.locked();
		assert_eq!(row.objective, Some(MenuObjectiveKind::ComingSoon));
		assert!(row.locked);
		assert!(row.subtext.is_none());
		assert!(OBJECTIVE_MARKER_FONT_SIZE < ITEM_FONT_SIZE);
	}

	#[test]
	fn subtext_stays_independent_of_the_objective() {
		let row = TextCursorRow::new("Jeff", RowAction::Go)
			.with_subtext("Braidman")
			.with_objective(MenuObjectiveKind::StartHere);
		assert_eq!(row.subtext.as_deref(), Some("Braidman"));
		assert_eq!(row.objective, Some(MenuObjectiveKind::StartHere));
		assert!(!row.locked);
		assert!(!row.stepper);
	}

	#[test]
	fn stepper_marks_the_row() {
		let row = TextCursorRow::new("Render Scale", RowAction::Go).stepper();
		assert!(row.stepper);
	}

	#[test]
	fn live_tag_hugs_the_label_not_the_row() {
		use crate::controls::focus::FocusTag;
		use crate::theme::{FOCUS_TAG_PAD_X, RIVER_INK, RIVER_PAPER};
		assert!(FOCUS_TAG_PAD_X > 0.0);
		assert_eq!(FocusTag::fill(true, false), crate::theme::RIVER_GOLD);
		assert_eq!(FocusTag::text(true, false, RIVER_PAPER), RIVER_INK);
	}

	#[test]
	fn scrollable_roster_keeps_a_sticky_header() {
		let column = TextCursorColumn {
			header: Some(String::from("Characters")),
			items: vec![TextCursorRow::new("Ada", RowAction::Go)],
			anchor: TextColumnAnchor::TopLeft,
			align: TextColumnAlign::Start,
			selected: 0,
			description: None,
			scrollable: true,
		};
		assert!(column.scrollable);
		assert_eq!(column.header.as_deref(), Some("Characters"));
	}

	#[test]
	fn rotary_menu_defaults_to_the_inventory_layout() {
		let menu = RotaryMenu::rows("Characters", vec![TextCursorRow::new("Ada", RowAction::Go)])
			.with_selected(0);
		assert_eq!(menu.layout, RotaryLayout::INVENTORY);
		assert_eq!(menu.header.as_deref(), Some("Characters"));
		assert_eq!(menu.items.len(), 1);
	}
}
