//! Meridian is a shipyard cut by a deep launching vault.
use super::*;
use bevy_math::vec3 as v;

const BRASS: u32 = brass(0xe19739);
const BRONZE: u32 = brass(0x985222);
const INK: u32 = alloy(0x162637);

mod apron;
#[cfg(test)]
mod checks;
mod gallery;
mod long;
mod marble;
mod park;
mod plan;
mod vault;
mod vessel;
mod yard;

pub use gallery::{veil as port_veil, EAVE as PORT_EAVE};
use plan::{Bay, DECK, GALLERY};
pub use plan::{MeridianPlan, PortRoom};
pub use vessel::Hull;

const LAMP: u32 = glow(0xffca7a);
const OPAL: u32 = glow(0x9cded9);
const TEAL: u32 = Finish::Slate.tint(0x225159);
const BONE: u32 = Finish::Cast.tint(0xdcc5a2);
const COPPER: u32 = brass(0xc38349);
const DARK: u32 = basalt(0x51454b);

/// The long arch adds two-storey halls inside both springings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeridianVault {
	Long,
	Marble,
	Ochre,
}

impl Quarter {
	pub fn meridian(seed: u32, vault: MeridianVault) -> Self {
		let mut q = Self::default();
		build(&mut q, seed, vault, false);
		q
	}
}

/// Local X of the freight gate opened for Meridian Works.
pub(super) const FREIGHT_GATE: f32 = -26.;

/// The long vault with a freight gate in the front parapet.
pub(super) fn gated(seed: u32) -> Quarter {
	let mut q = Quarter::default();
	build(&mut q, seed, MeridianVault::Long, true);
	q
}

fn build(q: &mut Quarter, seed: u32, vault: MeridianVault, gate: bool) {
	let plan = MeridianPlan::new(seed, vault);
	q.public_walk = Some([v(0., DECK, 56.), v(0., DECK, -44.)]);
	let dx = plan.offset();
	let dz = plan.extension();
	let bays = plan.bays();
	q.section(Vec3::Y * DECK, 0., |q| {
		q.block(v(0., -7., -11. - dz * 0.5), v(96. + 2. * dx, 14., 86. + dz), basalt(0x75635c));
		vault::build(q, plan, vault, gate);
		for side in [-1., 1.] {
			q.section(Vec3::X * (side * dx), 0., |q| gallery::customs(q, side));
		}
		for bay in bays {
			q.section(bay.at(), bay.yaw(), |q| {
				gallery::build(q, bay);
				apron::build(q, bay);
			});
		}
		apron::approach(q);
		match vault {
			MeridianVault::Long => long::streets(q, plan.crossings()),
			MeridianVault::Marble => marble::galleries(q, plan.crossings()[0]),
			MeridianVault::Ochre => (),
		}
		park::build(q);
		yard::build(q, plan);
	});
	q.section(v(-8., 13., 16.), -0.45, |q| vessel::build(q, vessel::Class::Courier, 0));
	q.view("meridian-length", v(153., 103., 145.), v(0., 36., -26.), 0.84);
	q.view("meridian-axis", v(-8., 6., 27.), v(0., 41., -29.), 1.41);
	q.view("meridian-valley", v(83., 75., 153.), v(0., 48., -12.), 0.91);
	q.view("meridian-rise", v(-6., 6., 94.), v(0., 44., 0.), 1.14);
	q.view("meridian-sun", v(12., 5., 18.), v(-3., 55., -17.), 1.34);
	q.view("port", v(81., 62., 118.), v(0., 22., -8.), 0.99);
	q.view("span", v(-3.8, 5., 47.), v(0., 24., -8.), 1.17);
	q.view("flight", v(-19., 17., 28.), v(-5., 13., 11.), 0.98);
	q.view("slip", v(54. + dx, 5.1, 32.), v(43. + dx, 5., 11.), 1.18);
	q.view("meridian-map", v(0., 154. + dz * 1.8, 0.1 - dz * 0.5), v(0., 0., -dz * 0.5), 0.88);
	q.view("meridian-approach", v(2.2, 3.63, 61.), v(0., 19., 1.), 1.15);
	q.view("meridian-face", v(27., 23., 63.), v(-1., 23., -5.), 1.15);
	q.view("meridian-customs", v(22.8 + dx, 3.62, 25.9), v(25.85 + dx, 3.55, 17.), 1.25);
	q.view("meridian-watch", v(17.9 + dx, 8.69, 1.), v(-3., 13., -26.), 1.29);
	let through = plan.crossings()[1];
	q.view(
		"meridian-portal",
		v(13. + dx, 3.62, through - 1.),
		v(36. + dx, 4.4, through + 0.5),
		1.2,
	);
	for (i, bay) in bays.iter().copied().enumerate() {
		q.section(bay.at() + Vec3::Y * DECK, bay.yaw(), |q| {
			if i == 2 {
				q.view(
					"meridian-broadside",
					v(26.3, 5.8, bay.shift - 2.8),
					v(12.5, 2.08, bay.shift),
					1.01,
				);
				q.view("meridian-gallery", v(5., 6.67, 9.), v(9., 6.2, -9.), 1.26);
				q.view("meridian-floor", v(4.8, 1.63, 9.), v(5.5, 2.8, -12.), 1.29);
				q.view("meridian-shop", v(1.5, 1.62, 5.8), v(-0.57, 1.37, -2.), 1.32);
				q.view("meridian-loft", v(1.7, 6.66, 5.9), v(-0.28, 6.45, -2.), 1.28);
				q.view(
					"meridian-steps",
					v(-3., 1.61, -9. * bay.turn),
					v(-2.95, 4.8, 4. * bay.turn),
					1.25,
				);
				q.view(
					"meridian-board",
					v(5.39, 1.62, -2. + bay.shift),
					v(12., 2.73, bay.shift - 1.83),
					1.21,
				);
			}
			if Some(i) == bays.iter().position(|b| b.ship.is_some()) {
				// Keep the camera inside the new outer line of piers.
				let eye_x = if vault == MeridianVault::Marble { 21. } else { 22.4 };
				q.view("meridian-hull", v(eye_x, 5.7, -13.), v(11., 2., 0.), 1.07);
			}
			if bay.ship.is_none() && i < 3 {
				q.view("meridian-pit", v(12.5, -1.61, 7.5 + bay.shift), v(12.55, -0.3, -5.), 1.29);
				q.view("meridian-cradle", v(6., 3.2, 11.), v(12.5, 0., -2.), 1.17);
			}
		});
	}
	q.ports = Some(Box::new(plan));
}

