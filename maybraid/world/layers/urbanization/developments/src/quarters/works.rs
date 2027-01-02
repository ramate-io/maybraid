//! Meridian Works. Reusable industrial and residential developments for a
//! shipbuilding capital, with the freight cuts, bridges and supply arcades
//! that join them. Local -Z faces the public street and +Z the service side.
use super::*;
use bevy_math::{vec2, vec3 as v, Vec2, Vec3Swizzles};

#[cfg(test)]
mod checks;
mod civic;
mod hall;
mod homes;
mod links;
mod lots;
mod yard;

pub use links::{WorksLink, WorksSpan};
pub use lots::{WorksLot, WorksUse};

const IRON: u32 = alloy(0x27343b);
const STEEL: u32 = alloy(0x4a5a62);
const TEAL: u32 = alloy(0x327075);
const SAFETY: u32 = alloy(0xe48332);
const COPPER: u32 = brass(0xc38349);
const BONE: u32 = Finish::Cast.tint(0xdcc5a2);
const CONCRETE: u32 = Finish::Cast.tint(0xa89c8c);
const SLATE: u32 = Finish::Slate.tint(0x354456);
const ROOF: u32 = Finish::Slate.tint(0x2c4a52);
const PLINTH: u32 = basalt(0x5a4e4c);
const BRICK: u32 = ashlar(0x9a5640);
const RUST: u32 = Finish::Enamel.tint(0x9d4934);
const GLASS: u32 = Finish::Window.tint(0x1f3440);
const LAMP: u32 = glow(0xffc47a);
const OPAL: u32 = glow(0x9cded9);
const FORGE: u32 = glow(0xff7a32);
const APRON: u32 = Finish::StreetFlags.tint(0x8f857a);
const SETTS: u32 = Finish::StreetFlags.tint(0xa08a74);
const TIMBER: u32 = wood(0x7a4a32);
const WATER: u32 = Finish::Pool.tint(0x2f7f86);
const LAWN: u32 = matte(0x6a8442);

/// One development of the works vocabulary. The payload of the housing
/// variants is the typical number of inhabited upper floors, 1 to 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorksBlock {
	/// Long shipbuilding nave with a gallery and three independent gates.
	Assembly,
	/// Shorter repair bay on the same structural system.
	Repair,
	/// Open freight yard under a travelling gantry.
	Yard,
	/// Two-level transfer station between freight and passenger routes.
	Interchange,
	/// Quench house and header tank at the end of the supply arcade.
	Cistern,
	/// Attached workers' houses with a rear service alley.
	Terrace(u8),
	/// Rented rooms around a shared wash court.
	Court(u8),
	/// Covered food market for the shift change.
	Market,
	/// Administrative towers over a public concourse.
	Offices(u8),
	/// Small workshops with shop doors in front and loading doors behind.
	Workshops,
	/// The older foundry that splits the market street.
	Foundry,
	/// Paired and detached garden houses.
	Suburb,
	/// A short run of attached houses for leftover frontage.
	Row(u8),
	/// Meridian's launch vault with a freight gate onto its deck.
	Vault,
}

impl WorksBlock {
	/// Freight gate on the vault deck, in vault coordinates.
	pub const VAULT_GATE: Vec3 = Vec3::new(meridian::FREIGHT_GATE, 2., 32.);
	/// Where the vault's approach stair meets the surrounding ground.
	pub const VAULT_STAIR: Vec3 = Vec3::new(0., 0., 67.2);

	pub const ALL: [Self; 13] = [
		Self::Row(3),
		Self::Assembly,
		Self::Repair,
		Self::Yard,
		Self::Interchange,
		Self::Cistern,
		Self::Terrace(3),
		Self::Court(3),
		Self::Market,
		Self::Offices(8),
		Self::Workshops,
		Self::Foundry,
		Self::Suburb,
	];

