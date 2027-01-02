//! The saffron exchange. Porticoes open onto a through market. At the
//! cross streets the roof breaks for daylight and a view of the cupolas.

use super::*;
pub(super) mod crown;
mod houses;
mod trade;
pub use houses::{ExchangePlan, ShopFloor};
use houses::{Front, House, RISE};
use trade::*;

const LIME: u32 = 0xe6cea7;
const SUN: u32 = 0xd99b47;
const INK: u32 = 0x172336;
const JADE: u32 = 0x286865;
const INDIGO: u32 = 0x384568;
const MADDER: u32 = 0xa33b34;
const DYES: [u32; 6] = [MADDER, INDIGO, SUN, JADE, 0x922957, 0xbe6633];
const PLASTERS: [u32; 6] = [LIME, 0xe39e67, 0xf0c790, 0xe5a64f, 0xe38464, 0xf7d5a6];

/// Select the trade road independently of the merchant register.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExchangePaving {
	Flagstone,
	Inlaid,
}
/// Causeway silhouette, independent of the road surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExchangeGate {
	/// Glazed cone over the stone drum.
	#[default]
	Cone,
	/// Open bronze disk over the same drum.
	Round,
	Gallery,
}

impl Quarter {
	pub fn exchange(seed: u32, paving: ExchangePaving) -> Self {
		Self::exchange_with_gate(seed, paving, ExchangeGate::default())
	}

	pub fn exchange_with_gate(seed: u32, paving: ExchangePaving, gate: ExchangeGate) -> Self {
		let mut q = Self::default();
		build(&mut q, seed, paving, gate);
		q
	}
}

// The bridge decks, approaches and houses share the same landing positions.
const INNER_ROW: [f32; 8] = [-30.8, -22.5, -13.9, -3.99, 3.99, 13.9, 22.5, 30.8];

