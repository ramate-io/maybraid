//! Resource-free particle composition backed by a bounded family of shared Hanabi assets.
use crate::composition::{EffectLayer, EffectLayerGroup, EffectPart, ParticleShade};
use crate::membership::VfxMemberOf;
use crate::parts::particle::{add_instance_properties, effect_properties};
use crate::spawn::{VfxEmitter, VfxInstance, VfxLayerLife, VfxSpawn};
use bevy::prelude::*;
use bevy_hanabi::prelude::*;

/// One seeded burst. Emission positions and velocities are local to the layer.
/// Parameters are sampled at spawn, not live-bound to the recipe component.
#[derive(Clone, Debug)]
pub struct ParticleBurst {
	pub count: u32,
	pub spawn_radius: f32,
	pub direction: Vec3,
	/// Radial contribution to the launch direction (zero means fully directional).
	pub spread: f32,
	pub speed: Vec2,
	pub upward_speed: Vec2,
	pub lifetime: Vec2,
	pub size: Vec2,
	/// World-axis acceleration, scaled with layer extent and playback squared.
	pub gravity: Vec3,
	pub color: Color,
}
impl Default for ParticleBurst {
	fn default() -> Self {
		Self {
			count: 28,
			spawn_radius: 0.3,
			direction: Vec3::ZERO,
			spread: 1.0,
			speed: Vec2::new(0.5, 1.4),
			upward_speed: Vec2::new(0.2, 0.8),
			lifetime: Vec2::new(0.4, 1.1),
			size: Vec2::new(0.005, 0.015),
			gravity: Vec3::NEG_Y * 9.81,
			color: Color::WHITE,
		}
	}
}
impl ParticleBurst {
	pub const MAX_COUNT: u32 = 4096;
	pub fn layer(self) -> EffectLayer {
		EffectLayer {
			name: Some("particle burst".into()),
			part: EffectPart::ParticleBurst(self),
			delay: 0.,
			transform: Transform::IDENTITY,
			scale: 1.,
			motion: None,
			variation: None,
		}
	}
	pub fn layers(self) -> EffectLayerGroup {
		if self.count == 0 {
			EffectLayerGroup::default()
		} else {
			self.layer().into_group()
		}
	}
	pub fn validate(&self) -> Result<(), String> {
		if self.count > Self::MAX_COUNT {
			return Err("particle count exceeds 4096".into());
		}
		if !self.spawn_radius.is_finite()
			|| self.spawn_radius < 0.
			|| !self.spread.is_finite()
			|| self.spread < 0.
			|| !self.direction.is_finite()
			|| !self.gravity.is_finite()
		{
			return Err(
				"particle geometry and motion must be finite; radius/spread must be nonnegative"
					.into(),
			);
		}
		for (name, range, minimum) in [
			("speed", self.speed, 0.),
			("upward speed", self.upward_speed, f32::MIN),
			("lifetime", self.lifetime, 0.001),
			("size", self.size, 0.),
		] {
			if !range.is_finite() || range.x < minimum || range.y < range.x {
				return Err(format!("invalid {name} range"));
			}
		}
		let color = LinearRgba::from(self.color);
		if !Vec4::new(color.red, color.green, color.blue, color.alpha).is_finite() {
			return Err("particle color must be finite".into());
		}
		Ok(())
	}
	fn properties(&self, spawn: &VfxSpawn) -> EffectProperties {
		let mut p = effect_properties(spawn, 1., ParticleShade::Smoke);
		p.set("burst_radius", self.spawn_radius.into());
		p.set("burst_direction", self.direction.normalize_or_zero().into());
		p.set("burst_spread", self.spread.into());
		p.set("burst_speed", self.speed.into());
		p.set("burst_upward", self.upward_speed.into());
		p.set("burst_lifetime", self.lifetime.into());
		p.set("burst_size", self.size.into());
		p.set("burst_gravity", self.gravity.into());
		let c = LinearRgba::from(self.color);
		p.set("burst_color", Vec4::new(c.red, c.green, c.blue, c.alpha).into());
		p
	}
	pub(crate) fn spawn(
		&self,
		commands: &mut Commands,
		parent: Entity,
		index: usize,
		transform: Transform,
		spawn: &VfxSpawn,
	) -> Entity {
		commands
			.spawn((
				Name::new("vfx-layer-particle-burst"),
				ChildOf(parent),
				VfxMemberOf(parent),
				transform,
				Visibility::Inherited,
				bevy::light::NotShadowCaster,
				PendingBurst { config: self.clone(), spawn: spawn.clone(), index },
				VfxLayerLife {
					age: 0.,
					duration: self.lifetime.y,
					playback: spawn.clamped_playback(),
					waiting_for_emitter: true,
				},
			))
			.id()
	}
}

