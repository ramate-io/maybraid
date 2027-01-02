//! Plans for each canal development. Lots, passages and fittings are
//! settled once; the inhabited build, the distant mesh and the planner's
//! routes all read the same layout.
use super::house::{hash, party_wall, Lot};
use super::*;

const GATE: f32 = 1.7;

enum Fitting {
	/// Covered room bridging a passage: center, half width, half depth, height.
	Overcroft {
		at: Vec3,
		half: Vec2,
		height: f32,
	},
	/// Upper walk along X in front of a row, with a stair down at one end.
	Gallery {
		from: f32,
		to: f32,
		z: f32,
		depth: f32,
		stair: f32,
	},
	Pool {
		at: Vec3,
		r: f32,
	},
	Booth {
		at: Vec3,
		yaw: f32,
		i: usize,
	},
	Tree(Vec3),
	Lamp(Vec3),
	Bench {
		at: Vec3,
		yaw: f32,
	},
	Cargo {
		at: Vec3,
		key: u32,
	},
	Hoist {
		at: Vec3,
		yaw: f32,
	},
	Line {
		a: Vec3,
		b: Vec3,
		key: u32,
	},
	Vat {
		at: Vec3,
		dye: u32,
	},
	Bed {
		at: Vec3,
		half: Vec2,
	},
	Hall {
		at: Vec3,
		half: Vec2,
	},
	Mill {
		at: Vec3,
	},
	Race {
		from: Vec3,
		to: Vec3,
	},
	Hedge {
		a: Vec3,
		b: Vec3,
	},
}

pub(super) struct Layout {
	pub block: CanalBlock,
	pub seed: u32,
	h: SeededHash,
	pub lots: Vec<Lot>,
	walls: Vec<(usize, usize)>,
	pub routes: Vec<Vec<Vec3>>,
	walks: Vec<[Vec3; 10]>,
	fittings: Vec<Fitting>,
	/// Lot whose door the principal approach reaches first.
	lead: Option<usize>,
}

struct Row {
	/// Row frame: lots run along local X and face local -Z.
	at: Vec3,
	yaw: f32,
	from: f32,
	to: f32,
	depth: f32,
	jitter: f32,
	rear: bool,
	gallery: bool,
	look: u8,
	bonus: i32,
}

impl Row {
	fn new(at: Vec3, yaw: f32, from: f32, to: f32, depth: f32) -> Self {
		Self {
			at,
			yaw,
			from,
			to,
			depth,
			jitter: 0.5,
			rear: true,
			gallery: false,
			look: 0,
			bonus: 0,
		}
	}
}

impl Layout {
	fn storeys(&self, key: u32, bonus: i32) -> u8 {
		let base = [1., 1.6, 2.4, 3.1][usize::from(self.block.rank.min(3))];
		let n = (base + self.h.unit(key) * 1.6 - 0.4).floor() as i32 + bonus;
		n.clamp(1, 4) as u8
	}

	fn lot(&mut self, at: Vec3, yaw: f32, a: f32, b: f32, n: u8) -> usize {
		let i = self.lots.len();
		let side = if self.h.unit(900 + i as u32) < 0.5 { -1. } else { 1. };
		self.lots.push(Lot {
			home: Home {
				style: Some(Style::Canal),
				at,
				yaw,
				a,
				b,
				side,
				court: 0.,
				raised: false,
				loft_count: Some(n),
				bridge: None,
				alley: None,
			},
			rear: false,
			gallery: false,
			crown: 0.,
			joined: [false; 2],
			look: 0,
		});
		i
	}

