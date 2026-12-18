//! Hierarchical painted canopy tufts and experimental parent-attached cards.
//! Close-up style is packed in plant flags: smooth clumps, hashed dither, or crisp cutout.

import vegetation_tree_field::shaders::lighting::{tree_foliage_lit, tree_finish_color};
import vegetation_shaders::wesl::shadows::apply_fog;

import vegetation_shaders::wesl::curve::{
    attachment_frame, branch_rest_sample, leaf_surface_normal, leaf_surface_vertex, stable_frame,
    CurveSample, LocalFrame,
};
import vegetation_shaders::wesl::wind::{deform_along_curve, wind_field, WindInputs};
import vegetation_shaders::wesl::hash::{hash_u32, hash_u32_to_unit};
import vegetation_shaders::wesl::canopy::{canopy_field, canopy_supported_density, CanopyFieldParams};
import vegetation_shaders::wesl::tuft::{TuftVertex, tuft_vertex, conifer_tuft_vertex};
import vegetation_shaders::wesl::foliage_mask::{
    foliage_noise3, foliage_leaf_field, foliage_needle_mask,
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
import vegetation_tree_field::shaders::palm::palm_vertex;
import vegetation_tree_field::shaders::caster::{crown_envelope, silhouette, crown_coverage};
import vegetation_tree_field::shaders::hanging::{hanging_spray, hanging_uv, hanging_panel};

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
    @location(6) mask_normal: vec3<f32>,
    @location(7) world_position: vec3<f32>,
    // Shared, pre-wind plant coordinates keep gaps coherent across leaf poses.
    @location(9) canopy_position: vec3<f32>,
    @location(10) @interpolate(flat) canopy_seed: u32,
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

// The GPU expands compact poses; no per-plant surface mesh is allocated.
fn authored_vertex(vertex_index: u32, leaf: LeafDescriptor) -> LeafVertexOutput {
    var out: LeafVertexOutput;
    let plant = plants[leaf.plant_index];
    let wind = wind_field(plant.root.xz,WindInputs(view.wind.xy,view.lod_distances.x,view.wind.w,view.world_position.w));
    if (leaf.geometry == 5u) {
        let surface=palm_vertex(leaf,plant,draw.lod_bucket,vertex_index,wind,view.world_position.w,view.wind.w);
        out.position=view.clip_from_world*vec4<f32>(pose_point(plant,surface.position),1.0);
        @if(TREE_SHADOW_DEPTH) {
            out.unclipped_depth = out.position.z;
            out.position.z = min(out.position.z, 1.0);
        }
        out.world_position=pose_point(plant,surface.position);out.world_normal=pose_vector(plant,surface.normal);out.mask_normal=surface.normal;
        out.albedo=leaf.palette;
        out.uv=vec2<f32>(0.5,saturate(length(surface.position-leaf.origin)/max(leaf.size_m*length(leaf.axis_x),0.001)));
        out.clump_out=surface.position-plant.root;
        out.pack=vec4<f32>(0.0,f32(leaf.leaf_id),7.0,0.0);out.interior=vec3<f32>(0.5);
        out.canopy_position=vec3<f32>(0.0);out.canopy_seed=0u;
        return out;
    }
    var kit = foliage_kit(leaf.geometry, draw.lod_bucket, vertex_index);
    var tuft_grid=vec2<f32>(0.0);
    var tuft_group=0u;
    // AuthoredSpecies::FriendsConifer through TemperateConifer.
    let conifer = plant.species >= 8.5 && plant.species < 12.5;
    if (leaf.geometry==1u || leaf.geometry==4u) {
        var tuft: TuftVertex;
        if (conifer) {
            tuft = conifer_tuft_vertex(leaf.leaf_id, draw.lod_bucket, vertex_index);
        } else {
            tuft = tuft_vertex(leaf.leaf_id, leaf.geometry == 4u, draw.lod_bucket, vertex_index);
        }
        kit=KitVertex(tuft.position,tuft.normal);
        // Continuous lobe coordinates avoid switching mask projections across
        // curved normals. Approximate unit-space width/length sets leaf scale.
        tuft_grid=tuft.uv*vec2<f32>(0.40,0.78);
        tuft_group=tuft.group_id;
    } else if (leaf.geometry==6u) {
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
    }
    let local = kit.position;
    let rest=leaf.origin + leaf.axis_x * local.x + leaf.axis_y * local.y + leaf.axis_z * local.z;
    let world = authored_wind(rest,plant,wind);
    // Cofactor normal transform also handles composed nonuniform placements.
    let n = normalize(cross(leaf.axis_y, leaf.axis_z) * kit.normal.x
        + cross(leaf.axis_z, leaf.axis_x) * kit.normal.y
        + cross(leaf.axis_x, leaf.axis_y) * kit.normal.z)
        * sign(dot(leaf.axis_x, cross(leaf.axis_y, leaf.axis_z)));
    let scale = max(max(length(leaf.axis_x), length(leaf.axis_y)), length(leaf.axis_z));
    out.position = view.clip_from_world * vec4<f32>(pose_point(plant, world), 1.0);
    @if(TREE_SHADOW_DEPTH) {
        // Bevy's portable orthographic depth-clamp emulation retains casters
        // upstream of the cascade near plane, without an optional GPU feature.
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    out.world_position = pose_point(plant, world);
    out.world_normal = pose_vector(plant, authored_normal(n,rest,plant,wind));
    out.mask_normal = kit.normal;
    out.uv = local.xy;
    if (leaf.geometry==1u || leaf.geometry==4u) {out.uv=tuft_grid;}
    out.albedo = leaf.palette;
    out.clump_out = world - plants[leaf.plant_index].root;
    out.pack = vec4<f32>(scale,
        f32(leaf.leaf_id)+f32(tuft_group)*131.0, f32(leaf.geometry + 2u), 0.0);
    if ((leaf.geometry==1u || leaf.geometry==4u) && conifer) {
        out.pack.w=2.0;
    }
    if (leaf.geometry==6u) {
        out.uv=hanging_uv(leaf,draw.lod_bucket,vertex_index);
        out.pack.y+=f32(hanging_panel(draw.lod_bucket,vertex_index))*65537.0;
        out.pack.w=select(0.0,1.0,plant.species>2.5 && plant.species<3.5);
    }
    out.canopy_seed=plant.seed^plant.plant_id;
    let angle=hash_u32_to_unit(out.canopy_seed)*6.2831853;
    let frame=stable_frame(plant.up,vec3<f32>(cos(angle),0.0,sin(angle)));
    let relative=rest-plant.root;
    // Major gaps scale with the crown, while keeping readable tufts on massives.
    let region_scale=clamp(plant.crown_radius_m*0.22,1.0,20.0);
    out.canopy_position=vec3<f32>(dot(relative,frame.across),dot(relative,frame.along),
        dot(relative,frame.facing))/region_scale;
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
    out.position = view.clip_from_world * vec4<f32>(pose_point(plant, world), 1.0);
    @if(TREE_SHADOW_DEPTH) {
        // Bevy's portable orthographic depth-clamp emulation retains casters
        // upstream of the cascade near plane, without an optional GPU feature.
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    out.world_position = pose_point(plant, world);
    out.world_normal = pose_vector(plant, n);
    out.mask_normal = n;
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
    out.canopy_position=vec3<f32>(0.0);out.canopy_seed=0u;
    return out;
}

@fragment
fn fragment(in: LeafVertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let footprint=max(length(dpdx(in.world_position)),length(dpdy(in.world_position)));
    if (in.pack.z >= 3.0) {
        return authored_fragment(in, front, footprint);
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
    return vec4<f32>(tree_finish_color(apply_fog(color,in.world_position)), alpha);
}

// Keep unusual authored hues (violet, cyan, red, gold) instead of rebuilding
// every species from its green channel. Natural greens receive the ochre wash.
fn foliage_painted_palette(source:vec3<f32>,warmth:f32)->vec3<f32> {
    let green=max(source.g,0.025);
    let other=max(max(source.r,source.b),0.015);
    let accent=1.0-smoothstep(1.08,1.55,green/other);
    let cool=mix(vec3<f32>(green*0.24,green*0.66,green*0.57),source*vec3<f32>(0.72,0.80,1.02),accent);
    let warm=mix(vec3<f32>(green*1.18,green*1.30,green*0.32),source*1.13,accent);
    return mix(mix(cool,warm,warmth),source,0.18);
}

fn authored_fragment(in: LeafVertexOutput, front: bool, footprint:f32) -> vec4<f32> {
    let coverage=authored_coverage(in,footprint);
    let local=in.interior;
    let geometry=u32(in.pack.z+0.5)-2u;
    let n=normalize(select(-in.world_normal,in.world_normal,front));
    let variation=hash_u32_to_unit(u32(in.pack.y)^0xa0761d65u);
    if (geometry==2u || geometry==3u || geometry==5u) {
        // Continuous painted frond planes, with a restrained warm tip wash.
        let tip=smoothstep(0.24,0.94,in.uv.y);
        let palette=foliage_painted_palette(in.albedo,0.42+tip*0.32);
        let color=tree_foliage_lit(palette*mix(0.94,1.04,variation),n,in.world_position,
            view.world_position.xyz-in.world_position,0.95,0.30);
        return vec4<f32>(tree_finish_color(apply_fog(color,in.world_position)),1.0);
    }
    var brush=coverage.y;
    if (geometry==6u) {brush=foliage_noise3(local*1.8+vec3<f32>(variation*7.0));}
    let tip=smoothstep(0.22,0.92,in.uv.y/0.78);
    let upper=smoothstep(-0.50,0.75,n.y);
    // Large contiguous strokes follow crown and bough groups. Avoid independent
    // bright miniature leaves, which read as glitter or embossed scales.
    let paint_group=smoothstep(0.28,0.72,brush);
    let warmth=smoothstep(0.22,0.82,paint_group*0.56+tip*0.24+upper*0.20);
    var albedo=foliage_painted_palette(in.albedo,warmth)*mix(0.95,1.04,variation);
    let outer=smoothstep(0.28,0.80,length(local));
    var occ=mix(0.76,1.0,outer)*mix(0.88,1.0,upper);
    var transmission=0.18;
    if (geometry==6u) {
        albedo=foliage_painted_palette(in.albedo,0.42+paint_group*0.30);
        occ=0.98;
        transmission=0.40;
    }
    let color=tree_foliage_lit(albedo,n,in.world_position,
        view.world_position.xyz-in.world_position,occ,transmission);
    return vec4<f32>(tree_finish_color(apply_fog(color,in.world_position)),1.0);
}

// Shared color/depth coverage. No lighting/atlas bindings are accessed here.
// Keep brush leaves at a comparable physical size on oaks and 200m+ crowns.
// The affine scale is shared by color/shadow; no camera-distance dependence.
fn authored_leaf_frequency(scale:f32)->f32 {
    return clamp(scale*1.4,1.5,96.0);
}

// x is coverage, y is the surviving macro paint group. Evaluate the shared
// field once per fragment, rejecting large voids before the nine-leaf stencil.
fn authored_coverage(in:LeafVertexOutput,footprint:f32)->vec2<f32> {
    let geometry=u32(in.pack.z+0.5)-2u;
    let seed=u32(in.pack.y);
    let detail=1.0-smoothstep(0.055,0.22,footprint);
    if (geometry==2u || geometry==3u || geometry==5u) {return vec2<f32>(1.0,0.5);}
    if (geometry==6u) {
        var params=HangingMaskParams(20.0,26.0,38.0,0.60,1.0);
        var leaf_spread=1.0;
        if (in.pack.w>0.5) {
            params=HangingMaskParams(6.0,12.0,19.0,0.78,1.0);
            leaf_spread=2.2;
        }
        let occupancy=foliage_hanging_mask_profile(in.uv,seed,params,detail,leaf_spread);
        if (occupancy<0.44) {discard;}
        return vec2<f32>(1.0,0.5);
    }
    if (in.pack.w>1.5) {
        let uv=in.uv/vec2<f32>(0.40,0.78);
        let needles=foliage_needle_mask(uv,seed,detail,18.0);
        if (needles<0.30) {discard;}
        return vec2<f32>(1.0,0.28+0.50*smoothstep(0.12,0.92,uv.y));
    }
    // Stable variation mixes lush crowns with more open ones. Retain the
    // attachment neighborhood so the large outer cuts cannot detach every tuft.
    let porosity=hash_u32_to_unit(in.canopy_seed^0x6a09e667u);
    let field=canopy_field(in.canopy_position,in.canopy_seed,
        CanopyFieldParams(1.0,mix(0.16,0.32,porosity),0.42,mix(0.06,0.18,porosity),0.06));
    let supported=canopy_supported_density(field.density,in.interior,0.22,0.62);
    if (supported<0.5) {discard;}
    let lobe_uv=in.uv/vec2<f32>(0.40,0.78);
    let envelope=max(pow(max(sin(clamp(lobe_uv.y,0.0,1.0)*3.14159265),0.0),0.65),0.16);
    let edge=abs(lobe_uv.x)/envelope;
    // Dense interior/attachment strokes survive fine coverage. Larger outer
    // voids remain governed by the shared field; leaf roughness lives at edges.
    let interior=(1.0-smoothstep(0.28,0.62,length(in.interior)))
        *(1.0-smoothstep(0.45,0.88,edge));
    if (interior>0.48) {return vec2<f32>(1.0,field.paint);}
    let rough=foliage_noise3(in.interior*3.7+vec3<f32>(f32(seed%127u)*0.17));
    let coarse=smoothstep(-0.05,0.08,0.83+rough*0.18-edge);
    var occupancy=coarse;
    if (detail>0.2) {
        let p=in.uv*vec2<f32>(2.6,3.2)*authored_leaf_frequency(in.pack.x);
        let leaves=foliage_leaf_field(p,seed,vec2<f32>(0.65,0.82));
        occupancy=mix(coarse,leaves,smoothstep(0.2,0.85,detail));
    }
    occupancy=max(occupancy,interior*0.55);
    if (occupancy<0.24) {discard;}
    return vec2<f32>(1.0,field.paint);
}

fn foliage_coverage(in:LeafVertexOutput,footprint:f32)->f32 {
    if (in.pack.z>=3.0) { return authored_coverage(in,footprint).x; }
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
