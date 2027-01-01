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
    @location(1) coverage: f32,
    @location(2) @interpolate(flat) skin: vec3<f32>,
    @location(3) waist: vec4<f32>,
    @location(4) warp: f32,
}

@vertex
fn vertex(v: SkinVertex) -> Painted {
    let tag = mesh_functions::get_tag(v.instance);
    let offset = tag & 0x7fffffffu;
    let i = offset + v.joints;
    let p = vec4(v.position, 1.0);
    var local = (palettes[i.x] * p) * v.weights.x;
    if v.weights.y > 0.0 { local += (palettes[i.y] * p) * v.weights.y; }
    if v.weights.z > 0.0 { local += (palettes[i.z] * p) * v.weights.z; }
    if v.weights.w > 0.0 { local += (palettes[i.w] * p) * v.weights.w; }
    let world = mesh_functions::get_world_from_local(v.instance) * local;
    var out: Painted;
    out.clip = position_world_to_clip(world.xyz);
    out.color = v.color;
    out.coverage = 1.0;
    out.skin = vec3(0.0);
    out.waist = vec4(0.0);
    out.warp = v.position.x;
    if v.color.a < 0.0 {
        let cloth = palettes[offset + 20u];
        out.skin = cloth[0].xyz;
        out.waist = vec4(cloth[1].xyz, v.position.y - cloth[0].w);
    }
    if (tag & 0x80000000u) != 0u {
        // The two arm chains occupy joints 9 through 14. Interpolate
        // coverage across the shoulder seam rather than moving vertices.
        out.coverage = 0.0;
        for (var k = 0u; k < 4u; k++) {
            if v.joints[k] >= 9u && v.joints[k] <= 14u {
                out.coverage += v.weights[k];
            }
        }
    }
    // A modular vertex stores (light, shadow, rim, dye + 2). Each
    // character packs eight linear dyes after the 20 joint transforms.
    if v.color.a >= 2.0 {
        let channel = u32(v.color.a) - 2u;
        let at = offset + 20u + channel / 4u;
        let pigment = palettes[at][channel % 4u].xyz;
        let wash = pigment * v.color.r + vec3(0.025,0.013,0.041) * v.color.g
                 + vec3(0.068,0.039,0.014) * v.color.b;
        out.color = vec4(clamp(wash, vec3(0.0), vec3(1.0)), 1.0);
    }
    return out;
}

@fragment
fn fragment(v: Painted) -> @location(0) vec4<f32> {
    if v.coverage < 0.5 { discard; }
    if v.color.a < 0.0 {
        // Negative alpha carries the signed hem distance. Legs are
        // centered at -5, torso at -2, outside the pigment channel range.
        let vest = v.color.a > -3.5;
        let d = v.color.a + select(5.0, 2.0, vest);
        if vest && v.waist.w < 0.0 {
            if v.waist.w > -0.008 { return vec4(0.68, 0.34, 0.11, 1.0); }
            return vec4(v.waist.rgb, 1.0);
        }
        if d < 0.0 { return vec4(v.skin, 1.0); }
        // A row of split lozenges worked into the hem. Keep the pattern
        // anchored to the cut through hip flexion and the walking cycle.
        let straw = vec3(0.96, 0.58, 0.20);
        let indigo = vec3(0.060, 0.033, 0.082);
        if d < 0.006 { return vec4(straw, 1.0); }
        if d < 0.038 {
            let dart = abs(fract(v.warp * 23.0 + 0.5) - 0.5);
            if dart * 3.1 + abs(d - 0.020) * 72.0 < 1.0 {
                return vec4(select(straw, vec3(0.94,0.80,0.51), d > 0.020), 1.0);
            }
            if d < 0.021 { return vec4(indigo, 1.0); }
        }
        let fold = abs(fract(v.warp * 12.0 + 0.7 * d) - 0.5);
        return vec4(v.color.rgb * (0.82 + 0.47 * fold), 1.0);
    }
    return v.color;
}