	/// Fill a run with attached lots. `row.at` lies on the rear line.
	fn row(&mut self, row: Row) -> Vec<usize> {
		let len = row.to - row.from;
		if len < 7.2 {
			return vec![];
		}
		let count = ((len / 8.2).round() as usize).max(1).min((len / 7.3) as usize).max(1);
		let turn = Quat::from_rotation_y(row.yaw);
		let mut edge = row.from;
		let mut ids: Vec<usize> = vec![];
		for j in 0..count {
			let key = 100 + self.lots.len() as u32 * 7;
			let shift = if j + 1 == count || len / (count as f32) < 7.9 {
				0.
			} else {
				(self.h.unit(key) - 0.5) * 0.5
			};
			let next = row.from + len * (j + 1) as f32 / count as f32 + shift;
			let depth = row.depth - self.h.unit(key + 1) * row.jitter;
			let local = v((edge + next) * 0.5, 0., -depth * 0.5);
			let n = self.storeys(key + 2, row.bonus);
			let id = self.lot(row.at + turn * local, row.yaw, (next - edge) * 0.5, depth * 0.5, n);
			let lot = &mut self.lots[id];
			lot.rear = row.rear;
			lot.gallery = row.gallery;
			lot.look = row.look;
			if let Some(&prev) = ids.last() {
				self.lots[prev].joined[1] = true;
				self.lots[id].joined[0] = true;
				self.walls.push((prev, id));
			}
			ids.push(id);
			edge = next;
		}
		ids
	}

	/// A row broken by one passage at `gate`.
	fn gated(&mut self, row: Row, gate: f32, gap: f32, cover: f32) -> Vec<usize> {
		let copy = |from, to| Row { from, to, ..row };
		let mut ids = self.row(copy(row.from, gate - gap));
		ids.extend(self.row(copy(gate + gap, row.to)));
		if cover > 0. {
			let turn = Quat::from_rotation_y(row.yaw);
			let d = (row.depth - row.jitter).min(6.);
			let at = row.at + turn * v(gate, 0., -row.depth * 0.5);
			let half =
				if row.yaw.sin().abs() > 0.5 { vec2(d * 0.5, gap) } else { vec2(gap, d * 0.5) };
			self.fittings.push(Fitting::Overcroft { at, half, height: cover });
		}
		ids
	}

	pub fn new(block: CanalBlock, seed: u32) -> Self {
		let mut l = Self {
			block,
			seed,
			h: SeededHash::new(salt(seed, 17 + block.form as u32)),
			lots: vec![],
			walls: vec![],
			routes: vec![],
			walks: vec![],
			fittings: vec![],
			lead: None,
		};
		let half = block.half();
		match block.form {
			CanalForm::Frontage => l.frontage(half),
			CanalForm::Court => l.court(half),
			CanalForm::Bridgehead => l.bridgehead(half),
			CanalForm::Warehouse => l.warehouse(half),
			CanalForm::DyeWorks => l.dye_works(half),
			CanalForm::Homes => l.homes(half),
			CanalForm::Mews => l.mews(half),
			CanalForm::BridgeShops => l.bridge_shops(half),
		}
		if l.lead.is_none() && !l.lots.is_empty() {
			l.lead = Some(0);
		}
		l
	}

	fn hand(&self, key: u32) -> f32 {
		if self.h.unit(key) < 0.5 {
			-1.
		} else {
			1.
		}
	}

	fn frontage(&mut self, half: Vec2) {
		let (w, d) = (half.x, half.y);
		let back = d - 2.4;
		let row = Row::new(v(0., 0., back), 0., -w, w, back + d - 1.3);
		if w >= 12. {
			let gate = self.hand(1) * (w - 9.5).min(3. + self.h.unit(2) * 8.).max(0.);
			let gate = if w - gate.abs() - GATE < 7.3 { 0. } else { gate };
			self.gated(row, gate, GATE, 3.2);
			self.routes.push(vec![v(gate, 0., -d), v(gate, 0., d)]);
		} else {
			let ids = self.row(row);
			if let Some(&i) = ids.first() {
				let h = self.lots[i].home;
				self.routes.push(vec![
					v(h.at.x, 0., -d),
					h.world(0., 0., -h.b + 1.),
					h.world(-0.67, 0., -h.b + 1.6),
					h.world(-0.67, 0., h.b + 0.6),
					h.world(-0.67, 0., 0.).with_z(d),
				]);
			}
		}
		self.routes.push(vec![v(-w + 0.5, 0., d - 1.2), v(w - 0.5, 0., d - 1.2)]);
		if w >= 12. {
			self.walks.push(circuit(v(-w + 2., 0., d - 1.2), v(w - 2., 0., d - 1.2), 0.45));
		}
	}

