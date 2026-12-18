//---------------------------------------------------------
// Chico bump outs: terrain-topology displacement, profile
// interpolation, and opaque stochastic fragment dropout.
//---------------------------------------------------------

import bevy_pbr::render::forward_io::{Vertex, UncompressedVertex, decompress_vertex};
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::mesh_view_bindings::lights;
import bevy_pbr::render::pbr_functions as fns;
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_core_pipeline::tonemapping::tone_mapping;
@if(DISTANCE_FOG)
import bevy_pbr::render::mesh_view_bindings::fog;

fn with_distance_fog(color: vec4<f32>, world_position: vec3<f32>, frag_xy: vec2<f32>) -> vec4<f32> {
    @if(DISTANCE_FOG)
    return fns::apply_fog(fog, color, world_position, view.world_position.xyz, frag_xy);
    @if(!DISTANCE_FOG)
    return color;
}

struct BumpOutUniform {
    colors: array<vec4<f32>, 8>,
    noise: vec4<f32>,
    scalars: array<vec4<f32>, 8>,
    rasters: array<array<vec4<f32>, 3>, 8>,
}

const RASTER_DENSITY: u32 = 0u;
const RASTER_BITE_SIZE: u32 = 1u;
const RASTER_BITE_SIZE_DEVIATION: u32 = 2u;
const RASTER_AVERAGE_HEIGHT: u32 = 3u;
const RASTER_HEIGHT_DEVIATION: u32 = 4u;

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> bump: BumpOutUniform;

struct BumpOutVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @if(VERTEX_UVS_A)
    @location(2) uv: vec2<f32>,
    @if(VERTEX_UVS_B)
    @location(3) uv_b: vec2<f32>,
    @if(VERTEX_TANGENTS)
    @location(4) world_tangent: vec4<f32>,
    @if(VERTEX_COLORS)
    @location(5) color: vec4<f32>,
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    @location(6) @interpolate(flat) instance_index: u32,
    @if(VISIBILITY_RANGE_DITHER)
    @location(7) @interpolate(flat) visibility_range_dither: i32,
    @location(8) density: f32,
    @location(9) bite_size: f32,
    @location(10) bite_size_deviation: f32,
    @location(11) crown: f32,
}

fn hash21(p: vec2<f32>) -> f32 {
    let q = vec3<f32>(p.x, p.y, p.x) * vec3<f32>(0.1031, 0.1030, 0.0973);
    let f = fract(q);
    let d = dot(f, f.yzx + vec3<f32>(33.33));
    return fract((f.x + f.y) * f.z + d);
}

