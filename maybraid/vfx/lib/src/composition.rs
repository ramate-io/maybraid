//! Generic parts, layers, and composites. Preset names live in [`crate::library`].

use bevy::prelude::*;
use bevy_hanabi::EffectAsset;

use crate::flipbook_ref::FlipbookRef;

/// Which explosion colors a particle layer samples from the instance palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleShade {
	Fire,
	Ooze,
	Smoke,
	Spark,
	Spirit,
}

/// Shared Hanabi effect handle and configurable spawn defaults.
#[derive(Clone, Debug)]
pub struct ParticlePart {
	pub name: String,
	pub effect: Handle<EffectAsset>,
	pub images: Vec<Handle<Image>>,
	pub count: f32,
	pub capacity: u32,
	pub max_lifetime: f32,
	pub shade: ParticleShade,
}

/// Light color, peak intensity, range, and fade duration.
#[derive(Clone, Copy, Debug)]
pub struct LightPulse {
	pub color: Color,
	pub peak_intensity: f32,
	pub range: f32,
	pub fade: f32,
}

/// Near-core mesh material kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobeKind {
	Fire,
	Smoke,
	Flash,
}

impl LobeKind {
	pub fn as_f32(self) -> f32 {
		match self {
			Self::Fire => 0.0,
			Self::Smoke => 1.0,
			Self::Flash => 2.0,
		}
	}
}

/// One overlapping irregular volume in a mesh cluster.
#[derive(Clone, Copy, Debug)]
pub struct LobeSpec {
	pub offset: Vec3,
	pub scale: Vec3,
	pub euler: Vec3,
	pub expand: f32,
	pub rise: f32,
	pub roll: f32,
	pub duration: f32,
}

impl LobeSpec {
	pub fn new(offset: Vec3, scale: Vec3) -> Self {
		Self { offset, scale, euler: Vec3::ZERO, expand: 0.7, rise: 0.0, roll: 0.0, duration: 0.5 }
	}

	pub fn with_euler(mut self, euler: Vec3) -> Self {
		self.euler = euler;
		self
	}

	pub fn with_expand(mut self, expand: f32) -> Self {
		self.expand = expand;
		self
	}

	pub fn with_rise(mut self, rise: f32) -> Self {
		self.rise = rise;
		self
	}

	pub fn with_roll(mut self, roll: f32) -> Self {
		self.roll = roll;
		self
	}

	pub fn with_duration(mut self, duration: f32) -> Self {
		self.duration = duration;
		self
	}
}

/// A single mesh or the existing procedural explosion-lobe arrangement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeshLayout {
	Single,
	#[default]
	Lobes,
}

/// Deferred geometry with appearance and lifetime. Legacy lobe constructors remain available.
#[derive(Clone, Debug)]
pub struct MeshPart {
	pub name: String,
	pub mesh: crate::MeshRef,
	pub kind: LobeKind,
	pub lobes: Vec<LobeSpec>,
	pub duration: f32,
	pub layout: MeshLayout,
	/// Appearance of a single mesh; legacy lobes retain their existing material.
	pub surface: crate::ToonDissolve,
	/// Normalized constant coverage control, independent of surface appearance.
	pub dissolve: f32,
	/// Optional normalized coverage animation for a single mesh.
	pub dissolve_curve: Option<crate::ScalarCurve>,
}

impl MeshPart {
	/// One unchanged mesh on the layer host. Accepts an asset path or an existing handle.
	pub fn new(mesh: impl Into<crate::MeshRef>, duration: f32) -> Self {
		let mesh = mesh.into();
		Self {
			name: mesh.label(),
			mesh,
			kind: LobeKind::Smoke,
			lobes: Vec::new(),
			duration: if duration.is_finite() { duration.max(0.0) } else { 0.0 },
			layout: MeshLayout::Single,
			surface: crate::ToonDissolve::default(),
			dissolve: 0.0,
			dissolve_curve: None,
		}
	}

	pub fn with_surface(mut self, surface: crate::ToonDissolve) -> Self {
		self.surface = surface;
		self
	}

	pub fn with_dissolve(mut self, dissolve: f32) -> Self {
		self.dissolve = crate::MeshDissolve(dissolve).normalized();
		self.dissolve_curve = None;
		self
	}

	/// Animate single-mesh coverage using its actual normalized lifetime.
	pub fn with_dissolve_curve(mut self, curve: crate::ScalarCurve) -> Self {
		self.dissolve_curve = Some(curve);
		self
	}

