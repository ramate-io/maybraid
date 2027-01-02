//! Assembly and repair halls share one structural bay. Workers enter
//! through the public gable, climb to the inspection gallery and can leave
//! by the side gate or the loading doors onto the rear service yard.
use super::*;

const DECK: f32 = 5.4;
const RUN: f32 = 11.4;
const AISLE: f32 = 4.2;
const STAIR: f32 = 2.6;

#[derive(Clone, Copy)]
pub(super) struct Nave {
	half: Vec2,
	/// Half width of the envelope.
	w: f32,
	front: f32,
	back: f32,
	eave: f32,
	bays: usize,
	big: bool,
}

impl Nave {
	pub fn new(kind: WorksBlock) -> Self {
		let half = kind.half();
		let big = kind == WorksBlock::Assembly;
		Self {
			half,
			w: half.x - 6.,
			front: -half.y + 4.,
			back: half.y - 12.,
			eave: if big { 17. } else { 13. },
			bays: if big { 8 } else { 6 },
			big,
		}
	}
	fn bay(&self) -> f32 {
		(self.back - self.front) / self.bays as f32
	}
	fn side_gate(&self) -> f32 {
		self.front + self.bay() * (self.bays / 2) as f32 + self.bay() * 0.5
	}
	/// Centre line of the public aisle, beside the cradle.
	fn aisle(&self) -> f32 {
		-(self.w - AISLE - STAIR - 2.8)
	}
	fn stair_x(&self, s: f32) -> f32 {
		s * (self.w - AISLE - 0.4 - STAIR * 0.5)
	}
	fn gallery_x(&self, s: f32) -> f32 {
		s * (self.w - AISLE * 0.5 - 0.2)
	}
	fn head(&self, s: f32) -> f32 {
		if s < 0. {
			self.front + 4. + RUN
		} else {
			self.back - 4. - RUN
		}
	}
	fn cross(&self) -> f32 {
		self.front + self.bay() * 0.5 + 0.6
	}

	pub fn gates(&self) -> Vec<Vec2> {
		vec![
			vec2(self.aisle(), -self.half.y),
			vec2(self.half.x, self.side_gate()),
			vec2(0., self.half.y),
		]
	}

	pub fn route(&self) -> Vec<Vec3> {
		let a = self.aisle();
		let (l, r) = (self.stair_x(-1.), self.stair_x(1.));
		let (hl, hr) = (self.head(-1.), self.head(1.));
		let (gl, gr) = (self.gallery_x(-1.), self.gallery_x(1.));
		let c = self.cross();
		let g = self.side_gate();
		vec![
			v(a, 0., -self.half.y + 0.5),
			v(a, 0., self.front + 2.),
			v(l, 0., self.front + 2.),
			v(l, 0., hl - RUN - 0.6),
			v(l, DECK, hl + 1.4),
			v(gl, DECK, hl + 1.4),
			v(gl, DECK, c),
			v(gr, DECK, c),
			v(gr, DECK, hr - 1.4),
			v(r, DECK, hr - 1.4),
			v(r, 0., hr + RUN + 0.8),
			v(-a, 0., hr + RUN + 0.8),
			v(-a, 0., g),
			v(self.w + 3.8, 0., g),
			v(self.w + 3.8, 0., -self.half.y + 0.5),
		]
	}

