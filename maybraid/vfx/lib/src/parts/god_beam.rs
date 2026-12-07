//! Electric column and readable windup footprints for locked ground strikes.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

const STRIKE_FRAMES: usize = 4;
const MINT: [f32; 4] = [0.20, 0.94, 0.72, 0.88];
const WHITE: [f32; 4] = [0.86, 1.0, 0.94, 1.0];

#[derive(Resource)]
pub struct GodBeamAssets {
	arcs: [Handle<Mesh>; STRIKE_FRAMES],
	flare: Handle<Mesh>,
	warning_border: Handle<Mesh>,
	warning_glyphs: Handle<Mesh>,
	warning: Handle<StandardMaterial>,
	energy: Handle<StandardMaterial>,
}

#[derive(Component)]
enum StrikeMotion {
	Arcs,
	Flare,
	Glyphs,
}

impl GodBeamAssets {
	pub fn install(app: &mut App) {
		app.add_systems(Startup, Self::setup).add_systems(Update, Self::animate);
	}

	fn setup(
		mut commands: Commands,
		mut meshes: ResMut<Assets<Mesh>>,
		mut materials: ResMut<Assets<StandardMaterial>>,
	) {
		commands.insert_resource(Self {
			arcs: std::array::from_fn(|frame| meshes.add(electric_arcs(frame))),
			flare: meshes.add(landing_streaks()),
			warning_border: meshes.add(warning_border()),
			warning_glyphs: meshes.add(warning_glyphs()),
			warning: materials
				.add(Self::material(LinearRgba::rgb(0.95, 0.26, 0.022), AlphaMode::Blend)),
			energy: materials
				.add(Self::material(LinearRgba::rgb(0.11, 0.65, 0.42), AlphaMode::Add)),
		});
	}

	fn material(emissive: LinearRgba, alpha_mode: AlphaMode) -> StandardMaterial {
		StandardMaterial { emissive, alpha_mode, unlit: true, cull_mode: None, ..default() }
	}

	/// Reuse four changing bolt silhouettes and two continuous pulse layers.
	/// The attack pose and scale stay on the parent, so motion is visual only.
	fn animate(
		time: Res<Time>,
		assets: Res<Self>,
		mut materials: ResMut<Assets<StandardMaterial>>,
		mut layers: Query<(&StrikeMotion, &mut Transform, &mut Mesh3d)>,
	) {
		let age = time.elapsed_secs();
		let pulse = 0.5 + 0.5 * (age * TAU * 2.6).sin();
		let frame = (age * 9.0) as usize % STRIKE_FRAMES;
		let mut active_column = false;
		for (motion, mut transform, mut mesh) in &mut layers {
			match motion {
				StrikeMotion::Arcs => {
					active_column = true;
					if mesh.0 != assets.arcs[frame] {
						mesh.0 = assets.arcs[frame].clone();
					}
					transform.scale = Vec3::new(0.93 + 0.07 * pulse, 1.0, 0.93 + 0.07 * pulse);
				}
				StrikeMotion::Flare => {
					let reach = 0.68 + 0.32 * pulse;
					transform.scale = Vec3::new(reach, 1.0, reach);
					transform.rotation = Quat::from_rotation_y(age * 0.68);
				}
				StrikeMotion::Glyphs => {
					let charge = 0.86 + 0.14 * (0.5 + 0.5 * (age * TAU * 1.4).sin());
					transform.scale = Vec3::new(charge, 1.0, charge);
					transform.rotation = Quat::from_rotation_y(-age * 0.58);
				}
			}
		}
		if !active_column {
			return;
		}
		if let Some(mut material) = materials.get_mut(&assets.energy) {
			// The unlit branch blends base color with the arc's vertex colors.
			let gain = 0.75 + 0.85 * pulse;
			material.base_color = Color::linear_rgba(gain, gain, gain, 0.58 + 0.34 * pulse);
		}
	}

