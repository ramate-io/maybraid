//---------------------------------------------------------
// Opaque core and translucent, cooling wake.
// Pose and scale live on Transform. Flight is object +Y.
//---------------------------------------------------------

import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::forward_io::{Vertex, decompress_vertex};

import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::mesh_view_bindings::globals;


@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> base_color: vec4<f32>;

const FIREBALL_RADIUS: f32 = 1.18;
const TAIL: f32 = 0.7;

fn hash13(p: vec3<f32>) -> f32 {
    let p3 = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    let d = dot(p3, p3.yzx + vec3<f32>(33.33, 33.33, 33.33));
    return fract((p3.x + p3.y) * p3.z + d);
}

fn value_noise_3d(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f0 = fract(p);
    let f = f0 * f0 * (vec3<f32>(3.0, 3.0, 3.0) - 2.0 * f0);

    let n000 = hash13(i + vec3<f32>(0.0, 0.0, 0.0));
    let n100 = hash13(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash13(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash13(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash13(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash13(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash13(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash13(i + vec3<f32>(1.0, 1.0, 1.0));

    let nx00 = mix(n000, n100, f.x);
    let nx10 = mix(n010, n110, f.x);
    let nx01 = mix(n001, n101, f.x);
    let nx11 = mix(n011, n111, f.x);
    return mix(mix(nx00, nx10, f.y), mix(nx01, nx11, f.y), f.z);
}

fn displace_local(local: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let t = globals.time;
    let boil = value_noise_3d(local * 2.2 + vec3<f32>(t * 1.7, 0., -t));
    var p = local + normal * ((boil - 0.5) * 0.43);
    if p.y > 0.0 {
        let r = length(p);
        if r > 1e-4 {
            p = mix(p, normalize(p) * FIREBALL_RADIUS, 0.36);
        }
        return p;
    }
    let aft = saturate(-p.y / FIREBALL_RADIUS);
    p.y -= aft * aft * TAIL;
    let pinch = 1.0 - aft * 0.67;
    p.x *= pinch;
    p.z *= pinch;
    return p;
}

struct Flame {
    @builtin(position) position:vec4<f32>,
    @location(0) world_position:vec3<f32>,
    @location(1) world_normal:vec3<f32>,
    @location(2) uv:vec2<f32>,
    @location(3) width:f32,
}

@vertex
fn vertex(packed:Vertex)->Flame {
    let v=decompress_vertex(packed,packed.instance_index);
    let world=mesh_functions::get_world_from_local(v.instance_index);
    var out:Flame;
    let p=displace_local(v.position,v.normal);
    out.world_position=(world*vec4<f32>(p,1.)).xyz;
    out.world_normal=mesh_functions::mesh_normal_local_to_world(v.normal,v.instance_index);
    out.position=position_world_to_clip(out.world_position);
    out.width=length(world[0].xyz);
    out.uv=v.uv;
    return out;
}

@fragment
fn fragment(mesh: Flame) -> @location(0) vec4<f32> {
    let n = normalize(mesh.world_normal);
    let v = normalize(view.world_position.xyz - mesh.world_position.xyz);
    let facing = saturate(dot(n, v));
    // Curl the surface bands back from the white centre toward a burnt edge.
    let h = mesh.uv.y;
    let a = mesh.uv.x*6.283185 + h*4. - globals.time*3.1;
    let p = vec3<f32>(cos(a),sin(a),h*3.8+globals.time*4.5);
    let wave = value_noise_3d(p*2.1) + 0.31*value_noise_3d(p*5.);
    let heat = 0.65*facing + 0.54*wave + 0.095*cos(4.*a+5.*wave);
    let shell = mix(vec3<f32>(0.36,0.024,0.008),base_color.rgb,smoothstep(0.27,0.6,heat));
    let gold = mix(shell,vec3<f32>(1.62,0.62,0.046),smoothstep(0.61,0.67,heat));
    let core = mix(gold,vec3<f32>(2.6,1.96,0.64),smoothstep(0.79,0.87,heat));
    if base_color.w<0.9 {
        // Bank the flame into darker smoke as the damaging trail thins.
        let width=mesh.width;
        let fire=smoothstep(0.37,0.88,width+0.32*wave-0.18);
        let pigment=mix(vec3<f32>(0.15,0.045,0.019),mix(base_color.rgb,core,fire),fire);
        return vec4<f32>(pigment,base_color.w*smoothstep(0.04,0.46,width)*smoothstep(0.31,0.78,heat));
    }
    return vec4<f32>(core,1.);
}