	pub fn build(&self, k: &mut Kit) {
		let Self { half, w, front, back, eave, bays, big } = *self;
		let bay = self.bay();
		let len = back - front;
		let mid = (front + back) * 0.5;
		let skin = k.pick(1, &[BRICK, ashlar(0x8a5a48), ashlar(0xa06a4c)]);
		let roof = k.pick(2, &[ROOF, TEAL, SLATE]);
		let crown = if big { 9. } else { 6. };
		let door = (self.aisle().abs() - 3.6).min(7.);
		let door_h = if big { 11. } else { 8.5 };
		let a = self.aisle();

		// Envelope.
		let gate = self.side_gate();
		k.wall_z(front, back, -w, 0.8, 0., eave, &[], skin);
		k.wall_z(front, back, w, 0.8, 0., eave, &[(gate, 2., 3.6)], skin);
		k.wall_x(-w, w, front, 0.8, 0., eave, &[(a, 2.2, 4.), (0., door, door_h)], skin);
		k.wall_x(-w, w, back, 0.8, 0., eave, &[(0., door, door_h)], skin);
		// The front gable door is glazed shut above a viewing screen, so the
		// public entrance stays the workers' door.
		k.span(v(-door, 0., front - 0.2), v(door, 1.2, front + 0.2), PLINTH);
		k.span(v(-door, 1.2, front - 0.1), v(door, door_h, front + 0.1), GLASS);
		k.near(|q| {
			for i in -3..=3 {
				q.block(
					v(i as f32 * door / 3.5, door_h * 0.5, front - 0.15),
					v(0.22, door_h, 0.3),
					IRON,
				);
			}
			for y in [3.6, 6.4] {
				q.block(v(0., y, front - 0.15), v(door * 2., 0.22, 0.3), IRON);
			}
		});

		// Barrel roof with ribs and a clerestory.
		if k.far {
			k.q.vault(v(0., eave, mid), v(w * 2. + 1., crown, len), roof);
		} else {
			k.q.arc(v(0., eave, mid), v(w + 0.6, crown, len + 0.8), Quat::IDENTITY, 180, 97, roof);
			for i in 0..=bays {
				let z = front + bay * i as f32;
				k.q.arc(
					v(0., eave, z),
					v(w + 0.9, crown + 0.4, 0.9),
					Quat::IDENTITY,
					180,
					94,
					IRON,
				);
				k.q.block(v(0., eave - 0.3, z), v(w * 2., 0.4, 0.4), IRON);
				for j in -3..=3 {
					let x = j as f32 * w / 4.;
					let top = eave + crown * (1. - (x / w).powi(2)).max(0.).sqrt();
					k.q.beam(v(x, eave - 0.3, z), v(x, top, z), 0.22, IRON);
					if j < 3 {
						let nx = x + w / 4.;
						let nt = eave + crown * (1. - (nx / w).powi(2)).max(0.).sqrt();
						k.q.beam(v(x, eave - 0.3, z), v(nx, nt, z), 0.16, STEEL);
					}
				}
			}
			for z in [front, back] {
				k.q.arc(v(0., eave, z), v(w, crown, 0.3), Quat::IDENTITY, 180, 1, GLASS);
				k.q.arc(
					v(0., eave, z),
					v(w * 0.55, crown * 0.55, 0.6),
					Quat::IDENTITY,
					180,
					90,
					COPPER,
				);
			}
		}
		k.b(v(0., eave + crown + 0.6, mid), v(5., 2.2, len - 8.), GLASS);
		k.b(v(0., eave + crown + 1.9, mid), v(6.4, 0.5, len - 7.), roof);

		// Buttresses and clerestory windows.
		for i in 0..=bays {
			let z = front + bay * i as f32;
			for s in [-1., 1.] {
				k.b(v(s * (w + 0.9), eave * 0.5, z), v(1.4, eave, 1.3), PLINTH);
				k.b(v(s * (w + 0.9), eave + 0.8, z), v(1., 1.6, 1.), COPPER);
				if i < bays {
					let c = z + bay * 0.5;
					k.b(v(s * (w + 0.42), eave - 4.2, c), v(0.1, 5.4, bay - 2.6), GLASS);
					k.d(
						v(s * (w - 0.42), eave - 4.2, c),
						v(0.1, 5.4, bay - 2.6),
						Finish::Frit.tint(0x9fb8b8),
					);
					k.d(v(s * (w + 0.5), eave - 4.2, c), v(0.12, 5.4, 0.2), IRON);
					k.d(v(s * (w + 0.5), eave - 4.2, c), v(0.12, 0.2, bay - 2.6), IRON);
				}
			}
		}
		for s in [-1., 1.] {
			k.b(v(s * (w + 0.3), eave, mid), v(1.4, 0.7, len + 1.), BONE);
			k.b(v(0., eave, if s < 0. { front } else { back }), v(w * 2. + 1., 0.7, 1.4), BONE);
		}

		// Public portal, clock tower and stack.
		k.b(v(a, 4.4, front - 1.6), v(6.4, 0.4, 3.), TEAL);
		k.d(v(a, 4.15, front - 1.6), v(5., 0.08, 0.3), LAMP);
		for s in [-1., 1.] {
			k.b(v(a + s * 2.6, 2.2, front - 0.5), v(0.7, 4.4, 0.8), BONE);
		}
		k.b(v(w + 1.5, 4., gate), v(3., 0.35, 5.6), TEAL);
		let tower = v(w - 3.5, 0., front - 1.2);
		let th = eave + crown + if big { 10. } else { 4. };
		k.b(tower + Vec3::Y * th * 0.5, v(5., th, 4.), skin);
		k.b(tower + Vec3::Y * (th + 0.4), v(6., 0.8, 5.), BONE);
		k.q.cone(tower + Vec3::Y * (th + 3.3), 3., 0.3, 5., roof);
		k.near(|q| {
			let face = tower + v(0., th - 4., -2.1);
			let r = Quat::from_rotation_x(FRAC_PI_2);
			q.instance(Form::Frustum(1000), face, v(1.9, 0.3, 1.9), r, BONE);
			q.block(face + v(0., 0.6, -0.2), v(0.2, 1.3, 0.1), IRON);
			q.block(face + v(0.45, 0., -0.2), v(1., 0.2, 0.1), IRON);
			for y in 0..((th / 4.) as i32 - 2) {
				q.block(tower + v(0., 3. + y as f32 * 4., -2.02), v(1.2, 2.4, 0.1), GLASS);
			}
		});
		let sh = if big { 52. + k.u(5) * 10. } else { 34. + k.u(5) * 8. };
		k.stack(v(-half.x + 2.8, 0., back - 6.), 1.9, sh);
		if big {
			k.stack(v(-half.x + 2.8, 0., back - 16.), 1.6, sh - 12.);
		}

		// Loading doors and the rear service yard.
		for s in [-1., 1.] {
			k.b(v(s * (door + 0.5), door_h * 0.5, back + 0.5), v(1., door_h, 0.6), SAFETY);
			k.b(
				v(s * (door + 1. + door * 0.5), door_h * 0.45, back + 0.7),
				v(door, door_h * 0.9, 0.3),
				Finish::BandedAlloy.tint(0x56646a),
			);
		}
		k.b(v(0., door_h + 0.5, back + 0.6), v(door * 4. + 2.4, 1., 0.8), IRON);
		for s in [-1., 1.] {
			k.paint(s * 1.6 - 0.1, s * 1.6 + 0.1, front + 1., half.y, 0., IRON);
			k.paint(s * (door + 0.6) - 0.15, s * (door + 0.6) + 0.15, back, half.y, 0., SAFETY);
			k.crate_stack(
				v(s * (w - 4.), 0., back + 6.),
				40 + (s as i32 + 1) as u32 * 10,
				1 + (k.u(9) * 1.9) as usize,
			);
			k.crate_stack(v(s * (w - 7.2), 0., back + 6.), 70 + (s as i32 + 1) as u32 * 10, 1);
		}

		// Inspection galleries on both walls, joined across the front gable.
		let inner = w - AISLE - 0.4;
		let c = self.cross();
		for s in [-1., 1.] {
			let (x0, x1) = (s * inner, s * (w - 0.4));
			k.slab(x0, x1, front + 0.4, back - 0.4, DECK, 0.35, STEEL);
			let sx = self.stair_x(s);
			let h = self.head(s);
			let far_end = h - s * 3.;
			let (lo, hi) = (h.min(far_end), h.max(far_end));
			let outer = sx - s * (STAIR * 0.5 + 0.1);
			k.slab(outer, s * inner, lo, hi, DECK, 0.35, STEEL);
			let foot = v(sx, 0., h + s * RUN);
			k.flight(foot, v(sx, DECK, h), STAIR, true);
			let edge = s * (inner + 0.08);
			k.rail(v(outer, DECK, lo), v(outer, DECK, hi));
			k.rail(v(outer, DECK, far_end), v(edge, DECK, far_end));
			k.rail(v(edge, DECK, c + 1.6), v(edge, DECK, lo));
			k.rail(v(edge, DECK, hi), v(edge, DECK, back - 0.5));
			k.rail(v(edge, DECK, front + 0.5), v(edge, DECK, c - 1.6));
			for i in 1..bays {
				let z = front + bay * i as f32;
				k.d(v(s * (inner + 0.3), DECK * 0.5 - 0.2, z), v(0.4, DECK - 0.4, 0.4), IRON);
			}
			k.d(v(s * inner, DECK - 0.3, mid), v(0.2, 0.5, len - 1.), SAFETY);
		}
		k.slab(-inner, inner, c - 1.7, c + 1.7, DECK, 0.35, STEEL);
		for s in [-1., 1.] {
			k.rail(v(-inner, DECK, c + s * 1.6), v(inner, DECK, c + s * 1.6));
			k.d(v(s * inner * 0.5, (DECK + eave) * 0.5, c + 1.6), v(0.2, eave - DECK, 0.2), IRON);
		}

		// Overhead travelling crane, parked mid-span.
		let crane = eave - 1.6;
		let cz = mid + (k.u(11) - 0.5) * len * 0.3;
		k.near(|q| {
			for s in [-1., 1.] {
				q.block(v(s * (w - 1.2), crane - 0.6, mid), v(0.8, 0.8, len - 1.), IRON);
				q.block(v(0., crane, cz + s * 1.2), v(w * 2. - 2., 1.2, 0.6), SAFETY);
			}
			q.block(v(1.5, crane + 0.9, cz), v(3., 1.4, 3.4), TEAL);
			for s in [-0.6, 0.6] {
				q.block(v(1.5 + s, crane - 2.5, cz), v(0.08, 5., 0.08), IRON);
			}
			q.block(v(1.5, crane - 5.2, cz), v(3.4, 0.5, 0.8), SAFETY);
		});

		if k.far {
			return;
		}
		self.cradle(k);
		self.fittings(k);
		k.stroll(v(a, 0., front + 5.), v(a, 0., back - 3.), 0.7);
		k.stroll(
			v(self.gallery_x(-1.), DECK, self.head(-1.) + 5.),
			v(self.gallery_x(-1.), DECK, back - 3.),
			0.6,
		);
		for i in 0..4 {
			k.lamp(v(0., eave - 3., front + len * (i as f32 + 0.5) / 4.), 60000., 26.);
		}
		k.q.view("works-nave", v(a, 1.7, front + 2.), v(2., 6., mid + 6.), 1.2);
		k.q.view(
			"works-gallery",
			v(self.gallery_x(-1.), DECK + 1.7, back - 3.),
			v(0., 3., mid - 4.),
			1.2,
		);
		k.q.view("works-hall", v(-half.x - 30., 30., -half.y - 40.), v(0., 10., 0.), 1.);
	}

