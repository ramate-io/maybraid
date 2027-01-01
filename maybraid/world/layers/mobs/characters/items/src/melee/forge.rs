//! Faceted, vertex-painted relics. A single mesh and draw per hand, shared
//! between users. Each section is (offset, height, half-width, half-depth).
use super::Relic;
use bevy::{prelude::*, render::render_resource::PrimitiveTopology};
const BASALT: Pigment = [0.014, 0.036, 0.065];
const VERMILION: Pigment = [1.32, 0.081, 0.012];
const OPAL: Pigment = [0.65, 2.4, 1.14];
const SLATE: Pigment = [0.12, 0.24, 0.34];
const SILVER: Pigment = [0.64, 0.85, 0.90];
const FLAX: Pigment = [1., 0.88, 0.59];
const COPPER: Pigment = [0.76, 0.202, 0.074];
const WINE: Pigment = [0.29, 0.026, 0.051];
const PLUM: Pigment = [0.19, 0.078, 0.23];
const JADE: Pigment = [0.34, 1.15, 0.75];
type Pigment = [f32; 3];
const INK: Pigment = [0.034, 0.022, 0.056];
const GOLD: Pigment = [1.12, 0.52, 0.135];
const BRASS: Pigment = [0.47, 0.183, 0.062];
const ICE: Pigment = [0.39, 1.45, 1.36];
const SEA: Pigment = [0.061, 0.315, 0.362];
const SUN: Pigment = [2.9, 1.22, 0.4];

