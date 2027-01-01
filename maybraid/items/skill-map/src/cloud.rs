//! Walking a live skill map in Discovery. One batch per active map, with no
//! physics bodies, lights, particle emitters or individual entities per orb.
use crate::{
	cursor,
	tile_material::TILE_KIND_WATER,
	tiles::{IgnoreRightCollisions, SkillMapTile, TileKind},
	viewport, SkillMapEnabled, SkillMapHeld, SkillMapMember, SkillMapSession, SkillMapSteerLock,
	SkillMapSystems, SkillMapUser, SkillMapViewportCamera,
};
use bevy::{
	asset::embedded_asset,
	camera::visibility::NoFrustumCulling,
	light::NotShadowCaster,
	mesh::Indices,
	prelude::*,
	render::{
		render_resource::{AsBindGroup, PrimitiveTopology},
		storage::ShaderBuffer,
	},
	shader::ShaderRef,
};
use character_items::SkillMapCategory;

/// Published ground heights in world metres. Missing samples are retried as chunks stream in.
pub trait CloudSurface: Resource {
	fn height(&self, xz: Vec2) -> Option<f32>;
}

const GENERATED_MAX_RADIUS: f32 = 22.;
const MIN_RADIUS: f32 = 12.;
const MAX_RADIUS: f32 = 60.;
const TOUCH: f32 = 1.35;
// A single budget per projected field. Reserve two extra quads per
// contact for its glyph and halo, even on an unusually wet map.
const PARTICLE_BUDGET: usize = 4096;
fn stride(cells: usize) -> usize {
	2 + (PARTICLE_BUDGET / cells.max(1)).min(64)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CloudProfile {
	radius: f32,
	pub powers: usize,
}

impl CloudProfile {
	// Two independent samples from item identity. No frame, player or
	// session state, so equipping the same item preserves muscle memory.
	pub(crate) fn generated(seed: u32, kind: crate::map::SkillKind) -> Self {
		let mut n = seed.wrapping_add((kind.power_tile_shader() as u32).wrapping_mul(0x9e37_79b9));
		n = (n ^ (n >> 16)).wrapping_mul(0x7feb_352d);
		n = (n ^ (n >> 15)).wrapping_mul(0x846c_a68b);
		n ^= n >> 16;
		let span = (n & 0xffff) as f32 / 65535.;
		Self {
			radius: MIN_RADIUS + (GENERATED_MAX_RADIUS - MIN_RADIUS) * span * span,
			powers: 8 + ((n >> 16) * 15 / 65536) as usize,
		}
	}
}

#[derive(Resource)]
struct RadiusOverride(Option<f32>);

/// The projected seals in normalized screen coordinates (centre at zero, +Y down)
/// and the radius in metres. Timed feeds do not have spatial contacts.
pub fn inventory_projection(spec: character_items::SkillMapSpec) -> Option<(f32, Vec<Vec2>)> {
	let map = crate::authored_map_from_spec(spec);
	if map.category == SkillMapCategory::Feed {
		return None;
	}
	let grid = crate::map::MapExtents::default();
	let seals = crate::tiles::layout(map, grid)
		.into_iter()
		.filter_map(|((x, y), tile)| {
			matches!(tile, TileKind::Power(_)).then(|| project(grid.tile_center(x, y), 1.0))
		})
		.collect();
	let radius =
		configured_radius().unwrap_or_else(|| CloudProfile::generated(map.seed, map.kind).radius);
	Some((radius, seals))
}

fn configured_radius() -> Option<f32> {
	std::env::var("MAYBRAID_SKILL_CLOUD")
		.ok()?
		.parse::<f32>()
		.ok()
		.filter(|r| r.is_finite() && *r > 0.)
		.map(|r| r.clamp(MIN_RADIUS, MAX_RADIUS))
}

/// Hold-to-show world projection for the spatial maps owned by the skill map plugin.
pub fn install_cloud<G: CloudSurface>(app: &mut App) {
	embedded_asset!(app, "cloud.wesl");
	app.add_plugins(MaterialPlugin::<CloudInk>::default())
		.insert_resource(RadiusOverride(configured_radius()))
		.add_systems(Update, update_prompt.after(SkillMapSystems::Collide))
		.add_systems(
			Update,
			(place::<G>, walk::<G>)
				.chain()
				.in_set(SkillMapSystems::Steer)
				.after(cursor::apply_flicks)
				.before(viewport::track_cursors),
		);
}

fn outer_cell() -> f32 {
	let grid = crate::map::MapExtents::default();
	grid.max.x - grid.tile_size().x * 0.5
}

// Map the square onto a disc, preserving every bearing. Compress the empty
// spawn square to put the first cast within a short run even at 60 metres.
fn project(p: Vec2, radius: f32) -> Vec2 {
	let t = p.abs().max_element() / outer_cell();
	let q = p.normalize_or_zero() * radius * t * (0.36 + 0.64 * t);
	Vec2::new(q.x, -q.y)
}

fn unproject(offset: Vec2, radius: f32) -> Vec2 {
	let v = Vec2::new(offset.x, -offset.y);
	let t = ((0.36_f32.powi(2) + 2.56 * v.length() / radius).sqrt() - 0.36) / 1.28;
	v / v.abs().max_element().max(1e-6) * (outer_cell() * t)
}

// Leave enough vertical tolerance for a walking capsule on sloping terrain.
fn contact_radius(radius: f32) -> f32 {
	(TOUCH * (radius / MAX_RADIUS).sqrt()).max(0.72)
}

// First contact along the swept capsule centre, so a long frame cannot
// skip a target or select a farther one because of ECS iteration order.
fn contact(from: Vec3, to: Vec3, center: Vec3, reach: f32) -> Option<f32> {
	let delta = to - from;
	let m = from - center;
	let c = m.length_squared() - reach * reach;
	if c <= 0. {
		return Some(0.);
	}
	let a = delta.length_squared();
	let b = m.dot(delta);
	let det = b * b - a * c;
	if a < 1e-8 || b >= 0. || det < 0. {
		return None;
	}
	let t = (-b - det.sqrt()) / a;
	(t <= 1.).then_some(t)
}

/// Reuse the prompt slot. Only format text on a hold transition or claim.
#[derive(Component, Default)]
pub(crate) struct ProjectionPrompt(Option<usize>);

fn update_prompt(
	fields: Query<(&SkillMapMember, &Field)>,
	mut prompts: Query<(&SkillMapMember, &mut Text, &mut ProjectionPrompt)>,
) {
	for (owner, mut text, mut shown) in &mut prompts {
		let count = fields
			.iter()
			.find(|(m, f)| m.session == owner.session && f.was_held)
			.map(|(_, f)| f.remaining);
		if count != shown.0 {
			shown.0 = count;
			text.0 = match count {
				None => "Hold to project".into(),
				Some(0) => "Find water".into(),
				Some(1) => "1 seal".into(),
				Some(n) => format!("{n} seals"),
			};
		}
	}
}

struct Orb {
	tile: Entity,
	chart: Vec2,
	center: Vec3,
	code: f32,
	ready: bool,
	spent: bool,
}

#[derive(Component)]
pub(crate) struct Field {
	radius: f32,
	origin: Vec2,
	last: Vec3,
	orbs: Vec<Orb>,
	buffer: Handle<ShaderBuffer>,
	pub(crate) hit: Option<Entity>,
	remaining: usize,
	retry: Timer,
	refresh: bool,
	was_held: bool,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct CloudInk {
	#[storage(0, read_only)]
	cells: Handle<ShaderBuffer>,
	#[uniform(1)]
	profile: Vec4,
}
impl Material for CloudInk {
	fn vertex_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/cloud.wesl").into()
	}
	fn fragment_shader() -> ShaderRef {
		Self::vertex_shader()
	}
	fn alpha_mode(&self) -> AlphaMode {
		AlphaMode::Blend
	}
	fn enable_prepass() -> bool {
		false
	}
	fn enable_shadows() -> bool {
		false
	}
}

// Only topology lives in the mesh. Opaque centres draw last. Each successive
// group uses two vec4s for the world-space centre, map glyph and next cell.
fn geometry(count: usize, stride: usize) -> Mesh {
	let n = count * stride;
	let mut points = Vec::with_capacity(n * 4);
	let mut indices = Vec::with_capacity(n * 6);
	for k in (0..stride).rev() {
		for i in 0..count {
			let b = points.len() as u32;
			for [x, y] in [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]] {
				points.push([x, y, (i * stride + k) as f32]);
			}
			indices.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
		}
	}
	Mesh::new(PrimitiveTopology::TriangleList, default())
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
		.with_inserted_indices(Indices::U32(indices))
}

