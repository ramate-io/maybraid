//! Per-leaf visibility. Dropped twigs reattach foliage to `major_parent`.

import vegetation_shaders::wesl::lod::{catalog_select_index, lod_bucket, nested_keep, LodThresholds};
import vegetation_shaders::wesl::layout::GrassViewUniform;
import vegetation_shaders::wesl::wind::max_wind_displacement_m;
import vegetation_shaders::wesl::grove::GroveVisibleSpan;
import vegetation_tree_field::shaders::layout::{pose_vector, PlantDescriptor, BranchDescriptor, LeafDescriptor};
import vegetation_tree_field::shaders::authored_lod::{authored_leaf_bucket, is_conifer};

@group(0) @binding(0) var<uniform> view: GrassViewUniform;
@group(0) @binding(1) var<storage, read> plants: array<PlantDescriptor>;
@group(0) @binding(2) var<storage, read> branches: array<BranchDescriptor>;
@group(0) @binding(3) var<storage, read> leaves: array<LeafDescriptor>;
@group(0) @binding(4) var<storage, read_write> counters: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read_write> list_near: array<u32>;
@group(0) @binding(6) var<storage, read_write> list_mid: array<u32>;
@group(0) @binding(7) var<storage, read_write> list_far: array<u32>;
@group(0) @binding(8) var<storage, read> visible_spans: array<GroveVisibleSpan>;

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

fn density_for(lod: u32) -> f32 {
    if (lod == 0u) {
        return view.lod_density.x;
    }
    if (lod == 1u) {
        return view.lod_density.y;
    }
    return view.lod_density.z;
}

fn append_list(lod: u32, index: u32, capacity: u32, tail: bool) {
    // Ordinary leaves and straight fronds share the first counts.z slots in frond mode.
    // Each input contributes to at most one list. No second arena or scan.
    var counter = lod + 3u;
    if (tail) { counter = lod + 12u; }
    let rank = atomicAdd(&counters[counter], 1u);
    var slot = rank;
    if (tail) {
        var end = capacity;
        if (view.resolution.w < -1.5) { end = u32(view.counts.z); }
        slot = end - 1u - rank;
    }
    if (rank >= capacity) {
        atomicAdd(&counters[lod + 9u], 1u);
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
    var leaf_index = catalog_select_index(gid, nwg);
    let partitioned = view.resolution.w < 0.0;
    // Bound the sum of both ends before mapping the dense ordinal to a
    // potentially much larger sparse catalog index.
    if (partitioned && leaf_index >= u32(view.counts.y)) { return; }
    var leaf_count = u32(view.counts.z);
    let span_count = u32(view.light_direction.w);
    var bucket = 3u;
    if (span_count > 0u) {
        if (leaf_index >= leaf_count) {
            return;
        }
        // First exclusive end beyond the dense ordinal. Repeated ends
        // represent empty ranges. Catalog offsets need not be ordered.
        var lo = 0u;
        var hi = span_count;
        while (lo < hi) {
            let mid = (lo + hi) >> 1u;
            if (visible_spans[mid].leaf_end <= leaf_index) { lo = mid + 1u; }
            else { hi = mid; }
        }
        if (lo == span_count) { return; }
        let span = visible_spans[lo];
        leaf_index = span.leaf_off + (leaf_index - (span.leaf_end - span.leaf_count));
        bucket = span.lod;
    } else if (leaf_index >= leaf_count) {
        return;
    }
    let leaf = leaves[leaf_index];
    let plant = plants[leaf.plant_index];
    if (span_count == 0u) {
        bucket = plant_bucket(plant);
    } else if ((plant.flags & 1u) == 0u) {
        return;
    }
    if (bucket > 2u || plant.pose_state == 2u) {
        return;
    }
    if (leaf.geometry != 0u) {
        bucket = authored_leaf_bucket(view, plant, leaf, leaf_index, bucket);
        if (bucket < 3u) {
            let fronds = view.resolution.w < -1.5;
            let crown = (leaf.geometry == 1u || leaf.geometry == 4u) && !is_conifer(plant.species);
            let straight = leaf.geometry == 2u || leaf.geometry == 3u;
            // One record per input at most. The ordinary and straight ranges
            // together fit in counts.z. Use spare allocation for indexed crowns.
            if (fronds && crown) {
                let rank = atomicAdd(&counters[15u + bucket], 1u);
                let slot = u32(view.counts.z) + rank;
                if (slot < u32(view.counts.y)) {
                    if (bucket == 0u) { list_near[slot] = leaf_index; }
                    else if (bucket == 1u) { list_mid[slot] = leaf_index; }
                    else { list_far[slot] = leaf_index; }
                    return;
                }
                // With no spare slots the ordinary draw renders the same mesh.
            }
            let tail = partitioned && ((fronds && straight) || (!fronds && crown));
            append_list(bucket, leaf_index, u32(view.counts.y), tail);
        }
        return;
    }
    var parent_index = leaf.parent_branch;
    var parent = branches[parent_index];
    var hops = 0u;
    loop {
        if (parent.depth <= max_depth_for(bucket) || hops >= 3u) {
            break;
        }
        if (parent.major_parent == PARENT_NONE) {
            return;
        }
        parent_index = parent.major_parent;
        parent = branches[parent_index];
        hops = hops + 1u;
    }
    if (parent.depth > max_depth_for(bucket)) {
        return;
    }
    if (!nested_keep(leaf.density_rank, density_for(bucket))) {
        return;
    }
    append_list(bucket, leaf_index, u32(view.counts.y), false);
}