fn build(q: &mut Quarter, seed: u32, paving: ExchangePaving, gate: ExchangeGate) {
	let hash = SeededHash::new(seed);
	q.public_walk = Some([vec3(1.45, 0., 30.), vec3(1.45, 0., -26.)]);
	let mut plan = ExchangePlan { houses: Vec::with_capacity(39) };
	let paving = match paving {
		ExchangePaving::Flagstone => Finish::MarketFlags.tint(0xcfac80),
		ExchangePaving::Inlaid => Finish::Pavers.tint(0xcaa680),
	};
	ramparts(q, hash, gate);
	q.block(vec3(0., -2., 0.), vec3(46., 4., 78.), paving);
	for s in [-1., 1.] {
		q.block(vec3(32. * s, -2., 0.), vec3(18., 4., 66.), stone(0xae8361));
	}
	// Vary the roof crossings and transverse aisles while preserving
	// the two forecourts, straight trade axis and six vault bays.
	let crossings = if hash.unit(5) < 0.5 { [1, 7] } else { [1, 6] };
	// Opposite courts draw traffic through both halves of the bazaar.
	let court_side = usize::from(hash.unit(984) < 0.5);
	// A pair of stair flights in each bridge house connects roof and street.
	// Outer rows follow a broken building line, leaving shortcuts to both
	// cross streets. Orient their open fronts towards the exchange.
	for (side, s) in [-1., 1.].into_iter().enumerate() {
		// A court can sit midway between the two vault exits. Both
		// exits then lead through a shop to the rear lane.
		let court = if hash.unit(985 + side as u32) < 0.36 {
			3
		} else if side == court_side {
			2
		} else {
			4
		};
		let rear = if hash.unit(987 + side as u32) < 0.5 { side } else { 4 + side };
		let drift = hash.unit(989 + side as u32) * 1.5 - 0.75;
		let shortcut = if hash.unit(982 + side as u32) < 0.5 { 2 } else { 5 };
		for (row, (x, count)) in [(11.65, 8), (22.82, 7), (34.15, 6)].into_iter().enumerate() {
			for i in 0..count {
				let lot = (side * 100 + row * 20 + i) as u32;
				let h = SeededHash::new(seed.wrapping_add(7717 * (lot + 1)));
				// Reserve two cross streets at ±9 m, room to turn at the
				// wall stairs, and a gap on axis with each orchard gate.
				let z = match row {
					0 => INNER_ROW[i],
					1 => (i as f32 - 3.) * 9.,
					_ => (i as f32 - 2.5) * 9. + if i < 3 { -0.98 } else { 0.98 },
				};
				let front = match (row, i) {
					(1, j) if j == court => Front::Yard,
					(1, 2 | 4) => Front::Passage,
					(0, j) if j == shortcut => Front::Passage,
					(2, j) if j == rear => Front::Passage,
					_ => Front::Shop,
				};
				// Follow a bend in the trade road. Fix the landings on
				// the two crossings and let each outer lane turn independently.
				let bridge = row == 0 && crossings.contains(&i);
				let bend = z * 0.155 + 4. * hash.unit(90 + side as u32);
				let (setback, turn, z) = match row {
					0 if bridge || i == 0 => (0., 0., z),
					0 => (0.09 + h.unit(17) * 0.19, 0.05 * (h.unit(12) - 0.5), z),
					1 => (0.27 * bend.sin(), s * 0.085 * bend.cos(), z + 0.17 * bend.sin()),
					_ => (0.29 * bend.sin() + drift, s * 0.09 * bend.cos(), z),
				};
				if matches!((side, row, i), (0, 1, 1) | (1, 2, 4) | (0, 2, 5)) {
					tower(q, vec3(s * (x + setback), 0., z), 3.18, 16. + h.unit(8) * 4.);
					continue;
				}
				// An occasional rear plot opens into a grower's court.
				if row == 2 && i == 2 + side && hash.unit(917 + side as u32) > 0.42 {
					q.section(vec3(s * (x + setback), 0., z), -s * FRAC_PI_2 + turn, |q| {
						if !q.views.iter().any(|v| v.name == "saffron-garden") {
							q.view(
								"saffron-garden",
								vec3(0., 1.62, 4.62),
								vec3(0., 1.59, 0.),
								1.29,
							);
						}
						for bank in [-1., 1.] {
							q.batter(
								vec3(bank * 2.33, 0.31, 0.),
								vec3(1.6, 0.62, 5.8),
								0.94,
								ashlar(0xc0966e),
							);
							q.block(
								vec3(bank * 2.33, 0.65, 0.),
								vec3(1.56, 0.09, 5.7),
								tessera(JADE),
							);
							for j in [-1., 1.] {
								q.trees.push(q.point(vec3(bank * 2.33, 0.69, j * 1.72)));
							}
						}
						q.arc_sail(
							vec3(-2.33, 4.8, 0.),
							vec3(2.33, 4.8, 0.),
							2.61,
							0.81,
							linen(MADDER),
						);
					});
					continue;
				}
				let width = if row == 0 {
					7.2 + 0.22 * h.unit(11)
				} else {
					7.4 + 0.52 * h.unit(11) - turn.abs() * 2.3
				};
				let high = if row == 0 { 1 } else { (3. * h.unit(5) + 0.37) as usize };
				q.section(vec3((x + setback) * s, 0., z), -s * FRAC_PI_2 + turn, |q| {
					let house = House {
						at: q.origin,
						yaw: -s * FRAC_PI_2 + turn,
						width,
						levels: if front == Front::Yard { 1 } else { high as u8 + 1 },
						front,
						trade: if front == Front::Yard {
							1 + side as u8
						} else {
							(h.unit(605) * 99.) as u8
						},
						bridge,
					};
					if front == Front::Yard {
						yard(q, house.trade);
						let name = if side == 0 { "potters-yard" } else { "dyers-yard" };
						q.view(name, vec3(0.24, 1.67, 5.34), vec3(-0.26, 1.98, -0.5), 1.08);
						if side == 0 {
							q.view("cross-street", vec3(0., 1.64, 5.6), vec3(0., 2.42, 18.), 1.08);
						}
					} else {
						merchant_house(q, h, house);
						if row == 1
							&& front == Front::Passage
							&& side == 0 && !q.views.iter().any(|v| v.name == "through-shop")
						{
							q.view(
								"through-shop",
								vec3(-0.93, 1.63, 3.28),
								vec3(0.08, 1.52, -2.2),
								1.19,
							);
						}
					}
					if row == 0 && i == 3 && side == 0 {
						q.view("saffron-shop", vec3(-0.25, 1.59, 3.29), vec3(1., 1.27, -1.), 1.21);
						q.view(
							"saffron-home",
							vec3(-0.89, RISE + 1.56, 2.78),
							vec3(1., RISE + 1.14, -1.),
							1.22,
						);
						q.view(
							"saffron-stair",
							vec3(0.18, 1.45, 2.78),
							vec3(-2.45, 2.14, -0.77),
							1.19,
						);
					}
					if house.levels > 1
						&& house.layout(1) == 3
						&& !q.views.iter().any(|v| v.name == "saffron-tea")
					{
						q.view(
							"saffron-tea",
							vec3(-0.98, RISE + 1.49, 2.18),
							vec3(1., RISE + 1.01, -1.59),
							1.26,
						);
					}
					if house.levels > 1
						&& house.layout(1) >= 4
						&& !q.views.iter().any(|v| v.name == "saffron-loft")
					{
						q.view(
							"saffron-loft",
							vec3(-1.03, RISE + 1.62, 2.95),
							vec3(1.3, RISE + 1.46, -0.82),
							1.4,
						);
					}
					plan.houses.push(house);
				});
			}
		}
	}
	// The vaulted spine stops short of a sunlit forecourt on each end.
	for i in 0..6 {
		let z = 10. - 5. * i as f32;
		vault(q, z, i);
		for (side, s) in [-1., 1.].into_iter().enumerate() {
			// The two gaps lead to the courts. Repeat the color of the
			// awning in the pavement and over the mouth of each lane.
			if i == 0 || i == 4 {
				let to_yard =
					hash.unit(985 + side as u32) >= 0.36 && (i == 4) == (side == court_side);
				let dye = if to_yard { [INDIGO, MADDER][side] } else { JADE };
				let lane = z.signum() * 9.;
				for edge in [-1., 1.] {
					q.block(
						vec3(10.61 * s, 0.012, lane + edge * 0.57),
						vec3(13.16, 0.024, 0.12),
						tessera(dye),
					);
				}
				let tie = vec3(12.84 * s, 4.36, lane);
				q.beam(tie - Vec3::Z * 1.6, tie + Vec3::Z * 1.6, 0.15, CEDAR);
				pendant(q, vec3(tie.x, 3.23, lane), tie.y, 0.84);
				q.arc_sail(
					vec3(7.72 * s, 6.67, lane - 1.44),
					vec3(7.72 * s, 6.67, lane + 1.44),
					2.64,
					1.45,
					linen(dye),
				);
				continue;
			}
			let h = SeededHash::new(seed.wrapping_add(313 * (i + 1) + side as u32));
			q.section(vec3(4.48 * s, 0., z), -s * FRAC_PI_2, |q| {
				stall(q, h, i as usize + side * 2 + (hash.unit(411) * 6.) as usize)
			});
		}
	}
	for s in [-1., 1.] {
		for i in 0..3 {
			let h = SeededHash::new(seed.wrapping_add(719 * (i + 1) + (s > 0.) as u32));
			q.section(
				vec3(s * (4.1 + h.unit(3) * 0.54), 0., 16.7 + 5.1 * i as f32),
				-s * FRAC_PI_2 + (h.unit(19) - 0.5) * 0.1,
				|q| stall(q, h, (i + 1) as usize + usize::from(s > 0.)),
			);
		}
	}
	for s in [-1., 1.] {
		gate_pier(q, s);
		let end = vec3(s * 4.78, 1.9, -17.5);
		q.cylinder(end, 0.32, 3.8, stone(LIME));
		q.block(end + Vec3::Y * 1.72, vec3(0.92, 0.5, 0.92), tile(JADE));
	}
	// Hang the same guild seal on the gate and over the fountain.
	let phase = TAU * hash.unit(36);
	q.group(Detail::Structure, |q| scales(q, vec3(0., 10.14, 12.49), 1.83, phase));
	q.group(Detail::Structure, |q| {
		scales(q, vec3(0., 3.49, -24.), 0.87, phase);
	});
	// Upper galleries span the alleys. Leave the central sightline open.
	for k in crossings {
		let z = INNER_ROW[k];
		crossing(q, z);
	}
	tower(q, vec3(0., 0., -32.5), 4.20, 15. + hash.unit(9) * 2.);
	// The terminal court is an oasis visible along the entire axis.
	q.cylinder(vec3(0., 0.34, -24.), 2.18, 0.68, stone(0xb68a64));
	q.cylinder(vec3(0., 0.69, -24.), 2.29, 0.15, tile(JADE));
	q.cylinder(vec3(0., 0.79, -24.), 2.02, 0.08, Finish::Pool.tint(0x398883));
	q.cone(vec3(0., 1.61, -24.), 0.43, 0.14, 1.74, stone(LIME));
	q.cone(vec3(0., 2.26, -24.), 0.14, 1.01, 0.47, tile(JADE));
	q.ball(vec3(0., 2.57, -24.), Vec3::splat(0.24), SUN);
	// Crown the covered market itself. Roof lanterns light the inner stalls.
	for (i, z) in [7.5, -7.5].into_iter().enumerate() {
		let at = vec3(0., 9., z);
		q.cylinder(at, 2.84, 1.8, LIME);
		dome(q, at + Vec3::Y * 0.85, 3.14, if i == 0 { JADE } else { INDIGO });
	}
	// Palms stand in the outer forecourts, clear of the sails and stairs.
	for side in [-1., 1.] {
		for end in [-1., 1.] {
			let p = vec3(side * 31., 0., end * 30.6);
			q.cone(p + Vec3::Y * 0.4, 0.52, 0.68, 0.8, tile(0x993e28));
			q.trees.push(q.point(p + Vec3::Y * 0.79));
		}
	}
	// Dye banners above the open lane. Keep the middle open to frame
	// the scales from street level.
	for (sign, z) in [(-1., 19.98), (1., if crossings[1] == 6 { 27.5 } else { 24.8 })] {
		let a = vec3(-7.46, 8.94, z);
		let b = vec3(7.46, 8.94, z - 0.34);
		q.arc_sail(a, b, 2.16, 1.39, cloth(if sign < 0. { JADE } else { MADDER }));
		for lip in [a, b] {
			let socket = lip + Vec3::X * lip.x.signum() * 1.36;
			q.beam(lip, socket, 0.092, GOLD);
			q.beam(socket, socket - Vec3::Y * 1.15, 0.113, CEDAR);
			q.beam(lip - Vec3::Z * 1.08, lip + Vec3::Z * 1.08, 0.065, DARK);
		}
	}
	q.view("saffron-plan", vec3(0., 141., 0.1), Vec3::ZERO, 0.82);
	q.exchange = Some(Box::new(plan));
	q.view("saffron-gate", vec3(0.17, 2.11, 22.2), vec3(0., 6.7, 12.4), 1.22);
	q.view("saffron-wares", vec3(0.47, 1.54, 27.8), vec3(-3.7, 1.51, 26.5), 1.09);
	q.view("saffron-court", vec3(1.82, 1.88, -18.5), vec3(-0.34, 4.52, -25.), 1.32);
	q.view("saffron-roof", vec3(-6.73, 9.53, INNER_ROW[crossings[1]]), vec3(1., 8., 3.), 1.24);
	q.view("north-passage", vec3(0.89, 1.68, -43.4), vec3(-0.50, 3.32, -31.6), 1.18);
	q.view("stair-lane", vec3(9.26, 1.66, 36.39), vec3(16.94, 3.25, 36.86), 1.11);
	q.view("watch-roof", vec3(-13.9, 15.7, 48.1), vec3(-3.4, 8.65, 38.95), 0.89);
	q.view("causeway", vec3(-6.5, 4.4, 55.6), vec3(0., 4.76, 39.), 1.01);
	q.view("customs", vec3(1.13, 1.75, 49.4), vec3(-0.63, 4.57, 39.), 1.28);
	q.view("rampart", vec3(9., 5.98, 39.), vec3(24., 4.36, 37.), 1.17);
	q.view("town", vec3(35., 39., 76.), vec3(0., 5.2, -1.), 0.80);
	q.view("lane", vec3(1.55, 1.75, 29.), vec3(-0.5, 3.2, 12.), 0.98);
	q.view("bazaar", vec3(-1.5, 1.72, 11.6), vec3(1.3, 2.7, -1.5), 1.08);
}

