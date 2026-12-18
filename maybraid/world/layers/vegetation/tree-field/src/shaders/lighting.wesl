//! Broad, readable surface lighting driven by the scene's actual lights.
//! Inputs are linear colours; directional and ambient radiance include exposure.

import vegetation_shaders::wesl::shadows::{
    ambient_color, directional_count, directional_direction,
    directional_color, directional_shadow,
};

fn tree_ambient(normal: vec3<f32>, occlusion: f32) -> vec3<f32> {
    let sky = smoothstep(-0.65, 0.85, normal.y);
    let hemisphere = mix(vec3<f32>(0.48, 0.59, 0.62), vec3<f32>(0.94, 1.02, 1.10), sky);
    return ambient_color() * hemisphere * mix(0.42, 1.0, saturate(occlusion));
}

// Two broad, softly joined paint values preserve crown volume without making
// every little triangle read as a separate glossy surface.
fn tree_painted_diffuse(cosine: f32) -> f32 {
    return (0.46 * smoothstep(-0.18, 0.28, cosine)
        + 0.54 * smoothstep(0.32, 0.82, cosine)) * 0.318309886;
}

fn tree_wood_lit(
    albedo: vec3<f32>, normal: vec3<f32>, position: vec3<f32>, view_direction: vec3<f32>,
) -> vec3<f32> {
    let n = normalize(normal);
    let v = normalize(view_direction);
    var color = albedo * tree_ambient(n, 1.0);
    for (var i = 0u; i < directional_count(); i += 1u) {
        let l = directional_direction(i);
        let visibility = directional_shadow(i, position, n);
        // A narrow wrap softens facets without lighting the whole back surface.
        let diffuse = tree_painted_diffuse(dot(n, l));
        let half_vector = normalize(l + v + vec3<f32>(0.0, 1e-5, 0.0));
        let rough_glint = pow(saturate(dot(n, half_vector)), 8.0) * 0.003;
        color += directional_color(i) * visibility * (albedo * diffuse + vec3<f32>(rough_glint));
    }
    return color;
}

fn tree_foliage_lit(
    albedo: vec3<f32>, normal: vec3<f32>, position: vec3<f32>, view_direction: vec3<f32>,
    occlusion: f32, transmission: f32,
) -> vec3<f32> {
    let n = normalize(normal);
    let v = normalize(view_direction);
    // Broad skylight keeps layered foliage readable beneath enormous crowns.
    // This scales the scene's ambient radiance, so dark scenes stay dark.
    var color = albedo * tree_ambient(n, occlusion) * vec3<f32>(2.25, 2.90, 3.64);
    for (var i = 0u; i < directional_count(); i += 1u) {
        let l = directional_direction(i);
        let visibility = directional_shadow(i, position, n);
        let diffuse = tree_painted_diffuse(dot(n, l));
        // Thin leaves transmit warm light when the sun is behind the surface.
        // Shadows attenuate transmission too; hidden canopy layers never glow.
        let back = saturate(-dot(n, l));
        let alignment = saturate(dot(v, -l));
        let through = back * (0.35 + 0.65 * alignment * alignment);
        let transmitted = vec3<f32>(1.02, 0.98, 0.72) * through * transmission * 0.24;
        // Layered crowns keep their cool recesses even beyond the last
        // shadow map. The open tips retain the full sun response.
        let cavity = mix(0.20, 1.0, smoothstep(0.32, 0.95, occlusion));
        color += albedo * directional_color(i) * visibility * cavity * (vec3<f32>(1.12, 1.02, 0.85) * diffuse + transmitted);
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