fn value_noise_2d(p: vec2<f32>, seed: f32) -> f32 {
    let i = floor(p);
    let f0 = fract(p);
    let f = f0 * f0 * (vec2<f32>(3.0) - 2.0 * f0);
    let s = vec2<f32>(seed * 17.13, seed * 31.71);
    let a = hash21(i + vec2<f32>(0.0, 0.0) + s);
    let b = hash21(i + vec2<f32>(1.0, 0.0) + s);
    let c = hash21(i + vec2<f32>(0.0, 1.0) + s);
    let d = hash21(i + vec2<f32>(1.0, 1.0) + s);
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

fn fbm_2d_3(p: vec2<f32>, seed: f32) -> f32 {
    let a = value_noise_2d(p, seed) * 0.5;
    let b = value_noise_2d(p * 2.03, seed + 19.17) * 0.25;
    let c = value_noise_2d(p * 4.11, seed + 47.31) * 0.125;
    return (a + b + c) / 0.875;
}

fn sample_row(row: vec4<f32>, x: f32) -> f32 {
    if (x < 1.0) {
        return mix(row.x, row.y, x);
    }
    return mix(row.y, row.z, x - 1.0);
}

fn sample_grid(rows: array<vec4<f32>, 3>, uv: vec2<f32>) -> f32 {
    // UV 0/1 lies halfway between this cell's center sample and its neighbor's center sample.
    // Adjacent cells carrying reciprocal neighborhoods therefore agree on their shared edge.
    let p = clamp(uv + vec2<f32>(0.5), vec2<f32>(0.0), vec2<f32>(2.0));
    if (p.y < 1.0) {
        return mix(sample_row(rows[0], p.x), sample_row(rows[1], p.x), p.y);
    }
    return mix(sample_row(rows[1], p.x), sample_row(rows[2], p.x), p.y - 1.0);
}

@vertex
fn vertex(packed_vertex: Vertex) -> BumpOutVertexOutput {
    let vertex = decompress_vertex(packed_vertex, packed_vertex.instance_index);
    var out: BumpOutVertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    var profile_uv = vec2<f32>(0.5);

    @if(VERTEX_UVS_A)
    profile_uv = vertex.uv;
    @if(VERTEX_UVS_A)
    out.uv = vertex.uv;
    @if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;

    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    );
    out.density = saturate(sample_grid(bump.rasters[RASTER_DENSITY], profile_uv));
    out.bite_size = max(sample_grid(bump.rasters[RASTER_BITE_SIZE], profile_uv), 0.01);
    out.bite_size_deviation = max(
        sample_grid(bump.rasters[RASTER_BITE_SIZE_DEVIATION], profile_uv),
        0.0,
    );
    let average_height = sample_grid(bump.rasters[RASTER_AVERAGE_HEIGHT], profile_uv);
    let height_deviation = max(
        sample_grid(bump.rasters[RASTER_HEIGHT_DEVIATION], profile_uv),
        0.0,
    );
    let displacement_noise = fbm_2d_3(
        out.world_position.xz * bump.noise.x,
        bump.noise.z,
    );
    // Crest and clearings share a world-space field at all terrain pitches.
    // Depress the edge of each stand toward the ground to break up the
    // skyline. Remain inside the CPU's height +/- deviation envelope.
    out.crown = smoothstep(0.30, 0.72, displacement_noise);
    // Match tree selection at the root, before canopy displacement. Start
    // small stands just inside the last resident ring, letting them grow
    // into the continuous horizon beyond it.
    // Standalone overlays do not opt into the playable distance cutoff.
    let radius = bump.scalars[1].w;
    var cover = 1.0;
    if (radius > 0.0) {
        let distance_m = distance(view.world_position.xyz, out.world_position.xyz);
        cover = 0.63 * smoothstep(0.89 * radius, radius, distance_m)
            + 0.37 * smoothstep(radius, 1.37 * radius, distance_m);
    }
    out.density *= cover;
    out.world_position.y += cover * (average_height + (out.crown * 2.0 - 1.0) * height_deviation);
    out.position = position_world_to_clip(out.world_position.xyz);
    // Reverse Z. Cull fully faded triangles at the far clip plane before
    // rasterization, especially the ground immediately under the camera.
    if (cover == 0.0) {
        out.position.z = -0.00001;
    }

    @if(VERTEX_NORMALS)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        vertex.normal,
        vertex.instance_index,
    );
    @if(!VERTEX_NORMALS)
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    @if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(
        world_from_local,
        vertex.tangent,
        vertex.instance_index,
    );
    @if(VERTEX_COLORS)
    out.color = vertex.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex.instance_index;
    @if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex.instance_index,
        world_from_local[3],
    );
    return out;
}

