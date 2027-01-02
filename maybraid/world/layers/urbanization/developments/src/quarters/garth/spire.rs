//! Spire Court. A porous ring of attached shops wraps a deep hall and one
//! or two inhabited towers. The climb winds around a masonry core to an
//! ambulatory over the hall roof and on to a gallery under the crown.
use super::crown::Crown;
use super::kit::*;
use super::rooms::Piece::*;
use super::*;
use hollow::garth::Roof;

/// Height of the ambulatory and of the shared upper spans of the family.
pub const UPPER: f32 = 9.;
/// One full turn of the switchback.
const STOREY: f32 = 4.5;
const IN: f32 = 5.5;
const OUT: f32 = 6.3;
const RUN: f32 = 2.9;
const LA: f32 = -4.15;
const LB: f32 = -1.35;
const TURN: f32 = 4.2;
const HX: f32 = 28.;
const HZ: f32 = 32.;
const SHOP: f32 = 8.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpireForm {
	/// One dominant spire with smaller attendants.
	Sovereign,
	/// Two staggered spires of unequal age joined by a high gallery.
	Sisters,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpirePlot {
	/// A full corner plot.
	Corner,
	/// The south-east frontage is cut back along a diagonal.
	Wedge,
	/// The south-east corner steps in.
	Stepped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpireRank {
	Principal,
	Major,
	Minor,
}

/// Siting choices a settlement may fix. `None` leaves the choice to the seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpireSite {
	pub form: Option<SpireForm>,
	pub plot: Option<SpirePlot>,
	pub rank: SpireRank,
}

impl Default for SpireSite {
	fn default() -> Self {
		Self { form: None, plot: None, rank: SpireRank::Major }
	}
}

/// Faces of a tower in its own frame. The stair fills the west face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Face {
	South,
	East,
	North,
}

impl Face {
	fn dir(self) -> Vec3 {
		match self {
			Self::South => Vec3::Z,
			Self::East => Vec3::X,
			Self::North => Vec3::NEG_Z,
		}
	}
	/// Door centre on the inner wall line.
	fn sill(self) -> Vec3 {
		match self {
			Self::South => v(2.8, 0., IN),
			Self::East => v(IN, 0., 0.),
			Self::North => v(2.8, 0., -IN),
		}
	}
}

#[derive(Clone, Debug)]
struct Tower {
	at: Vec3,
	yaw: f32,
	storeys: u32,
	crown: Crown,
	height: f32,
	era: Era,
	doors: Vec<(u32, Face)>,
	paired: bool,
}

impl Tower {
	fn w(&self, p: Vec3) -> Vec3 {
		self.at + Quat::from_rotation_y(self.yaw) * p
	}
	fn top(&self) -> f32 {
		self.storeys as f32 * STOREY
	}
	fn room(&self, s: u32) -> Vec3 {
		self.w(v(2.8, s as f32 * STOREY, 0.))
	}
	fn porch(&self, s: u32, f: Face, reach: f32) -> Vec3 {
		self.w(f.sill() + f.dir() * (OUT - IN + reach) + Vec3::Y * s as f32 * STOREY)
	}
	fn climb(&self, from: u32, to: u32) -> Vec<Vec3> {
		let mut path = vec![self.room(from)];
		for s in from..to {
			let y = s as f32 * STOREY;
			for p in [
				v(1.4, y, TURN),
				v(LA, y, TURN),
				v(LA, y + STOREY * 0.5, -TURN),
				v(LB, y + STOREY * 0.5, -TURN),
				v(LB, y + STOREY, TURN),
			] {
				path.push(self.w(p));
			}
			path.push(self.w(v(1.4, y + STOREY, TURN)));
		}
		path.push(self.room(to));
		path
	}
	fn has(&self, s: u32, f: Face) -> bool {
		self.doors.contains(&(s, f))
	}
	fn outlook(&self) -> Vec3 {
		self.porch(self.storeys, Face::East, 1.7)
	}
}

pub(super) struct Plan {
	seed: u32,
	form: SpireForm,
	plot: SpirePlot,
	rank: SpireRank,
	towers: Vec<Tower>,
	era: Era,
	/// x0, x1, z0, z1 of the hall.
	hall: [f32; 4],
}

impl SpireSite {
	pub const HALF: Vec2 = vec2(HX, HZ);
	pub const UPPER: f32 = UPPER;

	pub fn form(self, seed: u32) -> SpireForm {
		self.form.unwrap_or(if seed.is_multiple_of(2) {
			SpireForm::Sovereign
		} else {
			SpireForm::Sisters
		})
	}
	pub fn plot(self, seed: u32) -> SpirePlot {
		self.plot.unwrap_or(
			[SpirePlot::Corner, SpirePlot::Wedge, SpirePlot::Stepped]
				[(SeededHash::new(seed).unit(71) * 2.999) as usize],
		)
	}

	pub(super) fn plan(self, seed: u32) -> Plan {
		let h = SeededHash::new(seed);
		let form = self.form(seed);
		let plot = self.plot(seed);
		let era = (h.unit(11) * Era::COUNT as f32) as u32;
		// The principal temple keeps to pale stone.
		let era = if self.rank == SpireRank::Principal { [3, 1][(era % 2) as usize] } else { era };
		let crown = (h.unit(12) * 4.) as u32;
		let (storeys, total) = match self.rank {
			SpireRank::Principal => (7, 175. + 15. * h.unit(13)),
			SpireRank::Major => (6, 125. + 20. * h.unit(13)),
			SpireRank::Minor => (5, 92. + 14. * h.unit(13)),
		};
		let tall = |c: Crown, t: f32, s: u32| {
			let k = match c {
				Crown::Dome => 0.82,
				Crown::Stages => 0.92,
				_ => 1.,
			};
			t * k - s as f32 * STOREY
		};
		let mut lead = Crown::of(crown);
		if lead == Crown::Dome && self.rank == SpireRank::Principal {
			lead = Crown::Shikhara;
		}
		let mut towers = Vec::new();
		let hall;
		match form {
			SpireForm::Sovereign => {
				let x = ((h.unit(14) - 0.5) * 4.).round();
				// Turned so the east face looks south into the hall.
				towers.push(Tower {
					at: v(x, 0., -17.),
					yaw: -FRAC_PI_2,
					storeys,
					crown: lead,
					height: tall(lead, total, storeys),
					era: Era::of(era),
					doors: vec![(0, Face::East), (2, Face::East), (2, Face::North)],
					paired: false,
				});
				hall = [x - 8., x + 8., -17. + OUT, 10.];
			}
			SpireForm::Sisters => {
				let old = if h.unit(15) < 0.5 { 0 } else { 2 };
				let young = [1, 3, 4][(h.unit(16) * 2.99) as usize];
				let other = Crown::of(crown + 1 + (h.unit(17) * 2.99) as u32);
				let fewer = (storeys - 1).max(5);
				// The elder faces east; the younger faces west across the
				// high gallery. Their east doors share the line z = -14.
				towers.push(Tower {
					at: v(-11.5, 0., -14.),
					yaw: 0.,
					storeys,
					crown: lead,
					height: tall(lead, total, storeys),
					era: Era::of(old),
					doors: vec![(0, Face::South), (2, Face::South), (4, Face::East)],
					paired: true,
				});
				towers.push(Tower {
					at: v(11.5, 0., -14.),
					yaw: PI,
					storeys: fewer,
					crown: other,
					height: tall(other, total * 0.8, fewer),
					era: Era::of(young),
					// Turned half round, local north looks south.
					doors: vec![(0, Face::North), (2, Face::North), (4, Face::East)],
					paired: true,
				});
				hall = [-18.5, -4.5, -14. + OUT, 10.];
			}
		}
		let era = towers[0].era;
		Plan { seed, form, plot, rank: self.rank, towers, era, hall }
	}
}

