//! Loom Gate. The unequal pylons and double row of palms retain the
//! footprint of the pedestrian court. Woven runners shade the walk.
use super::*;
pub(in crate::quarters) mod plan;
mod yard;

const MADDER: u32 = 0x9d3d3e;
const INDIGO: u32 = 0x32365a;
const JADE: u32 = 0x166568;
const BONE: u32 = 0xf4dfbc;
const GILT: u32 = 0xe0a454;

pub(in crate::quarters) fn build(q: &mut Quarter, seed: u32) {
	let h = SeededHash::new(seed);
	let plan = plan::Plan::new(&h);
	q.block(vec3(0., -3., 0.), vec3(166., 6., 166.), flagstone(0xc2aa86));
	for side in [-1., 1.] {
		let office = side == plan.office;
		let dye = if office { JADE } else { MADDER };
		q.section(vec3(side * 22., 0., 1.), 0., |q| {
			house(
				q,
				if office { 8 } else { 6 },
				dye,
				Some(office),
				h.unit(if office { 41 } else { 42 }),
			);
		});
		for i in 0..plan::PLOTS.len() {
			let at = plan.position(side, i);
			if side == plan.bank && plan.yard == Some(i) {
				q.section(at, -side * FRAC_PI_2, yard::build);
				continue;
			}
			let key = i as u32 + if office { 87 } else { 120 };
			let floors = 5 + (h.unit(key) * 8.) as usize;
			let tint = [0x736e73, 0x964e3e, 0x52716b, 0xbc8b63][(h.unit(key + 28) * 3.99) as usize];
			if side == plan.bank && i == plan.shop {
				q.section(at, -side * FRAC_PI_2, |q| {
					weaving_house(q, floors, h.unit(key + 50));
				});
				continue;
			}
			q.section(at, side * (h.unit(key + 15) - 0.5) * 0.66, |q| {
				// Alternate the simpler stair towers on the outside row.
				if i >= 4 && i % 2 == 0 {
					housing::tenement(q, floors, tint)
				} else {
					house(q, floors, tint, None, h.unit(key + 50))
				}
			});
		}
		garden(q, side, plan);
	}
	// The former rows of narrow streamers are now alternating broad,
	// scalloped widths of cloth. Leave a shaft of light between them.
	for (z, y, depth, rise, dye) in [
		(4.4, 18.22, 5.1, 5.4, MADDER),
		(-1.8, 22.25, 4.3, 6.1, INDIGO),
		(31., 16.3, 9.2, 7.2, JADE),
		(61., 14.9, 8.5, 6., MADDER),
	] {
		carpet(q, z, y, depth, rise, dye);
	}
	q.section(vec3(0., 0., -46.), 0., |q| gate(q, 1.));
	// The round inlay in the paving marks the shallow dye bath.
	q.section(vec3(0., 0., plan.bath), 0., bath);

	q.view("loom-skyline", vec3(42., 93., 135.), vec3(0., 23., -9.), 0.91);
	q.view("loom-pool", vec3(-0.9, 3., -2.), vec3(0., 23., -47.), 1.22);
	q.view("loom-city", vec3(36., 45., 68.), vec3(-3., 21., -14.), 1.04);
	q.view("loom-avenue", vec3(1.2, 2.15, 19.), vec3(-1., 15., -24.), 1.24);
	q.view("loom-fins", vec3(-1., 8., -17.), vec3(22., 14., -1.), 1.21);
	q.view("loom-eye", vec3(3.2, 1.7, -9.), vec3(-0.6, 14.8, -34.), 1.23);
	q.view("loom-roofs", vec3(-8., 40., 48.), vec3(0., 20., -27.), 1.06);
	q.view("loom-walk", vec3(-2.6, 1.68, 17.6), vec3(1., 9., -10.), 1.28);
	for (name, x) in [("loom-office", plan.office * 22.), ("loom-apartment", -plan.office * 22.)] {
		q.view(name, vec3(x + 3.9, STOREY + 1.58, 5.2), vec3(x - 0.65, STOREY + 1.28, 0.), 1.03);
	}
}