	/// Deferred geometry; no asset server or world is needed while composing.
	pub fn path(path: impl Into<String>, kind: LobeKind, lobes: Vec<LobeSpec>) -> Self {
		let path = path.into();
		Self::duration_from_lobes(path.clone(), crate::MeshRef::path(path), kind, lobes)
	}

	pub fn duration_from_lobes(
		name: impl Into<String>,
		mesh: impl Into<crate::MeshRef>,
		kind: LobeKind,
		lobes: Vec<LobeSpec>,
	) -> Self {
		let duration = lobes.iter().map(|lobe| lobe.duration).fold(0.0, f32::max);
		Self {
			name: name.into(),
			mesh: mesh.into(),
			kind,
			lobes,
			duration,
			layout: MeshLayout::Lobes,
			surface: crate::ToonDissolve::default(),
			dissolve: 0.0,
			dissolve_curve: None,
		}
	}
}

/// Driven or recipe-spawned directional ring. Runtime pose lives in [`crate::parts::soundwave`].
#[derive(Clone, Debug)]
pub struct SoundwavePart {
	pub name: String,
	pub mesh: Handle<Mesh>,
	pub duration: f32,
}

/// Authored flipbook identity. The runtime supplies its mesh, handle, and manifest timing.
#[derive(Clone, Debug)]
pub struct FlipbookPart {
	pub flipbook: FlipbookRef,
	/// Linear modulation of the baked color, multiplied by the instance tint.
	pub tint: Color,
	/// Opacity multiplier, independent of manifest end-fade and tint alpha.
	pub opacity: f32,
	/// Multiplies authored opacity over the realized asset lifetime.
	pub opacity_curve: Option<crate::ScalarCurve>,
}

impl FlipbookPart {
	pub fn with_opacity_curve(mut self, curve: crate::ScalarCurve) -> Self {
		self.opacity_curve = Some(curve);
		self
	}

	pub fn new(flipbook: impl Into<FlipbookRef>) -> Self {
		Self { flipbook: flipbook.into(), tint: Color::WHITE, opacity: 1.0, opacity_curve: None }
	}

	pub fn with_tint(mut self, tint: Color) -> Self {
		self.tint = tint;
		self
	}

	/// Finite values are clamped to 0..1 at realization; nonfinite values hide the part.
	pub fn with_opacity(mut self, opacity: f32) -> Self {
		self.opacity = opacity;
		self
	}
}

/// Deferred animated volume identity; renderer resources are supplied at realization.
#[derive(Clone, Debug)]
pub struct VolumeFlipbookPart {
	pub flipbook: crate::VolumeFlipbookRef,
	/// Per-volume color, multiplied by the instance tint in linear space.
	pub tint: Color,
	pub opacity: f32,
	/// Multiplies authored opacity over the realized asset lifetime.
	pub opacity_curve: Option<crate::ScalarCurve>,
	/// Multiplies manifest extinction and instance intensity; does not alter density data.
	pub density_multiplier: f32,
}
impl VolumeFlipbookPart {
	pub fn with_opacity_curve(mut self, curve: crate::ScalarCurve) -> Self {
		self.opacity_curve = Some(curve);
		self
	}

	pub fn new(flipbook: impl Into<crate::VolumeFlipbookRef>) -> Self {
		Self {
			flipbook: flipbook.into(),
			tint: Color::WHITE,
			opacity: 1.0,
			opacity_curve: None,
			density_multiplier: 1.0,
		}
	}

	pub fn with_tint(mut self, tint: Color) -> Self {
		self.tint = tint;
		self
	}

	/// Finite values are clamped to 0..1; nonfinite values hide the part.
	pub fn with_opacity(mut self, opacity: f32) -> Self {
		self.opacity = opacity;
		self
	}

	/// Negative or nonfinite multipliers disable extinction at realization.
	pub fn with_density_multiplier(mut self, multiplier: f32) -> Self {
		self.density_multiplier = multiplier;
		self
	}
}

/// A bounded field composed from independently moving static densities.
#[derive(Clone, Debug)]
pub struct LiveDensityPart {
	pub path: String,
	pub duration: f32,
	pub quality: crate::parts::live_density::render::CombinedQuality,
	pub program: crate::parts::live_density::DensityProgram,
}

