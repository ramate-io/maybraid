//! Canal architecture for Nine Locks. Attached merchant houses, courts,
//! bridge landings, bonded stores and dye works share River Hollow's
//! stairs, furnishings and room selection. Local -Z faces the water or
//! the street. Every block fills its reservation edge to edge so that
//! neighbours can meet on a party line without a grass seam.
use super::*;
use houses::{Style, EAVES};

mod blocks;
#[cfg(test)]
mod checks;
mod house;
mod margin;
mod mill;
mod works;
pub use margin::{Margin, MarginKind};
pub use works::{Feeder, Pound, Span, SpanKind, Waterworks};

// Palette drawn from Orra's clay and jade and Black Weir's slate and copper.
const FLAGS: u32 = Finish::Pavers.tint(0xa8967e);
const ASHLAR: u32 = ashlar(0xa88f74);
const QUAYSTONE: u32 = ashlar(0x8d7b6a);
const COPING: u32 = stone(0xd2bfa0);
const BASALT: u32 = basalt(0x4a4448);
const WATER: u32 = Finish::Pool.tint(0x23666c);
const DEEP: u32 = Finish::Pool.tint(0x17494f);
const SPILL: u32 = Finish::Spill.tint(0x1f5a63);
const VERDIGRIS: u32 = Finish::Enamel.tint(0x216d69);
const BRICK: u32 = Finish::Cast.tint(0xb15f37);
const IRON: u32 = alloy(0x2c3a42);
const COPPER: u32 = brass(0xc08a4a);
const OAK: u32 = wood(0x5a3a2a);
const CEDAR: u32 = wood(0x9a6440);
const GLASS: u32 = glaze(0x263e47);
const LAMP: u32 = glow(0xffc27a);
const DYES: [u32; 6] = [0xa83c2e, 0x2c3f6e, 0xd99a32, 0x1f6f6c, 0x7a3352, 0x5d7a3a];

fn pick<T: Copy>(h: SeededHash, key: u32, items: &[T]) -> T {
	items[((h.unit(key) * items.len() as f32) as usize).min(items.len() - 1)]
}

fn salt(seed: u32, key: u32) -> u32 {
	seed.wrapping_mul(0x9e37_79b9).wrapping_add(key.wrapping_mul(0x85eb_ca6b)) ^ (key << 7)
}

/// Distant silhouettes keep the colour and drop the surface recipe.
fn tone(c: u32, distant: bool) -> u32 {
	if distant {
		c & 0x00ff_ffff
	} else {
		c
	}
}

/// A solid between two opposite corners.
fn slab(q: &mut Quarter, a: Vec3, b: Vec3, c: u32) {
	let size = (b - a).abs();
	if size.min_element() > 0.004 {
		q.block(a.midpoint(b), size, c);
	}
}

/// Straight flight climbing along +Z from `foot` to `rise` over `run`.
/// Risers stay below 18 cm. Returns the length used.
fn flight(q: &mut Quarter, foot: Vec3, yaw: f32, width: f32, rise: f32, solid: bool, c: u32) {
	let n = steps(rise);
	let run = TREAD;
	q.section(foot, yaw, |q| {
		for i in 0..n {
			let top = rise * (i + 1) as f32 / n as f32;
			let depth = if solid { top } else { 0.4 };
			q.block(v(0., top - depth * 0.5, (i as f32 + 0.5) * run), v(width, depth, run), c);
		}
	});
}

fn steps(rise: f32) -> usize {
	(rise / 0.18).ceil().max(1.) as usize
}

const TREAD: f32 = 0.38;

fn run(rise: f32) -> f32 {
	steps(rise) as f32 * TREAD
}

/// Guard rail along a straight edge.
fn rail(q: &mut Quarter, a: Vec3, b: Vec3, c: u32) {
	let len = a.distance(b);
	if len < 0.2 {
		return;
	}
	q.beam(a + Vec3::Y * 1.0, b + Vec3::Y * 1.0, 0.1, c);
	q.beam(a + Vec3::Y * 0.5, b + Vec3::Y * 0.5, 0.08, IRON);
	let n = (len / 2.4).ceil() as usize;
	for i in 0..=n {
		let p = a.lerp(b, i as f32 / n as f32);
		q.block(p + Vec3::Y * 0.5, v(0.1, 1.0, 0.1), IRON);
	}
}

