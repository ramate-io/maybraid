//! Optional GPU grass receipts. Never map a live draw buffer or wait for a readback.
use super::{GrassGroveCatalog, ViewWork};
use bevy::render::render_resource::{BufferDescriptor, BufferUsages, CommandEncoder, MapMode};
use bevy::render::renderer::RenderDevice;
use std::sync::{
	atomic::{AtomicBool, AtomicU32, Ordering},
	Arc, LazyLock,
};

pub(super) static DETAILED: LazyLock<bool> =
	LazyLock::new(|| std::env::var("MAYBRAID_GRASS_AUDIT").as_deref() == Ok("1"));

// Passive readback uses the production selection shader, without the
// per-site audit atomics. Live and generated counts need detailed mode.
pub(super) static ENABLED: LazyLock<bool> =
	LazyLock::new(|| *DETAILED || std::env::var("MAYBRAID_GRASS_AUDIT").as_deref() == Ok("draw"));

#[derive(Default)]
pub(super) struct Audit {
	frames: u32,
	in_flight: Arc<AtomicBool>,
	pub draws: AtomicU32,
}

pub(super) fn sample(
	device: &RenderDevice,
	encoder: &mut CommandEncoder,
	catalog: &GrassGroveCatalog,
	work: &mut ViewWork,
) {
	let audit = &mut work.audit;
	let frame = audit.frames;
	audit.frames = frame.wrapping_add(1);
	if frame % 60 != 0 || audit.in_flight.swap(true, Ordering::Relaxed) {
		return;
	}
	let staging = device.create_buffer(&BufferDescriptor {
		label: Some("grass_audit"),
		size: work.counters.size() + work.indirect.size(),
		usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
		mapped_at_creation: false,
	});
	encoder.copy_buffer_to_buffer(&work.counters, 0, &staging, 0, work.counters.size());
	encoder.copy_buffer_to_buffer(
		&work.indirect,
		0,
		&staging,
		work.counters.size(),
		work.indirect.size(),
	);
	let read = staging.clone();
	let pending = audit.in_flight.clone();
	let draws = audit.draws.swap(0, Ordering::Relaxed);
	let (generation, groves) = (catalog.generation, catalog.live_grove_count());
	let (position, spans, sites) = (
		work.selection_camera.map(|camera| camera.position).unwrap_or_default(),
		work.span_count,
		work.visible_blades,
	);
	// Count source slots, including candidates the population kernel will reject.
	let (population_sites, authored_sites) =
		work.retained.groves.iter().filter_map(|entry| catalog.source(entry.id)).fold(
			(0usize, 0usize),
			|(generated, authored), field| {
				(generated + field.slot_count() - field.blades.len(), authored + field.blades.len())
			},
		);
	encoder.map_buffer_on_submit(&staging, MapMode::Read, .., move |result| {
		pending.store(false, Ordering::Relaxed);
		if result.is_err() {
			bevy::log::warn!("grass audit readback failed");
			return;
		}
		if let Ok(bytes) = read.slice(..).get_mapped_range() {
			let data: Vec<_> = bytes
				.chunks_exact(4)
				.map(|v| u32::from_le_bytes(v.try_into().unwrap()))
				.collect();
			// Eight atomic words followed by three DrawIndexedIndirect records.
			bevy::log::info!(
				frame, generation, groves, selection = ?position, spans, sites, population_sites, authored_sites,
				live = DETAILED.then_some(data[3]), generated = DETAILED.then_some(data[7]), selected = ?&data[..3],
				overflow = ?&data[4..7], indirect = ?[data[9], data[14], data[19]],
				prior_draw_calls = draws, "grass audit"
			);
		}
		read.unmap();
	});
}
