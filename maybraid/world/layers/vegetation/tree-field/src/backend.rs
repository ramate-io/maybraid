//! Shared capability and bounded address reservations for world presentation.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use bevy::prelude::Resource;
use vegetation_grass_field::{RangeArena, RangeSpan};

use crate::layout::{BRANCH_DESCRIPTOR_STRIDE, LEAF_DESCRIPTOR_STRIDE, PLANT_DESCRIPTOR_STRIDE};

#[derive(Debug, Default)]
struct Backend {
	status: AtomicU8,
	required: AtomicBool,
	budget: Mutex<Budget>,
}

#[derive(Clone, Debug, Default)]
struct Budget {
	arenas: [RangeArena; 3],
	limits: [u32; 3],
}

/// Pending and unsupported native renderers retain legacy visuals.
#[derive(Resource, Clone, Debug, Default)]
pub struct TreeGpuReadiness(Arc<Backend>);

/// Exact descriptor addresses, retained through both main and render retirement.
/// All clones share one lease; the final drop makes its holes reusable.
#[derive(Debug)]
pub struct TreeGpuReservation {
	backend: Arc<Backend>,
	pub(crate) spans: [RangeSpan; 3],
}

impl Drop for TreeGpuReservation {
	fn drop(&mut self) {
		if let Ok(mut budget) = self.backend.budget.lock() {
			for (arena, span) in budget.arenas.iter_mut().zip(self.spans) {
				arena.free(span);
			}
		}
	}
}

impl TreeGpuReadiness {
	pub fn supports_submission(&self) -> bool {
		self.0.status.load(Ordering::Acquire) == 1
	}

	pub(crate) fn pending(&self) -> bool {
		self.0.status.load(Ordering::Acquire) == 0
	}

	pub(crate) fn require_device(&self) {
		self.0.required.store(true, Ordering::Release);
	}

	pub(crate) fn device_required(&self) -> bool {
		self.0.required.load(Ordering::Acquire)
	}

	/// GPU growth clamps at the device limit, using the complete binding budget.
	/// A 128 MiB ceiling per descriptor buffer also bounds total residency on
	/// devices advertising multi-gigabyte storage bindings.
	pub(crate) fn configure(&self, binding_bytes: u64, buffer_bytes: u64) {
		let bytes = binding_bytes.min(buffer_bytes).min(128 * 1024 * 1024);
		if let Ok(mut budget) = self.0.budget.lock() {
			budget.limits =
				[PLANT_DESCRIPTOR_STRIDE, BRANCH_DESCRIPTOR_STRIDE, LEAF_DESCRIPTOR_STRIDE]
					.map(|stride| (bytes / stride).min(u64::from(u32::MAX)) as u32);
		}
	}

	pub fn reserve(&self, counts: [usize; 3]) -> Option<Arc<TreeGpuReservation>> {
		self.reserve_bounded(counts, false)
	}

	/// Leave at least a quarter of each arena addressable by incoming compact
	/// groves. Failed promotions keep the current coverage lease and draw list.
	pub fn reserve_detail(&self, counts: [usize; 3]) -> Option<Arc<TreeGpuReservation>> {
		self.reserve_bounded(counts, true)
	}

	fn reserve_bounded(&self, counts: [usize; 3], detail: bool) -> Option<Arc<TreeGpuReservation>> {
		if !self.supports_submission() {
			return None;
		}
		let mut budget = self.0.budget.lock().ok()?;
		// Trial all arenas atomically: a rejected leaf range must not consume wood.
		let mut next = budget.clone();
		let mut spans = [RangeSpan::default(); 3];
		for i in 0..3 {
			let count = u32::try_from(counts[i]).ok()?;
			let limit =
				if detail { next.limits[i] - next.limits[i].div_ceil(4) } else { next.limits[i] };
			if count > limit {
				return None;
			}
			spans[i] = next.arenas[i].alloc(count);
			if spans[i].offset.checked_add(count)? > limit {
				return None;
			}
		}
		*budget = next;
		Some(Arc::new(TreeGpuReservation { backend: Arc::clone(&self.0), spans }))
	}

	pub(crate) fn owns(&self, lease: &TreeGpuReservation, counts: [usize; 3]) -> bool {
		Arc::ptr_eq(&self.0, &lease.backend)
			&& lease.spans.iter().zip(counts).all(|(span, count)| span.count as usize == count)
	}

	pub(crate) fn report(&self, supported: bool) {
		self.0.status.store(if supported { 1 } else { 2 }, Ordering::Release);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn pending_and_unsupported_renderers_never_admit_world_visuals() {
		let main = TreeGpuReadiness::default();
		let render = main.clone();
		assert!(!main.supports_submission());
		render.report(false);
		assert!(!main.supports_submission());
		render.report(true);
		assert!(main.supports_submission());
	}

	#[test]
	fn bounded_ranges_release_only_after_last_owner_and_reuse_holes() -> anyhow::Result<()> {
		let backend = TreeGpuReadiness::default();
		backend.configure(512, 512);
		backend.report(true);
		let first = backend.reserve([1, 2, 2]).ok_or_else(|| anyhow::anyhow!("first lease"))?;
		let last_owner = Arc::clone(&first);
		let neighbor =
			backend.reserve([1, 2, 2]).ok_or_else(|| anyhow::anyhow!("neighbor lease"))?;
		assert_eq!(neighbor.spans[1].offset, 2);
		assert!(backend.reserve([1, 1, 1]).is_none());
		drop(first);
		assert!(backend.reserve([1, 1, 1]).is_none());
		drop(last_owner);
		let reused = backend.reserve([1, 2, 2]).ok_or_else(|| anyhow::anyhow!("reused lease"))?;
		assert_eq!(reused.spans[1].offset, 0);
		assert_eq!(neighbor.spans[1].offset, 2);
		Ok(())
	}

	#[test]
	fn compact_coverage_survives_detail_pressure() {
		let backend = TreeGpuReadiness::default();
		backend.configure(512, 512);
		backend.report(true);
		let cover = backend.reserve([1, 1, 1]).unwrap();
		assert!(backend.reserve_detail([1, 3, 3]).is_none());
		let detail = backend.reserve_detail([1, 2, 2]).unwrap();
		assert!(backend.reserve_detail([1, 1, 1]).is_none());
		let next = backend.reserve([1, 1, 1]).unwrap();
		assert_ne!(cover.spans[1], next.spans[1]);
		drop(detail);
		assert!(backend.reserve_detail([1, 2, 2]).is_some());
	}

	#[test]
	fn failed_multi_arena_reservation_is_atomic_and_growth_fits_device() -> anyhow::Result<()> {
		let backend = TreeGpuReadiness::default();
		backend.configure(512, 1024);
		backend.report(true);
		assert!(backend.reserve([1, 1, 5]).is_none());
		let lease = backend.reserve([1, 4, 4]).ok_or_else(|| anyhow::anyhow!("full lease"))?;
		assert_eq!(lease.spans[1].offset, 0);
		assert_eq!(lease.spans[2].offset, 0);
		let mut growth = vegetation_grass_field::ArenaBufferPlan::default();
		growth.ensure_capped(3 * BRANCH_DESCRIPTOR_STRIDE, BRANCH_DESCRIPTOR_STRIDE, 512);
		growth.ensure_capped(4 * BRANCH_DESCRIPTOR_STRIDE, BRANCH_DESCRIPTOR_STRIDE, 512);
		assert!(growth.cap <= 512);
		Ok(())
	}
}
