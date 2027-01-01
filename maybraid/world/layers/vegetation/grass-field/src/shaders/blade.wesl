//! Vertex-generated tapered ribbons. Opaque painterly shading.
//!
//! Rest curve → wind → view-dependent parting. Parting is applied on the already
//! wind-deformed point so arch and gusts are not evaluated twice.

import vegetation_shaders::wesl::hash::value_noise_2;
import vegetation_grass_field::shaders::stand::{POPULATION_BIAS, HABITAT_MARK, GROUND_STROKE, stroke_radius, bed_ranges};
import vegetation_grass_field::shaders::cover::{cover_plant, cover_surface, cover_color, CoverSurface, FERN};

import vegetation_shaders::wesl::shadows::{
    sun_index, directional_count, directional_direction, directional_shadow,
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

@group(2) @binding(0) var<uniform> parting: GrassPartingUniform;
@group(2) @binding(1) var depth_prepass: texture_depth_2d;
@group(2) @binding(2) var raster_mask: texture_2d<f32>;
@group(2) @binding(3) var raster_sampler: sampler;

struct TemplateVertex {
    @location(0) t_side: vec2<f32>,
}

struct BladeVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) t: f32,
    @location(3) albedo: vec3<f32>,
    @location(4) frond: vec2<f32>,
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

fn deform_surface(surface: CoverSurface, blade: BladeDescriptor) -> vec3<f32> {
    // The wind and parting helpers pin t=0 to the centreline. Pin each
    // corner to its own rest position so a one-segment card keeps its base.
    let t = surface.weight;
    if (t == 0.0) { return surface.position; }
    let wind_now = wind_field(
        blade.root.xz,
        WindInputs(view.wind.xy, view.lod_distances.x, view.wind.w, view.world_position.w),
    );
    var world = deform_along_curve(surface.position, blade.root, t, wind_now, blade.shape.z);
    let distance_m = length(view.world_position.xyz - blade.root);
    let part_xz = parting_offset_xz(world, blade.root, blade.plant_id, distance_m);
    if (u32(parting.params.w) == PARTING_MODE_RASTER) {
        world = part_along_length(world, blade.root, t, part_xz, blade.shape.z);
    } else {
        // Multiple actors can overlap. Respect the per-height envelope used
        // by the patch AABB and selection even for the shortest blades.
        let budget = max(0.0, blade.height_m * parting.params.x);
        let lean = part_xz * min(1.0, budget / max(length(part_xz), 1e-5));
        world = part_along_curve(world, blade.root, t, lean, blade.shape.z);
    }
    return world;
}

@vertex
fn vertex(vert: TemplateVertex, @builtin(instance_index) instance_index: u32) -> BladeVertexOutput {
    var out: BladeVertexOutput;
    let packed = compacted[instance_index];
    if ((packed & 0xc0000000u) == GROUND_STROKE) {
        let b = blades[packed & 0x3fffffffu];
        let d = length(view.world_position.xyz - b.root);
        let drop = bed_ranges(b.shape.y,b.shape.w,view.lod_distances.w,view.counts.w).x;
        let uv = vec2<f32>(vert.t_side.x * 2.0 - 1.0, vert.t_side.y);
        let radius = stroke_radius(-b.palette.w, d, drop) * b.normal.y;
        let offset = b.facing * uv.x + cross(b.normal, b.facing) * (uv.y * 0.72);
        let point = b.root + radius * offset + b.normal * (0.052 + 0.024 * b.shape.w);
        // Keep the low wash close to the root color. The reed tips
        // carry the bright pigment above it.
        let hue = mix(vec3<f32>(0.17,0.17,0.09), b.palette.xyz, 0.38) * 0.88;
        return BladeVertexOutput(view.clip_from_world * vec4<f32>(point,1.0),point,
            b.normal,uv.x,hue,vec2<f32>(uv.y,-1.0));
    }
    let tuft = (packed & 0x80000000u) != 0u;
    let blade_index = select(packed, (packed & 0x7fffffffu) >> 6u, tuft);
    let descriptor = blades[blade_index];
    if (descriptor.shape.z >= HABITAT_MARK) {
        // Top-down population inspection uses one mark per accepted site.
        let point = descriptor.root + vec3<f32>(vert.t_side.y * 1.25, 0.2 + f32(descriptor.plant_id & 255u)*0.001, (vert.t_side.x - 0.5) * 2.5);
        return BladeVertexOutput(view.clip_from_world * vec4<f32>(point,1.0),point,
            vec3<f32>(0.0,1.0,0.0),1.0,descriptor.palette.xyz,vec2<f32>(0.0));
    }
    let plant = cover_plant(descriptor, packed & 63u, tuft, draw.lod_bucket);
    var blade = plant.blade;
    var surface = cover_surface(plant, vert.t_side.x, vert.t_side.y, draw.lod_bucket);
    let t = surface.weight;
    let side = vert.t_side.y;
    let fern = plant.kind == FERN;
    out.frond = vec2<f32>(side, select(0.0, 1.0, fern && draw.lod_bucket == 0u));
    // Turn the first two surviving bed ribbons into upright, intersecting
    // clumps. Use the same site, wind and draw slots as the near grass.
    let lane = packed & 63u;
    if (tuft && lane < 2u && descriptor.shape.x < 0.0 &&
        descriptor.shape.z >= POPULATION_BIAS && draw.lod_bucket > 0u) {
        let d = distance(view.world_position.xyz, descriptor.root);
        let cutoff = view.lod_distances.w;
        let ranges = bed_ranges(descriptor.shape.y,descriptor.shape.w,cutoff,view.counts.w);
        let drop = select(cutoff, ranges.y, lane == 0u);
        let expand = smoothstep(21.0, 42.0, d);
        // Thin the stand by lane count and width. Retain the tips until
        // their own site retires, even when only one plane survives.
        let seed = descriptor.shape.w;
        let fade = 1.0 - smoothstep(drop * (0.80 + 0.09 * seed), drop, d);
        let axis = select(descriptor.facing, cross(descriptor.normal, descriptor.facing), lane == 1u);
        // Let the last plane cover a little more of its original footprint.
        let broadening = select(0.0,0.36,drop > cutoff) * smoothstep(0.68*cutoff,cutoff,d);
        let span = min(-descriptor.palette.w * (0.43 + 0.18 * seed + broadening), 1.27 + 1.6*broadening);
        let lift = min(0.67, descriptor.height_m * 0.82);
        let h = min(6.0,descriptor.height_m + lift * (0.55 + 0.80 * seed));
        let up = normalize(mix(descriptor.normal, vec3<f32>(0.0,1.0,0.0), 0.72));
        let lean = axis * (0.28 * seed - 0.14);
        let clump = descriptor.root + axis * (span * side * fade)
            + (up + lean) * (h * t) - descriptor.normal * 0.045;
        surface.position = mix(surface.position, clump, expand);
        // Wind must bend around the clump root, not the old offset blade.
        blade.root = mix(blade.root, descriptor.root, expand);
        surface.normal = normalize(mix(surface.normal, descriptor.normal, 0.82 * expand));
        out.frond = vec2<f32>(side, 2.0 + expand);
    }
    let world = deform_surface(surface, blade);
    let n = surface.normal;
    let pal = grass_variation_palette(blade.palette.xyz, blade.root.xz, blade.plant_id);
    out.position = view.clip_from_world * vec4<f32>(world, 1.0);
    out.world_position = world;
    out.world_normal = n;
    out.t = t;
    out.albedo = cover_color(grass_albedo(pal, t, 0.55), surface.accent, blade.plant_id, vert.t_side.x);
    return out;
}

