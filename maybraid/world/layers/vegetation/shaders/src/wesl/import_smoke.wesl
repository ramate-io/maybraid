//! Compiles against every reusable vegetation module. Not a production entry point.
//!
//! ```wesl
//! import vegetation_shaders::wesl::hash::{hash_u32, density_rank, plant_id};
//! import vegetation_shaders::wesl::curve::{blade_rest_sample, ribbon_vertex, stable_frame, attachment_frame};
//! import vegetation_shaders::wesl::wind::{wind_field, deform_along_curve};
//! import vegetation_shaders::wesl::lod::{projected_height_px, lod_bucket, nested_keep};
//! import vegetation_shaders::wesl::shading::{grass_albedo, painterly_lit};
//! import vegetation_shaders::wesl::layout::{BladeDescriptor, GrassViewUniform, GrassPartingUniform};
//! import vegetation_shaders::wesl::parting::{part_along_curve, part_along_length, depth_gap_weight};
//! ```

import vegetation_shaders::wesl::hash::{hash_u32, density_rank, plant_id};
import vegetation_shaders::wesl::junction::{ring_frame, collar_profile};
import vegetation_shaders::wesl::stand::{half_spread, crown_mask};
import vegetation_shaders::wesl::ecology::{candidate_uv, habitat_index};
import vegetation_shaders::wesl::bark::{bark_depth, bark_parallax, bark_wash, BARK_RING};
import vegetation_shaders::wesl::canopy::{canopy_field, canopy_supported_density, CanopyFieldParams};
import vegetation_shaders::wesl::tuft::tuft_vertex;
import vegetation_shaders::wesl::foliage_mask::{
    foliage_hash13, foliage_noise3, foliage_leaf_field, foliage_mask_plane,
    foliage_hanging_mask, HangingMaskParams,
};
import vegetation_shaders::wesl::curve::{
    blade_rest_sample,
    ribbon_vertex,
    ribbon_normal,
    stable_frame,
    attachment_frame,
    blade_width_at,
    branch_rest_sample,
    branch_radius_at,
    woody_surface_vertex,
    woody_surface_normal,
    leaf_surface_vertex,
    leaf_surface_normal,
    leaf_teardrop_width,
};
import vegetation_shaders::wesl::wind::{wind_field, deform_along_curve, WindInputs};
import vegetation_shaders::wesl::lod::{projected_height_px, lod_bucket, nested_keep, LodThresholds};
import vegetation_shaders::wesl::grove::{GroveVisibleSpan, span_step, SPAN_ITEM_NONE};
import vegetation_shaders::wesl::shading::{
    grass_albedo,
    grass_variation_palette,
    painterly_lit,
    wood_albedo,
    leaf_painterly_lit,
    crown_albedo,
    canopy_clump_albedo,
    canopy_interior_shade,
    crown_layer_albedo,
    leaf_cluster_mask,
    leaf_cluster_tint,
    leaf_cluster_keep,
    leaf_cluster_keep_for_style,
    leaf_cluster_alpha_for_style,
    leaf_cluster_outward_normal,
    drape_strand_mask,
    drape_strand_tint,
    VegetationPalette,
};
import vegetation_shaders::wesl::layout::{BladeDescriptor, GrassViewUniform, GrassPartingUniform};
import vegetation_shaders::wesl::parting::{
    part_along_curve,
    part_along_length,
    depth_gap_weight,
    parting_along,
    PARTING_MODE_DEPTH,
    PARTING_MODE_RASTER,
};

