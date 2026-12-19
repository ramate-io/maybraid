// Shared lighting for the grass and bare-ground terrain passes.
import bevy_core_pipeline::tonemapping::tone_mapping;
import bevy_pbr::prepass::utils::prepass_depth;
import bevy_pbr::render::mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT;
import bevy_pbr::render::mesh_view_bindings::{lights, view};
import bevy_pbr::render::mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT;
import bevy_pbr::render::pbr_functions as fns;
import bevy_pbr::render::pbr_types::PbrInput;
@if(DISTANCE_FOG)
import bevy_pbr::render::mesh_view_bindings::fog;

const LUMA: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);

// Bevy evaluates visibility inside apply_pbr_lighting. Compare its result
// with the sun's diffuse contribution to find deep shade without sampling
// the cascades again. Albedo and slope cancel out for sunlit ground.
struct GroundLight {
    lit: vec3<f32>,
    shade: f32,
}

fn terrain_shade(surface: PbrInput, lit: vec3<f32>) -> GroundLight {
    if ((surface.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) == 0u) {
        return GroundLight(lit, 0.0);
    }
    // The unshadowed fill can precede the sun in the light array.
    var far_bound = 0.0;
    var irradiance = vec3<f32>(0.0);
    for (var i = 0u; i < lights.n_directional_lights; i += 1u) {
        let light = &lights.directional_lights[i];
        if (((*light).flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
            if ((*light).num_cascades > 0u) {
                far_bound = max(far_bound, (*light).cascades[(*light).num_cascades - 1u].far_bound);
            }
            let cosine = saturate(dot(surface.N, (*light).direction_to_light));
            irradiance += (*light).color.rgb * cosine;
        }
    }
    let diffuse = surface.material.base_color.rgb * irradiance / 3.14159265;
    let sunlight = dot(diffuse, LUMA) * view.exposure;
    if (sunlight <= 1e-5) {
        return GroundLight(lit, 0.0);
    }
    // Bevy stops sampling at the last split. In that interval restore the
    // missing diffuse light and relax the painted shade tint together.
    // This estimate uses the existing lighting result, with no extra PCF.
    let shade = 1.0 - smoothstep(0.35, 0.85, dot(lit, LUMA) / sunlight);
    if (far_bound > 0.0) {
        let depth = -(view.view_from_world * surface.world_position).z;
        if (depth > 0.72 * far_bound && depth < far_bound) {
            let fade = smoothstep(0.72 * far_bound, far_bound, depth);
            let fill = max(diffuse * view.exposure - lit, vec3<f32>(0.0));
            return GroundLight(lit + fill * shade * fade, shade * (1.0 - fade));
        }
    }
    return GroundLight(lit, shade);
}

fn with_distance_fog(color: vec3<f32>, surface: PbrInput) -> vec4<f32> {
    @if(DISTANCE_FOG)
    return fns::apply_fog(
        fog, vec4<f32>(color, 1.0), surface.world_position.xyz,
        view.world_position.xyz, surface.frag_coord.xy,
    );
    @if(!DISTANCE_FOG)
    return vec4<f32>(color, 1.0);
}

fn depth_edge_laplacian(pos: vec4<f32>, strength: f32) -> f32 {
    let d0 = prepass_depth(pos, 0);
    let dR = prepass_depth(pos + vec4<f32>( 1.0,  0.0, 0.0, 0.0), 0);
    let dL = prepass_depth(pos + vec4<f32>(-1.0,  0.0, 0.0, 0.0), 0);
    let dU = prepass_depth(pos + vec4<f32>( 0.0,  1.0, 0.0, 0.0), 0);
    let dD = prepass_depth(pos + vec4<f32>( 0.0, -1.0, 0.0, 0.0), 0);
    let lap = abs((dR + dL + dU + dD) - (4.0 * d0));
    let scale = max(0.05, abs(1000.0 * d0));
    return saturate((lap / scale) * strength);
}

fn terrain_lighting(surface: PbrInput, style: vec4<f32>) -> vec4<f32> {
    let ground = terrain_shade(surface, fns::apply_pbr_lighting(surface).rgb);
    let shade = ground.shade;
    let edge_ink = saturate(depth_edge_laplacian(surface.frag_coord, style.y) * 1000.0);
    let edge_intensity = mix(1.0, saturate(style.z), edge_ink);

    // Cool both layers before fog so the atmosphere keeps its own color.
    let tint = mix(vec3<f32>(1.0), vec3<f32>(0.64, 0.93, 1.36), shade);
    let shaded = with_distance_fog(ground.lit * tint * edge_intensity, surface);
    let toned = tone_mapping(shaded, view.color_grading);

    // Keep the daylight palette readable in shade without washing out shadows.
    // A fully unlit material still shows the untouched palette.
    let lit_mix = saturate(style.w);
    let palette = surface.material.base_color.rgb * mix(vec3<f32>(1.0), tint * 0.70, shade * lit_mix);
    let unlit = with_distance_fog(palette * edge_intensity, surface);
    let day = saturate((dot(lights.ambient_color.rgb, LUMA) - 15.0) / 500.0);
    let final_color = mix(unlit.rgb * mix(0.16, 1.0, day), toned.rgb, lit_mix);
    return vec4<f32>(final_color, 1.0);
}