fn garden(q: &mut Quarter, side: f32, plan: plan::Plan) {
	for i in -2..=6 {
		let foot = vec3(side * 6.5, 0., 9.8 * i as f32);
		if side == plan.bank && (foot.z - plan.position(side, plan.shop).z).abs() < 5.2 {
			continue;
		}
		q.batter(foot, vec3(4.12, 0.58, 8.4), 0.92, basalt(INK));
		q.batter(foot + Vec3::Y * 0.29, vec3(3.94, 0.12, 8.12), 0.97, cast(LIME));
		q.block(foot + Vec3::Y * 0.35, vec3(3.57, 0.04, 7.73), Finish::Pool.tint(JADE));
		q.cone(foot + Vec3::Y * 0.61, 0.81, 1.18, 0.56, alloy(0x315557));
		q.cylinder(foot + Vec3::Y * 0.91, 1.19, 0.07, brass(BRASS));
		q.cylinder(foot + Vec3::Y * 0.96, 1.12, 0.06, matte(0x423732));
		q.trees.push(foot + Vec3::Y * 1.01);
		for j in 0..9 {
			let a = j as f32 * 2.4;
			q.foliage(
				foot + vec3(0.87 * a.sin(), 1., 0.87 * a.cos()),
				vec3(0.4, 0.36, 0.52),
				Quat::from_rotation_y(a),
				if j % 2 == 0 { FERN } else { 0x82994e },
			);
		}
		let at = foot - Vec3::X * side * 2.44;
		q.block(at + Vec3::Y * 0.014, vec3(0.43, 0.035, 9.8), alloy(SHADE));
		q.block(at + Vec3::Y * 0.039, vec3(0.048, 0.021, 9.8), brass(BRASS));
		if i % 2 == 0 {
			let edge = foot + vec3(-side * 1.56, 0.43, 2.35);
			q.batter(edge, vec3(0.57, 0.24, 2.72), 0.89, cast(BONE));
			q.block(edge + Vec3::Y * 0.15, vec3(0.61, 0.1, 2.74), wood(TEAK));
		}
	}
}

// Each screen turns its deep central slit towards the palm walk.
// Scale the side openings by the number of floors behind the screen.
fn house(q: &mut Quarter, floors: usize, dye: u32, office: Option<bool>, phase: f32) {
	let house = housing::CourtHouse { floors, accent: dye, office, phase: phase * TAU };
	let base = house.podium(q, gate);
	facade(q, floors, dye, phase, base);
}

// The canal's two-bay workshop fits under this court facade at a
// different storey height. Keep the passage facing the palm walk.
fn weaving_house(q: &mut Quarter, floors: usize, phase: f32) {
	use hall::Partition;
	let building = weaving_hall();
	q.section(Vec3::Y * 0.02, 0., |q| {
		building.envelope(q);
		for level in 0..building.levels {
			let ground = level == 0;
			let partition = if ground { Partition::Open } else { Partition::Screen };
			q.section(Vec3::Y * (level as f32 * STOREY), 0., |q| {
				building.floor(q, level, partition, ground);
				if ground {
					q.section(Vec3::X * 6.2, 0., |q| {
						q.view(
							"loom-workshop",
							vec3(-2.36, 1.69, 4.16),
							vec3(0.36, 1.36, -0.8),
							1.13,
						);
					});
				}
				if q.court.is_some() {
					record(q, Recipe::Weave(level));
				} else {
					furnish(q, level);
				}
			});
		}
	});
	facade(q, floors, JADE, phase, 2. * STOREY + 0.02);
}