	fn cradle(&self, k: &mut Kit) {
		let z0 = self.cross() + 4.;
		let z1 = self.side_gate() - 3.5;
		let z2 = self.side_gate() + 3.5;
		let z3 = self.back - 3.;
		let room = (self.aisle().abs() - 2.4).min(6.);
		let scale = (room / 4.2).min(if self.big { 1.3 } else { 1. });
		// Keel blocks and a hull under construction ahead of the cross aisle.
		let mid = (z0 + z1) * 0.5;
		let len = (z1 - z0).min(17. * scale);
		let r = 2. * scale;
		for i in 0..5 {
			let z = mid - len * 0.4 + len * 0.2 * i as f32;
			k.b(v(0., 0.7, z), v(r * 1.6, 1.4, 0.8), PLINTH);
			for s in [-1., 1.] {
				k.q.beam(v(s * r * 0.8, 1.2, z), v(s * r * 1.05, 2.6, z), 0.3, IRON);
			}
		}
		let dye = (k.u(21) * 3.99) as usize;
		k.q.section(v(0., 1.6 + 1.1 * scale, mid), 0., |q| {
			let start = q.parts.len();
			meridian::cradle_ship(q, if self.big { 2 } else { 1 }, dye);
			let o = q.origin;
			let f = (len / 17.).min(scale);
			for p in &mut q.parts[start..] {
				p.center = o + (p.center - o) * f;
				p.scale *= f;
			}
		});
		// Keep walkers out from under the hull.
		k.b(v(0., 0.5, mid), v(r * 2. + 1., 1., len * 0.9), IRON);
		// Aft bay: an open rib frame on the slip.
		let mid2 = (z2 + z3) * 0.5;
		let len2 = z3 - z2;
		if len2 > 4. {
			k.b(v(0., 0.5, mid2), v(r * 1.8, 1., len2), PLINTH);
			let ribs = (len2 / 2.2) as usize;
			for i in 0..=ribs {
				let t = i as f32 / ribs as f32;
				let z = z2 + 0.4 + (len2 - 0.8) * t;
				let rr = r * (0.55 + 0.45 * (t * PI).sin());
				k.q.arc(
					v(0., 1. + rr, z),
					v(rr, rr, 0.25),
					Quat::from_rotation_z(PI),
					180,
					90,
					COPPER,
				);
			}
			k.b(v(0., 1.1, mid2), v(0.4, 0.4, len2), IRON);
			for s in [-1., 1.] {
				k.b(v(s * r * 0.9, 1. + r, mid2), v(0.2, 0.2, len2 * 0.6), STEEL);
			}
		}
	}

