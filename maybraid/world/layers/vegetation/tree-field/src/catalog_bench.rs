//! Run explicitly with the same build profile on both revisions. Excludes
//! generation, device reservation and destruction of the source fields.
use super::*;
use std::{hint::black_box, time::Instant};

#[test]
#[ignore = "manual catalog microbenchmark"]
fn forest_catalog_cost() {
	const N: usize = 1387;
	let backend = crate::backend::TreeGpuReadiness::default();
	backend.configure(128 << 20, 128 << 20);
	backend.report(true);
	let fields: Vec<_> = (0..N)
		.map(|_| {
			Arc::new(TreeField {
				plants: vec![PlantDescriptor::inactive(); 46],
				gpu_reservation: Some(backend.reserve([46, 0, 0]).unwrap()),
				..Default::default()
			})
		})
		.collect();
	let mut batches = Vec::new();
	let mut snapshots = Vec::new();
	for _ in 0..9 {
		let mut catalog = TreeGroveCatalog::default();
		let start = Instant::now();
		for (id, field) in fields.iter().enumerate() {
			catalog.admit(GroveId(id as u64), field.clone(), 0);
		}
		batches.push(start.elapsed().as_micros());
		assert_eq!(catalog.resident_plants(), N * 46);
		let start = Instant::now();
		for _ in 0..100 {
			let c = black_box(&catalog);
			black_box([
				c.resident_plants(),
				c.resident_branches(),
				c.resident_leaves(),
				c.plant_slots(),
				c.branch_slots(),
				c.leaf_slots(),
			]);
		}
		snapshots.push(start.elapsed().as_nanos() / 100);
	}
	batches.sort_unstable();
	snapshots.sort_unstable();
	eprintln!(
		"{N} admissions median {} us, six inventory reads median {} ns",
		batches[4], snapshots[4]
	);
}
