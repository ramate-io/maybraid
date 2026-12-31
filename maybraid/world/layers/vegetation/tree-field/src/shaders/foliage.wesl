//! Hierarchical painted canopy tufts and experimental parent-attached cards.
//! Close-up style is packed in plant flags: smooth clumps, hashed dither, or crisp cutout.

import vegetation_tree_field::shaders::lighting::{tree_foliage_lit, tree_finish_color};
import vegetation_shaders::wesl::shadows::apply_fog;

import vegetation_shaders::wesl::curve::{
    attachment_frame, branch_rest_sample, leaf_surface_normal, leaf_surface_vertex, stable_frame,
    CurveSample, LocalFrame,
};
import vegetation_shaders::wesl::wind::{deform_along_curve, wind_field, WindInputs};
import vegetation_shaders::wesl::hash::{hash_u32_to_unit, value_noise_2};
import vegetation_tree_field::shaders::authored_lod::{is_conifer, palm_fan};
import vegetation_shaders::wesl::canopy::{baked_brush, canopy_brush, crown_paint};
import vegetation_shaders::wesl::tuft::{crown_vertices, TuftVertex, crown_surface, tuft_vertex, conifer_tuft_vertex};
import vegetation_shaders::wesl::foliage_mask::{
    foliage_needle_mask,
    foliage_hanging_mask_profile, HangingMaskParams,
};
import vegetation_shaders::wesl::shading::{
    canopy_clump_albedo, canopy_interior_shade, crown_layer_albedo, drape_strand_mask,
    drape_strand_tint, grass_variation_palette, leaf_close_uses_cluster,
    leaf_cluster_alpha_for_style, leaf_cluster_keep_for_style, leaf_cluster_outward_normal,
    leaf_cluster_tint, leaf_painterly_lit,
};
import vegetation_shaders::wesl::layout::{GrassDrawParams, GrassViewUniform};
import vegetation_tree_field::shaders::layout::{BranchDescriptor, LeafDescriptor, PlantDescriptor, pose_point, pose_vector};
import vegetation_tree_field::shaders::foliage_kits::{foliage_kit, KitVertex};
import vegetation_tree_field::shaders::authored::{authored_wind, authored_normal};
import vegetation_tree_field::shaders::palm::{palm_vertex,palm_fan_vertex};
import vegetation_tree_field::shaders::caster::{crown_envelope, silhouette, crown_coverage};
import vegetation_tree_field::shaders::hanging::{hanging_spray, hanging_uv, hanging_panel};

@group(0) @binding(0) var<uniform> view: GrassViewUniform;
@group(0) @binding(1) var<storage, read> plants: array<PlantDescriptor>;
@group(0) @binding(2) var<storage, read> branches: array<BranchDescriptor>;
@group(0) @binding(3) var<storage, read> leaves: array<LeafDescriptor>;
@group(0) @binding(4) var<storage, read> compacted: array<u32>;
@group(0) @binding(5) var<uniform> draw: GrassDrawParams;

@group(0) @binding(6) var brush_field: texture_2d<f32>;
@group(0) @binding(7) var crown_field: texture_3d<f32>;
@group(0) @binding(8) var paint_filter: sampler;
@group(0) @binding(9) var fan_atlas: texture_2d<f32>;

const PARENT_NONE: u32 = 0xFFFFFFFFu;
const DRAPE_SHAPE: f32 = 1.5;

struct TemplateVertex {
    @location(0) v_u: vec2<f32>,
}

struct LeafVertexOutput {
    @if(TREE_SHADOW_DEPTH)
    @location(8) unclipped_depth: f32,
    @builtin(position) @invariant position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) albedo: vec3<f32>,
    // Per-leaf categorical data must not be perspective interpolated: rounding
    // authored CheapBall's tag 3.0 below 3 sent alternating fragments through
    // the experimental drape branch, producing a screen-grid artifact.
    @location(4) @interpolate(flat) pack: vec4<f32>,
    @location(5) interior: vec3<f32>,
    @location(7) world_position: vec3<f32>,
    // Pre-wind plant coordinates for the wash (xy) and skylight (z).
    @location(3) canopy_position: vec3<f32>,
    // Stable washes by plant and bough, shared by both sides of each fan.
    @location(6) @interpolate(flat) canopy_tone: vec2<f32>,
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