#[derive(Clone, Debug)]
pub enum EffectPart {
	LiveDensity(LiveDensityPart),
	VolumeFlipbook(VolumeFlipbookPart),
	Flipbook(FlipbookPart),
	Particle(ParticlePart),
	ParticleBurst(crate::ParticleBurst),
	Light(LightPulse),
	Mesh(MeshPart),
	Soundwave(SoundwavePart),
}

/// One timed piece of a composite: part, delay, local pose, scale.
#[derive(Clone, Debug)]
pub struct EffectLayer {
	/// Optional author-facing label for diagnostics and the preview inspector.
	pub name: Option<String>,
	pub part: EffectPart,
	pub delay: f32,
	pub transform: Transform,
	pub scale: f32,
	pub motion: Option<crate::LayerMotion>,
	pub variation: Option<crate::LayerVariation>,
}

impl EffectLayer {
	pub fn live_density(part: LiveDensityPart) -> Self {
		Self {
			name: None,
			part: EffectPart::LiveDensity(part),
			delay: 0.,
			transform: Transform::IDENTITY,
			scale: 1.,
			motion: None,
			variation: None,
		}
	}
	pub fn with_motion(mut self, motion: crate::LayerMotion) -> Self {
		self.motion = Some(motion);
		self
	}
	pub fn with_variation(mut self, variation: crate::LayerVariation) -> Self {
		self.variation = Some(variation);
		self
	}

	pub fn volume_flipbook_path(path: impl Into<crate::VolumeFlipbookRef>) -> Self {
		Self::volume_flipbook(VolumeFlipbookPart::new(path))
	}
	pub fn volume_flipbook(part: VolumeFlipbookPart) -> Self {
		Self {
			name: None,
			part: EffectPart::VolumeFlipbook(part),
			delay: 0.,
			transform: Transform::IDENTITY,
			scale: 1.,
			motion: None,
			variation: None,
		}
	}

	/// A packaged flipbook needs only its asset-relative manifest path.
	pub fn flipbook_path(path: impl Into<FlipbookRef>) -> Self {
		Self::flipbook(FlipbookPart::new(path))
	}

	pub fn with_name(mut self, name: impl Into<String>) -> Self {
		self.name = Some(name.into());
		self
	}

	/// Replace translation while preserving rotation and axis scale.
	pub fn with_translation(mut self, translation: Vec3) -> Self {
		self.transform.translation = translation;
		self
	}

	/// Replace rotation while preserving translation and axis scale.
	pub fn with_rotation(mut self, rotation: Quat) -> Self {
		self.transform.rotation = rotation;
		self
	}

	pub fn into_group(self) -> EffectLayerGroup {
		EffectLayerGroup::new([self])
	}

	pub fn label(&self) -> &str {
		self.name.as_deref().unwrap_or_else(|| match &self.part {
			EffectPart::Flipbook(part) => &part.flipbook.path,
			EffectPart::VolumeFlipbook(part) => &part.flipbook.path,
			EffectPart::LiveDensity(part) => &part.path,
			EffectPart::Particle(part) => &part.name,
			EffectPart::ParticleBurst(_) => "particle burst",
			EffectPart::Light(_) => "light",
			EffectPart::Mesh(part) => &part.name,
			EffectPart::Soundwave(part) => &part.name,
		})
	}

	pub fn flipbook(part: FlipbookPart) -> Self {
		Self {
			name: None,
			part: EffectPart::Flipbook(part),
			delay: 0.0,
			transform: Transform::IDENTITY,
			scale: 1.0,
			motion: None,
			variation: None,
		}
	}

	pub fn particle(part: ParticlePart) -> Self {
		Self {
			name: None,
			part: EffectPart::Particle(part),
			delay: 0.0,
			transform: Transform::IDENTITY,
			scale: 1.0,
			motion: None,
			variation: None,
		}
	}

	pub fn light(pulse: LightPulse) -> Self {
		Self {
			name: None,
			part: EffectPart::Light(pulse),
			delay: 0.0,
			transform: Transform::IDENTITY,
			scale: 1.0,
			motion: None,
			variation: None,
		}
	}

	pub fn mesh(part: MeshPart) -> Self {
		Self {
			name: None,
			part: EffectPart::Mesh(part),
			delay: 0.0,
			transform: Transform::IDENTITY,
			scale: 1.0,
			motion: None,
			variation: None,
		}
	}

