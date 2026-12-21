//! Projected-size helpers and nested density selection.
//!
//! Authoring thresholds and buffer budgets stay on the CPU. These functions only
//! evaluate size / fade math at the *actual* internal render resolution.
//!
//! Do not treat subpixel *width* as a reason to drop skyline *height*.

struct LodThresholds {
    near_m: f32,
    mid_m: f32,
    card_m: f32,
    near_density: f32,
    mid_density: f32,
    card_density: f32,
    min_height_px: f32,
}

fn projected_height_px(
    height_m: f32,
    distance_m: f32,
    view_height_px: f32,
    fov_y_radians: f32,
) -> f32 {
    let dist = max(distance_m, 1e-3);
    let denom = 2.0 * tan(fov_y_radians * 0.5);
    return view_height_px * (height_m / dist) / max(denom, 1e-5);
}

fn lod_fade(distance_m: f32, start_m: f32, end_m: f32) -> f32 {
    return saturate((end_m - distance_m) / max(end_m - start_m, 1e-3));
}

fn nested_keep(rank: f32, density: f32) -> bool {
    return rank < saturate(density);
}

/// `0` near ribbon, `1` mid ribbon, `2` card, `3` culled.
fn lod_bucket(
    distance_m: f32,
    height_m: f32,
    rank: f32,
    view_height_px: f32,
    fov_y_radians: f32,
    thresholds: LodThresholds,
) -> u32 {
    let px = projected_height_px(height_m, distance_m, view_height_px, fov_y_radians);
    if (px < thresholds.min_height_px && distance_m > thresholds.card_m) {
        return 3u;
    }
    if (distance_m < thresholds.near_m && nested_keep(rank, thresholds.near_density)) {
        return 0u;
    }
    if (distance_m < thresholds.mid_m && nested_keep(rank, thresholds.mid_density)) {
        return 1u;
    }
    if (distance_m < thresholds.card_m && nested_keep(rank, thresholds.card_density)) {
        return 2u;
    }
    return 3u;
}

/// Catalog selection uses `@workgroup_size(64, 1, 1)`. Extra workgroups tile
/// onto Y when `ceil(count / 64)` would exceed the 65535-per-axis device limit.
fn catalog_select_index(gid: vec3<u32>, num_workgroups: vec3<u32>) -> u32 {
    return gid.x + gid.y * num_workgroups.x * 64u;
}

// Reject only if the entire world-space box lies beyond a side plane.
// Include variation in clip W so near-plane crossings remain conservative.
fn outside_view(clip: mat4x4<f32>, center: vec3<f32>, extent: vec3<f32>) -> bool {
    let c = (clip * vec4<f32>(center, 1.0)).xyw;
    let r = abs(clip[0].xyw)*extent.x + abs(clip[1].xyw)*extent.y + abs(clip[2].xyw)*extent.z;
    return any(abs(c.xy) > r.xy + vec2<f32>(c.z + r.z));
}
