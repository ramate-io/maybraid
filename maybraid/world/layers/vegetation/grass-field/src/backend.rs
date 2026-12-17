//! Shared bounded grass addresses. Leases survive main/render retirement overlap.

use crate::{RangeArena, RangeSpan};
use bevy::prelude::Resource;
use std::sync::{Arc, Mutex};
use vegetation_shaders::wesl::BLADE_DESCRIPTOR_STRIDE;

#[derive(Debug, Default)]
struct Budget {
	ready: bool,
	population: bool,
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

impl GrassGpuReadiness {
	pub fn supports_population(&self) -> bool {
		self.0.lock().is_ok_and(|b| b.ready && b.population)
	}

	pub(crate) fn set_population_capable(&self, enabled: bool) {
		if let Ok(mut budget) = self.0.lock() {
			budget.population = enabled;
		}
	}

	pub fn supports_submission(&self) -> bool {
		self.0.lock().is_ok_and(|budget| budget.ready)
	}

	pub(crate) fn configure(&self, binding: u64, buffer: u64, supported: bool) {
		if let Ok(mut budget) = self.0.lock() {
			// Shared GPU arena growth clamps geometric rounding to the device limit.
			let bytes = binding.min(buffer).min(128 * 1024 * 1024);
			budget.limit = (bytes / BLADE_DESCRIPTOR_STRIDE) as u32;
			budget.ready = supported && budget.limit > 0;
		}
	}

	pub fn reserve(&self, count: usize) -> Option<Arc<GrassGpuReservation>> {
		let count = u32::try_from(count).ok()?;
		let mut budget = self.0.lock().ok()?;
		if !budget.ready || count > budget.limit {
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
	fn aggregate_addresses_wait_for_last_owner_and_bound_geometric_growth() -> anyhow::Result<()> {
		let backend = GrassGpuReadiness::default();
		assert!(backend.reserve(1).is_none());
		backend.configure(640, 4096, true); // eight sites, including fragmentation.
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