#[derive(Component)]
pub(crate) struct PendingBurst {
	index: usize,
	config: ParticleBurst,
	spawn: VfxSpawn,
}

/// At most thirteen capacity buckets. Recipe values are properties, never cache keys.
#[derive(Resource, Default)]
pub(crate) struct BurstAssets(std::collections::BTreeMap<u32, Handle<EffectAsset>>);
impl BurstAssets {
	fn get(&mut self, count: u32, assets: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
		let capacity = count.max(1).next_power_of_two().min(ParticleBurst::MAX_COUNT);
		self.0
			.entry(capacity)
			.or_insert_with(|| assets.add(Self::build(capacity)))
			.clone()
	}
	fn build(capacity: u32) -> EffectAsset {
		let w = ExprWriter::new();
		let instance = add_instance_properties(&w);
		let radius = w.add_property("burst_radius", 0.3.into());
		let direction = w.add_property("burst_direction", Vec3::ZERO.into());
		let spread = w.add_property("burst_spread", 1.0.into());
		let speed = w.add_property("burst_speed", Vec2::new(0.5, 1.4).into());
		let upward = w.add_property("burst_upward", Vec2::new(0.2, 0.8).into());
		let lifetime = w.add_property("burst_lifetime", Vec2::new(0.4, 1.1).into());
		let size = w.add_property("burst_size", Vec2::new(0.005, 0.015).into());
		let gravity = w.add_property("burst_gravity", Vec3::NEG_Y.into());
		let color = w.add_property("burst_color", Vec4::ONE.into());
		let position = SetPositionSphereModifier {
			center: w.lit(Vec3::ZERO).expr(),
			radius: w.lit(1.0).expr(),
			dimension: ShapeDimension::Volume,
		};
		let pos = w.attr(Attribute::POSITION);
		let radial = pos.clone() / pos.length().max(w.lit(1e-5));
		let launch = w.prop(direction) + radial * w.prop(spread);
		// Hanabi cannot infer uniform() operand types through property swizzles.
		// Explicit scalar random samples keep ranges dynamic without that inference.
		let velocity = (launch
			* w.prop(speed).x().mix(w.prop(speed).y(), w.rand(ScalarType::Float))
			+ w.lit(Vec3::Y)
				* w.prop(upward).x().mix(w.prop(upward).y(), w.rand(ScalarType::Float)))
			* instance.playback.clone();
		let velocity = SetAttributeModifier::new(Attribute::VELOCITY, velocity.expr());
		// Sample direction before applying radius so a point emitter still spreads.
		let position_scale = SetAttributeModifier::new(
			Attribute::POSITION,
			(w.attr(Attribute::POSITION) * w.prop(radius)).expr(),
		);
		let age = SetAttributeModifier::new(Attribute::AGE, w.lit(0.).expr());
		let life = SetAttributeModifier::new(
			Attribute::LIFETIME,
			(w.prop(lifetime).x().mix(w.prop(lifetime).y(), w.rand(ScalarType::Float))
				/ instance.playback.clone())
			.expr(),
		);
		let color =
			SetAttributeModifier::new(Attribute::HDR_COLOR, (w.prop(color) * instance.tint).expr());
		let size = SetAttributeModifier::new(
			Attribute::SIZE,
			(w.prop(size).x().mix(w.prop(size).y(), w.rand(ScalarType::Float))
				* instance.scale.clone())
			.expr(),
		);
		let acceleration = AccelModifier::new(
			(w.prop(gravity) * instance.scale * instance.playback.clone() * instance.playback)
				.expr(),
		);
		EffectAsset::new(capacity, SpawnerSettings::once(0.0.into()), w.finish())
			.with_name("shared configurable particle burst")
			.with_simulation_space(SimulationSpace::Global)
			.with_alpha_mode(bevy_hanabi::AlphaMode::Blend)
			.init(position)
			.init(velocity)
			.init(position_scale)
			.init(age)
			.init(life)
			.init(color)
			.init(size)
			.update(acceleration)
			.render(OrientModifier::new(OrientMode::FaceCameraPosition))
	}
}

