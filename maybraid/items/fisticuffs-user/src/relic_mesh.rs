//! Cache each blade once, independently of its partner or wielder.
use crate::FisticuffsUser;
use bevy::prelude::*;
use character_items::Relic;
use characters::CharacterRoot;
use std::collections::HashMap;

#[derive(Component)]
pub(crate) struct HeldRelic(usize, Relic);

pub(crate) fn display(
	mut commands: Commands,
	users: Query<&FisticuffsUser>,
	roots: Query<
		(Entity, &ChildOf, Option<&Children>),
		(With<CharacterRoot>, With<player::PlayerVisual>),
	>,
	mut equipped: Query<(&HeldRelic, &mut Transform)>,
	meshes: Option<ResMut<Assets<Mesh>>>,
	materials: Option<ResMut<Assets<StandardMaterial>>>,
	mut cache: Local<Option<(HashMap<Relic, Handle<Mesh>>, Handle<StandardMaterial>)>>,
) {
	let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
	for (root, parent, children) in &roots {
		let held = users
			.get(parent.parent())
			.ok()
			.and_then(|u| Some((u.guard.hands.or(u.guard.carry)?, u.guard.blades)));
		let mut present = [false; 2];
		for id in children.into_iter().flat_map(|c| c.iter()) {
			let Ok((slot, mut tf)) = equipped.get_mut(id) else { continue };
			if let Some((hands, _)) = held.filter(|(_, pair)| pair[slot.0] == Some(slot.1)) {
				*tf = hands[slot.0];
				present[slot.0] = true;
			} else {
				commands.entity(id).try_despawn();
			}
		}
		let Some((hands, pair)) = held else { continue };
		let (models, paint) = cache.get_or_insert_with(|| {
			(
				HashMap::new(),
				materials.add(StandardMaterial { unlit: true, cull_mode: None, ..default() }),
			)
		});
		for i in 0..2 {
			if let Some(blade) = pair[i].filter(|_| !present[i]) {
				commands.spawn((
					Name::new(blade.name()),
					HeldRelic(i, blade),
					Mesh3d(models.entry(blade).or_insert_with(|| meshes.add(blade.mesh())).clone()),
					MeshMaterial3d(paint.clone()),
					hands[i],
					ChildOf(root),
				));
			}
		}
	}
}
