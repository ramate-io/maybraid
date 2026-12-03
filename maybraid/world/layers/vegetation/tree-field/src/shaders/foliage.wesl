//! Layered canopy cards attached to the same deformed parent frame as the wood.
//! Close-up style is packed in plant flags: smooth clumps, hashed dither, or crisp cutout.

import vegetation_tree_field::shaders::lighting::{tree_foliage_lit, tree_finish_color};

import vegetation_shaders::wesl::curve::{
    attachment_frame, branch_rest_sample, leaf_surface_normal, leaf_surface_vertex, stable_frame,
    CurveSample, LocalFrame,
};
import vegetation_shaders::wesl::wind::{deform_along_curve, wind_field, WindInputs};
import vegetation_shaders::wesl::shading::{
    canopy_clump_albedo, canopy_interior_shade, crown_layer_albedo, drape_strand_mask,
    drape_strand_tint, grass_variation_palette, leaf_close_uses_cluster,
    leaf_cluster_alpha_for_style, leaf_cluster_keep_for_style, leaf_cluster_outward_normal,
    leaf_cluster_tint, leaf_painterly_lit,
};
import vegetation_shaders::wesl::layout::{GrassDrawParams, GrassViewUniform};
import vegetation_tree_field::shaders::layout::{BranchDescriptor, LeafDescriptor, PlantDescriptor};
import vegetation_tree_field::shaders::foliage_kits::foliage_kit;
import vegetation_tree_field::shaders::authored::{authored_wind, authored_normal};
import vegetation_tree_field::shaders::palm::palm_vertex;

@group(0) @binding(0) var<uniform> view: GrassViewUniform;
@group(0) @binding(1) var<storage, read> plants: array<PlantDescriptor>;
@group(0) @binding(2) var<storage, read> branches: array<BranchDescriptor>;
@group(0) @binding(3) var<storage, read> leaves: array<LeafDescriptor>;
@group(0) @binding(4) var<storage, read> compacted: array<u32>;
@group(0) @binding(5) var<uniform> draw: GrassDrawParams;

const PARENT_NONE: u32 = 0xFFFFFFFFu;
const DRAPE_SHAPE: f32 = 1.5;

struct TemplateVertex {
    @location(0) v_u: vec2<f32>,
}

struct LeafVertexOutput {
    @if(TREE_SHADOW_DEPTH)
    @location(8) unclipped_depth: f32,
    @builtin(position) position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) albedo: vec3<f32>,
    @location(3) clump_out: vec3<f32>,
    // Per-leaf categorical data must not be perspective interpolated: rounding
    // authored CheapBall's tag 3.0 below 3 sent alternating fragments through
    // the experimental drape branch, producing a screen-grid artifact.
    @location(4) @interpolate(flat) pack: vec4<f32>,
    @location(5) interior: vec3<f32>,
    @location(7) world_position: vec3<f32>,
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

fn max_depth_for(lod: u32) -> u32 {
    if (lod == 0u) {
        return 3u;
    }
    if (lod == 1u) {
        return 2u;
    }
    return 1u;
}

fn lod_detail(lod: u32) -> f32 {
    if (lod == 0u) {
        return 1.0;
    }
    if (lod == 1u) {
        return 0.42;
    }
    return 0.0;
}