	fn court(&mut self, half: Vec2) {
		let (w, d) = (half.x, half.y);
		let s = self.hand(1);
		let depth = 9.;
		let inner = d - 1.2 - depth; // 9.8
		let g1 = -s * (2.5 + self.h.unit(2) * 4.);
		let g2 = s * (2.5 + self.h.unit(3) * 4.);
		let wing = w - 9.;
		// Quay row faces the water; its inland doors open on the court.
		for i in self.gated(Row::new(v(0., 0., -inner), 0., -w, w, depth), g1, GATE, 3.4) {
			// Lots backing onto the side wings keep only their quay door.
			if self.lots[i].home.back().x.abs() > wing - 1.2 {
				self.lots[i].rear = false;
			}
		}
		// Rear row faces the court across an upper gallery.
		let rear = Row {
			jitter: 0.,
			gallery: true,
			..Row::new(v(0., 0., d - 1.2), 0., -wing, wing, depth)
		};
		let ids = self.gated(rear, g2, GATE, 0.);
		// Corner houses of the rear row turn out to the back lane.
		for e in [-1., 1.] {
			let (from, to) = if e > 0. { (-w, -wing) } else { (wing, w) };
			self.row(Row {
				rear: false,
				jitter: 0.,
				..Row::new(v(0., 0., inner), PI, from, to, depth)
			});
		}
		// Side wings face inward.
		for e in [-1., 1.] {
			let row = Row {
				rear: false,
				look: 1,
				..Row::new(v(e * (w - 0.4), 0., 0.), e * FRAC_PI_2, -inner + 0.3, inner - 0.3, 8.6)
			};
			self.row(row);
		}
		let gz = inner;
		let gd = 2.0;
		// The stair descends from the gallery end opposite the rear gate.
		let stair = -s * (wing - 2.2);
		self.fittings.push(Fitting::Gallery {
			from: -wing + 0.4,
			to: wing - 0.4,
			z: gz,
			depth: gd,
			stair,
		});
		self.fittings.push(Fitting::Pool { at: v(0., 0., -0.5), r: 2.2 });
		self.fittings.push(Fitting::Booth {
			at: v(s * (wing - 3.), 0., -4.5),
			yaw: -s * FRAC_PI_2,
			i: 0,
		});
		self.fittings.push(Fitting::Tree(v(s * (wing - 3.), 0., 3.)));
		self.fittings.push(Fitting::Lamp(v(-s * 8.4, 0., -3.)));
		let lane = -6.2;
		// Split around the pool: one branch each side.
		let side_a = -s * 5.6;
		let side_b = s * 5.6;
		self.routes.push(vec![
			v(g1, 0., -d),
			v(g1, 0., lane),
			v(side_b, 0., lane),
			v(side_b, 0., 5.6),
			v(g2, 0., 5.6),
			v(g2, 0., d),
		]);
		self.routes.push(vec![
			v(g1, 0., lane),
			v(side_a, 0., lane),
			v(side_a, 0., 5.6),
			v(g2, 0., 5.6),
		]);
		let foot = gz - gd - run(EAVES);
		let top = gz - gd * 0.5;
		let far = s * (wing - 2.);
		self.routes.push(vec![
			v(stair, 0., foot - 1.),
			v(stair, 0., foot),
			v(stair, EAVES, gz - gd),
			v(stair, EAVES, top),
			v(far, EAVES, top),
		]);
		self.walks.push(circuit(v(-6., 0., lane - 1.2), v(6., 0., lane - 1.2), 0.4));
		// Lead with a gallery house so a visit can continue onto the walk.
		self.lead = ids.into_iter().find(|&i| self.lots[i].home.at.x.abs() < wing - 4.);
	}

	fn bridgehead(&mut self, half: Vec2) {
		let (w, d) = (half.x, half.y);
		let gap = 3.2;
		let row = Row {
			look: 3,
			bonus: 1,
			jitter: 0.3,
			..Row::new(v(0., 0., d - 1.4), 0., -w, w, 2. * d - 2.8)
		};
		let ids = self.gated(row, 0., gap, 4.2);
		let s = self.hand(1);
		for &i in &ids {
			let x = self.lots[i].home.at.x;
			if x.abs() < gap + 6. {
				self.lots[i].crown =
					if x * s > 0. { 9. + self.h.unit(4) * 6. } else { 4. + self.h.unit(5) * 3. };
				if x * s > 0. {
					self.lead = Some(i);
				}
			}
		}
		self.routes.push(vec![v(0., 0., -d), v(0., 0., d)]);
		self.walks.push(circuit(v(0., 0., -d + 1.), v(0., 0., d - 1.), 1.2));
	}

