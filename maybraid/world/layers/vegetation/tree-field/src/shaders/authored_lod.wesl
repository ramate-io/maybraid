//! Camera visibility uses the full projection and a conservative wind bound.
//! Screen-size bands stay invariant under yaw. Light views keep their own
//! orthographic rules. Mirrors TreeSelector in select.rs.
import vegetation_shaders::wesl::layout::GrassViewUniform;
import vegetation_shaders::wesl::lod::{projected_height_px, outside_view};
import vegetation_shaders::wesl::hash::density_rank;
import vegetation_tree_field::shaders::layout::{PlantDescriptor, BranchDescriptor, LeafDescriptor};

fn outside_camera(view: GrassViewUniform, center: vec3<f32>, half_size: vec3<f32>) -> bool {
    return outside_view(view.clip_from_world, center, half_size + vec3<f32>(abs(view.wind.w)*1.2+0.05));
}

// Same Bezier control hull and leaflet envelope as LeafDescriptor::world_kit_bounds.
fn outside_frond(view: GrassViewUniform, leaf: LeafDescriptor) -> bool {
    let reach = leaf.axis_x * leaf.size_m;
    let mid = reach*0.5 + leaf.axis_y*(2.0*leaf.shape);
    let tip = reach - leaf.axis_y*leaf.flutter;
    let lo = min(vec3<f32>(0.0), min(mid,tip));
    let hi = max(vec3<f32>(0.0), max(mid,tip));
    let span = abs(leaf.fold * leaf._pad_x)*0.55;
    let right = abs(leaf.axis_z) + abs(leaf.axis_y);
    let width = max(abs(leaf.fold)*0.035,abs(leaf.size_m)*0.0015);
    let pad = span*(right + abs(leaf.axis_x)*0.35 + abs(leaf.axis_y)*0.3) + right*width;
    return outside_camera(view, leaf.origin+(lo+hi)*0.5, (hi-lo)*0.5+pad);
}

// Only branchless palms collapse into one rosette. Stagger the transition
// by stable plant identity so a whole stand never changes on one frame.
fn palm_fan(view: GrassViewUniform, plant: PlantDescriptor) -> bool {
    if (plant.branch_count != 0u || plant.leaf_count < 4u || plant.pose_state != 0u
        || view.resolution.w > 0.5) { return false; }
    let extent = plant.aabb_max - plant.aabb_min;
    let size = max(extent.x,max(extent.y,extent.z));
    let d = distance(view.world_position.xyz, plant.root);
    return projected_height_px(size,d,view.resolution.y,view.resolution.z)
        < 14.0 + 4.0*density_rank(plant.plant_id);
}

// Bezier control hull of hermite_position, including the collar and bark.
fn outside_branch(view:GrassViewUniform, branch:BranchDescriptor) -> bool {
    let a = branch.p0 + branch.tangent_start / 3.0;
    let b = branch.p2 - branch.tangent_end / 3.0;
    let lo = min(min(branch.p0,branch.p2),min(a,b));
    let hi = max(max(branch.p0,branch.p2),max(a,b));
    let radius = max(branch.root_radius_m,branch.tip_radius_m);
    return outside_camera(view,(lo+hi)*0.5,(hi-lo)*0.5 + vec3<f32>(2.0*radius));
}

// Retain the whole band on moved trees. Rest-space twig distances and
// light-space leaf tests are invalid while a trunk is rotating.
// Branches in one tree share a projection scale for pruning. Changing the
// scale per branch could drop a parent while a closer child remains visible.
fn authored_wood_bucket(view: GrassViewUniform, plant: PlantDescriptor, branch: BranchDescriptor, band: u32) -> u32 {
    if (plant.pose_state == 1u || view.resolution.w > 0.5) { return band; }
    @if(TREE_CLUSTER_CULL)
    if (outside_branch(view,branch)) { return 3u; }
    let camera = view.world_position.xyz;
    let nearest = distance(camera, clamp(camera, plant.aabb_min, plant.aabb_max));
    if (nearest > 24.0 && branch.parent_index != 0xffffffffu && branch.keep_rank > 0.0) {
        let px_per_m = projected_height_px(1.0, nearest, view.resolution.y, view.resolution.z);
        if (branch.keep_rank < 1.0 / px_per_m) { return 3u; }
    }
    let d = distance(camera, branch.p1);
    if (d <= 24.0) { return 0u; }
    let diameter = 2.0 * max(branch.root_radius_m, branch.tip_radius_m);
    let px = projected_height_px(diameter, d, view.resolution.y, view.resolution.z);
    if (px < 4.0) { return 2u; }
    if (px < 16.0) { return 1u; }
    return 0u;
}

