//! Procedural bark in wrapped cylindrical coordinates. x is radians and y is
//! distance along the stem divided by its characteristic width. All angular
//! harmonics are integral so the pattern joins across the seam.
const BARK_FURROW: u32 = 0u;
const BARK_RING: u32 = 1u;
const BARK_FLUTE: u32 = 2u;
const BARK_PLATE: u32 = 3u;
const BARK_PAPER: u32 = 4u;

// Recess depth from the outside surface, in [0,1]. Use the same function
// for pigment pooling and near-field parallax.
fn bark_depth(uv: vec2<f32>, kind: u32) -> f32 {
    let a = uv.x;
    let h = uv.y;
    let curl = sin(a * 3.0 + h * 1.4);
    let seam = sin(a * 13.0 + curl + sin(h * 3.0 - a * 5.0));
    let cross_grain = sin(h * 18.0 + curl + 0.52 * sin(7.0 * a));
    if (kind == BARK_RING) {
        return smoothstep(0.27, 0.96, cross_grain) * (0.76 + 0.24 * seam);
    }
    if (kind == BARK_PAPER) {
        return smoothstep(0.57, 0.91, cross_grain) * smoothstep(-0.3, 0.6, curl);
    }
    if (kind == BARK_FLUTE) {
        return 0.72 * smoothstep(-0.5, 0.96, sin(a * 6.0 + 0.8 * curl))
            + 0.28 * smoothstep(0.6, 0.91, seam);
    }
    let split = smoothstep(0.36, 0.96, seam);
    if (kind == BARK_PLATE) {
        return max(split, smoothstep(0.73, 0.99, cross_grain) * 0.8);
    }
    return split * (0.76 + 0.24 * cross_grain);
}

// Five layers with linear refinement at the first crossing. Caller supplies
// the ray footprint in UV units, already attenuated at grazing angles.
fn bark_parallax(uv: vec2<f32>, ray: vec2<f32>, kind: u32) -> vec2<f32> {
    var previous = bark_depth(uv, kind);
    for (var i = 1u; i <= 5u; i += 1u) {
        let layer = f32(i) * 0.2;
        let delta = bark_depth(uv - ray * layer, kind) - layer;
        if (delta <= 0.0) {
            let fraction = previous / max(previous - delta, 0.0001);
            return uv - ray * (layer - 0.2 + 0.2 * fraction);
        }
        previous = delta;
    }
    return uv - ray;
}

fn bark_wash(base: vec3<f32>, kind: u32, uv: vec2<f32>, up: f32) -> vec3<f32> {
    let fold = sin(uv.x * 3.0 + 0.68 * sin(uv.y + uv.x));
    let side = smoothstep(-0.33, 0.43, fold);
    var stain = mix(vec3<f32>(0.63, 0.61, 0.79), vec3<f32>(1.26, 1.11, 0.97), side);
    if (kind == BARK_PAPER) { stain *= vec3<f32>(1.33, 1.46, 1.42); }
    if (kind == BARK_PLATE) { stain *= vec3<f32>(1.16, 0.82, 0.74); }
    if (kind == BARK_RING) { stain *= vec3<f32>(1.24, 1.17, 1.06); }
    let damp = smoothstep(0.42, 0.92, sin(2.0 * uv.x + 0.53 * uv.y) * 0.58 + up * 0.62);
    let lichen = select(0.31, 0.66, kind == BARK_FLUTE);
    return mix(base * stain, vec3<f32>(0.20, 0.32, 0.105), damp * lichen);
}

// Interrupted vertical grain breaks up metre-wide folds on the massives.
// Angular frequencies stay integral, including the meander and moss stains.
fn bark_grain(uv: vec2<f32>, pigment: vec3<f32>, kind: u32) -> vec3<f32> {
    let a = uv.x;
    let h = uv.y;
    let warp = sin(9.0*a + h*5.0) + 0.4*sin(17.0*a - h*13.0);
    let grain = sin(47.0*a + warp*2.5 + sin(h*19.0 + 7.0*a));
    let fleck = sin(19.0*a + h*23.0 + warp) * 0.5 + 0.5;
    let mask = smoothstep(0.22, 0.78, fleck);
    let ink = smoothstep(0.42, 0.95, grain) * mask;
    let light = smoothstep(0.65, 0.94, -grain) * (1.0-mask);
    let moss = smoothstep(0.54, 0.91, 0.48*warp + 0.49*fleck);
    let color = pigment * (1.0 - ink * 0.54 + light * 0.35);
    return mix(color, vec3<f32>(0.25,0.36,0.085), moss * select(0.1, 0.52, kind == BARK_FLUTE));
}
