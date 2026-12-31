//! Optional diagnostics for selection work. Read only the camera's counters
//! after a dispatch. Retained frames do not dispatch or request readback.
use super::{paint, Partition, ViewWork};
use bevy::render::render_resource::{BufferDescriptor, BufferUsages, CommandEncoder, MapMode};
use bevy::render::renderer::RenderDevice;
use std::sync::LazyLock;

pub(super) static ENABLED: LazyLock<bool> =
	LazyLock::new(|| std::env::var("MAYBRAID_TREE_AUDIT").as_deref() == Ok("1"));

pub(super) fn sample(device: &RenderDevice, encoder: &mut CommandEncoder, work: &ViewWork) {
	let Some(key) = work.cull_key.as_ref() else {
		return;
	};
	let (generation, camera) = (key.generation, key.camera);
	let (spans, wood, leaves) = (work.span_count, work.visible_branches, work.visible_leaves);
	let extra = work.list_capacity.saturating_sub(leaves);
	let fronds = work.partition == Partition::Fronds;
	let staging = device.create_buffer(&BufferDescriptor {
		label: Some("tree_selection_audit"),
		size: work.counters.size(),
		usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
		mapped_at_creation: false,
	});
	encoder.copy_buffer_to_buffer(&work.counters, 0, &staging, 0, work.counters.size());
	let read = staging.clone();
	encoder.map_buffer_on_submit(&staging, MapMode::Read, .., move |status| {
		if status.is_err() {
			bevy::log::warn!("tree audit readback failed");
			return;
		}
		if let Ok(bytes) = read.slice(..).get_mapped_range() {
			let counts: Vec<_> = bytes
				.chunks_exact(4)
				.map(|b| u32::from_le_bytes(b.try_into().unwrap()))
				.collect();
			bevy::log::info!(
				"tree audit generation={generation} camera={camera:?} clusters={} atlas={} \
                 spans={spans} candidates=[{wood}, {leaves}] wood={:?} foliage={:?} \
                 core={:?} overflow={:?} fronds={:?} indexed={:?}",
				crate::select::cluster_culling(),
				*paint::ATLAS,
				&counts[..3],
				&counts[3..6],
				if fronds { &[0; 3][..] } else { &counts[12..15] },
				&counts[6..12],
				if fronds { &counts[12..15] } else { &[0; 3][..] },
				[counts[15].min(extra), counts[16].min(extra), counts[17].min(extra)],
			);
		}
		read.unmap();
	});
}
