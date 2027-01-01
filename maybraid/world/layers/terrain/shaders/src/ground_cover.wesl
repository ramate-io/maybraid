// World-space drifts shared by the grass population pass and the ground
// below it. No recipe phase or camera offset can shift a patch at a seam.
struct GroundPigment {
    wash: vec3<f32>,
    rose: vec3<f32>,
    drift: f32,
}

// Off-axis bends interrupt the regular intersections of the three
// pigment waves. The soil and the planted beds share this domain.
fn ground_pigment(world: vec2<f32>, climate: vec4<f32>) -> GroundPigment {
    let bend = sin(vec2<f32>(dot(world,vec2<f32>(0.018,-0.039)),
        dot(world,vec2<f32>(0.053,0.023))));
    let p = world + 14.0 * bend + 3.7 * sin(world.yx * 0.19 + bend);
    let waves = sin(vec3<f32>(
        dot(p,vec2<f32>(0.061,0.029)),
        dot(p,vec2<f32>(-0.032,0.092)),
        dot(p,vec2<f32>(0.153,-0.071))
    ));
    let field = 0.5 + dot(waves,vec3<f32>(0.23,0.16,0.10));
    // Shared endpoints keep the terrain and the last upright clumps in
    // the same colour family. Let flowers occupy the sunniest drift tips.
    let sun = smoothstep(0.24,0.78,field);
    let steppe = mix(vec3<f32>(0.46,0.22,0.07),vec3<f32>(0.96,0.68,0.22),sun);
    let woodland = mix(vec3<f32>(0.075,0.19,0.13),vec3<f32>(0.36,0.49,0.24),sun);
    let shade = mix(vec3<f32>(0.045,0.255,0.105),vec3<f32>(0.35,0.69,0.115),sun);
    let rose = mix(vec3<f32>(0.38,0.105,0.32),vec3<f32>(1.0,0.43,0.38),field);
    let meadow = mix(vec3<f32>(0.17,0.42,0.105),vec3<f32>(0.76,0.83,0.22),sun);
    let bloom = smoothstep(0.74,0.87,field);
    let wash = climate.x * steppe + climate.y * mix(meadow,rose,bloom)
        + climate.z * shade + climate.w * woodland;
    return GroundPigment(wash, rose, field);
}

// Long seams of exposed stone cross grove and material boundaries. Both
// population and shading evaluate these in world metres, before any wind.
fn exposed_stone(p: vec2<f32>, up: f32) -> f32 {
    let scale = sin(dot(p,vec2<f32>(0.057,0.083)));
    let twist = sin(dot(p,vec2<f32>(0.161,-0.16)) + scale);
    let fold = sin(dot(p,vec2<f32>(0.019,0.037)) + 0.72 * scale);
    let vein = sin(dot(p,vec2<f32>(0.113,-0.068)) + 1.7 * fold + 0.84 * twist);
    let seam = sin(dot(p,vec2<f32>(0.247,0.114)) + vein + 1.94 * scale);
    let field = 0.47 * fold + 0.30 * vein + 0.23 * seam;
    let slope = 1.0 - smoothstep(0.60,0.98,up);
    return smoothstep(0.44,0.86,field + 0.57 * slope);
}