/// A docked hull for the assembly cradles of Meridian Works.
pub(super) fn cradle_ship(q: &mut Quarter, class: u8, dye: usize) {
	let class =
		[vessel::Class::Courier, vessel::Class::Ferry, vessel::Class::Hauler][class as usize % 3];
	vessel::build(q, class, dye % 4);
}

// Docked and airborne craft share a long spine, recessed cabin,
// canted instrument racks and paired heat shields.
pub(super) fn ship(q: &mut Quarter, hull: u32) {
	let nose = Quat::from_rotation_x(-FRAC_PI_2);
	q.instance(Form::Batter(40), v(0., 0., -1.), v(2.37, 13., 1.26), nose, hull);
	q.instance(Form::Batter(57), v(0., 0.66, -0.55), v(1.46, 4.9, 0.85), nose, glaze(0x142731));
	q.beam(v(0., 0.75, -3.), v(0., 1.25, 2.), 0.098, INK);
	for side in [-1., 1.] {
		q.beam(v(side * 0.55, 0., -1.), v(side * 4.72, -0.49, 4.3), 0.37, INK);
		q.rot(
			v(side * 2.41, -0.12, 1.99),
			v(1.26, 0.24, 6.2),
			Quat::from_rotation_y(side * 0.65),
			hull,
		);
		let p = v(1.77 * side, 0., 1.8);
		q.instance(Form::Batter(62), p, v(1.14, 7.2, 1.33), nose, INK);
		q.instance(Form::Batter(77), p + v(0., 0.28, -1.1), v(1.17, 3.98, 1.12), nose, hull);
		for i in 0..8 {
			q.block(p + v(0., 0.65, 1.29 + i as f32 * 0.23), v(1.23, 0.14, 0.11), alloy(0x66564c));
		}
		q.blade(
			p + v(0., 1.34, 2.45),
			v(0.17, 1.79, 0.76),
			Quat::from_rotation_z(-0.33 * side) * Quat::from_rotation_x(0.49),
			hull,
		);
		q.block(p + Vec3::Z * 3.65, v(1.06, 0.41, 0.24), glow(0xf49749));
		q.beam(v(0.38 * side, 0., -6.), v(0.48 * side, 0., -9.45), 0.083, BRONZE);
	}
}
