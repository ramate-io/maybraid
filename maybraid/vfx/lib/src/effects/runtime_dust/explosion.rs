//! Analytic smoke-only choreography, shared by the opaque and density recipes.
use crate::parts::live_density::asset::CombinedAsset;
use crate::{
	composition::LiveDensityPart,
	effects::runtime_dust::{wave::smooth, DustRecipe, MotionPreset},
	motion::PoseCurve,
	parts::live_density::{
		render::{CombinedQuality, Primitive},
		DensityMotion, DensityProgram,
	},
	EffectLayer, EffectLayerGroup, EffectRecipe, LayerMotion, MeshPart, ParticleBurst, ScalarCurve,
};
use bevy::prelude::*;

const ROOT: &str = "vfx/runtime_smoke";
const SHAPES: [&str; 6] =
	["puff_0", "puff_1", "puff_2", "puff_small_0", "puff_small_1", "puff_small_2"];
const DURATION: f32 = 14.0;

#[derive(Component, Clone, Debug, EffectRecipe)]
#[effect(name = "cartoon-explosion", layers = Self::layers)]
pub struct CartoonExplosion {
	pub duration: f32,
	pub radius: f32,
	pub heading: f32,
}
impl Default for CartoonExplosion {
	fn default() -> Self {
		Self { duration: DURATION, radius: 1., heading: 0. }
	}
}
impl CartoonExplosion {
	fn layers(&self) -> EffectLayerGroup {
		self.motion_layers(MotionPreset::A)
	}
}
impl DustRecipe for CartoonExplosion {
	const NAME: &'static str = "cartoon-explosion";

	fn motion_layers(&self, preset: MotionPreset) -> EffectLayerGroup {
		let mut surface = crate::effects::cartoon_dust::CartoonDust::surface();
		surface.colors =
			[Color::srgb_u8(42, 36, 32), Color::srgb_u8(69, 60, 54), Color::srgb_u8(106, 94, 86)];
		let rate = self.duration.clamp(0.2, 60.) / DURATION;
		EffectLayerGroup::new((0..64).map(|i| {
			let puff = Puff::new(i, preset);
			EffectLayer::mesh(
				MeshPart::new(
					format!("{ROOT}/meshes/{}.glb#Mesh0/Primitive0", SHAPES[puff.shape]),
					(puff.end - puff.birth) * rate,
				)
				.with_surface(surface.clone())
				.with_dissolve_curve(ScalarCurve::smooth(0., 1.).during(0.66, 1.)),
			)
			.with_delay(puff.birth * rate)
			.with_motion(LayerMotion {
				pose: Some(PoseCurve::new(move |phase| {
					puff.pose(puff.birth + phase * (puff.end - puff.birth))
				})),
				..default()
			})
		}))
		.scaled(self.radius)
		.rotated(Quat::from_rotation_y(self.heading))
	}
}

#[derive(Component, Clone, Debug, EffectRecipe)]
#[effect(name = "combined-explosion", layers = Self::layers)]
pub struct CombinedExplosion {
	pub duration: f32,
	pub radius: f32,
	pub heading: f32,
	pub quality: CombinedQuality,
}
impl Default for CombinedExplosion {
	fn default() -> Self {
		Self { duration: DURATION, radius: 1., heading: 0., quality: CombinedQuality::Default }
	}
}
impl CombinedExplosion {
	fn layers(&self) -> EffectLayerGroup {
		self.motion_layers(MotionPreset::A)
	}
}
impl DustRecipe for CombinedExplosion {
	const NAME: &'static str = "combined-explosion";

