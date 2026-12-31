import package::laser_strokes::{stroke, hash};
import bevy_pbr::render::{
    mesh_functions::get_tag,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

struct Beam {
    start: vec4<f32>,  // muzzle, radius
    end: vec4<f32>,    // endpoint, age
    ink: vec4<f32>,    // linear color, family
    accent: vec4<f32>, // linear color, seed
    brush: vec4<f32>,  // strands, turns/m, pulse Hz, turbulence
    state: vec4<f32>,  // remaining life, contact
    history: array<vec4<f32>, 8>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<storage, read> beams: array<Beam>;

struct Input {
    @builtin(instance_index) instance: u32,
    @location(0) strip: vec3<f32>,
}
struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) shape: vec3<f32>, // brush coordinates and hot core fraction
}

@vertex
fn vertex(input: Input) -> Varyings {
    let beam = beams[get_tag(input.instance)];
    let side = input.strip.y;
    let id = u32(input.strip.z + 0.5);
    let family = u32(beam.ink.w);
    let folded = family == 5u && id == 3u;
    let u = select(input.strip.x, 1.0 - abs(2.0 * input.strip.x - 1.0), folded);
    let seed = beam.accent.w;
    let age = beam.end.w;
    let clock = age * beam.brush.z;
    let life = beam.state.x;
    let bolt = beam.state.z > 0.5;
    let tail = select(1.0, smoothstep(0.0, 1.0, u), bolt);
    let radius = beam.start.w;
    let delta = beam.end.xyz - beam.start.xyz;
    let len = max(length(delta), 0.0001);
    let axis = delta / len;
    let right = view.world_from_view[0].xyz;
    let up = view.world_from_view[1].xyz;
    let perpendicular = cross(view.world_position - beam.start.xyz, axis);
    let normal = normalize(select(perpendicular, up, dot(perpendicular, perpendicular) < 0.00001));
    let d = u * len;
    // Avoid spatial aliasing on long-range rolls with a fixed strip budget.
    let turns = min(d * beam.brush.y, u * 12.0);
    let center = beam.start.xyz + delta * u;
    let clip = position_world_to_clip(center);
    let pixel = 2.0 * abs(clip.w) / (view.viewport.w * view.clip_from_view[1][1]);
    let detail = smoothstep(0.35, 2.0, radius / max(pixel, 0.00001));
    let phase = 6.2831853 * (turns - clock) + seed;
    let pulse = max(sin(phase), 0.0);
    let taper = smoothstep(0.0, 0.11, min(u, 1.0-u));
    var world = center;
    var tint = beam.ink.rgb;
    var opacity = life;
    var hot = 0.0;
    var x = 0.0;
    if id == 0u {
        let head = 1.0 - smoothstep(0.0, 9.0 * radius, len - d);
        let width = select(1.55, 1.0, family == 0u) + 0.36 * pulse * pulse + head * 0.5;
        let dissolve = smoothstep(0.0, 0.45, life - 0.35 * hash(floor(u * 64.) + seed));
        world += normal * side * max(radius * width, pixel * 1.75) * dissolve * tail;
        // The same wave traverses the core in both palette modes.
        // In solid mode the two pigments are identical.
        tint = mix(tint, beam.accent.rgb, 0.86 * pulse * pulse);
        hot = (0.16 + 0.09 * pulse + head * 0.12) * life;
        opacity *= life * tail;
    } else if id <= 3u {
        let lane = f32(id);
        if lane > beam.brush.x || detail <= 0.0 {
            world = center;
            opacity = 0.0;
        } else {
            let s = stroke(family, lane, turns, clock, seed, floor(u * 128.0 + 0.5));
            let grow = min(len / (radius * 14.0), 1.0);
            let mirror = select(1.0, -1.0, folded && input.strip.x > 0.5);
            let offset = s.x * mirror * beam.brush.w * (2.0 - life);
            if family == 1u {
                let angle = phase + 2.0944 * lane + sin(phase * 0.42 + seed + clock) * 0.8;
                world += cross(axis, normal) * cos(angle) * 3.7 * radius * taper * grow;
            }
            world += normal * (offset + side * s.y) * radius * taper * grow;
            tint = mix(tint, beam.accent.rgb, s.w);
            opacity *= s.z * detail * taper * tail;
            hot = select(0.03, 0.24, family == 3u);
            if family == 4u { hot = -0.08; }
        }
    } else if id <= 7u {
        let i = (id - 4u) * 2u;
        let a = beam.history[i];
        let b = beam.history[i+1u];
        world = mix(a.xyz, b.xyz, u) + normal * side * radius * 1.2 * taper * a.w * detail;
        opacity *= 0.48 * a.w * taper;
        tint = mix(beam.accent.rgb, tint, b.w);
    } else if id <= 9u {
        let muzzle = id == 8u;
        if bolt && muzzle { opacity = 0.0; }
        let flash = 1.0 - smoothstep(0.0, 0.14, age);
        let strength = select(1.1 + beam.state.y + 0.17 * sin(clock * 10.), 0.75 + 1.6 * flash, muzzle);
        x = u * 2.0 - 1.0;
        let point = select(beam.end.xyz, beam.start.xyz, muzzle);
        world = point + (right * x + up * side) * radius * strength * 2.4 * life;
        hot = 0.18;
    } else {
        // Disjoint quads. Each mote wraps at zero opacity and never needs a particle record.
        let k = f32(id) + seed;
        let r = hash(k);
        let t = fract(r + clock * (0.32 + 0.28 * hash(k + 34.0)));
        let flicker = 4.0 * t * (1.0 - t);
        let scatter = (hash(k + 17.0) - 0.5) * select(9.0, 16.0, family == 2u);
        let impact = id < 19u && beam.state.y > 0.5;
        let along = select(fract(hash(k + 41.0) * 0.67 + 0.33 * t) * len, len - 4.5 * radius * t, impact);
        let drift = select(scatter * t, scatter * t * 2.0, impact);
        x = u * 2.0 - 1.0;
        let span = select(1.4, 0.42, family == 2u || impact);
        let size = radius * flicker * detail * life * min(len, 1.0);
        world = beam.start.xyz + axis * max(along, 0.0) + normal * drift * radius
            + (axis * x * span + normal * side * 0.23) * size;
        tint = mix(tint, beam.accent.rgb, r);
        hot = 0.32;
        opacity *= flicker * detail;
    }
    return Varyings(position_world_to_clip(world), vec4<f32>(tint, opacity), vec3<f32>(x, side, hot));
}

// One analytic brush falloff for every strip and mote. Pigmented edges retain
// contrast on sunlit surfaces. No scene texture, noise lookup or bloom pass.
@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let r = length(in.shape.xy);
    let hot = in.shape.z;
    let light = (1.0 - smoothstep(hot * 0.45, hot + 0.18, r)) * saturate(hot * 6.5 + 0.55);
    let edge = 1.0 - smoothstep(hot, 1.0, r);
    let ink = in.color.rgb * (0.48 + 1.15 * edge);
    let rgb = mix(ink, vec3<f32>(1.7) + ink, light);
    return vec4<f32>(rgb, in.color.a * edge);
}
