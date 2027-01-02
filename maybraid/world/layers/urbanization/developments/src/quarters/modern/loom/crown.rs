//! Palm Court and Loom Gate towers set on separate hillside plinths.
//! The lobby door faces local +Z.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::quarters) enum Spire {
	/// Palm Court house with a planted gallery.
	Gallery,
	/// Loom Gate house behind a woven screen.
	Screen,
	/// Long folded windbreak.
	Fold,
	/// Round fan tower.
	Fan,
}

impl Spire {
	/// Half extents of the usable floor.
	pub fn half(self) -> (f32, f32) {
		match self {
			Self::Gallery | Self::Screen => (10., 6.21),
			Self::Fold => (11.91, 5.79),
			Self::Fan => (5.5, 5.79),
		}
	}
}

pub(in crate::quarters) struct Cluster {
	plan: CourtPlan,
	distant: bool,
}

impl Cluster {
	pub const STOREY: f32 = STOREY;

	pub fn new(loom: bool, distant: bool) -> Self {
		let mut plan = CourtPlan::default();
		plan.boulevard = !loom;
		Self { plan, distant }
	}

	#[allow(clippy::too_many_arguments)]
	pub fn add(
		&mut self,
		q: &mut Quarter,
		spire: Spire,
		at: Vec3,
		yaw: f32,
		levels: u8,
		k: SeededHash,
	) {
		let kind = match spire {
			Spire::Gallery if k.unit(3) < 0.4 => Kind::Studio,
			Spire::Gallery => Kind::Home,
			Spire::Screen => Kind::House,
			Spire::Fold => Kind::Fold,
			Spire::Fan => Kind::Fan,
		};
		let t = Tower {
			at: at + Vec3::Y * 0.02,
			yaw,
			dye: [JADE, MADDER, INDIGO, 0xb38358, 0x52716b][(k.unit(1) * 4.99) as usize],
			phase: k.unit(2),
			levels: levels.max(4),
			kind,
			trade: (k.unit(4) * 251.) as u8,
		};
		if !self.distant {
			let views = q.views.len();
			self.plan.add(q, t);
			q.views.truncate(views);
			return;
		}
		let (w, d) = spire.half();
		let height = STOREY * f32::from(t.levels);
		q.section(t.at, t.yaw, |q| {
			q.block(Vec3::Y * height * 0.5, vec3(2. * w, height, 2. * d), SHADE);
			match spire {
				Spire::Fan => housing::fan(q, t.at.x.signum(), usize::from(t.levels)),
				Spire::Fold => housing::folded_facade(q, usize::from(t.levels), t.dye),
				Spire::Gallery if self.plan.boulevard => housing::CourtHouse {
					floors: usize::from(t.levels),
					accent: t.dye,
					phase: t.phase * TAU,
				}
				.build(q),
				_ => facade(q, usize::from(t.levels), t.dye, t.phase, 2. * STOREY),
			}
			for level in (1..t.levels).step_by(2) {
				q.block(
					vec3(0., f32::from(level) * STOREY, 0.),
					vec3(2. * w + 0.5, 0.7, 2. * d + 0.5),
					t.dye,
				);
			}
		});
	}

	pub fn finish(self, q: &mut Quarter) {
		if !self.distant {
			q.court = Some(Box::new(self.plan));
		}
	}
}

/// The unequal Loom Gate pylons and their suspended eye. The passage runs
/// along local Z and the pylons stand 8.15 m either side.
pub(in crate::quarters) fn gate(q: &mut Quarter, at: Vec3, cluster: &mut Cluster) {
	// The gate records unrotated pylon bearings, so it stays on the block axis.
	q.section(at, 0., |q| {
		if cluster.distant {
			gate_frame(q, 1., None);
		} else {
			let views = q.views.len();
			gate_frame(q, 1., Some(&mut cluster.plan));
			q.views.truncate(views);
		}
	});
}

/// A woven runner stretched across a lane from `origin` along +X.
pub(in crate::quarters) fn drape(q: &mut Quarter, origin: Vec3, size: Vec3, dye: usize) {
	runner(q, origin, size, [MADDER, INDIGO, JADE][dye % 3]);
}
