//! Crowns of the temple skyline. Every profile is built from the same
//! few tapered courses near and far, so silhouettes survive detail changes.
use super::kit::*;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Crown {
	/// A curving, ribbed tower of stacked courses with clustered shoulders.
	Shikhara,
	/// A steep glazed needle between pinnacled buttresses.
	Needle,
	/// A ribbed dome on a colonnaded drum under a lantern.
	Dome,
	/// Diminishing stages, each with its own flared eave.
	Stages,
}

impl Crown {
	pub fn of(i: u32) -> Self {
		[Self::Shikhara, Self::Needle, Self::Dome, Self::Stages][(i % 4) as usize]
	}
}

impl Mason {
	/// A tapered course standing on `y`. Ratios are quantised so that
	/// many towers share a handful of templates.
	pub fn course(&mut self, y: f32, h: f32, r0: f32, r1: f32, c: u32) {
		let ratio = ((r1 / r0 * 20.).round() / 20.).max(0.05);
		self.q.cone(v(0., y + h * 0.5, 0.), r0, r0 * ratio, h, c);
	}
	fn around(&mut self, n: usize, phase: f32, mut f: impl FnMut(&mut Self, usize)) {
		for i in 0..n {
			self.within(Vec3::ZERO, (i as f32 + phase) * TAU / n as f32, |m| f(m, i));
		}
	}
	pub fn finial(&mut self, y: f32, s: f32, era: Era) {
		self.course(y, 0.5 * s, 0.5 * s, 0.35 * s, era.metal);
		self.q.ball(v(0., y + 0.9 * s, 0.), Vec3::splat(0.5 * s), era.metal);
		self.course(y + 1.2 * s, 3.0 * s, 0.22 * s, 0.02 * s, era.metal);
		if !self.far {
			self.q.ball(v(0., y + 2.2 * s, 0.), Vec3::splat(0.26 * s), era.metal);
		}
	}

	/// Raise a crown of base radius `r` and height `h` on the current origin.
	pub fn crown(&mut self, kind: Crown, r: f32, h: f32, era: Era) {
		match kind {
			Crown::Shikhara => self.shikhara(r, h, era),
			Crown::Needle => self.needle(r, h, era),
			Crown::Dome => self.dome(r, h, era),
			Crown::Stages => self.stages(r, h, era),
		}
	}

	fn shikhara(&mut self, r: f32, h: f32, era: Era) {
		let body = h * 0.84;
		let n = if self.far { 6 } else { 10 };
		let radius = |t: f32| r * (1. - 0.78 * t.powf(2.1));
		for i in 0..n {
			let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
			let (y, dh) = (body * t0, body / n as f32);
			let (r0, r1) = (radius(t0), radius(t1));
			self.course(y, dh * 0.78, r0, r1, era.wall);
			let band = if i == n - 1 || i == n / 2 {
				era.glaze
			} else if i % 2 == 0 {
				era.trim
			} else {
				era.base
			};
			self.course(y + dh * 0.78, dh * 0.22, r1 * 1.06, r1 * 1.02, band);
			if !self.far {
				// Vertical ribs on the four faces give the tower its fluting.
				self.around(8, 0., |m, j| {
					let w = if j % 2 == 0 { r0 * 0.5 } else { r0 * 0.22 };
					let c = if j % 2 == 0 { era.wall } else { era.base };
					m.q.block(v(0., y + dh * 0.4, r0 * 0.97), v(w, dh * 0.8, r0 * 0.16), c);
					if j % 2 == 0 && i % 2 == 0 {
						m.q.block(
							v(0., y + dh * 0.4, r0 * 1.06),
							v(w * 0.4, dh * 0.5, 0.1),
							era.accent,
						);
					}
				});
			}
		}
		// Shouldered half-towers climb each face.
		self.around(4, 0., |m, _| {
			m.within(v(0., 0., r * 0.72), 0., |m| m.bud(r * 0.45, body * 0.6, era));
			m.within(v(0., 0., r * 0.95), 0., |m| m.bud(r * 0.3, body * 0.36, era));
		});
		self.around(4, 0.5, |m, _| {
			m.within(v(0., 0., r * 0.8), 0., |m| m.bud(r * 0.28, body * 0.42, era));
		});
		let top = radius(1.);
		self.q
			.ball(v(0., body + h * 0.025, 0.), v(top * 1.35, h * 0.035, top * 1.35), era.trim);
		self.finial(body + h * 0.05, h * 0.11 / 4.2, era);
	}