fn dome(q: &mut Quarter, base: Vec3, r: f32, color: u32) {
	q.cylinder(base, r * 1.05, 0.22, GOLD);
	q.cylinder(base + Vec3::Y * r * 0.08, r, r * 0.16, tessera(color));
	for k in 0..8 {
		let a = k as f32 * PI / 16.;
		let b = a + PI / 16.;
		q.cone(
			base + Vec3::Y * r * (0.16 + 0.56 * (a.sin() + b.sin())),
			r * a.cos(),
			(r * b.cos()).max(0.025),
			r * 1.12 * (b.sin() - a.sin()),
			tessera(color),
		);
	}
	q.instance(Form::Arcade(Arcade::Ribs), base, Vec3::splat(r), Quat::IDENTITY, brass(0xab7743));
	let top = base + Vec3::Y * r * 1.25;
	q.cone(top + Vec3::Y * 0.48, 0.36, 0.04, 1.24, GOLD);
	q.batter(top + Vec3::Y * 1.02, vec3(0.17, 0.65, 0.17), 0.14, GOLD);
}

// The weigh house seal is a sheaf of suspended assay weights.
// A ragged lower edge distinguishes each guild's row of teeth.
fn scales(q: &mut Quarter, p: Vec3, r: f32, phase: f32) {
	let metal = brass(0xbd813d);
	// An inverted arc collects the suspended teeth. Seat both ends in
	// the ceramic shoulders instead of leaving the seal above the roof.
	let point = |x, y| p + vec3(x, y, 0.) * r;
	q.arc(point(0., 0.45), vec3(1.12, 1.73, 0.24) * r, Quat::from_rotation_z(PI), 170, 82, DARK);
	q.arc(
		point(0., 0.45) + Vec3::Z * r * 0.132,
		vec3(1.09, 1.69, 0.043) * r,
		Quat::from_rotation_z(PI),
		170,
		95,
		GOLD,
	);
	for s in [-1., 1.] {
		q.beam(point(s * 0.996, 0.31), point(s * 0.996, 1.12), 0.18 * r, DARK);
		q.beam(point(s * 1.26, 1.0), point(s * 0.67, 1.51), 0.112 * r, GOLD);
		q.beam(point(s * 0.67, 1.51), point(s * 0.37, 1.26), 0.074 * r, metal);
	}
	q.beam(point(-1.26, 1.07), point(1.26, 1.07), r * 0.16, metal);
	q.beam(point(-0.86, 0.81), point(0.86, 0.81), r * 0.04, GOLD);
	for j in -3..=3 {
		let x = j as f32 * 0.217;
		let y = 0.118 * (phase + j as f32).sin() + x.abs() - 0.55;
		q.beam(point(x, 1.07), point(x, y), r * 0.022, GOLD);
		q.instance(
			Form::Batter(40),
			point(x, y),
			vec3(0.151, 0.59, 0.151) * r,
			Quat::from_rotation_y(0.55),
			if j == 0 { glow(0xf5a547) } else { glaze(if j % 2 == 0 { JADE } else { 0xb05c37 }) },
		);
		q.batter(point(x, y - 0.27), vec3(0.178, 0.12, 0.178) * r, 0.84, GOLD);
	}
}

// The north lantern stands on the trade axis. Spring its base across
// the road, keeping a clear route from the causeway to the fountain.
fn lantern_passage(q: &mut Quarter) {
	let spring = Vec3::Y * 2.62;
	for side in [-1., 1.] {
		let foot = Vec3::X * side * 3.48;
		q.batter(foot + Vec3::Y * 2.89, vec3(2.56, 5.78, 6.72), 0.81, ashlar(0xb5845b));
		q.block(foot + Vec3::Y * 2.59, vec3(2.55, 0.21, 6.88), stone(0xd8ae79));
		q.arc(
			spring + Vec3::Z * side * 3.39,
			vec3(3.14, 2.82, 0.33),
			Quat::IDENTITY,
			180,
			75,
			tessera(0x235457),
		);
		q.arc(
			spring + Vec3::Z * side * 3.56,
			vec3(2.40, 2.13, 0.075),
			Quat::IDENTITY,
			180,
			97,
			GOLD,
		);
	}
	q.arc(spring, vec3(4.34, 3.76, 6.56), Quat::IDENTITY, 180, 55, stone(0xd8ae79));
	q.cylinder(Vec3::Y * 5.74, 4.43, 0.48, stone(0xbf865a));
}

fn tower(q: &mut Quarter, center: Vec3, r: f32, h: f32) {
	// Keep the slender colonnade with its dome even at skyline distance.
	q.group(Detail::Structure, |q| {
		q.section(center, 0., |q| {
			let (start, foot) = if r > 4. {
				lantern_passage(q);
				(5.96, r * 0.99)
			} else {
				(0., r * 1.24)
			};
			q.cone(Vec3::Y * (h - 6. + start) * 0.5, foot, r * 0.79, h - 6. - start, 0xe69f60);
			q.cylinder(Vec3::Y * (h - 3.), r * 0.83, 6., 0xf3bf74);
			for y in [h - 6., h - 0.4, h + 2.6] {
				q.cone(Vec3::Y * (y - 0.3), r * 0.79, r * 1.09, 0.7, tile(JADE));
				q.torus(Vec3::Y * y, r * 1.08, 0.13, Quat::IDENTITY, GOLD);
				q.cylinder(Vec3::Y * (y + 0.16), r * 1.08, 0.30, LIME);
			}
			for i in 0..12 {
				q.section(Vec3::ZERO, i as f32 * TAU / 12., |q| {
					q.block(vec3(0., h - 3.3, r * 0.83), vec3(0.62, 3.4, 0.14), INK);
					q.ball(vec3(0., h - 1.65, r * 0.83), vec3(0.31, 0.46, 0.12), INK);
					q.cylinder(vec3(0., h + 1.18, r * 0.84), 0.16, 2.5, LIME);
					q.beam(
						vec3(0., start + 0.1, foot),
						vec3(0., h - 6.2, r * 0.79),
						0.25,
						stone(0xf0bf84),
					);
				});
			}
			dome(q, Vec3::Y * (h + 3.), r, JADE);
			if r > 4. {
				scales(q, Vec3::Y * (h + 3. + 1.99 * r), r * 0.86, h);
			} else {
				q.torus(Vec3::Y * (h + 3.47), r * 1.05, 0.069, Quat::IDENTITY, GOLD);
			}
		});
	});
}