fn lamp_post(q: &mut Quarter, at: Vec3) {
	q.block(at + Vec3::Y * 0.25, v(0.42, 0.5, 0.42), BASALT);
	q.cylinder(at + Vec3::Y * 1.9, 0.08, 3.3, IRON);
	q.block(at + Vec3::Y * 3.75, v(0.34, 0.5, 0.34), LAMP);
	q.cone(at + Vec3::Y * 4.12, 0.36, 0.06, 0.26, VERDIGRIS);
}

fn bollard(q: &mut Quarter, at: Vec3) {
	q.cylinder(at + Vec3::Y * 0.28, 0.16, 0.56, IRON);
	q.cylinder(at + Vec3::Y * 0.58, 0.21, 0.08, COPPER);
}

fn barrel(q: &mut Quarter, at: Vec3) {
	q.cylinder(at + Vec3::Y * 0.48, 0.36, 0.96, CEDAR);
	for y in [0.2, 0.76] {
		q.cylinder(at + Vec3::Y * y, 0.375, 0.06, IRON);
	}
}

fn crate_stack(q: &mut Quarter, at: Vec3, h: SeededHash, key: u32) {
	q.block(at + Vec3::Y * 0.45, v(0.95, 0.9, 0.95), CEDAR);
	q.block(at + v(1.05, 0.4, 0.1), v(0.85, 0.8, 0.85), wood(0x7d5236));
	if h.unit(key) < 0.6 {
		q.rot(
			at + v(0.2, 1.3, 0.),
			v(0.8, 0.8, 0.8),
			Quat::from_rotation_y(h.unit(key + 1)),
			wood(0xb07a4c),
		);
	}
}

fn bench(q: &mut Quarter, at: Vec3, yaw: f32) {
	q.section(at, yaw, |q| {
		for x in [-0.9, 0.9] {
			q.block(v(x, 0.22, 0.), v(0.2, 0.44, 0.5), BASALT);
		}
		q.block(v(0., 0.47, 0.), v(2.4, 0.08, 0.56), CEDAR);
		q.block(v(0., 0.8, 0.26), v(2.4, 0.4, 0.07), CEDAR);
	});
}

fn vat(q: &mut Quarter, at: Vec3, r: f32, dye: u32) {
	q.cylinder(at + Vec3::Y * 0.45, r, 0.9, OAK);
	q.cylinder(at + Vec3::Y * 0.7, r + 0.03, 0.08, IRON);
	q.cylinder(at + Vec3::Y * 0.9, r - 0.1, 0.04, glaze(dye));
}

/// A line of dyed lengths hung to dry between two posts.
fn drying_line(q: &mut Quarter, a: Vec3, b: Vec3, h: SeededHash, key: u32, distant: bool) {
	let d = b - a;
	let len = d.xz().length();
	let top = 3.3;
	q.section(a, d.x.atan2(d.z), |q| {
		for z in [0., len] {
			q.block(v(0., top * 0.5, z), v(0.16, top + 0.2, 0.16), tone(OAK, distant));
		}
		q.block(v(0., top, len * 0.5), v(0.07, 0.07, len), tone(OAK, distant));
		let n = ((len - 0.6) / 1.25).floor().max(1.) as u32;
		let pitch = (len - 0.6) / n as f32;
		let base = (h.unit(key) * 6.) as usize;
		for i in 0..n {
			let drop = 1.5 + h.unit(key + 3 + i) * 1.2;
			let dye = DYES[(base + (i as usize / 2)) % DYES.len()];
			let z = 0.3 + (i as f32 + 0.5) * pitch;
			q.block(
				v(0., top - drop * 0.5, z),
				v(0.05, drop, pitch - 0.14),
				tone(cloth(dye), distant),
			);
			if !distant {
				q.block(v(0., top - drop + 0.16, z), v(0.07, 0.08, pitch - 0.14), cloth(0xecd3a0));
			}
		}
	});
}