	/// A small clustered pinnacle.
	pub fn bud(&mut self, r: f32, h: f32, era: Era) {
		let n = if self.far { 2 } else { 4 };
		let body = h * 0.8;
		for i in 0..n {
			let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
			let f = |t: f32| r * (1. - 0.7 * t.powf(1.6));
			let dh = body / n as f32;
			self.course(body * t0, dh, f(t0), f(t1), era.wall);
			if !self.far {
				self.course(body * t1 - dh * 0.12, dh * 0.12, f(t1) * 1.08, f(t1) * 1.04, era.trim);
			}
		}
		self.course(body, h * 0.2, r * 0.3, r * 0.03, era.metal);
	}

	fn needle(&mut self, r: f32, h: f32, era: Era) {
		let belfry = h * 0.22;
		self.course(0., belfry, r, r * 0.9, era.wall);
		self.course(belfry, h * 0.02, r * 1.0, r * 1.0, era.trim);
		self.around(8, 0.5, |m, _| {
			m.q.block(v(0., belfry * 0.5, r * 0.95), v(r * 0.3, belfry * 0.6, 0.3), SHADE);
			if !m.far {
				m.q.arc(
					v(0., belfry * 0.8, r * 0.93),
					v(r * 0.2, r * 0.3, 0.4),
					Quat::IDENTITY,
					180,
					70,
					era.trim,
				);
			}
		});
		self.around(4, 0.5, |m, _| {
			m.within(v(0., 0., r * 1.02), 0., |m| {
				m.q.block(v(0., belfry * 0.6, 0.), v(r * 0.3, belfry * 1.2, r * 0.3), era.wall);
				m.q.rot(
					v(0., belfry * 1.2 + h * 0.07, 0.),
					v(r * 0.3, h * 0.14, r * 0.3),
					Quat::IDENTITY,
					era.trim,
				);
				m.course(belfry * 1.2 + h * 0.14, h * 0.1, r * 0.2, 0.05, era.glaze);
			});
		});
		let y0 = belfry + h * 0.02;
		let spire = h * 0.68;
		let n = 5;
		for i in 0..n {
			let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
			let f = |t: f32| r * 0.82 * (1. - 0.92 * t);
			let dh = spire / n as f32;
			let y = y0 + spire * t0;
			self.course(y, dh, f(t0), f(t1), era.glaze);
			self.course(y, dh * 0.08, f(t0) * 1.08, f(t0) * 1.05, era.metal);
			if !self.far && i < 4 {
				self.around(8, 0., |m, _| {
					m.q.beam(v(0., y, f(t0)), v(0., y + dh, f(t1)), r * 0.05, era.trim);
					m.q.ball(
						v(0., y + dh * 0.5, f((t0 + t1) * 0.5) * 1.04),
						Vec3::splat(r * 0.06),
						era.trim,
					);
				});
			}
		}
		self.finial(y0 + spire, h * 0.08 / 4.2, era);
	}

	fn dome(&mut self, r: f32, h: f32, era: Era) {
		let drum = (h - r * 1.6).max(h * 0.2);
		self.course(0., drum, r * 0.92, r * 0.9, era.wall);
		self.course(drum, r * 0.08, r * 1.02, r * 1.02, era.trim);
		let bands = ((drum / (r * 0.9)).floor() as usize).clamp(1, 6);
		for b in 0..bands {
			let y = drum * (b as f32 + 0.5) / bands as f32;
			let wh = (drum / bands as f32 * 0.55).min(r * 0.7);
			self.around(12, 0., |m, j| {
				if m.far && j % 2 == 1 {
					return;
				}
				m.q.block(v(0., y, r * 0.91), v(r * 0.2, wh, 0.3), SHADE);
				if !m.far {
					m.q.cylinder(v(r * 0.23, y, r * 0.95), r * 0.035, wh * 1.2, era.trim);
				}
			});
			if b > 0 {
				self.course(drum * b as f32 / bands as f32, 0.5, r * 0.97, r * 0.97, era.accent);
			}
		}
		let y0 = drum + r * 0.08;
		let dh = (h - y0) * 0.72;
		let profile =
			[(1.0, 0.), (1.06, 0.18), (1.0, 0.4), (0.82, 0.62), (0.55, 0.82), (0.22, 1.0)];
		for w in profile.windows(2) {
			let ((a, t0), (b, t1)) = (w[0], w[1]);
			self.course(y0 + dh * t0, dh * (t1 - t0), r * a, r * b, era.glaze);
			if !self.far {
				self.around(12, 0., |m, _| {
					m.q.beam(
						v(0., y0 + dh * t0, r * a * 1.01),
						v(0., y0 + dh * t1, r * b * 1.01),
						r * 0.035,
						era.metal,
					);
				});
			}
		}
		let y1 = y0 + dh;
		let rest = h - y1;
		self.course(y1 - 0.2, rest * 0.4 + 0.2, r * 0.2, r * 0.18, era.trim);
		self.course(y1 + rest * 0.4, rest * 0.25, r * 0.24, r * 0.05, era.glaze);
		self.finial(y1 + rest * 0.62, rest * 0.38 / 4.2, era);
	}

