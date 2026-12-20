//! Shared bounded grass addresses. Leases survive main/render retirement overlap.

use crate::{GrassGpuMode, RangeArena, RangeSpan};
use bevy::prelude::Resource;
use std::sync::{Arc, Mutex};
use vegetation_shaders::wesl::BLADE_DESCRIPTOR_STRIDE;

#[derive(Debug, Default)]
struct Budget {
	mode: Option<GrassGpuMode>,
	limit: u32,
	arena: RangeArena,
}

#[derive(Resource, Clone, Debug, Default)]
pub struct GrassGpuReadiness(Arc<Mutex<Budget>>);

#[derive(Debug)]
pub struct GrassGpuReservation {
	backend: GrassGpuReadiness,
	pub(crate) span: RangeSpan,
}

impl Drop for GrassGpuReservation {
	fn drop(&mut self) {
		if let Ok(mut budget) = self.backend.0.lock() {
			budget.arena.free(self.span);
		}
	}
}

impl Budget {
	fn can_submit(&self) -> bool {
		self.limit > 0
			&& matches!(self.mode, Some(GrassGpuMode::GpuDriven | GrassGpuMode::CpuSelect))
	}
}

impl GrassGpuReadiness {
	/// Generate a compact source while the adapter is pending. Once a
	/// CPU-only path is confirmed, skip building unused height grids.
	pub fn wants_population(&self) -> bool {
		self.0.lock().is_ok_and(|b| {
			b.mode.is_none() || (b.can_submit() && b.mode == Some(GrassGpuMode::GpuDriven))
		})
	}

	pub fn supports_population(&self) -> bool {
		self.0
			.lock()
			.is_ok_and(|b| b.can_submit() && b.mode == Some(GrassGpuMode::GpuDriven))
	}

	pub fn supports_submission(&self) -> bool {
		self.0.lock().is_ok_and(|budget| budget.can_submit())
	}

	pub(crate) fn configure(&self, binding: u64, buffer: u64, mode: GrassGpuMode) {
		if let Ok(mut budget) = self.0.lock() {
			// Shared GPU arena growth clamps geometric rounding to the device limit.
			let bytes = binding.min(buffer).min(128 * 1024 * 1024);
			budget.limit = (bytes / BLADE_DESCRIPTOR_STRIDE) as u32;
			// Publish both capabilities under the same lock. A worker must
			// never observe a compute device as temporarily CPU-select.
			budget.mode = Some(mode);
		}
	}

	pub fn reserve(&self, count: usize) -> Option<Arc<GrassGpuReservation>> {
		let count = u32::try_from(count).ok()?;
		let mut budget = self.0.lock().ok()?;
		if !budget.can_submit() || count > budget.limit {
			return None;
		}
		let mut next = budget.arena.clone();
		let span = next.alloc(count);
		if span.offset.checked_add(span.count)? > budget.limit {
			return None;
		}
		budget.arena = next;
		Some(Arc::new(GrassGpuReservation { backend: self.clone(), span }))
	}

	pub(crate) fn owns(&self, lease: &GrassGpuReservation, count: usize) -> bool {
		Arc::ptr_eq(&self.0, &lease.backend.0) && lease.span.count as usize == count
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::ArenaBufferPlan;

	#[test]
	fn population_admission_tracks_the_selected_mode() {
		use crate::GrassGpuMode::*;
		let backend = GrassGpuReadiness::default();
		let observed = backend.clone();
		assert!(observed.wants_population());
		assert!(!observed.supports_population());
		assert!(!observed.supports_submission());
		for (mode, submission, population) in
			[(GpuDriven, true, true), (CpuSelect, true, false), (Unsupported, false, false)]
		{
			backend.configure(640, 4096, mode);
			assert_eq!(observed.wants_population(), population);
			assert_eq!(observed.supports_submission(), submission);
			assert_eq!(observed.supports_population(), population);
		}
	}

	#[test]
	fn aggregate_addresses_wait_for_last_owner_and_bound_geometric_growth() -> anyhow::Result<()> {
		let backend = GrassGpuReadiness::default();
		assert!(backend.reserve(1).is_none());
		backend.configure(640, 4096, crate::GrassGpuMode::GpuDriven); // eight sites, including fragmentation.
		let first = backend.reserve(4).ok_or_else(|| anyhow::anyhow!("first lease"))?;
		let render = Arc::clone(&first);
		let neighbor = backend.reserve(4).ok_or_else(|| anyhow::anyhow!("neighbor lease"))?;
		assert_eq!(neighbor.span.offset, 4);
		assert!(backend.reserve(1).is_none());
		drop(first);
		assert!(backend.reserve(4).is_none());
		drop(render);
		let reused = backend.reserve(4).ok_or_else(|| anyhow::anyhow!("reused hole"))?;
		assert_eq!(reused.span.offset, 0);
		let mut growth = ArenaBufferPlan::default();
		for sites in [5, 8] {
			let bytes = sites * BLADE_DESCRIPTOR_STRIDE;
			assert!(growth.ensure_capped(bytes, BLADE_DESCRIPTOR_STRIDE, 640).is_some());
			assert!((bytes..=640).contains(&growth.cap));
		}
		assert!(backend.reserve(9).is_none());
		Ok(())
	}
}