	pub fn spawn_warning(&self, commands: &mut Commands, base: Vec3, diameter: f32) -> Entity {
		let warning = commands
			.spawn((
				Name::new("vfx-god-beam-warning"),
				Mesh3d(self.warning_border.clone()),
				MeshMaterial3d(self.warning.clone()),
				NotShadowCaster,
				Self::warning_transform(base, diameter),
			))
			.id();
		commands.spawn((
			Name::new("vfx-strike-warning-glyphs"),
			ChildOf(warning),
			Mesh3d(self.warning_glyphs.clone()),
			MeshMaterial3d(self.warning.clone()),
			NotShadowCaster,
			StrikeMotion::Glyphs,
		));
		warning
	}

	pub fn warning_transform(base: Vec3, diameter: f32) -> Transform {
		Transform::from_translation(base + Vec3::Y * 0.085)
			.with_scale(Vec3::new(diameter, 1.0, diameter))
	}

	pub fn spawn_column(
		&self,
		commands: &mut Commands,
		base: Vec3,
		diameter: f32,
		height: f32,
	) -> Entity {
		let beam = commands
			.spawn((
				Name::new("vfx-god-beam"),
				Self::column_transform(base, diameter, height),
				Visibility::default(),
			))
			.id();
		commands.spawn((
			Name::new("vfx-god-beam-forked-arcs"),
			ChildOf(beam),
			Mesh3d(self.arcs[0].clone()),
			MeshMaterial3d(self.energy.clone()),
			NotShadowCaster,
			StrikeMotion::Arcs,
		));
		commands.spawn((
			Name::new("vfx-god-beam-landing-streaks"),
			ChildOf(beam),
			Mesh3d(self.flare.clone()),
			MeshMaterial3d(self.energy.clone()),
			NotShadowCaster,
			StrikeMotion::Flare,
		));
		beam
	}

	pub fn column_transform(base: Vec3, diameter: f32, height: f32) -> Transform {
		Transform::from_translation(base + Vec3::Y * (height * 0.5))
			.with_scale(Vec3::new(diameter, height, diameter))
	}
}

/// Horizontal ribbons for terrain glyphs and crossed ribbons for vertical bolts.
/// The two-sided material keeps each bolt readable from any direction.
#[derive(Default)]
struct Strokes {
	positions: Vec<[f32; 3]>,
	normals: Vec<[f32; 3]>,
	colors: Vec<[f32; 4]>,
}

impl Strokes {
	fn strip(&mut self, start: Vec3, end: Vec3, across: Vec3, width: f32, color: [f32; 4]) {
		let edge = across * width;
		let a = (start - edge).to_array();
		let b = (start + edge).to_array();
		let c = (end + edge).to_array();
		let d = (end - edge).to_array();
		self.positions.extend([a, b, c, a, c, d]);
		self.normals.extend([across.cross(end - start).normalize().to_array(); 6]);
		self.colors.extend([color; 6]);
	}

	fn ground(&mut self, start: Vec3, end: Vec3, width: f32, color: [f32; 4]) {
		self.strip(start, end, Vec3::Y.cross(end - start).normalize(), width, color);
	}

	fn bolt(&mut self, start: Vec3, end: Vec3, width: f32, color: [f32; 4]) {
		let direction = (end - start).normalize();
		let side = direction.cross(Vec3::X).normalize_or(Vec3::Y);
		self.strip(start, end, side, width, color);
		self.strip(start, end, direction.cross(side), width, color);
	}

	fn mesh(self) -> Mesh {
		Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
			.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
			.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
			.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
	}
}

fn polar(radius: f32, angle: f32, y: f32) -> Vec3 {
	Vec3::new(radius * angle.cos(), y, radius * angle.sin())
}