fn place<G: CloudSurface>(
	mut commands: Commands,
	radius_override: Res<RadiusOverride>,
	enabled: Res<SkillMapEnabled>,
	surface: Option<Res<G>>,
	users: Query<(Entity, &SkillMapUser, &Transform, &SkillMapHeld)>,
	sessions: Query<&SkillMapSession>,
	fields: Query<&SkillMapMember, With<Field>>,
	tiles: Query<(Entity, &SkillMapMember, &SkillMapTile, &Transform)>,
	mut buffers: ResMut<Assets<ShaderBuffer>>,
	mut materials: ResMut<Assets<CloudInk>>,
	mut meshes: ResMut<Assets<Mesh>>,
) {
	if !enabled.0 {
		return;
	}
	let Some(surface) = surface else { return };
	for (user, mapping, pose, held) in &users {
		if !held.0 {
			continue;
		}
		let session = mapping.maps;
		if fields.iter().any(|m| m.session == session) {
			continue;
		}
		let Ok(map) = sessions.get(session) else { continue };
		let Some(spec) = map.presented.filter(|s| s.kind.category() == SkillMapCategory::Map)
		else {
			continue;
		};
		let kind = crate::map::SkillKind::from_item(spec.kind);
		let profile = CloudProfile::generated(spec.seed, kind);
		let radius = radius_override.0.unwrap_or(profile.radius);
		let origin = pose.translation.xz();
		if surface.height(origin).is_none() {
			continue;
		}
		let mut orbs = Vec::new();
		for (tile, m, cell, t) in &tiles {
			if m.session != session {
				continue;
			}
			let code = match cell.kind {
				TileKind::Land => continue,
				TileKind::Water => TILE_KIND_WATER,
				TileKind::Power(k) => k.power_tile_shader(),
			};
			let pos = origin + project(t.translation.xy(), radius);
			orbs.push(Orb {
				tile,
				chart: t.translation.xy(),
				center: Vec3::new(pos.x, 0., pos.y),
				code,
				ready: false,
				spent: false,
			});
		}
		if orbs.is_empty() {
			continue;
		}
		let count = orbs.len();
		let quads = stride(count);
		info!(
			"projecting {count} cells ({} powers) at {origin:?}, radius {radius:.2}m, {} particles/cell",
			orbs.iter().filter(|o| o.code != TILE_KIND_WATER).count(),
			quads - 2
		);
		let buffer = buffers.add(ShaderBuffer::from(vec![Vec4::ZERO; 2 * count]));
		let material = materials.add(CloudInk {
			cells: buffer.clone(),
			profile: Vec4::new(radius, quads as f32, kind.power_tile_shader(), 0.),
		});
		commands.spawn((
			Name::new("Skill cloud"),
			SkillMapMember { user, session },
			Field {
				radius,
				origin,
				last: pose.translation,
				orbs,
				buffer,
				hit: None,
				remaining: 0,
				retry: Timer::from_seconds(0.65, TimerMode::Repeating),
				refresh: true,
				was_held: false,
			},
			Mesh3d(meshes.add(geometry(count, quads))),
			MeshMaterial3d(material),
			Transform::from_translation(pose.translation),
			Visibility::Hidden,
			NoFrustumCulling,
			NotShadowCaster,
		));
	}
}

