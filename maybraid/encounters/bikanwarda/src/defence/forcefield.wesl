import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_core_pipeline::tonemapping::tone_mapping;

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> timing: vec4<f32>;

fn jitter(cell: vec2<f32>) -> f32 {
    return fract(sin(dot(cell, vec2<f32>(43.37, 127.1))) * 43758.5453);
}

fn soft_stroke(distance: f32, core: f32, edge: f32) -> f32 {
    return 1.0 - smoothstep(core, edge, abs(distance));
}

// The falling flowers use sparse five-lobed stamps that slowly turn as they descend.
fn blossoms(uv: vec2<f32>, age: f32) -> f32 {
    let grid = vec2<f32>(uv.x * 56.0, uv.y * 30.0 - age * 1.8);
    let cell = floor(grid);
    let seed = jitter(cell);
    let offset = vec2<f32>(
        0.26 * (jitter(cell + vec2<f32>(2.0, 13.0)) - 0.5),
        0.26 * (jitter(cell + vec2<f32>(9.0, 7.0)) - 0.5),
    );
    let point = (fract(grid) - 0.5 - offset) * vec2<f32>(1.6, 1.0);
    let theta = atan2(point.y, point.x) + seed * 6.283185 - age * 1.35;
    let petal_edge = (0.125 + 0.063 * cos(5.0 * theta)) * (0.8 + 0.5 * seed);
    let flower = 1.0 - smoothstep(petal_edge - 0.025, petal_edge + 0.023, length(point));
    return flower * smoothstep(0.63, 0.78, seed);
}

// Red discharges follow a stepped trunk with thinner forked branches.
fn lightning(uv: vec2<f32>, age: f32) -> f32 {
    let columns = uv.x * 19.0;
    let id = floor(columns);
    let x = fract(columns) - 0.5;
    let y = uv.y * 13.0;
    let node = floor(y);
    let progress = fract(y);
    let beat = age * 1.7 + jitter(vec2<f32>(id, 42.0)) * 2.0;
    let frame = floor(beat);
    let a = jitter(vec2<f32>(node, id + frame * 11.0));
    let b = jitter(vec2<f32>(node + 1.0, id + frame * 11.0));
    let trunk = (mix(a, b, progress) - 0.5) * 0.46;
    let side = select(-1.0, 1.0, a > 0.5);
    let fork = trunk + side * progress * (0.2 + 0.14 * a);
    let spine = soft_stroke(x - trunk, 0.012, 0.042);
    let branches = soft_stroke(x - fork, 0.007, 0.025) * (1.0 - progress);
    let span = 0.5 + 0.5 * cos((uv.y - a * 0.4) * 17.0);
    let flash = (1.0 - smoothstep(0.05, 0.47, fract(beat))) * span;
    return max(spine, branches) * flash;
}

// Soft mint envelopes and narrow white cores echo the God Beam's moving streaks.
fn beam(uv: vec2<f32>, age: f32) -> vec2<f32> {
    let lane = uv.x * 9.0 + 1.2 * uv.y;
    let id = floor(lane);
    let seed = jitter(vec2<f32>(id, 17.0));
    let center = 0.44 + 0.085 * sin(uv.y * 19.0 + age * 3.1 + seed * 6.0);
    let distance = fract(lane) - center;
    let travel = fract(uv.y * 1.65 - age * (0.63 + seed * 0.29) + seed);
    let pulse = smoothstep(0.0, 0.12, travel) * (1.0 - smoothstep(0.24, 0.62, travel));
    return vec2<f32>(
        soft_stroke(distance, 0.025, 0.14),
        soft_stroke(distance, 0.008, 0.031),
    ) * pulse;
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let uv = mesh.uv;
    let age = timing.x;
    let normal = normalize(mesh.world_normal);
    let toward_view = normalize(view.world_position.xyz - mesh.world_position.xyz);
    let rim = pow(1.0 - abs(dot(normal, toward_view)), 2.8);
    let latitude = smoothstep(0.03, 0.12, uv.y) * (1.0 - smoothstep(0.88, 0.97, uv.y));
    let petal = blossoms(uv, age) * latitude;
    let bolt = lightning(uv, age) * latitude;
    let ray = beam(uv, age) * latitude;
    let wake = smoothstep(0.0, 0.23, age);
    let fade = 1.0 - smoothstep(timing.y - 0.40, timing.y, age);
    let energy = 0.44 + 0.56 * wake * fade;

    let base_alpha = 0.025 + rim * 0.26;
    let petal_alpha = petal * 0.64;
    let bolt_alpha = bolt * 0.84;
    let beam_alpha = ray.x * 0.29 + ray.y * 0.40;
    let total_alpha = base_alpha + petal_alpha + bolt_alpha + beam_alpha;
    let color = (
        vec3<f32>(0.09, 0.78, 0.53) * base_alpha
        + vec3<f32>(2.40, 0.96, 0.36) * petal_alpha
        + vec3<f32>(2.25, 0.048, 0.064) * bolt_alpha
        + vec3<f32>(0.27, 1.95, 1.44) * ray.x * 0.29
        + vec3<f32>(1.15, 2.20, 1.82) * ray.y * 0.40
    ) / total_alpha;
    let mapped = tone_mapping(vec4<f32>(color, 1.0), view.color_grading);
    return vec4<f32>(mapped.rgb, min(total_alpha, 0.88) * energy);
}