pub(crate) fn resolve_bursts(
	mut commands: Commands,
	mut cache: ResMut<BurstAssets>,
	mut assets: ResMut<Assets<EffectAsset>>,
	instances: Query<&VfxInstance>,
	pending: Query<(Entity, &PendingBurst, &VfxMemberOf, Option<&crate::VfxLayerInfo>)>,
	mut failures: MessageWriter<crate::VfxLoadFailure>,
) {
	let mut failed_roots = std::collections::HashSet::new();
	for (entity, pending, member, info) in &pending {
		let config = &pending.config;
		if let Err(error) = config.validate() {
			failures.write(crate::VfxLoadFailure {
				root: member.root(),
				effect: instances.get(member.root()).map(|i| i.name.clone()).unwrap_or_default(),
				layer: info
					.map(|i| format!("{} ({})", i.index, i.label))
					.unwrap_or_else(|| "particle burst".into()),
				path: "Rust particle configuration".into(),
				error,
			});
			failed_roots.insert(member.root());
			continue;
		}
		if config.count == 0 {
			commands.entity(entity).remove::<PendingBurst>().insert(VfxLayerLife {
				age: 0.,
				duration: 0.,
				playback: 1.,
				waiting_for_emitter: false,
			});
			continue;
		}
		let count = (config.count as f32 * pending.spawn.clamped_intensity())
			.ceil()
			.min(ParticleBurst::MAX_COUNT as f32) as u32;
		let mut effect = ParticleEffect::new(cache.get(count, &mut assets));
		let seed =
			crate::seed::stream(pending.spawn.resolved_seed(), 0x42555253, pending.index as u32);
		effect.prng_seed = Some((seed ^ (seed >> 32)) as u32);
		commands.entity(entity).remove::<PendingBurst>().insert((
			effect,
			config.properties(&pending.spawn),
			VfxEmitter { count: count as f32 },
		));
	}
	// Cancel after sibling realization commands; never enqueue inserts after despawn.
	for root in failed_roots {
		commands.entity(root).try_despawn();
	}
}

#[cfg(test)]
mod tests {
	use crate::parts::particle::burst::{BurstAssets, ParticleBurst};
	use crate::spawn::VfxSpawn;
	use bevy::prelude::*;
	use bevy_hanabi::EffectAsset;

	#[test]
	fn shared_burst_generates_all_shader_stages_with_dynamic_ranges(
	) -> Result<(), Box<dyn std::error::Error>> {
		for capacity in [1, 32, ParticleBurst::MAX_COUNT] {
			let asset = BurstAssets::build(capacity);
			let sources = bevy_hanabi::EffectShaderSources::generate(&asset, None, 0)?;
			assert!(!sources.init_shader_source.is_empty());
			assert!(!sources.update_shader_source.is_empty());
			assert!(!sources.render_shader_source.is_empty());
		}
		Ok(())
	}

	#[test]
	fn changing_recipe_values_shares_program_but_not_properties() -> Result<(), String> {
		let mut cache = BurstAssets::default();
		let mut assets = Assets::<EffectAsset>::default();
		let a = ParticleBurst::default();
		let b = ParticleBurst { speed: Vec2::new(4., 9.), gravity: Vec3::NEG_Y, ..a.clone() };
		a.validate()?;
		b.validate()?;
		let first = cache.get(a.count, &mut assets);
		let second = cache.get(b.count, &mut assets);
		assert_eq!(first, second);
		assert_eq!(assets.len(), 1);
		let spawn = VfxSpawn { seed: Some(13), ..default() };
		let pa = a.properties(&spawn);
		let pb = b.properties(&spawn);
		assert_ne!(pa.get_stored("burst_speed"), pb.get_stored("burst_speed"));
		assert_eq!(pa.get_stored("burst_speed"), Some(a.speed.into()));
		Ok(())
	}

