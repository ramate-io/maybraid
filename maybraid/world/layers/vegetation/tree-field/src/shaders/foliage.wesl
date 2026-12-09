//! Porous painted canopy masses and experimental parent-attached cards.
//! Close-up style is packed in plant flags: smooth clumps, hashed dither, or crisp cutout.

import vegetation_tree_field::shaders::lighting::{tree_foliage_lit, tree_finish_color};
import vegetation_tree_field::shaders::shadows::tree_apply_fog;

import vegetation_shaders::wesl::curve::{
    attachment_frame, branch_rest_sample, leaf_surface_normal, leaf_surface_vertex, stable_frame,
    CurveSample, LocalFrame,
};
import vegetation_shaders::wesl::wind::{deform_along_curve, wind_field, WindInputs};
import vegetation_shaders::wesl::hash::{hash_u32, hash_u32_to_unit};
import vegetation_shaders::wesl::shading::{
    canopy_clump_albedo, canopy_interior_shade, crown_layer_albedo, drape_strand_mask,
    drape_strand_tint, grass_variation_palette, leaf_close_uses_cluster,
    leaf_cluster_alpha_for_style, leaf_cluster_keep_for_style, leaf_cluster_outward_normal,
    leaf_cluster_tint, leaf_painterly_lit,
};
import vegetation_shaders::wesl::layout::{GrassDrawParams, GrassViewUniform};
import vegetation_tree_field::shaders::layout::{BranchDescriptor, LeafDescriptor, PlantDescriptor};
import vegetation_tree_field::shaders::foliage_kits::{foliage_kit, KitVertex};
import vegetation_tree_field::shaders::authored::{authored_wind, authored_normal};
import vegetation_tree_field::shaders::palm::palm_vertex;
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

fn canopy_unit(theta: f32, phi: f32) -> vec3<f32> {
    // Exact poles also close the longitude seam in all three detail bands.
    if (theta <= 0.0) { return vec3<f32>(0.0, 1.0, 0.0); }
    if (theta >= 3.1415926) { return vec3<f32>(0.0, -1.0, 0.0); }
    return vec3<f32>(sin(theta)*cos(phi), cos(theta), sin(theta)*sin(phi));
}

fn canopy_rotate(p:vec3<f32>,angle:f32,tilt:f32)->vec3<f32> {
    let leaned=vec3<f32>(p.x*cos(tilt)-p.y*sin(tilt),p.x*sin(tilt)+p.y*cos(tilt),p.z);
    return vec3<f32>(leaned.x*cos(angle)-leaned.z*sin(angle),leaned.y,
        leaned.x*sin(angle)+leaned.z*cos(angle));
}

// Five broad folded fans persist unchanged in every detail band. Additional
// near/mid petals overlap those groups instead of forming a radial starburst.
fn canopy_spray(seed:f32,index:u32)->KitVertex {
    let item=index/12u;
    let major=item<5u;
    let phase=seed*6.2831853;
    let variation=kit_hash13(vec3<f32>(f32(item),seed*31.0,7.0));
    let group=item%5u;
    // Unequal three-petal and two-petal fans follow the elongated core axis.
    let fan_angles=array<f32,5>(-0.72,-0.06,0.64,2.38,3.10);
    let angle=phase+fan_angles[group]+select((variation-0.5)*0.46,0.0,major);
    let rise=0.16+sin(f32(group)*2.1+phase)*0.24;
    let direction=normalize(vec3<f32>(cos(angle),rise,sin(angle)));
    let across=normalize(cross(vec3<f32>(0.0,1.0,0.0),direction));
    let root=direction*0.29+vec3<f32>(0.0,-0.025,0.0);
    let reach=select(mix(0.68,0.78,variation),mix(0.82,0.86,variation),major);
    let tip=direction*reach+vec3<f32>(0.0,0.018,0.0);
    let width=select(0.23,mix(0.26,0.30,variation),major);
    let lower=mix(root,tip,0.38)-vec3<f32>(0.0,0.035,0.0);
    let upper=mix(root,tip,0.82)-vec3<f32>(0.0,0.018,0.0);
    let left_lower=lower-across*width;
    let right_lower=lower+across*(width*0.92);
    let left_upper=upper-across*(width*0.61);
    let right_upper=upper+across*(width*0.68);
    var positions:array<vec3<f32>,3>;
    let triangle=(index%12u)/3u;
    if (triangle==0u) { positions=array<vec3<f32>,3>(root,left_lower,left_upper); }
    else if (triangle==1u) { positions=array<vec3<f32>,3>(root,left_upper,tip); }
    else if (triangle==2u) { positions=array<vec3<f32>,3>(root,tip,right_upper); }
    else { positions=array<vec3<f32>,3>(root,right_upper,right_lower); }
    let position=positions[index%3u];
    // Shared, interpolated normals soften the four facets into one leaf group.
    // Their broad tilt follows the core; the shallow fold adds only a small cue.
    let outward=normalize(direction*0.72+vec3<f32>(0.0,0.74,0.0));
    let side=dot(position-root,across)/max(width,0.01);
    let normal=normalize(outward+across*(side*0.10));
    return KitVertex(position,normal);
}