impl Plan {
	fn axis(&self) -> f32 {
		(self.hall[0] + self.hall[1]) * 0.5
	}
	fn sisters(&self) -> bool {
		self.form == SpireForm::Sisters
	}
	fn upper_z(&self) -> f32 {
		if self.sisters() {
			-2.
		} else {
			self.towers[0].porch(2, Face::North, 0.).z
		}
	}
	fn upper_gate(&self) -> Vec3 {
		v(HX, UPPER, self.upper_z())
	}
	fn side_z(&self) -> f32 {
		4.
	}
	/// Service gate and the yard behind it.
	fn service(&self) -> (Vec3, [f32; 4]) {
		if self.sisters() {
			(v(0., 0., -HZ), [-8., 8., -HZ, -22.])
		} else {
			(v(-21., 0., -HZ), [-HX, -14., -HZ, -13.])
		}
	}
	fn rebates(&self) -> Vec<Envelope> {
		match self.plot {
			SpirePlot::Corner => vec![],
			SpirePlot::Stepped => vec![Envelope::new("rebate", [16., HX], [0., 0.], [18., HZ])],
			SpirePlot::Wedge => (0..4)
				.map(|i| {
					let s = 4. * i as f32;
					Envelope::new("rebate", [HX - 4. - s, HX - s], [0., 0.], [16. + s, HZ])
				})
				.collect(),
		}
	}

	pub fn contract(&self) -> GarthContract {
		let mut c = GarthContract::default();
		let g = self.axis();
		let [x0, x1, z0, z1] = self.hall;
		let front = v(g, 0., HZ);
		c.gate(GateRole::Public, front, Vec2::Y, 6.);
		let side = v(HX, 0., self.side_z());
		c.gate(GateRole::Side, side, Vec2::X, 3.6);
		let (service, _) = self.service();
		c.gate(GateRole::Service, service, Vec2::NEG_Y, 3.6);
		c.gate(GateRole::Upper, self.upper_gate(), Vec2::X, 3.);
		c.grades.push(Envelope::new("court", [-HX, HX], [0., 0.], [-HZ, HZ]));
		c.grades.push(Envelope::new("ambulatory", [x0, x1], [UPPER, UPPER], [z0, z1]));
		c.rebates = self.rebates();
		c.clearances
			.push(Envelope::new("gate", [g - 3., g + 3.], [0., 4.5], [HZ - SHOP, HZ]));
		c.clearances
			.push(Envelope::new("nave", [g - 1.5, g + 1.5], [0., 6.], [z0 + 1., z1]));
		c.clearances.push(Envelope::new(
			"side passage",
			[x1, HX],
			[0., 3.5],
			[self.side_z() - 1.5, self.side_z() + 1.5],
		));

		let t = &self.towers[0];
		let f0 = t.doors[0].1;
		let e = t.porch(0, f0, 1.5);
		let mut climb = vec![
			front,
			v(g, 0., 17.),
			v(g, 0., z1 - 2.),
			v(g, 0., e.z + 4.),
			v(e.x, 0., e.z + 2.),
			e,
		];
		climb.extend(t.climb(0, 2));
		let landing = t.porch(2, f0, 2.);
		let end = v(g, UPPER, z1 - 3.5);
		climb.extend([landing, end, landing]);
		climb.extend(t.climb(2, t.storeys));
		climb.push(t.outlook());
		c.route("climb", GateRole::Public, climb);

		let z = self.upper_z();
		let mut high = vec![t.room(2)];
		if self.sisters() {
			high.push(v(landing.x, UPPER, z));
		} else {
			high.push(t.porch(2, Face::North, 1.5));
		}
		high.push(self.upper_gate());
		c.route("high approach", GateRole::Upper, high);
		c.route("side exit", GateRole::Side, vec![v(g, 0., self.side_z()), side]);
		c.route("service", GateRole::Service, self.service_walk());
		if self.sisters() {
			let b = &self.towers[1];
			let mut cross = vec![t.room(4)];
			cross.extend(b.climb(4, b.storeys));
			cross.push(b.outlook());
			c.route("sister gallery", GateRole::Upper, cross);
			let door = b.porch(0, Face::North, 1.5);
			c.route(
				"sister door",
				GateRole::Side,
				vec![v(door.x, 0., self.side_z()), door, b.room(0)],
			);
		}
		for x in self.span_piers() {
			c.piers.push(Envelope::new(
				"span pier",
				[x - 0.5, x + 0.5],
				[0., UPPER],
				[z - 1.5, z + 1.5],
			));
		}
		for t in &self.towers {
			c.closed.push(Envelope::new(
				"crown and finial",
				[t.at.x - OUT, t.at.x + OUT],
				[t.top() + 5., t.top() + t.height],
				[t.at.z - OUT, t.at.z + OUT],
			));
			c.crown = c.crown.max(t.top() + t.height);
		}
		for (at, r, shaft, crown) in self.attendants() {
			c.closed.push(Envelope::new(
				"attendant pinnacle",
				[at.x - r, at.x + r],
				[at.y, at.y + shaft + crown],
				[at.z - r, at.z + r],
			));
		}
		c
	}

