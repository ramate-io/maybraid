//! Driven column and windup footprint for a locked ground strike.

use bevy::prelude::*;

#[derive(Resource)]
pub struct GodBeamAssets {
	column: Handle<Mesh>,
	rim: Handle<Mesh>,
	warning: Handle<StandardMaterial>,
	shell: Handle<StandardMaterial>,
	core: Handle<StandardMaterial>,
	edge: Handle<StandardMaterial>,
}

impl GodBeamAssets {
	pub fn setup(
		mut commands: Commands,
		mut meshes: ResMut<Assets<Mesh>>,
		mut materials: ResMut<Assets<StandardMaterial>>,
	) {
		commands.insert_resource(Self {
			column: meshes.add(Cylinder::new(0.5, 1.0)),
			rim: meshes.add(Torus::new(0.43, 0.5)),
			warning: materials.add(Self::material(
				Color::srgba(1.0, 0.46, 0.04, 0.87),
				LinearRgba::rgb(2.0, 0.45, 0.04),
			)),
			shell: materials.add(Self::material(
				Color::srgba(1.0, 0.71, 0.22, 0.18),
				LinearRgba::rgb(1.5, 0.44, 0.08),
			)),
			core: materials.add(Self::material(
				Color::srgba(1.0, 0.93, 0.66, 0.70),
				LinearRgba::rgb(5.0, 2.8, 0.7),
			)),
			edge: materials.add(Self::material(
				Color::srgba(1.0, 0.64, 0.18, 0.88),
				LinearRgba::rgb(3.2, 1.2, 0.22),
			)),
		});
	}

	fn material(color: Color, emissive: LinearRgba) -> StandardMaterial {
		StandardMaterial {
			base_color: color,
			emissive,
			alpha_mode: AlphaMode::Blend,
			unlit: true,
			..default()
		}
	}

	pub fn spawn_warning(&self, commands: &mut Commands, base: Vec3, diameter: f32) -> Entity {
		commands
			.spawn((
				Name::new("vfx-god-beam-warning"),
				Mesh3d(self.rim.clone()),
				MeshMaterial3d(self.warning.clone()),
				Self::warning_transform(base, diameter),
			))
			.id()
	}

	pub fn warning_transform(base: Vec3, diameter: f32) -> Transform {
		Transform::from_translation(base + Vec3::Y * 0.04)
			.with_scale(Vec3::new(diameter, 0.30, diameter))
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
			Name::new("vfx-god-beam-shell"),
			ChildOf(beam),
			Mesh3d(self.column.clone()),
			MeshMaterial3d(self.shell.clone()),
		));
		commands.spawn((
			Name::new("vfx-god-beam-core"),
			ChildOf(beam),
			Mesh3d(self.column.clone()),
			MeshMaterial3d(self.core.clone()),
			Transform::from_scale(Vec3::new(0.21, 1.0, 0.21)),
		));
		commands.spawn((
			Name::new("vfx-god-beam-footprint"),
			ChildOf(beam),
			Mesh3d(self.rim.clone()),
			MeshMaterial3d(self.edge.clone()),
			Transform::from_xyz(0.0, -0.49, 0.0).with_scale(Vec3::new(1.0, 0.25, 1.0)),
		));
		beam
	}

	pub fn column_transform(base: Vec3, diameter: f32, height: f32) -> Transform {
		Transform::from_translation(base + Vec3::Y * (height * 0.5))
			.with_scale(Vec3::new(diameter, height, diameter))
	}
}