	fn fittings(&self, k: &mut Kit) {
		let Self { w, front, back, .. } = *self;
		let a = self.aisle();
		for s in [-1., 1.] {
			for e in [-1.6, 1.6] {
				k.paint(s * -a + e - 0.08, s * -a + e + 0.08, front + 1., back - 1., 0., SAFETY);
			}
		}
		// Benches and stores beneath the galleries.
		let bay = self.bay();
		for i in 0..self.bays {
			let z = front + bay * (i as f32 + 0.5);
			for s in [-1., 1.] {
				if s > 0. && (z - self.side_gate()).abs() < 1. {
					continue;
				}
				let x = s * (w - 1.3);
				match (i + usize::from(s > 0.)) % 3 {
					0 => {
						k.b(v(x, 0.45, z), v(1.2, 0.9, 4.), TIMBER);
						k.b(v(x, 0.95, z), v(1.4, 0.1, 4.2), STEEL);
						k.b(v(x + s * 0.7, 2., z), v(0.1, 1.4, 3.6), TEAL);
						k.b(v(x, 1.2, z - 1.), v(0.5, 0.4, 0.6), RUST);
					}
					1 => {
						for j in -1..=1 {
							k.q.cylinder(
								v(x, 0.7, z + j as f32 * 1.4),
								0.55,
								1.4,
								if j == 0 { RUST } else { TEAL },
							);
						}
					}
					_ => {
						k.b(v(x, 1.2, z), v(1., 2.4, 4.), SLATE);
						for j in 0..4 {
							k.b(
								v(x - s * 0.52, 1.2, z - 1.5 + j as f32),
								v(0.06, 2.1, 0.08),
								COPPER,
							);
						}
					}
				}
			}
			k.b(v(0., self.eave - 0.7, z), v(3., 0.15, 0.6), LAMP);
		}
		// Inspection desks on the gallery.
		for z in [front + 12., front + 18.] {
			k.b(v(w - 0.9, DECK + 0.5, z), v(0.8, 1., 2.4), TEAL);
			k.b(v(w - 0.9, DECK + 1.05, z), v(0.6, 0.1, 1.6), OPAL);
		}
	}
}