// A shared working court takes a merchant address. Clear the center
// from street to street, with a shaded bench and a cistern.
fn yard(q: &mut Quarter, trade: u8) {
	let dye = if trade == 1 { INDIGO } else { MADDER };
	for side in [-1., 1.] {
		let x = side * 3.02;
		for z in [-3.42, 3.42] {
			let p = vec3(x, 0., z);
			q.batter(p + Vec3::Y * 0.48, vec3(0.56, 0.96, 0.56), 0.74, ashlar(0xac704a));
			q.cylinder(p + Vec3::Y * 2.91, 0.14, 4.03, CEDAR);
			q.cylinder(p + Vec3::Y * 4.43, 0.22, 0.21, brass(SUN));
		}
		q.beam(vec3(x, 4.61, -3.56), vec3(x, 4.61, 3.56), 0.17, CEDAR);
		q.arc_sail(
			vec3(-3.02, 4.62, side * 1.82),
			vec3(3.02, 4.62, side * 1.82),
			3.11,
			1.17,
			linen(dye),
		);
	}
	// A transverse arm carries the lamp between the two sails.
	q.beam(vec3(3.02, 4.6, 0.), vec3(1.36, 4.6, 0.), 0.115, CEDAR);
	q.beam(vec3(3.02, 4.6, 1.2), vec3(1.49, 4.6, 0.), 0.086, GOLD);
	if trade == 2 {
		// Hang the newly dyed lengths above the wash basin.
		q.beam(vec3(-2.71, 3.44, -3.42), vec3(-2.71, 3.44, 3.42), 0.085, brass(SUN));
		for z in [-3.42, 3.42] {
			q.beam(vec3(-3.02, 3.44, z), vec3(-2.71, 3.44, z), 0.11, CEDAR);
		}
		for (j, color) in [JADE, INDIGO, MADDER, SUN].into_iter().enumerate() {
			let z = j as f32 * 0.87 - 1.31;
			let drop = 1.55 + 0.24 * j as f32;
			q.block(vec3(-2.71, 3.44 - drop * 0.5, z), vec3(0.06, drop, 0.78), linen(color));
			q.block(vec3(-2.71, 3.49 - drop, z), vec3(0.07, 0.055, 0.78), linen(LIME));
		}
	}
	q.batter(vec3(-2.59, 0.33, 0.), vec3(1.39, 0.66, 4.31), 0.9, ashlar(0xca9464));
	q.block(vec3(-2.59, 0.69, 0.), vec3(1.41, 0.13, 4.36), tessera(JADE));
	q.block(vec3(-2.59, 0.76, 0.), vec3(1.14, 0.03, 4.08), Finish::Pool.tint(0x357477));
	// Dry the fired pots on a slatted shelf over the cooling trough.
	if trade == 1 {
		for x in [-2.86, -2.52, -2.18] {
			q.block(vec3(x, 0.79, 0.), vec3(0.24, 0.06, 4.38), CEDAR);
		}
	}
}

fn merchant_house(q: &mut Quarter, h: SeededHash, house: House) {
	let House { width, levels, bridge, .. } = house;
	let high = levels as usize - 1;
	let plaster = PLASTERS[(h.unit(3) * 5.99) as usize];
	let dye = DYES[(h.unit(13) * 5.99) as usize];
	let rim = width * 0.5;
	let oak = CEDAR;
	let top = (high + 1) as f32 * RISE;
	// A genuinely open lower shop, flanked by a narrow service passage.
	// Deep shutters and contrasting whitewash carry around the rear
	// elevation, where the cross streets meet the loading entrances.
	let passage = house.front == Front::Passage;
	if passage {
		// Open the rear wall under a continuous bearing for the floors above.
		for (lo, hi) in [(-rim, -1.42), (0.54, rim)] {
			q.block(vec3((lo + hi) * 0.5, 1.4, -3.70), vec3(hi - lo, 2.8, 0.38), plaster);
		}
		q.block(vec3(0., (top + 2.8) * 0.5, -3.70), vec3(width, top - 2.8, 0.38), plaster);
		q.block(vec3(-0.44, 2.79, -3.70), vec3(2.56, 0.23, 0.76), tile(JADE));
	} else {
		q.block(vec3(0., top * 0.5, -3.70), vec3(width, top, 0.38), plaster);
	}
	for j in 0..=high {
		let y = j as f32 * RISE;
		q.block(vec3(0., y + 3.80, -3.97), vec3(width, 0.23, 0.42), oak);
		if passage && j == 0 {
			continue;
		}
		q.instance(
			Form::Arcade(Arcade::Rear),
			vec3(0., y + 1.94, -4.),
			vec3(width, 2.14, 0.28),
			Quat::IDENTITY,
			wood(dye),
		);
	}
	for s in [-1., 1.] {
		q.block(vec3(s * (rim - 0.15), top * 0.5, 0.), vec3(0.3, top, 7.4), plaster);
		q.block(vec3(s * (rim - 0.70), 1.93, 3.60), vec3(1.3, 3.86, 0.48), plaster);
		q.cylinder(vec3(s * (rim - 1.55), 1.97, 3.82), 0.22, 3.94, stone(0xf5d7a9));
		q.block(vec3(s * (rim - 1.55), 3.55, 3.82), vec3(0.68, 0.34, 0.68), oak);
	}
	for j in 1..=high + 1 {
		let y = j as f32 * RISE;
		house.deck(q, j as u8);
		if j > high {
			break;
		}
		// Each finish spans all three bays. The wall profile leaves actual
		// openings and the shuttles and bronze frames sit in the reveal.
		for (kit, cy, z, height, depth, c) in [
			(Arcade::Wall, 1.855, 3.60, 3.71, 0.46, plaster),
			(Arcade::Shutters, 1.95, 3.916, 2.13, 0.16, wood(dye)),
			(Arcade::Frame, 1.95, 3.98, 2.21, 0.19, GOLD),
		] {
			q.instance(
				Form::Arcade(kit),
				vec3(0., y + cy, z),
				vec3(width, height, depth),
				Quat::IDENTITY,
				c,
			);
		}
		if j == 1 || h.unit(83) > 0.56 {
			q.block(vec3(0., y, 4.29), vec3(width - 0.24, 0.22, 1.35), oak);
			q.instance(
				Form::Arcade(Arcade::Rail),
				vec3(0., y + 0.54, 4.83),
				vec3(width - 0.24, 1., 0.18),
				Quat::IDENTITY,
				DARK,
			);
			q.block(vec3(0., y + 1.06, 4.83), vec3(width - 0.23, 0.066, 0.156), GOLD);
			if h.unit(233) > 0.4 {
				q.block(vec3(0., y + 0.43, 4.96), vec3(1.68, 1.29, 0.05), cloth(dye));
			}
		}
	}
	for s in [-1., 1.] {
		q.block(vec3(s * (rim - 0.16), top + 0.31, 0.), vec3(0.32, 0.64, 7.8), plaster);
		if bridge {
			q.block(
				vec3(s * (rim + 1.10) * 0.5, top + 0.31, 3.8),
				vec3(rim - 1.10, 0.64, 0.32),
				plaster,
			);
		}
	}
	if !bridge {
		q.block(vec3(0., top + 0.31, 3.8), vec3(width, 0.64, 0.32), plaster);
	}
	if bridge {
		houses::rail(q, vec3(1.88 - rim, top, -2.53), vec3(1.88 - rim, top, 2.50));
		houses::rail(q, vec3(-rim + 0.31, top, 2.50), vec3(1.88 - rim, top, 2.50));
		q.block(vec3(0., top + 0.48, -3.58), vec3(width, 0.96, 0.2), plaster);
	}
	// Sun-baked piers and a thin coping on each side wall.
	for side in [-1., 1.] {
		// A row of assay weights identifies each trading house.
		let seal = vec3(side * (rim + 0.01), top - 1.77, 0.);
		q.section(seal, side * FRAC_PI_2, |q| {
			q.block(Vec3::ZERO, vec3(1.78, 2.4, 0.1), tessera(dye));
			q.instance(
				Form::Arcade(Arcade::Mark),
				vec3(0., 0., 0.093),
				vec3(1.45, 1.92, 0.12),
				Quat::IDENTITY,
				GOLD,
			);
		});
		q.block(
			vec3(side * (rim - 0.16), top + 0.64, 0.),
			vec3(0.41, 0.094, 7.77),
			marble(0xd6ab80),
		);
		for depth in [-3.64, 3.64] {
			let foot = vec3(side * (rim - 0.09), 0., depth);
			// A single battered pier continues through the parapet.
			let height = top + 0.77 + 0.23 * h.unit(91);
			q.batter(
				foot + Vec3::Y * (height * 0.5),
				vec3(0.74, height, 0.86),
				0.52,
				Finish::Cast.tint(plaster),
			);
		}
	}
	if bridge {
		return;
	}
	// Rooftop dyers dry silk in the wind between leaning cedar masts.
	if h.unit(47) > 0.35 {
		let a = vec3(-rim + 0.61, top + 1.21 + h.unit(39) * 1.3, -0.61);
		let b = vec3(rim - 0.63, top + 2.1 + h.unit(40) * 2.2, 0.77);
		let width = 2.9 + h.unit(78) * 1.75;
		let cross = vec3(b.z - a.z, 0., a.x - b.x).normalize() * width * 0.5;
		for peak in [a, b] {
			q.beam(vec3(peak.x * 0.76, top - 0.08, peak.z), peak, 0.15, oak);
			q.beam(peak - cross, peak + cross, 0.12, oak);
			q.ball(peak, Vec3::splat(0.2), GOLD);
		}
		q.arc_sail(a, b, width, 0.96 + h.unit(50) * 0.51, cloth(dye));
	} else if house.at.x.abs() > 15. {
		let r = 1.8 + h.unit(76) * 0.98;
		let base = vec3(0., top, -0.65);
		q.cone(base + Vec3::Y * 0.64, r * 1.14, r, 1.28, plaster);
		dome(q, base + Vec3::Y * 1.28, r, dye);
	}
}