	fn span_start(&self) -> f32 {
		if self.sisters() {
			self.hall[1]
		} else {
			self.towers[0].at.x + OUT
		}
	}
	fn span_piers(&self) -> Vec<f32> {
		let a = self.span_start();
		let n = ((HX - a) / 8.).ceil() as usize;
		(1..n)
			.map(|i| a + (HX - a) * i as f32 / n as f32)
			.filter(|x| !self.sisters() || (x.abs() > 2.5 && (x - 8.7).abs() > 2.5))
			.collect()
	}

	fn service_walk(&self) -> Vec<Vec3> {
		let (gate, _) = self.service();
		let x0 = self.hall[0];
		if self.sisters() {
			vec![gate, v(0., 0., self.side_z())]
		} else {
			let lane = x0 - 3.5;
			vec![
				gate,
				v(gate.x, 0., -16.),
				v(lane, 0., -16.),
				v(lane, 0., -2.),
				v(self.axis(), 0., -2.),
			]
		}
	}

	/// Closed pinnacles: foot, half width, shaft and crown heights.
	fn attendants(&self) -> Vec<(Vec3, f32, f32, f32)> {
		let h = SeededHash::new(self.seed);
		let k = match self.rank {
			SpireRank::Principal => 1.8,
			SpireRank::Major => 1.4,
			SpireRank::Minor => 1.05,
		};
		let [x0, x1, _, z1] = self.hall;
		let mut out = Vec::new();
		let mut add = |at: Vec3, r: f32, s: f32, i: u32| {
			let s = s * k * (0.85 + 0.3 * h.unit(300 + i));
			let r = r * 1.15;
			out.push((at, r, s * 0.85, (s * 0.7 + 6.).min(r * 11.)));
		};
		add(v(x0 + if self.sisters() { 1.8 } else { 1.2 }, 0., z1 + 1.6), 2.2, 16., 0);
		add(v(x1 - 1.2, 0., z1 + 1.6), 2.2, 16., 1);
		if self.sisters() {
			add(v(-23.5, 0., -26.), 3.2, 32., 2);
			add(v(-23.8, 0., -10.), 2.6, 22., 3);
			add(v(14., 0., -27.), 3.0, 26., 4);
			add(v(23.5, 0., -14.), 2.8, 20., 5);
		} else {
			let t = self.towers[0].at;
			add(v(t.x - 4., 0., -28.), 2.8, 34., 2);
			add(v(t.x + 12., 0., -27.), 3.2, 30., 3);
			add(v(t.x + 13.5, 0., -5.), 2.6, 22., 4);
			add(v(-24., 0., -8.5), 2.4, 20., 5);
		}
		out
	}

	pub fn build(&self, far: bool) -> Quarter {
		let mut m = Mason::new(self.seed, far);
		self.ground(&mut m);
		self.frontage(&mut m);
		self.hall(&mut m);
		for (i, t) in self.towers.iter().enumerate() {
			t.build(&mut m, i as u32);
		}
		self.spans(&mut m);
		self.courts(&mut m);
		for (i, (at, r, shaft, crown)) in self.attendants().into_iter().enumerate() {
			let t = &self.towers[if self.sisters() && at.x > 0. { 1 } else { 0 }];
			let kind = match t.crown {
				Crown::Dome | Crown::Stages if i >= 2 => t.crown,
				Crown::Dome | Crown::Stages => Crown::Shikhara,
				other => other,
			};
			let crown = if kind == Crown::Dome { crown.min(r * 4.) } else { crown };
			m.attendant(at, r, shaft, crown, kind, t.era);
		}
		let t = &self.towers[0];
		let g = self.axis();
		let peak = t.top() + t.height;
		m.view("spire-far", v(90., 30., 230.), v(0., peak * 0.45, 0.), 0.8);
		m.view("spire-court", v(60., 48., 80.), v(0., 22., -6.), 0.95);
		m.view("spire-gate", v(g + 2., 1.7, HZ + 9.), v(g, 9., 10.), 1.1);
		m.view("spire-hall", v(g + 1., 1.7, self.hall[3] - 1.5), v(g, 3.5, self.hall[2]), 1.2);
		m.view(
			"spire-ambulatory",
			v(g + 3., UPPER + 1.7, self.hall[3] - 2.),
			v(t.at.x, UPPER + 12., t.at.z),
			1.2,
		);
		let o = t.outlook();
		let d = (o - t.at).with_y(0.).normalize_or_zero();
		m.view("spire-outlook", o + Vec3::Y * 1.7 - d * 0.8, o + d * 40. - Vec3::Y * 8., 1.1);
		if !far {
			m.q.public_walk = Some([v(g, 0., HZ - 1.), v(g, 0., self.hall[2] + 4.)]);
		}
		m.finish()
	}

	fn ground(&self, m: &mut Mason) {
		let cut = match self.plot {
			SpirePlot::Corner => 0.,
			SpirePlot::Stepped => 12.,
			SpirePlot::Wedge => 16.,
		};
		let zc = if self.plot == SpirePlot::Stepped { 18. } else { 16. };
		if cut == 0. {
			m.deck([-HX, HX], [-HZ, HZ], 0., 4., FLAGS);
		} else {
			m.deck([-HX, HX], [-HZ, zc], 0., 4., FLAGS);
			m.deck([-HX, HX - cut], [zc, HZ], 0., 4., FLAGS);
			for r in self.rebates() {
				if self.plot == SpirePlot::Wedge {
					m.deck([r.lo.x, r.hi.x], [zc, r.lo.z], 0., 4., FLAGS);
				}
			}
		}
		if !m.far {
			let g = self.axis();
			m.slab([g - 2.6, g + 2.6], [0., 0.02], [self.hall[3], HZ], PALE);
			for s in [-1., 1.] {
				m.slab([g + s * 2.6, g + s * 2.9], [0., 0.03], [self.hall[3], HZ], self.era.accent);
			}
		}
	}