	fn warehouse(&mut self, half: Vec2) {
		let (w, d) = (half.x, half.y);
		let s = self.hand(1);
		// Counting house on one flank, storage hall on the other.
		let (from, to) = if s > 0. { (w - 9., w) } else { (-w, -w + 9.) };
		let depth = 2. * d - 3.;
		self.row(Row { look: 2, jitter: 0., ..Row::new(v(0., 0., d - 1.5), 0., from, to, 11.) });
		let hall_x = -s * 4.5;
		self.fittings
			.push(Fitting::Hall { at: v(hall_x, 0., 0.), half: vec2(w - 4.5, depth * 0.5) });
		self.routes.push(vec![v(hall_x, 0., -d), v(hall_x, 0., d)]);
		// Mezzanine along the outer wall of the hall.
		let mx = -s * (w - 2.2);
		let foot = -depth * 0.5 + 2.;
		let head = foot + run(3.6);
		self.routes.push(vec![
			v(hall_x, 0., foot - 0.8),
			v(mx, 0., foot - 0.8),
			v(mx, 0., foot),
			v(mx, 3.6, head),
			v(mx, 3.6, depth * 0.5 - 2.),
		]);
		self.fittings
			.push(Fitting::Hoist { at: v(s * (w - 4.5), 0., -d + 4.), yaw: 0. });
		self.fittings
			.push(Fitting::Cargo { at: v(s * (w - 7.5), 0., -d + 6.5), key: 3 });
		self.walks.push(circuit(
			v(hall_x + s * 1.5, 0., -d + 3.),
			v(hall_x + s * 1.5, 0., d - 3.),
			0.5,
		));
	}

	fn dye_works(&mut self, half: Vec2) {
		let (w, d) = (half.x, half.y);
		let s = self.hand(1);
		// The race runs along the water edge. The mill wheel dips into it.
		self.fittings
			.push(Fitting::Race { from: v(-w, 0., -d), to: v(w, 0., -d + 3.2) });
		let mx = -s * 8.;
		self.fittings.push(Fitting::Mill { at: v(mx, 0., -d + 7.2) });
		// Dyers' cottages face the yard.
		let (from, to) = if s > 0. { (3., w - 0.5) } else { (-w + 0.5, -3.) };
		self.row(Row { look: 1, bonus: -1, ..Row::new(v(0., 0., -d + 4.4), PI, -to, -from, 9.) });
		let walk = CanalBlock::MILL_WALK;
		for i in 0..3 {
			let x = -s * (16. - i as f32 * 4.5);
			self.fittings.push(Fitting::Line {
				a: v(x, 0., 5.),
				b: v(x, 0., d - 2.),
				key: 40 + i * 20,
			});
		}
		for i in 0..4 {
			self.fittings.push(Fitting::Vat {
				at: v(s * (6. + i as f32 * 3.), 0., 6.6),
				dye: pick(self.h, 60 + i, &DYES),
			});
		}
		self.fittings.push(Fitting::Line {
			a: v(s * 5., 0., 10.5),
			b: v(s * 17., 0., 10.5),
			key: 120,
		});
		self.routes.push(vec![v(0., 0., d), v(0., 0., walk)]);
		self.routes.push(vec![v(-w, 0., walk), v(w, 0., walk)]);
		self.walks.push(circuit(v(-w + 3., 0., walk), v(w - 3., 0., walk), 0.5));
	}