	fn motion_layers(&self, preset: MotionPreset) -> EffectLayerGroup {
		let duration = self.duration.clamp(0.2, 60.);
		let optical = EffectLayer::live_density(LiveDensityPart {
			path: format!("{ROOT}/smoke.combined.json"),
			duration,
			quality: self.quality,
			program: DensityProgram::new(move |_, _, _| ExplosionMotion {
				rate: DURATION / duration,
				preset,
			}),
		});
		let grain_burst = ParticleBurst {
			count: 14,
			spawn_radius: 0.4,
			direction: Vec3::X,
			spread: 0.9,
			speed: Vec2::new(0.25, 1.3),
			upward_speed: Vec2::new(0.4, 1.6),
			lifetime: Vec2::new(0.6, 1.5),
			size: Vec2::new(0.008, 0.022),
			gravity: Vec3::Y * -0.8,
			color: Color::srgb_u8(105, 91, 81),
		};
		let grains = match preset {
			MotionPreset::A => grain_burst
				.layers()
				.translated(Vec3::Y * 0.4)
				.delayed(0.18 * duration / DURATION),
			MotionPreset::B | MotionPreset::C => {
				let emitters = if preset == MotionPreset::B {
					[(1, 0.20), (5, 0.36), (12, 0.54)]
				} else {
					[(20, 0.42), (42, 0.25), (43, 0.25)]
				};
				EffectLayerGroup::from_groups(emitters.map(|(id, age)| {
					let puff = Puff::new(id, preset);
					let time = puff.birth + age;
					let position = puff.pose(time).translation;
					let velocity = (puff.pose(time + 0.01).translation - position) / 0.01;
					ParticleBurst {
						count: 5,
						spawn_radius: 0.15,
						direction: Vec3::new(velocity.x, 0., velocity.z).normalize_or(Vec3::X),
						speed: Vec2::new(0.2, 0.7) + velocity.xz().length().min(2.) * 0.4,
						upward_speed: Vec2::new(0.18, 0.50) + velocity.y.clamp(0., 2.) * 0.4,
						..grain_burst.clone()
					}
					.layers()
					.translated(position)
					.delayed(time * duration / DURATION)
				}))
			}
		};
		EffectLayerGroup::from_groups([optical.into_group(), grains])
			.scaled(self.radius)
			.rotated(Quat::from_rotation_y(self.heading))
	}
}