fn facade(q: &mut Quarter, floors: usize, dye: u32, phase: f32, base: f32) {
	let top = STOREY * floors as f32;
	let h = top - base;
	q.block(Vec3::Y * (base + 0.5 * h), vec3(20., h, 12.4), Finish::Window.tint(0x1d3348));
	q.batter(Vec3::Y * (top + 0.19), vec3(20.46, 0.54, 12.86), 0.91, cast(LIME));
	q.batter(Vec3::Y * (top + 0.96), vec3(13.8, 1.32, 8.2), 0.66, alloy(SHADE));
	for wall in 0..4 {
		let end = wall % 2 == 1;
		let (span, depth) = if end { (12.4, 10.) } else { (20., 6.2) };
		let pitch = span / 3.;
		q.section(Vec3::ZERO, wall as f32 * FRAC_PI_2, |q| {
			let wave = (phase * TAU + wall as f32 * 1.72).sin();
			let extra = 3.8 + 3.2 * wave;
			let center = vec3(0., base + (h + extra) * 0.5, depth);
			// A high opening cuts through the dyed face above the parapet.
			housing::shell(q, PalmSkin::Lancet, center, vec3(pitch, h + extra, 2.42), 0., dye);
			for side in [-1., 1.] {
				let n = ((floors + 1) / 3).max(2);
				let step = h / n as f32;
				for k in 0..n {
					let pos = vec3(side * pitch, base + (k as f32 + 0.5) * step, depth);
					housing::shell(
						q,
						PalmSkin::Port,
						pos,
						vec3(pitch, step, 1.45),
						0.,
						if side < 0. { BONE } else { LIME },
					);
				}
				let peak = top + extra + side * 1.85;
				let root = vec3(side * pitch * 0.52, base - 1.2, depth + 1.27);
				let turn = Quat::from_rotation_z(-side * 0.051);
				q.instance(
					Form::Palm(PalmSkin::Keel),
					root,
					vec3(1.62, peak - base + 1.2, 2.07),
					turn,
					cast(CHALK),
				);
				// Slip a blade of beaten metal inside the fork.
				q.beam(
					root + Vec3::Z * 0.5,
					vec3(side * pitch * 0.5, peak - 1.43, depth + 2.45),
					0.083,
					brass(GILT),
				);
			}
			// Wrap the exposed corner, with a sloping undercut over the arcade.
			housing::shell(
				q,
				PalmSkin::Keel,
				vec3(span * 0.5, base - 1., depth),
				vec3(3.26, h + 3.8 - wave * 2., 2.91),
				PI * 0.25,
				if end { dye } else { BONE },
			);
			q.batter(vec3(0., base - 0.23, depth), vec3(span, 0.69, 3.7), 0.86, cast(0xc8ac90));
		});
	}
}

fn carpet(q: &mut Quarter, z: f32, y: f32, depth: f32, rise: f32, dye: u32) {
	let drape = Drape::Runner;
	let origin = vec3(-10., y, z);
	let size = vec3(20., rise, depth);
	runner(q, origin, size, dye);
	for u in [0., 1.] {
		let at = |v| origin + size * drape.point(u, v);
		q.beam(at(0.), at(1.), 0.14, alloy(INK));
		for v in [0., 1.] {
			let p = at(v);
			let socket = vec3((2. * u - 1.) * 16.8, p.y.min(20.35), z + (v - 0.5) * depth * 0.56);
			q.beam(socket, p, 0.18, alloy(INK));
			q.beam(socket + Vec3::Y * 2.2, p, 0.063, brass(BRASS));
			q.cylinder(p, 0.21, 0.33, brass(GILT));
		}
	}
}

// A shallow blue dye bath at the turning circle. Its central bronze
// comb echoes the threads above the gate, at the height of a hand.
fn bath(q: &mut Quarter) {
	for (y, r, t, finish) in [
		(0.09, 3.97, 0.18, basalt(INK)),
		(0.22, 3.73, 0.12, cast(BONE)),
		(0.31, 3.55, 0.07, brass(GILT)),
		(0.36, 3.46, 0.05, Finish::Pool.tint(JADE)),
	] {
		q.cylinder(Vec3::Y * y, r, t, finish);
	}
	for side in [-1., 1.] {
		let turn = Quat::from_rotation_y(side * FRAC_PI_2) * Quat::from_rotation_x(FRAC_PI_2);
		q.arc(Vec3::Y * 0.44, vec3(3.75, 3.75, 0.33), turn, 92, 83, cast(BONE));
		q.arc(Vec3::Y * 0.64, vec3(3.77, 3.77, 0.1), turn, 92, 82, wood(TEAK));
	}
	for i in -4..=4 {
		let x = i as f32 * 0.28;
		let h = 1.16 - 0.54 * x.abs();
		q.cone(vec3(x, h * 0.5 + 0.35, 0.), 0.12, 0.072, h, brass(GILT));
		q.cylinder(vec3(x, 0.38 + h, 0.), 0.073, 0.09, glow(0x89e2cd));
	}
}

