// 64 bytes, matches gpu::encode. Axis contains the planar strike and dip rotors.
struct Rock {
    center_kind: vec4<f32>,
    half_seed: vec4<f32>,
    axis: vec4<f32>,
    // Mineral tone, water level (-1e20 on dry ground), debug owner hue, lowest sampled support.
    pigment: vec4<f32>,
}

struct Camera {
    clip: mat4x4<f32>,
    eye_height: vec4<f32>,
    projection: vec4<f32>,
}

fn rotate(p: vec2<f32>, axis: vec2<f32>) -> vec2<f32> {
    return p.x * axis + p.y * vec2<f32>(-axis.y,axis.x);
}