#[derive(Clone, Copy)]
struct Puff {
	id: usize,
	birth: f32,
	end: f32,
	angle: f32,
	shape: usize,
	size: f32,
	band: usize,
	preset: MotionPreset,
}
impl Puff {
	fn new(id: usize, preset: MotionPreset) -> Self {
		let band = if id < 16 {
			0
		} else if id < 42 {
			1
		} else {
			2
		};
		let random = |salt| crate::seed::unit(crate::seed::stream(6, salt, id as u32));
		let mut birth = match band {
			0 => 0.025 + 0.15 * random(1),
			1 => 0.06 + 0.35 * random(1),
			_ => 2.45 + 6.15 * random(1),
		};
		let mut end = match band {
			0 => 5.2 + 2.4 * random(2),
			1 => 8.5 + 3.9 * random(2),
			_ => 11.4 + 2.6 * random(2),
		};
		// Independent timing for the low burst and the rising, grouped breakup.
		match preset {
			MotionPreset::A => {}
			MotionPreset::B => {
				birth *= if band < 2 { 0.53 } else { 0.82 };
				end = 1.4 + 0.88 * end;
			}
			MotionPreset::C if band == 2 => {
				birth = 2.3 + ((id - 42) % 4) as f32 * 1.18 + 0.37 * random(1);
			}
			MotionPreset::C if band == 0 => birth *= 1.65,
			MotionPreset::C => birth *= 0.70,
		}
		Self {
			id,
			birth,
			end,
			angle: id as f32 * 2.399963,
			shape: if band == 2 { 3 + id % 3 } else { id % 3 },
			size: match band {
				0 => 0.70 + 0.48 * random(3),
				1 => 0.9 + 0.95 * random(3),
				_ => 0.28 + 0.63 * random(3),
			},
			band,
			preset,
		}
	}
	fn pose(self, time: f32) -> Transform {
		let age = (time - self.birth).max(0.);
		let phase = (age / (self.end - self.birth)).clamp(0., 1.);
		let side = Vec3::new(self.angle.cos(), 0., self.angle.sin());
		let initial = 1. - (-age * if self.preset == MotionPreset::B { 8.6 } else { 5.4 }).exp();
		let later = smooth((time - 3.) / 10.);
		let drift = Vec3::new(2.0, 0., -0.55) * later;
		let (width, vertical, proportions) = match self.preset {
			MotionPreset::A => (1., 1., Vec3::ONE),
			MotionPreset::B => (1.78, 0.38, Vec3::new(1.38, 0.68, 1.38)),
			MotionPreset::C => (0.60, 1.77, Vec3::new(0.81, 1.13, 0.81)),
		};
		let (spread, height, growth) = match self.band {
			0 => (0.1 + initial * 1.85 + 0.40 * phase, 0.27 + 0.12 * initial, initial),
			1 => {
				let tier = ((self.id - 16) % 8) as f32 / 7.;
				(
					0.05 + initial * (0.48 + 1.12 * tier) + 0.22 * phase,
					0.38 + (0.65 + 3.35 * tier) * initial + (0.35 + 2.4 * tier) * later,
					initial,
				)
			}
			_ => {
				let parent = Self::new(16 + (self.id - 42) % 26, self.preset);
				let origin = parent.pose(self.birth).translation;
				let mut lateral = side * (0.25 + 1.05 * smooth(age / 3.0));
				let mut velocity = Vec3::new(0.26, 0.58, -0.08);
				match self.preset {
					MotionPreset::A => {}
					MotionPreset::B => {
						lateral *= 1.54;
						velocity = Vec3::new(0.34, 0.17, -0.11);
					}
					MotionPreset::C => {
						lateral *= 1.15;
						velocity = Vec3::new(0.20, 0.79, -0.08);
					}
				}
				return Transform::from_translation(origin + lateral + velocity * age)
					.with_rotation(Quat::from_euler(
						EulerRot::YXZ,
						self.angle + age * 0.17,
						0.24 * phase,
						-0.22 * phase,
					))
					.with_scale(
						proportions
							* (self.size
								* (0.04 + 0.96 * smooth(age / 0.35))
								* (1. - 0.68 * smooth((phase - 0.56) / 0.44))),
					);
			}
		};
		let size = self.size
			* (0.06 + 0.94 * growth)
			* (1. + 0.12 * smooth(age / 4.))
			* (1. - 0.50 * smooth((phase - 0.70) / 0.30));
		Transform::from_translation(side * (spread * width) + Vec3::Y * (height * vertical) + drift)
			.with_rotation(Quat::from_euler(
				EulerRot::YXZ,
				self.angle + 0.2 * phase,
				0.16 * phase,
				0.45 * phase,
			))
			.with_scale(
				Vec3::new(size, size * if self.band == 0 { 0.60 } else { 1.03 }, size)
					* proportions,
			)
	}
}
struct ExplosionMotion {
	rate: f32,
	preset: MotionPreset,
}
impl DensityMotion for ExplosionMotion {
	fn sample(&mut self, age: f32, _: &CombinedAsset, output: &mut Vec<Primitive>) {
		let time = age * self.rate;
		for id in 0..64 {
			let puff = Puff::new(id, self.preset);
			if time < puff.birth || time >= puff.end {
				continue;
			}
			let elapsed = time - puff.birth;
			let phase = elapsed / (puff.end - puff.birth);
			let model = puff.pose(time).to_matrix();
			let (min, max) =
				Primitive::transformed_bounds(model, -Vec3::splat(0.75), Vec3::splat(0.75));
			let gain = smooth(elapsed / 0.18)
				* (1. - 0.58 * smooth((time - 5.5) / 7.5))
				* (1. - smooth((phase - 0.63) / 0.37));
			output.push(Primitive {
				inverse: model.inverse(),
				masked: false,
				coefficients: Vec4::ZERO,
				parameters: Vec4::new(puff.shape as f32, puff.angle, gain, 0.),
				min,
				max,
			});
		}
	}
}
