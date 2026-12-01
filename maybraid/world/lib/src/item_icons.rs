//! World first-encounter: request icons when [`WorldPlayerLoadout`] changes.

use bevy::prelude::*;
use bikanwarda_character::{BikanwardaActorRecipe, BikanwardaForm};
use bikanwarda_lubikan::BikanwardaSummonForm;
use character_inventory_user::InventoryUser;
use character_items::Inventory;
use characters::{spawn_fixed_character_assembly, CharacterRecipe};
use item_icons::{
	request_inventory_icons, request_self_lubikan_icon, CaptureClient, CaptureHostRealized,
	ItemCaptureSubjects, ItemIconCache, ItemIconDiscovery, ItemIconPlugin as ItemIconsCorePlugin,
	ItemIconSystems, PoseCaptureSubjects,
};
use lubikans::LubikanDefinitionId;
use screen_capture::{
	CaptureFraming, CaptureHostRoot, CaptureId, CaptureLighting, CaptureMode, CaptureRequest,
	CaptureResolution, CaptureRevision, CaptureScene, CaptureView,
};
use tanz_user::request_inventory_tanz_icons;

use crate::weapon::WorldPlayerLoadout;

const HOST_CAPTURED_BIKANWARDA: &str = "captured-bikanwarda";
const CAPTURED_FORMS: [BikanwardaSummonForm; 2] =
	[BikanwardaSummonForm::Ward, BikanwardaSummonForm::Enraged];

/// World wrapper: core icon plugin plus loadout discovery.
pub struct ItemIconPlugin;

impl Plugin for ItemIconPlugin {
	fn build(&self, app: &mut App) {
		if !app.is_plugin_added::<ItemIconsCorePlugin>() {
			app.add_plugins(ItemIconsCorePlugin);
		}
		if app.get_sub_app(bevy::render::RenderApp).is_some() {
			app.add_systems(Startup, request_captured_lubikan_icons)
				.add_systems(Update, realize_captured_lubikan_icons);
		}
		app.add_systems(
			Update,
			(discover_loadout_items, discover_tanz_icons).in_set(ItemIconSystems::Discover),
		);
	}
}

fn captured_icon_label(form: BikanwardaSummonForm) -> &'static str {
	match form {
		BikanwardaSummonForm::Ward => "bikanwarda-ward",
		BikanwardaSummonForm::Enraged => "bikanwarda-enraged",
	}
}

fn captured_lubikan_icon_request(form: BikanwardaSummonForm) -> CaptureRequest {
	let label = captured_icon_label(form);
	CaptureRequest {
		id: CaptureId::new(label),
		scene: CaptureScene::host(HOST_CAPTURED_BIKANWARDA, label),
		view: CaptureView::look_at(Vec3::new(2.0, 0.9, 12.0), Vec3::ZERO),
		mode: CaptureMode::Shaded,
		resolution: CaptureResolution::ICON,
		lighting: CaptureLighting::studio(),
		revision: CaptureRevision::CURRENT,
		file_stem: label.into(),
		framing: CaptureFraming::ICON,
	}
}

fn request_captured_lubikan_icons(mut client: CaptureClient, mut cache: ResMut<ItemIconCache>) {
	for form in CAPTURED_FORMS {
		cache.remember_ticket(&client.request(captured_lubikan_icon_request(form)));
	}
}

fn realize_captured_lubikan_icons(
	mut commands: Commands,
	hosts: Query<(Entity, &CaptureHostRoot), Without<CaptureHostRealized>>,
) {
	for (entity, host) in &hosts {
		if host.kind != HOST_CAPTURED_BIKANWARDA {
			continue;
		}
		let Some(form) = CAPTURED_FORMS
			.into_iter()
			.find(|&form| captured_icon_label(form) == host.id.as_str())
		else {
			continue;
		};
		let form = match form {
			BikanwardaSummonForm::Ward => BikanwardaForm::Ward,
			BikanwardaSummonForm::Enraged => BikanwardaForm::Enraged,
		};
		// Only the visual assembly belongs in the isolated capture host.
		let recipe = BikanwardaActorRecipe::for_form(form);
		let visual = spawn_fixed_character_assembly(
			&mut commands,
			&recipe.components(),
			Transform::from_scale(Vec3::splat(recipe.uniform_scale())),
		);
		commands.entity(visual).try_insert(ChildOf(entity));
		commands.entity(entity).try_insert(CaptureHostRealized);
	}
}

pub(crate) fn captured_lubikan_icon(
	cache: &ItemIconCache,
	definition: LubikanDefinitionId,
) -> Option<Handle<Image>> {
	let form = BikanwardaSummonForm::from_definition(definition)?;
	cache.shaded(&CaptureId::new(captured_icon_label(form)))
}

fn discover_loadout_items(
	loadout: Option<Res<WorldPlayerLoadout>>,
	mut discovery: ResMut<ItemIconDiscovery>,
	mut subjects: ResMut<ItemCaptureSubjects>,
	mut cache: ResMut<ItemIconCache>,
	mut client: CaptureClient,
) {
	let Some(loadout) = loadout else {
		return;
	};
	if !loadout.is_changed() && discovery.requested_len() > 0 {
		return;
	}
	request_self_lubikan_icon(&mut discovery, &mut client, &mut cache);
	request_inventory_icons(
		&loadout.inventory,
		&mut discovery,
		&mut subjects,
		&mut client,
		&mut cache,
	);
}

fn discover_tanz_icons(
	loadout: Option<Res<WorldPlayerLoadout>>,
	users: Query<&InventoryUser>,
	bags: Query<&Inventory>,
	mut discovery: ResMut<ItemIconDiscovery>,
	mut poses: ResMut<PoseCaptureSubjects>,
	mut cache: ResMut<ItemIconCache>,
	mut client: CaptureClient,
) {
	if let Some(loadout) = loadout.as_deref() {
		request_inventory_tanz_icons(
			&loadout.inventory,
			&mut discovery,
			&mut poses,
			&mut client,
			&mut cache,
		);
	}
	for user in &users {
		let Ok(bag) = bags.get(user.bag) else {
			continue;
		};
		request_inventory_tanz_icons(bag, &mut discovery, &mut poses, &mut client, &mut cache);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn captured_lubikan_icons_use_distinct_form_keys() {
		let mut cache = ItemIconCache::default();
		let mut images = Assets::<Image>::default();
		for form in CAPTURED_FORMS {
			assert!(captured_lubikan_icon(&cache, form.definition_id()).is_none());
			let image = images.add(Image::default());
			let request = captured_lubikan_icon_request(form);
			cache.insert_shaded(request.id, image.clone());
			assert_eq!(captured_lubikan_icon(&cache, form.definition_id()), Some(image));
		}
	}
}