	fn frontage(&self, m: &mut Mason) {
		let g = self.axis();
		let era = self.era;
		let f = HZ - 0.6;
		let e = HX - 0.6;
		let back = f - SHOP;
		// Street fronts face outward; the gate passage splits the south row.
		let east_end = match self.plot {
			SpirePlot::Corner => e,
			SpirePlot::Stepped => 16.,
			SpirePlot::Wedge => 11.4,
		};
		m.row(v(-e, 0., f), v(g - 4., 0., f), Vec2::Y, SHOP, (2, 3), Roof::Mixed, 1000);
		m.row(v(g + 4., 0., f), v(east_end, 0., f), Vec2::Y, SHOP, (2, 3), Roof::Mixed, 1100);
		// Gatehouse.
		for s in [-1., 1.] {
			m.slab([g + s * 3., g + s * 4.], [0., 11.], [back, HZ - 0.2], era.wall);
			m.kiosk(v(g + s * 3.5, 11.4, HZ - 4.5), 1.6, era);
		}
		m.slab([g - 4., g + 4.], [5.5, 11.], [back, HZ - 0.2], era.wall);
		m.slab([g - 4.3, g + 4.3], [11., 11.4], [back - 0.2, HZ], era.trim);
		m.slab([g - 4.1, g + 4.1], [5.5, 6.1], [HZ - 0.3, HZ - 0.05], era.accent);
		if !m.far {
			m.arch(v(g, 3.6, HZ - 0.6), 3.4, 0.8, 0., era.trim);
			m.arch(v(g, 3.6, back + 0.4), 3.4, 0.8, 0., era.trim);
			m.slab([g - 1.6, g + 1.6], [7.4, 10.], [HZ - 0.25, HZ - 0.1], era.glaze);
			m.q.torus(v(g, 8.7, HZ - 0.1), 1.0, 0.1, Quat::from_rotation_x(FRAC_PI_2), era.metal);
		}
		m.light(v(g, 4.5, HZ - 4.5), 9000., 9.);

		// West row.
		let west_from = if self.sisters() { -5. } else { -4.5 };
		m.row(v(-e, 0., west_from), v(-e, 0., back), Vec2::NEG_X, SHOP, (1, 3), Roof::Mixed, 1200);
		// East row, broken by the side passage.
		let sz = self.side_z();
		let east_to = match self.plot {
			SpirePlot::Corner => back,
			SpirePlot::Stepped => 18.,
			SpirePlot::Wedge => 16.,
		};
		m.row(v(e, 0., sz + 2.2), v(e, 0., east_to), Vec2::X, SHOP, (2, 3), Roof::Mixed, 1300);
		if !self.sisters() {
			m.row(v(e, 0., -8.), v(e, 0., sz - 2.2), Vec2::X, SHOP, (1, 2), Roof::Garden, 1400);
		}
		// A covered room bridges the side passage.
		m.slab([e - SHOP, e], [4., 8.], [sz - 2.2, sz + 2.2], Finish::WornLime.tint(0xdcc4a0));
		m.slab([e - SHOP, e], [8., 8.3], [sz - 2.2, sz + 2.2], era.glaze);
		if !m.far {
			m.slab([e, e + 0.1], [5.2, 7.], [sz - 1., sz + 1.], SHADE);
		}

		match self.plot {
			SpirePlot::Corner => {}
			SpirePlot::Stepped => {
				// The stepped corner keeps a garden wall and a narrow shop door.
				m.wall(vec2(16.3, 18.), vec2(16.3, HZ - 0.3), [0., 3.], 0.6, &[], era.base);
				m.wall(vec2(16., 17.7), vec2(HX, 17.7), [0., 3.], 0.6, &[(2., 2.4, 2.6)], era.base);
			}
			SpirePlot::Wedge => {
				// A diagonal arcade follows the cut.
				for i in 0..4 {
					let r = self.rebates()[i];
					m.wall(
						vec2(r.lo.x, r.lo.z - 0.3),
						vec2(r.hi.x, r.lo.z - 0.3),
						[0., 1.2],
						0.5,
						&[],
						era.base,
					);
					m.wall(
						vec2(r.lo.x - 0.3, r.lo.z),
						vec2(r.lo.x - 0.3, r.lo.z + 4.),
						[0., 1.2],
						0.5,
						&[],
						era.base,
					);
				}
				// Stop short of the shop rows at either end.
				let (from, to) = (v(21.5, 0., 17.5), v(13., 0., 26.));
				m.arcade(from, to, 5., era);
				let mid = from.midpoint(to) - v(1.4, 0., 1.4);
				m.within(mid, yaw_of(to - from), |m| {
					m.slab([-2.2, 2.2], [5., 5.5], [-4.5, 4.5], era.wall);
					m.slab([-2.4, 2.4], [5.5, 5.8], [-4.7, 4.7], era.glaze);
				});
				m.kiosk(mid + Vec3::Y * 5.8, 2.0, era);
			}
		}
	}

