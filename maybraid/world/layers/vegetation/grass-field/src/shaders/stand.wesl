//! Tags shared by the residency, selection and rendering passes.
//! Physical stiffness is in [0,1]. Preserve the 80-byte descriptor ABI by
//! biasing that channel for generated sites. Decode before wind and parting.
const POPULATION_BIAS: f32 = 2.0;
const HABITAT_MARK: f32 = 4.0;

// Instance lists use bit 31 for expanded tufts. Bit 30 with bit 31 clear
// identifies a distant ground stroke with an unexpanded site address.
const GROUND_STROKE: u32 = 0x40000000u;

const FADE_START: f32 = 0.80;

// (ground wash, first upright card). Only the spear and reed forms of
// generated beds trade some of the wash for one longer-lived silhouette.
// Stable per-site ranks spread the final fade across the outer ring.
fn bed_ranges(form: f32, rank: f32, drop: f32, limit: f32) -> vec2<f32> {
    if (form >= 4.0 && form < 12.0 && limit > drop) {
        return vec2<f32>(drop * 0.68, mix(limit, drop, rank));
    }
    return vec2<f32>(drop);
}

fn stroke_radius(spread: f32, distance_m: f32, drop_m: f32) -> f32 {
    let far = 1.0 - smoothstep(drop_m * FADE_START, drop_m, distance_m);
    return clamp(spread * 1.32, 1.5, 3.1) * smoothstep(12.0, 34.0, distance_m) * far;
}

// Thin a stable prefix within each bed. Fade towards the next template's
// expected count, then leave the ground stroke and a few prominent tips.
fn bed_lanes(band: u32, d: f32, breaks: vec3<f32>, density: vec3<f32>) -> f32 {
    let full = vec3<f32>(64.0,16.0,4.0)*saturate(density);
    if (band == 0u) {
        return mix(full.x,full.y,smoothstep(breaks.x*0.5,breaks.x,d));
    }
    if (band == 1u) {
        return mix(full.y,full.z,smoothstep(breaks.x,breaks.y,d));
    }
    // Keep the upright silhouettes until the ground stroke starts fading.
    return full.z * (1.0 - smoothstep(max(breaks.y, breaks.z * FADE_START), breaks.z, d));
}