	fn stages(&mut self, r: f32, h: f32, era: Era) {
		let n = ((h / (r * 1.6)) as usize).clamp(4, 9);
		let body = h * 0.82;
		let dh = body / n as f32;
		for i in 0..n {
			let t = i as f32 / n as f32;
			let w = r * (1. - 0.62 * t);
			let y = dh * i as f32;
			self.q.block(v(0., y + dh * 0.36, 0.), v(w * 1.5, dh * 0.72, w * 1.5), era.wall);
			self.q
				.block(v(0., y + dh * 0.74, 0.), v(w * 2.1, dh * 0.07, w * 2.1), era.glaze);
			self.q.instance(
				Form::Batter(70),
				v(0., y + dh * 0.88, 0.),
				v(w * 1.95, dh * 0.24, w * 1.95),
				Quat::IDENTITY,
				era.glaze,
			);
			self.around(4, 0., |m, _| {
				m.q.block(v(0., y + dh * 0.36, w * 0.76), v(w * 0.4, dh * 0.45, 0.2), SHADE);
				if !m.far {
					m.q.block(
						v(0., y + dh * 0.08, w * 0.85),
						v(w * 1.7, dh * 0.1, w * 0.2),
						era.trim,
					);
					m.q.ball(
						v(w * 0.5, y + dh * 0.2, w * 0.86),
						v(w * 0.3, dh * 0.1, w * 0.14),
						matte(LEAVES[i % 3]),
					);
				}
			});
		}
		self.course(body, h * 0.06, r * 0.35, r * 0.15, era.glaze);
		self.finial(body + h * 0.06, h * 0.12 / 4.2, era);
	}

	/// A closed attendant tower: a battered shaft under a small crown.
	pub fn attendant(&mut self, at: Vec3, r: f32, shaft: f32, crown: f32, kind: Crown, era: Era) {
		self.within(at, 0., |m| {
			let tiers = (shaft / 9.).ceil().max(1.) as usize;
			let dh = shaft / tiers as f32;
			for i in 0..tiers {
				let w = r * (1. - 0.3 * i as f32 / tiers as f32);
				let y = dh * i as f32;
				m.q.block(
					v(0., y + dh * 0.5, 0.),
					v(w * 2., dh, w * 2.),
					if i == 0 { era.base } else { era.wall },
				);
				m.q.block(v(0., y + dh - 0.25, 0.), v(w * 2. + 0.6, 0.5, w * 2. + 0.6), era.trim);
				m.around(4, 0., |m, _| {
					m.q.block(v(0., y + dh * 0.5, w), v(w * 0.5, dh * 0.5, 0.2), SHADE);
					if !m.far {
						m.q.arc(
							v(0., y + dh * 0.75, w),
							v(w * 0.32, w * 0.3, 0.3),
							Quat::IDENTITY,
							180,
							75,
							era.accent,
						);
						m.q.block(v(w * 0.85, y + dh * 0.5, w), v(0.5, dh, 0.4), era.trim);
					}
				});
			}
			let top = r * 0.95;
			m.within(Vec3::Y * shaft, 0., |m| {
				m.course(0., 0.8, top * 1.15, top * 1.1, era.trim);
				m.around(4, 0.5, |m, _| {
					m.within(v(0., 0.6, top * 0.95), 0., |m| m.bud(top * 0.32, crown * 0.3, era));
				});
			});
			m.within(Vec3::Y * shaft, 0., |m| match kind {
				Crown::Dome => m.dome(top, crown.max(top * 2.2), era),
				Crown::Stages => m.stages(top, crown, era),
				Crown::Needle => {
					let c = crown.min(top * 9.);
					m.course(0., c * 0.85, top * 1.05, top * 0.08, era.glaze);
					m.course(0., c * 0.06, top * 1.15, top * 1.1, era.trim);
					m.finial(c * 0.85, c * 0.15 / 4.2, era);
				}
				Crown::Shikhara => m.bud(top * 1.15, crown, era),
			});
		});
	}

