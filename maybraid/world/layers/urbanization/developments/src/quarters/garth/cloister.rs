//! Hanging Cloisters. Planted terraces and inhabited galleries step down
//! around a lower public street. Water enters high at the back, crosses
//! over the street beside the upper walk and leaves through a low basin.
use super::kit::*;
use super::rooms::Piece::*;
use super::spire::UPPER;
use super::*;
use hollow::garth::Roof;

const HX: f32 = 28.;
const HZ: f32 = 30.;
const LOW: f32 = 3.;
const MID: f32 = 6.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CloisterForm {
	/// A descending chain of courts wrapped around a bent street.
	Cascade,
	/// A garden split over a forked street, its wings joined overhead.
	Fork,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct CloisterSite {
	pub form: Option<CloisterForm>,
	/// Rise of the ground under the rear terrace, in decimetres (0..=30).
	pub rise: u8,
}

/// A raised garden. `open` carries the deck on piers over a shaded arcade.
#[derive(Clone, Copy, Debug)]
struct Terrace {
	name: &'static str,
	r: [f32; 4],
	y: f32,
	open: bool,
}

impl Terrace {
	fn holds(&self, x: f32, z: f32) -> bool {
		let [x0, x1, z0, z1] = self.r;
		x > x0 && x < x1 && z > z0 && z < z1
	}
	fn bridge(&self) -> bool {
		self.name.contains("bridge")
	}
	fn piers(&self) -> Vec<(f32, f32)> {
		if !self.open || self.bridge() {
			return vec![];
		}
		let [x0, x1, z0, z1] = self.r;
		let nx = ((x1 - x0) / 6.).round().max(1.) as usize;
		let nz = ((z1 - z0) / 6.).round().max(1.) as usize;
		let mut out = vec![];
		for i in 0..=nx {
			for j in 0..=nz {
				if i != 0 && i != nx && j != 0 && j != nz {
					continue;
				}
				out.push((
					x0 + 0.4 + (x1 - x0 - 0.8) * i as f32 / nx as f32,
					z0 + 0.4 + (z1 - z0 - 0.8) * j as f32 / nz as f32,
				));
			}
		}
		out
	}
}

#[derive(Clone, Copy, Debug)]
struct Stair {
	a: Vec3,
	b: Vec3,
	w: f32,
}

#[derive(Clone, Copy)]
enum Feature {
	Pool([f32; 4], f32),
	Bed([f32; 4], f32),
	Trellis([f32; 4], f32),
	Tree(Vec3),
	Cypress(Vec3),
	Fountain(Vec3),
	Kiosk(Vec3),
	/// Front line, facing and lofts.
	Row(Vec3, Vec3, Vec2, (u8, u8)),
	Walk(Vec3, Vec3),
	Workshop(Vec3, f32),
}

pub(super) struct Plan {
	seed: u32,
	rise: f32,
	era: Era,
	terraces: Vec<Terrace>,
	stairs: Vec<Stair>,
	features: Vec<Feature>,
	/// Unpaved ground left visible under raised decks.
	lawns: Vec<[f32; 4]>,
	street: [Vec3; 2],
	views: Vec<(&'static str, Vec3, Vec3)>,
	contract: GarthContract,
}

fn p(x: f32, y: f32, z: f32) -> Vec3 {
	v(x, y, z)
}

impl CloisterSite {
	pub const HALF: Vec2 = vec2(HX, HZ);
	pub const UPPER: f32 = UPPER;
	/// Water surface above the datum where the aqueduct arrives.
	pub const INLET: f32 = UPPER + 0.6;
	/// Depth of the rear band that stands on raised ground.
	pub const REAR: f32 = 14.;

	pub fn form(self, seed: u32) -> CloisterForm {
		self.form.unwrap_or(if seed.is_multiple_of(2) {
			CloisterForm::Cascade
		} else {
			CloisterForm::Fork
		})
	}
	pub fn fitted(self, rise: f32) -> Self {
		Self { rise: (rise * 10.).round().clamp(0., 30.) as u8, ..self }
	}
	pub fn rear_rise(self) -> f32 {
		f32::from(self.rise.min(30)) * 0.1
	}

	pub(super) fn plan(self, seed: u32) -> Plan {
		let h = SeededHash::new(seed);
		let form = self.form(seed);
		let mut plan = Plan {
			seed,
			rise: self.rear_rise(),
			era: Era::of([1, 3, 2, 4, 0][(h.unit(21) * 4.99) as usize]),
			terraces: vec![],
			stairs: vec![],
			features: vec![],
			lawns: vec![],
			street: [Vec3::ZERO; 2],
			views: vec![],
			contract: GarthContract::default(),
		};
		match form {
			CloisterForm::Cascade => plan.cascade(h),
			CloisterForm::Fork => plan.fork(h),
		}
		let r = -HZ + CloisterSite::REAR;
		let c = &mut plan.contract;
		c.grades.push(Envelope::new("lower street", [-HX, HX], [0., 0.], [r, HZ]));
		c.grades
			.push(Envelope::new("rear grade", [-HX, HX], [plan.rise, plan.rise], [-HZ, r]));
		for t in &plan.terraces {
			let [x0, x1, z0, z1] = t.r;
			if t.open {
				c.clearances.push(Envelope::new(t.name, [x0, x1], [0., t.y - 0.6], [z0, z1]));
				for (x, z) in t.piers() {
					c.piers.push(Envelope::new(
						"pier",
						[x - 0.4, x + 0.4],
						[0., t.y],
						[z - 0.4, z + 0.4],
					));
				}
			} else if t.y > LOW {
				c.closed.push(Envelope::new("terrace fill", [x0, x1], [0., t.y], [z0, z1]));
			}
		}
		c.crown = UPPER + 14.;
		plan
	}
}

impl Plan {
	fn t(&mut self, name: &'static str, r: [f32; 4], y: f32, open: bool) {
		self.terraces.push(Terrace { name, r, y, open });
	}
	fn s(&mut self, a: Vec3, b: Vec3, w: f32) {
		self.stairs.push(Stair { a, b, w });
	}
	pub fn contract(&self) -> GarthContract {
		self.contract.clone()
	}

	/// The street enters from the south, passes under the channel bridge
	/// and bends east. Courts step down along its western side.
	fn cascade(&mut self, h: SeededHash) {
		use Feature::*;
		let r = -16.;
		let b = [0., 2., 4.][(h.unit(23) * 2.99) as usize];
		let (n, s) = (4. + b, 12. + b);
		let mid = (n + s) * 0.5;
		self.t("upper garden", [-HX, HX, -HZ, r], UPPER, false);
		self.t("west landing", [-10., -4., r, -5.], UPPER, false);
		self.t("east landing", [4., 10., r, -5.], UPPER, false);
		self.t("channel bridge", [-4., 4., -10.5, -5.], UPPER, true);
		self.t("west court", [-HX, -10., r, 10.], MID, false);
		self.t("west walk", [-10., -4., -5., 10.], MID, false);
		self.t("low court", [-HX, -8., 10., HZ], LOW, false);
		self.t("low head", [-8., -4., 10., 17.], LOW, false);
		self.t("east gallery", [10., 24., r, n], MID, true);
		self.t("east walk", [4., 10., -5., n], MID, true);
		self.t("service head", [24., HX, r, -10.], MID, false);
		self.lawns.push([12., 22., r + 2., n - 2.]);

		self.s(p(-6., 0., 24.), p(-6., LOW, 17.), 3.6);
		self.s(p(-14., LOW, 17.), p(-14., MID, 10.), 3.4);
		self.s(p(-14., MID, r + 7.), p(-14., UPPER, r), 3.4);
		// Service climb up the east wall, then across to the landing.
		self.s(p(26., 0., 3.), p(26., MID, -10.), 3.);
		self.s(p(17., MID, -8.), p(10., UPPER, -8.), 3.);

		let wx = 16. + (h.unit(24) * 8.).round();
		let i = CloisterSite::INLET;
		let (wm, wl) = (MID + 0.45, LOW + 0.45);
		self.contract.water = vec![
			p(wx, i, -HZ),
			p(wx, i - 0.04, -17.2),
			p(8.8, i - 0.08, -17.2),
			p(8.8, i - 0.14, -6.),
			p(-7., i - 0.2, -6.),
			p(-7., wm, -3.),
			p(-7., wm, 8.5),
			p(-7., wl, 11.5),
			p(-10.5, wl, 11.5),
			p(-10.5, wl, 29.),
			p(-10.5, 0.45, HZ),
		];

		self.features = vec![
			Row(p(-27., UPPER, -HZ + 8.6), p(11., UPPER, -HZ + 8.6), Vec2::Y, (1, 2)),
			Row(p(-HX + 8.8, MID, -15.), p(-HX + 8.8, MID, 9.), Vec2::X, (1, 2)),
			Row(p(-HX + 8.8, LOW, 11.), p(-HX + 8.8, LOW, 29.), Vec2::X, (1, 2)),
			Pool([-8.8, -5.2, -4.4, -1.4], MID),
			Pool([-12., -9., 24., 29.], LOW),
			Kiosk(p(wx + if wx > 20. { -5.5 } else { 6. }, UPPER, -24.)),
			Cypress(p(-9., UPPER, -14.5)),
			Cypress(p(5.2, UPPER, -14.5)),
			Bed([-12., -10., 1., 7.], MID),
			Tree(p(-11., MID, -2.)),
			Trellis([-18.5, -13., 20., 28.5], LOW),
			Bed([12., 20., -15.2, -13.], MID),
			Fountain(p(19., MID, -1.)),
			Tree(p(14., MID, n - 2.5)),
			Tree(p(8., MID, n - 2.5)),
			Workshop(p(17., 0., -12.), 0.),
			Row(p(5.5, 0., HZ - 9.), p(23.5, 0., HZ - 9.), Vec2::NEG_Y, (1, 2)),
			Walk(p(-25., UPPER, -18.6), p(3., UPPER, -18.6)),
			Walk(p(8., 0., mid), p(22., 0., mid)),
		];
		if b < 3. {
			self.features.extend([Tree(p(11., 0., s + 3.)), Tree(p(19., 0., s + 3.))]);
		}
		self.street = [p(0.5, 0., HZ - 1.), p(0.5, 0., -14.)];
		self.views = vec![
			("cloister-below", p(1., 1.7, 6.), p(0., 7., -8.)),
			("cloister-above", p(0., UPPER + 1.7, -7.6), p(0., 0., 8.)),
			("cloister-interior", p(17., 1.7, -4.), p(17., 1.3, -13.)),
		];

		let c = &mut self.contract;
		c.gate(GateRole::Public, p(0., 0., HZ), Vec2::Y, 8.);
		c.gate(GateRole::Side, p(HX, 0., mid), Vec2::X, 8.);
		c.gate(GateRole::Service, p(26., 0., HZ), Vec2::Y, 3.);
		c.gate(GateRole::Upper, p(-HX, UPPER, -18.6), Vec2::NEG_X, 3.2);
		c.route(
			"street",
			GateRole::Public,
			vec![p(0.5, 0., HZ), p(0.5, 0., -13.), p(0.5, 0., mid), p(HX, 0., mid)],
		);
		c.route(
			"climb",
			GateRole::Public,
			vec![
				p(0.5, 0., HZ),
				p(0.5, 0., -13.),
				p(0.5, 0., 26.5),
				p(-6., 0., 26.5),
				p(-6., 0., 24.),
				p(-6., LOW, 17.),
				p(-6., LOW, 15.),
				p(-10., LOW, 15.),
				p(-10., LOW, 18.6),
				p(-14., LOW, 18.6),
				p(-14., LOW, 17.),
				p(-14., MID, 10.),
				p(-14., MID, r + 7.),
				p(-14., UPPER, r),
				p(-14., UPPER, -18.6),
				p(-6., UPPER, -18.6),
				p(-6., UPPER, -8.2),
				p(0., UPPER, -8.2),
			],
		);
		c.route(
			"high approach",
			GateRole::Upper,
			vec![
				p(0., UPPER, -8.2),
				p(-6., UPPER, -8.2),
				p(-6., UPPER, -18.6),
				p(-HX, UPPER, -18.6),
			],
		);
		c.route(
			"service",
			GateRole::Service,
			vec![
				p(26., 0., HZ),
				p(26., 0., 3.),
				p(26., MID, -10.),
				p(26., MID, -12.),
				p(20., MID, -11.),
				p(19., MID, -8.),
				p(17., MID, -8.),
				p(10., UPPER, -8.),
				p(5., UPPER, -8.),
				p(0., UPPER, -8.2),
			],
		);
		c.route("workshop", GateRole::Service, vec![p(17., 0., mid), p(17., 0., -9.)]);
	}
}

impl Plan {
	/// The street forks beneath a crossing. An upper gallery spans the
	/// fork and ties both southern wings to the rear terrace.
	fn fork(&mut self, h: SeededHash) {
		use Feature::*;
		let r = -16.;
		let (n, s, mid) = (-6., 2., -2.);
		let d = 14.;
		let lush = h.unit(23) < 0.5;
		self.t("upper garden", [-HX, HX, -HZ, r], UPPER, false);
		self.t("spine", [-4., 4., r, n], UPPER, false);
		self.t("north-west court", [-HX, -4., r, n], MID, false);
		self.t("north-east court", [4., HX, r, n], LOW, false);
		self.t("gallery bridge", [-3., 3., n, s], UPPER, true);
		self.t("crossing bridge", [-4., 4., s, 8.], UPPER, true);
		self.t("west wing", [-HX, -4., s, d], UPPER, true);
		self.t("east wing", [4., HX, s, d], UPPER, true);
		// West: a public stair climbs beside the stem to a middle step.
		self.t("west head", [-8., -4., d, 17.], MID, false);
		self.t("west step", [-HX, -8., d, HZ], MID, false);
		// East: the service stair climbs the outer wall.
		self.t("east step", [4., 24., d, HZ], MID, false);
		self.t("east head", [24., HX, d, 17.], MID, false);
		self.lawns.push([-26., -6., 4., 12.]);
		self.lawns.push([6., 26., 4., 12.]);

		self.s(p(-6., 0., 28.), p(-6., MID, 17.), 3.4);
		self.s(p(-13.5, MID, 21.), p(-13.5, UPPER, d), 3.4);
		self.s(p(26., 0., 28.), p(26., MID, 17.), 3.);
		self.s(p(12., MID, 21.), p(12., UPPER, d), 3.);
		self.s(p(-11., MID, -9.), p(-4., UPPER, -9.), 3.);

		let i = CloisterSite::INLET;
		let wx = if lush { 18. } else { 24. };
		let wm = MID + 0.45;
		self.contract.water = vec![
			p(wx, i, -HZ),
			p(wx, i - 0.04, -17.2),
			p(2.4, i - 0.1, -17.2),
			p(2.4, i - 0.2, 3.2),
			p(18., i - 0.3, 3.2),
			p(18., i - 0.35, 13.4),
			p(18., wm, 16.),
			p(18., wm, 29.),
			p(18., 0.45, HZ),
		];
		let (ra, rb) = (-27., 12.);
		let kx = if lush { 23.5 } else { 18.5 };
		self.features = vec![
			Row(p(ra, UPPER, -HZ + 8.6), p(rb, UPPER, -HZ + 8.6), Vec2::Y, (1, 2)),
			Kiosk(p(kx, UPPER, -21.5)),
			Row(p(-HX + 8.8, MID, 15.), p(-HX + 8.8, MID, 29.5), Vec2::X, (1, 2)),
			Pool([16., 20., 14.8, 18.], MID),
			Pool([16., 20., 25., 29.], MID),
			Trellis([-16., -8., 23.5, 29.], MID),
			Bed([6., 14., 24., 28.], MID),
			Tree(p(7., MID, 18.)),
			Fountain(p(-16., UPPER, 8.)),
			Bed([-27., -24., 4., 12.], UPPER),
			Tree(p(-8., UPPER, 11.)),
			Bed([22., 26.5, 6., 12.], UPPER),
			Tree(p(-22., UPPER, 4.)),
			Cypress(p(6., UPPER, 4.6)),
			Bed([-26., -14., -15., -12.], MID),
			Tree(p(-22., MID, -9.)),
			Bed([8., 24., -15., -12.], LOW),
			Cypress(p(25., LOW, -9.)),
			Cypress(p(7., LOW, -9.)),
			Workshop(p(-16., 0., 11.), PI),
			Workshop(p(16., 0., 11.), PI),
			Walk(p(ra + 2., UPPER, -19.), p(-4., UPPER, -19.)),
			Walk(p(-24., 0., mid), p(-6., 0., mid)),
		];
		if lush {
			self.features.push(Fountain(p(7.5, UPPER, 10.5)));
			self.features.push(Fountain(p(16., LOW, -9.)));
		} else {
			self.features.push(Bed([5.5, 9., 9.5, 13.], UPPER));
			self.features.push(Tree(p(16., LOW, -9.)));
		}
		self.street = [p(0., 0., HZ - 1.), p(0., 0., mid)];
		self.views = vec![
			("cloister-below", p(-14., 1.7, mid), p(0., 7., mid)),
			("cloister-above", p(-1., UPPER + 1.7, mid), p(-16., 0., mid)),
			("cloister-interior", p(-16., 1.7, 4.5), p(-16., 1.3, 12.)),
		];

		let c = &mut self.contract;
		c.gate(GateRole::Public, p(0., 0., HZ), Vec2::Y, 8.);
		c.gate(GateRole::Side, p(HX, 0., mid), Vec2::X, 8.);
		c.gate(GateRole::Side, p(-HX, 0., mid), Vec2::NEG_X, 8.);
		c.gate(GateRole::Service, p(26., 0., HZ), Vec2::Y, 3.);
		c.gate(GateRole::Upper, p(-HX, UPPER, -18.6), Vec2::NEG_X, 3.2);
		c.route("street", GateRole::Public, vec![p(0., 0., HZ), p(0., 0., mid), p(HX, 0., mid)]);
		c.route("west fork", GateRole::Side, vec![p(0., 0., mid), p(-HX, 0., mid)]);
		c.route(
			"climb",
			GateRole::Public,
			vec![
				p(0., 0., HZ),
				p(0., 0., mid),
				p(0., 0., 29.),
				p(-6., 0., 29.),
				p(-6., 0., 28.),
				p(-6., MID, 17.),
				p(-6., MID, 15.6),
				p(-10.2, MID, 15.6),
				p(-10.2, MID, 22.4),
				p(-13.5, MID, 22.4),
				p(-13.5, MID, 21.),
				p(-13.5, UPPER, d),
				p(-13.5, UPPER, 5.),
				p(-1., UPPER, 5.),
				p(-1., UPPER, mid),
			],
		);
		c.route(
			"high approach",
			GateRole::Upper,
			vec![p(-1., UPPER, mid), p(-1., UPPER, -18.6), p(-HX, UPPER, -18.6)],
		);
		c.route(
			"service",
			GateRole::Service,
			vec![
				p(26., 0., HZ),
				p(26., 0., 28.),
				p(26., MID, 17.),
				p(26., MID, 15.6),
				p(21.8, MID, 15.6),
				p(21.8, MID, 22.4),
				p(12., MID, 22.4),
				p(12., MID, 21.),
				p(12., UPPER, d),
				p(12., UPPER, 6.),
				p(-1., UPPER, 6.),
			],
		);
		c.route("workshop", GateRole::Service, vec![p(-16., 0., mid), p(-16., 0., 9.)]);
		c.route(
			"north court",
			GateRole::Side,
			vec![p(-1., UPPER, -9.), p(-4., UPPER, -9.), p(-11., MID, -9.), p(-14., MID, -9.)],
		);
	}
}

impl Plan {
	/// Highest walking surface at a point, ignoring stairs.
	fn level(&self, x: f32, z: f32) -> Option<f32> {
		if x.abs() > HX || z.abs() > HZ {
			return None;
		}
		Some(self.terraces.iter().filter(|t| t.holds(x, z)).map(|t| t.y).fold(0., f32::max))
	}

	fn opening(&self, at: Vec3) -> bool {
		let near = |q: Vec3, w: f32, along: Vec3| {
			let d = at - q;
			let side = along.cross(Vec3::Y);
			d.y.abs() < 0.1 && d.dot(along).abs() < 0.8 && d.dot(side).abs() < w * 0.5
		};
		self.stairs.iter().any(|s| {
			let dir = (s.b - s.a).with_y(0.).normalize_or_zero();
			near(s.b, s.w, dir) || near(s.a, s.w, dir)
		}) || self
			.contract
			.gates
			.iter()
			.any(|g| g.role == GateRole::Upper && near(g.at, g.width, v(g.out.x, 0., g.out.y)))
	}

	/// Whether a row of houses backs onto this point.
	fn housed(&self, c: Vec3) -> bool {
		self.features.iter().any(|f| {
			let Feature::Row(a, b, face, _) = *f else { return false };
			let d = (b - a).xz();
			let q = (c - a).xz();
			let along = q.dot(d) / d.length();
			let depth = -q.dot(face);
			(c.y - a.y).abs() < 0.1 && along > 0. && along < d.length() && depth > 0. && depth < 9.
		})
	}

	fn on_route(&self, x: f32, z: f32, y: f32, margin: f32) -> bool {
		let q = vec2(x, z);
		self.contract.routes.iter().any(|r| {
			r.points.windows(2).any(|w| {
				if (w[0].y - y).abs() > 1. && (w[1].y - y).abs() > 1. {
					return false;
				}
				let (a, b) = (w[0].xz(), w[1].xz());
				let d = b - a;
				let t = ((q - a).dot(d) / d.length_squared().max(1e-4)).clamp(0., 1.);
				q.distance(a + d * t) < margin
			})
		})
	}

	pub fn build(&self, far: bool) -> Quarter {
		let mut m = Mason::new(self.seed, far);
		let era = self.era;
		self.ground(&mut m);
		for (i, t) in self.terraces.iter().enumerate() {
			self.raise(&mut m, t, i as u32);
		}
		for (i, s) in self.stairs.iter().enumerate() {
			m.flight(s.a, s.b, s.w, Some(s.a.y), era.trim);
			if i < 3 {
				m.patrolled();
			}
			let dir = (s.b - s.a).with_y(0.).normalize_or_zero();
			let side = dir.cross(Vec3::Y) * (s.w * 0.5 + 0.15);
			for k in [-1., 1.] {
				let (a, b) = (s.a + side * k, s.b + side * k);
				m.rail(a, b, 0.9, 0.3, era.wall, era.trim);
				if !far {
					// Fill beneath the cheek so it reads as one masonry flight.
					for j in 0..4 {
						let (u0, u1) = (j as f32 / 4., (j + 1) as f32 / 4.);
						let (c0, c1) = (a.lerp(b, u0), a.lerp(b, u1));
						let lo = c0.min(c1) - side.abs() / side.length() * 0.14;
						let hi = c0.max(c1) + side.abs() / side.length() * 0.14;
						m.slab([lo.x, hi.x], [s.a.y, c0.y], [lo.z, hi.z], era.wall);
					}
				}
			}
		}
		self.waterworks(&mut m);
		for (i, f) in self.features.iter().enumerate() {
			let k = 500 + i as u32 * 97;
			match *f {
				Feature::Pool([x0, x1, z0, z1], y) => m.pool([x0, x1], [z0, z1], y, era),
				Feature::Bed([x0, x1, z0, z1], y) => m.bed([x0, x1], [z0, z1], y, era, k),
				Feature::Trellis([x0, x1, z0, z1], y) => m.trellis([x0, x1], [z0, z1], y, 3., k),
				Feature::Tree(at) => {
					m.q.cylinder(at + Vec3::Y * 0.25, 1.1, 0.5, era.base);
					m.tree(at + Vec3::Y * 0.5, k);
				}
				Feature::Cypress(at) => m.cypress(at, 5. + 2. * m.u(k)),
				Feature::Fountain(at) => m.fountain(at, 1.8, era),
				Feature::Kiosk(at) => {
					m.q.cylinder(at + Vec3::Y * 0.3, 3.2, 0.6, era.base);
					m.kiosk(at + Vec3::Y * 0.6, 2.8, era);
					m.within(at + Vec3::Y * 6.5, 0., |m| m.bud(1.2, 7., era));
				}
				Feature::Row(a, b, face, lofts) => m.row(a, b, face, 8.4, lofts, Roof::Mixed, k),
				Feature::Walk(a, b) => m.walk(circuit(a, b, 0.8)),
				Feature::Workshop(at, yaw) => m.within(at, yaw, |m| {
					m.chamber("garden workshop", v(-4., 0., -2.), v(4., 4., 3.), |c| {
						c.push((Potting, v(-1.6, 0., -1.), 0.));
						c.push((Potting, v(1.6, 0., -1.), 0.));
						c.push((Jars, v(-3.2, 0., 0.8), FRAC_PI_2));
						c.push((Crates, v(3.2, 0., 0.8), -FRAC_PI_2));
						c.push((Lantern(1.5), v(0., 3.4, 0.5), 0.));
					});
					m.light(v(0., 3.6, 0.5), 9000., 10.);
				}),
			}
		}
		self.grove(&mut m);
		m.view("cloister-far", v(70., 40., 110.), v(0., 6., 0.), 0.8);
		m.view("cloister-court", v(45., 38., 55.), v(0., 5., 0.), 0.95);
		m.view("cloister-gate", v(1., 1.7, HZ + 8.), v(0., 5., 0.), 1.1);
		m.view("cloister-reverse", v(-50., 14., -62.), v(0., 6., -10.), 0.95);
		for &(name, eye, target) in &self.views {
			m.view(name, eye, target, 1.15);
		}
		if !far {
			m.q.public_walk = Some(self.street);
		}
		m.finish()
	}

	/// Plant every free pocket of the terraces.
	fn grove(&self, m: &mut Mason) {
		let mut taken: Vec<(Vec3, f32)> = vec![];
		for f in &self.features {
			match *f {
				Feature::Tree(p) | Feature::Cypress(p) => taken.push((p, 2.5)),
				Feature::Fountain(p) => taken.push((p, 3.5)),
				Feature::Kiosk(p) => taken.push((p, 5.)),
				Feature::Workshop(p, _) => taken.push((p, 6.)),
				_ => {}
			}
		}
		let inside = |r: [f32; 4], x: f32, z: f32, pad: f32| {
			x > r[0] - pad && x < r[1] + pad && z > r[2] - pad && z < r[3] + pad
		};
		let mut count = 0;
		for i in 0..900u32 {
			if count >= 30 {
				break;
			}
			let x = (m.u(3000 + i * 2) - 0.5) * 2. * (HX - 2.5);
			let z = (m.u(3001 + i * 2) - 0.5) * 2. * (HZ - 2.5);
			let Some(y) = self.level(x, z) else { continue };
			let p = v(x, y, z);
			let host = self.terraces.iter().find(|t| t.holds(x, z) && t.y == y);
			if host.is_some_and(|t| {
				t.bridge()
					|| t.name.contains("head")
					|| t.name.contains("landing")
					|| t.name == "spine"
			}) {
				continue;
			}
			let flat = [(1.8, 0.), (-1.8, 0.), (0., 1.8), (0., -1.8)]
				.iter()
				.all(|(dx, dz)| self.level(x + dx, z + dz) == Some(y));
			if !flat || self.on_route(x, z, y, 2.4) || self.housed(p) {
				continue;
			}
			let s = self.street;
			let d = (s[1] - s[0]).xz();
			let t = (((p - s[0]).xz()).dot(d) / d.length_squared()).clamp(0., 1.);
			if y == 0. && p.xz().distance(s[0].xz() + d * t) < 4.5 {
				continue;
			}
			let busy = self.features.iter().any(|f| match *f {
				Feature::Pool(r, fy) | Feature::Bed(r, fy) | Feature::Trellis(r, fy) => {
					fy == y
						&& inside(r, x, z, if matches!(f, Feature::Bed(..)) { -0.5 } else { 1.4 })
				}
				Feature::Row(a, b, face, _) => {
					let d = (b - a).xz();
					let q = (p - a).xz();
					let along = q.dot(d) / d.length();
					let depth = -q.dot(face);
					a.y == y
						&& along > -1.5 && along < d.length() + 1.5
						&& depth > -2.6 && depth < 10.
				}
				Feature::Walk(a, b) => {
					let d = (b - a).xz();
					let t = ((p - a).xz().dot(d) / d.length_squared()).clamp(0., 1.);
					a.y == y && p.xz().distance(a.xz() + d * t) < 2.6
				}
				_ => false,
			});
			let stair = self.stairs.iter().any(|s| {
				let lo = s.a.min(s.b);
				let hi = s.a.max(s.b);
				inside([lo.x, hi.x, lo.z, hi.z], x, z, s.w * 0.5 + 1.6)
			});
			let wet = self.contract.water.windows(2).any(|w| {
				let d = (w[1] - w[0]).xz();
				let t = ((p - w[0]).xz().dot(d) / d.length_squared().max(1e-3)).clamp(0., 1.);
				p.xz().distance(w[0].xz() + d * t) < 2.2
			});
			let gate = self.contract.gates.iter().any(|g| g.at.xz().distance(p.xz()) < 6.);
			if busy
				|| stair || wet
				|| gate || taken.iter().any(|(q, r)| q.xz().distance(p.xz()) < *r + 0.8)
			{
				continue;
			}
			taken.push((p, 2.2));
			count += 1;
			if count % 4 == 0 {
				m.cypress(p, 6.);
			} else {
				m.q.cylinder(p + Vec3::Y * 0.25, 1.0, 0.5, self.era.base);
				m.tree(p + Vec3::Y * 0.5, 4000 + i);
			}
		}
	}

	fn ground(&self, m: &mut Mason) {
		let r = -HZ + CloisterSite::REAR;
		// Pave around the lawns, which keep the bare grade in view.
		let mut xs = vec![-HX, HX];
		let mut zs = vec![r, HZ];
		for l in &self.lawns {
			xs.extend([l[0], l[1]]);
			zs.extend([l[2], l[3]]);
		}
		xs.sort_by(f32::total_cmp);
		zs.sort_by(f32::total_cmp);
		xs.dedup();
		zs.dedup();
		for x in xs.windows(2) {
			for z in zs.windows(2) {
				let (cx, cz) = ((x[0] + x[1]) / 2., (z[0] + z[1]) / 2.);
				let lawn =
					self.lawns.iter().any(|l| cx > l[0] && cx < l[1] && cz > l[2] && cz < l[3]);
				if lawn {
					m.deck(
						[x[0], x[1]],
						[z[0], z[1]],
						-0.02,
						3.,
						Finish::RiverGravel.tint(0x8a7a5a),
					);
				} else {
					m.deck([x[0], x[1]], [z[0], z[1]], 0., 3., FLAGS);
				}
			}
		}
		// The rear grade shows as a battered bank under the retaining wall.
		let bank = Finish::Outcrop.tint(0x8c7a66);
		m.slab([-HX, HX], [-4., self.rise.max(0.0) + 0.01], [-HZ, r], bank);
	}

	fn raise(&self, m: &mut Mason, t: &Terrace, id: u32) {
		let era = self.era;
		let [x0, x1, z0, z1] = t.r;
		if t.open {
			m.deck([x0, x1], [z0, z1], t.y, 0.6, era.wall);
			if !m.far {
				m.deck([x0 + 0.1, x1 - 0.1], [z0 + 0.1, z1 - 0.1], t.y + 0.01, 0.02, PALE);
			}
			let piers: Vec<_> =
				t.piers().into_iter().filter(|&(x, z)| !self.on_route(x, z, 0., 1.6)).collect();
			for &(x, z) in &piers {
				m.slab([x - 0.4, x + 0.4], [0., t.y - 0.6], [z - 0.4, z + 0.4], era.base);
			}
			if !m.far {
				for (i, &(ax, az)) in piers.iter().enumerate() {
					for &(bx, bz) in &piers[i + 1..] {
						let d = v(bx - ax, 0., bz - az);
						let len = d.length();
						if (d.x.abs() < 0.01 || d.z.abs() < 0.01) && len < 7.5 {
							let c = v((ax + bx) / 2., t.y - 0.6 - 1.6, (az + bz) / 2.);
							m.q.arc(
								c,
								v(len / 2., 1.7, 0.6),
								Quat::from_rotation_y(yaw_of(d) + FRAC_PI_2),
								180,
								85,
								era.trim,
							);
						}
					}
				}
				if t.bridge() {
					let along_x = x1 - x0 > z1 - z0;
					let len = if along_x { x1 - x0 } else { z1 - z0 };
					let wid = if along_x { z1 - z0 } else { x1 - x0 };
					let c = v((x0 + x1) / 2., t.y - 3.2, (z0 + z1) / 2.);
					m.q.arc(
						c,
						v(len / 2., 2.7, wid - 0.6),
						Quat::from_rotation_y(if along_x { 0. } else { FRAC_PI_2 }),
						180,
						88,
						era.trim,
					);
				}
			}
		} else {
			let foot = if z1 <= -HZ + CloisterSite::REAR { self.rise - 0.5 } else { 0. };
			m.slab([x0, x1], [foot, t.y - 0.3], [z0, z1], era.base);
			m.deck([x0, x1], [z0, z1], t.y, 0.3, if m.far { era.trim } else { PALE });
		}
		// Guard every stretch that drops away.
		let sides = [
			(v(x0, t.y, z0), v(x1, t.y, z0), Vec3::NEG_Z),
			(v(x0, t.y, z1), v(x1, t.y, z1), Vec3::Z),
			(v(x0, t.y, z0), v(x0, t.y, z1), Vec3::NEG_X),
			(v(x1, t.y, z0), v(x1, t.y, z1), Vec3::X),
		];
		for (j, (a, b, out)) in sides.into_iter().enumerate() {
			let len = a.distance(b);
			let n = (len / 0.5).ceil() as usize;
			let mut start = None;
			for i in 0..=n {
				let open = i < n && {
					let c = a.lerp(b, (i as f32 + 0.5) / n as f32);
					let o = c + out * 0.3;
					let below = self.level(o.x, o.z).unwrap_or(-10.);
					below < t.y - 0.5 && !self.opening(c) && !self.housed(c - out * 0.8)
				};
				match (open, start) {
					(true, None) => start = Some(i),
					(false, Some(s0)) => {
						start = None;
						let pa = a.lerp(b, s0 as f32 / n as f32) - out * 0.25;
						let pb = a.lerp(b, i as f32 / n as f32) - out * 0.25;
						if pa.distance(pb) < 0.9 {
							continue;
						}
						let k = id * 131 + j as u32 * 17 + s0 as u32;
						if t.bridge() || pa.distance(pb) < 4. {
							m.parapet(pa, pb, era);
						} else {
							m.planted_parapet(pa, pb, out, era, k);
						}
						if !t.open && !m.far {
							// Buttress strips and blind niches articulate the retaining wall.
							let o = pa.midpoint(pb) + out * 0.6;
							let below = self.level(o.x, o.z).unwrap_or(self.rise.min(0.)).max(0.);
							let drop = t.y - below;
							let count = (pa.distance(pb) / 5.).floor() as usize;
							for q in 0..count {
								let c = pa.lerp(pb, (q as f32 + 0.5) / count as f32) + out * 0.25;
								m.within(c.with_y(below), yaw_of(out), |m| {
									m.slab([-1., 1.], [0.8, drop - 1.2], [0., 0.06], era.wall);
									m.arch(v(0., drop - 1.6, 0.08), 1.2, 0.2, 0., era.accent);
									m.slab([2.2, 2.8], [0., drop - 0.3], [0., 0.35], era.wall);
								});
							}
						}
					}
					_ => {}
				}
			}
		}
	}

	fn waterworks(&self, m: &mut Mason) {
		let era = self.era;
		let w = &self.contract.water;
		for seg in w.windows(2) {
			let (a, b) = (seg[0], seg[1]);
			let run = (b - a).xz().length();
			if a.y - b.y > 1. && b.z >= HZ - 0.01 {
				// The outlet spills down the outer face into the settlement's rill.
				m.rill(a.with_y(a.y - 0.45), b.with_y(a.y - 0.45), 0.8, era);
				m.fall(b.with_y(a.y) + Vec3::Z * 0.08, b.y, 1.0, 0.);
				continue;
			}
			if a.y - b.y > 1. {
				// A stepped cascade or a free fall between levels.
				let dir = (b - a).with_y(0.).normalize_or_zero();
				let lip = a + dir * (run * 0.4).min(1.);
				m.channel(a, lip, 0.8, era);
				m.fall(lip, b.y, 0.9, yaw_of(dir));
				if run > 1.5 {
					m.rill(lip.with_y(b.y - 0.45), b.with_y(b.y - 0.45), 0.8, era);
				}
				continue;
			}
			if run < 0.1 {
				continue;
			}
			let floor = self.level(a.x, a.z.clamp(-HZ + 0.1, HZ - 0.1)).unwrap_or(0.);
			let crossed = (0..=10).any(|i| {
				let c = a.lerp(b, i as f32 / 10.);
				self.on_route(c.x, c.z, floor, 1.2)
			});
			if a.y > UPPER && !crossed {
				m.channel(a, b, 0.8, era);
			} else {
				let y = floor.max(0.);
				m.rill(a.with_y(y), b.with_y(y), 0.7, era);
			}
		}
		// Inlet cistern head and outlet spout.
		if let (Some(i), Some(o)) = (w.first(), w.last()) {
			m.slab([i.x - 1.2, i.x + 1.2], [UPPER, UPPER + 1.4], [i.z, i.z + 1.2], era.accent);
			m.slab([o.x - 1., o.x + 1.], [0., 0.3], [o.z - 0.2, o.z + 0.3], era.accent);
		}
	}
}
