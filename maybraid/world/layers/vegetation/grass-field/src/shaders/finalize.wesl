//! Writes `draw_indexed_indirect` args from compacted counters. No CPU readback.

import vegetation_shaders::wesl::layout::{DrawIndexedIndirect, GrassViewUniform};

@group(0) @binding(0) var<uniform> view: GrassViewUniform;
@group(0) @binding(1) var<storage, read_write> counters: array<atomic<u32>>;
@group(0) @binding(2) var<storage, read_write> indirect: array<DrawIndexedIndirect>;

@compute @workgroup_size(1, 1, 1)
fn finalize() {
    let capacity = u32(view.counts.y);
    // Static draw ranges come from GeometryLod when the view is created.
    for (var lod = 0u; lod < 3u; lod++) {
        indirect[lod].instance_count = min(atomicLoad(&counters[lod]), capacity);
    }
}