// Segment lengths use the chord of the arc. Each alternate course is
// slightly proud of its neighbour to pick up light from the arcade.
fn vault(q: &mut Quarter, z: f32, bay: u32) {
	let r = 4.78;
	let spring = 3.78;
	let da = PI / 18.;
	let front = z + 2.50;
	let fascia = if bay % 2 == 0 { tessera(0x225454) } else { marble(0xa46546) };
	for j in 0..18 {
		let angle = (j as f32 + 0.5) * da;
		let radial = vec3(angle.cos(), angle.sin(), 0.);
		let at = |depth, radius| vec3(0., spring, depth) + radial * radius;
		let tilt = Quat::from_rotation_z(angle - FRAC_PI_2);
		let chord = 2. * r * (da * 0.5).tan();
		let sky = (8..=9).contains(&j) && bay % 3 == 2;
		if !sky {
			q.rot(
				at(z, r),
				vec3(chord + 0.045, 0.24, 4.99),
				tilt,
				if j % 5 == 1 { tessera(0x314359) } else { Finish::Cast.tint(0xd7b281) },
			);
		}
		let color = if j % 6 == 2 || j % 6 == 3 { marble(0xce9a63) } else { fascia };
		q.rot(at(front, r - 0.06), vec3(chord, 0.67, 0.48), tilt, color);
		if bay == 0 {
			q.rot(
				at(front + 0.25, r + 0.20),
				vec3(0.30, 0.30, 0.08),
				tilt * Quat::from_rotation_z(PI / 4.),
				GOLD,
			);
		}
	}
	// Continuous soffit and brass arris follow the cut voussoirs.
	q.arc(
		vec3(0., spring, front),
		vec3(4.43, 4.43, 0.56),
		Quat::IDENTITY,
		180,
		98,
		tessera(INDIGO),
	);
	q.arc(
		vec3(0., spring, front + 0.291),
		vec3(4.426, 4.426, 0.041),
		Quat::IDENTITY,
		180,
		99,
		GOLD,
	);
	for s in [-1., 1.] {
		let col = vec3(s * r, 0., front);
		q.cylinder(col + Vec3::Y * 1.9, 0.29, 3.8, stone(0xe9ca93));
		for y in [0.3, spring - 0.27] {
			q.block(col + Vec3::Y * y, vec3(0.76, 0.52, 0.80), tile(JADE));
			q.block(col + Vec3::Y * (y + 0.24), vec3(0.86, 0.12, 0.88), SUN);
		}
		q.block(vec3(s * r, 3.76, z), vec3(0.40, 0.35, 4.98), wood(0x633121));
		// The two drops are staggered across the aisle.
		let at = vec3(s * 2.21, 4.53 + 0.36 * (bay as f32 * 2.4 + s).cos(), z);
		pendant(q, at, 8.02, 1.04);
		if (bay % 2 == 0) == (s > 0.) {
			pendant(q, at + vec3(-0.44 * s, 0.61, 0.38), 8.27, 0.64);
		}
	}
	q.light(vec3(0., 3.8, z), 0xffc47f, 8200., 8.);
}

pub(super) fn booth_shelves(q: &mut Quarter, h: SeededHash, index: usize) {
	let cedar = wood(0x82482b);
	for j in 0..2 {
		let shelf = 0.96 + j as f32 * 0.68;
		q.block(vec3(0., shelf, -0.80), vec3(3.54, 0.13, 0.62), cedar);
		for k in 0..5 {
			let a = h.unit(100 + j * 7 + k);
			let c = DYES[(k as usize + index) % DYES.len()];
			let p = vec3((k as f32 - 2.) * 0.65, shelf + 0.07, -0.81);
			q.cylinder(p + Vec3::Y * 0.17, 0.19, 0.34, tile(c));
			q.cone(p + Vec3::Y * (0.42 + a * 0.04), 0.19, 0.09, 0.16 + a * 0.08, LIME);
		}
	}
}