fn walk<G: CloudSurface>(
	time: Res<Time>,
	enabled: Res<SkillMapEnabled>,
	surface: Option<Res<G>>,
	users: Query<
		(&Transform, &SkillMapHeld, &SkillMapSteerLock),
		(With<SkillMapUser>, Without<SkillMapViewportCamera>, Without<Field>),
	>,
	mut cameras: Query<
		(&SkillMapMember, &mut Transform),
		(With<SkillMapViewportCamera>, Without<Field>),
	>,
	mut fields: Query<(&SkillMapMember, &mut Field, &mut Visibility, &mut Transform)>,
	spent: Query<(), With<IgnoreRightCollisions>>,
	mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
	for (member, mut field, mut visibility, mut anchor) in &mut fields {
		field.hit = None;
		let radius = field.radius;
		let Ok((pose, held, lock)) = users.get(member.user) else {
			*visibility = Visibility::Hidden;
			field.was_held = false;
			continue;
		};
		let active = enabled.0 && held.0 && !lock.locked() && surface.is_some();
		if !active && !field.was_held {
			continue;
		}
		let to = pose.translation;
		// Only the fine motes travel with the player. The shader gets their
		// anchor from this mesh transform without rewriting the cell buffer.
		anchor.set_if_neq(Transform::from_translation(to));
		let from = field.last;
		field.last = to;
		let camera = cameras.iter_mut().find(|(m, _)| m.session == member.session);
		// Each new press starts at the player's feet. Keep the same mesh and
		// spent tiles. Never sweep the path travelled while the field was down.
		let recenter = active && (!field.was_held || to.xz().distance(field.origin) > radius + 3.);
		if active != field.was_held {
			debug!("skill cloud {} at {:?}", if active { "raised" } else { "lowered" }, to.xz());
		}
		if recenter {
			for orb in &mut field.orbs {
				let pos = to.xz() + project(orb.chart, radius);
				orb.center = Vec3::new(pos.x, 0., pos.y);
				orb.ready = false;
			}
			field.origin = to.xz();
			field.refresh = true;
		}
		visibility.set_if_neq(if active { Visibility::Inherited } else { Visibility::Hidden });
		if let Some((_, mut camera)) = camera {
			let p = if active { unproject(to.xz() - field.origin, radius) } else { Vec2::ZERO };
			camera.translation.x = p.x;
			camera.translation.y = p.y;
		}
		field.was_held = active;
		if !active {
			continue;
		}
		let Some(ground) = surface.as_deref() else { continue };
		let sample = field.refresh || field.retry.tick(time.delta()).just_finished();
		let mut dirty = field.refresh;
		field.refresh = false;
		let mut first = None;
		let mut remaining = 0;
		let reach = contact_radius(radius);
		let start = if recenter || from.distance(to) > 12. { to } else { from };
		for orb in &mut field.orbs {
			if sample && !orb.ready {
				if let Some(y) = ground.height(orb.center.xz()).filter(|h| h.is_finite()) {
					orb.center.y =
						y + 1.15 + 0.14 * (orb.center.x * 1.7 + orb.center.z * 0.3).sin();
					orb.ready = true;
					dirty = true;
					if orb.code != TILE_KIND_WATER {
						debug!("power at {:?}", orb.center);
					}
				}
			}
			let hidden = spent.contains(orb.tile);
			if hidden != orb.spent {
				orb.spent = hidden;
				dirty = true
			}
			if !hidden && orb.code != TILE_KIND_WATER {
				remaining += 1;
			}
			if hidden || !orb.ready {
				continue;
			}
			if let Some(t) = contact(start, to, orb.center, reach) {
				if first.is_none_or(|(best, _, _)| t < best) {
					first = Some((t, orb.tile, orb.code))
				}
			}
		}
		field.hit = first.map(|(_, id, _)| id);
		field.remaining =
			remaining - usize::from(first.is_some_and(|(_, _, code)| code != TILE_KIND_WATER));
		if dirty {
			if let Some(mut data) = buffers.get_mut(&field.buffer) {
				data.clear();
				for orb in &field.orbs {
					data.extend_from_slice(&record(orb, &field.orbs));
				}
			}
		}
	}
}

