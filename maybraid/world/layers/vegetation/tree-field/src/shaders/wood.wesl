//! Vertex-generated tapered tubes. Opaque painterly bark.

import vegetation_tree_field::shaders::lighting::{tree_wood_lit, tree_finish_color};
import vegetation_shaders::wesl::shadows::apply_fog;

import vegetation_shaders::wesl::junction::collar_profile;
import vegetation_shaders::wesl::bark::{
    BARK_RING, BARK_FLUTE, BARK_FURROW, BARK_PLATE, BARK_PAPER,
    bark_depth, bark_parallax, bark_wash, bark_grain,
};
import vegetation_shaders::wesl::curve::{
    attachment_frame, branch_radius_at, branch_rest_sample, stable_frame, woody_surface_normal,
    woody_surface_vertex, CurveSample, LocalFrame,
};
import vegetation_shaders::wesl::wind::{deform_along_curve, wind_field, WindInputs};
import vegetation_shaders::wesl::shading::{painterly_lit, wood_albedo, VegetationPalette};
import vegetation_shaders::wesl::layout::{GrassDrawParams, GrassViewUniform};
import vegetation_tree_field::shaders::layout::{BranchDescriptor, PlantDescriptor, pose_point, pose_vector};
import vegetation_tree_field::shaders::authored::authored_sample;

@group(0) @binding(0) var<uniform> view: GrassViewUniform;
@group(0) @binding(1) var<storage, read> plants: array<PlantDescriptor>;
@group(0) @binding(2) var<storage, read> branches: array<BranchDescriptor>;
@group(0) @binding(3) var<storage, read> compacted: array<u32>;
@group(0) @binding(4) var<uniform> draw: GrassDrawParams;

const PARENT_NONE: u32 = 0xFFFFFFFFu;

struct TemplateVertex {
    @location(0) t_radial: vec2<f32>,
}

struct WoodVertexOutput {
    @if(TREE_SHADOW_DEPTH)
    @location(5) unclipped_depth: f32,
    @builtin(position) position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) tangent: vec3<f32>,
    @location(6) @interpolate(flat) kind: u32,
    @location(2) albedo: vec3<f32>,
    @location(3) world_position: vec3<f32>,
    @location(4) bark: vec4<f32>,
}

// AuthoredSpecies ids live in vegetation_groves::grove::authored.
fn bark_kind(species: u32) -> u32 {
    switch species {
        case 1u, 2u, 18u: { return BARK_RING; }
        case 3u, 4u, 5u: { return BARK_FLUTE; }
        case 9u, 10u, 11u, 12u: { return BARK_PLATE; }
        case 13u, 14u, 15u, 16u, 17u: { return BARK_PAPER; }
        default: { return BARK_FURROW; }
    }
}

fn deform_trunk(branch: BranchDescriptor, root: vec3<f32>, t: f32, wind_xz: vec2<f32>) -> CurveSample {
    let rest = branch_rest_sample(branch.p0, branch.p1, branch.p2, t);
    let position = deform_along_curve(rest.position, root, t, wind_xz, branch.stiffness);
    let rest_hi = branch_rest_sample(branch.p0, branch.p1, branch.p2, saturate(t + 0.02));
    let hi = deform_along_curve(rest_hi.position, root, saturate(t + 0.02), wind_xz, branch.stiffness);
    let frame = stable_frame(hi - position, vec3<f32>(0.0, 1.0, 0.0));
    return CurveSample(position, frame.along, frame);
}

fn local_to_parent(local: vec3<f32>, attach: LocalFrame, origin: vec3<f32>) -> vec3<f32> {
    return origin + attach.across * local.x + attach.along * local.y + attach.facing * local.z;
}

fn deform_child(
    branch: BranchDescriptor,
    t: f32,
    parent_sample: CurveSample,
    wind_xz: vec2<f32>,
) -> CurveSample {
    let attach = attachment_frame(parent_sample, branch.twist);
    let local = branch_rest_sample(branch.p0, branch.p1, branch.p2, t);
    let rest_world = local_to_parent(local.position, attach, parent_sample.position);
    let position = deform_along_curve(rest_world, parent_sample.position, t, wind_xz, branch.stiffness);
    let local_hi = branch_rest_sample(branch.p0, branch.p1, branch.p2, saturate(t + 0.02));
    let rest_hi = local_to_parent(local_hi.position, attach, parent_sample.position);
    let hi = deform_along_curve(rest_hi, parent_sample.position, saturate(t + 0.02), wind_xz, branch.stiffness);
    let frame = stable_frame(hi - position, vec3<f32>(0.0, 1.0, 0.0));
    return CurveSample(position, frame.along, frame);
}

