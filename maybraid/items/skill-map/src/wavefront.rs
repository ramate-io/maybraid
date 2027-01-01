//! All strips of one front share a mesh, material and clock. Neither the
//! individual rocks nor the streamers are ECS entities. Only the gameplay
//! objects (burst, flight, contact beads) take part in collision.
use crate::{burst::*, effects::*, fireball_trail::FireballTrail};
use bevy::{
	asset::embedded_asset,
	camera::{primitives::Aabb, visibility::NoAutoAabb},
	light::NotShadowCaster,
	mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef},
	pbr::{MaterialPipeline, MaterialPipelineKey},
	prelude::*,
	reflect::TypePath,
	render::render_resource::{
		AsBindGroup, PrimitiveTopology, RenderPipelineDescriptor, SpecializedMeshPipelineError,
	},
	shader::ShaderRef,
};
use projectiles::{ProjectileContact, ProjectileSystems};

pub(crate) fn install(app: &mut App) {
	bevy::shader::load_shader_library!(app, "rockadder.wesl");
	embedded_asset!(app, "wavefront.wesl");
	app.add_plugins(MaterialPlugin::<Ink>::default())
		.add_systems(Startup, setup)
		.add_systems(Update, retire)
		.add_systems(PostUpdate, impact.after(ProjectileSystems::Sweep));
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct Ink {
	#[uniform(0)]
	span: Vec4,
	solid: bool,
}
impl Material for Ink {
	fn vertex_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/wavefront.wesl").into()
	}
	fn fragment_shader() -> ShaderRef {
		Self::vertex_shader()
	}
	fn alpha_mode(&self) -> AlphaMode {
		if self.solid {
			AlphaMode::Opaque
		} else {
			AlphaMode::Blend
		}
	}
	fn enable_prepass() -> bool {
		false
	}
	fn enable_shadows() -> bool {
		false
	}
	fn specialize(
		_: &MaterialPipeline,
		d: &mut RenderPipelineDescriptor,
		_: &MeshVertexBufferLayoutRef,
		_: MaterialPipelineKey<Self>,
	) -> Result<(), SpecializedMeshPipelineError> {
		d.primitive.cull_mode = None;
		Ok(())
	}
}

#[derive(Component)]
struct Expires(std::time::Duration);

struct Layer {
	mesh: Handle<Mesh>,
	ink: Handle<Ink>,
	lifetime: f32,
	bounds: Aabb,
}
impl Layer {
	fn spawn(&self, commands: &mut Commands, time: &Time, at: Vec3) -> Entity {
		self.spawn_aged(commands, time, at, std::time::Duration::ZERO)
	}
	fn spawn_aged(
		&self,
		commands: &mut Commands,
		time: &Time,
		at: Vec3,
		age: std::time::Duration,
	) -> Entity {
		let start = time.elapsed_secs_wrapped() - age.as_secs_f32();
		commands
			.spawn((
				Name::new("skill wavefront"),
				Mesh3d(self.mesh.clone()),
				MeshMaterial3d(self.ink.clone()),
				MeshTag::with_type::<Ink>(start.to_bits()),
				Transform::from_translation(at),
				NoAutoAabb,
				self.bounds,
				NotShadowCaster,
				Expires(
					time.elapsed().saturating_sub(age)
						+ std::time::Duration::from_secs_f32(self.lifetime),
				),
			))
			.id()
	}
}
#[derive(Resource)]
pub(crate) struct Fronts {
	wake: Layer,
	blast: Layer,
	echo: Layer,
	stone: Layer,
	ripples: Layer,
	ascent: Layer,
}
impl Fronts {
	pub fn wave(&self, commands: &mut Commands, time: &Time, at: Vec3) {
		self.echo.spawn(commands, time, at);
	}
	pub fn launch(&self, commands: &mut Commands, time: &Time, at: Vec3) {
		self.ascent.spawn(commands, time, at);
	}
	pub fn quake(&self, commands: &mut Commands, time: &Time, at: Vec3) {
		// contact_bursts advances by one delta on the spawn frame too.
		self.stone.spawn_aged(commands, time, at, time.delta());
		self.ripples.spawn_aged(commands, time, at, time.delta());
	}
	pub fn mantle(&self, commands: &mut Commands, time: &Time, head: Entity) {
		let wake = self.wake.spawn(commands, time, Vec3::ZERO);
		commands.entity(head).add_child(wake);
	}
}