enum Dial {
	Tide,
	Sun,
}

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

	// Diamond-section wire following an arbitrary path in the blade plane.
	fn rail(&mut self, path: &[(f32, f32)], r: f32, metal: Pigment) {
		let mut last: Option<[Vec3; 4]> = None;
		for (i, &(x, y)) in path.iter().enumerate() {
			let (ax, ay) = path[i.saturating_sub(1)];
			let (bx, by) = path[(i + 1).min(path.len() - 1)];
			// Taper to the exact path endpoints, including the tip of Lantern.
			let r = if i == 0 || i + 1 == path.len() { 0. } else { r };
			let side = Vec3::new(ay - by, bx - ax, 0.).normalize_or_zero() * r;
			let p = Vec3::new(x, y, 0.);
			let row = [p + side, p + Vec3::Z * r, p - side, p - Vec3::Z * r];
			if let Some(prev) = last {
				for j in 0..4 {
					let k = (j + 1) % 4;
					let light = if j == 0 || j == 3 { 1.0 } else { 0.59 };
					self.facet(prev[j], prev[k], row[k], metal, light);
					self.facet(prev[j], row[k], row[j], metal, light);
				}
			}
			last = Some(row);
		}
	}

	// Cut a tapered line on each face. Keep the raised ridge readable
	// as the player rolls a blade from its front to its back.
	fn inlay(&mut self, path: &[(f32, f32)], z: f32, width: f32, color: Pigment) {
		for face in [-z, z] {
			let start = self.points.len();
			self.rail(path, width, color);
			for p in &mut self.points[start..] {
				p[2] += face;
			}
		}
	}

	// Four groups of enamel graduations. Both faces share a solid rim.
	fn dial(&mut self, center: Vec2, r: f32, dial: Dial) {
		let (segments, core, enamel) = match dial {
			Dial::Tide => (8, OPAL, SEA),
			Dial::Sun => (16, SUN, VERMILION),
		};
		let point = |i: usize, radius: f32, z: f32| {
			let angle = std::f32::consts::TAU * i as f32 / segments as f32;
			let mut offset = Vec2::from_angle(angle);
			if matches!(dial, Dial::Tide) {
				// Stretch the tide gauge into a narrow vertical slit at its center.
				offset *=
					if radius <= 0.43 { Vec2::new(0.42, 1.42) } else { Vec2::new(0.85, 1.16) };
			}
			(center + offset * (radius * r)).extend(z)
		};
		for i in 0..segments {
			let j = (i + 1) % segments;
			let rim = if (i + 1) % (segments / 4) == 0 {
				enamel
			} else if i % 2 == 0 {
				GOLD
			} else {
				BRASS
			};
			for side in [-1., 1.] {
				let mut row = [point(i, 1., 0.), point(j, 1., 0.)];
				for (radius, depth, tone) in [
					(0.95, 0.056, BRASS),
					(0.77, 0.071, rim),
					(0.43, 0.066, BASALT),
					(0.33, 0.074, enamel),
					(0., 0.089, core),
				] {
					let next = [point(i, radius, side * depth), point(j, radius, side * depth)];
					self.facet(row[0], row[1], next[0], tone, 1.);
					self.facet(next[0], row[1], next[1], tone, 0.87);
					row = next;
				}
			}
		}
	}

	fn stone(&mut self, x: f32, y: f32, r: f32, rim: Pigment, gem: Pigment) {
		for (size, depth, color) in [(r, 0.067, rim), (r * 0.59, 0.086, gem)] {
			self.forge(
				&[
					[x, y - size * 1.31, 0., 0.043],
					[x, y, size, depth],
					[x, y + size * 1.31, 0., 0.043],
				],
				color,
				color,
			);
		}
	}

	fn grip(&mut self, wrap: Pigment, metal: Pigment) {
		self.forge(
			&[
				[0., -0.186, 0., 0.],
				[0., -0.148, 0.053, 0.047],
				[0., -0.108, 0.034, 0.032],
				[0., 0.092, 0.034, 0.032],
				[0., 0.13, 0.071, 0.046],
				[0., 0.172, 0.022, 0.018],
			],
			INK,
			wrap,
		);
		for y in [-0.149_f32, -0.095, -0.072, 0.064, 0.085, 0.118] {
			let w = if y.abs() > 0.1 { 0.063 } else { 0.041 };
			self.forge(
				&[
					[0., y - 0.009, w * 0.77, w * 0.71],
					[0., y, w, w * 0.9],
					[0., y + 0.011, w * 0.88, w * 0.74],
				],
				BRASS,
				metal,
			);
		}
	}

	fn blade(&mut self, relic: Relic) {
		let l = relic.profile().length;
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
			Relic::Bellwake => {
				self.grip(SEA, GOLD);
				self.forge(
					&[
						[0., -0.189, 0.008, 0.01],
						[0., -0.166, 0.091, 0.056],
						[0., -0.153, 0.092, 0.057],
						[0., -0.118, 0.035, 0.032],
					],
					BRASS,
					GOLD,
				);
				// Fluted iron widening into a crescent. Each flute runs
				// into one of the five rays of the crown.
				self.forge(
					&[
						[0., 0.105, 0.057, 0.02],
						[0., 0.17, 0.081, 0.03],
						[0., 0.59, 0.070, 0.032],
						[0., 0.69, 0.11, 0.04],
						[0., 0.75, 0.184, 0.038],
						[0., 0.78, 0.195, 0.036],
						[0., 0.87, 0.143, 0.028],
						[0., 0.926, 0.073, 0.018],
						[0., l, 0., 0.],
					],
					SLATE,
					SILVER,
				);
				for s in [-1., 1.] {
					self.forge(
						&[
							[s * 0.215, 0.633, 0., 0.],
							[s * 0.179, 0.72, 0.037, 0.018],
							[s * 0.153, 0.78, 0.047, 0.029],
							[s * 0.117, 0.86, 0.03, 0.014],
							[s * 0.101, 0.899, 0., 0.],
						],
						SEA,
						SILVER,
					);
					self.forge(
						&[
							[s * 0.052, 0.17, 0.004, 0.022],
							[s * 0.041, 0.57, 0.019, 0.036],
							[s * 0.052, 0.72, 0.025, 0.047],
							[s * 0.108, 0.855, 0.001, 0.018],
						],
						INK,
						ICE,
					);
				}
				self.forge(
					&[
						[0., 0.15, 0., 0.],
						[0., 0.30, 0.025, 0.055],
						[0., 0.71, 0.026, 0.065],
						[0., 0.93, 0., 0.021],
					],
					SEA,
					ICE,
				);
				// Bronze sounder with two horns following the bell.
				self.dial(Vec2::new(0., 0.769), 0.088, Dial::Tide);
				for side in [-1., 1.] {
					self.inlay(
						&[(side * 0.021, 0.85), (side * 0.055, 0.881), (side * 0.107, 0.895)],
						0.032,
						0.009,
						GOLD,
					);
					self.rail(
						&[
							(side * 0.042, 0.56),
							(side * 0.085, 0.489),
							(side * 0.096, 0.258),
							(side * 0.061, 0.19),
						],
						0.012,
						BRASS,
					);
					self.inlay(
						&[(side * 0.025, 0.30), (side * 0.052, 0.335), (side * 0.065, 0.467)],
						0.037,
						0.009,
						ICE,
					);
				}
				for y in [0.152, 0.19, 0.228] {
					self.inlay(
						&[(-0.063, y + 0.025), (0., y), (0.063, y + 0.025)],
						0.036,
						0.012,
						GOLD,
					);
				}
			}
			Relic::Skate => {
				self.grip(INK, ICE);
				self.forge(
					&[
						[0., 0.12, 0.04, 0.018],
						[0., 0.27, 0.091, 0.032],
						[0., 0.36, 0.065, 0.027],
						[0., 0.56, 0.064, 0.028],
						[0., 0.77, 0.045, 0.023],
						[0., 0.85, 0.071, 0.031],
						[0., 0.895, 0.082, 0.032],
						[0., 0.921, 0., 0.],
					],
					SEA,
					SLATE,
				);
				for side in [-1., 1.] {
					let y = if side > 0. { l } else { l - 0.09 };
					self.forge(
						&[
							[0., 0.75, 0., 0.],
							[side * 0.055, 0.855, 0.053, 0.032],
							[side * 0.092, 0.945, 0.049, 0.025],
							[side * 0.124, y - 0.065, 0.032, 0.019],
							[side * 0.165, y, 0., 0.],
						],
						ICE,
						SILVER,
					);
				}
				// A suspended tuning vane and a stepped bank of ceramic fins.
				self.forge(
					&[[0., 0.942, 0., 0.], [0., 0.987, 0.021, 0.014], [0., 1.076, 0., 0.]],
					GOLD,
					OPAL,
				);
				self.inlay(&[(0., 0.126), (0., 0.235), (0., 0.78), (0., 0.87)], 0.035, 0.012, ICE);
				for i in 0..3 {
					let y = 0.25 + i as f32 * 0.204;
					self.forge(
						&[
							[-0.04, y - 0.061, 0., 0.],
							[-0.092, y, 0.045, 0.018],
							[-0.072, y + 0.024, 0.021, 0.014],
							[-0.06, y + 0.133, 0., 0.],
						],
						SILVER,
						SEA,
					);
					self.inlay(
						&[
							(-0.105, y),
							(-0.047, y + 0.003),
							(-0.023, y + 0.033),
							(-0.023, y + 0.106),
						],
						0.031,
						0.012,
						GOLD,
					);
					self.inlay(
						&[(0.014, y + 0.017), (0.037, y + 0.042), (0.037, y + 0.163)],
						0.026,
						0.012,
						BASALT,
					);
				}
				self.dial(Vec2::new(0., 0.852), 0.063, Dial::Tide);
			}
			Relic::Kestrel => {
				self.grip(WINE, SUN);
				// Two turned wood bulbs and a light brass heel.
				self.forge(
					&[
						[0., -0.233, 0., 0.],
						[0., -0.202, 0.039, 0.034],
						[0., -0.179, 0.02, 0.02],
						[0., -0.143, 0.054, 0.051],
					],
					WINE,
					COPPER,
				);
				self.forge(
					&[
						[0., 0.118, 0.043, 0.024],
						[0., 0.24, 0.054, 0.024],
						[0.018, 0.47, 0.079, 0.032],
						[0.046, 0.656, 0.112, 0.035],
						[0.003, 0.758, 0.117, 0.027],
						[-0.073, 0.818, 0.116, 0.016],
						[-0.18, l, 0.022, 0.006],
					],
					COPPER,
					WINE,
				);
				// Swept cutting edge and clipped beak.
				self.forge(
					&[
						[0.043, 0.119, 0., 0.],
						[0.089, 0.47, 0.016, 0.015],
						[0.139, 0.656, 0.028, 0.02],
						[0.096, 0.759, 0.035, 0.018],
						[0.015, 0.817, 0.042, 0.011],
						[-0.17, l, 0.03, 0.005],
					],
					GOLD,
					FLAX,
				);
				for i in 0..5 {
					let y = 0.23 + i as f32 * 0.066;
					self.forge(
						&[
							[-0.04, y - 0.027, 0., 0.],
							[-0.074, y, 0.023, 0.01],
							[-0.04, y + 0.046, 0., 0.],
						],
						GOLD,
						BRASS,
					);
				}
				// Carved solar track bending back into the beak.
				let track = [
					(0., 0.123),
					(0., 0.225),
					(0.037, 0.53),
					(0.034, 0.668),
					(-0.014, 0.752),
					(-0.151, 0.824),
				];
				self.inlay(&track, 0.032, 0.027, BASALT);
				self.inlay(&track, 0.056, 0.009, SUN);
				for i in 0..3 {
					let y = 0.296 + i as f32 * 0.068;
					self.inlay(
						&[(-0.049, y - 0.03), (-0.025, y), (-0.024, y + 0.036)],
						0.037,
						0.01,
						VERMILION,
					);
				}
				self.dial(Vec2::new(0.024, 0.642), 0.089, Dial::Sun);
				// Sun rays around the hook, interrupted at the gold cutting edge.
				for i in [1, 2, 6, 7, 8, 9, 10, 11, 13, 14, 15] {
					let ray = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.);
					let mark = |r: f32| (Vec2::new(0.024, 0.642) + ray * r).into();
					self.inlay(
						&[mark(0.081), mark(0.092), mark(if i % 2 == 0 { 0.112 } else { 0.102 })],
						0.031,
						0.007,
						GOLD,
					);
				}
				self.rail(
					&[(-0.017, 0.11), (-0.103, 0.138), (-0.125, 0.19), (-0.117, 0.265)],
					0.014,
					GOLD,
				);
				self.rail(&[(0.022, 0.11), (0.091, 0.14), (0.11, 0.195)], 0.015, GOLD);
			}
			Relic::Regent => {
				self.grip(WINE, GOLD);
				self.forge(
					&[
						[0., 0.14, 0.06, 0.02],
						[0., 0.28, 0.057, 0.023],
						[0., 0.99, 0.038, 0.015],
						[0., l, 0., 0.],
					],
					SLATE,
					FLAX,
				);
				self.forge(
					&[
						[0., 0.19, 0.02, 0.028],
						[0., 0.37, 0.020, 0.044],
						[0., 0.9, 0.009, 0.033],
						[0., 1.04, 0., 0.012],
					],
					BRASS,
					GOLD,
				);
				// Knuckle bow and scrolling shell guard.
				self.rail(
					&[
						(0., -0.153),
						(-0.093, -0.123),
						(-0.124, -0.047),
						(-0.12, 0.063),
						(-0.075, 0.135),
					],
					0.013,
					GOLD,
				);
				for s in [-1., 1.] {
					self.rail(
						&[
							(s * 0.131, 0.086),
							(s * 0.155, 0.115),
							(s * 0.133, 0.145),
							(s * 0.076, 0.169),
							(0., 0.142),
						],
						0.022,
						BRASS,
					);
					self.stone(s * 0.092, 0.146, 0.039, GOLD, WINE);
				}
				self.dial(Vec2::new(0., 0.151), 0.079, Dial::Sun);
				// Twin detached blades form a slotted outer sleeve.
				for s in [-1., 1.] {
					self.forge(
						&[
							[s * 0.077, 0.219, 0., 0.],
							[s * 0.09, 0.318, 0.014, 0.011],
							[s * 0.084, 0.43, 0.013, 0.01],
							[s * 0.05, 0.59, 0., 0.],
						],
						BRASS,
						FLAX,
					);
					self.inlay(
						&[(s * 0.034, 0.222), (s * 0.04, 0.28), (s * 0.032, 0.344)],
						0.021,
						0.008,
						VERMILION,
					);
				}
				self.inlay(
					&[(0., 0.203), (0., 0.318), (0., 0.845), (0., 1.04)],
					0.042,
					0.013,
					VERMILION,
				);
				self.inlay(&[(0., 0.256), (0., 0.379), (0., 0.82)], 0.056, 0.005, SUN);
				self.stone(0., 0.89, 0.021, BRASS, SUN);
			}
			Relic::Lantern => {
				self.grip(INK, JADE);
				// Two openwork borders. The gaps between ribs are real
				// holes so the moving background reads through the blade.
				let leaf = [
					[0., 0.12, 0.027, 0.018],
					[0., 0.23, 0.065, 0.027],
					[0., 0.37, 0.051, 0.025],
					[0., 0.505, 0.081, 0.032],
					[0., 0.63, 0.128, 0.041],
					[0., 0.73, 0.136, 0.039],
					[0., 0.835, 0.096, 0.032],
					[0., 0.948, 0.036, 0.019],
					[0., l, 0., 0.],
				];
				// Split the leaf around a seed held in the open center.
				self.forge(&leaf[..4], INK, PLUM);
				self.forge(&leaf[6..], INK, PLUM);
				self.forge(
					&[
						[0., 0.55, 0., 0.],
						[0., 0.647, 0.039, 0.029],
						[0., 0.694, 0.031, 0.03],
						[0., 0.79, 0., 0.],
					],
					SEA,
					OPAL,
				);
				for s in [-1., 1.] {
					self.forge(
						&[
							[s * 0.04, 0.505, 0.041, 0.024],
							[s * 0.10, 0.63, 0.032, 0.034],
							[s * 0.105, 0.73, 0.035, 0.031],
							[s * 0.048, 0.835, 0.048, 0.024],
						],
						INK,
						PLUM,
					);
					self.inlay(
						&[
							(0., 0.439),
							(s * 0.035, 0.52),
							(s * 0.08, 0.635),
							(s * 0.081, 0.728),
							(s * 0.031, 0.819),
							(0., 0.89),
						],
						0.034,
						0.011,
						GOLD,
					);
					let mut rim = Vec::new();
					let mut ribs = Vec::new();
					for &[_, y, w, _] in &leaf[1..] {
						let out = s * (w + 0.056 * ((l - y) * 7_f32).min(1.));
						rim.push((out, y));
					}
					for (i, edge) in rim.windows(2).enumerate() {
						let (x, y) = edge[0];
						let (nx, ny) = edge[1];
						let inner = s * (leaf[i + 1][2] + leaf[i + 2][2]) * 0.5;
						ribs.push((x, y));
						ribs.push((inner, (y + ny) * 0.5));
						if i + 2 == rim.len() {
							ribs.push((nx, ny));
						}
					}
					self.rail(&rim, 0.012, JADE);
					self.rail(&ribs, 0.009, GOLD);
				}
				self.forge(
					&[[0., 0.13, 0., 0.], [0., 0.35, 0.015, 0.044], [0., 0.525, 0., 0.]],
					SEA,
					JADE,
				);
				self.stone(0., 0.404, 0.036, GOLD, OPAL);
				self.forge(
					&[[0., -0.272, 0., 0.], [0., -0.218, 0.019, 0.011], [0., -0.186, 0., 0.]],
					JADE,
					OPAL,
				);
				self.rail(
					&[
						(-0.01, -0.15),
						(-0.054, -0.207),
						(0., -0.31),
						(0.054, -0.207),
						(0.01, -0.15),
					],
					0.012,
					BRASS,
				);
			}
			Relic::Thorn => {
				self.grip(PLUM, JADE);
				// A tapering twisted square bar, with one bright seam.
				let ring = |t: f32| -> [Vec3; 4] {
					std::array::from_fn(|j| {
						let angle = (t * 3.2 + j as f32 * 0.5) * std::f32::consts::PI;
						let r = 0.058 * (1. - t).powf(0.70);
						Vec3::new(angle.sin() * r, 0.122 + t * (l - 0.122), angle.cos() * r)
					})
				};
				for i in 0..36 {
					let a = ring(i as f32 / 36.);
					let b = ring((i + 1) as f32 / 36.);
					for j in 0..4 {
						let k = (j + 1) % 4;
						let color = [PLUM, SLATE, INK, JADE][j];
						self.facet(a[j], a[k], b[k], color, 0.75);
						self.facet(a[j], b[k], b[j], color, 1.);
					}
				}
				self.rail(
					&[(-0.156, 0.165), (-0.085, 0.115), (0.085, 0.115), (0.156, 0.065)],
					0.017,
					GOLD,
				);
				// Split calyx encircling the twist, shedding two bright seeds.
				for side in [-1., 1.] {
					self.rail(
						&[
							(side * 0.031, 0.115),
							(side * 0.092, 0.215),
							(side * 0.11, 0.278),
							(side * 0.079, 0.367),
							(side * 0.076, 0.45),
						],
						0.013,
						JADE,
					);
					self.forge(
						&[
							[side * 0.084, 0.316, 0., 0.],
							[side * 0.093, 0.402, 0.022, 0.016],
							[side * 0.065, 0.54, 0., 0.],
						],
						PLUM,
						GOLD,
					);
					self.forge(
						&[
							[side * 0.062, 0.58, 0., 0.],
							[side * 0.068, 0.62, 0.014, 0.011],
							[side * 0.048, 0.693, 0., 0.],
						],
						GOLD,
						OPAL,
					);
				}
				self.stone(0., 0.134, 0.061, GOLD, OPAL);
			}
		}
	}
}
impl Relic {
	pub fn mesh(self) -> Mesh {
		let mut smith = Smith::default();
		smith.blade(self);
		Mesh::new(PrimitiveTopology::TriangleList, default())
			.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, smith.points)
			.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, smith.colors)
			.with_computed_flat_normals()
	}
}