// The two halves gather the warp over an open passage. The studio
// maquette uses the very same opening, suspension and shuttle.
fn gate(q: &mut Quarter, s: f32) {
	let beam =
		|q: &mut Quarter, a: Vec3, b: Vec3, w: f32, finish| q.beam(a * s, b * s, w * s, finish);
	let skin = |q: &mut Quarter, kind, p: Vec3, size: Vec3, yaw: f32, finish| {
		q.instance(Form::Palm(kind), p * s, size * s, Quat::from_rotation_y(yaw), finish)
	};
	for side in [-1., 1.] {
		let h = if side < 0. { 56. } else { 68. };
		let x = side * 8.15;
		let dye = if side < 0. { JADE } else { INDIGO };
		q.section(Vec3::X * x * s, -side * 0.15, |q| {
			q.batter(
				vec3(0., (h - 6.) * 0.5, 0.) * s,
				vec3(9.3, h - 6., 20.) * s,
				0.65,
				Finish::CollectorPane.tint(0x122e41),
			);
			q.batter(Vec3::Y * 2.4 * s, vec3(10.1, 4.8, 22.2) * s, 0.84, basalt(INK));
			for (j, a) in [0., PI].into_iter().enumerate() {
				q.section(Vec3::ZERO, a, |q| {
					let tall = if j == 0 { h } else { h - 5. };
					skin(
						q,
						PalmSkin::Lancet,
						vec3(0., tall * 0.5, 8.8),
						vec3(9.52, tall, 3.92),
						0.,
						cast(BONE),
					);
					for edge in [-1., 1.] {
						skin(
							q,
							PalmSkin::Keel,
							vec3(edge * 4.46, 0., 10.13),
							vec3(2.65, tall + edge * side * 5.4, 4.24),
							edge * 0.53,
							cast(dye),
						);
					}
					// Light catches a thin lip along the glazed recess.
					for i in 1..9 {
						let y = tall * (0.15 + 0.073 * i as f32);
						let w = 1.38 + 0.65 * y / tall;
						beam(q, vec3(-w, y, 10.26), vec3(w, y, 10.26), 0.15, brass(BRASS));
					}
				});
			}
			for i in 0..4 {
				let z = 6.75 - i as f32 * 4.5;
				let peak = h - 2. - i as f32 * 2.9;
				skin(
					q,
					PalmSkin::Lancet,
					vec3(side * 3.46, peak * 0.5, z),
					vec3(4.45, peak, 2.64),
					side * FRAC_PI_2,
					cast(if i == 1 { dye } else { LIME }),
				);
			}
		});
	}
	// Suspended eye, with a second, much smaller gilded eye in its throat.
	let hub = vec3(0., 20.6, 13.65);
	for (r, t, ink) in [(1., 0., cast(CHALK)), (0.80, 0.35, alloy(JADE)), (0.57, 0.64, brass(GILT))]
	{
		skin(q, PalmSkin::Eye, hub + Vec3::Z * t, vec3(6.56 * r, 11.65 * r, 1.65 * r), 0., ink);
	}
	for side in [-1., 1.] {
		for i in 0..8 {
			let k = i as f32;
			let a = hub + vec3(0., 11.58 - k * 0.11, 0.);
			let b = vec3(side * (4.9 + k * 0.96), 44.7 + side * 4. - k * 0.72, 11.25);
			beam(q, a, b, if i % 3 == 0 { 0.17 } else { 0.086 }, brass(GILT));
		}
		beam(q, hub + Vec3::X * side * 5.97, vec3(side * 9., hub.y, 10.), 0.76, alloy(SHADE));
	}
	beam(q, hub + Vec3::Y * 8., hub - Vec3::Y * 2., 0.12, brass(GILT));
	let tilt = Quat::from_rotation_z(PI * 0.25);
	for (w, z, tint) in
		[(2.4, 0., brass(GILT)), (1.95, 0.27, alloy(INDIGO)), (1.22, 0.52, glow(0xffbe62))]
	{
		q.rot((hub + Vec3::Z * z) * s, vec3(w, w, 0.33) * s, tilt, tint);
	}
	// Step the portal out past the feet of the pylons. The dark
	// reveals converge on a person-sized opening through the plinth.
	for (z, w, h, depth, finish) in [
		(13.86, 6.34, 9.5, 2.14, cast(BONE)),
		(13.75, 5.31, 8.21, 1.89, alloy(JADE)),
		(13.66, 4.51, 6.91, 1.76, brass(GILT)),
		(13.12, 3.83, 5.84, 1.57, alloy(SHADE)),
	] {
		q.arc(vec3(0., 0., z) * s, vec3(w, h, depth) * s, Quat::IDENTITY, 180, 83, finish);
	}
	for side in [-1., 1.] {
		for j in 0..3 {
			let x = side * (6.93 + j as f32 * 1.26);
			let h = 3.85 - j as f32 * 0.74;
			q.batter(vec3(x, h * 0.5, 13.) * s, vec3(1.28, h, 4.) * s, 0.79, basalt(SHADE));
			q.batter(vec3(x, h, 13.) * s, vec3(1.14, 0.19, 3.55) * s, 0.9, brass(BRASS));
		}
	}
}