@fragment
fn fragment(in: BladeVertexOutput) -> @location(0) vec4<f32> {
    // The central stem connects staggered pairs of leaflets. Close the
    // gaps as the row pitch approaches a pixel or we leave the near band.
    let pitch = fwidth(in.t) * 13.0;
    let stroke = in.frond.y < -0.5;
    var color = in.albedo;
    if (stroke) {
        let uv = vec2<f32>(in.t, in.frond.x);
        // Two fixed world pitches join overlapping strokes. A single
        // colony no longer leaves a solid elliptical stamp on bare soil.
        let p = in.world_position.xz;
        let meadow = value_noise_2(p * 0.58);
        let fleck = value_noise_2(p * vec2<f32>(3.6, 5.1));
        let cover = meadow * 0.57 + fleck * 0.43;
        let rim = smoothstep(0.38, 1.0, dot(uv, uv) + (0.5 - fleck) * 0.38);
        if (cover < 0.30 + 0.70 * rim) { discard; }
        color *= 0.86 + 0.32 * meadow;
    } else if (in.frond.y >= 2.0) {
        // A ragged crest with a solid base. Soften fine teeth before they
        // become subpixel, retaining the larger notches in the silhouette.
        let x = in.frond.x + 0.08 * in.t;
        let patch_tone = value_noise_2(in.world_position.xz * 1.82);
        // Stagger tall and short blades. The large gaps survive minification.
        let cluster = abs(fract(3.7 * x + 0.49 * patch_tone) - 0.5) * 2.0;
        let teeth = abs(fract(9.5 * x + 0.31 * sin(10.0 * x)) - 0.5) * 2.0;
        let fine = 1.0 - smoothstep(0.48, 2.3, pitch);
        let edge = 0.45 + 0.21 * patch_tone + 0.34 * cluster - 0.27 * x*x
            + (teeth - 0.37) * 0.48 * fine;
        if (in.t > mix(1.0, edge, in.frond.y - 2.0)) { discard; }
        color *= mix(1.0, 0.56 + 0.39 * patch_tone + 0.39 * in.t
            + fine * (teeth - 0.5) * 0.23, in.frond.y - 2.0);
    } else if (in.frond.y > 0.5 && pitch < 0.5) {
        let x = abs(in.frond.x);
        let row = fract(in.t * 13.0 - x * 0.62 + 0.13 * sign(in.frond.x));
        let cut = smoothstep(0.065, 0.18, x) * (1.0 - smoothstep(0.10, 0.50, pitch));
        if (abs(row - 0.5) > 0.5 - (0.085 + 0.27 * x * x) * cut) { discard; }
    }
    @if(WORLD_UNLIT || WORLD_FLAT) return vec4<f32>(color, 1.0);
    // Sample only surviving fragments. A stable upward bias keeps both sides
    // of narrow ribbons aligned with the shadow on the ground beneath them.
    let index = sun_index();
    let visibility = directional_shadow(index, in.world_position, vec3<f32>(0.0, 1.0, 0.0));
    if (!stroke) {
        let sun = select(view.light_direction.xyz, directional_direction(index), directional_count() > 0u);
        let toward_camera = normalize(view.world_position.xyz - in.world_position);
        let backlight = pow(max(dot(toward_camera, -sun), 0.0), 3.0);
        color = painterly_lit(in.albedo, in.world_normal, sun, in.t)
            + in.albedo * (visibility * backlight * (0.04 + 0.12 * in.t));
    }
    // Blue skylight and green bounce preserve the root-to-tip colour gradient.
    let skylight = vec3<f32>(0.42, 0.53, 0.62);
    return vec4<f32>(color * mix(skylight, vec3<f32>(1.0), visibility), 1.0);
}
