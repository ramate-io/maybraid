//! Workrooms sit to the right of the stair hall. The two routes around
//! the screen stay free, including when a table is dressed for work.
use super::*;
pub(super) use crate::quarters::textiles::rack;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(super) enum Trade {
	Pump,
	Archive,
	Market,
	Exchange,
	Dye,
	Inn,
	Signal,
	Survey,
	Foundry,
	Glass,
	Clock,
	School,
	Joiner,
	Clinic,
	Loom,
	Bindery,
	Pottery,
	Kitchen,
	Tailor,
	Hostel,
}
use Trade::*;

impl Trade {
	pub(super) fn pigment(self) -> u32 {
		match self {
			Pump => MALACHITE,
			Archive => 0x693742,
			Market => 0x226363,
			Exchange => RUST,
			Dye => 0x373558,
			Inn => 0x85432b,
			Signal | Foundry | Kitchen => 0x8a382d,
			Survey | Clinic | Glass => 0x226363,
			Clock | School | Tailor => 0x373558,
			Loom | Bindery | Hostel => 0x693742,
			Joiner | Pottery => 0x85432b,
		}
	}
}

// Public workshops face the street. Upstairs the work and storage
// sequence is independent of the architectural finish and street layout.
impl Plot {
	fn support(self, level: u8) -> bool {
		level > 0
			&& level < self.top
			&& (self.trade == Inn && level == 1 || (level + self.phase) % 3 != 0)
	}
	pub(super) fn partition(self, level: u8) -> Partition {
		if self.trade == Pump && level == 1 {
			return Partition::Well;
		}
		if level == self.top {
			return if self.phase % 2 == 0 { Partition::Open } else { Partition::Screen };
		}
		if self.support(level) {
			return match self.trade {
				Inn | Clinic | Hostel => Partition::Screen,
				_ if (level + self.phase) % 2 == 0 => Partition::Open,
				_ => Partition::Screen,
			};
		}
		match self.trade {
			Market | Exchange | Kitchen | Pottery | Tailor | Glass => Partition::Counter,
			Pump | Inn | School | Clock | Loom | Signal | Survey => Partition::Open,
			_ => Partition::Screen,
		}
	}
}

pub(super) fn fit(q: &mut Quarter, plot: Plot, level: u8) {
	let trade = plot.trade;
	let top = level == plot.top;
	// A different cut in the hanging cloth marks each landing number.
	let dye = trade.pigment();
	q.block(vec3(-7.83, 1.92, -5.88), vec3(2.13, 2.86, 0.09), cloth(dye));
	for i in 0..=level {
		q.rot(
			vec3(-8.62 + i as f32 * 0.26, 1.86, -5.8),
			vec3(0.118, 0.77, 0.05),
			Quat::from_rotation_z(-0.21),
			brass(GILT),
		);
	}
	q.block(vec3(-7.96, 0.23, -3.82), vec3(2.68, 0.46, 0.77), wood(0x6a3b2b));
	if level == 0 {
		q.group(Detail::Fittings, |q| trades::alcove(q, trade));
	} else if plot.support(level) && (plot.phase + level) % 2 == 0 {
		// A screened receiving bay leaves the stair approach clear.
		q.block(vec3(-5.81, 1.47, 2.7), vec3(0.13, 2.94, 3.6), cloth(dye));
		q.section(vec3(-7.5, 0., 2.7), FRAC_PI_2, benches);
	}
	if level != 0 || !matches!(trade, Pump) {
		q.block(vec3(6.25, 3.1, 0.), vec3(6.88, 0.23, 0.31), wood(0x704234));
	}
	q.light(vec3(6.22, 2.68, 1.36), 0xffd7a3, 8800., 8.);
	q.group(Detail::Fittings, |q| {
		q.section(vec3(6.2, 0., 0.), 0., |q| {
			if top || matches!(trade, Inn) || (level == 0 && !matches!(trade, Pump)) {
				lighting(q, trade);
			}
			// At the upper walk, tables overlook the canal. Intermediate
			// levels mix the work of the house with its stores.
			if top {
				table(q);
				if matches!(trade, Pump | Exchange | Archive | Survey | Signal | Clock) {
					model(q);
				} else {
					meal(q);
				}
				benches(q);
			} else if matches!(trade, Pump) && level == 1 {
				// The governor rises through the floor from below.
			} else if plot.support(level) {
				match trade {
					Inn | Hostel | Clinic => berth(q),
					School | Survey | Bindery => {
						table(q);
						scrolls(q);
						benches(q);
					}
					Tailor | Loom | Glass | Dye | Market => rack(q, dye),
					_ => shelves(q, dye),
				}
			} else {
				match trade {
					Pump if level == 0 => q.group(Detail::Hall, governor),
					Pump => {
						table(q);
						model(q);
					}
					Archive => {
						shelves(q, dye);
						table(q);
						scrolls(q);
						// Readers sit inside an L of folio cases.
						q.section(vec3(-2.38, 0., 0.12), -FRAC_PI_2, |q| shelves(q, dye));
					}
					Market => market(q),
					Exchange => {
						table(q);
						balance(q);
						shelves(q, dye);
					}
					Dye => {
						rack(q, dye);
						vats(q);
					}
					Inn => {
						rack(q, dye);
						table(q);
						meal(q);
						benches(q);
					}
					_ => trades::workshop(q, trade),
				}
			}
		})
	});
}

