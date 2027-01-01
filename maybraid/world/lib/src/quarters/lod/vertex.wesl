// The same transform feeds the colour, depth and shadow passes.
import bevy_pbr::render::view_transformations::position_world_to_clip;
@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::VertexOutput;
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::forward_io::VertexOutput;

fn rotate(q: vec4<f32>, p: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, p);
    return p + q.w * t + cross(q.xyz, t);
}

@vertex
fn vertex(@location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>,
          @location(2) colour: vec4<f32>, @location(3) centre: vec3<f32>,
          @location(4) size: vec3<f32>, @location(5) q: vec4<f32>) -> VertexOutput {
    var out: VertexOutput;
    out.world_position = vec4<f32>(centre + rotate(q, pos * size), 1.0);
    out.position = position_world_to_clip(out.world_position.xyz);
    @if(!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS)
    out.world_normal = normalize(rotate(q, normal / size));
    @if(VERTEX_COLORS) out.color = colour;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX) out.instance_index = 0u;
    @if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS) out.previous_world_position = out.world_position;
    @if(PREPASS_PIPELINE && UNCLIPPED_DEPTH_ORTHO_EMULATION) {
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    return out;
}
