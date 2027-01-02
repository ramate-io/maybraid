//! Masonry, stairs and street furniture shared across the hillside kit.
use super::*;
pub(super) use crate::quarters::{
	bazaar::crown as saffron_kit,
	courts::crown as furniture_kit,
	hollow::crown::{Dress, Lot, Register},
	modern::loom::crown::{self as loom_kit, Cluster, Spire},
	sanctuary::crown as shrine_kit,
};
use {furniture_kit as street, saffron_kit as souk, shrine_kit as shrine};

/// Steepest grade of a public flight.
pub(super) const GRADE: f32 = 0.46;

/// Run needed to climb `rise` on a public flight.
pub(super) fn run_for(rise: f32) -> f32 {
	(rise / GRADE).max(3.)
}

/// Depth of every footing below the low street.
pub(super) const FOOT: f32 = -16.;

pub(super) const FLAGS: u32 = Finish::StreetFlags.tint(0xc4ab8c);
pub(super) const PAVE: u32 = Finish::MarketFlags.tint(0xcbb08e);
pub(super) const WALL: u32 = ashlar(0x9c8a78);
pub(super) const DARKWALL: u32 = basalt(0x6e625c);
pub(super) const COPE: u32 = stone(0xd8c6a8);
pub(super) const IVORY: u32 = ashlar(0xe0c8a4);
pub(super) const TIMBER: u32 = wood(0x4e342a);
pub(super) const OAK: u32 = wood(0x93613f);
pub(super) const BRONZE: u32 = brass(0xc8954e);
pub(super) const IRON: u32 = alloy(0x2e3a3e);
pub(super) const TEAL: u32 = glaze(0x2a6462);
pub(super) const COBALT: u32 = tile(0x2c4a78);
pub(super) const CLAY: u32 = tile(0xa65a3c);
pub(super) const WATER: u32 = Finish::Pool.tint(0x2f8a8c);
pub(super) const FALL: u32 = Finish::Spill.tint(0x9fd4d8);
pub(super) const LAMP: u32 = glow(0xffc27a);
pub(super) const PANE: u32 = glaze(0x26383f);
pub(super) const TURF: u32 = matte(0x6f8244);
pub(super) const DYES: [u32; 5] = [0xa33b34, 0x2a6e6a, 0xd99b47, 0x3a4a72, 0x8a3a5a];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
	Plan,
	Far,
	Near,
}

pub(super) struct Kit<'a> {
	pub q: &'a mut Quarter,
	pub block: CrownBlock,
	pub seed: u32,
	pub h: SeededHash,
	pub mode: Mode,
	pub hand: f32,
	pub plan: CrownPlan,
	pub homes: Register,
	plan_walk: Option<[Vec3; 2]>,
}

impl<'a> Kit<'a> {
	pub fn new(q: &'a mut Quarter, block: CrownBlock, seed: u32, mode: Mode) -> Self {
		Self {
			q,
			block,
			seed,
			h: SeededHash::new(seed),
			mode,
			hand: block.hand(),
			plan: CrownPlan::default(),
			homes: Register::default(),
			plan_walk: None,
		}
	}

	pub fn finish(mut self) -> CrownPlan {
		// The first resident circuit also hosts the block's Kin.
		if self.near() && self.q.public_walk.is_none() {
			if let Some(w) = self.plan_walk {
				self.q.public_walk = Some(w);
			}
		}
		if self.mode != Mode::Plan {
			let homes = std::mem::take(&mut self.homes);
			homes.finish(self.q, self.seed, self.mode == Mode::Far);
		}
		self.plan
	}

	pub fn near(&self) -> bool {
		self.mode == Mode::Near
	}
	pub fn far(&self) -> bool {
		self.mode == Mode::Far
	}
	pub fn drawn(&self) -> bool {
		self.mode != Mode::Plan
	}
	pub fn lot(&self, i: u32) -> SeededHash {
		SeededHash::new(self.seed.wrapping_mul(31).wrapping_add(i.wrapping_mul(7919) + 17))
	}
	pub fn x(&self, x: f32) -> f32 {
		x * self.hand
	}
	pub fn p(&self, x: f32, y: f32, z: f32) -> Vec3 {
		v(x * self.hand, y, z)
	}
	/// Yaw that turns local -Z (a home's door) toward direction `out`.
	pub fn facing(out: Vec2) -> f32 {
		(-out.x).atan2(-out.y)
	}