	pub fn soundwave(part: SoundwavePart) -> Self {
		Self {
			name: None,
			part: EffectPart::Soundwave(part),
			delay: 0.0,
			transform: Transform::IDENTITY,
			scale: 1.0,
			motion: None,
			variation: None,
		}
	}

	pub fn with_delay(mut self, delay: f32) -> Self {
		self.delay = delay;
		self
	}

	/// Uniform size multiplier, multiplied by `transform.scale`; does not move the layer.
	pub fn with_scale(mut self, scale: f32) -> Self {
		self.scale = scale;
		self
	}

	pub fn with_transform(mut self, transform: Transform) -> Self {
		self.transform = transform;
		self
	}

	pub fn duration(&self) -> f32 {
		self.delay + self.part_lifetime()
	}

	pub fn part_lifetime(&self) -> f32 {
		match &self.part {
			// Unknown until resolved; runtime layer life gates completion.
			EffectPart::Flipbook(_) | EffectPart::VolumeFlipbook(_) => 0.0,
			EffectPart::Particle(part) => part.max_lifetime,
			EffectPart::ParticleBurst(part) => part.lifetime.y,
			EffectPart::Light(pulse) => pulse.fade,
			EffectPart::Mesh(part) => part.duration,
			EffectPart::LiveDensity(part) => part.duration,
			EffectPart::Soundwave(part) => part.duration,
		}
	}
}

/// Ordered collection of layers forming a named composite.
#[derive(Clone, Debug)]
pub struct EffectDefinition {
	pub name: String,
	pub layers: Vec<EffectLayer>,
}

impl EffectDefinition {
	pub fn from_groups(
		name: impl Into<String>,
		groups: impl IntoIterator<Item = EffectLayerGroup>,
	) -> Self {
		Self::new(name, groups.into_iter().flatten())
	}

	pub fn new(name: impl Into<String>, layers: impl IntoIterator<Item = EffectLayer>) -> Self {
		Self { name: name.into(), layers: layers.into_iter().collect() }
	}

	/// Planned duration; flipbook lifetimes are filled from manifests at runtime.
	pub fn duration(&self) -> f32 {
		self.layers.iter().map(EffectLayer::duration).fold(0.0, f32::max)
	}
}

/// Authored configuration that lowers into a flattened [`EffectDefinition`].
pub trait EffectRecipe {
	fn effect_definition(&self) -> EffectDefinition;

	/// Add any extra identity components to a root spawned through a typed recipe.
	fn insert_root_components(&self, _root: &mut EntityWorldMut<'_>) {}
}

/// Reusable authored layers, flattened before spawning. Operations compose in call order.
/// Uniform group scaling also scales offsets. Restricting it to a scalar avoids shear
/// when composing rotated layers with nonuniform local scale.
#[derive(Clone, Debug, Default)]
pub struct EffectLayerGroup {
	layers: Vec<EffectLayer>,
}

impl EffectLayerGroup {
	pub fn new(layers: impl IntoIterator<Item = EffectLayer>) -> Self {
		Self { layers: layers.into_iter().collect() }
	}

	pub fn from_groups(groups: impl IntoIterator<Item = Self>) -> Self {
		Self::new(groups.into_iter().flatten())
	}

	/// Add a delay to every layer, preserving relative timing.
	pub fn delayed(mut self, seconds: f32) -> Self {
		for layer in &mut self.layers {
			layer.delay += seconds;
		}
		self
	}

	pub fn translated(mut self, offset: Vec3) -> Self {
		for layer in &mut self.layers {
			layer.transform.translation += offset;
		}
		self
	}

	pub fn rotated(mut self, rotation: Quat) -> Self {
		for layer in &mut self.layers {
			layer.transform.translation = rotation * layer.transform.translation;
			layer.transform.rotation = rotation * layer.transform.rotation;
		}
		self
	}

	pub fn scaled(mut self, scale: f32) -> Self {
		for layer in &mut self.layers {
			layer.transform.translation *= scale;
			layer.scale *= scale;
			if let Some(motion) = &mut layer.motion {
				motion.displacement *= scale;
				motion.pose_travel_scale *= scale;
			}
			if let Some(variation) = &mut layer.variation {
				variation.translation *= scale.abs();
			}
		}
		self
	}
}

impl IntoIterator for EffectLayerGroup {
	type Item = EffectLayer;
	type IntoIter = std::vec::IntoIter<EffectLayer>;
	fn into_iter(self) -> Self::IntoIter {
		self.layers.into_iter()
	}
}

#[cfg(test)]
mod tests;
