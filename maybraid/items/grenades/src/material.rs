//! Kiln-fired enamel, bronze hardware and a countdown keyed to the live fuse.

use bevy::{
	asset::embedded_asset,
	prelude::*,
	reflect::TypePath,
	render::render_resource::{AsBindGroup, ShaderType},
	shader::ShaderRef,
};

use character_items::{grenade::GrenadeFinish, GrenadeStats};

/// RGB + roughness on the shell and hardware. The lamp carries its lit
/// fraction in W. A negative value denotes an unarmed charge.
#[derive(Clone, Copy, Debug, ShaderType, PartialEq)]
pub struct GrenadeMaterialUniform {
	pub shell: Vec4,
	pub brass: Vec4,
	pub led: Vec4,
}

/// One finish per charge so simultaneous throws can have independent clocks.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct GrenadeMaterial {
	#[uniform(0)]
	pub params: GrenadeMaterialUniform,
}

impl GrenadeMaterial {
	pub fn standard() -> Self {
		Self::for_stats(GrenadeStats::standard(), None)
	}

	pub fn for_stats(stats: GrenadeStats, remaining: Option<f32>) -> Self {
		let shell = match stats.finish() {
			GrenadeFinish::Indigo => Vec4::new(0.115, 0.102, 0.51, 0.34),
			GrenadeFinish::Jade => Vec4::new(0.021, 0.325, 0.259, 0.34),
			GrenadeFinish::Vermilion => Vec4::new(0.65, 0.081, 0.034, 0.34),
		};
		let led = if let Some(secs) = remaining {
			let fraction = (secs / stats.fuse.max(0.001)).clamp(0., 1.);
			let pulse = 1.5 + (secs * 17.).cos() * 0.48;
			(Vec3::new(2.2, 0.04 + fraction * 0.68, 0.012) * pulse).extend(fraction)
		} else {
			Vec4::new(0.08, 0.95, 0.86, -1.)
		};
		Self {
			params: GrenadeMaterialUniform { shell, brass: Vec4::new(0.92, 0.47, 0.16, 0.29), led },
		}
	}

	pub fn sync(
		materials: &mut Assets<Self>,
		handle: &Handle<Self>,
		stats: GrenadeStats,
		remaining: Option<f32>,
	) {
		let next = Self::for_stats(stats, remaining);
		if materials.get(handle).is_some_and(|old| old.params != next.params) {
			if let Some(mut material) = materials.get_mut(handle) {
				*material = next;
			}
		}
	}
}

impl Default for GrenadeMaterial {
	fn default() -> Self {
		Self::standard()
	}
}

impl Material for GrenadeMaterial {
	fn vertex_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/", "grenade_material.wesl").into()
	}

	fn fragment_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/", "grenade_material.wesl").into()
	}

	fn alpha_mode(&self) -> AlphaMode {
		AlphaMode::Opaque
	}
}

pub fn grenade_material() -> GrenadeMaterial {
	GrenadeMaterial::standard()
}

/// Embedded shader plus [`MaterialPlugin`].
pub struct GrenadeMaterialPlugin;

impl Plugin for GrenadeMaterialPlugin {
	fn build(&self, app: &mut App) {
		embedded_asset!(app, "grenade_material.wesl");
		if !app.is_plugin_added::<MaterialPlugin<GrenadeMaterial>>() {
			app.add_plugins(MaterialPlugin::<GrenadeMaterial>::default());
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn countdown_uses_live_seconds_and_the_rolled_finish() {
		let material = GrenadeMaterial::standard();
		assert_eq!(material.alpha_mode(), AlphaMode::Opaque);
		assert!(material.params.led.w < 0.);
		let stats = GrenadeStats::standard();
		let live = GrenadeMaterial::for_stats(stats, Some(stats.fuse * 0.5));
		assert_eq!(live.params.led.w, 0.5);
		assert_eq!(live.params.shell, material.params.shell);
		for radius in [9., 12.] {
			let finish =
				GrenadeMaterial::for_stats(GrenadeStats { blast_radius: radius, ..stats }, None);
			assert_ne!(finish.params.shell, material.params.shell);
		}
	}
}
