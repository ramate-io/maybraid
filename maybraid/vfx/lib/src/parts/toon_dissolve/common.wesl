// Shared opaque mesh coverage. Recipes supply palette, mask coordinates, and noise layers.
struct SurfaceUniform {
    dissolve: vec4<f32>,
    seed: vec4<u32>,
    light: vec4<f32>,
    dark: vec4<f32>,
    mid: vec4<f32>,
    bright: vec4<f32>,
    thresholds: vec4<f32>,
    mask_from_mesh: mat4x4<f32>,
    noise: vec4<f32>,
    offset0: vec4<f32>,
    offset1: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> surface: SurfaceUniform;

// These integer avalanche constants define the shared hash, not an effect's look.
fn hash3(c: vec3<i32>, seed: u32) -> f32 {
    let q = bitcast<vec3<u32>>(c);
    var h = (q.x * 0x8da6b343u) ^ (q.y * 0xd8163841u) ^ (q.z * 0xcb1ab31fu) ^ seed;
    h = h ^ (h >> 16u);
    h = h * 0x7feb352du;
    h = h ^ (h >> 15u);
    h = h * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h & 0x00ffffffu) / 16777215.0;
}
fn value_noise(p: vec3<f32>, seed: u32) -> f32 {
    let c = vec3<i32>(floor(p));
    let t = fract(p);
    // Quintic interpolation has zero first and second derivatives at lattice boundaries.
    let f = t*t*t*(t*(t*6.0-15.0)+10.0);
    var out = 0.0;
    for (var z = 0; z < 2; z += 1) {
        for (var y = 0; y < 2; y += 1) {
            for (var x = 0; x < 2; x += 1) {
                let w = select(1.0-f, f, vec3(x,y,z) == vec3(1));
                out += hash3(c + vec3(x,y,z), seed) * w.x * w.y * w.z;
            }
        }
    }
    return out;
}
fn dissolve_noise(rest: vec3<f32>) -> f32 {
    let p = (surface.mask_from_mesh * vec4(rest, 1.0)).xyz;
    var field = 0.0;
    if surface.noise.z > 0.0 {
        field += surface.noise.z * value_noise(p * surface.noise.x + surface.offset0.xyz, surface.seed.x);
    }
    if surface.noise.w > 0.0 {
        // Fixed octave decorrelation salt; artistic frequency, weight and offset are uniforms.
        field += surface.noise.w * value_noise(p * surface.noise.y + surface.offset1.xyz, surface.seed.x ^ 0x9e3779b9u);
    }
    return field;
}
fn retained(rest: vec3<f32>) -> bool {
    if surface.dissolve.x <= 0.0 {
        return true;
    }
    if surface.dissolve.x >= 1.0 {
        return false;
    }
    return dissolve_noise(rest) > surface.dissolve.x;
}
fn clip_position(rest: vec3<f32>, index: u32) -> vec4<f32> {
    return bevy_pbr::render::view_transformations::position_world_to_clip(
        (bevy_pbr::render::mesh_functions::get_world_from_local(index) * vec4(rest, 1.0)).xyz);
}