	fn homes(&mut self, half: Vec2) {
		let (w, d) = (half.x, half.y);
		let s = self.hand(1);
		let pitch = 2. * w / 3.;
		for i in 0..3 {
			let key = 20 + i * 5;
			let x = pitch * (i as f32 - 1.) + (self.h.unit(key) - 0.5) * 1.4;
			let z = -3.6 + self.h.unit(key + 1) * 1.8 + if i == 1 { 0.8 } else { 0. };
			let yaw = (self.h.unit(key + 2) - 0.5) * 0.14;
			let n = self.storeys(key + 3, -1);
			let id = self.lot(v(x, 0., z), yaw, 4., 4.3, n);
			self.lots[id].rear = true;
			self.lots[id].look = 1;
			if i != 1 {
				self.fittings.push(Fitting::Bed { at: v(x, 0., d - 2.6), half: vec2(3., 1.2) });
			}
		}
		self.fittings.push(Fitting::Tree(v(-s * 4., 0., d - 2.8)));
		self.fittings.push(Fitting::Bench { at: v(s * 3.6, 0., d - 2.), yaw: 0. });
		self.fittings
			.push(Fitting::Hedge { a: v(-w + 0.4, 0., d - 0.4), b: v(-2., 0., d - 0.4) });
		self.fittings
			.push(Fitting::Hedge { a: v(2., 0., d - 0.4), b: v(w - 0.4, 0., d - 0.4) });
		let gap = s * pitch * 0.5;
		self.routes
			.push(vec![v(gap, 0., -d), v(gap, 0., 5.4), v(0., 0., 5.4), v(0., 0., d)]);
		self.walks.push(circuit(v(-w + 3., 0., -d + 1.1), v(w - 3., 0., -d + 1.1), 0.4));
	}

	fn mews(&mut self, half: Vec2) {
		let (w, d) = (half.x, half.y);
		let s = self.hand(1);
		let depth = 10.;
		let lane = 4.3;
		// Three rows: street, middle, rear. Gates alternate sides.
		let r0 = -d + 1.2 + depth;
		let r1 = r0 + lane + depth;
		let r2 = d - 1.2;
		let g = [
			s * (6. + self.h.unit(2) * 6.),
			-s * (5. + self.h.unit(3) * 7.),
			s * (2. + self.h.unit(4) * 8.),
		];
		self.gated(Row::new(v(0., 0., r0), 0., -w, w, depth), g[0], GATE, 3.);
		self.gated(Row { look: 1, ..Row::new(v(0., 0., r1), 0., -w, w, depth) }, g[1], GATE, 0.);
		self.gated(Row::new(v(0., 0., r2), 0., -w, w, depth), g[2], GATE, 3.);
		let l0 = r0 + lane * 0.5;
		let l1 = (r1 + r2 - depth) * 0.5;
		self.routes.push(vec![
			v(g[0], 0., -d),
			v(g[0], 0., l0),
			v(g[1], 0., l0),
			v(g[1], 0., l1),
			v(g[2], 0., l1),
			v(g[2], 0., d),
		]);
		self.routes.push(vec![v(-w + 0.5, 0., l0), v(w - 0.5, 0., l0)]);
		self.routes.push(vec![v(-w + 0.5, 0., l1), v(w - 0.5, 0., l1)]);
		self.walks.push(circuit(v(-w + 3., 0., l0), v(w - 3., 0., l0), 0.5));
		self.walks.push(circuit(v(-w + 3., 0., l1), v(w - 3., 0., l1), 0.5));
	}

	fn bridge_shops(&mut self, half: Vec2) {
		let (w, d) = (half.x, half.y);
		let row =
			Row { rear: false, jitter: 0., bonus: -1, ..Row::new(v(0., 0., d), 0., -w, w, 2. * d) };
		if w >= 11. {
			// An open bay mid-span gives a view down the river.
			self.gated(row, 0., 1.6, 0.);
			self.routes.push(vec![v(0., 0., -d), v(0., 0., d - 1.)]);
		} else {
			self.row(row);
		}
		for lot in &mut self.lots {
			lot.home.loft_count = lot.home.loft_count.map(|n| n.min(2));
		}
		if let Some(lot) = self.lots.first() {
			let x = lot.home.at.x;
			self.routes.insert(0, vec![v(x, 0., -d), v(x, 0., -d + 1.5)]);
		}
	}

	fn lead_lot(&self) -> Option<Lot> {
		self.lead.and_then(|i| self.lots.get(i).copied())
	}

