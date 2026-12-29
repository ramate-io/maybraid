//! Optional field counters. Off unless `MAYBRAID_TREE_DIAGNOSTICS` is set.

use bevy::prelude::*;

use crate::select::CompactedTreeLists;

/// Last-frame resident totals across owners and CPU-side submission stats for
/// the first camera per owner (GPU counters are not read back).
#[derive(Resource, Clone, Debug, Default)]
pub struct TreeFieldStats {
	pub plants_resident: u32,
	pub branches_resident: u32,
	pub leaves_resident: u32,
	pub considered_wood: u32,
	pub considered_foliage: u32,
	pub submitted_wood: u32,
	pub submitted_foliage: u32,
	pub overflow: u32,
	pub triangles: u32,
	/// Highest resident owner generation; distinct owners may have equal generations.
	pub generation: u64,
}

impl TreeFieldStats {
	pub fn from_lists(
		plants_resident: u32,
		branches_resident: u32,
		leaves_resident: u32,
		generation: u64,
		lists: &CompactedTreeLists,
	) -> Self {
		Self {
			plants_resident,
			branches_resident,
			leaves_resident,
			considered_wood: lists.considered_wood,
			considered_foliage: lists.considered_foliage,
			submitted_wood: lists.submitted_wood,
			submitted_foliage: lists.submitted_foliage,
			overflow: lists
				.wood_overflow
				.iter()
				.chain(lists.foliage_overflow.iter())
				.copied()
				.sum(),
			triangles: lists.triangle_count(),
			generation,
		}
	}
}

/// Buffer sizes reported by wgpu for one retained tree view (camera or shadow).
/// These exclude textures, bind groups, templates, staging, and driver overhead.
#[derive(Clone, Debug, Default)]
pub struct TreeViewBufferStats {
	pub view: String,
	pub subview_index: u32,
	pub is_shadow: bool,
	pub selection_pending: bool,
	pub selection_submissions: u64,
	/// Retained CPU-visible spans submitted to GPU, before descriptor compaction.
	pub grove_count_by_lod: [u32; crate::TREE_LOD_COUNT],
	pub branch_candidates_by_lod: [u64; crate::TREE_LOD_COUNT],
	pub leaf_candidates_by_lod: [u64; crate::TREE_LOD_COUNT],
	pub wood_lists_bytes: u64,
	pub foliage_lists_bytes: u64,
	pub visible_spans_bytes: u64,
	pub counters_bytes: u64,
	pub indirect_bytes: u64,
	pub uniforms_bytes: u64,
}

impl TreeViewBufferStats {
	pub fn allocated_bytes(&self) -> u64 {
		self.wood_lists_bytes
			+ self.foliage_lists_bytes
			+ self.visible_spans_bytes
			+ self.counters_bytes
			+ self.indirect_bytes
			+ self.uniforms_bytes
	}
}

/// Opt-in render-world snapshot, shared with the main world for capture receipts.
/// Upload counters measure descriptor bytes staged for the frame encoder, not
/// GPU execution time or queue completion. Totals are since diagnostics began.
#[derive(Clone, Debug, Default)]
pub struct TreeGpuSnapshot {
	pub grove_residency: bool,
	pub generation: u64,
	pub plants_bytes: u64,
	pub branches_bytes: u64,
	pub leaves_bytes: u64,
	pub views: Vec<TreeViewBufferStats>,
	pub descriptor_upload_bytes_total: u64,
	/// Additional 32-byte pose tails, excluding initial admission.
	pub pose_upload_bytes_total: u64,
	pub descriptor_upload_batches_total: u64,
	pub descriptor_upload_cpu_ms_total: f64,
	pub descriptor_upload_cpu_ms_max: f64,
}

impl TreeGpuSnapshot {
	pub fn descriptor_allocated_bytes(&self) -> u64 {
		self.plants_bytes + self.branches_bytes + self.leaves_bytes
	}