/// Timber hoist with a jib reaching toward -Z.
fn hoist(q: &mut Quarter, at: Vec3, yaw: f32, height: f32, reach: f32, distant: bool) {
	q.section(at, yaw, |q| {
		q.block(v(0., 0.4, 0.), v(1.3, 0.8, 1.3), tone(BASALT, distant));
		q.block(v(0., height * 0.5, 0.), v(0.42, height, 0.42), tone(OAK, distant));
		let tip = v(0., height + 0.8, -reach);
		q.beam(v(0., height - 1.4, 0.), tip, 0.3, tone(CEDAR, distant));
		q.beam(v(0., height, 0.), tip, 0.08, tone(IRON, distant));
		if !distant {
			q.block(v(0., height - 1.4, 0.), v(0.56, 0.2, 0.56), COPPER);
			q.torus(tip, 0.3, 0.06, Quat::from_rotation_z(FRAC_PI_2), COPPER);
			let hang = height * 0.45;
			q.block(tip - Vec3::Y * hang * 0.5, v(0.04, hang, 0.04), IRON);
			q.block(tip - Vec3::Y * (hang + 0.4), v(0.9, 0.8, 0.9), CEDAR);
			q.block(tip - Vec3::Y * (hang + 0.4), v(0.94, 0.1, 0.94), IRON);
		}
	});
}

/// A moored barge lying along local Z.
fn barge(q: &mut Quarter, at: Vec3, yaw: f32, len: f32, h: SeededHash, distant: bool) {
	let paint = pick(h, 3, &[0x2f5d62, 0x7c3a2c, 0x34405a, 0x4f5f3a]);
	q.section(at, yaw, |q| {
		let body = len - 3.;
		q.block(v(0., 0.15, 0.), v(3.2, 0.9, body), tone(OAK, distant));
		q.block(v(0., 0.62, 0.), v(3.3, 0.16, body), tone(lacquer(paint), distant));
		for s in [-1., 1.] {
			q.rot(
				v(0., 0.15, s * body * 0.5),
				v(2.26, 0.88, 2.26),
				Quat::from_rotation_y(PI * 0.25),
				tone(OAK, distant),
			);
		}
		let cabin = body * 0.5 - 1.8;
		q.block(v(0., 1.4, cabin), v(2.5, 1.6, 2.8), tone(lacquer(paint), distant));
		q.vault(v(0., 2.2, cabin), v(2.7, 0.5, 3.1), tone(glaze(0xd8c39a), distant));
		let load = body - 4.6;
		if h.unit(5) < 0.5 {
			q.vault(v(0., 0.7, -1.6), v(2.6, 0.9, load), tone(cloth(pick(h, 6, &DYES)), distant));
		} else {
			for i in 0..((load / 1.6) as i32) {
				let z = -body * 0.5 + 1.2 + i as f32 * 1.6;
				q.block(v(0., 1.1, z), v(2.2, 0.8, 1.3), tone(CEDAR, distant));
			}
		}
		if !distant {
			for s in [-1., 1.] {
				q.block(v(s * 1.26, 1.55, cabin), v(0.05, 0.5, 1.6), LAMP);
			}
			q.cylinder(v(0.7, 2.9, cabin + 0.6), 0.1, 1.0, IRON);
		}
	});
}

fn reeds(q: &mut Quarter, at: Vec3, spread: f32, h: SeededHash, count: u32) {
	for i in 0..count {
		let a = h.unit(100 + i * 3) * TAU;
		let r = spread * h.unit(101 + i * 3).sqrt();
		let tall = 0.7 + h.unit(102 + i * 3) * 0.8;
		let p = at + v(a.cos() * r, tall * 0.8, a.sin() * r);
		q.blade(
			p,
			v(0.16, tall, 0.16),
			Quat::from_rotation_y(a) * Quat::from_rotation_z(0.18),
			matte([0x6f8a45, 0x8c9a4e, 0x557a44, 0xa39a58][i as usize % 4]),
		);
		if i % 5 == 0 {
			q.block(p + Vec3::Y * tall * 0.9, v(0.09, 0.3, 0.09), matte(0x5b3b29));
		}
	}
}

fn shrub(q: &mut Quarter, at: Vec3, r: f32, i: u32) {
	q.foliage(
		at + Vec3::Y * r * 0.6,
		v(r, r * 0.75, r),
		Quat::from_rotation_y(i as f32 * 2.1),
		[0x4f7a45, 0x6d8c4c, 0x3d6a4c][i as usize % 3],
	);
}