fn world_sample(branch: BranchDescriptor, t: f32, wind_xz: vec2<f32>) -> CurveSample {
    let plant = plants[branch.plant_index];
    if ((plant.flags & 8u) != 0u) {
        return authored_sample(branch, plant, t, wind_xz);
    }
    if (branch.parent_index == PARENT_NONE) {
        return deform_trunk(branch, branch.p0, t, wind_xz);
    }
    let p1 = branches[branch.parent_index];
    if (p1.parent_index == PARENT_NONE) {
        let s1 = deform_trunk(p1, p1.p0, branch.parent_t, wind_xz);
        return deform_child(branch, t, s1, wind_xz);
    }
    let p2 = branches[p1.parent_index];
    if (p2.parent_index == PARENT_NONE) {
        let s2 = deform_trunk(p2, p2.p0, p1.parent_t, wind_xz);
        let s1 = deform_child(p1, branch.parent_t, s2, wind_xz);
        return deform_child(branch, t, s1, wind_xz);
    }
    let p3 = branches[p2.parent_index];
    if (p3.parent_index == PARENT_NONE) {
        let s3 = deform_trunk(p3, p3.p0, p2.parent_t, wind_xz);
        let s2 = deform_child(p2, p1.parent_t, s3, wind_xz);
        let s1 = deform_child(p1, branch.parent_t, s2, wind_xz);
        return deform_child(branch, t, s1, wind_xz);
    }
    let p4 = branches[p3.parent_index];
    let s4 = deform_trunk(p4, p4.p0, p3.parent_t, wind_xz);
    let s3 = deform_child(p3, p2.parent_t, s4, wind_xz);
    let s2 = deform_child(p2, p1.parent_t, s3, wind_xz);
    let s1 = deform_child(p1, branch.parent_t, s2, wind_xz);
    return deform_child(branch, t, s1, wind_xz);
}