// The shot list belongs to the plan. Building it must not expand a workroom.
pub(super) fn views(q: &mut Quarter, trade: Trade, level: usize, top: bool) {
	q.section(vec3(6.2, 0., 0.), 0., |q| {
		if matches!(trade, Pump) && level == 1 {
			q.view("weir-inspection", vec3(2.55, 1.62, 2.68), vec3(-0.62, -0.65, 0.), 1.27);
		}
		if level == 0 {
			let name = match trade {
				Pump => "weir-pump",
				Archive => "weir-records",
				Market => "weir-fish",
				Exchange => "weir-scales",
				Dye => "weir-dye",
				Inn => "weir-mess",
				Signal => "weir-signal",
				Survey => "weir-survey",
				Foundry => "weir-foundry",
				Glass => "weir-glass",
				Clock => "weir-clock",
				School => "weir-school",
				Joiner => "weir-joiner",
				Clinic => "weir-clinic",
				Loom => "weir-loom",
				Bindery => "weir-bindery",
				Pottery => "weir-pottery",
				Kitchen => "weir-kitchen",
				Tailor => "weir-tailor",
				Hostel => "weir-hostel",
			};
			let (eye, target, fov) = match trade {
				Pump => (vec3(-3.77, 1.66, 4.95), vec3(0.14, 2.85, -0.43), 1.19),
				Market => (vec3(-5.52, 1.74, 1.77), vec3(-0.78, 1.08, -0.55), 1.22),
				Exchange => (vec3(-1.76, 1.58, 3.26), vec3(0.3, 1.51, -0.36), 1.17),
				Archive => (vec3(-2.42, 1.68, 3.84), vec3(0.7, 1.33, -1.36), 1.14),
				Inn => (vec3(-3.72, 1.63, 4.97), vec3(0.27, 1.18, -0.5), 1.22),
				_ => (vec3(-2.36, 1.69, 4.16), vec3(0.36, 1.36, -0.8), 1.13),
			};
			q.view(name, eye, target, fov);
		}
		if matches!(trade, Inn) && level == 1 {
			q.view("weir-berth", vec3(-2.35, 1.58, 4.), vec3(0.6, 0.86, -1.7), 1.09);
		}
	});
	if level == 0 && matches!(trade, Pump) {
		q.view("weir-stair", vec3(-7.17, 1.65, 1.54), vec3(-1.6, 1.7, -2.91), 1.12);
	}
	if top && matches!(trade, Market) {
		q.view("weir-landing", vec3(-5.45, 1.63, -3.67), vec3(0., 1.51, 5.2), 1.19);
	}
}

// Two lit scales beside the workbench. Position them off-axis so
// the wear strip between the work surface and the counter stays clear.
fn lighting(q: &mut Quarter, trade: Trade) {
	let dye = trade.pigment();
	hall::work_lights(q, dye);
	if !matches!(trade, Inn | Dye) {
		return;
	}
	// The low sideboard is recessed against the outer wall.
	q.block(vec3(3.08, 0.39, 0.), vec3(0.75, 0.78, 5.15), wood(0x75452d));
	q.block(vec3(3.08, 0.83, 0.), vec3(0.81, 0.11, 5.33), stone_face(IRON));
	for i in -2..=2 {
		let z = i as f32 * 0.87;
		let h = 0.49 + 0.26 * (z * 3.).sin();
		q.cone(
			vec3(3.04, 0.88 + h * 0.5, z),
			0.19,
			0.27,
			h,
			glaze(if i % 2 == 0 { 0x538076 } else { 0xaf6033 }),
		);
		q.cone(vec3(3.04, 0.95 + h, z), 0.27, 0.13, 0.16, brass(GILT));
		q.cylinder(vec3(3.04, 1.08 + h, z), 0.13, 0.12, glaze(dye));
	}
}

