//! One shared strip mesh, material and dense GPU buffer. A visual may outlive its
//! firing anchor, but has no collider, sound or damage components.
use crate::{
	muzzle_world, projectiles::tick_lasers, LaserBeam, LaserPalette, LaserStyle, WeaponsArmed,
};
use bevy::{
	asset::embedded_asset,
	camera::{
		primitives::Aabb,
		visibility::{NoAutoAabb, VisibilitySystems},
	},
	light::NotShadowCaster,
	mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef},
	pbr::{MaterialPipeline, MaterialPipelineKey},
	prelude::*,
	render::{
		render_resource::{
			AsBindGroup, PrimitiveTopology, RenderPipelineDescriptor, SpecializedMeshPipelineError,
		},
		storage::ShaderBuffer,
	},
	shader::{load_shader_library, ShaderRef},
};
use maybraid_spawns_projectiles::ProjectileVisual;
use projectiles::{Flight, ProjectileSystems};

/// Scripted endpoints for the firing range. Spawn alongside a LaserStyle.
/// Despawning the source plays the same release as letting go of the trigger.
#[derive(Component, Clone, Copy)]
pub struct LaserTrailPreview {
	pub start: Vec3,
	pub end: Vec3,
	pub radius: f32,
	pub age: f32,
	pub contact: bool,
	pub released: bool,
}

pub struct LaserTrailPlugin;
impl Plugin for LaserTrailPlugin {
	fn build(&self, app: &mut App) {
		load_shader_library!(app, "laser_strokes.wesl");
		embedded_asset!(app, "laser_trail.wesl");
		app.add_plugins(MaterialPlugin::<LaserTrailMaterial>::default())
			.add_systems(Startup, LaserTrailAssets::setup)
			.add_systems(
				PostUpdate,
				(
					spawn_bolt_trails
						.after(maybraid_spawns_projectiles::realize_projectiles)
						.before(sync_trails),
					spawn_previews.before(VisibilitySystems::VisibilityPropagate),
					sync_trails
						.after(tick_lasers)
						.after(ProjectileSystems::Sweep)
						.after(VisibilitySystems::VisibilityPropagate)
						.before(bevy::asset::AssetEventSystems)
						.before(VisibilitySystems::CheckVisibility),
				),
			);
	}
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct LaserTrailMaterial {
	#[storage(0, read_only)]
	beams: Handle<ShaderBuffer>,
}

impl Material for LaserTrailMaterial {
	fn vertex_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/laser_trail.wesl").into()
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
	fn specialize(
		_: &MaterialPipeline,
		descriptor: &mut RenderPipelineDescriptor,
		_: &MeshVertexBufferLayoutRef,
		_: MaterialPipelineKey<Self>,
	) -> Result<(), SpecializedMeshPipelineError> {
		descriptor.primitive.cull_mode = None;
		Ok(())
	}
}

#[derive(Resource)]
pub(crate) struct LaserTrailAssets {
	mesh: Handle<Mesh>,
	material: Handle<LaserTrailMaterial>,
	beams: Handle<ShaderBuffer>,
}

const SAMPLES: usize = 4;
// Matches Beam in laser_trail.wesl.
const WORDS: usize = 6 + SAMPLES * 2;

impl LaserTrailAssets {
	fn setup(
		mut commands: Commands,
		mut meshes: ResMut<Assets<Mesh>>,
		mut materials: ResMut<Assets<LaserTrailMaterial>>,
		mut buffers: ResMut<Assets<ShaderBuffer>>,
	) {
		let beams = buffers.add(ShaderBuffer::from(vec![Vec4::ZERO; WORDS]));
		let material = materials.add(LaserTrailMaterial { beams: beams.clone() });
		commands.insert_resource(Self { mesh: meshes.add(Self::geometry()), material, beams });
	}

	fn geometry() -> Mesh {
		// Position encodes fraction, side and strip ID. Submit the straight
		// core last so crossing strokes never obscure the firing direction.
		let mut vertices = Vec::new();
		let mut indices = Vec::new();
		let mut strip = |id: usize, steps: usize| {
			for i in 0..=steps {
				let n = vertices.len() as u16;
				for side in [-1., 1.] {
					vertices.push([i as f32 / steps as f32, side, id as f32]);
				}
				if i > 0 {
					indices.extend([n - 2, n - 1, n, n, n - 1, n + 1]);
				}
			}
		};
		for id in 4..8 {
			strip(id, 16);
		} // history
		for id in 1..4 {
			strip(id, 128);
		} // strokes
		for id in 8..34 {
			strip(id, 1);
		} // muzzle, tip, sparks
		strip(0, 64);
		Mesh::new(PrimitiveTopology::TriangleList, default())
			.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vertices)
			.with_inserted_indices(Indices::U16(indices))
	}
}

