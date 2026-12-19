// World-space drifts shared by the grass population pass and the ground
// below it. No recipe phase or camera offset can shift a patch at a seam.
struct GroundPigment {
    wash: vec3<f32>,
    rose: vec3<f32>,
    drift: f32,
}

fn ground_pigment(p: vec2<f32>, climate: vec4<f32>) -> GroundPigment {
    let waves = sin(vec3<f32>(
        dot(p,vec2<f32>(0.061,0.029)),
        dot(p,vec2<f32>(-0.032,0.092)),
        dot(p,vec2<f32>(0.153,-0.071))
    ));
    let field = 0.5 + dot(waves,vec3<f32>(0.23,0.16,0.10));
    let jade = mix(vec3<f32>(0.055,0.54,0.58),vec3<f32>(0.62,0.91,0.13),smoothstep(0.31,0.68,field));
    let bloom = smoothstep(0.60,0.74,field);
    let rose = mix(vec3<f32>(0.70,0.035,0.21),vec3<f32>(1.0,0.23,0.47),field);
    let meadow = mix(jade,rose,bloom);
    let wash = climate.x * vec3<f32>(0.76,0.48,0.12) + climate.y * meadow
        + climate.z * mix(vec3<f32>(0.05,0.46,0.47),jade,0.45)
        + climate.w * vec3<f32>(0.16,0.57,0.49);
    return GroundPigment(wash, rose, field);
}
