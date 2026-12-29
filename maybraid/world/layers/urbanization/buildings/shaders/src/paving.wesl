// Unit patch, 10 by 10 dressed stones. Same displacement in the color,
// motion, depth and directional shadow passes. See PavingPatch::stone.
import bevy_pbr::render::{mesh_functions, view_transformations::position_world_to_clip};
@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};

@vertex
fn vertex(input: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let i = input.instance_index;
    let v = decompress_vertex(input, i);
    let xz = (v.uv + 0.5 + v.position.xz * 0.97) * 0.1 - 0.5;
    let local = vec4<f32>(xz.x, v.position.y, xz.y, 1.0);
    let model = mesh_functions::get_world_from_local(i);
    out.world_position = mesh_functions::mesh_position_local_to_world(model, local);
    out.position = position_world_to_clip(out.world_position.xyz);
    out.uv = v.uv;
    // All normals are axis aligned, so the local shrink leaves them unchanged.
    @if(!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, i);
    @if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
    out.previous_world_position = mesh_functions::mesh_position_local_to_world(
        mesh_functions::get_previous_world_from_local(i), local);
    @if(PREPASS_PIPELINE && UNCLIPPED_DEPTH_ORTHO_EMULATION) {
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = i;
    return out;
}
