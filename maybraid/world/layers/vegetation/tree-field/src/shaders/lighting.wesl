//! Broad, readable surface lighting driven by the scene's actual lights.
//! Inputs are linear colours; directional and ambient radiance include exposure.

import vegetation_tree_field::shaders::shadows::{
    tree_ambient_color, tree_directional_count, tree_directional_direction,
    tree_directional_color, tree_directional_shadow,
};

fn tree_ambient(normal: vec3<f32>, occlusion: f32) -> vec3<f32> {
    let sky = smoothstep(-0.65, 0.85, normal.y);
    let hemisphere = mix(vec3<f32>(0.42, 0.48, 0.35), vec3<f32>(0.92, 0.98, 1.08), sky);
    return tree_ambient_color() * hemisphere * mix(0.28, 1.0, saturate(occlusion));
}

fn tree_wood_lit(
    albedo: vec3<f32>, normal: vec3<f32>, position: vec3<f32>, view_direction: vec3<f32>,
) -> vec3<f32> {
    let n = normalize(normal);
    let v = normalize(view_direction);
    var color = albedo * tree_ambient(n, 1.0);
    for (var i = 0u; i < tree_directional_count(); i += 1u) {
        let l = tree_directional_direction(i);
        let visibility = tree_directional_shadow(i, position, n);
        // A narrow wrap softens facets without lighting the whole back surface.
        let diffuse = saturate((dot(n, l) + 0.12) / 1.12) * 0.318309886;
        let half_vector = normalize(l + v + vec3<f32>(0.0, 1e-5, 0.0));
        let rough_glint = pow(saturate(dot(n, half_vector)), 18.0) * 0.008;
        color += tree_directional_color(i) * visibility * (albedo * diffuse + vec3<f32>(rough_glint));
    }
    return color;
}

fn tree_foliage_lit(
    albedo: vec3<f32>, normal: vec3<f32>, position: vec3<f32>, view_direction: vec3<f32>,
    occlusion: f32, transmission: f32,
) -> vec3<f32> {
    let n = normalize(normal);
    let v = normalize(view_direction);
    var color = albedo * tree_ambient(n, occlusion);
    for (var i = 0u; i < tree_directional_count(); i += 1u) {
        let l = tree_directional_direction(i);
        let visibility = tree_directional_shadow(i, position, n);
        let diffuse = saturate((dot(n, l) + 0.22) / 1.22) * 0.318309886;
        // Thin leaves transmit warm light when the sun is behind the surface.
        // Shadows attenuate transmission too; hidden canopy layers never glow.
        let back = saturate(-dot(n, l));
        let through = back * (0.35 + 0.65 * pow(saturate(dot(v, -l)), 2.0));
        let transmitted = vec3<f32>(1.04, 0.98, 0.70) * through * transmission * 0.318309886;
        let cavity = mix(0.48, 1.0, saturate(occlusion));
        color += albedo * tree_directional_color(i) * visibility * cavity * (vec3<f32>(diffuse) + transmitted);
    }
    return color;
}

fn tree_finish_color(linear_color: vec3<f32>) -> vec3<f32> {
    let color = max(linear_color, vec3<f32>(0.0));
    // HDR views use the camera's post-process tone mapping. LDR custom draws
    // need a bounded shoulder here, just as Bevy's LDR material path does.
    @if(TREE_HDR)
    return color;
    @if(!TREE_HDR)
    return color / (vec3<f32>(1.0) + color);
}