pub(super) fn scrolls(q: &mut Quarter) {
	q.block(vec3(0.35, 0.954, 0.), vec3(1.72, 0.021, 1.15), matte(0xf2d8a4));
	for x in [-0.54, 1.24] {
		q.rot(
			vec3(x, 1.035, 0.),
			vec3(0.085, 1.22, 0.085),
			Quat::from_rotation_x(FRAC_PI_2),
			matte(0xe9c887),
		);
	}
	for i in 0..6 {
		q.block(
			vec3(0.32, 0.969, -0.4 + i as f32 * 0.14),
			vec3(if i % 3 == 0 { 0.69 } else { 1.12 }, 0.007, 0.025),
			matte(INK),
		);
	}
	q.cone(vec3(-1.12, 1.06, 0.), 0.19, 0.115, 0.29, glaze(0x27423b));
}

pub(super) fn table(q: &mut Quarter) {
	for x in [-1.15, 1.15] {
		q.block(vec3(x, 0.41, 0.), vec3(0.28, 0.82, 1.18), alloy(0x39414b));
	}
	q.block(vec3(0., 0.83, 0.), vec3(3.53, 0.16, 1.52), wood(0xa55d35));
	q.block(vec3(0., 0.92, 0.), vec3(0.97, 0.026, 1.54), cloth(0x17606a));
}

pub(super) fn benches(q: &mut Quarter) {
	for z in [-1.39, 1.39] {
		q.block(vec3(0., 0.21, z), vec3(3.25, 0.42, 0.43), wood(0x66362a));
		q.block(vec3(0., 0.46, z), vec3(3.36, 0.09, 0.52), cloth(0xb36436));
	}
}

pub(super) fn meal(q: &mut Quarter) {
	for x in [-1.21, 0., 1.21] {
		q.cone(vec3(x, 1.03, 0.), 0.17, 0.31, 0.21, glaze(0x2c6972));
		for i in 0..3 {
			let a = i as f32 * TAU / 3.;
			q.ball(
				vec3(x + 0.14 * a.cos(), 1.17, 0.14 * a.sin()),
				Vec3::splat(0.119),
				matte(if i == 1 { 0xbe4034 } else { 0xe9912e }),
			);
		}
	}
}

// A section of the canal in miniature, seen from the crossing above.
pub(super) fn model(q: &mut Quarter) {
	q.block(vec3(0., 0.96, 0.), vec3(2.73, 0.06, 1.29), basalt(INK));
	q.block(vec3(0., 1., 0.), vec3(2.7, 0.022, 0.26), glaze(0x418683));
	for i in -2..=2 {
		let x = i as f32 * 0.51;
		for z in [-0.36, 0.36] {
			cut(
				q,
				vec3(x, 0.99, z),
				vec3(0.34, 0.81 + 0.28 * (x + z).sin(), 0.3),
				z * 0.3,
				0.,
				brass(GILT),
			);
		}
	}
}

fn governor(q: &mut Quarter) {
	// A three-spoked sluice wheel and an inset column of water gauges.
	for x in [-1.44, 1.44] {
		cut(q, vec3(x, 0., -0.73), vec3(0.64, 7.6, 0.72), -x * 0.1, 0., stone_face(MALACHITE));
		q.cylinder(vec3(x, 3.48, -1.43), 0.23, 6.96, alloy(0x95553b));
	}
	let hub = vec3(0., 3.03, 0.01);
	q.block(hub - Vec3::Z * 0.7, vec3(3.89, 0.67, 0.54), alloy(IRON));
	q.beam(hub - Vec3::Z * 0.8, hub + Vec3::Z * 0.24, 0.33, brass(GILT));
	for (r, t, c) in
		[(2.55, 0.161, alloy(0x995031)), (2.28, 0.047, brass(GILT)), (0.53, 0.1, glow(EMBER))]
	{
		q.torus(hub, r, t, Quat::from_rotation_x(FRAC_PI_2), c);
	}
	for i in 0..3 {
		let v = Quat::from_rotation_z(i as f32 * TAU / 3.) * Vec3::Y;
		q.beam(hub, hub + v * 2.55, 0.22, brass(GILT));
	}
	q.group(Detail::Tools, |q| {
		for j in 0..24 {
			let turn = Quat::from_rotation_z(j as f32 * TAU / 24.);
			q.rot(hub + turn * vec3(0., 2.48, 0.11), vec3(0.085, 0.47, 0.15), turn, brass(GILT));
		}
		for i in 0..7 {
			let x = -1.68 + i as f32 * 0.56;
			let h = 1.64 + 0.73 * (x * 3.).cos();
			q.block(vec3(x, h * 0.5, -5.86), vec3(0.18, h, 0.1), glow(0x74e8ce));
		}
	});
}