	fn hall(&self, m: &mut Mason) {
		let [x0, x1, z0, z1] = self.hall;
		let g = self.axis();
		let era = self.era;
		let roof = UPPER;
		if m.far {
			m.slab([x0, x1], [0., roof], [z0, z1], era.wall);
			m.slab([x0 - 0.3, x1 + 0.3], [roof - 0.6, roof], [z0, z1 + 0.3], era.trim);
			m.slab([g - 2., g + 2.], [0., 5.], [z1, z1 + 0.1], 0x3a2c28);
			for s in [x0 + 1.5, x1 - 1.5] {
				m.slab([s - 1., s + 1.], [roof, roof + 1.2], [z0 + 3., z1 - 3.], 0x4f7a3a);
			}
			return;
		}
		let t = 1.0;
		let len = z1 - z0;
		let west_doors: &[(f32, f32, f32)] =
			if self.sisters() { &[] } else { &[(-2. - z0, 3., 4.)] };
		m.wall(
			vec2(x0 + t / 2., z0),
			vec2(x0 + t / 2., z1),
			[0., roof - 0.5],
			t,
			west_doors,
			era.wall,
		);
		m.wall(
			vec2(x1 - t / 2., z0),
			vec2(x1 - t / 2., z1),
			[0., roof - 0.5],
			t,
			&[(self.side_z() - z0, 3.6, 4.)],
			era.wall,
		);
		m.wall(
			vec2(x0, z1 - t / 2.),
			vec2(x1, z1 - t / 2.),
			[0., roof - 0.5],
			t,
			&[(g - x0, 5., 5.5)],
			era.wall,
		);
		// Close the back wall beside the tower.
		let tw = &self.towers[0];
		m.slab([x0, tw.at.x - OUT], [0., roof - 0.5], [z0 - 0.8, z0], era.wall);
		m.slab([tw.at.x + OUT, x1], [0., roof - 0.5], [z0 - 0.8, z0], era.wall);
		m.deck([x0, x1], [z0, z1], roof, 0.5, PALE);
		m.slab([x0 + t, x1 - t], [0., 0.02], [z0, z1 - t], marble(0xcbb89c));
		// Portal.
		m.arch(v(g, 3.4, z1 + 0.1), 3.1, 0.6, 0., era.trim);
		m.arch(v(g, 3.4, z1 + 0.3), 3.6, 0.4, 0., era.accent);
		m.slab([x0 - 0.2, x1 + 0.2], [roof - 1.2, roof - 0.6], [z1, z1 + 0.25], era.accent);
		// Buttresses and blind windows outside.
		let bays = (len / 5.).floor() as usize;
		for i in 0..bays {
			let z = z0 + (i as f32 + 0.5) * len / bays as f32;
			for (x, s) in [(x0, -1.), (x1, 1.)] {
				m.slab([x, x + s * 0.08], [4.8, 7.2], [z - 0.7, z + 0.7], SHADE);
				m.arch(v(x + s * 0.1, 7.2, z), 0.9, 0.3, FRAC_PI_2, era.trim);
				let zb = z0 + i as f32 * len / bays as f32;
				let near_door = (s > 0. && (zb - self.side_z()).abs() < 2.6)
					|| (s < 0. && !self.sisters() && (zb + 2.).abs() < 2.4);
				if !near_door && i > 0 && !(self.sisters() && s < 0.) {
					m.slab([x, x + s * 0.7], [0., 6.5], [zb - 0.4, zb + 0.4], era.base);
				}
			}
		}
		// Colonnade inside.
		let aisle = (x1 - x0) * 0.5 - 3.6;
		let door_x = tw.porch(0, tw.doors[0].1, 0.).x;
		for i in 0..bays {
			let z = z0 + 2.5 + i as f32 * (len - 5.) / (bays - 1).max(1) as f32;
			for s in [-1., 1.] {
				if i > 0 || (g + s * aisle - door_x).abs() > 2.5 {
					m.column(v(g + s * aisle, 0., z), 0.45, 6., era);
				}
				m.slab(
					[g + s * aisle - 0.4, g + s * aisle + 0.4],
					[7.6, roof - 0.5],
					[z - len / bays as f32 * 0.5, z + len / bays as f32 * 0.5],
					era.wall,
				);
				if i + 1 < bays {
					let step = (len - 5.) / (bays - 1) as f32;
					m.q.arc(
						v(g + s * aisle, 6., z + step * 0.5),
						v(step * 0.5, 1.7, 0.7),
						Quat::from_rotation_y(FRAC_PI_2),
						180,
						80,
						era.trim,
					);
				}
			}
			m.slab([x0 + t, x1 - t], [roof - 0.9, roof - 0.5], [z - 0.25, z + 0.25], TIMBER);
		}
		for i in 0..3 {
			m.light(v(g, 5.5, z0 + len * (0.2 + 0.3 * i as f32)), 40000., 16.);
		}
		let side = self.side_z();
		let sisters = self.sisters();
		m.chamber("nave", v(x0, 0., z0), v(x1, roof, z1), |p| {
			p.push((Rug(2.6, len - 6.), v(g, 0.02, (z0 + z1) * 0.5 + 1.), 0.));
			for i in 0..4 {
				let z = z0 + 6. + i as f32 * 2.6;
				if z > z1 - 3. {
					break;
				}
				for s in [-1., 1.] {
					let blocked = if s > 0. {
						(z - side).abs() < 2.6
					} else {
						!sisters && (z + 2.).abs() < 2.4
					};
					if !blocked {
						p.push((Pew, v(g + s * (aisle - 2.0) + s * 0.4, 0., z), PI));
					}
				}
			}
			for i in 0..3 {
				p.push((Lantern(3.), v(g, roof - 3.6, z0 + len * (0.2 + 0.3 * i as f32)), 0.));
			}
			for s in [-1., 1.] {
				let x = if s < 0. { x0 + 1.5 } else { x1 - 1.5 };
				p.push((Votive, v(x, 0., z1 - 3.), -s * FRAC_PI_2));
				p.push((Banner, v(x - s * 0.4, 4.5, z0 + 8.), -s * FRAC_PI_2));
			}
		});
		// Side altars stand clear of the tower door.
		let door = tw.porch(0, tw.doors[0].1, 0.).x;
		m.chamber("sanctum", v(x0, 0., z0), v(x1, roof, z0 + 6.), |p| {
			for s in [-1., 1.] {
				let x = g + s * 4.6;
				if (x - door).abs() > 3.4 {
					p.push((Altar, v(x, 0., z0 + 1.3), 0.));
				}
			}
		});

		// Roof ambulatory with planted edges.
		let y = roof;
		let edge = |x: f32, z: f32| v(x, y, z);
		m.planted_parapet(edge(x0 + 0.3, z0 + 0.5), edge(x0 + 0.3, z1 - 1.), Vec3::NEG_X, era, 50);
		m.parapet(edge(x0 + 3.6, z1 - 0.3), edge(x1 - 3.6, z1 - 0.3), era);
		if sisters {
			let uz = self.upper_z();
			m.parapet(edge(x1 - 0.3, z0), edge(x1 - 0.3, uz - 1.6), era);
			m.planted_parapet(edge(x1 - 0.3, uz + 1.6), edge(x1 - 0.3, z1 - 1.), Vec3::X, era, 60);
		} else {
			m.planted_parapet(edge(x1 - 0.3, z0 + 0.5), edge(x1 - 0.3, z1 - 1.), Vec3::X, era, 60);
		}
		for (x, s) in [(x0, 1.), (x1, -1.)] {
			let inner = if s > 0. { tw.at.x - OUT } else { tw.at.x + OUT };
			m.parapet(edge(x, z0 + 0.15), edge(inner, z0 + 0.15), era);
		}
		for s in [-1., 1.] {
			let x = g + s * ((x1 - x0) * 0.5 - 2.2);
			m.bed([x - 0.8, x + 0.8], [z1 - 9., z1 - 4.], y, era, 70 + (s as i32 + 1) as u32 * 40);
			m.tree(v(x, y + 0.5, z1 - 6.5), 3);
			if !sisters || s < 0. {
				m.cypress(v(x, y, z0 + 3.), 5.);
			}
		}
		m.walk(circuit(v(g, y, z1 - 3.), v(g, y, (z0 + 5.).max(self.upper_z() + 3.)), 1.2));
	}

