//! Fixed poses on surveyed terrain. Do not read back frames or use Bevy's fixed simulation clock.
use super::{Quarter, QuarterKind, View};
use std::{
	io::{self, Write},
	path::Path,
	time::Instant,
};

const ROUTES: &[(QuarterKind, [&str; 4])] = &[
	(QuarterKind::PalmCourt, ["skyline", "palm-stop", "palm-observatory", "skyline"]),
	(QuarterKind::IronHall, ["iron-hall", "iron-nave", "iron-office", "iron-hall"]),
	(QuarterKind::Exchange, ["saffron-plan", "lane", "saffron-home", "saffron-plan"]),
	(QuarterKind::Sanctuary, ["sun-plan", "sun-cross", "sun-room", "sun-plan"]),
];

fn route(kind: QuarterKind, q: &Quarter) -> Result<Vec<View>, String> {
	let (_, names) = ROUTES.iter().find(|(k, _)| *k == kind).ok_or("unknown benchmark district")?;
	names
		.iter()
		.map(|&name| {
			q.views
				.iter()
				.copied()
				.find(|v| v.name == name)
				.ok_or_else(|| format!("missing {kind:?} benchmark view {name}"))
		})
		.collect()
}

pub(super) struct Run {
	warmup: usize,
	samples: usize,
	frame: usize,
	pass: usize,
	last: Option<Instant>,
	seed: u32,
	csv: Vec<u8>,
}

impl Run {
	pub fn parse(args: &[String], seed: u32) -> Result<Option<Self>, String> {
		let Some(spec) = args.iter().find_map(|s| s.strip_prefix("--world-bench=")) else {
			return Ok(None);
		};
		let error = "use --world-bench=WARMUP,SAMPLES alone with positive frame counts";
		let (w, n) = spec.split_once(',').ok_or(error)?;
		let count =
			|s: &str| s.parse::<usize>().ok().filter(|x| (1..=100000).contains(x)).ok_or(error);
		if args.len() != 1 {
			return Err(error.into());
		}
		Ok(Some(Self {
			warmup: count(w)?,
			samples: count(n)?,
			frame: 0,
			pass: 0,
			last: None,
			seed,
			csv: b"seed,pass,view,sample,frame_ms,width,height,tiles,pages,parts,lamps,floors\n"
				.to_vec(),
		}))
	}

	pub fn includes(kind: QuarterKind) -> bool {
		ROUTES.iter().any(|(k, _)| *k == kind)
	}

	pub fn prepare(kind: QuarterKind, q: &mut Quarter) -> Result<(), String> {
		q.views = route(kind, q)?;
		Ok(())
	}

	pub fn tick(
		&mut self,
		view: View,
		size: super::UVec2,
		tiles: usize,
		scene: &super::lod::Scene,
		floors: usize,
	) -> bool {
		let now = Instant::now();
		let dt = self.last.replace(now);
		if self.frame >= self.warmup {
			let ms = now.duration_since(dt.unwrap()).as_secs_f64() * 1000.;
			let pages = &scene.pages;
			let parts = pages.values().map(|p| p.parts.len()).sum::<usize>();
			let lamps = pages.values().map(|p| p.lamps).sum::<usize>();
			writeln!(
				&mut self.csv,
				"{},{},{},{},{:.6},{},{},{},{},{},{},{}",
				self.seed,
				self.pass,
				view.name,
				self.frame - self.warmup,
				ms,
				size.x,
				size.y,
				tiles,
				pages.len(),
				parts,
				lamps,
				floors
			)
			.unwrap();
		}
		self.frame += 1;
		if self.frame < self.warmup + self.samples {
			return false;
		}
		eprintln!("Measured {} frames at {}", self.samples, view.name);
		self.pass += 1;
		self.frame = 0;
		self.last = None;
		true
	}

	pub fn finish(&self, out: &Path, single: bool) -> io::Result<()> {
		if self.pass != if single { 4 } else { ROUTES.len() * 4 } {
			return Err(io::Error::other("incomplete benchmark"));
		}
		std::fs::write(out.join(format!("quarters-{}.csv", self.seed)), &self.csv)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn poses_are_available_across_seeds() {
		for &(kind, _) in ROUTES {
			for seed in [7, 17, 73] {
				let q = Quarter::generate(kind, seed);
				let poses = route(kind, &q).unwrap();
				assert_eq!(poses[0].eye, poses[3].eye);
				assert_ne!(poses[1].eye, poses[2].eye);
			}
		}
	}
	#[test]
	fn excludes_transitions_and_warmup() {
		assert!(Run::parse(&["--world-bench=0,3".into()], 7).is_err());
		let mut run = Run::parse(&["--world-bench=2,3".into()], 7).unwrap().unwrap();
		let view = Quarter::generate(QuarterKind::IronHall, 7).views[0];
		for _ in 0..2 {
			for i in 0..5 {
				assert_eq!(
					run.tick(view, super::super::UVec2::ONE, 1, &Default::default(), 0),
					i == 4
				);
			}
		}
		assert_eq!(String::from_utf8(run.csv).unwrap().lines().count(), 7);
	}

	// Exercise the same hysteresis across both cuts and the return before
	// spending a hardware run on a new seed. No renderer is needed here.
	#[test]
	#[ignore = "check the four benchmark routes for seeds 0 through 511"]
	fn benchmark_corpus() {
		for &(kind, _) in ROUTES {
			let mut lo = [usize::MAX; 4];
			let mut hi = [0; 4];
			for seed in 0..512 {
				let q = Quarter::generate(kind, seed);
				let poses = route(kind, &q).unwrap();
				let mut court = Vec::new();
				let mut shops = Vec::new();
				for (i, pose) in poses.iter().enumerate() {
					let mut parts = q.parts.len();
					if let Some(plan) = &q.court {
						court = plan.select(pose.eye, &court);
						for &id in &court {
							parts += plan.detail(id).parts.len();
						}
					}
					if let Some(plan) = &q.exchange {
						shops = plan.select(pose.eye, &shops);
						for &id in &shops {
							parts += plan.detail(id).parts.len();
						}
					}
					let floors = court.len() + shops.len();
					assert!(floors <= 8);
					if i == 0 || i == 3 {
						assert_eq!(floors, 0, "{kind:?} {seed} at {}", pose.name);
					}
					if i == 2 && matches!(kind, QuarterKind::Exchange | QuarterKind::PalmCourt) {
						assert!(floors > 0, "empty interior at {kind:?} {seed}");
					}
					lo[i] = lo[i].min(parts);
					hi[i] = hi[i].max(parts);
				}
			}
			eprintln!("{kind:?} parts across 512 sites: {lo:?} to {hi:?}");
		}
	}
}
