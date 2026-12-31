//! Faceted, vertex-painted relics. A single mesh and draw per hand, shared
//! between users. Each section is (offset, height, half-width, half-depth).
use crate::{
	blades::{Relic, PAIR},
	FisticuffsUser,
};
use bevy::{prelude::*, render::render_resource::PrimitiveTopology};
use characters::CharacterRoot;

type Pigment = [f32; 3];
const INK: Pigment = [0.034, 0.022, 0.056];
const GOLD: Pigment = [1.12, 0.52, 0.135];
const BRASS: Pigment = [0.47, 0.183, 0.062];
const ICE: Pigment = [0.39, 1.45, 1.36];
const SEA: Pigment = [0.061, 0.315, 0.362];
const SUN: Pigment = [2.9, 1.22, 0.4];

#[derive(Default)]
struct Smith {
	points: Vec<[f32; 3]>,
	colors: Vec<[f32; 4]>,
}

impl Smith {
	fn facet(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Pigment, light: f32) {
		if (b - a).cross(c - a).length_squared() < 1e-15 {
			return;
		}
		self.points.extend([a.to_array(), b.to_array(), c.to_array()]);
		let [r, g, b] = color;
		self.colors.extend([[r * light, g * light, b * light, 1.]; 3]);
	}

	fn forge(&mut self, profile: &[[f32; 4]], shade: Pigment, edge: Pigment) {
		let ring = |[x, y, w, d]: [f32; 4]| {
			[
				Vec3::new(x - w, y, 0.),
				Vec3::new(x, y, d),
				Vec3::new(x + w, y, 0.),
				Vec3::new(x, y, -d),
			]
		};
		for pair in profile.windows(2) {
			let (a, b) = (ring(pair[0]), ring(pair[1]));
			for i in 0..4 {
				let j = (i + 1) % 4;
				let c = if i == 0 || i == 3 { shade } else { edge };
				self.facet(a[i], a[j], b[i], c, 0.86);
				self.facet(b[i], a[j], b[j], c, 1.);
			}
		}
	}

	fn hilt(&mut self, jewel: Pigment) {
		self.forge(
			&[
				[0., -0.21, 0., 0.],
				[0., -0.145, 0.051, 0.042],
				[0., -0.10, 0.028, 0.025],
				[0., 0.12, 0.03, 0.026],
				[0., 0.19, 0., 0.],
			],
			INK,
			BRASS,
		);
		for i in 0..7 {
			let y = -0.117 + 0.036 * i as f32;
			self.forge(&[[0., y, 0.034, 0.03], [0., y + 0.011, 0.035, 0.032]], BRASS, GOLD);
		}
		for sign in [-1., 1.] {
			self.forge(
				&[
					[0., 0.126, 0.032, 0.026],
					[sign * 0.123, 0.105, 0.029, 0.025],
					[sign * 0.19, 0.181, 0., 0.],
				],
				BRASS,
				GOLD,
			);
		}
		self.forge(
			&[[0., 0.058, 0., 0.], [0., 0.155, 0.086, 0.055], [0., 0.29, 0., 0.]],
			BRASS,
			GOLD,
		);
		self.forge(
			&[[0., 0.095, 0., 0.], [0., 0.155, 0.046, 0.082], [0., 0.24, 0., 0.]],
			INK,
			jewel,
		);
	}

	fn blade(&mut self, relic: Relic) {
		let l = relic.length();
		match relic {
			Relic::Sickle => {
				self.hilt(SUN);
				// Crescent with a raised enamel vein and a swept return tooth.
				self.forge(
					&[
						[0., 0.13, 0.036, 0.023],
						[0.045, 0.39, 0.065, 0.032],
						[0.139, 0.61, 0.113, 0.04],
						[0.131, 0.76, 0.116, 0.038],
						[0.046, 0.88, 0.081, 0.023],
						[-0.15, l, 0., 0.],
					],
					GOLD,
					BRASS,
				);
				self.forge(
					&[
						[0.02, 0.3, 0., 0.],
						[0.13, 0.61, 0.032, 0.048],
						[0.12, 0.747, 0.024, 0.045],
						[0.028, 0.89, 0., 0.],
					],
					INK,
					SUN,
				);
				self.forge(
					&[
						[0.162, 0.73, 0.054, 0.021],
						[0.232, 0.59, 0.04, 0.016],
						[0.203, 0.40, 0., 0.],
					],
					BRASS,
					GOLD,
				);
			}
			Relic::Spire => {
				self.hilt(ICE);
				for sign in [-1., 1.] {
					let tip = if sign > 0. { l } else { l * 0.84 };
					self.forge(
						&[
							[0., 0.15, 0.045, 0.024],
							[0.057 * sign, 0.32, 0.063, 0.041],
							[0.069 * sign, 0.46, 0.039, 0.032],
							[0.046 * sign, 0.79, 0.029, 0.025],
							[0.021 * sign, tip, 0., 0.],
						],
						SEA,
						ICE,
					);
					self.forge(
						&[
							[0.066 * sign, 0.26, 0., 0.],
							[0.115 * sign, 0.348, 0.026, 0.027],
							[0.11 * sign, 0.51, 0., 0.],
						],
						BRASS,
						GOLD,
					);
				}
				for (y, h) in [(0.44, 0.063), (0.577, 0.038), (0.677, 0.022)] {
					self.forge(
						&[[0., y - h, 0., 0.], [0., y, h * 0.37, 0.018], [0., y + h, 0., 0.]],
						GOLD,
						SUN,
					);
				}
			}
		}
	}
}

fn forge(relic: Relic) -> Mesh {
	let mut smith = Smith::default();
	smith.blade(relic);
	Mesh::new(PrimitiveTopology::TriangleList, default())
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, smith.points)
		.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, smith.colors)
		.with_computed_flat_normals()
}

#[derive(Component)]
pub(crate) struct HeldRelic(usize);

pub(crate) fn display(
	mut commands: Commands,
	users: Query<&FisticuffsUser>,
	roots: Query<
		(Entity, &ChildOf, Option<&Children>),
		(With<CharacterRoot>, With<player::PlayerVisual>),
	>,
	mut equipped: Query<(&HeldRelic, &mut Transform)>,
	meshes: Option<ResMut<Assets<Mesh>>>,
	materials: Option<ResMut<Assets<StandardMaterial>>>,
	mut cache: Local<Option<([Handle<Mesh>; 2], Handle<StandardMaterial>)>>,
) {
	let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
	for (root, parent, children) in &roots {
		let hands = users.get(parent.parent()).ok().and_then(|u| u.guard.hands);
		let mut present = [false; 2];
		for id in children.into_iter().flat_map(|c| c.iter()) {
			let Ok((slot, mut tf)) = equipped.get_mut(id) else { continue };
			if let Some(hands) = hands {
				*tf = hands[slot.0];
				present[slot.0] = true;
			} else {
				commands.entity(id).try_despawn();
			}
		}
		let Some(hands) = hands else { continue };
		let (models, paint) = cache.get_or_insert_with(|| {
			(
				PAIR.map(|r| meshes.add(forge(r))),
				materials.add(StandardMaterial { unlit: true, cull_mode: None, ..default() }),
			)
		});
		for i in 0..2 {
			if !present[i] {
				commands.spawn((
					Name::new(PAIR[i].name()),
					HeldRelic(i),
					Mesh3d(models[i].clone()),
					MeshMaterial3d(paint.clone()),
					hands[i],
					ChildOf(root),
				));
			}
		}
	}
}
