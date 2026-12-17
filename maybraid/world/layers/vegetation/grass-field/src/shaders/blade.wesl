//! Vertex-generated tapered ribbons. Opaque painterly shading.
//!
//! Rest curve → wind → view-dependent parting. Parting is applied on the already
//! wind-deformed point so arch and gusts are not evaluated twice.

import vegetation_shaders::wesl::hash::{hash_u32, hash_u32_to_unit};

import vegetation_shaders::wesl::curve::{
    blade_rest_sample, blade_width_at, ribbon_normal, ribbon_vertex,
};
import vegetation_shaders::wesl::wind::{deform_along_curve, wind_field, WindInputs};
import vegetation_shaders::wesl::shading::{
    grass_albedo, grass_variation_palette, painterly_lit,
};
import vegetation_shaders::wesl::layout::{
    BladeDescriptor, GrassDrawParams, GrassPartingUniform, GrassViewUniform,
};
import vegetation_shaders::wesl::parting::{
    capsule_away_xz, capsule_behind_weight, capsule_radial_weight, clip_to_uv,
    depth_gap_weight, ground_occluder_weight, part_along_curve, part_along_length,
    raster_disc_away, raster_disc_weight, reconstruct_world, screen_part_direction,
    stronger_part_xz, world_part_from_screen, PARTING_MODE_DEPTH, PARTING_MODE_OFF,
    PARTING_MODE_RASTER, PARTING_MODE_WORLD,
};

@group(0) @binding(0) var<uniform> view: GrassViewUniform;
@group(0) @binding(1) var<storage, read> blades: array<BladeDescriptor>;
@group(0) @binding(2) var<storage, read> compacted: array<u32>;
@group(0) @binding(3) var<uniform> draw: GrassDrawParams;

@group(1) @binding(0) var<uniform> parting: GrassPartingUniform;
@group(1) @binding(1) var depth_prepass: texture_depth_2d;
@group(1) @binding(2) var raster_mask: texture_2d<f32>;
@group(1) @binding(3) var raster_sampler: sampler;

struct TemplateVertex {
    @location(0) t_side: vec2<f32>,
}

struct BladeVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) t: f32,
    @location(3) albedo: vec3<f32>,
    @location(4) prev_position: vec3<f32>,
    @location(5) frond: vec2<f32>,
}

fn load_prepass_depth(uv: vec2<f32>) -> f32 {
    let dims = vec2<f32>(textureDimensions(depth_prepass));
    let max_t = max(vec2<i32>(i32(dims.x) - 1, i32(dims.y) - 1), vec2<i32>(0));
    let texel = vec2<i32>(vec2<f32>(clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0))) * dims);
    return textureLoad(depth_prepass, clamp(texel, vec2<i32>(0), max_t), 0);
}

fn camera_up() -> vec3<f32> {
    return normalize(cross(parting.camera_forward.xyz, parting.camera_right.xyz));
}

fn camera_world() -> vec3<f32> {
    return parting.camera_position.xyz;
}

fn depth_behind_at(uv: vec2<f32>, blade_world: vec3<f32>, root: vec3<f32>) -> f32 {
    let depth = load_prepass_depth(uv);
    if (depth <= 1e-5) {
        return 0.0;
    }
    let occ = reconstruct_world(uv, depth, parting.camera_world_from_clip);
    let ground = ground_occluder_weight(occ.y, root.y, parting.extras.y);
    if (ground <= 1e-4) {
        return 0.0;
    }
    let camera = camera_world();
    let blade_dist = length(blade_world - camera);
    let occ_dist = length(occ - camera);
    return depth_gap_weight(blade_dist, occ_dist, parting.params.z) * ground;
}

fn depth_part_xz(tip: vec3<f32>, root: vec3<f32>, plant_id: u32) -> vec2<f32> {
    let clip = parting.camera_clip_from_world * vec4<f32>(tip, 1.0);
    if (clip.w <= 1e-4) {
        return vec2<f32>(0.0);
    }
    let uv = clip_to_uv(clip);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        return vec2<f32>(0.0);
    }
    let dims = vec2<f32>(textureDimensions(depth_prepass));
    let kernel = max(parting.extras.z, 1.0);
    let du = vec2<f32>(kernel / max(dims.x, 1.0), 0.0);
    let dv = vec2<f32>(0.0, kernel / max(dims.y, 1.0));
    let w_c = depth_behind_at(uv, tip, root);
    if (w_c <= 1e-4) {
        return vec2<f32>(0.0);
    }
    let w_l = depth_behind_at(uv - du, tip, root);
    let w_r = depth_behind_at(uv + du, tip, root);
    let w_d = depth_behind_at(uv + dv, tip, root);
    let w_u = depth_behind_at(uv - dv, tip, root);
    let dir_ss = screen_part_direction(vec2<f32>(w_r - w_l, w_u - w_d), plant_id);
    let world = world_part_from_screen(
        dir_ss,
        parting.camera_right.xyz,
        camera_up(),
        parting.camera_forward.xyz,
    );
    return world.xz * (w_c * parting.params.x);
}