	pub fn route(&mut self, name: &'static str, indoor: bool, points: &[Vec3]) {
		self.plan.routes.push(CrownRoute { name, points: points.to_vec(), indoor });
	}
	pub fn view(&mut self, name: &'static str, eye: Vec3, target: Vec3) {
		self.plan.views.push(View { name, eye, target, fov: 1.2 });
	}
	pub fn door(&mut self, outside: Vec3, inside: Vec3) {
		self.plan.doors.push([outside, inside]);
	}
	pub fn top(&mut self, y: f32) {
		self.plan.top = self.plan.top.max(y);
	}

	/// Solid masonry terrace between two corners, paved at `y`.
	pub fn terrace(&mut self, a: Vec2, b: Vec2, y: f32) {
		self.terrace_with(a, b, y, FLAGS);
	}
	pub fn terrace_with(&mut self, a: Vec2, b: Vec2, y: f32, top: u32) {
		let (min, max) = (a.min(b), a.max(b));
		let size = max - min;
		if size.min_element() < 0.05 {
			return;
		}
		self.plan.terraces.push(CrownTerrace { min, max, y });
		if !self.drawn() {
			return;
		}
		let c = (min + max) * 0.5;
		let cap = 0.3;
		self.q.block(v(c.x, y - cap * 0.5, c.y), v(size.x, cap, size.y), top);
		let body = y - cap - FOOT;
		self.q
			.block(v(c.x, FOOT + body * 0.5, c.y), v(size.x - 0.04, body, size.y - 0.04), WALL);
	}
	/// Mirrored terrace in layout coordinates.
	pub fn deck(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, y: f32) {
		let (a, b) = (vec2(self.x(x0), z0), vec2(self.x(x1), z1));
		self.terrace(a, b, y);
	}

	/// Mirrored solid box in layout coordinates.
	#[allow(clippy::too_many_arguments)]
	pub fn slab(&mut self, x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32, c: u32) {
		if self.drawn() {
			let (a, b) = (self.x(x0), self.x(x1));
			cuboid(self.q, v(a, y0, z0), v(b, y1, z1), c);
		}
	}

	pub fn flight(&mut self, a: Vec3, b: Vec3, width: f32) {
		if self.drawn() {
			flight(self.q, a, b, width, Some(FOOT), self.far());
		}
	}
	pub fn rail(&mut self, a: Vec3, b: Vec3) {
		if self.drawn() {
			parapet(self.q, a, b, self.far());
		}
	}
	pub fn home(&mut self, at: Vec3, out: Vec2, half: Vec2, lofts: u8, dress: Dress) {
		let yaw = Self::facing(out);
		let o = v(out.x, 0., out.y);
		self.door(at + o * (half.y + 1.2), at + o * (half.y - 0.5));
		self.top(at.y + 2.82 + f32::from(lofts) * 2.8 + 2.);
		if self.drawn() {
			self.homes.add(Lot::new(at, yaw, half, lofts, dress));
		}
	}
	pub fn tree(&mut self, at: Vec3) {
		match self.mode {
			Mode::Near => self.q.trees.push(at),
			Mode::Far => far_tree(self.q, at),
			Mode::Plan => {}
		}
	}
	pub fn prop(&mut self, at: Vec3, yaw: f32, build: impl FnOnce(&mut Quarter)) {
		if self.near() {
			self.q.section(at, yaw, build);
		}
	}
	pub fn lamp(&mut self, at: Vec3) {
		self.prop(at, 0., street::lamp_post);
	}
	pub fn stall(&mut self, at: Vec3, yaw: f32, i: u32) {
		let k = self.lot(900 + i);
		self.prop(at, yaw, |q| souk::booth(q, k, i as usize));
	}
	pub fn walk(&mut self, a: Vec3, b: Vec3, spread: f32) {
		if self.near() {
			if self.plan_walk.is_none() && self.block.rank >= 2 && a.distance(b) > 16. {
				self.plan_walk = Some([a, b]);
			}
			self.q.court_walks.push(circuit(a, b, spread));
		}
	}
	pub fn light(&mut self, at: Vec3) {
		if self.near() {
			self.q.light(at, 0xffc98a, 5000., 9.);
		}
	}
	/// Closed masonry volume with windows. Decorative above its ground floor.
	pub fn massing(&mut self, a: Vec3, b: Vec3, tone: u32, roof: Roof) {
		self.top(a.y.max(b.y) + 2.);
		if self.drawn() {
			let k = self.lot((a.x * 7. + a.z * 13.).abs() as u32);
			massing(self.q, a, b, tone, roof, k, self.far());
		}
	}
	pub fn drum(&mut self, at: Vec3, out: Vec2, levels: u32, main: bool) {
		let o = v(out.x, 0., out.y);
		self.door(at + o * 6.2, at + o * 3.9);
		self.top(at.y + levels as f32 * shrine::DRUM_STOREY + 16.);
		if self.drawn() {
			let vanes = self.h.unit(77) < 0.35;
			shrine::drum(self.q, at, out.x.atan2(out.y), levels, vanes, main, self.h, self.far());
		}
	}
	pub fn tower(
		&mut self,
		c: &mut Cluster,
		spire: Spire,
		at: Vec3,
		out: Vec2,
		levels: u8,
		i: u32,
	) {
		let o = v(out.x, 0., out.y);
		let d = spire.half().1;
		self.door(at + o * (d + 1.6), at + o * (d - 1.2));
		self.top(at.y + f32::from(levels) * Cluster::STOREY + 8.);
		if self.drawn() {
			c.add(self.q, spire, at, out.x.atan2(out.y), levels, self.lot(300 + i));
		}
	}
}