#[derive(Default, Clone, Copy)]
struct Line {
	start: Vec3,
	end: Vec3,
}

impl Line {
	// Extension or clipping along the same bore must not leave a ghost
	// pointing through a newly intervening obstacle.
	fn sweep(self, current: Self) -> f32 {
		let axis = (current.end - current.start).normalize_or_zero();
		let delta = self.end - current.end;
		self.start.distance(current.start).max(delta.cross(axis).length())
	}
}

#[derive(Component)]
pub(crate) struct LaserTrail {
	bolt: bool,
	source: Entity,
	style: LaserStyle,
	radius: f32,
	line: Line,
	history: [(Line, f32); SAMPLES],
	age: f32,
	release: f32,
	contact: bool,
	visible: bool,
}

impl LaserTrail {
	pub(crate) fn spawn(
		commands: &mut Commands,
		assets: &LaserTrailAssets,
		source: Entity,
		style: LaserStyle,
		radius: f32,
	) {
		commands.spawn((
			Name::new("Laser trail"),
			Self {
				bolt: false,
				source,
				style,
				radius: radius * style.width,
				line: default(),
				history: [(Line::default(), f32::NEG_INFINITY); SAMPLES],
				age: 0.,
				release: 0.,
				contact: false,
				visible: true,
			},
			Mesh3d(assets.mesh.clone()),
			MeshMaterial3d(assets.material.clone()),
			MeshTag::new(0),
			NotShadowCaster,
			NoAutoAabb,
			Aabb::default(),
		));
	}

	fn track(&mut self, line: Line, age: f32, contact: bool) {
		self.line = line;
		self.age = age;
		self.contact = contact;
		if age - self.history[0].1 >= self.lifetime() / (SAMPLES + 1) as f32 {
			self.history.rotate_right(1);
			self.history[0] = (line, age);
		}
	}

	fn lifetime(&self) -> f32 {
		self.style.persistence.clamp(0.04, 0.6)
	}

	fn pack(&self, bounds: &mut Aabb) -> [Vec4; WORDS] {
		let mut data = [Vec4::ZERO; WORDS];
		let style = self.style;
		let radius = self.radius.max(0.001);
		let time = self.age + self.release;
		let fade = if self.visible { 1. - self.release / self.lifetime() } else { 0. };
		data[0] = self.line.start.extend(radius);
		data[1] = self.line.end.extend(time);
		data[2] = style.color.to_linear().to_vec4().with_w(style.family as u32 as f32);
		let accent = match style.palette {
			LaserPalette::Solid => style.color,
			LaserPalette::Multicolor => style.accent,
		};
		data[3] = accent.to_linear().to_vec4().with_w(style.seed);
		data[4] = Vec4::new(style.strands as f32, style.winding, style.rate, style.turbulence);
		data[5] = Vec4::new(fade, self.contact as u8 as f32, self.bolt as u8 as f32, 0.);
		let mut min = self.line.start.min(self.line.end);
		let mut max = self.line.start.max(self.line.end);
		for (i, &(line, stamp)) in self.history.iter().enumerate() {
			let life = 1. - (time - stamp) / self.lifetime();
			if life <= 0. {
				continue;
			}
			let intensity = (line.sweep(self.line) / (radius * 4.)).min(1.) * life;
			if intensity < 0.01 {
				continue;
			}
			min = min.min(line.start).min(line.end);
			max = max.max(line.start).max(line.end);
			data[6 + 2 * i] = line.start.extend(intensity);
			data[7 + 2 * i] = line.end.extend(life);
		}
		let pad = Vec3::splat(radius * 12. * style.turbulence.max(1.));
		*bounds = Aabb::from_min_max(min - pad, max + pad);
		data
	}
}

