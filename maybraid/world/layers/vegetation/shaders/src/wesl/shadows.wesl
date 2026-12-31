//! Minimal native Bevy directional cascade sampling for descriptor vegetation.
//! Shares Bevy's shadow textures, light uniforms, biases, and cascade transitions.
import bevy_render::view::View;
import bevy_pbr::render::mesh_view_types::{
    Lights, DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    Fog, FOG_MODE_OFF, FOG_MODE_LINEAR, FOG_MODE_EXPONENTIAL,
    FOG_MODE_EXPONENTIAL_SQUARED, FOG_MODE_ATMOSPHERIC,
};
import bevy_pbr::render::fog::{
    linear_fog, exponential_fog, exponential_squared_fog, atmospheric_fog,
};

@group(1) @binding(0) var<uniform> camera: View;
@group(1) @binding(1) var<uniform> lights: Lights;
@group(1) @binding(2) var directional_depth: texture_depth_2d_array;
@group(1) @binding(3) var directional_compare: sampler_comparison;
@group(1) @binding(4) var<uniform> distance_fog: Fog;

fn directional_count() -> u32 { return lights.n_directional_lights; }

// Index the resident uniform in place. Copying the full light before a
// dynamic cascade lookup can materialize every matrix per fragment.
fn has_cascades(index: u32) -> bool {
    let light = &lights.directional_lights[index];
    return ((*light).flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u && (*light).num_cascades > 0u;
}

// Single-sun surfaces can skip unshadowed fills without sampling a second light.
fn sun_index() -> u32 {
    if (lights.n_directional_lights <= 1u) { return 0u; }
    for (var i = 0u; i < lights.n_directional_lights; i += 1u) {
        if (has_cascades(i)) { return i; }
    }
    return 0u;
}

fn directional_direction(index: u32) -> vec3<f32> {
    if (index >= lights.n_directional_lights) { return vec3<f32>(0.0, 1.0, 0.0); }
    return lights.directional_lights[index].direction_to_light;
}

fn directional_color(index: u32) -> vec3<f32> {
    if (index >= lights.n_directional_lights) { return vec3<f32>(0.0); }
    return lights.directional_lights[index].color.rgb * camera.exposure;
}

fn ambient_color() -> vec3<f32> {
    return lights.ambient_color.rgb * camera.exposure;
}

fn cascade_shadow(light_index: u32, index: u32, world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let light = &lights.directional_lights[light_index];
    let cascade = &(*light).cascades[index];
    let offset = world + normal * ((*light).shadow_normal_bias * (*cascade).texel_size)
        + (*light).direction_to_light * (*light).shadow_depth_bias;
    let clip = (*cascade).clip_from_world * vec4<f32>(offset, 1.0);
    let ndc = clip.xyz / clip.w;
    if (clip.w <= 0.0 || any(ndc.xy < vec2<f32>(-1.0)) || ndc.z < 0.0
        || any(ndc > vec3<f32>(1.0))) { return 1.0; }
    let uv = ndc.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    // Hardware 2x2 comparison PCF, same reverse-Z depth convention as Bevy.
    return textureSampleCompareLevel(directional_depth, directional_compare, uv,
        i32((*light).depth_texture_base_index + index), ndc.z);
}

fn directional_shadow(light_index: u32, world: vec3<f32>, normal: vec3<f32>) -> f32 {
    @if(WORLD_NO_RECEIVE) return 1.0;
    if (light_index >= lights.n_directional_lights || !has_cascades(light_index)) { return 1.0; }
    let light = &lights.directional_lights[light_index];
    let depth = -(camera.view_from_world * vec4<f32>(world, 1.0)).z;
    var index = 0u;
    loop {
        if (index >= (*light).num_cascades) { return 1.0; }
        if (depth < (*light).cascades[index].far_bound) { break; }
        index += 1u;
    }
    var visibility = cascade_shadow(light_index, index, world, normal);
    if (index + 1u < (*light).num_cascades) {
        let far = (*light).cascades[index].far_bound;
        let near = (1.0 - (*light).cascades_overlap_proportion) * far;
        if (depth >= near) {
            visibility = mix(visibility, cascade_shadow(light_index, index + 1u, world, normal),
                saturate((depth - near) / max(far - near, 1e-5)));
        }
    } else {
        let far = (*light).cascades[index].far_bound;
        visibility = mix(visibility, 1.0, smoothstep(0.72 * far, far, depth));
    }
    return visibility;
}

// Apply after exposure-scaled surface lighting and before tone mapping. Use the
// native Bevy fog formulas and camera settings, including shadowed directional
// inscattering. Views without DistanceFog bind the native mode-Off uniform.
fn apply_fog(linear_color: vec3<f32>, world_position: vec3<f32>) -> vec3<f32> {
    @if(WORLD_NO_FOG) return linear_color;
    if (distance_fog.mode == FOG_MODE_OFF) { return linear_color; }
    let view_to_world = world_position - camera.world_position;
    let distance = length(view_to_world);
    @if(!WORLD_REFERENCE)
    if (distance_fog.mode == FOG_MODE_LINEAR && distance <= distance_fog.be.x
        && distance_fog.be.y > distance_fog.be.x) { return linear_color; }
    let direction = view_to_world / max(distance, 1e-5);
    var scattering = vec3<f32>(0.0);
    if (distance_fog.directional_light_color.a > 0.0) {
        for (var i = 0u; i < lights.n_directional_lights; i += 1u) {
            let contribution = pow(
                max(dot(direction, lights.directional_lights[i].direction_to_light), 0.0),
                distance_fog.directional_light_exponent,
            ) * directional_color(i);
            scattering += contribution * directional_shadow(i, world_position, -direction);
        }
    }
    let input_color = vec4<f32>(linear_color, 1.0);
    if (distance_fog.mode == FOG_MODE_LINEAR) {
        return linear_fog(distance_fog, input_color, distance, scattering).rgb;
    } else if (distance_fog.mode == FOG_MODE_EXPONENTIAL) {
        return exponential_fog(distance_fog, input_color, distance, scattering).rgb;
    } else if (distance_fog.mode == FOG_MODE_EXPONENTIAL_SQUARED) {
        return exponential_squared_fog(distance_fog, input_color, distance, scattering).rgb;
    } else if (distance_fog.mode == FOG_MODE_ATMOSPHERIC) {
        return atmospheric_fog(distance_fog, input_color, distance, scattering).rgb;
    }
    return linear_color;
}