@fragment
fn fragment(
    @builtin(front_facing) is_front: bool,
    mesh: BumpOutVertexOutput,
) -> @location(0) vec4<f32> {
    let world = mesh.world_position.xyz;
    // Terrain skirts are vertical. Painting them produces kilometre-high
    // green streaks wherever the coarser surface meets the next ring.
    let surface = cross(dpdx(world), dpdy(world));
    let slope = abs(surface.y) / max(length(surface), 0.000001);
    if (mesh.density <= 0.001 || slope < 0.035) {
        discard;
    }

    // Interpolate between fixed world pitches. Dividing a world position
    // by a spatially variable wavelength stretches the pattern with distance
    // from the origin and turns forest transitions into noisy radial lines.
    // Offset the sample plane with elevation so the pattern does not
    // stretch down cliff faces. Group distant leaves into broad masses.
    let plane = world.xz + world.y * vec2<f32>(0.47, -0.65);
    let p = plane * bump.scalars[1].x * 0.54;
    let stand = value_noise_2d(p * 0.03125, bump.noise.z + 91.7);
    let clump = value_noise_2d(p * 0.125, bump.noise.z + 151.3);
    let spray = value_noise_2d(p * 0.38, bump.noise.z + 73.1);
    let wide = smoothstep(1.5, 20.0, mesh.bite_size);
    let broad_bites = mix(clump, stand, wide);
    let fine_bites = mix(spray, clump, wide);
    let detail = clamp(mesh.bite_size_deviation * bump.scalars[0].w, 0.0, 0.6);
    let bite_field = mix(mix(broad_bites, fine_bites, detail), mesh.crown, 0.20);
    // Fade even the highest noise peaks as density goes to zero.
    let bite_threshold = 0.72 - 1.05 * mesh.density + 0.40 * (1.0 - smoothstep(0.0, 0.16, mesh.density));
    let softness = bump.scalars[0].x;
    let bite_width = max(
        fwidth(bite_field) * (1.0 + softness * 8.0),
        max(softness * 0.2, 0.005),
    );
    let bite_alpha = smoothstep(
        bite_threshold - bite_width,
        bite_threshold + bite_width,
        bite_field,
    );
    if (bite_alpha < 0.08) {
        discard;
    }

    let tint_noise = saturate(0.50 * mesh.crown + 0.36 * stand + 0.14 * fine_bites);
    let color01 = mix(bump.colors[0].rgb, bump.colors[1].rgb, saturate(tint_noise * 2.0));
    let color12 = mix(bump.colors[1].rgb, bump.colors[2].rgb, saturate(tint_noise * 2.0 - 1.0));
    var albedo = mix(color01, color12, step(0.5, tint_noise));
    let warm_cool = mix(
        vec3<f32>(0.94, 1.02, 0.96),
        vec3<f32>(1.08, 1.04, 0.94),
        tint_noise,
    );
    let brightness = mix(0.94, 1.08, tint_noise);
    let wash = mix(vec3<f32>(0.64, 0.77, 0.91), vec3<f32>(1.12, 1.08, 0.96), mesh.crown);
    // Cool pooled shade between stands remains after the last cascade.
    let canopy_light = smoothstep(0.29, 0.75, 0.64 * stand + 0.36 * clump);
    let shade = mix(vec3<f32>(0.36, 0.54, 0.72), vec3<f32>(1.07, 1.01, 0.87), canopy_light);
    albedo *= warm_cool * brightness * wash * shade;

    // Static fragment-scale apparent height adds sub-triangle relief without extra vertices.
    let detail_height = (
        value_noise_2d(
            plane * bump.noise.x * bump.scalars[1].y,
            bump.noise.z + 211.9,
        ) - 0.5
    ) * 2.0 * bump.scalars[1].z * mesh.density;
    let apparent_position = world + vec3<f32>(0.0, detail_height, 0.0);
    var geometric_normal = normalize(cross(dpdx(apparent_position), dpdy(apparent_position)));
    if (dot(geometric_normal, mesh.world_normal) < 0.0) {
        geometric_normal = -geometric_normal;
    }
    let prepared = fns::prepare_world_normal(geometric_normal, true, is_front);
    let normal = normalize(mix(prepared, vec3<f32>(0.0, 1.0, 0.0), bump.scalars[0].z));

    var ndl = 0.55;
    if (lights.n_directional_lights > 0u) {
        let direction_to_light = lights.directional_lights[0].direction_to_light;
        ndl = saturate(dot(normal, direction_to_light));
    }
    let day = saturate((dot(lights.ambient_color.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)) - 20.0) / 600.0);
    let sun = ndl * mix(0.22, 0.95, day) + mix(0.02, 0.14, day);
    let sky = mix(0.06, 0.38, day) + mix(0.04, 0.17, day) * saturate(normal.y);
    let sky_rgb = mix(vec3<f32>(0.16, 0.08, 0.30), vec3<f32>(0.78, 0.88, 1.0), day);
    let lifted = albedo * sun + albedo * sky * sky_rgb;
    let fogged = with_distance_fog(
        vec4<f32>(lifted, 1.0),
        world,
        mesh.position.xy,
    );
    return tone_mapping(fogged, view.color_grading);
}