// Each row is (brush ID in wavefront.wesl, copies, segments per strip).
// Vertex x runs along the strip, y selects the bank, z packs the brush and copy.
const WAKE: &[(u32, u32, u32)] = &[(0, 14, 1), (1, 12, 40), (2, 1, 1)];
const BLAST: &[(u32, u32, u32)] = &[(3, 22, 1), (4, 3, 96), (5, 30, 20), (6, 90, 1), (7, 1, 1)];
const ECHO: &[(u32, u32, u32)] = &[(8, 6, 160), (9, 20, 44), (10, 140, 1)];
// Twelve staggered rows with 6, 8, ... 28 columns. Brush 20 uses indexed
// solids instead of strips, sharing eight corners across all six faces.
const COLUMNS: u32 = 204;
const STACK: u32 = 20;
const STONE: &[(u32, u32, u32)] = &[(STACK, COLUMNS, 0), (13, 24, 4)];
const RIPPLES: &[(u32, u32, u32)] = &[(12, 1, 1), (14, 72, 1)];
const ASCENT: &[(u32, u32, u32)] =
	&[(15, 4, 128), (16, 14, 56), (17, 9, 96), (18, 180, 1), (19, 1, 1)];

fn add_column(points: &mut Vec<[f32; 3]>, indices: &mut Vec<u32>, id: u32) {
	// Alternating three and four tiers. Each lower/upper pair uses two
	// brush IDs. All tiers retain their column ID in the low byte.
	for level in 0..(3 + id % 2) {
		let base = points.len() as u32;
		for upper in 0..2 {
			let code = ((STACK + level * 2 + upper) * 256 + id) as f32;
			for [x, z] in [[0., -1.], [1., -1.], [1., 1.], [0., 1.]] {
				points.push([x, z, code]);
			}
		}
		for [a, b, c, d] in
			[[0, 1, 2, 3], [4, 7, 6, 5], [0, 4, 5, 1], [1, 5, 6, 2], [2, 6, 7, 3], [3, 7, 4, 0]]
		{
			indices.extend([a, b, c, a, c, d].map(|v: u32| base + v));
		}
	}
}

fn geometry(rows: &[(u32, u32, u32)]) -> Mesh {
	let mut points = Vec::new();
	let mut indices = Vec::new();
	for &(brush, count, segments) in rows {
		for i in 0..count {
			if brush == STACK {
				add_column(&mut points, &mut indices, i);
				continue;
			}
			for j in 0..=segments {
				let b = points.len() as u32;
				let u = j as f32 / segments as f32;
				for side in [-1., 1.] {
					points.push([u, side, (brush * 256 + i) as f32]);
				}
				if j < segments {
					indices.extend([b, b + 1, b + 2, b + 2, b + 1, b + 3]);
				}
			}
		}
	}
	Mesh::new(PrimitiveTopology::TriangleList, default())
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
		.with_inserted_indices(Indices::U32(indices))
}

fn setup(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut inks: ResMut<Assets<Ink>>,
	time: Res<Time>,
) {
	let mut layer = |rows: &[(u32, u32, u32)], radius, travel, lifetime, solid, reach: f32| Layer {
		// The input positions encode strokes. Bound their maximum shader
		// displacement instead of using the packed vertex coordinates.
		bounds: Aabb::from_min_max(Vec3::splat(-reach), Vec3::splat(reach)),
		mesh: meshes.add(geometry(rows)),
		ink: inks.add(Ink {
			span: Vec4::new(radius, travel, lifetime, time.wrap_period().as_secs_f32()),
			solid,
		}),
		lifetime,
	};
	commands.insert_resource(Fronts {
		wake: layer(WAKE, FIREBALL_RADIUS, FIREBALL_SPEED, FIREBALL_MAX_AGE, false, 14.),
		blast: layer(BLAST, 5.4, 0.36, 1.48, false, 10.),
		echo: layer(ECHO, DUMBWAVE_RADIUS, DUMBWAVE_PULSE_SECS, 1.62, false, DUMBWAVE_RADIUS + 2.),
		stone: layer(
			STONE,
			ROCKADDER_RADIUS,
			ROCKADDER_SECS,
			ROCKADDER_SECS + 1.12,
			true,
			ROCKADDER_RADIUS + 7.,
		),
		ripples: layer(
			RIPPLES,
			ROCKADDER_RADIUS,
			ROCKADDER_SECS,
			ROCKADDER_SECS + 1.12,
			false,
			ROCKADDER_RADIUS + 7.,
		),
		ascent: layer(
			ASCENT,
			COSIMO_BURST_RADIUS,
			COSIMO_BURST_SECS,
			COSIMO_BURST_SECS + 2.8,
			false,
			COSIMO_LAUNCH_HEIGHT + 8.,
		),
	});
}

fn retire(mut commands: Commands, time: Res<Time>, fronts: Query<(Entity, &Expires)>) {
	for (entity, until) in &fronts {
		if time.elapsed() >= until.0 {
			commands.entity(entity).try_despawn();
		}
	}
}