fn authored_leaf_bucket(view: GrassViewUniform, plant: PlantDescriptor, leaf: LeafDescriptor, index: u32, band: u32) -> u32 {
    if (plant.pose_state == 1u) { return band; }
    // Both detailed and fitted cascades receive whole grove spans.
    // Cull in light XY with an extra 1/8 clip unit for retained selection.
    // Keep upstream casters and analytic palms (their axes encode a curve).
    if (view.resolution.w >= 2.0 && leaf.geometry != 5u) {
        let clip = view.clip_from_world;
        let center = (clip * vec4<f32>(leaf.origin, 1.0)).xy;
        let extent = 1.25 * (abs(leaf.axis_x) + abs(leaf.axis_y) + abs(leaf.axis_z))
            + vec3<f32>(abs(view.wind.w) * 1.2);
        let radius = abs(clip[0].xy)*extent.x + abs(clip[1].xy)*extent.y + abs(clip[2].xy)*extent.z;
        if (any(abs(center) > vec2<f32>(1.125) + radius)) { return 3u; }
    }
    if (view.resolution.w > 0.5) { return band; }
    if (leaf.geometry == 5u) {
        if (palm_fan(view,plant)) {
            if (index != plant.leaf_offset) { return 3u; }
            @if(TREE_CLUSTER_CULL)
            if (outside_camera(view,(plant.aabb_min+plant.aabb_max)*0.5,
                (plant.aabb_max-plant.aabb_min)*0.5)) { return 3u; }
            return 2u;
        }
        @if(TREE_CLUSTER_CULL)
        if (outside_frond(view,leaf)) { return 3u; }
    }
    // Ball and layered-ball programs (including conifers) live in the
    // unit cube of their authored axes. Other kits have distinct bounds.
    @if(TREE_CLUSTER_CULL)
    if (leaf.geometry == 1u || leaf.geometry == 4u) {
        let half_size = abs(leaf.axis_x) + abs(leaf.axis_y) + abs(leaf.axis_z);
        if (outside_camera(view,leaf.origin,half_size)) { return 3u; }
    }
    let d = distance(view.world_position.xyz, leaf.origin);
    // Palm size is spine length in the local frame. Its density_rank slot
    // stores the count of leaflet pairs, so use a stable identity hash here.
    var size = leaf.size_m;
    if (leaf.geometry == 5u) { size *= length(leaf.axis_x); }
    let px = projected_height_px(size, d, view.resolution.y, view.resolution.z);
    if (leaf.geometry == 6u && px < 9.0) { return 3u; }
    // Keep whole frond runs, a distributed palm fan and a persistent anchor
    // for each authored crown, even in a single-record residency fallback.
    if (index != plant.leaf_offset) {
        if (leaf.geometry == 5u) {
            let offset = index - plant.leaf_offset;
            if (px < 8.0 && offset % 2u == 1u) { return 3u; }
            // Preserve a distributed subset of detailed bush fans even when
            // an entire tile upgrades to the full 96-frond description.
            if (plant.branch_count == 0u && plant.leaf_count > 8u && offset % 8u != 0u
                && density_rank(plant.plant_id ^ leaf.leaf_id) > smoothstep(6.0,36.0,px)) { return 3u; }
        }
        if ((leaf.geometry == 1u || leaf.geometry == 4u) && px < 4.0) {
            if (density_rank(plant.plant_id ^ leaf.leaf_id) >= 0.25 + px * 0.1875) { return 3u; }
        }
    }
    // The span admits the grove. A broadleaf crown can occupy the screen
    // even in the far span of a massive tree. size_m already includes the
    // longest transformed axis. Keep the test invariant under camera yaw.
    if (leaf.geometry == 1u || leaf.geometry == 4u) {
        if (px < 10.0) { return 2u; }
        if (px < 36.0) { return 1u; }
        return 0u;
    }
    if (px < 15.0) { return 2u; }
    if (px < 56.0) { return max(band, 1u); }
    return band;
}

fn is_conifer(species: f32) -> bool {
    return species >= 8.5 && species < 12.5;
}