// Anchor species hues to the root, shared by the canopy core and the
// detailed leaves. Keep the authored blossom colours on flowering trees.
fn grove_color(p: PlantDescriptor, source: vec3<f32>, draw_tone: f32) -> vec3<f32> {
    let drift = value_noise_2(p.root.xz * 0.017);
    let season = smoothstep(0.24, 0.81, 0.54 * drift + 0.46 * draw_tone);
    var tint = mix(vec3<f32>(0.24,0.58,0.16),vec3<f32>(0.83,0.82,0.21),season);
    if (is_conifer(p.species)) {
        tint = mix(vec3<f32>(0.048,0.21,0.15),vec3<f32>(0.29,0.48,0.24),season);
    } else if (p.species < 5.5) {
        // Palms and banyans.
        tint = mix(vec3<f32>(0.049,0.36,0.13),vec3<f32>(0.43,0.74,0.105),season);
    } else if (p.species < 6.5) {
        // Braid oaks range from deep olive to copper.
        tint = mix(vec3<f32>(0.21,0.35,0.065),vec3<f32>(0.86,0.55,0.09),season);
    }
    // Apply the regional wash only to green foliage. Blue Moon and
    // cyan fronds also have more green than red in linear RGB.
    let foliage = smoothstep(-0.01, 0.10, source.g - max(source.r,source.b));
    return mix(source, tint * (0.55 + source.g), foliage * 0.79);
}