fn smoke_eval(
    blade: BladeDescriptor,
    view: GrassViewUniform,
    parting: GrassPartingUniform,
    t: f32,
    side: f32,
) -> vec4<f32> {
    let id = plant_id(blade.plant_id, 0u);
    let _habitat = habitat_index(candidate_uv(0u, vec2<u32>(1u), id, 1.0), blade.root.xz, id);
    let uv = bark_parallax(vec2<f32>(t, side), vec2<f32>(0.02), BARK_RING);
    let _wash = bark_wash(blade.palette.xyz, BARK_RING, uv, bark_depth(uv, BARK_RING));
    let rank = density_rank(id);
    let _h = hash_u32(id);
    let rest = blade_rest_sample(
        blade.root,
        blade.normal,
        blade.facing,
        blade.height_m,
        blade.shape.x,
        t,
    );
    let attached = attachment_frame(rest, 0.0);
    let _frame = stable_frame(rest.tangent, blade.normal);
    let _along = attached.along;
    let half_w = 0.5 * blade_width_at(blade.width_m, blade.shape.y, t);
    let pos = ribbon_vertex(rest, side, half_w);
    let n = ribbon_normal(rest, side);
    let wind = wind_field(
        blade.root.xz,
        WindInputs(view.wind.xy, view.lod_distances.x, view.wind.w, view.world_position.w),
    );
    let winded = deform_along_curve(pos, blade.root, t, wind, blade.shape.z);
    let gap = depth_gap_weight(2.0, 2.4, parting.params.z);
    let part_xz = vec2<f32>(parting.params.x, 0.0) * gap * parting_along(t, blade.shape.z);
    var deformed = part_along_curve(winded, blade.root, t, part_xz, blade.shape.z);
    if (u32(parting.params.w) == PARTING_MODE_RASTER) {
        deformed = part_along_length(winded, blade.root, t, part_xz, blade.shape.z);
    }
    if (u32(parting.params.w) == PARTING_MODE_DEPTH) {
        deformed = deformed;
    }
    let thresholds = LodThresholds(
        view.lod_distances.y,
        view.lod_distances.z,
        view.lod_distances.w,
        view.lod_density.x,
        view.lod_density.y,
        view.lod_density.z,
        view.lod_density.w,
    );
    let keep = nested_keep(rank, view.lod_density.x);
    let bucket = lod_bucket(
        length(deformed - view.world_position.xyz),
        blade.height_m,
        rank,
        view.resolution.y,
        view.resolution.z,
        thresholds,
    );
    let pal = VegetationPalette(blade.palette.xyz, blade.palette.xyz * 1.4);
    let albedo = grass_albedo(pal, t, rank);
    var color = painterly_lit(albedo, n, view.light_direction.xyz, t);
    let wood = branch_rest_sample(blade.root, blade.root + blade.normal * 0.3, blade.root + blade.normal * blade.height_m, t);
    let _wood_n = woody_surface_normal(wood, 0.25);
    let _joint_frame = ring_frame(wood.frame.along, 0u, 0u, t);
    let _collar = collar_profile(t, side, 0.18);
    let _stand_width = half_spread(2u, t, 0.5);
    let _stand_cover = crown_mask(2u, side, t, 0.5, 0.0);
    let _wood_p = woody_surface_vertex(wood, branch_radius_at(0.03, 0.01, t), 0.25);
    let leaf_frame = attachment_frame(wood, 0.2);
    let _leaf_p = leaf_surface_vertex(wood.position, leaf_frame, 0.08, 0.5, 0.6, 0.4);
    let _leaf_n = leaf_surface_normal(leaf_frame, 0.5, 0.4);
    color = color + wood_albedo(pal, t, rank) * 0.0;
    color = color + leaf_painterly_lit(albedo, n, view.light_direction.xyz, t) * 0.0;
    color = color + crown_albedo(pal.tip_rgb, pal.root_rgb, t, rank) * 0.0;
    color = color + canopy_clump_albedo(pal.tip_rgb, pal.root_rgb, t, n, rank) * 0.0;
    let varied = grass_variation_palette(pal.tip_rgb, blade.root.xz, blade.plant_id);
    color = color + crown_layer_albedo(varied, t, 0.4, 0.7, rank) * 0.0;
    let _interior = canopy_interior_shade(t, 0.4, 0.7, n);
    let _mask = leaf_cluster_mask(vec2<f32>(side, t), blade.plant_id, 1.0);
    let _tint = leaf_cluster_tint(vec2<f32>(side, t), blade.plant_id);
    let _keep = leaf_cluster_keep(_mask, vec2<f32>(1.0, 2.0), blade.plant_id, 1.0);
    let _styled = leaf_cluster_alpha_for_style(vec2<f32>(side, t), blade.plant_id, 1.0, 2u);
    let _keep_s = leaf_cluster_keep_for_style(_styled, vec2<f32>(1.0, 2.0), blade.plant_id, 1.0, 2u);
    let _drape = drape_strand_mask(vec2<f32>(side, t), blade.plant_id, 1.0, 2u);
    let _dtint = drape_strand_tint(vec2<f32>(side, t), blade.plant_id);
    let _n2 = leaf_cluster_outward_normal(n, blade.normal, vec2<f32>(side, t), 1.0);
    let hierarchy=canopy_field(blade.root,id,CanopyFieldParams(1.0,0.44,0.24,0.25,0.05));
    let supported=canopy_supported_density(hierarchy.density,blade.root,0.22,0.62);
    let tuft=tuft_vertex(id,false,bucket,0u);
    let mask_plane=foliage_mask_plane(tuft.position,tuft.normal);
    let fine_leaf=foliage_leaf_field(mask_plane*vec2<f32>(5.0,6.0),id,vec2<f32>(0.43,0.58));
    let hanging=foliage_hanging_mask(vec2<f32>(side,t),id,HangingMaskParams(20.0,26.0,38.0,0.72,1.0));
    let paint_noise=foliage_noise3(tuft.position)+foliage_hash13(tuft.position);
    color+=vec3<f32>(hierarchy.density+hierarchy.macro_density+hierarchy.tuft_density
        +hierarchy.paint+supported+fine_leaf+hanging+paint_noise+f32(tuft.group_id)+tuft.uv.y)*0.0;
    color = color + _n2 * 0.0 * select(0.0, 1.0, _keep) * select(0.0, 1.0, _keep_s) * _interior * _tint * _drape * _dtint;
    let _teardrop = leaf_teardrop_width(t);
    if (!keep || bucket > 2u) {
        color = color * 0.0;
    }
    return vec4(color, 1.0);
}

