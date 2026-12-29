//! Cross sections shared by contiguous tubes. The bend may cross the
//! world-up pole, so interpolate a transported reference before projecting.
import vegetation_shaders::wesl::curve::{LocalFrame, stable_frame};

fn ring_guide(word: u32) -> vec3<f32> {
    let q = vec3<u32>(word, word >> 10u, word >> 20u) & vec3<u32>(1023u);
    return vec3<f32>(q) - 511.0;
}

fn ring_frame(tangent: vec3<f32>, start: u32, end: u32, t: f32) -> LocalFrame {
    let up = vec3<f32>(0.0, 1.0, 0.0);
    if (start == 0u || dot(tangent, tangent) < 1e-12) { return stable_frame(tangent, up); }
    let along = normalize(tangent);
    let guide = mix(ring_guide(start), ring_guide(end), t);
    let projected = guide - along * dot(guide, along);
    if (dot(projected, projected) < 1e-5) { return stable_frame(tangent, up); }
    let across = normalize(projected);
    return LocalFrame(across, along, cross(across, along));
}

// Flare one side of a fork and recess its foot into the parent's tip.
// Together the axial and radial changes fit the existing 1.2x bounds.
fn collar_profile(t: f32, angle: f32, flare: f32) -> vec2<f32> {
    let falloff = 1.0 - smoothstep(0.0, 0.65, t);
    let shoulder = 0.76 + 0.24 * cos(angle);
    return vec2<f32>(1.0 + flare * shoulder * falloff, -flare * falloff);
}