fn canopy_spray_uv(index:u32)->vec2<f32> {
    let triangle=(index%12u)/3u;
    var uv:array<vec2<f32>,3>;
    let root=vec2<f32>(0.0,0.0);
    let tip=vec2<f32>(0.0,1.0);
    let left_upper=vec2<f32>(-0.61,0.82);
    let right_upper=vec2<f32>(0.68,0.82);
    if (triangle==0u) {uv=array<vec2<f32>,3>(root,vec2<f32>(-1.0,0.38),left_upper);}
    else if (triangle==1u) {uv=array<vec2<f32>,3>(root,left_upper,tip);}
    else if (triangle==2u) {uv=array<vec2<f32>,3>(root,tip,right_upper);}
    else {uv=array<vec2<f32>,3>(root,right_upper,vec2<f32>(0.92,0.38));}
    return uv[index%3u];
}

// Two unequal, overlapping elongated cores supply layered cutout density. Folded sprays add
// directional tips instead of restoring the old intersecting billboard planes.
// Local positions stay inside [-1,1]^3, below both source kit bounds. Budgets:
// near288+144, mid144+84, far60+60; all bands retain both cores and five outer fans.
fn canopy_mass(leaf: LeafDescriptor, lod: u32, index: u32) -> KitVertex {
    let sectors=select(select(8u,6u,lod==1u),5u,lod==2u);
    let latitude=select(select(4u,3u,lod==1u),2u,lod==2u);
    let triangles_per_sector=2u*(latitude-1u);
    let vertices_per_core=sectors*triangles_per_sector*3u;
    let seed=kit_hash13(vec3<f32>(f32(leaf.leaf_id),17.0,43.0));
    if (index>=vertices_per_core*2u) {
        return canopy_spray(seed,index-vertices_per_core*2u);
    }
    let core=index/vertices_per_core;
    let triangle=(index%vertices_per_core)/3u;
    let sector=triangle/triangles_per_sector;
    let face=triangle%triangles_per_sector;
    var corner=index%3u;
    if (face!=triangles_per_sector-1u && corner>0u) { corner=3u-corner; }
    var ring=0u;
    var longitude=sector;
    if (face==0u) {
        ring=select(1u,0u,corner==0u);
        longitude+=select(0u,1u,corner==2u);
    } else if (face==triangles_per_sector-1u) {
        ring=select(latitude-1u,latitude,corner==2u);
        longitude+=select(0u,1u,corner==1u);
    } else {
        let band=1u+(face-1u)/2u;
        let second=(face-1u)%2u==1u;
        if (!second) {
            ring=band+select(0u,1u,corner==1u);
            longitude+=select(0u,1u,corner==2u);
        } else {
            ring=band+select(0u,1u,corner!=0u);
            longitude+=select(0u,1u,corner!=1u);
        }
    }
    let phase=seed*6.2831853;
    let theta=f32(ring)*3.14159265/f32(latitude);
    let phi=f32(longitude%sectors)*6.2831853/f32(sectors);
    let unit=canopy_unit(theta,phi);
    let center=select(vec3<f32>(-0.12,0.06,0.02),vec3<f32>(0.22,-0.13,-0.09),core==1u);
    var axes=select(vec3<f32>(0.66,0.42,0.49),vec3<f32>(0.49,0.33,0.52),core==1u);
    axes.y*=select(1.0,0.91,leaf.geometry==4u);
    let lean=select(-0.18+seed*0.20,0.23,core==1u);
    let angle=phase+select(0.0,0.65,core==1u);
    let scallop=0.93+0.07*cos(phi*3.0+phase+unit.y*2.0)*sin(theta)*sin(theta);
    let local=canopy_rotate(center+unit*axes*scallop,angle,lean);
    let normal=canopy_rotate(normalize(unit/axes),angle,lean);
    let group=normalize(local+vec3<f32>(0.0,0.18,0.0));
    return KitVertex(local,normalize(mix(normal,group,0.12)));
}