pub(super) fn booth_front(q: &mut Quarter, h: SeededHash, index: usize) {
	let cedar = wood(0x82482b);
	let stain = wood(0x52283a);
	let dye = DYES[(index + (h.unit(22) * 4.) as usize) % DYES.len()];
	let trim = cloth(dye);
	// Dyed silk bows under the awning rail. All bulk goods face
	// the aisle, leaving an open strip behind the counter for the owner.
	for s in [-1., 1.] {
		for z in [-1.20, 1.17] {
			q.block(vec3(s * 1.89, 1.43, z), vec3(0.12, 2.86, 0.12), cedar);
		}
		q.beam(vec3(s * 1.89, 3.26, -1.32), vec3(s * 1.89, 2.76, 1.67), 0.12, stain);
	}
	q.block(vec3(0., 0.018, 0.), vec3(3.65, 0.036, 2.3), cloth(0x813d2e));
	for side in [-1., 1.] {
		for k in 0..3 {
			let x = side * (1.39 + 0.15 * k as f32);
			let stem = vec3(x, 2.76, 1.45);
			let tip = stem - Vec3::Y * (0.35 + h.unit(170 + k) * 0.39);
			q.beam(stem, tip, 0.016, cedar);
			q.blade(
				tip,
				vec3(0.083, 0.19, 0.12),
				Quat::from_rotation_z(side * 0.23),
				cloth(if k == 0 { 0x8b4331 } else { 0x858247 }),
			);
		}
	}
	q.block(vec3(0., 1.54, -1.20), vec3(3.83, 3.05, 0.12), stain);
	q.block(vec3(0., 1.76, -1.11), vec3(2.35, 2.28, 0.06), trim);
	q.block(vec3(0., 2.76, 1.45), vec3(4.05, 0.12, 0.12), cedar);
	for i in 0..7 {
		let x = (i as f32 - 3.) * 0.586;
		let fabric = if i % 2 == 1 { trim } else { cloth(LIME) };
		q.arc_sail(vec3(x, 3.26, -1.32), vec3(x, 2.74, 1.72), 0.588, 0.15, fabric);
		q.block(vec3(x, 2.65, 1.72), vec3(0.58, 0.19, 0.034), fabric);
		let drop = 0.17 + h.unit(340 + i) * 0.22;
		q.instance(
			Form::Batter(40),
			vec3(x, 2.56 - drop * 0.5, 1.72),
			vec3(0.574, drop, 0.042),
			Quat::from_rotation_z(PI),
			fabric,
		);
		q.cone(vec3(x, 2.51 - drop, 1.72), 0.042, 0.021, 0.12, brass(SUN));
	}
	q.batter(vec3(0., 0.49, 1.), vec3(3.55, 0.92, 0.81), 0.93, cedar);
	q.batter(vec3(0., 0.91, 1.), vec3(3.86, 0.12, 0.98), 0.98, stain);
	q.block(vec3(0., 0.62, 1.49), vec3(2.95, 0.72, 0.048), trim);
	q.block(vec3(0., 0.28, 1.52), vec3(2.96, 0.07, 0.045), SUN);
	match index % 3 {
		0 => {
			// Cinnabar, indigo, yellow ochre and two sacks of spices.
			for (i, c) in [0xc3210d, 0xfbaa16, 0x831839, 0x658c3d, 0xfe6a07].into_iter().enumerate()
			{
				let p = vec3((i as f32 - 2.) * 0.71, 0.97, 1.);
				let height = 0.22 + 0.23 * h.unit(211 + i as u32);
				q.cone(p + Vec3::Y * 0.09, 0.22, 0.34, 0.18, wood(0xbb7139));
				q.cone(p + Vec3::Y * (0.18 + height * 0.5), 0.31, 0.034, height, c);
			}
		}
		1 => {
			for i in 0..6 {
				let x = (i as f32 - 2.5) * 0.57;
				let height = 0.22 + h.unit(i + 23) * 0.26;
				let p = vec3(x, 0.97 + height, 1.);
				q.ball(p, vec3(0.22, height, 0.22), tile(DYES[i as usize]));
				q.cylinder(p + Vec3::Y * height, 0.093, 0.23, LIME);
				q.cylinder(p + Vec3::Y * (height + 0.12), 0.129, 0.06, tile(SUN));
			}
		}
		_ => {
			for i in 0..4 {
				let x = (i as f32 - 1.5) * 0.90;
				for k in 0..(2 + (h.unit(87 + i) * 3.) as usize) {
					q.block(
						vec3(x, 1.03 + k as f32 * 0.12, 1.),
						vec3(0.82, 0.12, 0.75),
						cloth(DYES[(k + i as usize) % 6]),
					);
				}
			}
		}
	}
}

fn crossing(q: &mut Quarter, z: f32) {
	let oak = wood(0x653821);
	let base = vec3(0., 7.73, z);
	q.block(base, vec3(15.06, 0.34, 2.1), oak);
	for s in [-1., 1.] {
		let lip = base + Vec3::Z * s;
		q.block(lip + Vec3::Y * 0.68, vec3(15.1, 1.1, 0.14), 0xdc995a);
		q.block(lip + Vec3::Y * 1.23, vec3(15.12, 0.12, 0.26), tile(JADE));
		for i in -7..=7 {
			q.rot(
				lip + vec3(i as f32 * 0.77, 0.71, s * 0.08),
				vec3(0.37, 0.37, 0.09),
				Quat::from_rotation_z(PI / 4.),
				tile(if i % 2 == 0 { INDIGO } else { LIME }),
			);
		}
		for end in [-1., 1.] {
			q.beam(lip + vec3(end * 7.49, -2.2, 0.), lip + vec3(end * 3., 0., 0.), 0.23, oak);
		}
	}
	for (i, x) in [-4., -2., 0., 2., 4.].into_iter().enumerate() {
		q.block(base + vec3(x, 0., 1.16), vec3(1.25, 3. + (i % 2) as f32, 0.04), linen(DYES[i]));
	}
}

// The counting houses echo the hanging scales without repeating the seal.
// Two deep stone cheeks shade each graduated bronze strip. A crossbar
// above carries the counterweight clear of the face.
fn measure(q: &mut Quarter, h: f32) {
	let bronze = brass(0xad7850);
	q.block(vec3(0., 0., 0.), vec3(0.74, h, 0.10), glaze(0x163d43));
	q.block(vec3(0., h * 0.5, 0.18), vec3(0.92, 0.12, 0.55), DARK);
	q.beam(vec3(0., h * 0.5, 0.36), vec3(0., -0.24 * h, 0.36), 0.044, bronze);
	q.batter(vec3(0., -0.29 * h, 0.36), vec3(0.24, 0.83, 0.24), 0.43, GOLD);
	for j in 0..7 {
		let w = if j % 3 == 0 { 0.32 } else { 0.15 };
		q.block(
			vec3(-0.36 + w * 0.5, -h * 0.4 + h * j as f32 * 0.13, 0.061),
			vec3(w, 0.041, 0.045),
			bronze,
		);
	}
}

// A high shaded watch gallery occupies the gap between a battered
// sandstone abutment and a shallow copper roof. Local +Z faces out.
fn watch(q: &mut Quarter) {
	let stonework = ashlar(0xad7251);
	let edge = stone(0xd8ae79);
	let patina = alloy(0x235457);
	q.batter(vec3(0., 1.61, 0.), vec3(5.75, 11.22, 5.32), 0.79, stonework);
	q.batter(vec3(0., -1.64, 0.), vec3(6.04, 5.32, 5.66), 0.94, stone(0x815945));
	// Split the outer face. The two narrow ribs also brace the deck.
	for side in [-1., 1.] {
		q.batter(vec3(side * 1.36, 2.12, 2.19), vec3(1.78, 10.6, 1.85), 0.68, stone(0xc49268));
		q.batter(vec3(side * 1.35, 7.27, 2.18), vec3(1.32, 0.44, 1.43), 0.96, edge);
		q.block(vec3(side * 1.37, 7.52, 2.23), vec3(1.44, 0.12, 1.58), patina);
	}
	q.section(vec3(0., 4.27, 2.44), 0., |q| measure(q, 5.1));
	q.block(vec3(0., 7.21, 0.), vec3(4.86, 0.36, 4.78), edge);
	q.block(vec3(0., 7.48, 0.), vec3(5.06, 0.23, 4.94), DARK);
	q.batter(vec3(0., 7.89, 0.), vec3(4.85, 0.66, 4.78), 0.96, stonework);
	q.block(vec3(0., 8.21, 0.), vec3(4.89, 0.067, 4.89), GOLD);
	for s in [-1., 1.] {
		for z in [-1.96, 1.96] {
			q.beam(vec3(1.82 * s, 8.15, z), vec3(2.14 * s, 10.37, z), 0.26, CEDAR);
			q.beam(vec3(1.45 * s, 8.15, z), vec3(1.68 * s, 10.09, z), 0.063, GOLD);
		}
		q.block(vec3(s * 2.06, 10.23, 0.), vec3(0.26, 0.24, 5.66), DARK);
	}
	// The two low screens leave a central opening. The offset fins cast
	// narrow bars of shade even when the gallery is seen obliquely.
	for side in [-1., 1.] {
		for i in 0..4 {
			let x = side * (0.89 + i as f32 * 0.22);
			let height = 1.68 + 0.34 * (x.abs() - 0.89);
			q.rot(
				vec3(x, 8.21 + height * 0.5, 2.21),
				vec3(0.065, height, 0.28),
				Quat::from_rotation_y(side * 0.44),
				if i == 0 { GOLD } else { patina },
			);
		}
	}
	// A folded roof carries rain towards the centre. The lower timber
	// ribs project beyond the soffit, exposing the thickness at the ends.
	let pivot = Vec3::Y * 13.38;
	let flip = Quat::from_rotation_z(PI);
	q.arc(pivot, vec3(4.44, 3.56, 5.95), flip, 82, 91, patina);
	for z in [-2.76, 0., 2.76] {
		q.arc(pivot + Vec3::Z * z, vec3(4.62, 3.72, 0.16), flip, 82, 95, CEDAR);
	}
	for side in [-1., 1.] {
		q.block(vec3(2.93 * side, 10.63, 0.), vec3(0.13, 0.17, 6.07), brass(0xa47148));
	}
	for z in [-2.99, 2.99] {
		q.arc(pivot + Vec3::Z * z, vec3(4.45, 3.57, 0.085), flip, 82, 98, brass(0xb37942));
	}
}