	pub fn half(self) -> Vec2 {
		match self {
			Self::Assembly => vec2(26., 40.),
			Self::Repair => vec2(24., 30.),
			Self::Yard => vec2(24., 30.),
			Self::Interchange => vec2(24., 28.),
			Self::Cistern => vec2(18., 18.),
			Self::Terrace(_) | Self::Court(_) | Self::Market | Self::Offices(_) => vec2(24., 24.),
			Self::Workshops => vec2(24., 20.),
			Self::Foundry => vec2(11., 13.),
			Self::Suburb => vec2(24., 22.),
			Self::Row(_) => vec2(12., 9.),
			Self::Vault => QuarterKind::Meridian.reservation(),
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Self::Assembly => "Assembly hall",
			Self::Repair => "Repair hall",
			Self::Yard => "Freight yard",
			Self::Interchange => "Interchange",
			Self::Cistern => "Quench house",
			Self::Terrace(_) => "Workers' terrace",
			Self::Court(_) => "Workers' court",
			Self::Market => "Shift market",
			Self::Offices(_) => "Offices",
			Self::Workshops => "Workshops",
			Self::Foundry => "Old foundry",
			Self::Suburb => "Garden suburb",
			Self::Row(_) => "Infill row",
			Self::Vault => "Launch vault",
		}
	}

	pub fn industrial(self) -> bool {
		matches!(
			self,
			Self::Assembly
				| Self::Repair
				| Self::Yard | Self::Interchange
				| Self::Cistern
				| Self::Vault
		)
	}

	/// Extra reach so the far corners of a long hall gain collision as
	/// early as the corners of an ordinary 48 m housing block.
	pub fn reach(self) -> f32 {
		(self.half().length() - 40.).max(0.) + if self.industrial() { 20. } else { 0. }
	}

	/// Independent ground-level exits on the edge of the reservation.
	/// The first is the public entrance.
	pub fn gates(self) -> Vec<Vec2> {
		let h = self.half();
		let front = vec2(0., -h.y);
		let back = vec2(0., h.y);
		match self {
			Self::Assembly | Self::Repair => hall::Nave::new(self).gates(),
			Self::Terrace(_) => homes::terrace_gates(),
			Self::Court(_) => vec![front, back, vec2(h.x, 0.), vec2(-h.x, 0.)],
			Self::Market | Self::Interchange | Self::Yard | Self::Offices(_) => vec![front, back],
			Self::Workshops => vec![front, back],
			Self::Foundry => vec![front, back],
			Self::Cistern | Self::Suburb | Self::Row(_) => vec![front],
			Self::Vault => vec![Self::VAULT_STAIR.xz(), Self::VAULT_GATE.xz()],
		}
	}

	/// A walk through the development from its public gate, up to its
	/// highest public floor and out through another gate where one exists.
	pub fn route(self, seed: u32) -> Vec<Vec3> {
		match self {
			Self::Assembly | Self::Repair => hall::Nave::new(self).route(),
			Self::Interchange => civic::interchange_route(),
			Self::Terrace(_) => homes::terrace_route(self, seed),
			Self::Court(_) => homes::court_route(self, seed),
			Self::Suburb | Self::Row(_) => homes::through_route(self, seed),
			Self::Workshops => homes::workshop_route(),
			Self::Foundry => homes::foundry_route(),
			Self::Cistern => vec![v(0., 0., -17.5), v(0., 0., -9.)],
			Self::Vault => vec![
				Self::VAULT_GATE,
				v(Self::VAULT_GATE.x, 2., 28.),
				v(0., 2., 28.),
				v(0., 2., -40.),
			],
			_ => {
				let d = self.half().y - 0.5;
				vec![v(0., 0., -d), v(0., 0., d)]
			}
		}
	}

	/// From the street up the stairs to an inhabited upper room.
	pub fn climb(self, seed: u32) -> Vec<Vec3> {
		let lots = homes::lots(self, seed);
		let Some(lot) = lots.iter().find(|l| l.rear && !l.corner).or(lots.first()) else {
			return Vec::new();
		};
		let mut path = lot.climb();
		path.insert(0, path[0].with_z(-self.half().y + 0.5));
		path
	}