pub(super) fn circuit(a: Vec3, b: Vec3, spread: f32) -> [Vec3; 10] {
	let side = (b - a).with_y(0.).normalize_or_zero().cross(Vec3::Y) * spread;
	std::array::from_fn(|i| {
		let t = (if i < 5 { i } else { 9 - i }) as f32 / 4.;
		a.lerp(b, t) + if i < 5 { side } else { -side }
	})
}

pub(super) fn cuboid(q: &mut Quarter, a: Vec3, b: Vec3, c: u32) {
	let size = (b - a).abs();
	if size.min_element() > 0.001 {
		q.block((a + b) * 0.5, size, c);
	}
}

/// Pitched slab whose top face runs from `a` to `b`.
pub(super) fn incline(q: &mut Quarter, a: Vec3, b: Vec3, width: f32, thick: f32, c: u32) {
	let d = b - a;
	let run = d.xz().length();
	if run < 0.01 {
		return;
	}
	let r = Quat::from_rotation_y(d.x.atan2(d.z)) * Quat::from_rotation_x(-d.y.atan2(run));
	q.rot(a.midpoint(b) - r * Vec3::Y * (thick * 0.5), v(width, thick, d.length()), r, c);
}

/// A flight of stone steps from `a` up to `b`. Thin treads dress a smooth
/// structural ramp, so the walker climbs an even grade in either direction.
pub(super) fn flight(q: &mut Quarter, a: Vec3, b: Vec3, width: f32, foot: Option<f32>, far: bool) {
	let (a, b) = if a.y <= b.y { (a, b) } else { (b, a) };
	let d = b - a;
	let run = d.xz().length();
	if run < 0.05 {
		return;
	}
	let yaw = d.x.atan2(d.z);
	if let Some(foot) = foot {
		// Carry the flight on solid masonry down to the footing.
		let n = (run / 2.).ceil().max(1.) as usize;
		q.section(a.with_y(0.), yaw, |q| {
			for i in 0..n {
				let len = run / n as f32;
				let top = a.y + d.y * i as f32 / n as f32 - 0.1;
				q.block(
					v(0., (top + foot) * 0.5, len * (i as f32 + 0.5)),
					v(width - 0.04, top - foot, len),
					WALL,
				);
			}
		});
	}
	if d.y < 0.05 {
		q.section(a, yaw, |q| q.block(v(0., -0.2, run * 0.5), v(width, 0.4, run), FLAGS));
		return;
	}
	if far {
		incline(q, a, b, width, 0.6, 0xb9a184);
		return;
	}
	let n = (d.y / 0.19).ceil().max(1.) as usize;
	let (rise, tread) = (d.y / n as f32, run / n as f32);
	// The ramp joins both landings without a lip.
	q.ramps.push(CrownRamp { a: q.point(a), b: q.point(b), width });
	let t = CrownRamp::TREAD;
	q.section(a, yaw, |q| {
		for i in 0..n {
			let y = rise * (i + 1) as f32;
			let c = if i % 6 == 5 { PAVE } else { FLAGS };
			q.block(v(0., y - t * 0.5, tread * (i as f32 + 0.5)), v(width - 0.1, t, tread), c);
		}
	});
}

