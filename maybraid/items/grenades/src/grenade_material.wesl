// Charged enamel and bronze. All cut lines, windows, and the pin are
// geometry, so the same silhouette survives tumbling and icon capture.
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::forward_io::{Vertex, decompress_vertex};
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::pbr_types::{PbrInput, pbr_input_new};
import bevy_pbr::render::pbr_functions as fns;
import bevy_core_pipeline::tonemapping::tone_mapping;

struct GrenadeMaterialUniform {
    shell: vec4<f32>,
    brass: vec4<f32>,
    led: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> material: GrenadeMaterialUniform;

struct GrenadeVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) local_pos: vec3<f32>,
    @location(3) finish: vec2<f32>,
}

@vertex
fn vertex(packed_vertex: Vertex) -> GrenadeVertexOutput {
    let v = decompress_vertex(packed_vertex, packed_vertex.instance_index);
    var out: GrenadeVertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(v.instance_index);
    out.local_pos = v.position;
    out.finish = v.uv;
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, v.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local, vec4<f32>(v.position, 1.0),
    );
    out.position = position_world_to_clip(out.world_position.xyz);
    return out;
}

@fragment
fn fragment(
    @builtin(front_facing) is_front: bool,
    mesh: GrenadeVertexOutput,
) -> @location(0) vec4<f32> {
    var surface: PbrInput = pbr_input_new();
    surface.frag_coord = mesh.position;
    surface.world_position = mesh.world_position;
    surface.is_orthographic = view.clip_from_view[3].w == 1.0;
    surface.V = fns::calculate_view(mesh.world_position, surface.is_orthographic);
    let n = normalize(fns::prepare_world_normal(mesh.world_normal, false, is_front));
    surface.world_normal = n;
    surface.N = n;

    // A double gilt chevron follows the shoulders of each enamel scale.
    let p = mesh.local_pos;
    let azimuth = atan2(p.x, p.z + .000001);
    let edge = abs(fract(azimuth * 1.9098593 + .5) - .5);
    let seam = abs(p.y + .05) - .196 + .13 * edge;
    let line = min(abs(seam), abs(seam - .044));
    let aa = max(.0005, fwidth(line));
    let gilt = 1. - smoothstep(.006, .006 + aa, line);
    let ornament = gilt * (1. - smoothstep(.012, .045, aa));
    var paint = vec4<f32>(.024, .031, .035, .58);
    var metal = .38;
    var glow = vec3<f32>(0.);
    if mesh.finish.x > 2.5 {
        // Keep the last lamp and cap lit until the entity detonates.
        let lit = material.led.w < 0. || mesh.finish.y < max(.01, material.led.w);
        if lit {
            glow = material.led.rgb;
        }
    } else if mesh.finish.x > 1.5 {
        paint = material.brass;
        metal = .77;
    } else if mesh.finish.x > .5 {
        paint = mix(material.shell, material.brass, ornament);
        metal = mix(.13, .77, ornament);
    }
    surface.material.base_color = vec4<f32>(paint.rgb, 1.);
    surface.material.perceptual_roughness = paint.w;
    surface.material.metallic = metal;
    let lit_color = fns::apply_pbr_lighting(surface);
    // A light wash keeps the facets legible in a shadow or unlit inspector.
    let rim = pow(1. - saturate(dot(n, surface.V)), 3.);
    let wash = paint.rgb * (.18 + .17*n.y + .32*rim);
    return tone_mapping(vec4<f32>(lit_color.rgb + wash + glow, 1.), view.color_grading);
}