@vertex
fn vertex(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    return vec4<f32>(positions[vertex_index], 0.0, 1.0);
}

@fragment
fn fragment() -> @location(0) vec4<f32> {
    var blade: BladeDescriptor;
    blade.root = vec3<f32>(0.0, 0.0, 0.0);
    blade.height_m = 0.5;
    blade.normal = vec3<f32>(0.0, 1.0, 0.0);
    blade.width_m = 0.03;
    blade.facing = vec3<f32>(1.0, 0.0, 0.0);
    blade.plant_id = 1u;
    blade.shape = vec4<f32>(0.3, 1.2, 0.0, 0.1);
    blade.palette = vec4<f32>(0.1, 0.4, 0.05, 0.0);
    var view: GrassViewUniform;
    view.clip_from_world = mat4x4<f32>(
        vec4<f32>(1.0, 0.0, 0.0, 0.0),
        vec4<f32>(0.0, 1.0, 0.0, 0.0),
        vec4<f32>(0.0, 0.0, 1.0, 0.0),
        vec4<f32>(0.0, 0.0, 0.0, 1.0),
    );
    view.world_from_clip = view.clip_from_world;
    view.world_position = vec4<f32>(0.0, 1.0, 4.0, 0.0);
    view.prev_world_position = view.world_position;
    view.resolution = vec4<f32>(1280.0, 720.0, 1.0, 0.0);
    view.wind = vec4<f32>(0.92, 0.38, 0.0, 0.2);
    view.lod_distances = vec4<f32>(0.85, 18.0, 48.0, 90.0);
    view.lod_density = vec4<f32>(1.0, 0.72, 0.38, 1.15);
    view.counts = vec4<f32>(1.0, 1.0, 0.0, 0.0);
    view.light_direction = vec4<f32>(0.4, 0.8, 0.3, 0.0);
    var span: GroveVisibleSpan;
    span.branch_count = 0u;
    span.lod = 0u;
    let _step = span_step(span, 0u, 0u, 0u);
    let _mapped = span.branch_off + span.leaf_off + span.leaf_count + span.lod + SPAN_ITEM_NONE + _step.x;
    var parting: GrassPartingUniform;
    parting.camera_clip_from_world = view.clip_from_world;
    parting.camera_world_from_clip = view.world_from_clip;
    parting.params = vec4<f32>(0.35, 0.85, 1.6, 1.0);
    parting.extras = vec4<f32>(28.0, 0.22, 3.0, 0.0);
    parting.camera_right = vec4<f32>(1.0, 0.0, 0.0, 0.0);
    parting.camera_forward = vec4<f32>(0.0, 0.0, 1.0, 0.0);
    parting.camera_position = view.world_position;
    return smoke_eval(blade, view, parting, 0.5, 1.0);
}