/// Low stone parapet with a pale coping.
pub(super) fn parapet(q: &mut Quarter, a: Vec3, b: Vec3, far: bool) {
	let d = b - a;
	let len = d.xz().length();
	if len < 0.3 {
		return;
	}
	let r = Quat::from_rotation_y(d.x.atan2(d.z)) * Quat::from_rotation_x(-d.y.atan2(len));
	let mid = a.midpoint(b);
	q.rot(mid + Vec3::Y * 0.45, v(0.32, 1.0, d.length()), r, WALL);
	if !far {
		q.rot(mid + Vec3::Y * 1.0, v(0.44, 0.12, d.length()), r, COPE);
	}
}

pub(super) fn far_tree(q: &mut Quarter, at: Vec3) {
	q.block(at + Vec3::Y * 2., v(0.45, 4., 0.45), 0x5b3b29);
	q.ball(at + Vec3::Y * 5., v(2.7, 2.3, 2.7), 0x6f9448);
	q.ball(at + v(1., 6.3, 0.6), v(1.9, 1.6, 1.9), 0x9bb85e);
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Roof {
	Flat,
	Gable,
	Hip,
}

pub(super) const TONES: [u32; 6] = [0xe3d2b4, 0xcfa77e, 0xd9c3a5, 0xb98a6a, 0xc9c6b4, 0xd8b48c];

/// Closed infill volume. These close party lines and carry upper terraces.
pub(super) fn massing(
	q: &mut Quarter,
	a: Vec3,
	b: Vec3,
	tone: u32,
	roof: Roof,
	k: SeededHash,
	far: bool,
) {
	let (lo, hi) = (a.min(b), a.max(b));
	let size = hi - lo;
	if size.min_element() < 0.5 {
		return;
	}
	let c = (lo + hi) * 0.5;
	let wall = Finish::WornLime.tint(tone);
	q.block(c, size, wall);
	let floors = (size.y / 3.2).floor().max(1.) as usize;
	let pitch = size.y / floors as f32;
	let dye = DYES[(k.unit(5) * 4.99) as usize];
	for f in 0..floors {
		let y = lo.y + (f as f32 + 0.55) * pitch;
		if far {
			q.block(v(c.x, y, c.z), v(size.x + 0.12, pitch * 0.42, size.z * 0.75), 0x3a4448);
			q.block(v(c.x, y, c.z), v(size.x * 0.75, pitch * 0.42, size.z + 0.12), 0x3a4448);
			continue;
		}
		q.block(
			v(c.x, lo.y + f as f32 * pitch + 0.08, c.z),
			v(size.x + 0.16, 0.16, size.z + 0.16),
			TIMBER,
		);
		for (span, depth, yaw) in [(size.x, size.z, 0.), (size.z, size.x, FRAC_PI_2)] {
			let bays = (span / 7.).round().max(1.);
			let w = span / bays;
			q.section(v(c.x, y, c.z), yaw, |q| {
				for i in 0..bays as usize {
					let x = -span * 0.5 + w * (i as f32 + 0.5);
					for s in [-1., 1.] {
						let z = s * depth * 0.5;
						q.instance(
							Form::Arcade(Arcade::Rear),
							v(x, 0., z),
							v(w - 0.4, pitch * 0.6, 0.3),
							Quat::IDENTITY,
							PANE,
						);
						q.instance(
							Form::Arcade(Arcade::Shutters),
							v(x, 0., z + s * 0.06),
							v(w - 0.4, pitch * 0.55, 0.2),
							Quat::IDENTITY,
							wood(dye),
						);
					}
				}
			});
		}
	}
	let top = v(c.x, hi.y, c.z);
	let slate = [0x34404e, 0x2f4f52, 0x7a4636, 0x454a58][(k.unit(9) * 3.99) as usize];
	match roof {
		Roof::Flat => {
			q.block(top + Vec3::Y * 0.12, v(size.x + 0.4, 0.3, size.z + 0.4), COPE);
			for s in [-1., 1.] {
				q.block(top + v(0., 0.6, s * size.z * 0.5), v(size.x, 0.8, 0.25), wall);
				q.block(top + v(s * size.x * 0.5, 0.6, 0.), v(0.25, 0.8, size.z), wall);
			}
		}
		Roof::Gable => {
			let long_x = size.x >= size.z;
			let (len, span) = if long_x { (size.x, size.z) } else { (size.z, size.x) };
			let run = span * 0.5 + 0.4;
			let rise = (span * 0.28).min(4.);
			q.section(top, if long_x { 0. } else { FRAC_PI_2 }, |q| {
				for s in [-1., 1.] {
					q.rot(
						v(0., rise * 0.5, s * run * 0.5),
						v(len + 0.5, 0.3, run.hypot(rise) + 0.2),
						Quat::from_rotation_x(s * rise.atan2(run)),
						Finish::Slate.tint(slate),
					);
				}
				for j in 0..3 {
					let t = (j as f32 + 0.5) / 3.;
					q.block(v(0., rise * t, 0.), v(len, rise / 3., span * (1. - t)), wall);
				}
			});
		}
		Roof::Hip => {
			let rise = (size.x.min(size.z) * 0.3).clamp(1.6, 4.);
			if far {
				q.batter(
					top + Vec3::Y * rise * 0.4,
					v(size.x + 0.8, rise * 0.8, size.z + 0.8),
					0.45,
					slate,
				);
			} else {
				q.giwa(top, size.x + 1., size.z + 1., rise, slate);
			}
		}
	}
}

/// Shade canopy on four posts.
pub(super) fn pergola(q: &mut Quarter, at: Vec3, half: Vec2, dye: u32, far: bool) {
	q.section(at, 0., |q| {
		for sx in [-1., 1.] {
			for sz in [-1., 1.] {
				q.block(v(sx * half.x, 1.6, sz * half.y), v(0.24, 3.2, 0.24), TIMBER);
			}
			q.block(v(sx * half.x, 3.2, 0.), v(0.2, 0.24, 2. * half.y + 0.4), TIMBER);
		}
		if far {
			q.block(v(0., 3.3, 0.), v(2. * half.x, 0.1, 2. * half.y), dye);
		} else {
			q.arc_sail(
				v(0., 3.35, -half.y),
				v(0., 3.35, half.y),
				2. * half.x,
				0.45,
				Finish::Sailcloth.tint(dye),
			);
		}
	});
}

/// Covered gateway spanning local X, passage along Z.
pub(super) fn gateway(q: &mut Quarter, half: f32, clear: f32, depth: f32, tone: u32, far: bool) {
	let wall = Finish::WornLime.tint(tone);
	for s in [-1., 1.] {
		q.block(v(s * (half + 0.4), clear * 0.5, 0.), v(0.8, clear, depth), IVORY);
	}
	q.block(v(0., clear + 1.7, 0.), v(2. * half + 1.6, 3.4, depth), wall);
	q.block(v(0., clear + 3.5, 0.), v(2. * half + 2.2, 0.3, depth + 0.6), TIMBER);
	if far {
		q.batter(v(0., clear + 4.4, 0.), v(2. * half + 2.4, 1.6, depth + 0.8), 0.5, 0x34404e);
		return;
	}
	q.giwa(v(0., clear + 3.6, 0.), 2. * half + 2.8, depth + 1.4, 2., 0x34404e);
	for s in [-1., 1.] {
		let z = s * depth * 0.5;
		q.arc(v(0., clear - 0.9, z), v(half, 1.1, 0.4), Quat::IDENTITY, 180, 80, COPE);
		q.instance(
			Form::Arcade(Arcade::Rear),
			v(0., clear + 1.8, z),
			v(2. * half, 1.9, 0.3),
			Quat::IDENTITY,
			PANE,
		);
		q.instance(
			Form::Arcade(Arcade::Frame),
			v(0., clear + 1.8, z + s * 0.1),
			v(2. * half, 1.9, 0.2),
			Quat::IDENTITY,
			BRONZE,
		);
	}
	q.ball(v(0., clear - 0.3, 0.), Vec3::splat(0.22), LAMP);
}