// Use the same six brushes and shared GPU buffer as the continuous beams.
// The launch's own specs are stable even when the shooter swaps guns.
fn spawn_bolt_trails(
	mut commands: Commands,
	assets: Res<LaserTrailAssets>,
	flights: Query<(Entity, &ProjectileVisual), (Added<ProjectileVisual>, With<Flight>)>,
) {
	for (entity, spec) in &flights {
		let Some(speed) = spec.bolt_speed else { continue };
		let seed = speed.to_bits().wrapping_mul(0x9e3779b9)
			^ spec.radius.to_bits().rotate_left(9)
			^ spec.length.to_bits().rotate_left(21);
		let families = crate::LaserFamily::ALL;
		let mut style = LaserStyle::authored(
			families[(seed ^ (seed >> 16)) as usize % families.len()],
			spec.color,
		);
		style.seed = (seed >> 16) as f32 / 655.36;
		style.persistence = (style.persistence * 0.6).clamp(0.075, 0.16);
		LaserTrail::spawn(
			&mut commands,
			&assets,
			entity,
			style,
			(spec.radius * 0.65).clamp(0.022, 0.075),
		);
	}
}

fn bolt_line(flight: &Flight, speed: f32) -> Line {
	let delta = flight.last - flight.origin;
	// Flight.last is the post-sweep position, clamped to the first blocking surface.
	let reach = (speed * 0.036).clamp(0.8, 6.5);
	Line { start: flight.last - delta.clamp_length_max(reach), end: flight.last }
}

fn spawn_previews(
	mut commands: Commands,
	assets: Res<LaserTrailAssets>,
	previews: Query<(Entity, &LaserTrailPreview, &LaserStyle), Added<LaserTrailPreview>>,
) {
	for (entity, preview, style) in &previews {
		LaserTrail::spawn(&mut commands, &assets, entity, *style, preview.radius);
	}
}