fn raster_part_xz(root: vec3<f32>) -> vec2<f32> {
    // Analytical world-XZ discs from packed occluders. The CPU raster texture is
    // the debug overlay only — lavapipe VS textureSample of RGBA32Float was 0.
    let count = u32(parting.extras.w);
    let stamp_scale = max(parting.extras.z, 0.05);
    var acc = vec2<f32>(0.0);
    for (var i = 0u; i < 16u; i++) {
        if (i >= count) {
            break;
        }
        if (parting.occluder_meta[i].y < 0.5) {
            continue;
        }
        let center = parting.occluders[i].xyz;
        let radius = max(parting.occluders[i].w, 0.05) * stamp_scale;
        let occupancy = raster_disc_weight(root.xz, center.xz, radius);
        if (occupancy <= 1e-4) {
            continue;
        }
        let away = raster_disc_away(root.xz, center.xz);
        acc = stronger_part_xz(acc, away * occupancy);
    }
    // Strength × 6 so 1.12 m shade tips lie down in a readable top-down ring.
    return acc * (parting.params.x * 6.0);
}

fn world_part_xz(root: vec3<f32>) -> vec2<f32> {
    let camera = camera_world();
    let count = u32(parting.extras.w);
    var acc = vec2<f32>(0.0);
    for (var i = 0u; i < 16u; i++) {
        if (i >= count) {
            break;
        }
        if (parting.occluder_meta[i].y < 0.5) {
            continue;
        }
        let center = parting.occluders[i].xyz;
        let radius = parting.occluders[i].w + parting.params.y;
        let behind = capsule_behind_weight(
            root,
            camera,
            center,
            parting.camera_forward.xyz,
            parting.params.z,
        );
        let ground = ground_occluder_weight(center.y, root.y, parting.extras.y);
        let radial = capsule_radial_weight(
            root.xz,
            center.xz,
            parting.camera_forward.xz,
            radius,
        );
        let weight = behind * ground * radial;
        if (weight <= 1e-5) {
            continue;
        }
        let away = capsule_away_xz(
            root.xz,
            center.xz,
            parting.camera_right.xz,
            parting.camera_forward.xz,
        );
        acc += away * weight;
    }
    return acc * parting.params.x;
}

fn parting_offset_xz(tip: vec3<f32>, root: vec3<f32>, plant_id: u32, distance_m: f32) -> vec2<f32> {
    let mode = u32(parting.params.w);
    if (mode == PARTING_MODE_OFF || parting.params.x <= 1e-5) {
        return vec2<f32>(0.0);
    }
    if (draw.lod_bucket >= 2u || distance_m > parting.extras.x) {
        return vec2<f32>(0.0);
    }
    if (mode == PARTING_MODE_DEPTH) {
        return depth_part_xz(tip, root, plant_id);
    }
    if (mode == PARTING_MODE_RASTER) {
        return raster_part_xz(root);
    }
    if (mode == PARTING_MODE_WORLD) {
        return world_part_xz(root);
    }
    return vec2<f32>(0.0);
}