fn weaving_hall() -> hall::Hall {
	let building = hall::Hall { rise: STOREY, wall: cast, base: LIME, dye: JADE, levels: 2 };
	building
}
fn furnish(q: &mut Quarter, level: u8) {
	let building = weaving_hall();
	let ground = level == 0;
	let partition = if ground { hall::Partition::Open } else { hall::Partition::Screen };
	q.group(Detail::Circulation, |q| building.detail(q, level, partition));
	q.group(Detail::Fittings, |q| {
		q.section(Vec3::X * 6.2, 0., |q| {
			textiles::rack(q, if ground { MADDER } else { INDIGO });
			if ground {
				hall::work_lights(q, INDIGO);
				q.light(vec3(0., 2.71, 1.36), 0xffdfa0, 9600., 8.);
				textiles::loom(q, JADE, BONE);
			} else {
				for x in [-1.3, 1.3] {
					q.block(vec3(x, 0.53, 0.), vec3(1.8, 1.06, 1.6), cloth(INDIGO));
					q.block(vec3(x, 0.53, 0.), vec3(0.14, 1.09, 1.64), brass(GILT));
				}
			}
		})
	});
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Recipe {
	Suite(bool),
	Weave(u8),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CourtRoom {
	origin: Vec3,
	rotation: Quat,
	recipe: Recipe,
}

impl Quarter {
	pub fn loom_shell(seed: u32) -> Self {
		let mut q = Self { court: Some(Vec::with_capacity(4)), ..Self::default() };
		build(&mut q, seed);
		q
	}
}
fn record(q: &mut Quarter, recipe: Recipe) {
	if let Some(rooms) = &mut q.court {
		rooms.push(CourtRoom { origin: q.origin, rotation: q.rotation, recipe });
	}
}
pub(super) fn suite_recipe(q: &mut Quarter, office: bool) {
	record(q, Recipe::Suite(office));
}
impl CourtRoom {
	pub fn distance(self, eye: Vec3) -> f32 {
		let half = vec3(10., STOREY * 0.5, hall::FACE);
		((self.rotation.inverse() * (eye - self.origin) - Vec3::Y * half.y).abs() - half)
			.max(Vec3::ZERO)
			.length()
	}
	pub fn detail(self) -> Quarter {
		let mut q = Quarter { origin: self.origin, rotation: self.rotation, ..Quarter::default() };
		match self.recipe {
			Recipe::Suite(office) => q.group(Detail::Workroom, |q| suite(q, office, gate)),
			Recipe::Weave(level) => furnish(&mut q, level),
		}
		q
	}
}

fn runner(q: &mut Quarter, origin: Vec3, size: Vec3, dye: u32) {
	let drape = Drape::Runner;
	for (piece, tint) in [(PalmSkin::Mantle(drape), dye), (PalmSkin::Border(drape), GILT)] {
		q.instance(Form::Palm(piece), origin, size, Quat::IDENTITY, Finish::Sailcloth.tint(tint));
	}
}
