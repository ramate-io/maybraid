//! Project an affine crown into the sunlight basis. Two triangles cover
//! the projected ellipsoid even on a slope or a non-uniformly scaled tree.
import vegetation_shaders::wesl::hash::{value_noise_2, hash_lattice};
import vegetation_tree_field::shaders::layout::LeafDescriptor;
import vegetation_tree_field::shaders::palm::{palm_spine, palm_right};

struct Envelope {
    center: vec3<f32>,
    axes: mat3x3<f32>,
}

fn crown_envelope(leaf: LeafDescriptor, conifer: bool) -> Envelope {
    let x = leaf.axis_x;
    let y = leaf.axis_y;
    let z = leaf.axis_z;
    if (leaf.geometry == 5u) {
        // Bound the bending spine with one long, narrow feather.
        let half = (palm_spine(leaf, 1.0) - leaf.origin) * 0.5;
        let span = palm_right(leaf, 0.5) * (0.34 * leaf.fold * leaf._pad_x);
        return Envelope(mix(leaf.origin + half, palm_spine(leaf, 0.5), 0.5),
            mat3x3<f32>(half, span, y * (0.28 * abs(leaf.shape))));
    }
    if (leaf.geometry == 6u) {
        return Envelope(leaf.origin - 0.46*y, mat3x3<f32>(0.29*x, 0.46*y, 0.29*z));
    }
    if (leaf.geometry == 2u || leaf.geometry == 3u) {
        return Envelope(leaf.origin + 0.5*y, mat3x3<f32>(0.1*x, 0.52*y, 0.1*z));
    }
    // Match the broadleaf fringe. Oversized proxies shade the entire
    // top of the neighbouring bough instead of leaving shafts of light.
    if ((leaf.geometry == 1u || leaf.geometry == 4u) && !conifer) {
        let height = select(0.40, 0.304, leaf.geometry == 4u);
        return Envelope(leaf.origin, mat3x3<f32>(0.54*x, height*y, 0.54*z));
    }
    return Envelope(leaf.origin, mat3x3<f32>(0.78*x, 0.65*y, 0.78*z));
}

// Orthogonalize the clip-space X and Y rows in unit sphere space.
// Mapping the unit disc back through these axes preserves tilt and depth.
fn silhouette(clip: mat4x4<f32>, axes: mat3x3<f32>, uv: vec2<f32>) -> vec3<f32> {
    let rows = transpose(mat3x3<f32>(clip[0].xyz, clip[1].xyz, clip[2].xyz) * axes);
    let u = rows[0] / max(length(rows[0]), 1e-8);
    let v = rows[1] - dot(rows[1], u)*u;
    return axes * (u*uv.x + v*(uv.y / max(length(v), 1e-8)));
}

// Stable clusters of light holes. The mask moves with each crown and has
// no screen-space seed, so a stationary tree does not crawl as the eye moves.
fn crown_coverage(uv: vec2<f32>, seed: f32) -> bool {
    let d = dot(uv, uv);
    if (d > 1.0) { return false; }
    let p = uv * vec2<f32>(4.5, 5.5) + seed;
    let clump = value_noise_2(p);
    let dab = hash_lattice(vec2<i32>(floor(p * 4.0)));
    return 0.72 * clump + 0.28 * dab > 0.16 + 0.55*d*d;
}