	pub(super) fn build(self, seed: u32, far: bool) -> Quarter {
		if self == Self::Vault {
			return meridian::gated(seed);
		}
		let mut q = Quarter::default();
		let h = self.half();
		let ground = match self {
			Self::Suburb => LAWN,
			_ if self.industrial() => APRON,
			_ => SETTS,
		};
		let mut k = Kit { q: &mut q, far, h: SeededHash::new(seed), seed };
		k.slab(-h.x, h.x, -h.y, h.y, 0., 9., ground);
		match self {
			Self::Assembly | Self::Repair => hall::Nave::new(self).build(&mut k),
			Self::Yard => yard::build(&mut k),
			Self::Cistern => yard::cistern(&mut k),
			Self::Interchange => civic::interchange(&mut k),
			Self::Market => civic::market(&mut k),
			Self::Offices(n) => civic::offices(&mut k, n),
			Self::Terrace(n) => homes::terrace(&mut k, n),
			Self::Court(n) => homes::court(&mut k, n),
			Self::Workshops => homes::workshops(&mut k),
			Self::Foundry => homes::foundry(&mut k),
			Self::Suburb => homes::suburb(&mut k),
			Self::Row(n) => homes::infill(&mut k, n),
			Self::Vault => (),
		}
		if far {
			q.lamps.clear();
			q.views.clear();
			q.details.clear();
			q.court_walks.clear();
			q.public_walk = None;
			q.landings.clear();
			for (i, p) in std::mem::take(&mut q.trees).into_iter().enumerate() {
				distant_tree(&mut q, p, i);
			}
			q.saplings.clear();
		}
		q
	}
}

fn distant_tree(q: &mut Quarter, p: Vec3, i: usize) {
	let rise = 4.6 + (i % 3) as f32 * 0.9;
	q.block(p + Vec3::Y * rise * 0.5, v(0.45, rise, 0.45), 0x5b3b29);
	let tint = [0x4f7a4c, 0x6f8f4e, 0x86a35a][i % 3];
	q.ball(p + Vec3::Y * (rise + 0.8), v(2.9, 2.3, 2.9), tint);
}

/// Builder shared by the near and distant tiers of one plan.
struct Kit<'a> {
	q: &'a mut Quarter,
	far: bool,
	h: SeededHash,
	seed: u32,
}

