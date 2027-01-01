//! Per-blade visibility, nested density, and LOD. Compacts survivors into per-LOD lists.

import vegetation_grass_field::shaders::stand::{POPULATION_BIAS, HABITAT_MARK, GROUND_STROKE, bed_lanes, bed_ranges};
import vegetation_shaders::wesl::lod::{catalog_select_index, lod_bucket, nested_keep, outside_view, LodThresholds};
import vegetation_shaders::wesl::layout::{BladeDescriptor, GrassViewUniform};
import vegetation_shaders::wesl::wind::max_wind_displacement_m;
import vegetation_shaders::wesl::grove::{GroveVisibleSpan, span_step, SPAN_ITEM_NONE};
import vegetation_shaders::wesl::parting::max_parting_displacement_m;

@group(0) @binding(0) var<uniform> view: GrassViewUniform;
@group(0) @binding(1) var<storage, read> blades: array<BladeDescriptor>;
@group(0) @binding(2) var<storage, read_write> counters: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> list_near: array<u32>;
@group(0) @binding(4) var<storage, read_write> list_mid: array<u32>;
@group(0) @binding(5) var<storage, read_write> list_card: array<u32>;
@group(0) @binding(6) var<storage, read> visible_spans: array<GroveVisibleSpan>;

fn sphere_in_frustum(center: vec3<f32>, radius: f32, clip: mat4x4<f32>) -> bool {
    let p = clip * vec4<f32>(center, 1.0);
    let slack = radius * length(clip[0].xyz) + 0.05;
    // `p.w` (not abs) so the mirrored pyramid behind the camera is rejected.
    let w = p.w + slack;
    return w > 0.0 && abs(p.x) <= w && abs(p.y) <= w && p.z >= -slack && p.z <= w;
}

// Reserve the entire contiguous prefix in one operation. An encoded
// colony address has its six low lane bits clear.
fn append_lanes(lod: u32, address: u32, count: u32, capacity: u32) {
    if (count == 0u) { return; }
    let start = atomicAdd(&counters[lod], count);
    let accepted = min(count, capacity - min(start, capacity));
    if (accepted < count) { atomicAdd(&counters[lod + 4u], count - accepted); }
    for (var lane = 0u; lane < accepted; lane++) {
        if (lod == 0u) {
            list_near[start + lane] = address | lane;
        } else if (lod == 1u) {
            list_mid[start + lane] = address | lane;
        } else {
            list_card[start + lane] = address | lane;
        }
    }
}