// Link only touching cells of the same ink. The drifting sparks trace
// actual islands of water/power, never connecting across a safe land tile.
// This work runs on a change in occupancy, not every animation frame.
fn record(orb: &Orb, orbs: &[Orb]) -> [Vec4; 2] {
	if orb.spent || !orb.ready {
		return [Vec4::ZERO; 2];
	}
	let next = orbs
		.iter()
		.filter(|n| {
			n.ready
				&& !n.spent && n.code == orb.code
				&& n.tile != orb.tile
				&& n.chart.distance_squared(orb.chart)
					<= crate::map::MapExtents::default().tile_size().length_squared()
		})
		.min_by_key(|n| (n.chart.distance_squared(orb.chart) as u32, n.tile))
		.map_or(Vec4::ZERO, |n| n.center.extend(1.));
	[orb.center.extend(orb.code), next]
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{
		map::{MapExtents, SkillKind, SkillMapId},
		tiles::{self, TileBounds},
		SkillMapEvent,
	};

	#[test]
	fn inventory_seals_round_trip_to_the_power_cells_of_each_owned_map() -> Result<(), &'static str>
	{
		use character_items::{SkillMapKind, SkillMapSpec};
		let grid = MapExtents::default();
		for &kind in SkillMapKind::VALUES {
			let spec = SkillMapSpec::new(kind, 42);
			if kind.category() == SkillMapCategory::Feed {
				assert!(inventory_projection(spec).is_none());
				continue;
			}
			let map = crate::authored_map_from_spec(spec);
			let (radius, marks) = inventory_projection(spec).ok_or("expected a spatial map")?;
			let profile = CloudProfile::generated(map.seed, map.kind);
			assert_eq!(radius, configured_radius().unwrap_or(profile.radius));
			assert_eq!(marks.len(), profile.powers);
			let mut powers: Vec<_> = tiles::layout(map, grid)
				.into_iter()
				.filter_map(|((x, y), tile)| {
					matches!(tile, TileKind::Power(_)).then(|| grid.tile_center(x, y))
				})
				.collect();
			for mark in marks {
				assert!(mark.length() <= 1.001);
				let center = unproject(mark * radius, radius);
				let index = powers
					.iter()
					.position(|cell| cell.distance(center) < 0.001)
					.ok_or("each seal must match a distinct power")?;
				powers.swap_remove(index);
			}
			assert!(powers.is_empty());
		}
		Ok(())
	}

	#[test]
	fn profiles_follow_the_item_and_bound_gpu_work() {
		for kind in SkillKind::ALL {
			let mut sparse = false;
			let mut dense = false;
			for seed in 0..256 {
				let profile = CloudProfile::generated(seed, kind);
				assert_eq!(profile, CloudProfile::generated(seed, kind));
				assert!((MIN_RADIUS..=GENERATED_MAX_RADIUS).contains(&profile.radius));
				assert!((8..=22).contains(&profile.powers));
				sparse |= profile.powers < 12 && profile.radius > 17.;
				dense |= profile.powers > 18 && profile.radius < 15.;
			}
			assert!(dense && sparse);
		}
		for cells in 1..=256 {
			assert!(cells * (stride(cells) - 2) <= PARTICLE_BUDGET);
			assert!(stride(cells) >= 18);
		}
		assert_eq!(geometry(73, stride(73)).count_vertices(), 73 * stride(73) * 4);
	}

	#[test]
	fn whole_grid_fits_and_round_trips() {
		let grid = MapExtents::default();
		for radius in [MIN_RADIUS, GENERATED_MAX_RADIUS, 20., 41., MAX_RADIUS] {
			for x in 0..grid.steps {
				for y in 0..grid.steps {
					let p = grid.tile_center(x, y);
					let q = project(p, radius);
					assert!(q.length() <= radius + 0.0001);
					assert!(p.distance(unproject(q, radius)) < 0.001);
					assert_eq!(q.y.signum(), -p.y.signum());
				}
			}
			assert_eq!(unproject(Vec2::ZERO, radius), Vec2::ZERO);
			assert!((project(grid.tile_center(0, 0), radius).length() - radius).abs() < 0.0001);
		}
	}

	#[test]
	fn first_seals_are_close_but_leave_the_spawn_clear() {
		let grid = MapExtents::default();
		for (x, y) in crate::map::pinned_power_cells(grid.steps) {
			let p = grid.tile_center(x, y);
			let distance = project(p, GENERATED_MAX_RADIUS).length();
			assert!((4.0..=6.8).contains(&distance));
			assert!(project(p, MIN_RADIUS).length() > 3. * contact_radius(MIN_RADIUS));
		}
	}

	#[test]
	fn sweep_detects_crossings_in_three_dimensions() {
		let hit = |p| contact(-Vec3::X * 4., Vec3::X * 4., p, 1.);
		assert_eq!(hit(Vec3::ZERO), Some(0.375));
		assert!(hit(Vec3::X).unwrap() > hit(Vec3::ZERO).unwrap());
		assert_eq!(hit(Vec3::Y * 1.1), None);
		assert_eq!(hit(Vec3::X * 5.1), None);
		assert_eq!(contact(Vec3::Z, Vec3::Z, Vec3::ZERO, 1.), Some(0.));
	}

	#[derive(Resource)]
	struct Ground;
	impl CloudSurface for Ground {
		fn height(&self, _: Vec2) -> Option<f32> {
			Some(0.)
		}
	}

	fn orb(tile: Entity, x: f32) -> Orb {
		Orb {
			tile,
			chart: Vec2::new(x, 0.),
			center: Vec3::new(x, 1.3, 0.),
			code: 2.,
			spent: false,
			ready: true,
		}
	}

	#[test]
	fn spark_paths_respect_land_water_and_spent_cells() {
		let mut world = World::new();
		let a = orb(world.spawn_empty().id(), 8.);
		let mut b = orb(world.spawn_empty().id(), 24.);
		let link = |b: &Orb| record(&a, std::slice::from_ref(b))[1].w;
		assert_eq!(link(&b), 1.);
		b.spent = true;
		assert_eq!(link(&b), 0.);
		b.spent = false;
		b.code = 1.;
		assert_eq!(link(&b), 0.);
		b.code = 2.;
		b.chart.x = 40.;
		assert_eq!(link(&b), 0.);
	}

	#[test]
	fn walking_claims_once_through_the_live_tile_and_water_resets_the_field() {
		let mut app = App::new();
		app.insert_resource(Ground)
			.init_resource::<Time>()
			.init_resource::<SkillMapEnabled>()
			.init_resource::<Assets<ShaderBuffer>>()
			.add_message::<SkillMapEvent>()
			.add_systems(
				Update,
				(walk::<Ground>, tiles::collide_tiles, tiles::restore_spent_tiles).chain(),
			);
		let world = app.world_mut();
		let session = world.spawn(SkillMapSession::default()).id();
		let user = world
			.spawn((
				SkillMapUser::mapping(session),
				Transform::from_xyz(3., 1.3, 0.),
				SkillMapHeld(true),
				SkillMapSteerLock::default(),
			))
			.id();
		let member = SkillMapMember { user, session };
		let map = SkillMapId(0);
		world.spawn((cursor::SkillMapCursor, map, member, Transform::default()));
		let mut tile = |kind| {
			world
				.spawn((
					SkillMapTile { map, kind },
					member,
					Transform::from_xyz(50., 50., 0.),
					TileBounds { half: Vec2::splat(8.) },
				))
				.id()
		};
		let power = tile(TileKind::Power(SkillKind::Fireball));
		let water = tile(TileKind::Water);
		let field = world
			.spawn((
				member,
				Visibility::Hidden,
				Transform::default(),
				Field {
					radius: 60.,
					origin: Vec2::ZERO,
					last: Vec3::new(-3., 1.3, 0.),
					orbs: vec![orb(power, 0.), Orb { code: 1., ..orb(water, 8.) }],
					buffer: default(),
					hit: None,
					remaining: 0,
					retry: Timer::from_seconds(1., TimerMode::Repeating),
					refresh: false,
					was_held: true,
				},
			))
			.id();
		let prompt = world
			.spawn((member, Text::new("Hold to project"), ProjectionPrompt::default()))
			.id();
		app.add_systems(Update, update_prompt.after(tiles::collide_tiles));
		let events = |app: &mut App| {
			app.world_mut()
				.resource_mut::<Messages<SkillMapEvent>>()
				.drain()
				.collect::<Vec<_>>()
		};
		app.update();
		assert_eq!(events(&mut app), [SkillMapEvent::Claim { user, kind: SkillKind::Fireball }]);
		assert!(app.world().get::<IgnoreRightCollisions>(power).is_some());
		assert_eq!(
			app.world().get::<Transform>(field).unwrap().translation,
			Vec3::new(3., 1.3, 0.)
		);
		assert_eq!(app.world().get::<Field>(field).unwrap().origin, Vec2::ZERO);
		assert_eq!(app.world().get::<Text>(prompt).unwrap().0, "Find water");
		assert_eq!(app.world().get::<Visibility>(field), Some(&Visibility::Inherited));
		app.world_mut().get_mut::<Transform>(user).unwrap().translation.x = 0.;
		app.update();
		assert!(events(&mut app).is_empty());
		// Release while crossing the water marker. The previous power must
		// remain spent on the next projection, with no hidden contact.
		app.world_mut().get_mut::<SkillMapHeld>(user).unwrap().0 = false;
		app.world_mut().get_mut::<Transform>(user).unwrap().translation.x = 9.;
		app.update();
		assert!(events(&mut app).is_empty());
		assert_eq!(app.world().get::<Visibility>(field), Some(&Visibility::Hidden));
		assert_eq!(app.world().get::<Text>(prompt).unwrap().0, "Hold to project");
		app.world_mut().get_mut::<SkillMapHeld>(user).unwrap().0 = true;
		app.update();
		assert!(events(&mut app).is_empty());
		assert!(app.world().get::<IgnoreRightCollisions>(power).is_some());
		assert_eq!(app.world().get::<Text>(prompt).unwrap().0, "Find water");
		let water_centre = app.world().get::<Field>(field).unwrap().orbs[1].center;
		app.world_mut().get_mut::<Transform>(user).unwrap().translation = water_centre;
		app.update();
		assert_eq!(events(&mut app), [SkillMapEvent::Fail { user, map }]);
		assert!(app.world().get::<IgnoreRightCollisions>(power).is_none());
		app.update();
		assert!(app.world().get::<SkillMapSteerLock>(user).unwrap().locked());
		assert!(!app.world().get::<Field>(field).unwrap().was_held);
		assert_eq!(app.world().get::<Visibility>(field), Some(&Visibility::Hidden));
		// Use real map offsets for the next projection. Walk across the old
		// positions while released, then raise at a new origin.
		app.world_mut().get_mut::<SkillMapSteerLock>(user).unwrap().remaining = 0.;
		app.world_mut().get_mut::<Field>(field).unwrap().orbs[0].chart = Vec2::X * 40.;
		app.world_mut().get_mut::<SkillMapHeld>(user).unwrap().0 = false;
		app.world_mut().get_mut::<Transform>(user).unwrap().translation.x = -2.;
		app.update();
		assert!(events(&mut app).is_empty());
		assert_eq!(app.world().get::<Text>(prompt).unwrap().0, "Hold to project");
		app.world_mut().get_mut::<SkillMapHeld>(user).unwrap().0 = true;
		app.update();
		assert_eq!(app.world().get::<Field>(field).unwrap().origin.x, -2.);
		assert_eq!(app.world().get::<Text>(prompt).unwrap().0, "1 seal");
		assert!(events(&mut app).is_empty());
		app.world_mut().resource_mut::<SkillMapEnabled>().0 = false;
		app.update();
		assert_eq!(app.world().get::<Visibility>(field), Some(&Visibility::Hidden));
		assert!(events(&mut app).is_empty());
	}
}
