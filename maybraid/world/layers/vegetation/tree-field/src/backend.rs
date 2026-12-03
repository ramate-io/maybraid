//! Shared renderer capability result for world presentation admission.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

use bevy::prelude::Resource;

/// Pending and unsupported renderers retain legacy visuals. This reports device
/// capability, not completion of asynchronous shader compilation.
#[derive(Resource, Clone, Debug, Default)]
pub struct TreeGpuReadiness(Arc<AtomicU8>);

impl TreeGpuReadiness {
	pub fn supports_submission(&self) -> bool {
		self.0.load(Ordering::Acquire) == 1
	}

	pub(crate) fn report(&self, supported: bool) {
		self.0.store(if supported { 1 } else { 2 }, Ordering::Release);
	}
}

#[cfg(test)]
mod tests {
	use crate::backend::TreeGpuReadiness;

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
}
