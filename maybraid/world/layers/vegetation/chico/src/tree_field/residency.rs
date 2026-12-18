//! Address leases belong to enabled High owners. Hold compact coverage while
//! upgrading a tree so a failed detail request cannot bring back legacy meshes.
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::entity_disabling::Disabled;
use bevy::prelude::*;
use bevy::tasks::{futures::check_ready, AsyncComputeTaskPool, Task};
use lod::LodViewer;
use std::sync::Arc;
use vegetation_grass_field::{GrassField, GrassFieldSettings, GrassGpuReadiness, GrassGrove};
use vegetation_tree_field::{TreeFieldSettings, TreeGpuReadiness, TreeGrove};

use super::{authored::AuthoredGroveCatalog, GroveGpuVisuals};

#[derive(Clone, Component)]
pub(crate) struct Resident {
	wood: Option<Arc<AuthoredGroveCatalog>>,
	grass: Option<Arc<GrassField>>,
	cover: Option<TreeGrove>,
	retry: u32,
}

impl Resident {
	pub(crate) fn new(visuals: &GroveGpuVisuals) -> Self {
		let grass = visuals.grass.as_ref().map(|_| {
			Arc::new(GrassField::rebuild(visuals.grass_patches(), &GrassFieldSettings::default()))
		});
		Self { wood: visuals.authored.clone(), grass, cover: None, retry: 0 }
	}
}

pub(super) fn install(app: &mut App) {
	app.add_systems(
		Update,
		update_residency
			.after(lod::LodRefreshSystems::VisDrain)
			.before(vegetation_tree_field::collect_catalog_ops)
			.before(vegetation_grass_field::collect_catalog_ops),
	);
}

fn distance(viewers: &[Vec2], min: Vec3, max: Vec3) -> f32 {
	if min.cmpgt(max).any() {
		return f32::INFINITY;
	}
	viewers
		.iter()
		.map(|t| {
			let pos = *t;
			pos.distance(pos.clamp(min.xz(), max.xz()))
		})
		.fold(f32::INFINITY, f32::min)
}

const DETAIL_ADMIT_M: f32 = 165.0;
const DETAIL_RELEASE_M: f32 = 205.0;
const MAX_JOBS: usize = 2;

type DetailJobs = EntityHashMap<Task<Result<Option<TreeGrove>, String>>>;