	pub fn visit(&self) -> Vec<Vec3> {
		let Some(lot) = self.lead_lot() else { return vec![] };
		let h = lot.home;
		let start = -h.b + 0.75;
		let turn = h.b - 0.75;
		vec![
			h.world(0., 0., -h.b - 1.1),
			h.world(0., 0., start),
			h.world(h.a - 0.6, 0., start),
			h.world(h.a - 0.6, EAVES * 0.5, turn),
			h.world(h.a - 1.56, EAVES * 0.5, turn),
			h.world(h.a - 1.56, EAVES, start),
			h.world(-0.67, EAVES, start),
		]
	}

	pub fn through(&self) -> Vec<Vec3> {
		let Some(lot) = self
			.lots
			.iter()
			.filter(|l| l.rear)
			.min_by(|a, b| a.home.at.x.abs().total_cmp(&b.home.at.x.abs()))
		else {
			return vec![];
		};
		let h = lot.home;
		vec![
			h.world(0., 0., -h.b - 1.1),
			h.world(0., 0., -h.b + 1.),
			h.world(-0.67, 0., -h.b + 1.6),
			h.world(-0.67, 0., h.b + 1.),
		]
	}

	pub fn build(self, distant: bool) -> Quarter {
		let mut q = Quarter::default();
		let half = self.block.half();
		let ground = match self.block.form {
			CanalForm::Homes => Finish::RiverGravel.tint(0xa89a80),
			CanalForm::DyeWorks => Finish::StreetFlags.tint(0xa89480),
			_ => FLAGS,
		};
		match self.block.form {
			CanalForm::BridgeShops => {}
			CanalForm::DyeWorks => {
				q.lowest_floor = -1.5;
				slab(
					&mut q,
					v(-half.x, -8., -half.y + 3.2),
					v(half.x, 0., half.y),
					tone(ground, distant),
				);
			}
			_ => {
				slab(&mut q, v(-half.x, -8., -half.y), v(half.x, 0., half.y), tone(ground, distant))
			}
		}
		for f in &self.fittings {
			self.fit(&mut q, f, distant);
		}
		let plan = HollowPlan {
			homes: self.lots.iter().map(|l| l.home).collect(),
			seed: self.seed,
			chime: None,
		};
		for (i, lot) in self.lots.iter().enumerate() {
			let k = hash(self.seed, i);
			let trade = plan.trade(HollowRoom(i as u8));
			q.section(lot.home.at, lot.home.yaw, |q| lot.build(q, k, trade, distant));
		}
		if !distant {
			for &(l, r) in &self.walls {
				party_wall(
					&mut q,
					(self.lots[l], hash(self.seed, l)),
					(self.lots[r], hash(self.seed, r)),
					1.,
				);
			}
			q.court_walks = self.walks;
			if let Some(lot) = self.lead.and_then(|i| self.lots.get(i)) {
				let h = lot.home;
				q.view(
					"canal-shop",
					h.world(0., 1.65, -h.b + 0.6),
					h.world(-h.a + 0.4, 1.3, 0.6),
					1.4,
				);
				q.view(
					"canal-loft",
					h.world(-0.67, EAVES + 1.6, h.b - 1.3),
					h.world(-h.a * 0.5, EAVES + 1.4, -h.b - 4.),
					1.4,
				);
			}
			if !plan.homes.is_empty() {
				q.hollow = Some(plan);
			}
		}
		q
	}

