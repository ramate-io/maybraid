//! Opt-in presentation receipts. One HCSG key encodes both the unwarped
//! tile and forest layer. The scene entity includes its reuse generation.
use super::residency::Resident;
use bevy::ecs::{entity_disabling::Disabled, query::Allow, system::SystemParam};
use bevy::prelude::*;
use lod::gen::Id;
use std::collections::HashMap;
use vegetation_grass_field::{GrassGroveCatalog, GroveId};
use vegetation_tree_field::TreeGroveCatalog;

// LodScene stamps the root immediately and budgets the descendant walk.
// A global field presenter must not keep submitting children during that gap.
#[derive(SystemParam)]
pub(super) struct GroveVisibility<'w, 's> {
	parents: Query<'w, 's, &'static ChildOf, Allow<Disabled>>,
	disabled: Query<'w, 's, (), With<Disabled>>,
}

impl GroveVisibility<'_, '_> {
	pub(super) fn ancestor_hidden(&self, entity: Entity) -> bool {
		self.parents
			.iter_ancestors::<ChildOf>(entity)
			.any(|p| self.disabled.contains(p))
	}
}

#[derive(Component, Clone, Copy)]
pub(crate) struct GroveOwner {
	pub id: Id,
	pub gpu: bool,
}

pub(super) fn audit(
	owners: Query<(Entity, &GroveOwner)>,
	visibility: GroveVisibility,
	residents: Query<Entity, With<Resident>>,
	trees: Option<Res<TreeGroveCatalog>>,
	grass: Option<Res<GrassGroveCatalog>>,
	mut seen: Local<HashMap<Id, (Entity, bool, bool)>>,
	mut previous: Local<HashMap<Id, (Entity, bool)>>,
	mut current: Local<HashMap<Id, (Entity, bool)>>,
) {
	current.clear();
	for (entity, owner) in &owners {
		if visibility.ancestor_hidden(entity) {
			continue;
		}
		let state = (entity, owner.gpu);
		if let Some(prior) = current.insert(owner.id, state) {
			error!(
				target: "maybraid.grove_owner",
				tile_layer = ?owner.id,
				?prior,
				?state,
				"duplicate enabled grove owners"
			);
			debug_assert_eq!(prior, state, "duplicate enabled grove owners");
		}
		if previous.get(&owner.id) != Some(&state) {
			info!(
				target: "maybraid.grove_owner",
				tile_layer = ?owner.id,
				generation = ?entity,
				gpu = owner.gpu,
				"grove present"
			);
		}
	}
	for (id, (entity, _)) in previous.iter() {
		if !current.contains_key(id) {
			info!(
				target: "maybraid.grove_owner",
				tile_layer = ?id,
				generation = ?entity,
				"grove retire"
			);
		}
	}
	std::mem::swap(&mut *previous, &mut *current);
	let mut live = HashMap::with_capacity(seen.len());
	for entity in &residents {
		let id = GroveId::from_entity(entity);
		let wood = trees.as_ref().is_some_and(|cat| cat.contains(id));
		let cover = grass.as_ref().is_some_and(|cat| cat.contains(id));
		if !wood && !cover {
			continue;
		}
		let Some((generation, owner)) = visibility
			.parents
			.iter_ancestors::<ChildOf>(entity)
			.find_map(|p| owners.get(p).ok())
		else {
			continue;
		};
		let state = (entity, wood, cover);
		let other = live.insert(owner.id, state);
		if !owner.gpu || other.is_some() || visibility.ancestor_hidden(entity) {
			error!(
				target: "maybraid.grove_owner",
				tile_layer = ?owner.id,
				?generation,
				?other,
				?state,
				"catalog ownership conflict"
			);
			debug_assert!(false, "catalog ownership conflict");
		}
		if seen.get(&owner.id) != Some(&state) {
			info!(
				target: "maybraid.grove_owner",
				tile_layer = ?owner.id,
				?generation,
				?entity,
				wood,
				grass = cover,
				"grove catalogs"
			);
		}
	}
	*seen = live;
}
