//! Three LODs each for wood and ordinary foliage. Partitioned cameras
//! draw straight fronds and full crowns (-2) or crown bodies, fringes and color (-1).
import vegetation_shaders::wesl::tuft::{crown_sectors, crown_vertices};

import vegetation_shaders::wesl::layout::{DrawIndexedIndirect, GrassViewUniform};

@group(0) @binding(0) var<uniform> view: GrassViewUniform;
@group(0) @binding(1) var<storage, read_write> counters: array<atomic<u32>>;
@group(0) @binding(2) var<storage, read_write> indirect: array<DrawIndexedIndirect>;

@compute @workgroup_size(1, 1, 1)
fn finalize() {
    let capacity = u32(view.counts.y);
    var wood_indices = array<u32, 3>(282u, 138u, 66u);
    var foliage_indices = array<u32, 3>(432u, 228u, 120u);
    // TreePass in gpu/shadows.rs. Fitted draws bind a four-corner quad.
    if (view.resolution.w >= 2.0) { wood_indices = array<u32, 3>(6u, 6u, 6u); }
    if (view.resolution.w >= 3.0) { foliage_indices = array<u32, 3>(6u, 6u, 6u); }
    for (var lod = 0u; lod < 3u; lod++) {
        var wood: DrawIndexedIndirect;
        wood.index_count = wood_indices[lod];
        wood.instance_count = min(atomicLoad(&counters[lod]), capacity);
        wood.first_index = 0u;
        wood.base_vertex = 0;
        wood.first_instance = 0u;
        indirect[lod] = wood;
        var foliage: DrawIndexedIndirect;
        foliage.index_count = foliage_indices[lod];
        foliage.instance_count = min(atomicLoad(&counters[lod + 3u]), capacity);
        foliage.first_index = 0u;
        foliage.base_vertex = 0;
        foliage.first_instance = 0u;
        indirect[lod + 3u] = foliage;
        if (view.resolution.w < 0.0) {
            let count = min(atomicLoad(&counters[lod + 12u]), capacity - foliage.instance_count);
            if (view.resolution.w < -1.5) {
                // Straight fronds use at most four triangles at every LOD.
                // The far tip's remaining triangles are already degenerate.
                indirect[lod + 6u] = DrawIndexedIndirect(12u, count, 0u, i32(foliage.index_count), 0u);
                let extra = capacity - u32(view.counts.z);
                let indexed = min(atomicLoad(&counters[15u + lod]), extra);
                indirect[lod + 9u] = DrawIndexedIndirect(crown_vertices(lod), indexed, 0u,
                    i32(foliage.index_count + 12u), 0u);
                continue;
            }
            let body = crown_sectors(lod) * 12u;
            let total = crown_vertices(lod);
            indirect[lod + 6u] = DrawIndexedIndirect(body, count, 0u, 0, 0u);
            indirect[lod + 9u] = DrawIndexedIndirect(total - body, count, body, 0, 0u);
            indirect[lod + 12u] = DrawIndexedIndirect(total, count, 0u, 0, 0u);
        }
    }
}
