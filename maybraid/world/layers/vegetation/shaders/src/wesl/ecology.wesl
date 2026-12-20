//! A world-space categorical field over a 3x3 stencil of habitat IDs.
//! The caller owns the unwarped point. Only the choice of recipe moves.
import vegetation_shaders::wesl::hash::{value_noise_2, hash_u32_to_unit};

fn noise_pair(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(value_noise_2(p), value_noise_2(p + vec2<f32>(91.37, -34.9)));
}

// Offset stays below half a tile on either axis. Thus the four bracketing
// tile centres always belong to the owner's nine entries, including corners.
fn habitat_warp(p: vec2<f32>) -> vec2<f32> {
    // Rotate the lattice away from the streaming axes. Soft saturation keeps
    // a long river-like bend even where two octaves reinforce one another.
    let q = vec2<f32>(0.8*p.x - 0.6*p.y, 0.6*p.x + 0.8*p.y);
    let broad = noise_pair(q / 76.0) - vec2<f32>(0.5);
    let folds = noise_pair(p / 27.0 + vec2<f32>(12.3)) - vec2<f32>(0.5);
    let v = broad + folds * 0.52;
    return 0.48 * v * inverseSqrt(v * v + vec2<f32>(0.046));
}

/// Return a row-major local index. A correlated draw on each axis keeps
/// colonies together. Independent site hashes leave scattered pioneers.
fn habitat_index(uv: vec2<f32>, p: vec2<f32>, id: u32) -> u32 {
    let warped = uv + habitat_warp(p) + vec2<f32>(0.5);
    let lo = vec2<u32>(floor(warped));
    let weight = smoothstep(vec2<f32>(0.12), vec2<f32>(0.88), fract(warped));
    let colony = noise_pair(p / 12.0 + vec2<f32>(-4.5, 3.2));
    let local = vec2<f32>(hash_u32_to_unit(id), hash_u32_to_unit(id ^ 0xb24745abu));
    let draw = mix(colony, local, 0.26);
    let cell = lo + select(vec2<u32>(0u), vec2<u32>(1u), draw < weight);
    return cell.x + cell.y * 3u;
}

/// Open interval jitter. The lattice stays local, including on negative tiles.
fn candidate_uv(i: u32, size: vec2<u32>, id: u32, scatter: f32) -> vec2<f32> {
    let cell = vec2<u32>(i % size.x, i / size.x);
    let jitter = vec2<f32>(hash_u32_to_unit(id ^ 0x669c95abu), hash_u32_to_unit(id ^ 0x28d4eb2du));
    let center = (vec2<f32>(cell) + 0.5) / vec2<f32>(size);
    let sample_uv = (vec2<f32>(cell) + vec2<f32>(0.025) + jitter * 0.95) / vec2<f32>(size);
    return mix(center, sample_uv, saturate(scatter));
}