pub(super) fn shelves(q: &mut Quarter, dye: u32) {
	for i in -2..=2 {
		q.block(vec3(i as f32 * 1.46, 1.58, -5.29), vec3(0.1, 3.16, 0.83), wood(0x915233));
	}
	for i in 0..5 {
		let y = 0.13 + i as f32 * 0.62;
		q.block(vec3(0., y, -5.29), vec3(6.13, 0.09, 0.89), wood(0x935638));
		for j in -2..2 {
			let x = (j as f32 + 0.5) * 1.46;
			if (j + i) % 3 == 0 {
				continue;
			}
			q.block(
				vec3(x, y + 0.28, -5.24),
				vec3(1.19, 0.46, 0.77),
				cloth(if (j + i) % 2 == 0 { dye } else { 0x9d7044 }),
			);
			q.block(vec3(x, y + 0.28, -4.84), vec3(0.42, 0.14, 0.04), brass(GILT));
		}
	}
}

fn market(q: &mut Quarter) {
	// Trays face the public opening, with a free aisle behind.
	q.section(vec3(-2.36, 0., 0.), -FRAC_PI_2, |q| {
		table(q);
		for i in -2..=2 {
			let x = i as f32 * 0.63;
			q.block(vec3(x, 0.93, 0.), vec3(0.6, 0.066, 1.23), glaze(0x356068));
			let center = vec3(x, 1.067, 0.07);
			q.ball(center, vec3(0.17, 0.11, 0.44), alloy(0x709a93));
			q.rot(
				center - Vec3::Z * 0.48,
				vec3(0.24, 0.045, 0.24),
				Quat::from_rotation_y(0.78),
				alloy(MALACHITE),
			);
			q.ball(center + vec3(0., 0.08, 0.24), Vec3::splat(0.036), glaze(INK));
		}
	});
	rack(q, 0x397779);
}

fn vats(q: &mut Quarter) {
	for x in [-1.02, 1.02] {
		q.cone(vec3(x, 0.49, 0.), 0.64, 0.82, 0.98, alloy(0x693528));
		q.cylinder(vec3(x, 0.987, 0.), 0.77, 0.02, matte(if x < 0. { 0x222262 } else { 0x963337 }));
		q.torus(vec3(x, 0.29, 0.), 0.694, 0.036, Quat::IDENTITY, brass(GILT));
		q.torus(vec3(x, 0.99, 0.), 0.8, 0.052, Quat::IDENTITY, brass(GILT));
		q.beam(vec3(x, 0.96, 0.), vec3(x * 1.5, 1.87, -0.41), 0.066, wood(0xc68046));
	}
}

pub(super) fn balance(q: &mut Quarter) {
	q.block(vec3(0., 1.72, 0.), vec3(0.12, 1.62, 0.12), brass(GILT));
	let y = |x: f32| 2.41 - x * 0.19;
	q.beam(vec3(-1.32, y(-1.32), 0.), vec3(1.32, y(1.32), 0.), 0.086, brass(GILT));
	for x in [-1.21, 1.21] {
		for z in [-0.39, 0.39] {
			q.beam(vec3(x, y(x), 0.), vec3(x, y(x) - 0.79, z), 0.027, brass(GILT));
		}
		q.cone(vec3(x, y(x) - 0.85, 0.), 0.22, 0.46, 0.14, alloy(0xb67540));
	}
}

pub(super) fn berth(q: &mut Quarter) {
	for x in [-1.77, 1.77] {
		q.block(vec3(x, 0.21, -1.24), vec3(1.76, 0.42, 2.76), wood(0x824024));
		q.block(vec3(x, 0.51, -1.24), vec3(1.7, 0.19, 2.7), cloth(0xe6c698));
		q.block(vec3(x, 0.69, -2.27), vec3(1.35, 0.22, 0.5), matte(0xe4c99c));
		q.block(vec3(x, 0.64, -0.84), vec3(1.72, 0.11, 1.93), cloth(0x983637));
	}
	rack(q, 0x284c54);
	q.block(vec3(0., 1.685, -1.71), vec3(0.09, 3.37, 3.63), cloth(0xc98a43));
}