	/// A monumental crown: a broad, tiered and buttressed stage carrying
	/// the chosen profile, ringed by lesser pinnacles.
	pub fn monument(&mut self, kind: Crown, r: f32, h: f32, era: Era) {
		let tiers = ((h / 40.) as usize).clamp(1, 3);
		let stage = h * if kind == Crown::Dome { 0.3 } else { 0.36 };
		let dh = stage / tiers as f32;
		let mut w = r;
		let height = h;
		for i in 0..tiers {
			let y = dh * i as f32;
			let body = dh * 0.86;
			// An octagonal drum of two crossed squares.
			self.q.block(v(0., y + body * 0.5, 0.), v(w * 1.7, body, w * 1.7), era.wall);
			self.q.rot(
				v(0., y + body * 0.5, 0.),
				v(w * 1.7, body, w * 1.7),
				Quat::from_rotation_y(PI / 4.),
				era.wall,
			);
			self.course(y + body, dh * 0.14, w * 1.08, w * 0.98, era.trim);
			self.around(8, 0., |m, j| {
				let f = w * 0.86;
				m.q.block(v(0., y + body * 0.48, f), v(w * 0.3, body * 0.62, 0.3), SHADE);
				m.q.arc(
					v(0., y + body * 0.79, f),
					v(w * 0.2, w * 0.22, 0.6),
					Quat::IDENTITY,
					180,
					72,
					era.trim,
				);
				if !m.far {
					m.q.block(v(0., y + body * 0.48, f + 0.2), v(0.3, body * 0.62, 0.3), era.trim);
					m.q.block(v(0., y + body * 0.12, f + 0.1), v(w * 0.6, 0.6, 0.5), era.accent);
				}
				// Pinnacled buttress between the faces.
				m.within(Vec3::ZERO, PI / 8., |m| {
					let b = w * 0.2;
					m.q.block(v(0., y + dh * 0.5, w * 0.98), v(b, dh, b * 1.3), era.base);
					m.within(v(0., y + dh, w * 0.98), 0., |m| {
						if kind == Crown::Needle || j % 2 == 0 {
							m.course(0., dh * 0.55, b * 0.7, 0.1, era.glaze);
						} else {
							m.bud(b * 0.75, dh * 0.5, era);
						}
					});
				});
				// Hanging gardens on the lowest ledge.
				if i == 0 && j % 2 == 1 {
					m.q.ball(
						v(0., y + dh + 0.4, w * 0.95),
						v(w * 0.3, 1.1, 1.2),
						matte(LEAVES[j % 3]),
					);
					m.q.ball(
						v(w * 0.1, y + dh - 1.5, w * 1.08),
						v(w * 0.14, 2.4, 0.6),
						matte(LEAVES[0]),
					);
				}
			});
			w *= 0.9;
		}
		// Four shoulder towers lean on the stage and widen its foot.
		self.around(4, 0.5, |m, _| {
			m.within(v(0., 0., r * 1.02), 0., |m| {
				let s = r * 0.3;
				let shaft = stage * 0.7;
				m.course(-5., 5., s * 0.35, s * 1.2, era.base);
				m.q.block(v(0., shaft * 0.3, 0.), v(s * 1.8, shaft * 0.6, s * 1.8), era.base);
				m.q.block(v(0., shaft * 0.8, 0.), v(s * 1.5, shaft * 0.4, s * 1.5), era.wall);
				m.q.block(v(0., shaft * 0.6, 0.), v(s * 2.1, 0.8, s * 2.1), era.trim);
				m.q.block(v(0., shaft, 0.), v(s * 1.8, 0.8, s * 1.8), era.trim);
				m.q.block(v(0., shaft * 0.8, s * 0.76), v(s * 0.5, shaft * 0.22, 0.2), SHADE);
				m.within(Vec3::Y * shaft, 0., |m| {
					let c = (height * 0.3).min(s * 12.);
					if kind == Crown::Needle {
						m.course(0., c, s, 0.1, era.glaze);
						m.course(c * 0.3, 0.6, s * 0.8, s * 0.75, era.metal);
					} else {
						m.bud(s * 1.05, c, era);
					}
				});
			});
		});
		let rest = h - stage;
		self.within(Vec3::Y * stage, 0., |m| m.crown(kind, w * 1.1, rest, era));
	}

	/// A low domed kiosk for roofs and gates.
	pub fn kiosk(&mut self, at: Vec3, r: f32, era: Era) {
		self.within(at, 0., |m| {
			let h = r * 1.3;
			m.around(6, 0., |m, _| m.q.cylinder(v(0., h * 0.5, r * 0.85), r * 0.1, h, era.trim));
			m.course(h, r * 0.18, r * 1.1, r * 1.1, era.wall);
			m.course(h + r * 0.18, r * 0.45, r * 0.95, r * 0.8, era.glaze);
			m.course(h + r * 0.63, r * 0.45, r * 0.8, r * 0.3, era.glaze);
			m.course(h + r * 1.08, r * 0.6, r * 0.3, r * 0.03, era.metal);
		});
	}
}