	fn fit(&self, q: &mut Quarter, f: &Fitting, distant: bool) {
		let h = self.h;
		let c = |x| tone(x, distant);
		match *f {
			Fitting::Overcroft { at, half, height } => {
				let y = 3.4;
				let skin = c(Finish::WornLime.tint(0xd8bf98));
				q.block(
					at + Vec3::Y * (y + height * 0.5),
					v(2. * half.x, height, 2. * half.y),
					skin,
				);
				q.block(
					at + Vec3::Y * (y + height + 0.15),
					v(2. * half.x + 0.2, 0.3, 2. * half.y + 0.6),
					c(VERDIGRIS),
				);
				q.block(
					at + Vec3::Y * (y + height * 0.5),
					v(half.x * 1.1, 1.4, 2. * half.y + 0.1),
					c(GLASS),
				);
				if !distant {
					q.block(at + Vec3::Y * (y - 0.1), v(2. * half.x, 0.2, 2. * half.y + 0.2), OAK);
					for e in [-1., 1.] {
						q.arc(
							at + v(0., y - 0.9, e * half.y),
							v(half.x, 0.85, 0.3),
							Quat::IDENTITY,
							180,
							80,
							ASHLAR,
						);
					}
					q.ball(at + Vec3::Y * (y - 0.5), Vec3::splat(0.2), LAMP);
				}
			}
			Fitting::Gallery { from, to, z, depth, stair } => {
				slab(q, v(from, EAVES - 0.25, z - depth), v(to, EAVES, z), c(CEDAR));
				let foot = z - depth - run(EAVES);
				flight(q, v(stair, 0., foot), 0., 1.8, EAVES, true, c(ASHLAR));
				let n = ((to - from) / 4.).round() as i32;
				for i in 0..=n {
					let x = from + 0.2 + (to - from - 0.4) * i as f32 / n as f32;
					let door = self.lots.iter().any(|l| l.gallery && (x - l.home.at.x).abs() < 1.4);
					if door
						|| (x - stair).abs() < 1.3
						|| self.routes[0].last().is_some_and(|g| (x - g.x).abs() < 2.2)
					{
						continue;
					}
					q.block(
						v(x, (EAVES - 0.25) * 0.5, z - depth + 0.15),
						v(0.25, EAVES - 0.25, 0.25),
						c(OAK),
					);
				}
				if !distant {
					let e = z - depth + 0.08;
					rail(q, v(from, EAVES, e), v(stair - 1., EAVES, e), COPPER);
					rail(q, v(stair + 1., EAVES, e), v(to, EAVES, e), COPPER);
					for x in [from + 0.05, to - 0.05] {
						rail(q, v(x, EAVES, e), v(x, EAVES, z), COPPER);
					}
				}
			}
			Fitting::Pool { at, r } => {
				q.cylinder(at + Vec3::Y * 0.25, r, 0.5, c(ASHLAR));
				q.cylinder(at + Vec3::Y * 0.5, r - 0.3, 0.04, c(WATER));
				q.cylinder(at + Vec3::Y * 1.2, 0.25, 1.6, c(COPPER));
				q.cone(at + Vec3::Y * 2.1, 0.3, 1.0, 0.4, c(VERDIGRIS));
				if !distant {
					q.cylinder(at + Vec3::Y * 2.3, 0.9, 0.04, WATER);
					q.ball(at + Vec3::Y * 2.7, Vec3::splat(0.25), COPPER);
				}
			}
			Fitting::Booth { at, yaw, i } => {
				if distant {
					q.block(at + Vec3::Y * 2.9, v(3., 0.3, 4.), 0xb0503a);
				} else {
					q.section(at, yaw, |q| bazaar::booth_front(q, h, i));
				}
			}
			Fitting::Tree(at) => tree(q, at, distant),
			Fitting::Lamp(at) => {
				if !distant {
					lamp_post(q, at);
				}
			}
			Fitting::Bench { at, yaw } => {
				if !distant {
					bench(q, at, yaw);
				}
			}
			Fitting::Cargo { at, key } => {
				if !distant {
					crate_stack(q, at, h, key);
					barrel(q, at + v(0., 0., 1.3));
				}
			}
			Fitting::Hoist { at, yaw } => hoist(q, at, yaw, 6., 3., distant),
			Fitting::Line { a, b, key } => drying_line(q, a, b, h, key, distant),
			Fitting::Vat { at, dye } => vat(q, at, 1.1, dye),
			Fitting::Bed { at, half } => {
				q.block(at + Vec3::Y * 0.2, v(2. * half.x, 0.4, 2. * half.y), c(OAK));
				q.block(
					at + Vec3::Y * 0.5,
					v(2. * half.x - 0.3, 0.3, 2. * half.y - 0.3),
					c(matte(0x5f8a45)),
				);
			}
			Fitting::Hedge { a, b } => {
				let m = a.midpoint(b);
				let d = (b - a).abs();
				q.block(m + Vec3::Y * 0.5, v(d.x + 0.6, 1.0, d.z + 0.6), c(matte(0x4c7040)));
			}
			Fitting::Hall { at, half } => self.hall(q, at, half, distant),
			Fitting::Mill { at } => q.section(at, PI, |q| mill::build(q, self.seed, distant)),
			Fitting::Race { from, to } => {
				slab(q, from.with_y(-8.), to.with_y(-1.6), c(BASALT));
				slab(q, from.with_y(-1.6), to.with_y(-CanalBlock::RACE_DROP), c(WATER));
				slab(q, v(from.x, -0.2, to.z - 0.1), v(to.x, 0.06, to.z + 0.4), c(COPING));
			}
		}
	}

