//! Tags shared by the residency, selection and rendering passes.
//! Physical stiffness is in [0,1]. Preserve the 80-byte descriptor ABI by
//! biasing that channel for generated sites. Decode before wind and parting.
const POPULATION_BIAS: f32 = 2.0;
const HABITAT_MARK: f32 = 4.0;

// Instance lists use bit 31 for expanded tufts. Bit 30 with bit 31 clear
// identifies a distant ground stroke with an unexpanded site address.
const GROUND_STROKE: u32 = 0x40000000u;

fn stroke_radius(spread: f32, distance_m: f32, drop_m: f32) -> f32 {
    let far = 1.0 - smoothstep(drop_m * 0.80, drop_m, distance_m);
    return clamp(spread * 1.32, 1.5, 3.1) * smoothstep(12.0, 46.0, distance_m) * far;
}