// The old pointed caps competed with the market domes. The stone
// shoulders now continue the curve of the vault down to the two lamps.
fn gate_pier(q: &mut Quarter, side: f32) {
	let p = vec3(5.10 * side, 0., 12.98);
	q.group(Detail::Structure, |q| {
		q.batter(p + Vec3::Y * 3.66, vec3(1.88, 7.32, 1.52), 0.84, stone(0xd5a472));
		for s in [-1., 1.] {
			let foot = p + vec3(s * 0.65, 0., 0.59);
			q.batter(foot + Vec3::Y * 3.51, vec3(0.67, 7.02, 0.93), 0.61, ashlar(0xb78362));
			q.beam(
				foot + vec3(0., 6.78, 0.),
				p + vec3((s * 0.65) - side * 0.93, 7.69, 0.32),
				0.41,
				stone(0xd5a472),
			);
		}
		q.block(p + vec3(-side * 0.48, 7.35, 0.30), vec3(2.01, 0.19, 0.89), alloy(0x235457));
		q.section(p + vec3(0., 5.11, 0.72), 0., |q| measure(q, 3.24));
		q.block(p + vec3(0., 3.37, 0.71), vec3(1.81, 0.21, 1.12), alloy(0x235457));
		let lamp = p + vec3(0., 2.59, 1.12);
		pendant(q, lamp, 3.29, 0.93);
		q.light(lamp, 0xffc981, 1100., 4.);
	});
}

// Retain the large stone courses and the ten narrow lights of the old
// drums. The east and west wickets keep their open battlements.
fn watch_drum(q: &mut Quarter, radius: f32, height: f32, bearing: Option<f32>) {
	let limestone = stone(0xf2cc91);
	q.cone(
		Vec3::Y * (height - 4.) * 0.5,
		radius * 1.19,
		radius * 0.91,
		height + 4.,
		ashlar(0xb68059),
	);
	q.cone(Vec3::Y * (height - 0.60), radius * 0.89, radius * 1.13, 0.87, limestone);
	q.cylinder(Vec3::Y * (height - 0.1), radius * 1.13, 0.35, tile(JADE));
	for j in 0..10 {
		q.section(Vec3::ZERO, TAU * j as f32 / 10., |q| {
			q.block(
				vec3(0., height + 0.42, radius * 0.93),
				vec3(0.29 * radius, 0.82, 0.48),
				limestone,
			);
			let slit = if bearing.is_some() { 0.948 } else { 0.98 };
			q.block(vec3(0., height - 1.95, radius * slit), vec3(0.18, 1.22, 0.16), INK);
			if let Some(rise) = bearing {
				// The piers lean out from the coping to the outer bearing.
				q.beam(vec3(0., height + 0.76, 2.46), vec3(0., height + rise, 2.68), 0.16, CEDAR);
			}
		});
	}
	if bearing.is_some() {
		for tilt in [FRAC_PI_2, -FRAC_PI_2] {
			let turn = Quat::from_rotation_x(tilt);
			q.arc(
				Vec3::Y * (height + 0.34),
				vec3(2.61, 2.61, 0.61),
				turn,
				180,
				90,
				ashlar(0xb68059),
			);
		}
	}
}

fn conical_watch(q: &mut Quarter) {
	let deck = 8.6;
	let rise = 1.58;
	watch_drum(q, 2.68, deck, Some(rise));
	let eave = Vec3::Y * (deck + rise);
	// A shallow copper skirt kicks out below the glazed field. The gap
	// under its lower edge keeps the silhouette clear of the merlons.
	q.cylinder(eave, 3.23, 0.15, DARK);
	q.cone(eave + Vec3::Y * 0.21, 3.35, 2.54, 0.30, alloy(0x235154));
	q.torus(eave + Vec3::Y * 0.09, 3.33, 0.042, Quat::IDENTITY, brass(0xb57f44));
	q.cylinder(eave + Vec3::Y * 0.38, 2.51, 0.12, DARK);
	q.cone(eave + Vec3::Y * 1.45, 2.63, 0.24, 2.06, tessera(0x2d545e));
	// Standing seams converge into the socket of a single assay needle.
	for j in 0..12 {
		let radial = Quat::from_rotation_y(TAU * j as f32 / 12.) * Vec3::Z;
		q.beam(
			eave + radial * 2.63 + Vec3::Y * 0.43,
			eave + radial * 0.24 + Vec3::Y * 2.49,
			0.046,
			brass(0xb37f4b),
		);
	}
	q.cone(eave + Vec3::Y * 2.50, 0.41, 0.14, 0.29, brass(0xbb8346));
	q.cone(eave + Vec3::Y * 2.91, 0.145, 0.018, 0.58, GOLD);
}

fn disk_watch(q: &mut Quarter) {
	let height = 8.6;
	watch_drum(q, 2.68, height, Some(2.06));
	// A thin ring shades the lookout. Leave the middle open to the sky
	// and let a strip of daylight separate the roof from the drum.
	let deck = Vec3::Y * height;
	for tilt in [FRAC_PI_2, -FRAC_PI_2] {
		let turn = Quat::from_rotation_x(tilt);
		q.arc(deck + Vec3::Y * 2.03, vec3(2.81, 2.81, 0.16), turn, 180, 41, DARK);
		q.arc(deck + Vec3::Y * 2.19, vec3(3.18, 3.18, 0.17), turn, 180, 36, alloy(0x275154));
	}
	q.torus(deck + Vec3::Y * 2.18, 3.18, 0.036, Quat::IDENTITY, brass(0xb57f44));
	q.torus(deck + Vec3::Y * 2.28, 1.16, 0.054, Quat::IDENTITY, GOLD);
}

fn gallery_arch(q: &mut Quarter, gate: Vec3, side: f32) {
	let spring = gate + Vec3::Y * 3.12;
	q.arc(spring, vec3(4.69, 4.19, 2.78), Quat::IDENTITY, 180, 76, stone(0xd8ae79));
	q.arc(spring, vec3(3.59, 3.22, 2.91), Quat::IDENTITY, 180, 95, alloy(0x235457));
	q.arc(spring + Vec3::Z * side * 1.47, vec3(3.61, 3.23, 0.07), Quat::IDENTITY, 180, 98, GOLD);
	// Seat the lintel on recessed masonry behind the curved face.
	q.block(gate + Vec3::Y * 6.91, vec3(5.14, 1., 2.38), ashlar(0x995d43));
	for hand in [-1., 1.] {
		q.block(gate + vec3(hand * 3.13, 6.58, 0.), vec3(1.98, 1.68, 2.38), ashlar(0x995d43));
	}
	q.block(gate + Vec3::Y * 7.47, vec3(8.32, 0.26, 2.94), DARK);
	q.block(gate + Vec3::Y * 7.87, vec3(8.37, 0.59, 2.75), ashlar(0xad7251));
	q.block(gate + Vec3::Y * 8.21, vec3(8.44, 0.067, 2.89), GOLD);
	q.batter(gate + vec3(0., 7.27, 1.45 * side), vec3(0.53, 1.57, 0.43), 0.57, brass(0xa47148));
}