/// Plant a tree, or its cheap stand-in for the distant mesh.
fn tree(q: &mut Quarter, at: Vec3, distant: bool) {
	if distant {
		q.block(at + Vec3::Y * 2.2, v(0.4, 4.4, 0.4), 0x5b3b29);
		q.ball(at + Vec3::Y * 5., v(2.6, 2.1, 2.6), 0x5f8a4e);
		q.ball(at + v(1., 6.2, 0.6), v(1.8, 1.5, 1.8), 0x8aa85a);
	} else {
		let p = q.point(at);
		q.trees.push(p);
	}
}

/// Ten stops out and back along a straight walk.
fn circuit(a: Vec3, b: Vec3, offset: f32) -> [Vec3; 10] {
	let side = (b - a).normalize_or_zero().cross(Vec3::Y) * offset;
	std::array::from_fn(|i| {
		if i < 5 {
			a.lerp(b, i as f32 / 4.) + side
		} else {
			a.lerp(b, (9 - i) as f32 / 4.) - side
		}
	})
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CanalForm {
	/// One attached row of merchant houses between a quay and an inland lane.
	Frontage,
	/// Merchant courtyard with offset gates and an upper gallery.
	Court,
	/// Inhabited gatehouses flanking the approach to a bridge.
	Bridgehead,
	/// Bonded store with a loading hall and counting house.
	Warehouse,
	/// Dye Mill on its own race, with vats and a drying yard.
	DyeWorks,
	/// Detached waterside homes among gardens.
	Homes,
	/// Inland block of three rows cut by a crooked passage.
	Mews,
	/// Shops standing on a settlement-owned bridge deck.
	BridgeShops,
}

/// Address of one canal development. `span` is the half width in metres
/// and `rank` (0 fringe .. 3 core) sets the number of storeys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CanalBlock {
	pub form: CanalForm,
	pub span: u8,
	pub rank: u8,
}

impl CanalBlock {
	/// Drop from a quay to the water it serves.
	pub const RACE_DROP: f32 = 1.0;
	/// Local Z of the public walk crossing a dye works behind its mill.
	pub const MILL_WALK: f32 = 2.2;

	pub fn new(form: CanalForm, rank: u8) -> Self {
		let span = match form {
			CanalForm::Frontage => 20,
			CanalForm::Court => 22,
			CanalForm::Bridgehead => 19,
			CanalForm::Warehouse => 14,
			CanalForm::DyeWorks => 20,
			CanalForm::Homes => 20,
			CanalForm::Mews => 24,
			CanalForm::BridgeShops => 12,
		};
		Self { form, span, rank: rank.min(3) }
	}

	/// Stretch a frontage or a run of bridge shops to fill a measured gap.
	pub fn with_span(self, half: f32) -> Self {
		let (lo, hi) = match self.form {
			CanalForm::Frontage => (8., 30.),
			CanalForm::BridgeShops => (4., 30.),
			_ => return self,
		};
		Self { span: half.floor().clamp(lo, hi) as u8, ..self }
	}

	pub fn half(self) -> Vec2 {
		let depth = match self.form {
			CanalForm::Frontage => 7.,
			CanalForm::Court => 20.,
			CanalForm::Bridgehead => 8.,
			CanalForm::Warehouse => 11.,
			CanalForm::DyeWorks => 14.,
			CanalForm::Homes => 12.,
			CanalForm::Mews => 21.,
			CanalForm::BridgeShops => 4.5,
		};
		vec2(f32::from(self.span), depth)
	}

	/// Walkable public routes through the block in local metres. The first
	/// route enters from the principal approach.
	pub fn routes(self, seed: u32) -> Vec<Vec<Vec3>> {
		blocks::Layout::new(self, seed).routes
	}

	/// Local XZ of the principal entrance on the block edge.
	pub fn entrance(self, seed: u32) -> Vec2 {
		blocks::Layout::new(self, seed)
			.routes
			.first()
			.and_then(|r| r.first())
			.map_or(vec2(0., -self.half().y), |p| p.xz())
	}

	/// Route from outside the first house through its ground floor and up
	/// the stairs to its first loft, when the block has houses.
	pub fn visit(self, seed: u32) -> Vec<Vec3> {
		blocks::Layout::new(self, seed).visit()
	}

	/// Ground-floor route through the first through house, quay to inland.
	pub fn through(self, seed: u32) -> Vec<Vec3> {
		blocks::Layout::new(self, seed).through()
	}

	pub(in crate::quarters) fn build(self, seed: u32, distant: bool) -> Quarter {
		blocks::Layout::new(self, seed).build(distant)
	}
}