// The GPU expands compact poses; no per-plant surface mesh is allocated.
fn authored_vertex(vertex_index: u32, leaf: LeafDescriptor, core: bool) -> LeafVertexOutput {
    var out: LeafVertexOutput;
    let plant = plants[leaf.plant_index];
    let conifer = !core && is_conifer(plant.species);
    let tufted = core || leaf.geometry==1u || leaf.geometry==4u;
    if (!core && !conifer && tufted
        && vertex_index>=crown_vertices(draw.lod_bucket)) {
        out.position=vec4<f32>(0.0,0.0,0.0,1.0);
        return out;
    }
    let wind = wind_field(plant.root.xz,WindInputs(view.wind.xy,view.lod_distances.x,view.wind.w,view.world_position.w));
    out.canopy_position=vec3<f32>(0.0);
    out.canopy_tone=vec2<f32>(hash_u32_to_unit(plant.seed^plant.plant_id),
        hash_u32_to_unit(leaf.leaf_id^0xa0761d65u));
    if (!core && leaf.geometry == 5u) {
        var surface: KitVertex;
        if (draw.lod_bucket == 2u && palm_fan(view,plant)) {
            surface = palm_fan_vertex(plant,vertex_index,wind);
        } else {
            surface = palm_vertex(leaf,plant,draw.lod_bucket,vertex_index,wind,view.world_position.w,view.wind.w);
        }
        out.world_position = pose_point(plant, surface.position);
        out.position = view.clip_from_world * vec4<f32>(out.world_position, 1.0);
        @if(TREE_SHADOW_DEPTH) {
            out.unclipped_depth = out.position.z;
            out.position.z = min(out.position.z, 1.0);
        }
        out.world_normal = pose_vector(plant, surface.normal);
        out.albedo=grove_color(plant, leaf.palette, out.canopy_tone.x);
        out.uv=vec2<f32>(0.5,saturate(length(surface.position-leaf.origin)/max(leaf.size_m*length(leaf.axis_x),0.001)));
        if (plant.species == 1.0 || plant.species == 2.0) {
            // New leaves face upwards. Cool the hanging skirt and let
            // the raised tips catch more light without another texture.
            let young = smoothstep(-0.32,0.78,normalize(leaf.axis_x).y);
            let light = 0.54*young + 0.29*out.uv.y + 0.17*out.canopy_tone.y;
            out.albedo *= mix(vec3<f32>(0.28,0.51,0.66),vec3<f32>(1.43,1.21,0.73),light);
        }
        out.pack=vec4<f32>(0.0,f32(leaf.leaf_id),7.0,0.0);out.interior=vec3<f32>(0.5);
        return out;
    }
    var kit: KitVertex;
    var tuft_grid=vec2<f32>(0.0);
    var tuft_group=0u;
    if (tufted) {
        var tuft: TuftVertex;
        if (core) {
            tuft = crown_surface(plant.seed ^ leaf.leaf_id, leaf.geometry == 4u, draw.lod_bucket, vertex_index, 0.84, 0.80);
        } else if (conifer) {
            tuft = conifer_tuft_vertex(leaf.leaf_id, draw.lod_bucket, vertex_index);
        } else {
            tuft = tuft_vertex(plant.seed ^ leaf.leaf_id, leaf.geometry == 4u, draw.lod_bucket, vertex_index);
        }
        kit=KitVertex(tuft.position,tuft.normal);
        // Continuous lobe coordinates avoid switching mask projections across
        // curved normals.
        tuft_grid=tuft.uv;
        tuft_group=tuft.group_id;
    } else if (!core && leaf.geometry==6u) {
        kit=hanging_spray(leaf,draw.lod_bucket,vertex_index);
        let uv=hanging_uv(leaf,draw.lod_bucket,vertex_index);
        // Honu's short accents are sparse leafy vines; Sope keeps its longer
        // willow fringe. The catalog owns these actual species identities.
        let vine=plant.species>2.5 && plant.species<3.5;
        let spread=smoothstep(0.0,0.12,uv.y)*select(1.0,0.62,vine);
        // Collapse the full top edge to its authored anchor. Existing lower
        // taper ends at a point; both treatments remain inside source bounds.
        kit.position=vec3<f32>(kit.position.x*spread,kit.position.y,kit.position.z*spread);
        kit.normal=normalize(kit.normal/vec3<f32>(max(spread,0.08),1.0,max(spread,0.08)));
    } else {
        kit=foliage_kit(leaf.geometry,draw.lod_bucket,vertex_index);
    }
    let local = kit.position;
    let rest=leaf.origin + leaf.axis_x * local.x + leaf.axis_y * local.y + leaf.axis_z * local.z;
    let world = authored_wind(rest,plant,wind);
    // Cofactor normal transform also handles composed nonuniform placements.
    let n = normalize(cross(leaf.axis_y, leaf.axis_z) * kit.normal.x
        + cross(leaf.axis_z, leaf.axis_x) * kit.normal.y
        + cross(leaf.axis_x, leaf.axis_y) * kit.normal.z)
        * sign(dot(leaf.axis_x, cross(leaf.axis_y, leaf.axis_z)));
    out.world_position = pose_point(plant, world);
    out.position = view.clip_from_world * vec4<f32>(out.world_position, 1.0);
    @if(TREE_SHADOW_DEPTH) {
        // Bevy's portable orthographic depth-clamp emulation retains casters
        // upstream of the cascade near plane, without an optional GPU feature.
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    out.world_normal = pose_vector(plant, authored_normal(n,rest,plant,wind));
    out.uv = local.xy;
    if (tufted) {out.uv=tuft_grid;}
    out.albedo = grove_color(plant, leaf.palette, out.canopy_tone.x);
    out.pack = vec4<f32>(leaf.size_m,
        f32(leaf.leaf_id)+f32(tuft_group)*131.0, f32(leaf.geometry + 2u), 0.0);
    if (tufted) {
        // Painted body -1, fringe 0, needle spray 2.
        out.pack.w=select(select(0.0,-1.0,tuft_group==0u),2.0,conifer);
    }
    if (!core && leaf.geometry==6u) {
        out.uv=hanging_uv(leaf,draw.lod_bucket,vertex_index);
        out.pack.y+=f32(hanging_panel(draw.lod_bucket,vertex_index))*65537.0;
        out.pack.w=select(0.0,1.0,plant.species>2.5 && plant.species<3.5);
    }
    out.canopy_tone.y=hash_u32_to_unit(u32(out.pack.y)^0xa0761d65u);
    if (tufted && !conifer) {
        // Shared, oblique projection in the original plant frame. Project
        // before wind and pose so the washes follow the crown through a fall.
        // The seed slot is free after computing canopy_tone for broadleaf.
        // Convert its authored span to pixels once for the whole clump.
        let clip = view.clip_from_world;
        let scale = length(vec3<f32>(clip[0].y,clip[1].y,clip[2].y));
        let range_m = distance(view.world_position.xyz,pose_point(plant,leaf.origin));
        let depth = select(max(0.01,range_m),1.0,view.resolution.w>0.5);
        out.pack.y = 0.5 * scale * view.resolution.y * leaf.size_m / depth;
        let relative=rest-plant.root;
        let region_scale=clamp(plant.crown_radius_m*0.22,1.0,20.0);
        // A stable skylight gradient across the whole plant carries the
        // shade under higher boughs beyond the last shadow cascade.
        let skylight=smoothstep(0.36,0.94,relative.y/max(plant.aabb_max.y-plant.root.y,0.01));
        let wash=vec2<f32>(relative.x-0.63*relative.z,
            dot(relative,plant.up)+0.28*relative.x)/region_scale+vec2<f32>(out.canopy_tone.x*64.0);
        out.canopy_position=vec3<f32>(wash,skylight);
    }
    out.interior = local;
    return out;
}

@vertex
fn crown_vertex(@builtin(instance_index) instance_index: u32, @builtin(vertex_index) vertex_index: u32) -> LeafVertexOutput {
    let slot = u32(view.counts.y) - 1u - instance_index;
    return authored_vertex(vertex_index, leaves[compacted[slot]], true);
}

@vertex
fn vertex(vert: TemplateVertex, @builtin(instance_index) instance_index: u32, @builtin(vertex_index) vertex_index: u32) -> LeafVertexOutput {
    var out: LeafVertexOutput;
    // Base vertices distinguish the two compact draws.
    if (vertex_index >= draw.vertex_count && view.resolution.w < -1.5) {
        if (vertex_index >= draw.vertex_count + 12u) {
            let indexed = u32(view.counts.z) + instance_index;
            return authored_vertex(vertex_index - draw.vertex_count - 12u, leaves[compacted[indexed]], false);
        }
        let slot = u32(view.counts.z) - 1u - instance_index;
        return authored_vertex(vertex_index - draw.vertex_count, leaves[compacted[slot]], false);
    }
    let leaf = leaves[compacted[instance_index]];
    if (leaf.geometry != 0u) {
        return authored_vertex(vertex_index, leaf, false);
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
    out.world_position = pose_point(plant, world);
    out.position = view.clip_from_world * vec4<f32>(out.world_position, 1.0);
    @if(TREE_SHADOW_DEPTH) {
        // Bevy's portable orthographic depth-clamp emulation retains casters
        // upstream of the cascade near plane, without an optional GPU feature.
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    out.world_normal = pose_vector(plant, n);
    out.uv = vec2<f32>(u, v);
    out.albedo = albedo;
    out.pack = vec4<f32>(
        lod_detail(draw.lod_bucket),
        f32(leaf.leaf_id),
        select(0.0, 1.0, is_drape),
        f32(style),
    );
    out.interior = vec3<f32>(height_frac, radial, shell);
    out.canopy_position=vec3<f32>(0.0);out.canopy_tone=vec2<f32>(0.0);
    return out;
}

@fragment
fn fragment(in: LeafVertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let footprint=max(length(dpdx(in.world_position)),length(dpdy(in.world_position)));
    if (in.pack.z >= 3.0) {
        return authored_fragment(in, front, footprint);
    }
    var alpha = 1.0;
    @if(!TREE_SHADE_VISIBLE) {
        alpha = foliage_coverage(in,footprint);
    }
    let n = normalize(select(-in.world_normal, in.world_normal, front));
    @if(WORLD_UNLIT || WORLD_FLAT) return vec4<f32>(in.albedo, alpha);
    let color = tree_foliage_lit(in.albedo, n, in.world_position,
        view.world_position.xyz - in.world_position, 1.0, 0.35);
    return vec4<f32>(tree_finish_color(apply_fog(color,in.world_position)), alpha);
}

// Mix pigments in linear color. Give each green crown its own jade-to-ochre
// range, while letting red, gold, violet and cyan retain their authored hue.
fn foliage_painted_palette(source:vec3<f32>,tone:f32,warmth:f32)->vec3<f32> {
    let green=smoothstep(-0.04,0.21,(source.g-max(source.r,source.b))/max(source.g,0.025));
    let cool=source*vec3<f32>(0.38,0.51,0.65);
    let warm=source*vec3<f32>(1.27,1.15,0.91);
    // Anchor the wash to the authored leaf hue. Blue spruce holds
    // a cool shadow while olive crowns pick up warm light sooner.
    let family = smoothstep(-0.44,0.54,(source.r-source.b)/max(source.g,0.025));
    let hue = mix(family,tone,0.52);
    let shade=mix(vec3<f32>(0.09,0.32,0.33),vec3<f32>(0.29,0.36,0.16),hue);
    let leaf=mix(vec3<f32>(0.18,0.82,0.43),vec3<f32>(1.12,1.04,0.20),hue);
    let copper=mix(vec3<f32>(0.34,0.075,0.24),vec3<f32>(1.70,0.45,0.10),warmth);
    let light=mix(shade,leaf,smoothstep(0.14,0.88,warmth));
    let gold=vec3<f32>(0.89,0.61,0.14)*smoothstep(0.75,1.0,warmth);
    let wash=mix(light+gold,copper,smoothstep(0.84,0.99,tone)*mix(0.28,1.0,family))*source.g;
    return mix(mix(cool,warm,warmth),wash,0.26*green);
}

// Shared color/depth cutouts. Return the pigment and highlight of the
// surviving cluster. The equal-depth variant needs only the pigments.
fn authored_coverage(in:LeafVertexOutput,footprint:f32)->vec2<f32> {
    let geometry=u32(in.pack.z+0.5)-2u;
    let seed=u32(in.pack.y);
    let detail=1.0-smoothstep(0.055,0.22,footprint);
    if (geometry==5u) {return vec2<f32>(0.5,0.0);}
    if (geometry==2u || geometry==3u) {
        // The straight frond kits run along local Y. Break up the hard
        // outer edges while retaining a continuous stem and a painted tip.
        let across=abs(in.uv.x)*12.0;
        let r=in.uv.y*15.0-across*0.64+in.canopy_tone.y;
        let tooth=abs(fract(r)-0.5);
        @if(!TREE_SHADE_VISIBLE)
        if (across>0.96-detail*(0.52-0.84*tooth)) { discard; }
        return vec2<f32>(0.35+tooth*0.55,0.0);
    }
    if (geometry==6u) {
        @if(!TREE_SHADE_VISIBLE) {
            var params=HangingMaskParams(20.0,26.0,38.0,0.60,1.0);
            var leaf_spread=1.0;
            if (in.pack.w>0.5) {
                params=HangingMaskParams(6.0,12.0,19.0,0.78,1.0);
                leaf_spread=2.2;
            }
            let occupancy=foliage_hanging_mask_profile(in.uv,seed,params,detail,leaf_spread);
            if (occupancy<0.44) {discard;}
        }
        return vec2<f32>(0.5,0.0);
    }
    if (in.pack.w>1.5) {
        // Sweep short sprays out from the spine. Keep the grouped
        // silhouette as the fine needles disappear in the distance.
        let side=abs(in.uv.x);
        let t=in.uv.y;
        let phase=in.canopy_tone.y+0.37*sign(in.uv.x);
        let arc=t*7.6-side*(0.93+0.38*t)+phase;
        let spray=abs(fract(arc)-0.5)*2.0;
        let barb=abs(fract(arc*3.1-side*0.87)-0.5)*2.0;
        let crisp=1.0-smoothstep(0.035,0.13,footprint);
        let spray_width=0.58+0.53*spray+0.14*(barb-0.5)*crisp;
        @if(!TREE_SHADE_VISIBLE) {
            let uv=vec2<f32>(in.uv.x/mix(1.0,spray_width,detail),t);
            let needles=foliage_needle_mask(uv,seed,detail,18.0);
            if (needles<0.30) {discard;}
        }
        let pigment=0.26+0.40*smoothstep(0.12,0.92,t)
            +0.42*(spray-0.5)*detail+0.30*(barb-0.5)*crisp;
        return vec2<f32>(pigment,0.0);
    }
    return broadleaf_paint(in);
}

fn fan_paint(in:LeafVertexOutput, detail:f32) -> vec2<f32> {
    @if(TREE_BRUSH_ATLAS)
    return baked_brush(fan_atlas,paint_filter,in.uv,in.canopy_tone.y,in.pack.y);
    @if(!TREE_BRUSH_ATLAS)
    return canopy_brush(brush_field,paint_filter,in.canopy_position.xy,in.uv,clamp(in.pack.x,7.0,12.0),in.canopy_tone.y,detail);
}

fn broadleaf_paint(in:LeafVertexOutput) -> vec2<f32> {
    if (in.pack.w<0.0) {
        let toward=select(view.world_position.xyz-in.world_position,
            view.world_from_clip[2].xyz,view.resolution.w>0.5);
        let facing=abs(dot(normalize(in.world_normal),normalize(toward)));
        let paint=crown_paint(crown_field,paint_filter,in.interior,in.canopy_tone.y,facing,in.pack.y);
        @if(!TREE_SHADE_VISIBLE)
        if (paint.x<0.0) {discard;}
        return paint.yz;
    }
    let fringe=smoothstep(12.0,65.0,in.pack.y);
    let brush=fan_paint(in,fringe);
    @if(!TREE_SHADE_VISIBLE)
    if (brush.x<0.0) {discard;}
    return vec2<f32>(brush.y,fringe*smoothstep(0.49,0.78,brush.y));
}

fn authored_fragment(in: LeafVertexOutput, front: bool, footprint:f32) -> vec4<f32> {
    @if(TREE_CORE) let paint_sample=broadleaf_paint(in);
    @if(!TREE_CORE) let paint_sample=authored_coverage(in,footprint);
    @if(WORLD_FLAT) return vec4<f32>(in.albedo, 1.0);
    let pigment=paint_sample.x;
    let fleck=paint_sample.y;
    let geometry=u32(in.pack.z+0.5)-2u;
    @if(TREE_CORE) let broadleaf=true;
    @if(!TREE_CORE) let broadleaf=(geometry==1u || geometry==4u) && in.pack.w<1.5;
    // Broadleaf normals encode a volume. Only thin fronds and sprays should
    // reverse their lighting when seen from the other side of the surface.
    let n=normalize(select(-in.world_normal,in.world_normal,front || broadleaf));
    let tip=smoothstep(0.22,0.92,in.uv.y);
    let upper=smoothstep(-0.55,0.76,n.y);
    let variation=in.canopy_tone.y;
    let group=smoothstep(0.37,0.63,pigment);
    var warmth=saturate(0.50*group+0.40*upper+0.25*tip+0.24*(variation-0.5)-0.10);
    var occ=mix(0.68,1.0,smoothstep(0.12,0.72,length(in.interior)));
    var transmission=0.21;
    if (broadleaf) {
        // Cool interior, illuminated shoulders and a broken warm rim.
        let outside=smoothstep(0.21,0.56,length(in.interior));
        warmth=saturate(0.43*group+0.42*upper+0.16*outside+0.27*fleck
            +0.27*in.canopy_position.z+0.24*(variation-0.5)-0.19);
        occ=0.34+0.22*upper+0.12*outside+0.12*group+0.20*in.canopy_position.z;
        transmission=0.33;
    } else if (in.pack.w>1.5) {
        // Cool recessed branches with yellow-green light on new tips.
        occ=0.46+0.64*pigment+0.19*upper;
        warmth=saturate(0.58*pigment+0.24*upper+0.29*tip+0.24*(variation-0.5));
        transmission=0.30;
    } else if (geometry==2u || geometry==3u || geometry==5u) {
        warmth=0.23+tip*0.39+0.18*variation+0.26*(pigment-0.35);
        occ=0.74+0.30*pigment+0.09*tip;
        transmission=0.30;
    } else if (geometry==6u) {
        // Long ribbons share the crown wash and pick up light as they separate.
        warmth=0.28+0.33*tip+0.28*value_noise_2(in.uv*vec2<f32>(4.1,2.5)+vec2<f32>(variation));
        occ=0.98;
        transmission=0.40;
    }
    let albedo=foliage_painted_palette(in.albedo,in.canopy_tone.x,warmth)*mix(0.91,1.09,variation);
    @if(WORLD_UNLIT) return vec4<f32>(albedo, 1.0);
    let color=tree_foliage_lit(albedo,n,in.world_position,
        view.world_position.xyz-in.world_position,occ,transmission);
    let needles=select(vec3<f32>(1.0),mix(vec3<f32>(0.66,0.78,0.94),
        vec3<f32>(1.73,1.40,0.81),smoothstep(0.33,0.86,pigment)),in.pack.w>1.5);
    let paint=color*needles*select(1.0,1.19+0.72*fleck+0.49*in.canopy_position.z,broadleaf);
    return vec4<f32>(tree_finish_color(apply_fog(paint,in.world_position)),1.0);
}

fn foliage_coverage(in:LeafVertexOutput,footprint:f32)->f32 {
    if (in.pack.z>=3.0) { return authored_coverage(in,footprint).x; }
    let detail=in.pack.x;let seed=u32(in.pack.y);let style=u32(in.pack.w+0.5);
    var alpha=leaf_cluster_alpha_for_style(in.uv,seed,detail,style);
    if (in.pack.z>0.5) {alpha=drape_strand_mask(in.uv,seed,detail,style);}
    if (!leaf_cluster_keep_for_style(alpha,in.position.xy,seed,detail,style)) {discard;}
    return alpha;
}

@fragment
fn crown_fragment(in: LeafVertexOutput) -> @location(0) vec4<f32> {
    return authored_fragment(in, true, 0.0);
}

// The body has no alpha test or texture dependencies. Both the depth
// and equal-depth color draws use the same indexed vertex program.
@fragment
fn solid_fragment() -> @location(0) vec4<f32> {
    return vec4<f32>(1.0);
}

@fragment
fn fringe_fragment(in: LeafVertexOutput) -> @location(0) vec4<f32> {
    let brush = fan_paint(in,1.0);
    if (brush.x < 0.0) { discard; }
    return vec4<f32>(1.0);
}

// Diagnostic for the visible-pass cost at identical coverage.
@fragment
fn flat_fragment(in: LeafVertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(in.albedo, 1.0);
}

// Camera depth uses the exact same vertex stage and cutouts. Color writes
// are masked in the pipeline. No shadow sampling or lighting runs here.
@fragment
fn coverage_fragment(in: LeafVertexOutput) -> @location(0) vec4<f32> {
    let footprint=max(length(dpdx(in.world_position)),length(dpdy(in.world_position)));
    let alpha=foliage_coverage(in,footprint);
    return vec4<f32>(0.0,0.0,0.0,alpha);
}

// Shared depth has no color attachments. Keep the same cutout function.
@fragment
fn prepass_fragment(in: LeafVertexOutput) {
    let footprint=max(length(dpdx(in.world_position)),length(dpdy(in.world_position)));
    let alpha=foliage_coverage(in,footprint);
}

// Depth-only cascade pass: identical geometry and cutouts, with no light or
// shadow-map bindings. Never sample the atlas currently being rendered.
@if(TREE_SHADOW_DEPTH)
@fragment
fn shadow_fragment(in: LeafVertexOutput) -> @builtin(frag_depth) f32 {
    let footprint=max(length(dpdx(in.world_position)),length(dpdy(in.world_position)));
    let coverage = foliage_coverage(in,footprint);
    return in.unclipped_depth;
}

struct CrownShadow {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) seed: f32,
}

@if(TREE_SHADOW_DEPTH)
@vertex
fn proxy_vertex(vert: TemplateVertex, @builtin(instance_index) instance: u32) -> CrownShadow {
    let leaf = leaves[compacted[instance]];
    let plant = plants[leaf.plant_index];
    let wind = wind_field(plant.root.xz, WindInputs(view.wind.xy, view.lod_distances.x, view.wind.w, view.world_position.w));
    var envelope = crown_envelope(leaf);
    var center = authored_wind(envelope.center, plant, wind);
    if (leaf.geometry == 0u) {
        let branch = branches[leaf.parent_branch];
        center = world_sample(branch, leaf.attach_t, wind).position + leaf.facing * (0.38 * leaf.size_m);
        let s = 0.45 * leaf.size_m;
        envelope.axes = mat3x3<f32>(vec3<f32>(s,0,0),vec3<f32>(0,s,0),vec3<f32>(0,0,s));
    }
    let axes = mat3x3<f32>(pose_vector(plant, envelope.axes[0]),
        pose_vector(plant, envelope.axes[1]), pose_vector(plant, envelope.axes[2]));
    let world = pose_point(plant, center) + silhouette(view.clip_from_world, axes, vert.v_u);
    var clip = view.clip_from_world * vec4<f32>(world, 1.0);
    clip.z = min(clip.z, clip.w);
    return CrownShadow(clip, vert.v_u, 97.0 * hash_u32_to_unit(leaf.leaf_id ^ plant.seed));
}

@if(TREE_SHADOW_DEPTH)
@fragment
fn proxy_fragment(in: CrownShadow) {
    if (!crown_coverage(in.uv, in.seed)) { discard; }
}