/// The raised causeway enters between watch towers. A second, narrower
/// gate opens east and west to the orchards along the outer trade road.
fn ramparts(q: &mut Quarter, h: SeededHash, style: ExchangeGate) {
	let sandstone = ashlar(0xb68059);
	let limestone = stone(0xf2cc91);
	for side in [-1., 1.] {
		for end in [-1., 1.] {
			let drum = vec3(side * 5.82, 0., end * 39.);
			let shoulder = vec3(side * 22., 0., end * 39.);
			let elbow = vec3(side * 42., 0., end * 32.);
			let wicket = vec3(side * 42., 0., end * 2.8);
			for step in 0..4 {
				let z = 5.8 - step as f32 * 1.5;
				q.block(
					vec3(side * (25. + 4. * step as f32), -2., end * (33. + 0.5 * z)),
					vec3(4., 4., z),
					sandstone,
				);
			}
			for (a, b) in [(drum, shoulder), (shoulder, elbow), (elbow, wicket)] {
				let d = b - a;
				let length = d.length();
				let count = (length / 1.63).ceil() as usize;
				q.section(a.midpoint(b), d.x.atan2(d.z), |q| {
					q.block(Vec3::Y * 0.12, vec3(2.1, 8.24, length), sandstone);
					q.block(Vec3::Y * 4.23, vec3(3.24, 0.32, length), limestone);
					q.block(Vec3::Y * 3.76, vec3(2.16, 0.19, length), tile(JADE));
					let outside = -side * end;
					q.instance(
						Form::Arcade(Arcade::Merlons(count as u8)),
						vec3(1.34 * outside, 4.86, 0.),
						vec3(0.51, 1.03, length),
						Quat::IDENTITY,
						stone(0xc78d58),
					);
					q.block(
						vec3(1.34 * outside, 4.57, 0.),
						vec3(0.5, 0.41, length),
						stone(0xc78d58),
					);
					let lo = -length * 0.5 + 1.4;
					let hi = if a == drum {
						17.45 - a.x.abs() - length * 0.5
					} else {
						length * 0.5 - 1.4
					};
					q.block(
						vec3(-1.49 * outside, 4.71, (lo + hi) * 0.5),
						vec3(0.24, 0.73, hi - lo),
						stone(0xb28059),
					);
				});
			}
			// A 1.8 m stair enters the inner edge of the walk, with a
			// turning landing and flush caps through both changes of direction.
			for i in 0..25 {
				let y = 4.39 * (i + 1) as f32 / 25.;
				q.block(
					vec3(side * (10.75 + 0.3 * i as f32), y * 0.5, 36.9 * end),
					vec3(0.3, y, 1.8),
					sandstone,
				);
			}
			q.block(vec3(19. * side, 2.195, 36.9 * end), vec3(1.8, 4.39, 1.8), limestone);
			for p in [shoulder, elbow] {
				q.cone(p + Vec3::Y * 0.02, 2.43, 1.96, 8., sandstone);
				q.cylinder(p + Vec3::Y * 4.19, 2.21, 0.40, stone(0xdfba84));
			}
			q.group(Detail::Structure, |q| {
				q.section(drum, if end > 0. { 0. } else { PI }, |q| match style {
					ExchangeGate::Cone => conical_watch(q),
					ExchangeGate::Round => disk_watch(q),
					ExchangeGate::Gallery => watch(q),
				});
			});
			q.section(wicket, 0., |q| watch_drum(q, 1.31, 5.8, None));
			// A planted berm follows the glacis, with clusters of
			// columnar evergreens marking the turns in the wall.
			for j in 0..18 {
				let t = (j as f32 + 0.5) / 18.;
				let a = h.unit(520 + j);
				let p = if t < 0.55 {
					vec3(side * (9. + t * 63.), 0., end * (41.2 - ((t - 0.22) * 21.).max(0.)))
				} else {
					vec3(side * 44., 0., end * (4. + (1. - t) * 65.))
				};
				q.rock(
					p - Vec3::Y * 1.65,
					vec3(3.9, 2.62, 3.8),
					Quat::from_rotation_y(4. * a),
					stone(0xb4885c),
				);
				q.rock(
					p + Vec3::Y * 0.64,
					vec3(2.61, 0.9 + a, 2.26),
					Quat::from_rotation_y(a),
					if j % 3 == 0 { 0x7a973f } else { 0x476c40 },
				);
				if j % 4 < 2 {
					q.saplings.push(q.point(p + Vec3::Y * 0.84));
				}
			}
		}
		q.block(vec3(43. * side, -2., 0.), vec3(4., 4., 3.5), sandstone);
		let gate = vec3(0., 0., 39. * side);
		q.group(Detail::Structure, |q| match style {
			ExchangeGate::Cone | ExchangeGate::Round => {
				q.block(gate + Vec3::Y * 6.7, vec3(9., 0.71, 2.18), ashlar(0xdaba8b));
				q.block(gate + Vec3::Y * 7.21, vec3(9., 0.48, 2.13), tile(JADE));
				q.block(gate + Vec3::Y * 7.54, vec3(9., 0.18, 2.29), brass(0xb57f44));
			}
			ExchangeGate::Gallery => gallery_arch(q, gate, side),
		});
		q.block(gate + vec3(0., -0.32, 4. * side), vec3(6.4, 0.64, 8.), sandstone);
		for hand in [-1., 1.] {
			let rail = gate + vec3(3. * hand, 0., 4. * side);
			q.block(rail + Vec3::Y * 0.53, vec3(0.30, 1.06, 8.), limestone);
			q.block(rail + Vec3::Y * 1.09, vec3(0.36, 0.11, 8.05), tile(JADE));
			for end in [-1., 1.] {
				q.cone(rail + vec3(0., -1.42, end * 3.44), 0.75, 0.48, 5.16, sandstone);
			}
		}
		for i in 0..12 {
			let f = i as f32;
			q.block(
				gate + vec3(0., -2.11 - 0.088 * f, side * (8.2 + 0.4 * f)),
				vec3(6.4, 3.82 - 0.176 * f, 0.4),
				limestone,
			);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn wall_stairs_meet_the_walk_from_all_four_corners() {
		let mut q = Quarter::default();
		ramparts(&mut q, SeededHash::new(73), ExchangeGate::default());
		for side in [-1., 1.] {
			for end in [-1., 1.] {
				let mut steps = q
					.parts
					.iter()
					.filter(|p| {
						p.center.x * side > 0. && p.center.z * end == 36.9 && p.scale.z == 1.8
					})
					.collect::<Vec<_>>();
				steps.sort_by(|a, b| a.center.x.abs().total_cmp(&b.center.x.abs()));
				assert_eq!(steps.len(), 26);
				let mut height = 0.;
				let mut x = 10.6;
				for step in steps {
					let top = step.center.y + step.scale.y * 0.5;
					assert!((0.0..=0.18).contains(&(top - height)));
					assert!((step.center.x.abs() - step.scale.x * 0.5 - x).abs() < 1e-4);
					height = top;
					x += step.scale.x;
				}
				assert!((height - 4.39).abs() < 1e-4);
				assert!((x - 19.9).abs() < 1e-4);
			}
		}
	}
}