pub(crate) fn update_residency(
	mut commands: Commands,
	cameras: Query<&Transform, With<LodViewer>>,
	mut viewers: Local<Vec<Vec2>>,
	visibility: super::ownership::GroveVisibility,
	mut owners: Query<(Entity, &mut Resident, Option<&TreeGrove>, Has<GrassGrove>, Has<Disabled>)>,
	trees: Res<TreeGpuReadiness>,
	grass: Res<GrassGpuReadiness>,
	settings: Res<TreeFieldSettings>,
	mut frame: Local<u32>,
	mut jobs: Local<DetailJobs>,
) {
	viewers.clear();
	viewers.extend(cameras.iter().map(|t| t.translation.xz()));
	*frame = frame.wrapping_add(1);
	let mut promote = Vec::new();
	// Entity includes its generation. A completed job cannot publish into a
	// recycled High root, a hidden grove, or a grove left during expansion.
	jobs.retain(|&entity, job| {
		let Ok((_, mut source, _, _, false)) = owners.get_mut(entity) else {
			return false;
		};
		let Some(wood) = &source.wood else {
			return false;
		};
		let bounds = wood.field.bounds;
		if visibility.inactive_in_hierarchy(entity)
			|| distance(&viewers, bounds.min, bounds.max) > DETAIL_RELEASE_M
		{
			return false;
		}
		match check_ready(job) {
			None => return true,
			Some(Ok(Some(grove))) => {
				if settings.diagnostics {
					info!(
						target: "maybraid.tree_field",
						?entity,
						branches = grove.0.branches.len(),
						leaves = grove.0.leaves.len(),
						"grove detail upgrade"
					);
				}
				commands.entity(entity).insert(grove);
				source.retry = frame.saturating_add(1);
			}
			Some(Ok(None)) => source.retry = frame.saturating_add(30),
			Some(Err(reason)) => {
				warn!(?entity, reason, "keeping compact GPU coverage");
				source.retry = u32::MAX;
			}
		}
		false
	});
	for (entity, mut source, current, has_grass, disabled) in &mut owners {
		if disabled || visibility.inactive_in_hierarchy(entity) {
			if current.is_some() || has_grass {
				commands.entity(entity).remove::<(TreeGrove, GrassGrove)>();
				source.cover = None;
				source.retry = 0;
			}
			continue;
		}
		if let Some(field) = &source.grass {
			let dist = distance(&viewers, field.bounds.min, field.bounds.max);
			// Prewarm before the 90 m drop line. Keep both sides resident
			// during a crossing without allocating the entire 1 km ring.
			if has_grass && dist > 150.0 {
				commands.entity(entity).remove::<GrassGrove>();
			} else if !has_grass && dist < 120.0 && !field.is_empty() {
				if let Some(lease) = grass.reserve(field.slot_count()) {
					let mut field = field.as_ref().clone();
					field.gpu_reservation = Some(lease);
					commands.entity(entity).insert(GrassGrove(Arc::new(field)));
				} else if *frame % 120 == 0 {
					warn!(?entity, "waiting for grass coverage lease");
				}
			}
		}
		let Some(wood) = &source.wood else {
			continue;
		};
		let field = &wood.field;
		let dist = distance(&viewers, field.bounds.min, field.bounds.max);
		let Some(cover) = &source.cover else {
			let counts = [field.plants.len(), field.branches.len(), field.leaves.len()];
			if let Some(lease) = trees.reserve(counts) {
				let mut compact = field.as_ref().clone();
				compact.gpu_reservation = Some(lease);
				let grove = TreeGrove(Arc::new(compact));
				commands.entity(entity).insert(grove.clone());
				source.cover = Some(grove);
			} else if *frame % 120 == 0 {
				warn!(?entity, ?counts, "waiting for tree coverage lease");
			}
			continue;
		};
		let detailed = current.is_some_and(|g| !Arc::ptr_eq(&g.0, &cover.0));
		if detailed && dist > DETAIL_RELEASE_M {
			commands.entity(entity).insert(cover.clone());
		} else if !detailed
			&& dist <= DETAIL_ADMIT_M
			&& source.retry <= *frame
			&& !jobs.contains_key(&entity)
		{
			promote.push((dist, entity));
		}
	}
	// First give every new owner coverage. Only then spend the spare budget
	// on detail, nearest first. Never build a graph to discover it won't fit.
	promote.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
	for (_, entity) in promote.into_iter().take(MAX_JOBS - jobs.len()) {
		let Ok((_, mut source, ..)) = owners.get_mut(entity) else {
			continue;
		};
		let Some(wood) = &source.wood else {
			continue;
		};
		let Some(lease) = trees.reserve_detail(wood.detail_counts) else {
			source.retry = frame.saturating_add(30);
			continue;
		};
		let wood = Arc::clone(wood);
		let backend = trees.clone();
		let settings = settings.clone();
		jobs.insert(
			entity,
			AsyncComputeTaskPool::get().spawn(async move {
				let mut detail = AuthoredGroveCatalog::detail(&wood.plants, &settings)?;
				let counts = [detail.plants.len(), detail.branches.len(), detail.leaves.len()];
				// Hanging accents depend on the exact structural envelope.
				if counts == wood.detail_counts {
					detail.gpu_reservation = Some(lease);
				} else {
					drop(lease);
					detail.gpu_reservation = backend.reserve_detail(counts);
					if detail.gpu_reservation.is_none() {
						return Ok(None);
					}
				}
				Ok(Some(TreeGrove(Arc::new(detail))))
			}),
		);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{ChicoGroveHost, ForestGroveKind, ForestGroveRecipe, ForestLayer};
	use vegetation_grass_field::GrassGroveCatalog;
	use vegetation_groves::GroveExtent;
	use vegetation_tree_field::{GroveId, TreeGroveCatalog};

	fn grove(kind: ForestGroveKind) -> crate::ForestGroveTile {
		let at = if kind == ForestGroveKind::JungleMassives {
			Vec3::new(1600., 0., 1800.)
		} else {
			Vec3::ZERO
		};
		ForestGroveRecipe::uniform(kind, GroveExtent::new(at, at + Vec3::new(100., 1., 100.)))
			.grow(&crate::grove::forest_world_sample())
	}

	#[test]
	fn coverage_retains_every_plant_and_restores_full_geometry() -> anyhow::Result<()> {
		let settings = super::super::owner_settings();
		for kind in [
			ForestGroveKind::PalmShade,
			ForestGroveKind::JungleMassives,
			ForestGroveKind::TemperateLowerMassives,
			ForestGroveKind::Orchard,
			ForestGroveKind::ConiferMassives,
		] {
			let tile = if kind == ForestGroveKind::ConiferMassives {
				(0..16)
					.map(|i| {
						let at = Vec3::new((i % 4) as f32 * 100., 0., (i / 4) as f32 * 100.);
						ForestGroveRecipe::uniform(
							kind,
							GroveExtent::new(at, at + Vec3::new(100., 1., 100.)),
						)
						.grow(&crate::grove::forest_world_sample())
					})
					.find(|t| !t.plant_sites().is_empty())
					.expect("conifer fixture")
			} else {
				grove(kind)
			};
			let compact = AuthoredGroveCatalog::build(&[tile], &settings, true)
				.map_err(anyhow::Error::msg)?;
			let full = AuthoredGroveCatalog::detail(&compact.plants, &settings)
				.map_err(anyhow::Error::msg)?;
			assert!(!full.plants.is_empty(), "{kind:?}");
			assert_eq!(compact.field.plants.len(), full.plants.len());
			assert!(compact.field.branches.len() <= 10 * full.plants.len());
			assert!(compact.field.leaves.len() <= 8 * full.plants.len());
			for (a, b) in compact.field.plants.iter().zip(&full.plants) {
				assert_eq!((a.plant_id, a.root, a.species), (b.plant_id, b.root, b.species));
				assert_eq!(a.branch_count > 0, b.branch_count > 0);
				assert_eq!(a.leaf_count > 0, b.leaf_count > 0);
			}
			eprintln!(
				"{kind:?} {} plants, full {} wood/{} foliage, compact {} wood/{} foliage, {} -> {} bytes",
				full.plants.len(),
				full.branches.len(),
				full.leaves.len(),
				compact.field.branches.len(),
				compact.field.leaves.len(),
				full.upload_bytes(),
				compact.field.upload_bytes()
			);
			assert!(compact.field.upload_bytes() < full.upload_bytes());
		}
		Ok(())
	}

	#[test]
	#[ignore = "requires a native graphics adapter"]
	fn pressure_keeps_one_gpu_owner_and_recovers_detail() -> anyhow::Result<()> {
		use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;

		let _lock = GroveGpuVisuals::lock_admission();
		let mut app = App::new();
		app.add_plugins(
			DefaultPlugins
				.build()
				.disable::<bevy::winit::WinitPlugin>()
				.disable::<PipelinedRenderingPlugin>()
				.set(WindowPlugin {
					primary_window: None,
					exit_condition: bevy::window::ExitCondition::DontExit,
					..default()
				}),
		);
		super::super::register_world_tree_field(&mut app);
		while app.plugins_state() == bevy::app::PluginsState::Adding {
			bevy::tasks::tick_global_task_pools_on_main_thread();
		}
		app.finish();
		app.cleanup();
		let viewer = app.world_mut().spawn((LodViewer, Transform::IDENTITY)).id();
		app.update();
		let backend = app.world().resource::<TreeGpuReadiness>().clone();
		assert!(backend.supports_submission());
		let hosts = ChicoGroveHost::for_tiles(
			&[grove(ForestGroveKind::TemperateLowerMassives), grove(ForestGroveKind::TallGrass)],
			ForestLayer::LowerCanopy,
		);
		assert_eq!(hosts.len(), 1);
		let visuals = hosts[0].gpu_visuals();
		assert!(visuals.streamed && visuals.replaces_kits());
		let parent = app.world_mut().spawn_empty().id();
		let owner = app.world_mut().spawn((Resident::new(visuals), ChildOf(parent))).id();
		let id = GroveId::from_entity(owner);
		app.update();
		let compact = app.world().get::<TreeGrove>(owner).unwrap().0.branches.len();
		// Address-space pressure only. This lease is never uploaded or drawn.
		let blocker = backend.reserve([0, 786432, 0]).unwrap();
		app.update();
		assert_eq!(
			app.world().resource::<TreeGroveCatalog>().source(id).unwrap().branches.len(),
			compact
		);
		assert!(app.world().resource::<GrassGroveCatalog>().contains(id));
		drop(blocker);
		for _ in 0..180 {
			app.update();
			if app.world().resource::<TreeGroveCatalog>().source(id).unwrap().branches.len()
				> compact
			{
				break;
			}
			std::thread::sleep(std::time::Duration::from_millis(2));
		}
		assert!(
			app.world().resource::<TreeGroveCatalog>().source(id).unwrap().branches.len() > compact
		);
		assert_eq!(app.world().resource::<TreeGroveCatalog>().live_grove_count(), 1);
		app.world_mut().get_mut::<Transform>(viewer).unwrap().translation = Vec3::X * 800.;
		app.update();
		assert_eq!(
			app.world().resource::<TreeGroveCatalog>().source(id).unwrap().branches.len(),
			compact
		);
		assert!(!app.world().resource::<GrassGroveCatalog>().contains(id));
		app.world_mut().entity_mut(parent).insert(Disabled);
		app.update();
		assert!(!app.world().resource::<TreeGroveCatalog>().contains(id));
		app.world_mut().entity_mut(parent).remove::<Disabled>();
		app.update();
		assert!(app.world().resource::<TreeGroveCatalog>().contains(id));
		app.world_mut().entity_mut(owner).insert(Disabled);
		app.update();
		assert!(!app.world().resource::<TreeGroveCatalog>().contains(id));
		app.world_mut().entity_mut(owner).remove::<Disabled>();
		app.update();
		assert!(app.world().resource::<TreeGroveCatalog>().contains(id));
		// Retirement changes visibility without inserting Disabled. During
		// budgeted despawn the outgoing host must surrender both GPU leases.
		app.world_mut().get_mut::<Transform>(viewer).unwrap().translation = Vec3::ZERO;
		app.update();
		assert!(app.world().resource::<GrassGroveCatalog>().contains(id));
		app.world_mut()
			.entity_mut(parent)
			.insert((lod::hcsg::RetiredHost, Visibility::Hidden));
		let replacement = app.world_mut().spawn(Resident::new(visuals)).id();
		let next = GroveId::from_entity(replacement);
		app.update();
		let trees = app.world().resource::<TreeGroveCatalog>();
		let grass = app.world().resource::<GrassGroveCatalog>();
		assert!(!trees.contains(id) && !grass.contains(id));
		assert!(trees.contains(next) && grass.contains(next));
		assert_eq!(trees.live_grove_count(), 1);
		GroveGpuVisuals::admit(false);
		Ok(())
	}
}