	fn spans(&self, m: &mut Mason) {
		let era = self.era;
		let z = self.upper_z();
		let a = self.span_start();
		m.span(v(a, UPPER, z), v(HX, UPPER, z), 3.2, era, false);
		for x in self.span_piers() {
			for s in [-1., 1.] {
				m.slab(
					[x - 0.45, x + 0.45],
					[0., UPPER - 0.5],
					[z + s * 1.2 - 0.4, z + s * 1.2 + 0.4],
					era.base,
				);
			}
		}
		if self.sisters() {
			let (ta, tb) = (&self.towers[0], &self.towers[1]);
			let (p, q) = (ta.porch(4, Face::East, 0.), tb.porch(4, Face::East, 0.));
			m.span(p, q, 3.4, ta.era, true);
			if !m.far {
				let mid = p.midpoint(q);
				let half = (q.x - p.x) * 0.5;
				m.q.arc(
					mid - Vec3::Y * 4.6,
					v(half, 4.2, 2.6),
					Quat::IDENTITY,
					180,
					85,
					ta.era.wall,
				);
			}
		}
	}

	fn courts(&self, m: &mut Mason) {
		let era = self.era;
		let g = self.axis();
		let [x0, x1, ..] = self.hall;
		// Forecourt pools and trees either side of the processional way.
		for s in [-1., 1.] {
			let x = g + s * 7.5;
			if x - 3. < -HX + SHOP + 1. || x + 3. > 11. && self.plot != SpirePlot::Corner {
				continue;
			}
			m.pool([x - 2.6, x + 2.6], [16.5, 20.5], 0., era);
			m.tree(v(x + s * 4.6, 0., 18.5), 200 + (s + 1.) as u32);
			m.tree(v(x, 0., 22.), 204 + (s + 1.) as u32);
			m.lamp(v(g + s * 3.6, 0., 21.5));
			m.cypress(v(g + s * 3.8, 0., 15.5), 6.);
		}
		if self.sisters() {
			m.bed([3., 9.], [9., 13.], 0., era, 400);
			m.tree(v(6., 0.5, 11.), 210);
			m.fountain(v(6., 0., 19.), 2.2, era);
			m.walk(ring_walk(v(6., 0., 19.), 3.6, 3.2));
		} else {
			m.tree(v(x1 + 5., 0., 12.), 211);
			m.bed([x1 + 3., x1 + 8.], [-1., 1.], 0., era, 420);
			m.walk(circuit(v(x1 + 2., 0., self.side_z()), v(HX - 10., 0., self.side_z()), 0.7));
			m.tree(v(x0 - 7., 0., 8.), 212);
			m.tree(v(x0 - 7.5, 0., -8.), 213);
			m.tree(v(x1 + 8., 0., 9.), 214);
			m.tree(v(x1 + 3., 0., -10.), 215);
		}
		// Service yard.
		let (gate, [a, b, c, d]) = self.service();
		m.wall(
			vec2(a, c + 0.4),
			vec2(b, c + 0.4),
			[0., 3.2],
			0.8,
			&[(gate.x - a, 3.6, 3.2)],
			era.base,
		);
		m.slab([gate.x - 2.4, gate.x + 2.4], [3.2, 4.], [c, c + 0.8], era.trim);
		if !self.sisters() {
			m.wall(vec2(a + 0.4, c), vec2(a + 0.4, d), [0., 3.2], 0.8, &[], era.base);
			m.wall(vec2(b - 0.4, c), vec2(b - 0.4, -19.), [0., 3.2], 0.8, &[], era.base);
			// Store shed along the west wall.
			m.slab([a + 0.8, a + 4.], [3.4, 3.7], [c + 2., c + 12.], tile(0xa8553a));
			for z in [c + 2.2, c + 7., c + 11.8] {
				m.slab([a + 3.6, a + 3.9], [0., 3.4], [z - 0.15, z + 0.15], TIMBER);
			}
			m.chamber("service yard", v(a, 0., c), v(b, 4., d), |p| {
				p.push((Crates, v(a + 2.2, 0., c + 4.), FRAC_PI_2));
				p.push((Jars, v(a + 2.2, 0., c + 8.), FRAC_PI_2));
				p.push((Crates, v(a + 2.2, 0., c + 10.5), FRAC_PI_2));
				p.push((Jars, v(b - 1.5, 0., c + 5.), -FRAC_PI_2));
				p.push((Potting, v(b - 1.5, 0., c + 9.), -FRAC_PI_2));
			});
			m.wall(vec2(-14., -HZ + 0.4), vec2(HX, -HZ + 0.4), [0., 4.], 0.8, &[], era.base);
			m.wall(vec2(HX - 0.4, -HZ), vec2(HX - 0.4, -8.), [0., 4.], 0.8, &[], era.base);
			m.tree(v(22., 0., -12.), 220);
			m.tree(v(4., 0., -28.5), 221);
			m.tree(v(23., 0., -21.), 224);
			m.tree(v(-10., 0., -29.), 225);
		} else {
			m.wall(vec2(-HX, c + 0.4), vec2(a, c + 0.4), [0., 4.], 0.8, &[], era.base);
			m.wall(vec2(b, c + 0.4), vec2(HX, c + 0.4), [0., 4.], 0.8, &[], era.base);
			m.wall(vec2(-HX + 0.4, -HZ), vec2(-HX + 0.4, -5.), [0., 4.], 0.8, &[], era.base);
			m.wall(
				vec2(HX - 0.4, -HZ),
				vec2(HX - 0.4, self.side_z() - 2.2),
				[0., 4.],
				0.8,
				&[],
				era.base,
			);
			m.slab([a + 0.5, a + 4.], [3.4, 3.7], [c + 1.5, d], tile(0xa8553a));
			for z in [c + 1.7, d - 0.2] {
				m.slab([a + 3.6, a + 3.9], [0., 3.4], [z - 0.15, z + 0.15], TIMBER);
			}
			m.chamber("service yard", v(a, 0., c), v(b, 4., d), |p| {
				p.push((Crates, v(a + 2., 0., c + 4.), FRAC_PI_2));
				p.push((Jars, v(a + 2., 0., c + 7.5), FRAC_PI_2));
				p.push((Crates, v(b - 2., 0., c + 4.), -FRAC_PI_2));
			});
			m.tree(v(23., 0., -26.), 222);
			m.tree(v(22., 0., -6.5), 223);
			m.tree(v(-23., 0., -18.), 226);
			m.tree(v(16., 0., 11.), 227);
			m.tree(v(-23.5, 0., 18.), 228);
		}
	}
}

