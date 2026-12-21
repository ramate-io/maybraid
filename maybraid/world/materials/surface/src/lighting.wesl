//! Binding-free paint response shared by mesh and indirect pipelines.
fn hemisphere(normal: vec3<f32>, occlusion: f32) -> vec3<f32> {
    let sky = smoothstep(-0.65, 0.85, normal.y);
    let fill = mix(vec3<f32>(0.48, 0.59, 0.62), vec3<f32>(0.94, 1.02, 1.10), sky);
    return fill * mix(0.42, 1.0, saturate(occlusion));
}

fn painted_diffuse(cosine: f32) -> f32 {
    return (0.46 * smoothstep(-0.18, 0.28, cosine)
        + 0.54 * smoothstep(0.32, 0.82, cosine)) * 0.318309886;
}