impl Kit<'_> {
	fn u(&self, key: u32) -> f32 {
		self.h.unit(key)
	}
	fn pick<T: Copy>(&self, key: u32, items: &[T]) -> T {
		items[((self.h.unit(key) * items.len() as f32) as usize).min(items.len() - 1)]
	}
	fn b(&mut self, p: Vec3, size: Vec3, c: u32) {
		self.q.block(p, size, c);
	}
	/// Detail omitted from the distant silhouette.
	fn d(&mut self, p: Vec3, size: Vec3, c: u32) {
		if !self.far {
			self.q.block(p, size, c);
		}
	}
	/// Axis-aligned solid between two corners.
	fn span(&mut self, lo: Vec3, hi: Vec3, c: u32) {
		let size = (hi - lo).abs();
		if size.min_element() > 0.001 {
			self.q.block(lo.midpoint(hi), size, c);
		}
	}
	fn slab(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, top: f32, depth: f32, c: u32) {
		self.span(v(x0, top - depth, z0), v(x1, top, z1), c);
	}
	fn near(&mut self, build: impl FnOnce(&mut Quarter)) {
		if !self.far {
			build(self.q);
		}
	}
	fn at(&mut self, origin: Vec3, yaw: f32, build: impl FnOnce(&mut Kit)) {
		let (far, h, seed) = (self.far, self.h, self.seed);
		self.q.section(origin, yaw, |q| build(&mut Kit { q, far, h, seed }));
	}
	fn tree(&mut self, p: Vec3) {
		let p = self.q.point(p);
		self.q.trees.push(p);
	}
	/// Thin painted line on a floor. Too thin to collide.
	fn paint(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, y: f32, c: u32) {
		if !self.far {
			self.slab(x0, x1, z0, z1, y + 0.03, 0.03, c);
		}
	}
	/// Wall along local X at depth `z`, with openings given as
	/// (centre, half width, head height).
	fn wall_x(
		&mut self,
		x0: f32,
		x1: f32,
		z: f32,
		t: f32,
		y0: f32,
		y1: f32,
		gaps: &[(f32, f32, f32)],
		c: u32,
	) {
		let mut edge = x0;
		for &(mid, half, head) in gaps {
			self.span(v(edge, y0, z - t * 0.5), v(mid - half, y1, z + t * 0.5), c);
			if y0 + head < y1 {
				self.span(v(mid - half, y0 + head, z - t * 0.5), v(mid + half, y1, z + t * 0.5), c);
			}
			edge = mid + half;
		}
		self.span(v(edge, y0, z - t * 0.5), v(x1, y1, z + t * 0.5), c);
	}
	fn wall_z(
		&mut self,
		z0: f32,
		z1: f32,
		x: f32,
		t: f32,
		y0: f32,
		y1: f32,
		gaps: &[(f32, f32, f32)],
		c: u32,
	) {
		let mut edge = z0;
		for &(mid, half, head) in gaps {
			self.span(v(x - t * 0.5, y0, edge), v(x + t * 0.5, y1, mid - half), c);
			if y0 + head < y1 {
				self.span(v(x - t * 0.5, y0 + head, mid - half), v(x + t * 0.5, y1, mid + half), c);
			}
			edge = mid + half;
		}
		self.span(v(x - t * 0.5, y0, edge), v(x + t * 0.5, y1, z1), c);
	}
	/// Straight flight from `foot` to `head`. The last tread meets `head`.
	fn flight(&mut self, foot: Vec3, head: Vec3, width: f32, rails: bool) {
		let d = head - foot;
		let run = d.xz().length();
		let n = (d.y / 0.18).ceil().max(1.);
		let (rise, tread) = (d.y / n, run / n);
		self.at(foot, d.x.atan2(d.z), |k| {
			let pitch = Quat::from_rotation_x(-d.y.atan2(run));
			if k.far {
				k.q.rot(
					v(0., d.y * 0.5 - 0.2, run * 0.5),
					v(width, 0.4, run.hypot(d.y)),
					pitch,
					STEEL,
				);
				return;
			}
			for i in 0..n as usize {
				let top = rise * (i + 1) as f32;
				k.b(
					v(0., top - 0.12, tread * (i as f32 + 0.5)),
					v(width, 0.24, tread + 0.01),
					if i % 8 == 0 { SAFETY } else { STEEL },
				);
			}
			for s in [-1., 1.] {
				let x = s * (width * 0.5 + 0.08);
				k.q.beam(v(x, -0.1, 0.), v(x, d.y - 0.25, run), 0.2, IRON);
				if rails {
					k.q.beam(v(x, 1.05, 0.), v(x, d.y + 1.05, run), 0.1, SAFETY);
					k.q.beam(v(x, 0.6, 0.), v(x, d.y + 0.6, run), 0.08, IRON);
					let posts = (run / 2.4).ceil() as usize;
					for i in 0..=posts {
						let t = i as f32 / posts as f32;
						k.b(v(x, d.y * t + 0.5, run * t), v(0.09, 1.15, 0.09), IRON);
					}
				}
			}
		});
	}
	fn rail(&mut self, a: Vec3, b: Vec3) {
		if !self.far {
			guard(self.q, a, b);
		}
	}
	fn lamp(&mut self, p: Vec3, intensity: f32, range: f32) {
		if !self.far {
			self.q.light(p, 0xffd2a0, intensity, range);
		}
	}
	fn post_lamp(&mut self, p: Vec3) {
		self.near(|q| {
			q.cylinder(p + Vec3::Y * 2.2, 0.1, 4.4, IRON);
			q.cylinder(p + Vec3::Y * 0.3, 0.26, 0.6, PLINTH);
			q.block(p + Vec3::Y * 4.5, v(0.5, 0.5, 0.5), LAMP);
			q.cone(p + Vec3::Y * 4.9, 0.5, 0.1, 0.35, TEAL);
		});
	}
	fn bench(&mut self, p: Vec3, yaw: f32) {
		self.near(|q| {
			q.section(p, yaw, |q| {
				for x in [-1., 1.] {
					q.block(v(x, 0.22, 0.), v(0.14, 0.44, 0.55), IRON);
				}
				q.block(v(0., 0.48, 0.), v(2.6, 0.1, 0.6), TIMBER);
				q.block(v(0., 0.85, 0.28), v(2.6, 0.5, 0.08), TIMBER);
			})
		});
	}
	fn planter(&mut self, p: Vec3, r: f32) {
		self.q.cylinder(p + Vec3::Y * 0.3, r, 0.6, PLINTH);
		self.d(p + Vec3::Y * 0.61, v(r * 1.3, 0.04, r * 1.3), LAWN);
		self.tree(p + Vec3::Y * 0.6);
	}
	fn stack(&mut self, p: Vec3, r: f32, height: f32) {
		self.b(p + Vec3::Y * 2., v(r * 2.8, 4., r * 2.8), PLINTH);
		self.q.cone(p + Vec3::Y * (height * 0.5 + 2.), r, r * 0.68, height - 4., BRICK);
		self.q.cylinder(p + Vec3::Y * (height - 1.2), r * 0.86, 1.2, IRON);
		self.q.cylinder(p + Vec3::Y * (height - 4.), r * 0.8, 0.9, BONE);
		if !self.far {
			self.q.cylinder(p + Vec3::Y * (height * 0.5), r * 0.9, 0.5, IRON);
			self.q.cylinder(p + Vec3::Y * (height - 0.5), r * 0.6, 0.3, FORGE);
		}
	}
	fn crate_stack(&mut self, p: Vec3, key: u32, levels: usize) {
		for i in 0..levels {
			let c = self.pick(key + i as u32 * 7, &[TEAL, RUST, BONE, SAFETY, SLATE]);
			let at = p + v(0., 1.3 + 2.6 * i as f32, (self.u(key + 3 + i as u32) - 0.5) * 0.5);
			self.b(at, v(2.6, 2.6, 6.), c);
			if !self.far {
				for s in [-1., 1.] {
					self.b(at + v(0., 0., s * 2.95), v(2.7, 2.7, 0.16), IRON);
					self.b(at + v(s * 1.31, 0.9, 0.), v(0.06, 0.14, 5.8), IRON);
				}
				self.b(at + v(0., 0., -3.04), v(0.1, 2.2, 0.06), COPPER);
			}
		}
	}
	/// A ten-stop loop out and back along a straight line.
	fn stroll(&mut self, a: Vec3, b: Vec3, offset: f32) {
		if self.far {
			return;
		}
		let side = (b - a).normalize().cross(Vec3::Y) * offset;
		let walk = std::array::from_fn(|i| {
			if i < 5 {
				self.q.point(a.lerp(b, i as f32 / 4.) + side)
			} else {
				self.q.point(b.lerp(a, (i - 5) as f32 / 4.) - side)
			}
		});
		self.q.court_walks.push(walk);
	}
}

/// Guard rail with a solid kick plate. Axis-aligned runs keep their
/// collision; oblique runs use a rotated plate.
fn guard(q: &mut Quarter, a: Vec3, b: Vec3) {
	let d = b - a;
	let len = d.xz().length();
	if len < 0.2 {
		return;
	}
	q.section(a.midpoint(b), d.x.atan2(d.z), |q| {
		q.block(v(0., 0.2, 0.), v(0.12, 0.4, len), IRON);
		q.block(v(0., 0.68, 0.), v(0.08, 0.08, len), IRON);
		q.block(v(0., 1.08, 0.), v(0.12, 0.1, len), SAFETY);
		let n = (len / 2.5).ceil() as usize;
		for i in 0..=n {
			q.block(v(0., 0.55, -len * 0.5 + len * i as f32 / n as f32), v(0.1, 1.1, 0.1), IRON);
		}
	});
}