impl Mason {
	/// A level walkway between two points on one axis.
	fn span(&mut self, a: Vec3, b: Vec3, w: f32, era: Era, covered: bool) {
		let d = b - a;
		let len = d.xz().length();
		self.within(a, yaw_of(d), |m| {
			m.deck([-w / 2., w / 2.], [0., len], 0., 0.5, era.wall);
			if !m.far {
				m.deck([-w / 2. + 0.3, w / 2. - 0.3], [0., len], 0.01, 0.02, PALE);
			}
			for s in [-1., 1.] {
				let x = s * (w / 2. - 0.15);
				m.parapet(v(x, 0., 0.), v(x, 0., len), era);
				if !m.far {
					m.slab([x - 0.2, x + 0.2], [-0.4, -0.15], [0., len], era.accent);
				}
			}
			if covered {
				let n = (len / 3.5).round().max(1.) as usize;
				for i in 0..=n {
					let z = 0.3 + (len - 0.6) * i as f32 / n as f32;
					for s in [-1., 1.] {
						m.q.cylinder(v(s * (w / 2. - 0.15), 2., z), 0.14, 2., era.trim);
					}
				}
				m.slab([-w / 2. - 0.2, w / 2. + 0.2], [3., 3.3], [0., len], era.trim);
				m.q.vault(v(0., 3.3, len / 2.), v(w + 0.4, 1.2, len), era.glaze);
			}
		});
	}
}