// The GPU expands compact poses; no per-plant surface mesh is allocated.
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
        out.world_position=surface.position;out.world_normal=surface.normal;out.mask_normal=surface.normal;
        out.albedo=leaf.palette;out.uv=vec2<f32>(0.5);out.clump_out=surface.position-plant.root;
        out.pack=vec4<f32>(0.0,f32(leaf.leaf_id),7.0,0.0);out.interior=vec3<f32>(0.5);
        return out;
    }
    var kit = foliage_kit(leaf.geometry, draw.lod_bucket, vertex_index);
    if (leaf.geometry==1u || leaf.geometry==4u) {
        kit=canopy_mass(leaf,draw.lod_bucket,vertex_index);
    } else if (leaf.geometry==6u) {
        kit=hanging_spray(leaf,draw.lod_bucket,vertex_index);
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
    out.position = view.clip_from_world * vec4<f32>(world, 1.0);
    @if(TREE_SHADOW_DEPTH) {
        // Bevy's portable orthographic depth-clamp emulation retains casters
        // upstream of the cascade near plane, without an optional GPU feature.
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    out.world_position = world;
    out.world_normal = authored_normal(n,rest,plant,wind);
    out.mask_normal = kit.normal;
    out.uv = local.xy;
    out.albedo = leaf.palette;
    out.clump_out = world - plants[leaf.plant_index].root;
    out.pack = vec4<f32>(scale,
        f32(leaf.leaf_id), f32(leaf.geometry + 2u), 0.0);
    if (leaf.geometry==1u || leaf.geometry==4u) {
        let core_slots=select(select(288u,144u,draw.lod_bucket==1u),60u,draw.lod_bucket==2u);
        if (vertex_index>=core_slots) {
            let spray_index=vertex_index-core_slots;
            out.uv=canopy_spray_uv(spray_index);
            out.pack.w=1.0;
            out.pack.y+=f32(spray_index/12u)*131.0;
        }
    } else if (leaf.geometry==6u) {
        out.uv=hanging_uv(leaf,draw.lod_bucket,vertex_index);
        out.pack.y+=f32(hanging_panel(draw.lod_bucket,vertex_index))*65537.0;
    }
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
    return vec4<f32>(tree_finish_color(tree_apply_fog(color,in.world_position)), alpha);
}

// Stable local brush variation: independent of camera and animation time.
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

// Adapted from #1647's hashed_leaf_blob: tapered petiole and pointed leaf tip,
// hashed placement/stretch, and a union of neighboring leaf shapes. The denser
// core uses wider leaves; neither path uses screen pixels, time or camera LOD.
fn authored_leaf_blob(p:vec2<f32>,cell:vec2<i32>,seed:u32,dense:bool)->f32 {
    let packed=(u32(cell.x+173)*374761393u)^(u32(cell.y+91)*668265263u);
    let h=hash_u32(hash_u32(seed^hash_u32(packed))^0x85ebca6bu);
    let ox=hash_u32_to_unit(h);
    let oy=hash_u32_to_unit(h^0xc2b2ae35u);
    let stretch=0.70+0.24*hash_u32_to_unit(h^0x27d4eb2du);
    let delta=p-(vec2<f32>(cell)+vec2<f32>(ox,oy)*0.74);
    let v=saturate(delta.y*0.55+0.5);
    let width=max(smoothstep(0.0,0.22,v)*(1.0-0.55*smoothstep(0.48,1.0,v)),0.16);
    let radii=select(vec2<f32>(0.43,0.58),vec2<f32>(0.54,0.68),dense);
    let q=delta/(radii*stretch*vec2<f32>(width,1.0));
    return 1.0-smoothstep(0.58,1.0,length(q));
}

fn authored_leaf_field(p:vec2<f32>,seed:u32,dense:bool)->f32 {
    let base=vec2<i32>(floor(p));
    var occupancy=0.0;
    for (var y=-1;y<=1;y++) {
        for (var x=-1;x<=1;x++) {
            occupancy=max(occupancy,authored_leaf_blob(p,base+vec2<i32>(x,y),seed,dense));
        }
    }
    return occupancy;
}

fn authored_mask_plane(local:vec3<f32>,normal:vec3<f32>)->vec2<f32> {
    let n=abs(normal);
    if (n.y>=max(n.x,n.z)) {return local.xz;}
    if (n.x>=n.z) {return local.zy;}
    return local.xy;
}

fn authored_willow_leaf(uv:vec2<f32>,row:i32,seed:u32,rows:f32)->f32 {
    let h=hash_u32(seed^hash_u32(u32(row+31)*374761393u));
    let along=(f32(row)+0.18+0.64*hash_u32_to_unit(h))/rows;
    let side=select(-1.0,1.0,(u32(row)&1u)==0u);
    let reach=mix(0.025,0.046,hash_u32_to_unit(h^0xc2b2ae35u));
    let half_width=mix(0.014,0.025,hash_u32_to_unit(h^0x27d4eb2du));
    let half_height=mix(0.26,0.43,hash_u32_to_unit(h^0xa0761d65u))/rows;
    let delta=uv-vec2<f32>(side*reach,along);
    let v=saturate(delta.y/half_height*0.5+0.5);
    let width=max(smoothstep(0.0,0.26,v)*(1.0-0.52*smoothstep(0.42,1.0,v)),0.12);
    return 1.0-smoothstep(0.70,1.0,length(delta/vec2<f32>(half_width*width,half_height)));
}

fn authored_willow_coverage(uv:vec2<f32>,seed:u32)->f32 {
    let strands=20.0;
    let base=i32(floor((uv.x*0.5+0.5)*strands));
    var occupancy=0.0;
    for (var offset=-1;offset<=1;offset++) {
        let strand=base+offset;
        let h=hash_u32(seed^hash_u32(u32(strand+71)*668265263u));
        let phase=hash_u32_to_unit(h)*6.2831853;
        let end=mix(0.72,1.0,hash_u32_to_unit(h^0xc2b2ae35u));
        let center=(f32(strand)+0.2+0.6*hash_u32_to_unit(h^0x27d4eb2du))/strands*2.0-1.0
            +sin(uv.y*5.0+phase)*0.014+sin(uv.y*13.0+phase)*0.006;
        let relative=vec2<f32>(uv.x-center,uv.y);
        let stem=(1.0-smoothstep(0.0015,0.0035,abs(relative.x)))
            *(1.0-smoothstep(end-0.02,end,uv.y));
        let rows=mix(26.0,38.0,hash_u32_to_unit(h^0xa0761d65u));
        let row=i32(floor(uv.y*rows));
        var leaves=0.0;
        for (var j=-1;j<=1;j++) {
            leaves=max(leaves,authored_willow_leaf(relative,row+j,h,rows));
        }
        leaves*=1.0-smoothstep(end-0.04,end,uv.y);
        occupancy=max(occupancy,max(stem,leaves));
    }
    return occupancy;
}

fn authored_fragment(in: LeafVertexOutput, front: bool) -> vec4<f32> {
    let coverage=authored_coverage(in);
    let local = in.interior;
    let geometry = u32(in.pack.z + 0.5) - 2u;
    let n = normalize(select(-in.world_normal, in.world_normal, front));
    let tint_noise = kit_noise(local * 1.75);
    if (geometry == 2u || geometry == 3u || geometry == 5u) {
        // Fronds are opaque; their generated outline supplies the silhouette.
        let green = max(in.albedo.g, 0.025);
        let palm_green = vec3<f32>(green * 0.42, green * 0.76, green * 0.25);
        let palette = mix(in.albedo, palm_green, 0.65);
        let tint = mix(vec3<f32>(0.86, 0.94, 0.80), vec3<f32>(1.05, 1.02, 0.84), tint_noise);
        let color = tree_foliage_lit(palette * tint, n, in.world_position,
            view.world_position.xyz - in.world_position, 0.92, 0.36);
        return vec4<f32>(tree_finish_color(tree_apply_fog(color,in.world_position)), 1.0);
    }
    let seed=kit_hash13(vec3<f32>(in.pack.y,17.0,43.0));
    let brush=kit_noise(local*2.8+vec3<f32>(seed*7.0));
    let green=max(in.albedo.g,0.025);
    let cool=vec3<f32>(green*0.18,green*0.66,green*0.48);
    let warm=vec3<f32>(green*1.30,green*1.42,green*0.17);
    let tip=smoothstep(0.30,0.88,length(local));
    let top=smoothstep(-0.25,0.65,local.y);
    // Broad flattened paint patches, with a warm outer wash over blue-green
    // interior groups. Strong colour separation supplies detail without bumps.
    let paint_group=smoothstep(0.35,0.59,brush);
    let warmth=smoothstep(0.35,0.65,tip*0.35+top*0.20+paint_group*0.45);
    var albedo=mix(mix(cool,warm,warmth),in.albedo,0.10);
    let plane=authored_mask_plane(local,in.mask_normal);
    let cell=vec2<i32>(floor(plane*vec2<f32>(2.6,3.2)*authored_leaf_frequency(in.pack.x)));
    let cell_seed=hash_u32(u32(in.pack.y)^hash_u32(u32(cell.x+173)*374761393u)^(u32(cell.y+91)*668265263u));
    let tint=hash_u32_to_unit(cell_seed);
    albedo*=mix(vec3<f32>(0.85,0.94,1.04),vec3<f32>(1.16,1.09,0.78),tint);
    let outer=smoothstep(0.25,0.76,length(local));
    let upper=smoothstep(-0.65,0.70,n.y);
    var occ=mix(0.72,1.0,outer)*mix(0.83,1.0,upper);
    var transmission=0.24;
    if (geometry==6u) {
        albedo=mix(albedo,vec3<f32>(green*0.78,green*1.05,green*0.35),0.38);
        occ=0.97;
        transmission=0.50;
    }
    let color = tree_foliage_lit(albedo, n, in.world_position,
        view.world_position.xyz - in.world_position, occ, transmission);
    return vec4<f32>(tree_finish_color(tree_apply_fog(color,in.world_position)), 1.0);
}

// Shared color/depth coverage. No lighting/atlas bindings are accessed here.
// Keep brush leaves at a comparable physical size on oaks and 200m+ crowns.
// The affine scale is shared by color/shadow; no camera-distance dependence.
fn authored_leaf_frequency(scale:f32)->f32 {
    return clamp(scale*1.4,1.5,96.0);
}

fn authored_coverage(in:LeafVertexOutput)->f32 {
    let geometry=u32(in.pack.z+0.5)-2u;
    let seed=u32(in.pack.y);
    if (geometry==2u || geometry==3u || geometry==5u) {return 1.0;}
    if (geometry==6u) {
        let occupancy=authored_willow_coverage(in.uv,seed);
        if (occupancy<0.44) {discard;}
        return 1.0;
    }
    let dense=in.pack.w<0.5;
    var p=vec2<f32>((in.uv.x*0.5+0.5)*5.2,in.uv.y*6.4);
    if (dense) {
        p=authored_mask_plane(in.interior,in.mask_normal)*vec2<f32>(2.6,3.2);
    }
    p*=authored_leaf_frequency(in.pack.x);
    let leaves=authored_leaf_field(p,seed,dense);
    // Coarse spaces between tapered leaves plus fine, locally anchored flecks.
    // Fixed local coordinates/cutoffs match camera and cascade depth passes,
    // even when those passes choose different mesh tessellation bands.
    let grain=kit_noise(in.interior*(19.0*authored_leaf_frequency(in.pack.x))+vec3<f32>(f32(seed%127u)*0.17));
    let occupancy=leaves*smoothstep(0.18,0.38,grain);
    if (occupancy<select(0.38,0.24,dense)) {discard;}
    return 1.0;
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