@vertex
fn vertex(vert: TemplateVertex, @builtin(instance_index) instance_index: u32) -> BladeVertexOutput {
    var out: BladeVertexOutput;
    let packed = compacted[instance_index];
    let tuft = (packed & 0x80000000u) != 0u;
    let blade_index = select(packed, (packed & 0x7fffffffu) >> 6u, tuft);
    var blade = blades[blade_index];
    if (tuft) {
        let lane = packed & 63u;
        let id = hash_u32(blade.plant_id ^ (lane * 0x9e3779b9u));
        let angle = f32(lane) * 2.39996323 + hash_u32_to_unit(blade.plant_id) * 6.2831853;
        let tangent = normalize(blade.facing);
        let across = normalize(cross(blade.normal, tangent));
        let facing = tangent * cos(angle) + across * sin(angle);
        let radius = -blade.palette.w * sqrt(hash_u32_to_unit(id ^ 0x27d4eb2du));
        blade.root += facing * radius;
        blade.facing = facing;
        blade.height_m *= 0.65 + 0.35 * hash_u32_to_unit(id ^ 0xa0761d65u);
        blade.width_m *= 0.8 + 0.4 * hash_u32_to_unit(id ^ 0x165667b1u);
        // The outer growth is shorter, like a wash surrounding a few tall accents.
        if (blade.shape.x < 0.0) {
            let edge = smoothstep(0.20, 1.0, radius / -blade.palette.w);
            blade.height_m *= 1.0 - 0.43 * edge;
            blade.width_m *= 1.22 - 0.27 * edge;
            blade.palette = vec4<f32>(blade.palette.xyz * mix(vec3<f32>(1.14,1.02,0.86), vec3<f32>(0.83,0.93,1.12), edge), blade.palette.w);
        }
        blade.shape.x = abs(blade.shape.x) * (0.7 + 0.6 * hash_u32_to_unit(id ^ 0x3c6ef372u));
        blade.plant_id = id;
        blade.palette = vec4<f32>(blade.palette.xyz * (0.87 + 0.26 * hash_u32_to_unit(id ^ 0x85ebca6bu)), blade.palette.w);
    }
    let t = vert.t_side.x;
    let side = vert.t_side.y;
    let rest = blade_rest_sample(
        blade.root,
        blade.normal,
        blade.facing,
        blade.height_m,
        blade.shape.x,
        t,
    );
    let width_scale = select(select(1.0, 2.35, draw.lod_bucket == 1u), 5.8, draw.lod_bucket == 2u);
    let fern = blade.shape.y < 0.0;
    let profile = select(width_scale, min(width_scale, 1.75) * smoothstep(0.0, 0.22, t), fern);
    let half_w = 0.5 * blade_width_at(blade.width_m, abs(blade.shape.y), t) * profile;
    let close = select(0.0, 1.0, fern && draw.lod_bucket == 0u);
    out.frond = vec2<f32>(side, close);
    let rest_pos = ribbon_vertex(rest, side, half_w);
    let wind_now = wind_field(
        blade.root.xz,
        WindInputs(view.wind.xy, view.lod_distances.x, view.wind.w, view.world_position.w),
    );
    let wind_prev = wind_field(
        blade.root.xz,
        WindInputs(view.wind.xy, view.lod_distances.x, view.wind.w, view.prev_world_position.w),
    );
    var world = deform_along_curve(rest_pos, blade.root, t, wind_now, blade.shape.z);
    var prev = deform_along_curve(rest_pos, blade.root, t, wind_prev, blade.shape.z);
    let distance_m = length(view.world_position.xyz - blade.root);
    let part_xz = parting_offset_xz(world, blade.root, blade.plant_id, distance_m);
    if (u32(parting.params.w) == PARTING_MODE_RASTER) {
        world = part_along_length(world, blade.root, t, part_xz, blade.shape.z);
        prev = part_along_length(prev, blade.root, t, part_xz, blade.shape.z);
    } else {
        // Multiple actors can overlap. Respect the per-height envelope used
        // by the patch AABB and selection even for the shortest blades.
        let budget = max(0.0, blade.height_m * parting.params.x);
        let lean = part_xz * min(1.0, budget / max(length(part_xz), 1e-5));
        world = part_along_curve(world, blade.root, t, lean, blade.shape.z);
        prev = part_along_curve(prev, blade.root, t, lean, blade.shape.z);
    }
    let n = ribbon_normal(rest, side);
    let pal = grass_variation_palette(blade.palette.xyz, blade.root.xz, blade.plant_id);
    out.position = view.clip_from_world * vec4<f32>(world, 1.0);
    out.world_position = world;
    out.world_normal = n;
    out.t = t;
    out.albedo = grass_albedo(pal, t, 0.55);
    out.prev_position = prev;
    return out;
}

@fragment
fn fragment(in: BladeVertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let sun = normalize(view.light_direction.xyz);
    let backlight = pow(max(dot(normalize(view.world_position.xyz - in.world_position), -sun), 0.0), 3.0);
    // The central stem connects staggered pairs of leaflets. Close the
    // gaps as the row pitch approaches a pixel or we leave the near band.
    let pitch = fwidth(in.t) * 13.0;
    if (in.frond.y > 0.5 && pitch < 0.5) {
        let x = abs(in.frond.x);
        let row = fract(in.t * 13.0 - x * 0.62 + 0.13 * sign(in.frond.x));
        let cut = smoothstep(0.065, 0.18, x) * (1.0 - smoothstep(0.10, 0.50, pitch));
        if (abs(row - 0.5) > 0.5 - (0.085 + 0.27 * x * x) * cut) { discard; }
    }
    let color = painterly_lit(in.albedo, n, sun, in.t)
        + in.albedo * backlight * (0.04 + 0.12 * in.t);
    return vec4<f32>(color, 1.0);
}