impl Tower {
	fn build(&self, m: &mut Mason, id: u32) {
		let era = self.era;
		let top = self.top();
		m.within(self.at, self.yaw, |m| {
			if m.far {
				m.slab([-OUT, OUT], [0., top], [-OUT, OUT], era.wall);
				for s in 0..self.storeys {
					let y = s as f32 * STOREY;
					m.slab(
						[-OUT - 0.3, OUT + 0.3],
						[y + STOREY - 0.4, y + STOREY],
						[-OUT - 0.3, OUT + 0.3],
						era.trim,
					);
					for k in 0..4 {
						m.within(Vec3::ZERO, k as f32 * FRAC_PI_2, |m| {
							m.slab([-1.2, 1.2], [y + 1.2, y + 3.4], [OUT, OUT + 0.1], 0x3a3034);
						});
					}
				}
			} else {
				self.shaft(m, id);
			}
			// Corner buttresses step in as they rise.
			for (sx, sz) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
				let p = v(sx * OUT, 0., sz * OUT);
				m.q.block(p + Vec3::Y * top * 0.3, v(1.8, top * 0.6, 1.8), era.base);
				m.q.block(p + Vec3::Y * top * 0.8, v(1.3, top * 0.4, 1.3), era.wall);
			}
			// A battered podium wraps the lower shaft on its blind west face.
			for (i, (reach, h)) in [(3.2, 0.3), (1.8, 0.55)].into_iter().enumerate() {
				let h = top * h;
				m.slab(
					[-OUT - reach, -OUT],
					[0., h],
					[-OUT + 1. + i as f32, OUT - 1. - i as f32],
					if i == 0 { era.base } else { era.wall },
				);
				m.slab(
					[-OUT - reach - 0.2, -OUT],
					[h, h + 0.4],
					[-OUT + 0.8 + i as f32, OUT - 0.8 - i as f32],
					era.trim,
				);
				for z in [-3., 0., 3.] {
					m.q.ball(v(-OUT - reach + 0.6, h + 0.9, z), v(0.9, 0.8, 1.3), matte(LEAVES[i]));
				}
			}
			// Crown gallery.
			let g = OUT + 3.;
			m.deck([-g, g], [-g, g], top, 0.6, era.trim);
			if !m.far {
				// Re-open the stairwell cut by the gallery deck.
				m.q.parts.pop();
				m.pierced([-g, g], [-g, g], [-IN, 0., -IN, RUN], top, 0.6, PALE);
			}
			m.slab([-g + 0.8, g - 0.8], [top - 1.4, top - 0.6], [-g + 0.8, g - 0.8], era.accent);
			if !m.far {
				m.q.parts.pop();
				m.pierced(
					[-g + 0.8, g - 0.8],
					[-g + 0.8, g - 0.8],
					[-OUT, OUT, -OUT, OUT],
					top - 0.6,
					0.8,
					era.accent,
				);
			}
			let r = g - 0.2;
			let corners = [v(-r, top, -r), v(r, top, -r), v(r, top, r), v(-r, top, r)];
			for i in 0..4 {
				m.parapet(corners[i], corners[(i + 1) % 4], era);
			}
			// Open lantern carrying the crown.
			let posts = 5.6;
			for i in 0..12 {
				let a = (i as f32 + 0.5) * TAU / 12.;
				let p = v(a.cos() * 6.6, top, a.sin() * 6.6);
				let p =
					p.clamp(v(-posts - 0.4, top, -posts - 0.4), v(posts + 0.4, top, posts + 0.4));
				m.column(p, 0.4, 5., era);
			}
			for (sx, sz) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
				m.within(v(sx * (g - 0.6), top, sz * (g - 0.6)), 0., |m| {
					m.q.block(Vec3::Y * 1.5, v(1.2, 3., 1.2), era.wall);
					m.bud(0.7, 6., era);
				});
			}
			m.slab(
				[-OUT - 0.4, OUT + 0.4],
				[top + 5., top + 6.],
				[-OUT - 0.4, OUT + 0.4],
				era.wall,
			);
			m.slab(
				[-OUT - 0.7, OUT + 0.7],
				[top + 6., top + 6.5],
				[-OUT - 0.7, OUT + 0.7],
				era.trim,
			);
			if !m.far {
				m.parapet(v(0.1, top, -IN), v(0.1, top, RUN), era);
				m.parapet(v(-IN, top, RUN + 0.1), v(-2.8, top, RUN + 0.1), era);
				m.light(v(2.8, top + 3.5, 0.), 12000., 12.);
				m.chamber("crown gallery", v(-g, top, -g), v(g, top + 5., g), |p| {
					p.push((Rug(3., 5.), v(2.8, 0. + top, 0.), 0.));
					p.push((Votive, v(2.8, top, -4.6), 0.));
					p.push((Lantern(1.5), v(2.8, top + 3.5, 0.), 0.));
				});
			}
			let r = (8. + self.height / 22.).min(if self.paired { 10. } else { 13.5 })
				+ if self.crown == Crown::Dome { 1. } else { 0. };
			// Corbel out beneath the monument.
			m.within(Vec3::Y * (top + 6.5), 0., |m| {
				m.course(0., 3., 7.5, r * 1.05, era.wall);
				m.course(3., 1., r * 1.1, r * 1.1, era.trim);
				m.within(Vec3::Y * 4., 0., |m| m.monument(self.crown, r, self.height - 10.5, era));
			});
		});
	}

	fn shaft(&self, m: &mut Mason, id: u32) {
		let era = self.era;
		let t = OUT - IN;
		let w = IN + t / 2.;
		for s in 0..self.storeys {
			let y = s as f32 * STOREY;
			let ys = [y, y + STOREY];
			let door =
				|f: Face, at: f32| if self.has(s, f) { vec![(at, 2.6, 3.2)] } else { vec![] };
			let skin = if s == 0 { era.base } else { era.wall };
			m.wall(vec2(-w, -OUT), vec2(-w, OUT), ys, t, &[], skin);
			m.wall(vec2(w, -OUT), vec2(w, OUT), ys, t, &door(Face::East, OUT), skin);
			m.wall(vec2(-IN, w), vec2(IN, w), ys, t, &door(Face::South, 2.8 + IN), skin);
			m.wall(vec2(-IN, -w), vec2(IN, -w), ys, t, &door(Face::North, 2.8 + IN), skin);
			// Thresholds through the wall thickness.
			for f in [Face::South, Face::East, Face::North] {
				let c = f.sill() + f.dir() * (t / 2.) + Vec3::Y * y;
				let d = f.dir();
				let half = v(
					if d.x != 0. { t / 2. } else { 1.3 },
					0.,
					if d.z != 0. { t / 2. } else { 1.3 },
				);
				if self.has(s, f) {
					m.deck(
						[c.x - half.x, c.x + half.x],
						[c.z - half.z, c.z + half.z],
						y,
						0.4,
						PALE,
					);
					let o = f.sill() + d * (t + 0.05) + Vec3::Y * (y + 3.2);
					m.q.arc(
						o,
						v(1.7, 0.8, 0.3),
						Quat::from_rotation_y(yaw_of(d)),
						180,
						80,
						era.trim,
					);
				} else {
					let o = f.sill() + d * (t + 0.02) + Vec3::Y * (y + 2.2);
					m.within(o, yaw_of(d), |m| {
						m.slab([-0.8, 0.8], [-1.1, 0.9], [0., 0.08], SHADE);
						m.arch(v(0., 0.9, 0.1), 1.05, 0.3, 0., era.trim);
						m.slab([-1.1, 1.1], [-1.3, -1.1], [0., 0.3], era.accent);
					});
				}
			}
			m.within(v(-OUT - 0.02, y + 2.2, 0.), -FRAC_PI_2, |m| {
				m.slab([-0.6, 0.6], [-1.2, 1.0], [0., 0.08], SHADE);
			});
			// String course outside the walls only.
			if s + 1 < self.storeys {
				let band = if s % 2 == 1 { era.accent } else { era.trim };
				m.pierced(
					[-OUT - 0.25, OUT + 0.25],
					[-OUT - 0.25, OUT + 0.25],
					[-OUT, OUT, -OUT, OUT],
					y + STOREY,
					0.35,
					band,
				);
			}
			// Floors.
			if s > 0 {
				m.deck([0., IN], [-IN, IN], y, 0.4, PALE);
				m.deck([-IN, 0.], [RUN, IN], y, 0.4, PALE);
				m.rail(v(0.1, y, -IN), v(0.1, y, RUN), 1.0, 0.2, era.wall, era.trim);
			} else {
				m.rail(v(0.1, y, -IN), v(0.1, y, RUN), 1.0, 0.2, era.wall, era.trim);
				m.slab([-2.8, 0.], [0., 1.0], [RUN - 0.2, RUN], era.wall);
			}
			// Flights.
			let half = y + STOREY / 2.;
			m.flight(v(LA, y, RUN), v(LA, half, -RUN), 2.6, (s == 0).then_some(0.), era.trim);
			if s % 2 == 0 {
				m.patrolled();
			}
			m.deck([-IN, 0.], [-IN, -RUN], half, 0.4, era.wall);
			m.flight(v(LB, half, -RUN), v(LB, y + STOREY, RUN), 2.6, None, era.trim);
			m.slab([-2.85, -2.65], [y, y + STOREY], [-RUN, RUN], era.wall);
			// Screen the open side of the upper flight from the room.
			m.rail(v(0.1, half, -RUN), v(0.1, y + STOREY, RUN), 1.0, 0.2, era.wall, era.trim);
			m.slab([0., 0.2], [y + 0.9, half + 0.9], [-IN, -RUN], era.wall);
			for j in 0..6 {
				let (z0, z1) = (-RUN + RUN * j as f32 / 3., -RUN + RUN * (j + 1) as f32 / 3.);
				m.slab([0.02, 0.18], [y + 0.9, half + STOREY * j as f32 / 12.], [z0, z1], era.wall);
			}
			m.light(v(2.8, y + 3.4, 0.), 9000., 10.);
			let north = self.has(s, Face::North);
			let south = self.has(s, Face::South);
			let east = self.has(s, Face::East);
			m.chamber("tower chamber", v(0., y, -IN), v(IN, y + STOREY, IN), |p| {
				p.push((Lantern(1.2), v(2.8, y + 2.9, -1.5), 0.));
				if !north {
					p.push((
						match (s + id) % 3 {
							0 => Shelves,
							1 => Votive,
							_ => Desk,
						},
						v(2.8, y, -IN + 0.5),
						0.,
					));
				}
				if !east {
					p.push((
						if s % 2 == 0 { Cot } else { Shelves },
						v(IN - 0.6, y, -1.5),
						if s % 2 == 0 { 0. } else { -FRAC_PI_2 },
					));
				}
				if !south && s > 0 {
					p.push((Jars, v(4.2, y, IN - 0.5), PI));
				}
			});
		}
	}
}
