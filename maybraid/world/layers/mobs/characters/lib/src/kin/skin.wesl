import bevy_pbr::render::{mesh_functions, view_transformations::position_world_to_clip};

// Each MeshTag addresses the first matrix in this character's palette.
@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<storage, read> palettes: array<mat4x4<f32>>;

struct SkinVertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) joints: vec4<u32>,
    @location(3) weights: vec4<f32>,
}

struct Painted {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn vertex(v: SkinVertex) -> Painted {
    let i = mesh_functions::get_tag(v.instance) + v.joints;
    let p = vec4(v.position, 1.0);
    var local = (palettes[i.x] * p) * v.weights.x;
    if v.weights.y > 0.0 { local += (palettes[i.y] * p) * v.weights.y; }
    if v.weights.z > 0.0 { local += (palettes[i.z] * p) * v.weights.z; }
    if v.weights.w > 0.0 { local += (palettes[i.w] * p) * v.weights.w; }
    let world = mesh_functions::get_world_from_local(v.instance) * local;
    var out: Painted;
    out.clip = position_world_to_clip(world.xyz);
    out.color = v.color;
    // A modular vertex stores (light, shadow, rim, dye + 2). Each
    // character packs eight linear dyes after the 20 joint transforms.
    if v.color.a >= 2.0 {
        let channel = u32(v.color.a) - 2u;
        let at = mesh_functions::get_tag(v.instance) + 20u + channel / 4u;
        let pigment = palettes[at][channel % 4u].xyz;
        let wash = pigment * v.color.r + vec3(0.025,0.013,0.041) * v.color.g
                 + vec3(0.068,0.039,0.014) * v.color.b;
        out.color = vec4(clamp(wash, vec3(0.0), vec3(1.0)), 1.0);
    }
    return out;
}

@fragment
fn fragment(v: Painted) -> @location(0) vec4<f32> {
    return v.color;
}