fn sync_trails(
	mut commands: Commands,
	time: Res<Time>,
	armed: Option<Res<WeaponsArmed>>,
	assets: Res<LaserTrailAssets>,
	mut buffers: ResMut<Assets<ShaderBuffer>>,
	anchors: Query<(&LaserBeam, &Transform, &ChildOf, &InheritedVisibility)>,
	globals: Query<&GlobalTransform>,
	previews: Query<&LaserTrailPreview>,
	flights: Query<(&Flight, &ProjectileVisual)>,
	mut trails: Query<(Entity, &mut LaserTrail, &mut MeshTag, &mut Aabb)>,
) {
	if trails.is_empty() {
		return;
	}
	let Some(mut buffer) = buffers.get_mut(&assets.beams) else { return };
	buffer.clear();
	let mut slot = 0;
	let dt = time.delta_secs();
	for (entity, mut trail, mut tag, mut bounds) in &mut trails {
		let anchor =
			anchors.get(trail.source).ok().and_then(|(beam, local, parent, visibility)| {
				globals
					.get(parent.parent())
					.ok()
					.map(|barrel| (beam, local, barrel, visibility))
			});
		if let Some((beam, local, barrel, visibility)) = anchor {
			// The anchor's GlobalTransform predates tick_lasers. Range is
			// measured along the normalized world bore, even on scaled rigs.
			let (start, dir) = muzzle_world(barrel);
			let age = if armed.as_ref().is_some_and(|a| !a.0) { trail.age } else { trail.age + dt };
			trail.visible = visibility.get();
			trail.track(Line { start, end: start + dir * local.scale.y }, age, beam.contact);
		} else if let Ok((flight, spec)) = flights.get(trail.source) {
			trail.bolt = true;
			trail.line = bolt_line(flight, spec.bolt_speed.unwrap_or_default());
			trail.age = flight.age;
		} else if let Some(p) = previews.get(trail.source).ok().filter(|p| !p.released) {
			trail.track(Line { start: p.start, end: p.end }, p.age, p.contact);
		} else {
			trail.release += dt;
			if trail.release >= trail.lifetime() {
				commands.entity(entity).despawn();
				continue;
			}
		}
		if tag.value != slot {
			*tag = MeshTag::new(slot);
		}
		buffer.extend_from_slice(&trail.pack(&mut bounds));
		slot += 1;
	}
	// Keep the binding valid even when the last visual retired.
	if slot == 0 {
		buffer.extend_from_slice(&[Vec4::ZERO; WORDS]);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn bolt_tails_follow_the_sweep_then_fade_without_a_live_projectile() {
		let mut app = App::new();
		app.init_resource::<Assets<Mesh>>()
			.init_resource::<Assets<LaserTrailMaterial>>()
			.init_resource::<Assets<ShaderBuffer>>()
			.init_resource::<Time>()
			.add_systems(Startup, LaserTrailAssets::setup)
			.add_systems(Update, (spawn_bolt_trails, sync_trails).chain());
		let mut flight = Flight::spawn(Vec3::X, 80., 1., 3.);
		flight.last = Vec3::X * 2.;
		let bullet = ProjectileVisual::new(0.4, 0.05, Color::WHITE);
		app.world_mut().spawn((Flight::spawn(Vec3::ZERO, 80., 1., 3.), bullet));
		let bolt = app
			.world_mut()
			.spawn((flight, ProjectileVisual { bolt_speed: Some(100.), ..bullet }))
			.id();
		app.update();
		let mut q = app.world_mut().query::<&LaserTrail>();
		let tail = q.single(app.world()).unwrap();
		assert!(tail.bolt);
		assert_eq!(tail.line.start, Vec3::X);
		assert_eq!(tail.line.end, Vec3::X * 2.);
		app.world_mut().get_mut::<Flight>(bolt).unwrap().last = Vec3::X * 22.;
		app.update();
		let tail = q.single(app.world()).unwrap();
		assert!((tail.line.start.x - 18.4).abs() < 0.001);
		app.world_mut().despawn(bolt);
		app.world_mut()
			.resource_mut::<Time>()
			.advance_by(std::time::Duration::from_millis(30));
		app.update();
		assert!(q.single(app.world()).unwrap().release > 0.);
		app.world_mut()
			.resource_mut::<Time>()
			.advance_by(std::time::Duration::from_millis(250));
		app.update();
		assert!(q.iter(app.world()).next().is_none());
	}

	#[test]
	fn clipping_is_not_a_sweep() {
		let line = Line { start: Vec3::ZERO, end: 12.0 * Vec3::X };
		assert_eq!(line.sweep(Line { end: Vec3::X, ..line }), 0.0);
		assert_eq!(line.sweep(Line { end: Vec3::Y, ..line }), 12.0);
	}

	#[test]
	fn moving_trails_share_storage_and_retire_after_release() {
		let mut app = App::new();
		app.init_resource::<Assets<Mesh>>()
			.init_resource::<Assets<LaserTrailMaterial>>()
			.init_resource::<Assets<ShaderBuffer>>()
			.init_resource::<Time>()
			.add_systems(Startup, LaserTrailAssets::setup)
			.add_systems(Update, (spawn_previews, sync_trails).chain());
		let preview = LaserTrailPreview {
			start: Vec3::ZERO,
			end: Vec3::X * 10.,
			radius: 0.07,
			age: 0.,
			contact: false,
			released: false,
		};
		let style = LaserStyle::default();
		let first = app.world_mut().spawn((preview, style)).id();
		app.world_mut().spawn((preview, style.with_palette(LaserPalette::Solid)));
		app.update();
		let world = app.world_mut();
		assert_eq!(world.resource::<Assets<Mesh>>().len(), 1);
		assert_eq!(world.resource::<Assets<LaserTrailMaterial>>().len(), 1);
		let handle = world.resource::<LaserTrailAssets>().beams.clone();
		world
			.entity_mut(first)
			.insert(LaserTrailPreview { age: 0.05, end: Vec3::Y, ..preview });
		app.update();
		let buffer = app.world().resource::<Assets<ShaderBuffer>>().get(&handle);
		let words = buffer.and_then(ShaderBuffer::cast_slice::<Vec4>).unwrap_or_default();
		assert_eq!(words.len(), 2 * WORDS);
		let mut records = words.chunks_exact(WORDS);
		assert!(records.clone().any(|b| b[2].truncate() == b[3].truncate()));
		assert!(records.any(|b| b[2].truncate() != b[3].truncate()));
		assert!(words.chunks_exact(WORDS).any(|b| b[8].w > 0. && b[9].truncate() == preview.end));

		app.world_mut().despawn(first);
		app.world_mut()
			.resource_mut::<Time>()
			.advance_by(std::time::Duration::from_millis(60));
		app.update();
		let mut trails = app.world_mut().query::<(&LaserTrail, &MeshTag)>();
		assert_eq!(trails.iter(app.world()).count(), 2);
		app.update();
		assert_eq!(trails.iter(app.world()).count(), 1);
		assert!(trails.iter(app.world()).all(|(_, tag)| tag.value == 0));
	}
}