@vertex
fn vertex(vert: TemplateVertex, @builtin(instance_index) instance_index: u32) -> WoodVertexOutput {
    var out: WoodVertexOutput;
    let branch = branches[compacted[instance_index]];
    let plant = plants[branch.plant_index];
    let t = vert.t_radial.x;
    let radial = vert.t_radial.y;
    let wind_now = wind_field(
        plant.root.xz,
        WindInputs(view.wind.xy, view.lod_distances.x, view.wind.w, view.world_position.w),
    );
    let sample = world_sample(branch, t, wind_now);
    var radius = branch_radius_at(branch.root_radius_m, branch.tip_radius_m, t);
    let authored = (plant.flags & 8u) != 0u;
    let kind = bark_kind(u32(plant.species));
    let angle = max(radial, 0.0) * 6.2831853;
    var inset = 0.0;
    var radius_derivative = branch.tip_radius_m - branch.root_radius_m;
    if (authored && branch.collar > 0.0) {
        let profile = collar_profile(t, angle, branch.collar);
        inset = profile.y * radius;
        let u = saturate(t / 0.65);
        radius_derivative = radius_derivative * profile.x
            - radius * branch.collar * (0.76 + 0.24 * cos(angle)) * 6.0 * u * (1.0 - u) / 0.65;
        radius *= profile.x;
    } else if (!authored && branch.parent_index != PARENT_NONE) {
        let factor = 1.0 + (1.0 - t) * 0.18;
        radius_derivative = radius_derivative * factor - 0.18 * radius;
        radius *= factor;
    }
    // Carve shallow channels inside the existing conservative radius. Keep
    // the joint rings unchanged, including for curved multi-segment trunks.
    let flute = select(0.028, 0.095, kind == BARK_FLUTE);
    radius *= 1.0 - flute * (0.5 + 0.5 * sin(3.0 * angle + t)) * (4.0 * t * (1.0 - t));
    if (radial < 0.0) {
        radius = 0.0;
    }
    let world = pose_point(plant, woody_surface_vertex(sample, radius, max(radial, 0.0)) + sample.frame.along * inset);
    let radial_normal = woody_surface_normal(sample, max(radial, 0.0));
    let n=normalize(radial_normal-sample.frame.along*(radius_derivative/max(length(branch.p2-branch.p0),1e-4)));
    let pal = VegetationPalette(vec3<f32>(0.18, 0.10, 0.055), vec3<f32>(0.50, 0.34, 0.16));
    out.position = view.clip_from_world * vec4<f32>(world, 1.0);
    @if(TREE_SHADOW_DEPTH) {
        // Bevy's portable orthographic depth-clamp emulation retains casters
        // upstream of the cascade near plane, without an optional GPU feature.
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    out.world_normal = pose_vector(plant, n);
    out.world_position = world;
    // Interpolate the unit circle rather than a wrapped angle. The last
    // triangle in each ring otherwise traverses the entire bark pattern.
    let width = max(0.11, branch.root_radius_m + branch.tip_radius_m);
    let bark_v = select(0.0, branch.twist, authored) + t * (length(branch.p2 - branch.p0) / width);
    out.bark = vec4<f32>(cos(angle), sin(angle), bark_v, radius);
    out.tangent = pose_vector(plant, sample.frame.along);
    out.kind = kind;
    out.albedo = wood_albedo(pal, t, branch.keep_rank);
    if ((plant.flags & 8u) != 0u) {
        out.albedo = branch.palette;
    }
    return out;
}

@fragment
fn fragment(in: WoodVertexOutput) -> @location(0) vec4<f32> {
    @if(WORLD_FLAT) return vec4<f32>(in.albedo, 1.0);
    let uv = vec2<f32>(atan2(in.bark.y, in.bark.x), in.bark.z);
    let footprint = max(length(fwidth(in.bark.xy)), fwidth(in.bark.z));
    let to_eye = view.world_position.xyz - in.world_position;
    let distance_m = length(to_eye);
    let v = to_eye / max(distance_m, 0.001);
    let n = normalize(in.world_normal);
    var painted = bark_wash(in.albedo, in.kind, uv, n.y);
    // Far draws keep the wash only. Reject unresolved cuts even for near
    // groves where distant twigs and large trunks share a draw.
    let detail = (1.0 - smoothstep(0.035, 0.14, footprint))
        * (1.0 - smoothstep(35.0, 95.0, distance_m));
    if (draw.lod_bucket < 2u && detail > 0.0) {
        var surface = uv;
        let relief = (1.0 - smoothstep(6.0, 19.0, distance_m))
            * smoothstep(0.08, 0.32, in.bark.w) * detail;
        @if(!SKIP_BARK_POM && !WORLD_NO_POM)
        if (draw.lod_bucket == 0u && relief > 0.0) {
            let along = normalize(in.tangent);
            let ray = vec2<f32>(dot(v, cross(n, along)) * 2.0, dot(v, along));
            surface = bark_parallax(uv, ray * (0.021 * relief / max(0.36, dot(n, v))), in.kind);
        }
        let depth = bark_depth(surface, in.kind);
        let gold = smoothstep(0.04, 0.19, depth) * (1.0 - smoothstep(0.19, 0.36, depth));
        painted *= 1.0 + detail * (0.36 * gold - 0.63 * depth);
        let grain = detail * (1.0 - smoothstep(0.009, 0.046, footprint));
        if (draw.lod_bucket == 0u && grain > 0.0) {
            painted = mix(painted, bark_grain(surface, painted, in.kind), grain);
        }
    }
    @if(WORLD_UNLIT) return vec4<f32>(painted, 1.0);
    let color = tree_wood_lit(painted, in.world_normal, in.world_position,
        view.world_position.xyz - in.world_position);
    return vec4<f32>(tree_finish_color(apply_fog(color, in.world_position)), 1.0);
}

@if(TREE_SHADOW_DEPTH)
@fragment
fn shadow_fragment(in: WoodVertexOutput) -> @builtin(frag_depth) f32 {
    return in.unclipped_depth;
}

// Tapered strip in the sun's image plane. Extend the ends by the joint
// radius so even an upright trunk under a noon sun has a footprint.
@if(TREE_SHADOW_DEPTH)
@vertex
fn proxy_vertex(vert: TemplateVertex, @builtin(instance_index) instance: u32) -> @builtin(position) vec4<f32> {
    let branch = branches[compacted[instance]];
    let plant = plants[branch.plant_index];
    let wind = wind_field(plant.root.xz, WindInputs(view.wind.xy,view.lod_distances.x,view.wind.w,view.world_position.w));
    let a = pose_point(plant, world_sample(branch, 0.0, wind).position);
    let b = pose_point(plant, world_sample(branch, 1.0, wind).position);
    let light = normalize(view.world_from_clip[2].xyz);
    var across = cross(light, b - a);
    if (dot(across, across) < 1e-8) { across = view.world_from_clip[0].xyz; }
    across = normalize(across);
    let along = cross(across, light);
    let tip = vert.t_radial.y > 0.0;
    let radius = select(branch.root_radius_m, branch.tip_radius_m, tip);
    let world = select(a, b, tip) + radius * (across * vert.t_radial.x + along * vert.t_radial.y);
    var clip = view.clip_from_world * vec4<f32>(world, 1.0);
    clip.z = min(clip.z, clip.w);
    return clip;
}

@if(TREE_SHADOW_DEPTH)
@fragment
fn proxy_fragment() {}