	fn hall(&self, q: &mut Quarter, at: Vec3, half: Vec2, distant: bool) {
		let c = |x| tone(x, distant);
		let s = -at.x.signum(); // toward the counting house
		let skin = c(Finish::Cast.tint(pick(self.h, 81, &[0xa65a40, 0x8f5444, 0xb07a56])));
		let cover = c(glaze(0x3b4658));
		let eave = 7.4 + f32::from(self.block.rank) * 1.2;
		let (x0, x1, z0, z1) = (at.x - half.x, at.x + half.x, -half.y, half.y);
		q.section(v(at.x, eave, 0.), 0., |q| {
			q.vault(Vec3::ZERO, v(2. * half.x, 3.6, 2. * half.y + 0.6), cover);
		});
		if distant {
			slab(q, v(x0, 0., z0), v(x1, eave, z1), skin);
			slab(q, v(at.x - 2.2, 0., z0 - 0.1), v(at.x + 2.2, 4., z1 + 0.1), 0x3a2a24);
			slab(q, v(x0 - 0.1, 4.6, z0 + 2.), v(x1 + 0.1, 5.8, z1 - 2.), 0x2c3a42);
			return;
		}
		for x in [x0 + 0.2, x1 - 0.2] {
			slab(q, v(x - 0.2, 0., z0), v(x + 0.2, eave, z1), skin);
		}
		for (z, e) in [(z0 + 0.2, -1.), (z1 - 0.2, 1.)] {
			slab(q, v(x0, 0., z - 0.2), v(at.x - 2.2, eave, z + 0.2), skin);
			slab(q, v(at.x + 2.2, 0., z - 0.2), v(x1, eave, z + 0.2), skin);
			slab(q, v(at.x - 2.2, 4.2, z - 0.2), v(at.x + 2.2, eave, z + 0.2), skin);
			q.arc(v(at.x, 3.2, z), v(2.6, 1.6, 0.6), Quat::IDENTITY, 180, 84, COPING);
			for k in [-1., 1.] {
				q.block(v(at.x + k * 5.6, 5.4, z + e * 0.22), v(2., 1.6, 0.06), GLASS);
				q.block(v(at.x + k * 5.6, 4.55, z + e * 0.3), v(2.3, 0.14, 0.3), COPING);
			}
			q.block(v(at.x, eave - 0.3, z + e * 0.25), v(2. * half.x, 0.3, 0.2), COPING);
		}
		q.block(v(at.x, eave - 0.1, 0.), v(2. * half.x, 0.2, 2. * half.y), OAK);
		// Mezzanine.
		let outer = at.x - s * (half.x - 0.4);
		let mx = -s * (self.block.half().x - 2.2);
		let inner = mx + s * 1.8;
		let foot = z0 + 2.;
		let head = foot + run(3.6);
		flight(q, v(mx, 0., foot), 0., 1.8, 3.6, false, CEDAR);
		slab(q, v(outer, 3.35, head), v(inner, 3.6, z1 - 0.4), CEDAR);
		rail(q, v(inner, 3.6, head), v(inner, 3.6, z1 - 0.4), IRON);
		for z in [head + 0.2, (head + z1) * 0.5, z1 - 1.] {
			q.block(v(inner - s * 0.15, 1.68, z), v(0.25, 3.35, 0.25), OAK);
		}
		for i in 0..4 {
			let z = z0 + 3. + i as f32 * 4.;
			crate_stack(q, v(at.x + s * 5., 0., z), self.h, 200 + i * 3);
			barrel(q, v(at.x + s * 7.6, 0., z + 1.));
		}
		for z in [-4., 4.] {
			q.block(v(at.x, eave - 1.2, z), v(0.5, 0.4, 0.5), LAMP);
			q.block(v(at.x, eave - 0.6, z), v(0.04, 1., 0.04), IRON);
		}
	}
}