@compute @workgroup_size(64, 1, 1)
fn select(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
) {
    let ordinal = catalog_select_index(gid, nwg);
    var blade_index = ordinal;
    var blade_count = u32(view.counts.x);
    let span_count = u32(view.light_direction.w);
    var bucket = 3u;
    if (span_count > 0u) {
        if (blade_index >= blade_count) {
            return;
        }
        var mapped_index = SPAN_ITEM_NONE;
        var cursor = 0u;
        for (var i = 0u; i < span_count; i++) {
            let step = span_step(visible_spans[i], blade_index, cursor, 0u);
            if (step.x == 1u) {
                mapped_index = step.y;
                bucket = step.z;
                break;
            }
            cursor += step.y;
        }
        if (mapped_index == SPAN_ITEM_NONE) {
            return;
        }
        blade_index = mapped_index;
    } else if (blade_index >= blade_count) {
        return;
    }
    let blade = blades[blade_index];
    if (blade.height_m <= 0.0) {
        return;
    }
    @if(GRASS_AUDIT) {
        atomicAdd(&counters[3], 1u);
        if (blade.shape.z >= POPULATION_BIAS) { atomicAdd(&counters[7], 1u); }
    }
    let capacity = u32(view.counts.y);
    let generated = blade.shape.z >= POPULATION_BIAS && blade.shape.z < HABITAT_MARK;
    let bed = generated && blade.shape.x < 0.0;
    if (generated) {
        // Test once before expanding a site. Include the spread of the
        // blades, widened ribbon, ground wash and retained camera motion.
        let stiffness = blade.shape.z - POPULATION_BIAS;
        let travel = max_wind_displacement_m(blade.height_m, abs(view.wind.w), stiffness)
            + max_parting_displacement_m(blade.height_m, abs(view.counts.z), stiffness);
        let spread = max(-blade.palette.w,0.0);
        let blades_m = spread + 2.0*blade.height_m + 8.0*blade.width_m + travel;
        var wash_m = 0.0;
        if (bed) { wash_m = clamp(spread*1.32,1.5,3.1)*1.24+0.08; }
        if (outside_view(view.clip_from_world,blade.root,vec3<f32>(max(blades_m,wash_m)+2.05))) { return; }
    } else if (span_count == 0u) {
        let radius = max_wind_displacement_m(blade.height_m, view.wind.w, blade.shape.z)
            + max_parting_displacement_m(blade.height_m, view.counts.z, blade.shape.z)
            + blade.height_m
            + blade.width_m * 5.8 + max(-blade.palette.w, 0.0);
        let center = blade.root + blade.normal * (blade.height_m * 0.5);
        if (!sphere_in_frustum(center, radius, view.clip_from_world)) {
            return;
        }
    }
    let distance_m = length(view.world_position.xyz - blade.root);
    var breaks = view.lod_distances.yzw;
    if (bed) {
        // A tall stand holds its gesture longer. Derive reach from projected
        // height at the near transition and stagger it independently per site.
        let focal = view.resolution.y / (2.0*tan(0.5*view.resolution.z));
        let reach = (0.9+0.2*blade.shape.w)*mix(0.8,1.25,
            smoothstep(12.0,65.0,blade.height_m*focal/max(breaks.x,0.01)));
        breaks.x = min(breaks.x*reach,breaks.z*0.6);
        breaks.y = min(breaks.y*reach,breaks.z*0.9);
    }
    // Retained spans cull whole groves. Populated sites on opposite sides
    // of a streaming boundary must still use the same distance bands.
    if (span_count == 0u || blade.shape.z >= POPULATION_BIAS) {
        let thresholds = LodThresholds(
            breaks.x,
            breaks.y,
            view.lod_distances.w,
            view.lod_density.x,
            view.lod_density.y,
            view.lod_density.z,
            view.lod_density.w,
        );
        var rank = blade.shape.w;
        if (bed) { rank = 0.0; }
        bucket = lod_bucket(
            distance_m,
            blade.height_m,
            rank,
            view.resolution.y,
            view.resolution.z,
            thresholds,
        );
    }
    // Exact lane-major quotas: no winner depends on atomic invocation order.
    let total = max(blade_count, 1u);
    let base = min(capacity / total, 64u);
    var quota = base;
    if (base < 64u && ordinal < capacity % total) { quota += 1u; }
    if (quota == 0u) { return; }
    // The distant wash uses one two-triangle card per colony. Reserve a
    // card-list slot independently of blade thinning. The address has < 25
    // bits even at maximum arena size. Bit 30 tags this unexpanded card.
    let ranges = bed_ranges(blade.shape.y,blade.shape.w,breaks.z,view.counts.w);
    if (bed && blade.palette.w < -0.4) {
        if (distance_m > 12.0 && distance_m < ranges.x && quota > 1u) {
            append_lanes(2u, GROUND_STROKE | blade_index, 1u, capacity);
            if (bucket == 2u) { quota -= 1u; }
        }
    }
    // Continue lane zero alone past the regular cutoff. It still consumes
    // one site quota and uses the existing two-triangle card draw.
    let keep_tip = bed && ranges.y > breaks.z && distance_m < ranges.y
        && blade.shape.w < 4.0 * view.lod_density.z;
    if (bucket > 2u) {
        if (keep_tip) { append_lanes(2u, 0x80000000u | (blade_index << 6u), 1u, capacity); }
        return;
    }
    let density = saturate(view.lod_density[bucket]);
    if (!bed && !nested_keep(blade.shape.w, density)) { return; }
    if (blade.palette.w < 0.0) {
        var requested = 8u >> bucket;
        if (blade.shape.x < 0.0) { requested = 64u >> (2u * bucket); }
        var lanes = min(requested, quota);
        if (bed) {
            // Thin blades within each bed, not whole sites. Stochastic
            // rounding preserves the expected budget for fractional counts.
            let exact = min(f32(lanes), bed_lanes(bucket,distance_m,breaks,view.lod_density.xyz));
            lanes = u32(exact) + u32(blade.shape.w < fract(exact));
            if (bucket == 2u && keep_tip) { lanes = max(1u, lanes); }
        }
        append_lanes(bucket, 0x80000000u | (blade_index << 6u), lanes, capacity);
    } else {
        append_lanes(bucket, blade_index, 1u, capacity);
    }
}
