//! Per-branch visibility, plant LOD, and topology-preserving prune.

import vegetation_shaders::wesl::lod::{catalog_select_index, lod_bucket, LodThresholds};
import vegetation_shaders::wesl::layout::GrassViewUniform;
import vegetation_shaders::wesl::wind::max_wind_displacement_m;
import vegetation_shaders::wesl::grove::GroveVisibleSpan;
import vegetation_tree_field::shaders::layout::{pose_vector, PlantDescriptor, BranchDescriptor};
import vegetation_tree_field::shaders::authored_lod::authored_wood_bucket;

@group(0) @binding(0) var<uniform> view: GrassViewUniform;
@group(0) @binding(1) var<storage, read> plants: array<PlantDescriptor>;
@group(0) @binding(2) var<storage, read> branches: array<BranchDescriptor>;
@group(0) @binding(3) var<storage, read_write> counters: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read_write> list_near: array<u32>;
@group(0) @binding(5) var<storage, read_write> list_mid: array<u32>;
@group(0) @binding(6) var<storage, read_write> list_far: array<u32>;
@group(0) @binding(7) var<storage, read> visible_spans: array<GroveVisibleSpan>;

const PARENT_NONE: u32 = 0xFFFFFFFFu;

fn sphere_in_frustum(center: vec3<f32>, radius: f32, clip: mat4x4<f32>) -> bool {
    let p = clip * vec4<f32>(center, 1.0);
    let slack = radius * length(clip[0].xyz) + 0.05;
    let w = p.w + slack;
    return w > 0.0 && abs(p.x) <= w && abs(p.y) <= w && p.z >= -slack && (view.resolution.w > 0.5 || p.z <= w);
}

fn plant_bucket(plant: PlantDescriptor) -> u32 {
    if ((plant.flags & 1u) == 0u) {
        return 3u;
    }
    let radius = max_wind_displacement_m(plant.height_m, view.wind.w, plant.wood_stiffness)
        + max(plant.height_m, plant.crown_radius_m)
        + plant.crown_radius_m * 0.35;
    let center = plant.root + plant.pose_translation + pose_vector(plant, plant.up) * (plant.height_m * 0.5);
    if (!sphere_in_frustum(center, radius, view.clip_from_world)) {
        return 3u;
    }
    let distance = length(view.world_position.xyz - (plant.root + plant.pose_translation));
    let thresholds = LodThresholds(
        view.lod_distances.y,
        view.lod_distances.z,
        view.lod_distances.w,
        view.lod_density.x,
        view.lod_density.y,
        view.lod_density.z,
        view.lod_density.w,
    );
    return lod_bucket(
        distance,
        plant.height_m,
        0.0,
        view.resolution.y,
        view.resolution.z,
        thresholds,
    );
}

fn max_depth_for(lod: u32) -> u32 {
    if (lod == 0u) {
        return 3u;
    }
    if (lod == 1u) {
        return 2u;
    }
    return 1u;
}

fn append_list(lod: u32, index: u32, capacity: u32) {
    let slot = atomicAdd(&counters[lod], 1u);
    if (slot >= capacity) {
        atomicAdd(&counters[lod + 6u], 1u);
        return;
    }
    if (lod == 0u) {
        list_near[slot] = index;
    } else if (lod == 1u) {
        list_mid[slot] = index;
    } else {
        list_far[slot] = index;
    }
}

@compute @workgroup_size(64, 1, 1)
fn select(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
) {
    var branch_index = catalog_select_index(gid, nwg);
    var branch_count = u32(view.counts.x);
    let span_count = u32(view.light_direction.w);
    var bucket = 3u;
    if (span_count > 0u) {
        if (branch_index >= branch_count) {
            return;
        }
        // First exclusive end beyond the dense ordinal. Repeated ends
        // represent empty ranges. Catalog offsets need not be ordered.
        var lo = 0u;
        var hi = span_count;
        while (lo < hi) {
            let mid = (lo + hi) >> 1u;
            if (visible_spans[mid].branch_end <= branch_index) { lo = mid + 1u; }
            else { hi = mid; }
        }
        if (lo == span_count) { return; }
        let span = visible_spans[lo];
        branch_index = span.branch_off + (branch_index - (span.branch_end - span.branch_count));
        bucket = span.lod;
    } else if (branch_index >= branch_count) {
        return;
    }
    let branch = branches[branch_index];
    let plant = plants[branch.plant_index];
    if (span_count == 0u) {
        bucket = plant_bucket(plant);
    } else if ((plant.flags & 1u) == 0u) {
        return;
    }
    if (bucket > 2u || plant.pose_state == 2u) {
        return;
    }
    if ((plant.flags & 8u) != 0u) {
        bucket = authored_wood_bucket(view, plant, branch, bucket);
        if (bucket < 3u) { append_list(bucket, branch_index, u32(view.counts.y)); }
        return;
    }
    if (branch.depth > max_depth_for(bucket)) {
        return;
    }
    let capacity = u32(view.counts.y);
    let keep_fraction = min(1.0, f32(capacity) / max(f32(branch_count), 1.0));
    if (branch.keep_rank >= keep_fraction && branch.parent_index != PARENT_NONE) {
        return;
    }
    append_list(bucket, branch_index, capacity);
}