// Penetration can report several contacts in one sweep. A bead or a second
// surface must never replay the head's first flash.
fn impact(
	mut commands: Commands,
	time: Res<Time>,
	fronts: Res<Fronts>,
	mut events: MessageReader<ProjectileContact>,
	mut heads: Query<&mut FireballTrail>,
) {
	for hit in events.read() {
		let Ok(mut trail) = heads.get_mut(hit.projectile) else { continue };
		if !trail.struck {
			trail.struck = true;
			fronts.blast.spawn(&mut commands, &time, hit.point);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn bounded_indexed_strips() {
		for rows in [WAKE, BLAST, ECHO, STONE, RIPPLES, ASCENT] {
			let m = geometry(rows);
			assert!(m.count_vertices() < 6000);
			assert!(m.indices().unwrap().iter().all(|i| i < m.count_vertices()));
			assert!(rows.iter().all(|&(brush, n, s)| n <= 256 && (brush == STACK || s > 0)));
		}
	}

	#[test]
	fn rockadder_stack_corners_share_column_and_level() {
		let mut points = Vec::new();
		let mut indices = Vec::new();
		let mut tiers = 0;
		for column in 0..COLUMNS {
			let start = points.len();
			add_column(&mut points, &mut indices, column);
			let stack = &points[start..];
			assert_eq!(stack.len(), 8 * (3 + column as usize % 2));
			for (level, cube) in stack.chunks_exact(8).enumerate() {
				for (i, point) in cube.iter().enumerate() {
					let key = point[2] as u32;
					assert_eq!(key % 256, column);
					assert_eq!(key / 256, STACK + 2 * level as u32 + (i / 4) as u32);
				}
				tiers += 1;
			}
		}
		assert_eq!(tiers, 714);
		assert_eq!(indices.len(), tiers * 36);
		for (tier, faces) in indices.chunks_exact(36).enumerate() {
			assert!(faces.iter().all(|i| *i as usize / 8 == tier));
		}
	}

	#[test]
	fn rockadder_reuses_two_layers_across_casts() {
		let mut app = App::new();
		app.init_resource::<Time>()
			.init_resource::<Assets<Mesh>>()
			.init_resource::<Assets<Ink>>()
			.add_systems(Startup, setup)
			.add_systems(Update, retire);
		app.update();
		let w = app.world_mut();
		let mesh_count = w.resource::<Assets<Mesh>>().len();
		let mut queue = bevy::ecs::world::CommandQueue::default();
		for at in [Vec3::ZERO, Vec3::X] {
			w.resource::<Fronts>().quake(
				&mut Commands::new(&mut queue, w),
				w.resource::<Time>(),
				at,
			);
		}
		queue.apply(w);
		let mut layers = w.query_filtered::<&Mesh3d, With<Expires>>();
		assert_eq!(layers.iter(w).count(), 4);
		for mesh in [&w.resource::<Fronts>().stone.mesh, &w.resource::<Fronts>().ripples.mesh] {
			assert_eq!(layers.iter(w).filter(|m| &m.0 == mesh).count(), 2);
		}
		w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs(2));
		app.update();
		assert_eq!(layers.iter(app.world()).count(), 0);
		assert_eq!(app.world().resource::<Assets<Mesh>>().len(), mesh_count);
	}

	#[test]
	fn ripple_clock_includes_the_first_contact_step() {
		let mut app = App::new();
		app.init_resource::<Time>()
			.init_resource::<Assets<Mesh>>()
			.init_resource::<Assets<Ink>>()
			.add_systems(Startup, setup);
		app.update();
		let w = app.world_mut();
		let mut queue = bevy::ecs::world::CommandQueue::default();
		let time = &mut *w.resource_mut::<Time>();
		time.advance_by(std::time::Duration::from_secs(9));
		time.advance_by(std::time::Duration::from_millis(40));
		w.resource::<Fronts>().quake(
			&mut Commands::new(&mut queue, w),
			w.resource::<Time>(),
			Vec3::ZERO,
		);
		queue.apply(w);
		let mut layers = w.query::<(&MeshTag, &Expires)>();
		assert_eq!(layers.iter(w).count(), 2);
		for (tag, end) in layers.iter(w) {
			assert_eq!(f32::from_bits(tag.value), 9.);
			assert!((end.0.as_secs_f32() - (9. + ROCKADDER_SECS + 1.12)).abs() < 0.0001);
		}
	}

	#[test]
	fn one_impact_per_head_then_retire() {
		let mut app = App::new();
		app.init_resource::<Time>()
			.init_resource::<Assets<Mesh>>()
			.init_resource::<Assets<Ink>>()
			.add_message::<ProjectileContact>()
			.add_systems(Startup, setup)
			.add_systems(Update, (impact, retire).chain());
		let w = app.world_mut();
		let head = w.spawn_empty().id();
		let other = w.spawn_empty().id();
		crate::fireball_trail::dress_trail(&mut w.commands(), head, Vec3::ZERO);
		w.flush();
		for (projectile, point) in [(other, Vec3::Z), (head, Vec3::X), (head, Vec3::Y)] {
			w.write_message(ProjectileContact {
				projectile,
				source: None,
				target: other,
				point,
				normal: Vec3::Y,
			});
		}
		app.update();
		let w = app.world_mut();
		let mut hits = w.query_filtered::<&Transform, With<Expires>>();
		assert_eq!(hits.single(w).unwrap().translation, Vec3::X);
		w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs(2));
		app.update();
		assert_eq!(hits.iter(app.world()).count(), 0);
	}
}