	#[test]
	fn resolved_bursts_share_assets_and_have_stable_layer_seed_streams(
	) -> Result<(), Box<dyn std::error::Error>> {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, AssetPlugin::default()))
			.init_asset::<EffectAsset>()
			.init_resource::<BurstAssets>()
			.add_message::<crate::VfxLoadFailure>()
			.add_systems(Update, crate::parts::particle::burst::resolve_bursts);
		let definition = crate::EffectDefinition::new(
			"burst",
			[ParticleBurst::default().layer(), ParticleBurst::default().layer()],
		);
		let spawn = VfxSpawn { seed: Some(13), ..default() };
		let first = crate::spawn_vfx(&mut app.world_mut().commands(), &definition, spawn.clone());
		let second = crate::spawn_vfx(&mut app.world_mut().commands(), &definition, spawn);
		app.world_mut().flush();
		app.update();
		let mut rows: Vec<_> = app
			.world_mut()
			.query::<(&crate::membership::VfxMemberOf, &crate::VfxLayerInfo, &bevy_hanabi::ParticleEffect)>(
			)
			.iter(app.world())
			.map(|(member, info, effect)| {
				(member.root(), info.index, effect.handle.clone(), effect.prng_seed)
			})
			.collect();
		rows.sort_by_key(|r| (r.0, r.1));
		let a: Vec<_> = rows.iter().filter(|r| r.0 == first).collect();
		let b: Vec<_> = rows.iter().filter(|r| r.0 == second).collect();
		assert_eq!(a.len(), 2);
		assert_eq!(b.len(), 2);
		assert_eq!(a[0].2, b[0].2);
		assert_eq!(a[0].2, a[1].2);
		assert_eq!(a[0].3, b[0].3);
		assert_ne!(a[0].3, a[1].3);
		app.world_mut().entity_mut(first).despawn();
		app.update();
		assert_eq!(
			app.world_mut()
				.query::<&bevy_hanabi::ParticleEffect>()
				.iter(app.world())
				.count(),
			2
		);
		Ok(())
	}

	#[test]
	fn invalid_burst_cancels_ready_siblings_without_deferred_command_errors() {
		for invalid_first in [true, false] {
			let mut app = App::new();
			app.add_plugins((MinimalPlugins, AssetPlugin::default()))
				.init_asset::<EffectAsset>()
				.init_resource::<BurstAssets>()
				.add_message::<crate::VfxLoadFailure>()
				.add_systems(Update, crate::parts::particle::burst::resolve_bursts);
			let invalid =
				ParticleBurst { count: ParticleBurst::MAX_COUNT + 1, ..default() }.layer();
			let valid = ParticleBurst::default().layer();
			let layers = if invalid_first { [invalid, valid] } else { [valid, invalid] };
			let definition = crate::EffectDefinition::new("mixed", layers);
			let root =
				crate::spawn_vfx(&mut app.world_mut().commands(), &definition, VfxSpawn::default());
			app.world_mut().flush();
			app.update();
			assert!(app.world().get_entity(root).is_err());
			assert_eq!(
				app.world_mut()
					.query::<&bevy_hanabi::ParticleEffect>()
					.iter(app.world())
					.count(),
				0
			);
		}
	}

	#[test]
	fn capacity_cache_has_a_fixed_bound() {
		let mut cache = BurstAssets::default();
		let mut assets = Assets::<EffectAsset>::default();
		for count in 1..=ParticleBurst::MAX_COUNT {
			cache.get(count, &mut assets);
		}
		assert_eq!(assets.len(), 13);
	}

	#[test]
	fn rejects_invalid_parameters_and_supports_empty_compositions() {
		assert!(ParticleBurst { speed: Vec2::new(2., 1.), ..default() }.validate().is_err());
		assert!(ParticleBurst { spawn_radius: f32::NAN, ..default() }.validate().is_err());
		assert!(ParticleBurst { count: 4097, ..default() }.validate().is_err());
		assert_eq!(ParticleBurst { count: 0, ..default() }.layers().into_iter().count(), 0);
	}
}