	pub fn view_allocated_bytes(&self) -> u64 {
		self.views.iter().map(TreeViewBufferStats::allocated_bytes).sum()
	}
}

/// No GPU readback; snapshots are published only when tree diagnostics are on.
#[derive(Resource, Clone, Debug, Default)]
pub struct TreeGpuDiagnostics(std::sync::Arc<std::sync::Mutex<Option<TreeGpuSnapshot>>>);

impl TreeGpuDiagnostics {
	pub fn snapshot(&self) -> Option<TreeGpuSnapshot> {
		self.0.lock().ok().and_then(|snapshot| snapshot.clone())
	}

	pub(crate) fn publish(
		&self,
		mut snapshot: TreeGpuSnapshot,
		upload: Option<(u64, f64)>,
		pose_bytes: u64,
	) {
		let Ok(mut current) = self.0.lock() else {
			return;
		};
		if let Some(previous) = current.as_ref() {
			snapshot.descriptor_upload_bytes_total = previous.descriptor_upload_bytes_total;
			snapshot.pose_upload_bytes_total = previous.pose_upload_bytes_total;
			snapshot.descriptor_upload_batches_total = previous.descriptor_upload_batches_total;
			snapshot.descriptor_upload_cpu_ms_total = previous.descriptor_upload_cpu_ms_total;
			snapshot.descriptor_upload_cpu_ms_max = previous.descriptor_upload_cpu_ms_max;
		}
		snapshot.pose_upload_bytes_total += pose_bytes;
		if let Some((bytes, cpu_ms)) = upload {
			snapshot.descriptor_upload_bytes_total += bytes;
			snapshot.descriptor_upload_batches_total += 1;
			snapshot.descriptor_upload_cpu_ms_total += cpu_ms;
			snapshot.descriptor_upload_cpu_ms_max =
				snapshot.descriptor_upload_cpu_ms_max.max(cpu_ms);
		}
		*current = Some(snapshot);
	}
}

/// Resident source descriptor storage only, deduplicated by shared field Arc.
/// Rust Vec bytes exclude headers, patches, catalog metadata, and allocator overhead.
#[derive(Clone, Copy, Debug, Default)]
pub struct TreeDescriptorMemory {
	pub encoded_source_bytes: u64,
	pub cpu_len_bytes: u64,
	pub cpu_capacity_bytes: u64,
}

#[cfg(test)]
mod tests {
	use crate::diagnostics::{TreeGpuDiagnostics, TreeGpuSnapshot, TreeViewBufferStats};

	#[test]
	fn render_bridge_keeps_upload_totals_when_allocations_retire() -> anyhow::Result<()> {
		let main = TreeGpuDiagnostics::default();
		assert!(main.snapshot().is_none());
		let render = main.clone();
		render.publish(
			TreeGpuSnapshot {
				plants_bytes: 128,
				views: vec![TreeViewBufferStats { wood_lists_bytes: 256, ..Default::default() }],
				..Default::default()
			},
			Some((96, 2.0)),
			0,
		);
		render.publish(TreeGpuSnapshot::default(), Some((32, 0.5)), 32);
		render.publish(TreeGpuSnapshot::default(), None, 0);
		let snapshot = main.snapshot().ok_or_else(|| anyhow::anyhow!("missing render snapshot"))?;
		assert_eq!(snapshot.descriptor_upload_bytes_total, 128);
		assert_eq!(snapshot.pose_upload_bytes_total, 32);
		assert_eq!(snapshot.descriptor_upload_batches_total, 2);
		assert_eq!(snapshot.descriptor_upload_cpu_ms_total, 2.5);
		assert_eq!(snapshot.descriptor_upload_cpu_ms_max, 2.0);
		assert_eq!(snapshot.descriptor_allocated_bytes(), 0);
		assert_eq!(snapshot.view_allocated_bytes(), 0);
		Ok(())
	}
}