fn electric_arcs(frame: usize) -> Mesh {
	let mut strokes = Strokes::default();
	for strand in 0..6 {
		let phase = strand as f32 * TAU / 6.0 + frame as f32 * 0.83;
		let radius = if strand < 2 { 0.046 } else { 0.22 };
		let mut start = polar(radius * 0.22, phase, -0.5);
		for index in 1..=12 {
			let level = index as f32 / 12.0;
			let swing = ((index * 17 + strand * 11 + frame * 7) % 13) as f32 / 12.0;
			let angle = phase + 1.35 * (index as f32 * 3.7).sin();
			let end = polar(radius * (0.40 + 0.95 * swing), angle, level - 0.5);
			if strand < 2 {
				strokes.bolt(start, end, 0.012, WHITE);
				strokes.bolt(start, end, 0.030, [0.12, 0.71, 0.52, 0.22]);
			} else {
				strokes.bolt(start, end, 0.006, MINT);
				if (index + strand) % 3 == 0 && index < 12 {
					let elbow = polar(0.29 + swing * 0.052, angle + 0.36, end.y + 0.032);
					let tip = polar(0.34 + swing * 0.09, angle - 0.19, end.y + 0.064);
					strokes.bolt(end, elbow, 0.006, MINT);
					strokes.bolt(elbow, tip, 0.004, [0.23, 0.87, 0.74, 0.64]);
				}
			}
			start = end;
		}
	}
	strokes.mesh()
}

fn landing_streaks() -> Mesh {
	let mut strokes = Strokes::default();
	for index in 0..18 {
		let angle = index as f32 * TAU / 18.0;
		let reach = 0.26 + 0.18 * ((index * 7 % 13) as f32 / 12.0);
		let inner = polar(0.045, angle, -0.495);
		let midpoint = polar(reach * 0.65, angle - 0.09, -0.491);
		let tip = polar(reach, angle + 0.04, -0.478);
		strokes.bolt(inner, midpoint, 0.009, WHITE);
		strokes.bolt(midpoint, tip, 0.004, MINT);
	}
	strokes.mesh()
}

fn warning_border() -> Mesh {
	let mut strokes = Strokes::default();
	const AMBER: [f32; 4] = [1.0, 0.44, 0.06, 0.95];
	const INNER: [f32; 4] = [0.92, 0.30, 0.025, 0.66];
	for segment in 0..8 {
		let center = segment as f32 * TAU / 8.0;
		let angle = |step| center + (step as f32 / 10.0 - 0.5) * TAU / 9.4;
		for step in 0..10 {
			let start = angle(step);
			let end = angle(step + 1);
			strokes.ground(polar(0.485, start, 0.0), polar(0.485, end, 0.0), 0.014, AMBER);
			if (2..8).contains(&step) {
				strokes.ground(polar(0.438, start, 0.0), polar(0.438, end, 0.0), 0.006, INNER);
			}
		}
		strokes.ground(polar(0.485, center, 0.0), polar(0.402, center, 0.0), 0.011, AMBER);
	}
	strokes.mesh()
}

fn warning_glyphs() -> Mesh {
	let mut strokes = Strokes::default();
	const AMBER: [f32; 4] = [1.0, 0.57, 0.14, 0.80];
	for index in 0..6 {
		let angle = index as f32 * TAU / 6.0;
		let near = polar(0.19, angle, 0.012);
		strokes.ground(polar(0.32, angle - 0.18, 0.012), near, 0.012, AMBER);
		strokes.ground(near, polar(0.32, angle + 0.18, 0.012), 0.012, AMBER);
		let start = polar(0.13, angle, 0.012);
		let end = polar(0.13, angle + TAU / 6.0, 0.012);
		strokes.ground(start, end, 0.009, AMBER);
	}
	strokes.mesh()
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy::mesh::VertexAttributeValues;

	fn positions(mesh: &Mesh) -> Result<&[[f32; 3]], &'static str> {
		match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
			Some(VertexAttributeValues::Float32x3(vertices)) => Ok(vertices),
			_ => Err("strike mesh has no positions"),
		}
	}

	#[test]
	fn strike_frames_change_shape_within_the_attack_volume() -> Result<(), &'static str> {
		let first = electric_arcs(0);
		let second = electric_arcs(1);
		assert_ne!(positions(&first)?, positions(&second)?);
		for mesh in [first, second, landing_streaks(), warning_border(), warning_glyphs()] {
			let vertices = positions(&mesh)?;
			assert!(!vertices.is_empty());
			assert!(vertices.iter().all(|&[x, y, z]| { x.hypot(z) <= 0.5 && y.abs() <= 0.52 }));
		}
		Ok(())
	}
}
