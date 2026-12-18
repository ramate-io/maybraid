//! Camera detail within retained grove spans. Only camera translation, FOV,
//! resolution and the selected spans affect the result. Shadow cascades keep
//! their orthographic bands. Mirrors TreeSelector in select.rs.
import vegetation_shaders::wesl::layout::GrassViewUniform;
import vegetation_shaders::wesl::lod::projected_height_px;
import vegetation_shaders::wesl::hash::density_rank;
import vegetation_tree_field::shaders::layout::{PlantDescriptor, BranchDescriptor, LeafDescriptor};

// Retain the whole band on moved trees. Rest-space twig distances and
// light-space leaf tests are invalid while a trunk is rotating.
// Branches in one tree share a projection scale for pruning. Changing the
// scale per branch could drop a parent while a closer child remains visible.
fn authored_wood_bucket(view: GrassViewUniform, plant: PlantDescriptor, branch: BranchDescriptor, band: u32) -> u32 {
    if (plant.pose_state == 1u || view.resolution.w > 0.5) { return band; }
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
        if (leaf.geometry == 5u && px < 8.0 && (index - plant.leaf_offset) % 2u == 1u) { return 3u; }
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
