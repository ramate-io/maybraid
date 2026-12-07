//! Minimal native Bevy directional cascade sampling for descriptor vegetation.
//! Shares Bevy's shadow textures, light uniforms, biases, and cascade transitions.
import bevy_render::view::View;
import bevy_pbr::render::mesh_view_types::Lights;

@group(1) @binding(0) var<uniform> camera: View;
@group(1) @binding(1) var<uniform> lights: Lights;
@group(1) @binding(2) var directional_depth: texture_depth_2d_array;
@group(1) @binding(3) var directional_compare: sampler_comparison;

fn tree_directional_count() -> u32 { return lights.n_directional_lights; }

fn tree_directional_direction(index: u32) -> vec3<f32> {
    if (index >= lights.n_directional_lights) { return vec3<f32>(0.0, 1.0, 0.0); }
    return lights.directional_lights[index].direction_to_light;
}

fn tree_directional_color(index: u32) -> vec3<f32> {
    if (index >= lights.n_directional_lights) { return vec3<f32>(0.0); }
    return lights.directional_lights[index].color.rgb * camera.exposure;
}

fn tree_sun_direction() -> vec3<f32> { return tree_directional_direction(0u); }
fn tree_sun_color() -> vec3<f32> { return tree_directional_color(0u); }

fn tree_ambient_color() -> vec3<f32> {
    return lights.ambient_color.rgb * camera.exposure;
}

fn tree_cascade_shadow(light_index: u32, index: u32, world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let light = lights.directional_lights[light_index];
    let cascade = light.cascades[index];
    let offset = world + normal * (light.shadow_normal_bias * cascade.texel_size)
        + light.direction_to_light * light.shadow_depth_bias;
    let clip = cascade.clip_from_world * vec4<f32>(offset, 1.0);
    let ndc = clip.xyz / clip.w;
    if (clip.w <= 0.0 || any(ndc.xy < vec2<f32>(-1.0)) || ndc.z < 0.0
        || any(ndc > vec3<f32>(1.0))) { return 1.0; }
    let uv = ndc.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    // Hardware 2x2 comparison PCF, same reverse-Z depth convention as Bevy.
    return textureSampleCompareLevel(directional_depth, directional_compare, uv,
        i32(light.depth_texture_base_index + index), ndc.z);
}

fn tree_directional_shadow(light_index: u32, world: vec3<f32>, normal: vec3<f32>) -> f32 {
    if (light_index >= lights.n_directional_lights) { return 1.0; }
    let light = lights.directional_lights[light_index];
    if ((light.flags & 1u) == 0u || light.num_cascades == 0u) { return 1.0; }
    let depth = -(camera.view_from_world * vec4<f32>(world, 1.0)).z;
    var index = 0u;
    loop {
        if (index >= light.num_cascades) { return 1.0; }
        if (depth < light.cascades[index].far_bound) { break; }
        index += 1u;
    }
    var visibility = tree_cascade_shadow(light_index, index, world, normal);
    if (index + 1u < light.num_cascades) {
        let far = light.cascades[index].far_bound;
        let near = (1.0 - light.cascades_overlap_proportion) * far;
        if (depth >= near) {
            visibility = mix(visibility, tree_cascade_shadow(light_index, index + 1u, world, normal),
                saturate((depth - near) / max(far - near, 1e-5)));
        }
    }
    return visibility;
}

fn tree_shadow(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    return tree_directional_shadow(0u, world, normal);
}