// The shared kit is immutable. Only this GPU program expands its vertices for
// each authored pose; no per-plant render mesh or visual entity is allocated.
fn authored_vertex(vertex_index: u32, leaf: LeafDescriptor) -> LeafVertexOutput {
    var out: LeafVertexOutput;
    let plant = plants[leaf.plant_index];
    let wind = wind_field(plant.root.xz,WindInputs(view.wind.xy,view.lod_distances.x,view.wind.w,view.world_position.w));
    if (leaf.geometry == 5u) {
        let surface=palm_vertex(leaf,plant,draw.lod_bucket,vertex_index,wind,view.world_position.w,view.wind.w);
        out.position=view.clip_from_world*vec4<f32>(surface.position,1.0);
        @if(TREE_SHADOW_DEPTH) {
            out.unclipped_depth = out.position.z;
            out.position.z = min(out.position.z, 1.0);
        }
        out.world_position=surface.position;out.world_normal=surface.normal;
        out.albedo=leaf.palette;out.uv=vec2<f32>(0.5);out.clump_out=surface.position-plant.root;
        out.pack=vec4<f32>(0.0,f32(leaf.leaf_id),7.0,0.0);out.interior=vec3<f32>(0.5);
        return out;
    }
    let kit = foliage_kit(leaf.geometry, draw.lod_bucket, vertex_index);
    let local = kit.position;
    let rest=leaf.origin + leaf.axis_x * local.x + leaf.axis_y * local.y + leaf.axis_z * local.z;
    let world = authored_wind(rest,plant,wind);
    // Cofactor normal transform also handles composed nonuniform placements.
    let n = normalize(cross(leaf.axis_y, leaf.axis_z) * kit.normal.x
        + cross(leaf.axis_z, leaf.axis_x) * kit.normal.y
        + cross(leaf.axis_x, leaf.axis_y) * kit.normal.z)
        * sign(dot(leaf.axis_x, cross(leaf.axis_y, leaf.axis_z)));
    let scale = max(max(length(leaf.axis_x), length(leaf.axis_y)), length(leaf.axis_z));
    out.position = view.clip_from_world * vec4<f32>(world, 1.0);
    @if(TREE_SHADOW_DEPTH) {
        // Bevy's portable orthographic depth-clamp emulation retains casters
        // upstream of the cascade near plane, without an optional GPU feature.
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    out.world_position = world;
    out.world_normal = authored_normal(n,rest,plant,wind);
    out.uv = local.xy;
    out.albedo = leaf.palette;
    out.clump_out = world - plants[leaf.plant_index].root;
    out.pack = vec4<f32>(distance(leaf.origin, view.world_position.xyz) / max(scale, 1e-4),
        f32(leaf.leaf_id), f32(leaf.geometry + 2u), 0.0);
    out.interior = local;
    return out;
}

@vertex
fn vertex(vert: TemplateVertex, @builtin(instance_index) instance_index: u32, @builtin(vertex_index) vertex_index: u32) -> LeafVertexOutput {
    var out: LeafVertexOutput;
    let leaf = leaves[compacted[instance_index]];
    if (leaf.geometry != 0u) {
        return authored_vertex(vertex_index, leaf);
    }
    let plant = plants[leaf.plant_index];
    var parent_index = leaf.parent_branch;
    var parent = branches[parent_index];
    var hops = 0u;
    loop {
        if (parent.depth <= max_depth_for(draw.lod_bucket) || hops >= 3u) {
            break;
        }
        if (parent.major_parent == PARENT_NONE) {
            break;
        }
        parent_index = parent.major_parent;
        parent = branches[parent_index];
        hops = hops + 1u;
    }
    let wind_now = wind_field(
        plant.root.xz,
        WindInputs(view.wind.xy, view.lod_distances.x, view.wind.w, view.world_position.w),
    );
    let sample = world_sample(parent, leaf.attach_t, wind_now);
    let attach = attachment_frame(sample, leaf.twist);
    let is_drape = leaf.shape >= DRAPE_SHAPE;
    let shell = select(saturate(leaf.shape), 0.85, is_drape);
    let along_mix = mix(0.48, 0.08, shell);
    let up_mix = mix(0.42, 0.18, shell);
    var outward = normalize(
        leaf.facing * mix(0.62, 1.0, shell) + attach.along * along_mix + vec3<f32>(0.0, up_mix, 0.0),
    );
    if (is_drape) {
        outward = normalize(mix(-vec3<f32>(0.0, 1.0, 0.0), leaf.facing, 0.18) + attach.across * 0.08);
    }
    let across = normalize(cross(outward, attach.facing));
    let facing = cross(across, outward);
    let frame = LocalFrame(across, outward, facing);
    let v = vert.v_u.x;
    let u = vert.v_u.y;
    let size_scale = select(select(1.0, 1.28, draw.lod_bucket == 1u), 1.72, draw.lod_bucket == 2u);
    let card = leaf.size_m * size_scale;
    var world: vec3<f32>;
    if (is_drape) {
        // Near: thin strand (~22 cm). Far: a bit wider so the hanging mass still reads.
        let width = mix(0.46, 0.22, lod_detail(draw.lod_bucket));
        let hang = v * card;
        let sag = hang * (0.42 + 0.58 * v);
        let sway = wind_now * (v * v) * (1.0 - parent.stiffness) * 0.55;
        world = sample.position
            + across * (u * width)
            + outward * sag
            + vec3<f32>(sway.x, 0.0, sway.y);
        let flutter = sin(view.world_position.w * 3.4 + f32(leaf.leaf_id) * 0.017) * leaf.flutter * v;
        world = world + across * flutter * 1.6;
    } else {
        world = leaf_surface_vertex(sample.position, frame, card, u, v, leaf.fold);
        world = world + outward * (card * mix(0.22, 0.78, shell));
        let flutter = sin(view.world_position.w * 2.6 + f32(leaf.leaf_id) * 0.011) * leaf.flutter * v;
        world = world + frame.across * flutter + frame.facing * (flutter * 0.22);
    }
    var n = leaf_surface_normal(frame, u, leaf.fold);
    let style = (plant.flags >> 1u) & 3u;
    let cluster_detail = select(
        0.0,
        lod_detail(draw.lod_bucket),
        leaf_close_uses_cluster(style) && !is_drape,
    );
    n = leaf_cluster_outward_normal(n, outward, vec2<f32>(u, v), cluster_detail);
    let height_frac = saturate((world.y - plant.root.y) / max(plant.height_m, 1e-3));
    let radial = saturate(length(world.xz - plant.root.xz) / max(plant.crown_radius_m, 1e-3));
    let pal = grass_variation_palette(leaf.palette, plant.root.xz, leaf.leaf_id >> 3u);
    let layered = crown_layer_albedo(pal, height_frac, radial, shell, leaf.density_rank);
    var albedo = canopy_clump_albedo(layered, pal.root_rgb, height_frac, n, leaf.density_rank);
    if (is_drape) {
        let tint = drape_strand_tint(vec2<f32>(u, v), leaf.leaf_id);
        albedo = albedo * mix(vec3<f32>(0.84, 0.92, 0.88), vec3<f32>(1.16, 1.08, 0.86), tint);
    } else if (leaf_close_uses_cluster(style)) {
        let tint = leaf_cluster_tint(vec2<f32>(u, v), leaf.leaf_id);
        albedo = albedo * mix(vec3<f32>(0.82, 0.90, 0.88), vec3<f32>(1.14, 1.06, 0.90), tint);
    }
    albedo = albedo * canopy_interior_shade(height_frac, radial, shell, n);
    out.position = view.clip_from_world * vec4<f32>(world, 1.0);
    @if(TREE_SHADOW_DEPTH) {
        // Bevy's portable orthographic depth-clamp emulation retains casters
        // upstream of the cascade near plane, without an optional GPU feature.
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    out.world_position = world;
    out.world_normal = n;
    out.uv = vec2<f32>(u, v);
    out.albedo = albedo;
    out.clump_out = outward;
    out.pack = vec4<f32>(
        lod_detail(draw.lod_bucket),
        f32(leaf.leaf_id),
        select(0.0, 1.0, is_drape),
        f32(style),
    );
    out.interior = vec3<f32>(height_frac, radial, shell);
    return out;
}

@fragment
fn fragment(in: LeafVertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    if (in.pack.z >= 3.0) {
        return authored_fragment(in, front);
    }
    let detail = in.pack.x;
    let seed = u32(in.pack.y);
    let style = u32(in.pack.w + 0.5);
    var alpha = leaf_cluster_alpha_for_style(in.uv, seed, detail, style);
    if (in.pack.z > 0.5) {
        // Drapes always use the strand mask: far fills the curtain, near is stem + leaves.
        // Smooth/dither/crisp only change how those small leaves are cut.
        alpha = drape_strand_mask(in.uv, seed, detail, style);
    }
    if (!leaf_cluster_keep_for_style(alpha, in.position.xy, seed, detail, style)) {
        discard;
    }
    let n = normalize(select(-in.world_normal, in.world_normal, front));
    let color = tree_foliage_lit(in.albedo, n, in.world_position,
        view.world_position.xyz - in.world_position, 1.0, 0.35);
    return vec4<f32>(tree_finish_color(color), alpha);
}

// Same local-coordinate noise as LeafMaterial; immutable kit geometry above
// keeps its rim and interior holes in the same authored locations.
fn kit_hash13(p: vec3<f32>) -> f32 {
    let p3 = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    let d = dot(p3, p3.yzx + vec3<f32>(33.33, 33.33, 33.33));
    return fract((p3.x + p3.y) * p3.z + d);
}

fn kit_noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f0 = fract(p);
    let f = f0 * f0 * (vec3<f32>(3.0, 3.0, 3.0) - 2.0 * f0);

    let n000 = kit_hash13(i + vec3<f32>(0.0, 0.0, 0.0));
    let n100 = kit_hash13(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = kit_hash13(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = kit_hash13(i + vec3<f32>(1.0, 1.0, 0.0));

    let n001 = kit_hash13(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = kit_hash13(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = kit_hash13(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = kit_hash13(i + vec3<f32>(1.0, 1.0, 1.0));

    let nx00 = mix(n000, n100, f.x);
    let nx10 = mix(n010, n110, f.x);
    let nx01 = mix(n001, n101, f.x);
    let nx11 = mix(n011, n111, f.x);

    let nxy0 = mix(nx00, nx10, f.y);
    let nxy1 = mix(nx01, nx11, f.y);

    return mix(nxy0, nxy1, f.z);
}

/// Two-octave FBM — near and mid cheese (4 octaves do not read under overlap).
fn kit_fbm(p: vec3<f32>) -> f32 {
    let a = kit_noise(p) * 0.5;
    let b = kit_noise(p * 2.03) * 0.25;
    return (a + b) / 0.75;
}


fn authored_fragment(in: LeafVertexOutput, front: bool) -> vec4<f32> {
    let local = in.interior;
    let geometry = u32(in.pack.z + 0.5) - 2u;
    let n = normalize(select(-in.world_normal, in.world_normal, front));
    let tint_noise = kit_noise(local * 1.75);
    if (geometry == 2u || geometry == 3u || geometry == 5u) {
        // Fronds are opaque; their generated outline supplies the silhouette.
        let tint = mix(vec3<f32>(0.82, 0.95, 0.72), vec3<f32>(1.12, 1.04, 0.78), tint_noise);
        let color = tree_foliage_lit(in.albedo * tint, n, in.world_position,
            view.world_position.xyz - in.world_position, 1.0, 0.55);
        return vec4<f32>(tree_finish_color(color), 1.0);
    }
    let r = saturate(length(local));
    let alpha = authored_coverage(in);
    let color_noise = select(tint_noise,kit_noise(local*3.25),in.pack.x>=80.0);
    let tint = mix(vec3<f32>(0.94, 1.02, 0.96), vec3<f32>(1.08, 1.04, 0.94), color_noise);
    let brightness = mix(0.94, 1.08, color_noise);
    let wash = mix(0.90, 1.0, saturate(alpha * 1.25));
    let albedo = in.albedo * tint * brightness * wash;
    var occ = mix(0.72, 1.0, r);
    if (length(in.clump_out) > 1e-3) {
        let shade = saturate(dot(n, normalize(in.clump_out)));
        occ *= mix(0.68, 1.0, shade * shade);
    }
    occ = mix(occ, 1.0, saturate((in.pack.x - 32.0) / 48.0));
    // LeafMaterial is opaque after its discard tests. Fractional coverage here
    // turns authored crowns into a screen-door pattern on the shared MSAA
    // pipeline, which still supports alpha-to-coverage for experimental cards.
    let color = tree_foliage_lit(albedo, n, in.world_position,
        view.world_position.xyz - in.world_position, occ, 0.30);
    return vec4<f32>(tree_finish_color(color), 1.0);
}

// Shared color/depth coverage. No lighting/atlas bindings are accessed here.
fn authored_coverage(in:LeafVertexOutput)->f32 {
    let geometry=u32(in.pack.z+0.5)-2u;
    if (geometry==2u || geometry==3u || geometry==5u) { return 1.0; }
    let local=in.interior;
    let r = saturate(length(local));
    var radial_alpha = 1.0;
    var hole_alpha = 1.0;

    if (in.pack.x < 80.0) {
        if (r > 0.92) { discard; }
        let blot = 0.52 + 0.38 * kit_noise(local * 2.4);
        let rim_w = max(fwidth(r) * 2.0, 0.08);
        radial_alpha = smoothstep(0.0, rim_w, blot - r);
        if (radial_alpha < 0.08) { discard; }
        let hole = kit_fbm(local * 3.25) * 0.62 + kit_noise(local * 8.5) * 0.38;
        let hub = 1.0 - smoothstep(0.22, 0.62, r);
        let threshold = mix(0.22, 0.52, 1.0 - hub);
        let fw = max(fwidth(hole) * 1.35, 0.01);
        hole_alpha = smoothstep(threshold - fw, threshold + fw, hole);
        if (hole_alpha * radial_alpha < 0.08) { discard; }
    } else {
        hole_alpha = mix(0.85, 1.0, kit_noise(local * 3.25));
    }
    return hole_alpha * radial_alpha;
}

fn foliage_coverage(in:LeafVertexOutput)->f32 {
    if (in.pack.z>=3.0) { return authored_coverage(in); }
    let detail=in.pack.x;let seed=u32(in.pack.y);let style=u32(in.pack.w+0.5);
    var alpha=leaf_cluster_alpha_for_style(in.uv,seed,detail,style);
    if (in.pack.z>0.5) {alpha=drape_strand_mask(in.uv,seed,detail,style);}
    if (!leaf_cluster_keep_for_style(alpha,in.position.xy,seed,detail,style)) {discard;}
    return alpha;
}

// Depth-only cascade pass: identical geometry and cutouts, with no light or
// shadow-map bindings. Never sample the atlas currently being rendered.
@if(TREE_SHADOW_DEPTH)
@fragment
fn shadow_fragment(in: LeafVertexOutput) -> @builtin(frag_depth) f32 {
    let coverage = foliage_coverage(in);
    return in.unclipped_depth;
}
