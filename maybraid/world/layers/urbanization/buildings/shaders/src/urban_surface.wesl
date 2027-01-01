//---------------------------------------------------------
// Richmond urban surfaces: palette tint + named recipe kind.
//
// Kind: 0 stucco, 1 terracotta, 2 wood, 3 hay, 4 iron, 5 stone, 6 woven fabric.
//
// Near: implicit-surface POM against a per-kind height field
// sampled in the dominant face plane (walls and roofs).
// Far: the same field as cavity tint / cheap normals.
// Color-only relief: no silhouette, displaced depth, or
// self-shadow ray.
//---------------------------------------------------------

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::pbr_fragment::pbr_input_from_vertex_output;
import world_surface::mesh::world_light;
import bevy_core_pipeline::tonemapping::tone_mapping;

struct UrbanSurfaceUniform {
    colors: array<vec4<f32>, 8>,
    noise: vec4<f32>,
    scalars: array<vec4<f32>, 8>,
    rasters: array<array<vec4<f32>, 3>, 8>,
    kind: u32,
    _pad: vec3<u32>,
    site: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> material: UrbanSurfaceUniform;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var district: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var map_sampler: sampler;

const KIND_STUCCO: u32 = 0u;
const KIND_TERRACOTTA: u32 = 1u;
const KIND_WOOD: u32 = 2u;
const KIND_HAY: u32 = 3u;
const KIND_IRON: u32 = 4u;
const KIND_STONE: u32 = 5u;
const KIND_FABRIC: u32 = 6u;

fn hash13(p: vec3<f32>) -> f32 {
    let p3 = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    let d = dot(p3, p3.yzx + vec3<f32>(33.33));
    return fract((p3.x + p3.y) * p3.z + d);
}

fn value_noise_3d(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f0 = fract(p);
    let f = f0 * f0 * (3.0 - 2.0 * f0);

    let n000 = hash13(i);
    let n100 = hash13(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash13(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash13(i + vec3<f32>(1.0, 0.0, 0.0));
    let n001 = hash13(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash13(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash13(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash13(i + vec3<f32>(1.0, 1.0, 1.0));

    let nx00 = mix(n000, n100, f.x);
    let nx10 = mix(n010, n110, f.x);
    let nx01 = mix(n001, n101, f.x);
    let nx11 = mix(n011, n111, f.x);
    return mix(mix(nx00, nx10, f.y), mix(nx01, nx11, f.y), f.z);
}

fn fbm(p: vec3<f32>) -> f32 {
    var a = 0.5;
    var s = 0.0;
    var q = p;
    for (var i = 0; i < 4; i++) {
        s += a * value_noise_3d(q);
        q *= 2.03;
        a *= 0.5;
    }
    return s;
}

fn look_coord(world: vec3<f32>) -> vec3<f32> {
    let freq = max(material.noise.x, 1e-4);
    return world * freq;
}

fn palette_base() -> vec3<f32> {
    return material.colors[0].xyz;
}

fn palette_accent() -> vec3<f32> {
    let accent = material.colors[1].xyz;
    if (dot(accent, accent) < 1e-6) {
        return palette_base() * 0.72;
    }
    return accent;
}

fn scalar0() -> f32 {
    return material.scalars[0].x;
}

fn scalar1() -> f32 {
    return material.scalars[0].y;
}

fn scalar2() -> f32 {
    return material.scalars[0].z;
}

// Metrically stable, smooth scalar noise for the projected face. Four
// integer hashes per sample keep the hot POM path independent of world
// position magnitude and avoid repeating the 3D fBm at every ray step.
fn grain_noise(p: vec2<f32>) -> f32 {
    let id = vec2<i32>(floor(p));
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    let a = relief_random(id, 733u);
    let b = relief_random(id + vec2<i32>(1, 0), 733u);
    let c = relief_random(id + vec2<i32>(0, 1), 733u);
    let d = relief_random(id + vec2<i32>(1, 1), 733u);
    return mix(mix(a, b, w.x), mix(c, d, w.x), w.y);
}

fn finish_color(rgb: vec3<f32>, roughness: f32) -> vec4<f32> {
    return vec4<f32>(rgb, select(roughness, saturate(scalar0()), scalar0() > 1e-4));
}

fn grain_scale() -> f32 {
    return clamp(material.noise.x * (1.0 + 0.65 * saturate(scalar1())), 0.25, 4.0);
}

// Pool pigment in broad, overlapping washes. One evaluation at the hit,
// outside the height loop. The directions are oblique to the stone courses
// so that a stroke can continue across a run of slightly different blocks.
fn pigment_wash(uv: vec2<f32>, footprint: f32, dye: vec3<f32>) -> vec3<f32> {
    let p = vec2<f32>(0.57 * uv.x + 0.25 * uv.y, 0.64 * uv.y - 0.28 * uv.x);
    let drag = grain_noise(uv * vec2<f32>(0.93, 1.68)) - 0.5;
    let dab = grain_noise(vec2<f32>(p.x + p.y, p.y - p.x) * 3.4) - 0.5;
    let grain = (grain_noise(uv * vec2<f32>(6.9, 11.5)) - 0.5)
        * (1.0 - smoothstep(0.025, 0.13, footprint));
    let flow = vec2<f32>(0.81 * drag + 0.18 * dab, 0.33 * dab - 0.45 * drag);
    let wet = grain_noise(p + flow) + 0.17 * dab + 0.057 * grain;
    let warm = grain_noise(1.53 * p.yx - flow) + 0.22 * drag;
    let pool = smoothstep(0.38, 0.64, wet);

    // Water retreats unevenly. Deposit a thin rim on the wet side and
    // expose a little warm paper on the other. Fade lines below a pixel.
    let aa = min(footprint * 0.62, 0.07);
    let edge = wet - (0.49 + 0.13 * drag);
    let rim = (1.0 - smoothstep(0.006, 0.033 + aa, abs(edge)))
        * smoothstep(-0.28, 0.19, dab + 0.45 * grain)
        * (1.0 - smoothstep(0.014, 0.10, footprint));
    let lift = (1.0 - smoothstep(0.02, 0.17, abs(edge + 0.10))) * (0.5 - dab);
    let sepia = smoothstep(0.29, 0.71, warm);
    let tint = mix(vec3<f32>(0.87, 0.97, 1.17), vec3<f32>(1.12, 1.025, 0.83), sepia);
    let density = 1.13 - 0.25 * pool - 0.17 * rim + 0.16 * lift + 0.21 * grain;
    let paper = vec3<f32>(1.0, 0.93, 0.81) * (0.008 + 0.029 * lift);
    let painted = dye * tint * density + paper;
    let strength = select(1.0, 0.74, material.kind == KIND_WOOD);
    return mix(dye, painted, strength * (1.0 - smoothstep(0.25, 1.1, footprint)));
}

// Broad islands of lime over the scratch coat. Avoid pits fine enough
// to scatter direct light into isolated bright pixels.
fn lime_coat(metres: vec2<f32>) -> vec2<f32> {
    let uv = metres * grain_scale();
    let wash = grain_noise(uv * vec2<f32>(1.45, 1.1));
    let tooth = grain_noise(uv * vec2<f32>(4.1, 6.6));
    let bare = smoothstep(0.53, 0.74, 0.78 * wash + 0.22 * tooth + 0.09 * saturate(scalar2()));
    return vec2<f32>(bare, tooth);
}

fn stucco_look(uv: vec2<f32>, footprint: f32) -> vec4<f32> {
    let coat = lime_coat(uv);
    let bleach = 1.0 - smoothstep(0.17, 0.56, coat.y);
    let pigment = 0.08 + 0.36 * coat.x;
    let lime = mix(palette_base(), palette_accent(), pigment);
    let dust = grain_noise(uv * 30.0) - 0.5;
    let chalk = 1.0 + 0.26 * dust * (1.0 - smoothstep(0.012, 0.04, footprint)) + 0.065 * bleach * (1.0 - smoothstep(0.05, 0.21, footprint));
    return finish_color(lime * chalk, 0.86 + 0.08 * coat.x);
}

const TILE_M: f32 = 0.24;

fn terracotta_look(uv: vec2<f32>, footprint: f32) -> vec4<f32> {
    let resolved = 1.0 - smoothstep(0.04, 0.18, footprint);
    let batch = mix(0.5, relief_random(vec2<i32>(floor(uv / TILE_M)), 257u), resolved);
    let ash = grain_noise(uv * vec2<f32>(2.7, 4.5) * grain_scale());
    let glaze = mix(palette_base(), palette_accent(), 0.10 + 0.26 * batch);
    let fire = mix(vec3<f32>(0.94, 0.98, 1.06), vec3<f32>(1.10, 1.02, 0.88), ash);
    return finish_color(glaze * fire * (0.95 + 0.18 * batch), 0.54 + 0.17 * ash);
}

// Stagger butt joints and bend the growth rings around elliptical knots.
// x distance to seam (m), y individual board tone, z latewood, w knot heart.
fn timber(uv: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(2.46, 0.219);
    let row = i32(floor(uv.y / size.y));
    let shift = relief_random(vec2<i32>(row, 0), 219u);
    let board = uv / size + vec2<f32>(shift, 0.0);
    let id = vec2<i32>(floor(board));
    let local = fract(board);
    let margin = (vec2<f32>(0.5) - abs(local - vec2<f32>(0.5))) * size;
    let tone = relief_random(id, 43u);
    let knot_at = vec2<f32>(0.17 + 0.66 * tone, 0.22 + 0.56 * relief_random(id, 72u));
    let delta = (local - knot_at) * vec2<f32>(13.0, 3.4);
    let radius = dot(delta, delta);
    let bend = delta.y / (0.19 + radius);
    let fibre = grain_noise(uv * vec2<f32>(1.6, 8.1));
    let phase = local.y * (12.0 + 12.0 * tone) + 5.8 * fibre + 4.1 * bend + tone * 12.0;
    let band = smoothstep(-0.28, 0.98, sin(phase)) * smoothstep(0.14, 0.63, fibre);
    let knot = 1.0 - smoothstep(0.025, 0.17, radius);
    return vec4<f32>(min(margin.x, margin.y), tone, band, knot);
}

fn wood_look(uv: vec2<f32>, footprint: f32) -> vec4<f32> {
    let board = timber(uv);
    let bleach = grain_noise(uv * vec2<f32>(0.73, 5.2) * grain_scale());
    let resolved = 1.0 - smoothstep(0.011, 0.055, footprint);
    let grain = 1.0 - resolved * (0.135 * board.z + 0.27 * board.w);
    let sap = mix(palette_base(), palette_accent(), 0.08 + 0.35 * board.y);
    let honey = vec3<f32>(0.054, 0.034, 0.018) * smoothstep(0.52, 0.92, bleach);
    return finish_color(sap * (0.98 + 0.21 * bleach) * grain + honey, 0.66 + 0.17 * bleach);
}

fn hay_look(p: vec3<f32>) -> vec4<f32> {
    let base = palette_base();
    let accent = palette_accent();
    let scale = mix(2.2, 4.4, saturate(scalar1()));
    let strand_id = floor(p.x * scale * 7.0 + p.z * scale * 1.4);
    let strand = fract(p.x * scale * 7.0 + fbm(vec3<f32>(strand_id, p.y, p.z)) * 0.4);
    let ridge = pow(1.0 - abs(strand * 2.0 - 1.0), 0.55);
    let clump = fbm(p * scale * 0.7);
    var tint = mix(base, accent, clump * 0.5);
    tint *= mix(0.72, 1.12, ridge);
    let roughness = mix(0.9, 0.99, 1.0 - ridge);
    return vec4<f32>(tint, mix(roughness, saturate(scalar0()), step(1e-4, scalar0())));
}

fn iron_look(p: vec3<f32>) -> vec4<f32> {
    let base = palette_base();
    let rust = palette_accent();
    let scale = mix(1.2, 2.8, saturate(scalar1()));
    let blot = fbm(p * scale);
    let speckle = value_noise_3d(p * scale * 5.5);
    let rust_amt = smoothstep(0.42, 0.78, blot) * mix(0.25, 0.7, saturate(scalar2()));
    var tint = mix(base * (0.78 + 0.22 * speckle), rust, rust_amt);
    let roughness = select(0.32, saturate(scalar0()), scalar0() > 1e-4);
    return vec4<f32>(tint, mix(roughness, 0.83, rust_amt) + 0.09 * (speckle - 0.5));
}

// Use the same coursing for the color pass and every relief sample.
// x signed distance to the nearest arris, y stone ID tint, z chipped face.
var<private> look_domain: ReliefDomain;

// Stone profile is independent of pigment. Keep ordinary rubble as
// profile zero for existing kits, including those without any scalars.
fn cut_profile() -> u32 {
    // Both market profiles share the broad flagstone cut at the top
    // of this range. The full profile selects the surface treatment.
    return u32(clamp(round(material.scalars[0].w), 0.0, 5.0));
}

// Sample veins in 3D so a seam continues round the arris onto the soffit.
fn marble_look(world: vec3<f32>, footprint: f32) -> vec4<f32> {
    let p = world * 0.46;
    let fold = value_noise_3d(p) + 0.28 * value_noise_3d(p * 4.3);
    let grain = value_noise_3d(p * 14.0) - 0.5;
    let band = dot(p, vec3<f32>(0.39, -0.71, 0.57)) + 1.48 * fold + 0.086 * grain;
    let line = abs(fract(band) - 0.5);
    let aa = min(0.27, footprint * 0.49);
    let thread = (1.0 - smoothstep(0.003, 0.019 + aa, line)) * (1.0 - smoothstep(0.025, 0.18, footprint));
    let stain = 1.0 - smoothstep(0.0, 0.17, line);
    let calcite = palette_base() * (1.04 + 0.18 * (fold - 0.6) + grain * 0.12);
    return finish_color(mix(calcite, palette_accent(), 0.29 * stain + 0.53 * thread), 0.28 + 0.18 * stain);
}

fn masonry(uv: vec2<f32>) -> vec3<f32> {
    let paving = look_domain.b.y < 0.5;
    let profile = cut_profile();
    var module_m = select(vec2<f32>(1.22, 0.315), vec2<f32>(1.58, 0.52), paving);
    if (profile == 2u) { module_m = vec2<f32>(7.6, 1.68); }
    if (profile == 3u) { module_m = vec2<f32>(2.35, 4.7); }
    if (profile == 5u) { module_m = vec2<f32>(3.7, 1.42); }
    if (profile == 4u) {
        let tile = vec2<f32>(uv.x + 0.42 * uv.y, uv.y - 0.42 * uv.x) * 10.0;
        let id = vec2<i32>(floor(tile));
        let rim = abs(fract(tile) - 0.5);
        let gold = (id.x + 3 * id.y) % 13 == 0;
        return vec3<f32>((0.5 - max(rim.x, rim.y)) * 0.1,
            select(0.24 * relief_random(id, 99u), 0.97, gold), 0.5);
    }
    let broad = grain_noise(uv * 3.14) - 0.5;
    let chip = grain_noise(uv * 10.6) - 0.5;
    let warp = vec2<f32>(broad - 0.29 * chip, 0.27 * broad + 0.36 * chip);
    let wear = select(select(0.048, 0.081, paving), 0.015, profile == 2u || profile == 3u);
    let q = (uv + warp * wear) / module_m;
    let row = i32(floor(q.y));
    let shift = relief_random(vec2<i32>(row, 11), 99u);
    let pair = vec2<i32>(i32(floor(q.x + shift)), row);
    let cut = 0.31 + 0.38 * relief_random(pair, 79u);
    let f = fract(q + vec2<f32>(shift, 0.0));
    let left = f.x < cut;
    let id = vec2<i32>(2 * pair.x + select(1, 0, left), row);
    let tint = relief_random(id, 239u);
    let ends = min(min(f.x, 1.0 - f.x), abs(f.x - cut));
    let d = vec2<f32>(ends, min(f.y, 1.0 - f.y)) * module_m;
    let radius = 0.017 + 0.055 * tint;
    let bevel = min(min(d.x, d.y), (d.x + d.y - radius) * 0.707);
    return vec3<f32>(bevel, tint, 0.5 + 0.65 * broad + 0.35 * chip);
}

// Two adjacent staggered rows, two stones per row. Limiting the jitter
// keeps the neighbours bounded in the POM loop. The second distance
// pinches the joint, the first rounds off isolated tips of the cobbles.
// x is distance into the face, y its pigment seed, z its domed crown.
fn river_stones(uv: vec2<f32>) -> vec3<f32> {
    let pitch = max(0.10, scalar1());
    let at = vec2<f32>(uv.x - 0.047 * uv.y, uv.y) / (pitch * vec2<f32>(1.28, 0.91));
    let p = at + vec2<f32>(0.11,0.17)*sin(at.yx*vec2<f32>(1.17,1.52) + at*0.69);
    var best = 9.0;
    var next_d = 9.0;
    var tint = 0.0;
    for (var j = 0; j < 2; j += 1) {
        let row = i32(floor(p.y)) + j;
        let x = p.x - 0.5 * f32(row & 1);
        for (var i = 0; i < 2; i += 1) {
            let id = vec2<i32>(i32(floor(x)) + i, row);
            let t = relief_random(id, 481u);
            let delta = vec2<f32>(x, p.y) - vec2<f32>(id)
                + (vec2<f32>(t, fract(51.71*t))-0.5)*vec2<f32>(0.38,0.32);
            let r = dot(delta,delta) * (0.84 + 0.29*fract(t*19.37));
            next_d = min(next_d,max(best,r));
            tint = select(tint,t,r<best);
            best = min(best,r);
        }
    }
    let edge = min(0.66 * (sqrt(next_d) - sqrt(best)), 0.561 - sqrt(best));
    return vec3<f32>(pitch * edge, tint, saturate(1.0-2.6*best));
}

fn river_look(uv: vec2<f32>, footprint: f32) -> vec4<f32> {
    let stone = river_stones(uv);
    let tone = stone.y;
    let resolved = 1.0-smoothstep(0.08,0.52,footprint / scalar1());
    let hue = mix(vec3<f32>(0.32,0.46,0.61),vec3<f32>(1.43,1.18,0.84),tone);
    let mineral = hue * (0.52+0.79*fract(32.5*tone)+0.19*stone.z);
    let wash = grain_noise(uv*4.3);
    let on_face = smoothstep(0.003,0.015+0.4*footprint,stone.x);
    let bed = palette_accent()*vec3<f32>(1.09,1.01,0.91);
    let face = palette_base()*mineral*(0.79+0.39*wash);
    let colour = mix(palette_base()*0.86,mix(bed,face,on_face),resolved);
    return finish_color(colour,0.87-0.31*stone.z*on_face*resolved);
}

// One water-rounded stone. Sample in 3D so the same quartz threads
// cross the crown, turn into the doorway and reappear inside the loft.
fn river_boulder_look(p: vec3<f32>, n: vec3<f32>, footprint: f32) -> vec4<f32> {
    let cloud = value_noise_3d(p*0.64);
    let grains = value_noise_3d(p*3.7);
    let detail = 1.0-smoothstep(0.015,0.10,footprint);
    let grain = mix(0.5,grains,detail);
    let plane = dot(p,vec3<f32>(0.27,0.91,-0.18))+0.72*cloud+0.095*grain;
    let bands = abs(fract(plane*0.36)-0.5);
    let quartz = (1.0-smoothstep(0.005,0.021+0.22*footprint,bands))*detail;
    let thread = (1.0-smoothstep(0.001,0.008+0.2*footprint,abs(bands-0.043)))*detail;
    let mineral = mix(vec3<f32>(0.49,0.63,0.76),vec3<f32>(1.19,1.10,0.91),cloud);
    let wash = mix(palette_accent(),palette_base(),0.18+0.81*grain);
    let face = wash*mineral*(0.92+0.17*n.y);
    let vein = vec3<f32>(0.41,0.355,0.276)*(quartz+0.49*thread)*(0.16+0.64*grain);
    return finish_color(face+vein,0.62+0.16*grain-0.18*quartz);
}

// A quarried face carries a continuous sediment seam around its silhouette.
// Use the actual rock geometry for relief instead of marching it twice.
fn outcrop_look(p: vec3<f32>, footprint: f32) -> vec4<f32> {
    let wash = value_noise_3d(p*1.21);
    let bedding = dot(p,vec3<f32>(0.18,1.0,-0.11)) + 0.24*wash;
    let silt = grain_noise(vec2<f32>(p.x+p.z,bedding*8.0));
    let band = abs(fract(bedding*1.87)-0.5);
    let line = (1.0-smoothstep(0.014,0.064+footprint,band))*(1.0-smoothstep(0.02,0.11,footprint));
    let base = mix(palette_accent(),palette_base(),0.31+0.69*wash);
    return finish_color(base*(0.51+0.83*silt+0.36*line),0.85);
}

fn stone_look(uv: vec2<f32>, footprint: f32) -> vec4<f32> {
    if (material.scalars[0].w == 8.0) { return river_look(uv, footprint); }
    let block = masonry(uv);
    if (cut_profile() == 4u) {
        let far = smoothstep(0.025, 0.098, footprint);
        let glaze = mix(palette_base(), palette_accent(), mix(block.y, 0.18, far));
        let seam = mix(smoothstep(0.0, 0.004, block.x), 0.93, far);
        return finish_color(glaze * (0.43 + 0.57 * seam), 0.33);
    }
    let resolved = 1.0 - smoothstep(0.09, 0.42, footprint);
    let tone = mix(0.5, block.y, resolved);
    let bed = mix(palette_base(), palette_accent(), 0.10 + 0.49 * tone);
    let mineral = mix(vec3<f32>(0.88, 0.96, 1.09), vec3<f32>(1.14, 1.03, 0.85), tone);
    let moss = smoothstep(0.66, 0.9, block.z) * (0.11 + 0.42 * saturate(scalar2()));
    let patina = mix(mineral, vec3<f32>(0.61, 0.78, 0.49), moss);
    // Dry brush catches the high edge, then skips over chips.
    let edge = 1.0 - smoothstep(0.008, 0.038, abs(block.x - 0.054));
    let dry = edge * smoothstep(0.31, 0.67, block.z) * (1.0 - smoothstep(0.016, 0.086, footprint));
    // Retain coarse strokes but restore chips and the porous aggregate near a sill.
    let pores = (grain_noise(uv * 32.0) - 0.5) * (1.0 - smoothstep(0.009, 0.046, footprint));
    let varied = 1.02 + 0.36 * resolved * (block.z - 0.5) + 0.46 * pores + 0.23 * dry;
    return finish_color(bed * varied * patina, 0.81 + 0.12 * block.z);
}

// Paired dyed stripes with a small diamond picked out in undyed thread.
// Filter each scale independently. Cloth needs neither a relief march nor
// a separate decal draw. Preserve its mean color beyond the resolved band.
fn woven_cloth(uv: vec2<f32>, footprint: f32) -> vec4<f32> {
    let cycle = fract(uv.x / 0.72);
    let d = abs(cycle - 0.5);
    let aa = clamp(footprint / 0.72, 0.004, 0.12);
    let stripe = 1.0 - smoothstep(0.065 - aa, 0.065 + aa, abs(d - 0.36));
    let diamond = abs(d + 0.38 * abs(fract(uv.y / 0.28) - 0.5) - 0.15);
    let stitch = 1.0 - smoothstep(0.016 - aa, 0.016 + aa, diamond);
    let pattern = max(stripe, stitch * (1.0 - smoothstep(0.01, 0.05, footprint)));
    let mask = mix(pattern, 0.26, smoothstep(0.055, 0.23, footprint));
    let folds = 1.0 - 0.13 * (1.0 - smoothstep(0.0, 0.09, 0.5 - d))
        * (1.0 - smoothstep(0.03, 0.15, footprint));
    let nap = grain_noise(uv * vec2<f32>(39.0, 18.0)) - 0.5;
    let weave = 1.0 + 0.33 * nap * (1.0 - smoothstep(0.01, 0.06, footprint));
    let yarn = mix(palette_base(), palette_accent(), mask) * (folds * weave);
    return vec4<f32>(pigment_wash(uv, footprint, yarn), 0.93);
}

fn surface_look(world: vec3<f32>, footprint: f32) -> vec4<f32> {
    let uv = relief_uv(world, look_domain);
    let p = look_coord(world);
    switch material.kind {
        case KIND_TERRACOTTA: { return terracotta_look(uv, footprint); }
        case KIND_WOOD: { return wood_look(uv, footprint); }
        case KIND_HAY: { return hay_look(p); }
        case KIND_IRON: { return iron_look(p); }
        case KIND_STONE: {
            if (cut_profile() == 1u) { return marble_look(world, footprint); }
            return stone_look(uv, footprint);
        }
        default: { return stucco_look(uv, footprint); }
    }
}

fn surface_metallic(look: vec4<f32>) -> f32 {
    if (material.kind == KIND_IRON) {
        return mix(0.72, 0.18, saturate((look.w - 0.28) / 0.5));
    }
    if (material.kind == KIND_TERRACOTTA) {
        return 0.02;
    }
    return 0.0;
}

//---------------------------------------------------------
// Relief domain: stable metres in the dominant face plane.
// Roofs use XZ (same as Durham). Walls use ZY or XY.
//---------------------------------------------------------

struct ReliefDomain {
    a: vec3<f32>,
    b: vec3<f32>,
}

struct ReliefStyle {
    depth_m: f32,
    width_m: f32,
    dark: f32,
}

const POM_FADE_START_M: f32 = 35.0;
const POM_FADE_END_M: f32 = 90.0;
const POM_MIN_STEPS: i32 = 6;
const POM_MAX_STEPS: i32 = 40;
const POM_REFINE_STEPS: i32 = 3;
const RELIEF_NORMAL_EPS_M: f32 = 0.006;

fn relief_hash(p: vec2<i32>, seed: u32) -> u32 {
    var v = (bitcast<u32>(p.x) * 0x8da6b343u)
          ^ (bitcast<u32>(p.y) * 0xd8163841u) ^ seed;
    v = (v ^ (v >> 16u)) * 0x7feb352du;
    v = (v ^ (v >> 15u)) * 0x846ca68bu;
    return v ^ (v >> 16u);
}

fn relief_random(p: vec2<i32>, seed: u32) -> f32 {
    return f32(relief_hash(p, seed) >> 8u) * (1.0 / 16777216.0);
}

fn relief_domain(n: vec3<f32>) -> ReliefDomain {
    let an = abs(n);
    if (an.y >= an.x && an.y >= an.z) {
        return ReliefDomain(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0));
    }
    // Upright timber uses the fourth recipe scalar. Rotate the entire
    // face basis so the parallax ray, normal and albedo agree.
    if (material.kind == KIND_WOOD && material.scalars[0].w > 0.5) {
        let transverse = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), an.x >= an.z);
        return ReliefDomain(vec3<f32>(0.0, 1.0, 0.0), transverse);
    }
    if (an.x >= an.z) {
        return ReliefDomain(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 1.0, 0.0));
    }
    return ReliefDomain(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0));
}

fn relief_uv(p: vec3<f32>, domain: ReliefDomain) -> vec2<f32> {
    return vec2<f32>(dot(p, domain.a), dot(p, domain.b));
}

fn relief_style() -> ReliefStyle {
    switch material.kind {
        case KIND_TERRACOTTA: {
            return ReliefStyle(0.008, 0.014, 0.61);
        }
        case KIND_WOOD: {
            return ReliefStyle(0.008, 0.010, 0.55);
        }
        case KIND_HAY: {
            return ReliefStyle(0.016, 0.012, 0.68);
        }
        case KIND_IRON: {
            return ReliefStyle(0.008, 0.018, 0.55);
        }
        case KIND_STONE: {
            if (material.scalars[0].w == 8.0) { return ReliefStyle(0.155*scalar1(), 0.077*scalar1(), 0.32); }
            if (cut_profile() == 1u) { return ReliefStyle(0.0, 0.01, 1.0); }
            if (cut_profile() == 4u) { return ReliefStyle(0.004, 0.006, 0.62); }
            if (cut_profile() == 2u) { return ReliefStyle(0.028, 0.02, 0.54); }
            return ReliefStyle(0.043, 0.031, 0.31);
        }
        default: {
            return ReliefStyle(0.009, 0.019, 0.85);
        }
    }
}

fn grid_edge_m(uv: vec2<f32>, tile_m: f32) -> f32 {
    let fx = fract(uv.x / tile_m);
    let fy = fract(uv.y / tile_m);
    let dx = min(fx, 1.0 - fx) * tile_m;
    let dy = min(fy, 1.0 - fy) * tile_m;
    return min(dx, dy);
}

fn stucco_height(uv: vec2<f32>) -> f32 {
    let coat = lime_coat(uv);
    return 0.88 + 0.10 * coat.y - 0.36 * coat.x;
}

fn terracotta_height(uv: vec2<f32>, width_m: f32) -> f32 {
    let d = grid_edge_m(uv, TILE_M);
    let seat = smoothstep(0.001, width_m, d);
    let crown = smoothstep(0.0, 0.072, d);
    return seat * (0.76 + 0.23 * crown);
}

fn wood_height(uv: vec2<f32>, width_m: f32) -> f32 {
    let board = timber(uv);
    let seam = smoothstep(0.001, width_m, board.x);
    return seam * (0.98 - 0.082 * board.y - 0.047 * board.z - 0.16 * board.w);
}

fn hay_height(uv: vec2<f32>, width_m: f32) -> f32 {
    let strand = 0.04;
    let cell = vec2<i32>(i32(floor(uv.x / 0.35)), i32(floor(uv.y / strand)));
    let wobble = (relief_random(cell, 53u) - 0.5) * 0.35;
    let s = fract(uv.y / strand + wobble);
    let ridge = pow(1.0 - abs(s * 2.0 - 1.0), 0.55);
    let gap = 1.0 - smoothstep(0.0, width_m, min(s, 1.0 - s) * strand);
    return mix(0.28, 1.0, ridge) * mix(1.0, 0.55, gap * 0.35);
}

fn iron_height(uv: vec2<f32>, width_m: f32) -> f32 {
    let seam = smoothstep(0.0, width_m, grid_edge_m(uv, 0.85));
    let id = vec2<i32>(floor(uv * 5.5));
    let pit_n = relief_random(id, 101u);
    let pit = 1.0 - 0.55 * pow(saturate((pit_n - 0.78) / 0.22), 2.0);
    return min(seam, pit);
}

fn stone_height(uv: vec2<f32>, width_m: f32) -> f32 {
    if (material.scalars[0].w == 8.0) {
        let stone = river_stones(uv);
        let rim = smoothstep(0.003,width_m,stone.x);
        return 0.055+rim*(0.38+0.43*stone.z+0.13*stone.y);
    }
    if (cut_profile() == 1u) { return 1.0; }
    let block = masonry(uv);
    let joint = smoothstep(0.003, width_m, block.x);
    let crown = smoothstep(0.006, 0.108, block.x);
    let face = 0.56 + 0.22 * crown + 0.12 * block.y + 0.10 * block.z;
    return 0.055 + joint * (face - 0.055);
}

fn relief_height(uv: vec2<f32>, width_m: f32) -> f32 {
    switch material.kind {
        case KIND_TERRACOTTA: { return terracotta_height(uv, width_m); }
        case KIND_WOOD: { return wood_height(uv, width_m); }
        case KIND_HAY: { return hay_height(uv, width_m); }
        case KIND_IRON: { return iron_height(uv, width_m); }
        case KIND_STONE: { return stone_height(uv, width_m); }
        default: { return stucco_height(uv); }
    }
}

struct ReliefHit {
    offset: vec3<f32>,
    height: f32,
    t: f32,
}

// N·(Q-P) + D*(1-h(uv(Q))) = 0 on Q = P - V*s.
// Same solver as Durham terrain; uv is the face-plane projection.
fn trace_relief(
    uv0: vec2<f32>,
    ray_uv: vec2<f32>,
    ray_world: vec3<f32>,
    style: ReliefStyle,
) -> ReliefHit {
    let travel = length(ray_uv);
    let requested = ceil(travel / max(style.width_m * 0.25, 1e-4));
    let steps = i32(clamp(requested, f32(POM_MIN_STEPS), f32(POM_MAX_STEPS)));
    let h0 = relief_height(uv0, style.width_m);
    if (h0 >= 1.0) {
        return ReliefHit(vec3<f32>(0.0), h0, 0.0);
    }

    var lo = 0.0;
    var hi = 1.0;
    var f_lo = h0 - 1.0;
    var f_hi = 0.0;

    for (var i = 1; i <= POM_MAX_STEPS; i = i + 1) {
        if (i > steps) {
            break;
        }
        let t = f32(i) / f32(steps);
        let f = relief_height(uv0 + ray_uv * t, style.width_m) - (1.0 - t);
        if (f >= 0.0) {
            hi = t;
            f_hi = f;
            break;
        }
        lo = t;
        f_lo = f;
    }

    for (var i = 0; i < POM_REFINE_STEPS; i = i + 1) {
        let mid = 0.5 * (lo + hi);
        let f = relief_height(uv0 + ray_uv * mid, style.width_m) - (1.0 - mid);
        if (f >= 0.0) {
            hi = mid;
            f_hi = f;
        } else {
            lo = mid;
            f_lo = f;
        }
    }

    let fraction = clamp(-f_lo / max(f_hi - f_lo, 1e-7), 0.0, 1.0);
    let t = mix(lo, hi, fraction);
    return ReliefHit(
        ray_world * t,
        relief_height(uv0 + ray_uv * t, style.width_m),
        t,
    );
}

fn relief_gradient(uv: vec2<f32>, width_m: f32) -> vec2<f32> {
    let e = RELIEF_NORMAL_EPS_M;
    let dx = relief_height(uv + vec2<f32>(e, 0.0), width_m)
        - relief_height(uv - vec2<f32>(e, 0.0), width_m);
    let dy = relief_height(uv + vec2<f32>(0.0, e), width_m)
        - relief_height(uv - vec2<f32>(0.0, e), width_m);
    return vec2<f32>(dx, dy) / (2.0 * e);
}

// Two fixed lookups into the generated roof heights approximate the skyline.
// Broad reflections only. There is no extra scene pass or temporal history.
fn skyline(p: vec3<f32>, ray: vec3<f32>) -> vec3<f32> {
    let uv = p.xz * material.site.w + 0.5;
    let step_uv = ray.xz * material.site.w;
    let near_h = textureSampleLevel(district, map_sampler, uv + step_uv * 18.0, 0.0).g * 64.0;
    let far_h = textureSampleLevel(district, map_sampler, uv + step_uv * 40.0, 0.0).g * 64.0;
    let roof = max(near_h - 18.0 * ray.y, far_h - 40.0 * ray.y);
    let clear = smoothstep(-1.6, 1.6, p.y - roof);
    let up = smoothstep(-0.14, 0.48, ray.y);
    let sky = mix(vec3<f32>(0.90,0.75,0.59), vec3<f32>(0.30,0.61,0.95), up);
    let wall = vec3<f32>(0.062,0.10,0.145) + vec3<f32>(0.093,0.060,0.028)
        * smoothstep(0.24,0.78,fract((p.y + 23.0 * ray.y)/3.8));
    return mix(wall, sky, clear * smoothstep(-0.46,0.05,ray.y));
}

// Inset back wall and partly lowered blinds. Each bay's state is constant
// in site coordinates. Move the back plane with the eye, never the frames.
fn window_look(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, px: f32, civic: bool) -> vec4<f32> {
    let width = select(1.91,1.46,civic);
    let height = select(3.8,3.4,civic);
    let x_face = abs(n.x) > abs(n.z);
    let uv = vec2<f32>(select(p.x,p.z,x_face), p.y-select(0.0,4.0,civic));
    let size = vec2<f32>(width,height);
    let cell = floor(uv/size);
    let bay = vec2<i32>(cell) + vec2<i32>(select(-13, 31, x_face),select(-27, 7, n.x+n.z>0.0));
    let state = relief_random(bay, 311u);
    let blind = relief_random(bay, 173u);
    let facing = saturate(dot(n,v));
    let pos = fract(uv/size);
    let room = pos - vec2<f32>(select(v.x,v.z,x_face),v.y) * (0.82 / max(0.32,facing)) / size;
    let aa = clamp(px*0.43,0.008,0.15);
    // A rounded gasket at pane scale, inside the deep architectural
    // reveals. Filter its lip independently of the room behind it.
    let rad = select(0.29,0.21,civic);
    let d = abs(pos-0.5)*size - (0.5*size - vec2<f32>(0.062,0.19) - rad);
    let edge = length(max(d,vec2<f32>(0.0))) + min(max(d.x,d.y),0.0) - rad;
    let seal = 1.0-smoothstep(-aa,aa,edge);
    let reveal = smoothstep(0.0,0.24, min(room.x,1.0-room.x));
    let ceiling = smoothstep(0.74,0.79,room.y);
    let warm = smoothstep(0.68,0.87,state);
    let lining = mix(vec3<f32>(0.034,0.088,0.118),vec3<f32>(0.91,0.49,0.19),warm);
    let shade = smoothstep(0.97-blind*blind*0.70,1.0-blind*blind*0.70,pos.y);
    let slats = (0.5 - abs(fract(uv.y*6.0)-0.5)) * (1.0-smoothstep(0.018,0.11,px));
    let shade_tint = mix(vec3<f32>(0.08,0.18,0.20),vec3<f32>(0.61,0.45,0.29),state);
    let inside = lining * (0.28 + 0.53 * reveal + 0.40 * ceiling);
    let back = mix(inside,shade_tint*(0.54+0.8*slats),shade);
    // Tiny variations in pane alignment interrupt a long reflection.
    let pane_n = normalize(n + vec3<f32>(0.0,0.044*(state-0.5),0.0));
    let reflected = skyline(p,reflect(-v,pane_n));
    let fresnel = pow(1.0-facing,3.0);
    let tint = palette_base()*0.36 + back * (0.12 + 0.50*state);
    let pane = tint + reflected * (0.10+0.45*fresnel+0.15*blind);
    let recess = 0.46 + 0.54*smoothstep(0.0,0.31,1.0-pos.y);
    let lip = 1.0-smoothstep(0.0,0.022+aa,abs(edge-0.035));
    let rim = vec3<f32>(0.018,0.029,0.046)+vec3<f32>(0.08,0.105,0.13)*lip;
    return vec4<f32>(mix(rim,pane,seal)*recess,0.15+0.08*blind+0.3*(1.0-seal));
}

fn pool_look(p: vec3<f32>, v: vec3<f32>, px: f32) -> vec4<f32> {
    let chop = grain_noise(p.xz*vec2<f32>(2.7,11.0))-0.5;
    let crest = grain_noise(p.zx*vec2<f32>(1.3,6.2))-0.5;
    let n = normalize(vec3<f32>(crest*0.13,1.0,chop*0.21));
    let facing = saturate(dot(v,n));
    let ray = reflect(-v,n);
    let ripple = (0.86 + 0.36*chop + 0.18*crest);
    let glint = smoothstep(0.33,0.47,chop)*(1.0-smoothstep(0.02,0.13,px));
    return vec4<f32>(palette_base()*ripple*0.54 + skyline(p,ray)*
        (0.17+0.54*pow(1.0-facing,3.0)+0.7*glint),0.14);
}

// Palm Court. Lay dilute colour over the formwork, then pick out
// the low tide mark of the wash. Local metres keep the pigment fixed.
fn mineral_wash(uv: vec2<f32>, px: f32, base: vec3<f32>) -> vec3<f32> {
    let w = grain_noise(uv*vec2<f32>(0.29,0.18));
    let granule = grain_noise(uv*5.2)-0.5;
    let detail = 1.0-smoothstep(0.045,0.24,px);
    let bleed = w + 0.24*granule*detail;
    let tide = 1.0-smoothstep(0.0,0.044+px*0.13,abs(bleed-0.43));
    let settled = 1.0-smoothstep(0.39,0.56,bleed);
    let tint = mix(vec3<f32>(1.09,1.01,0.88),vec3<f32>(0.72,0.78,1.01),settled);
    return base*tint*(0.96+0.15*w+detail*(0.28*granule-0.13*tide));
}

fn board_cast(uv: vec2<f32>, px: f32) -> vec4<f32> {
    let panel = vec2<f32>(3.6, 1.9);
    let v = (fract(uv / panel) - 0.5) * panel;
    let edge = 0.5 * panel - abs(v);
    let joint = 1.0 - smoothstep(0.002, 0.011 + px, min(edge.x, edge.y));
    let pour = relief_random(vec2<i32>(floor(uv/panel)),253u);
    let streak = grain_noise(uv * vec2<f32>(2.6,0.23));
    let tone = 0.80 + 0.27*streak + 0.13*pour
        - 0.29 * joint * (1.0 - smoothstep(0.04,0.18,px));
    return vec4<f32>(mineral_wash(uv,px,palette_base()) * tone, 0.62 + 0.21 * streak);
}

// The cut follows a bed of slate. Sample the whole block in site
// coordinates so the veins turn its corners without changing scale.
fn cleaved_slate(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, px: f32) -> vec4<f32> {
    let bed = p.y + dot(p.xz,vec2<f32>(0.62,-0.34));
    let run = dot(p.xz,vec2<f32>(0.73,0.84));
    let uv = vec2<f32>(run,bed);
    let stain = grain_noise(uv*vec2<f32>(0.23,0.12));
    let strata = grain_noise(vec2<f32>(run*0.49,bed*1.9+stain));
    let split = 1.0-smoothstep(0.0,0.024+0.19*px,abs(strata-0.47));
    let mica = split*(1.0-smoothstep(0.055,0.22,px));
    let rake = pow(1.0-saturate(dot(n,v)),3.0);
    let stone = mineral_wash(uv,px,palette_base())*(0.62+0.60*stain+0.25*strata);
    let luster = vec3<f32>(0.067,0.09,0.135)*(rake+0.28*mica);
    return vec4<f32>(stone+luster,0.57+0.19*stain-0.24*mica);
}

// Silver threads catch the light at the lip and break into froth at
// the foot of each spill. Static, like the pool reflections below.
fn spillway(p: vec3<f32>, px: f32) -> vec4<f32> {
    // Measure from the bottom of each 2.76 m drop in the cascade.
    let height = fract(p.y / 2.76) * 2.76;
    let flow = vec2<f32>(p.x, p.y - p.z);
    let wash = grain_noise(flow*vec2<f32>(1.8,0.78));
    let uv = flow*vec2<f32>(11.4,0.51) + 0.46*wash;
    let run = grain_noise(uv) + 0.34*grain_noise(uv * vec2<f32>(0.27,2.9));
    let sheen = mix(smoothstep(0.58,1.2,run),0.24,smoothstep(0.06,0.32,px));
    let churn = grain_noise(flow*vec2<f32>(4.7,6.1));
    let foam = 1.0 - smoothstep(0.16,0.69,height+0.57*(churn-0.5));
    let rim = smoothstep(2.29,2.78,height+0.15*(wash-0.5));
    let stream = palette_base() * (0.56+0.91*wash) + vec3<f32>(0.06,0.27,0.21)*sheen;
    let light = 0.19*sheen + 0.34*rim + foam*(0.24+0.62*churn);
    return vec4<f32>(mix(stream,vec3<f32>(0.67,0.92,0.86),light),0.23);
}

// Keep the inlay in street coordinates on rotated sites.
fn street_axes(world: vec2<f32>) -> vec2<f32> {
    let axis = material.scalars[0].yz;
    return vec2<f32>(dot(world,axis),dot(world,vec2<f32>(-axis.y,axis.x)));
}

// The old red border and jade lozenges sit flush in the worn flags.
// Both follow the street even when the site is rotated.
fn market_border(p: vec2<f32>, px: f32, slab: vec4<f32>) -> vec4<f32> {
    let x = abs(abs(p.x) - 2.55);
    let z = abs(fract(p.y * 0.5 + 0.5) - 0.5) * 2.0;
    let aa = clamp(px, 0.006, 0.23);
    let strip = 1.0 - smoothstep(0.13 - aa, 0.13 + aa, x);
    let jade = 1.0 - smoothstep(0.24 - aa, 0.24 + aa, x + z);
    let band = mix(slab.rgb, slab.rgb * vec3<f32>(0.36,0.22,0.24), strip);
    let tile = vec3<f32>(0.018,0.12,0.113) * (0.6 + slab.g);
    return vec4<f32>(mix(band,tile,jade),mix(slab.w,0.36,jade));
}

// The inlaid variant uses three cuts of stone and worn cart tracks.
fn market_paving(world: vec2<f32>, px: f32) -> vec4<f32> {
    let p = street_axes(world);
    let edge = abs(p.x);
    let inner = edge < 2.36;
    let border = abs(edge-2.55);
    let size = select(select(vec2<f32>(0.74,0.38),vec2<f32>(1.58,0.91),inner),vec2<f32>(0.19,0.25),border<0.19);
    let grid = p/size + vec2<f32>(0.5*floor(p.y/size.y),0.0);
    let shade = relief_random(vec2<i32>(floor(grid)),173u);
    let d = (0.5-abs(fract(grid)-0.5))*size;
    let thickness = 0.009+0.007*shade;
    let seam = (1.0-smoothstep(0.0,thickness+px,min(d.x,d.y)))*(1.0-smoothstep(0.04,0.17,px));
    let worn = 1.0-smoothstep(0.08,0.46,abs(edge-1.07));
    let band = 1.0-smoothstep(0.18,0.19+px,border);
    let wire = 1.0-smoothstep(0.007,0.017+px,abs(border-0.15));
    let ink = mix(palette_base(),vec3<f32>(0.034,0.123,0.135),band);
    let gold = mix(ink,vec3<f32>(0.75,0.38,0.092),wire);
    return vec4<f32>(mineral_wash(p,px,gold)*(0.71+0.36*shade-0.47*seam+0.09*worn),0.79-0.32*worn-0.32*wire);
}

// Large flags give way to concentric, offset wedge courses at the pool.
// The glazed band marks the high-water line. No height tracing on paving.
fn court_paving(at: vec2<f32>, px: f32) -> vec4<f32> {
    let p = at + vec2<f32>(0.0,20.0);
    let r = length(p);
    var uv = p;
    var size = vec2<f32>(3.6,1.8);
    var ink = palette_base();
    if (r > 0.01 && r < 10.5) {
        let phase = atan2(p.y,p.x) * 0.15915494;
        let row = floor(r/0.75);
        size = vec2<f32>(1.26,0.75);
        uv = vec2<f32>(phase*max(12.0,row*4.0)*size.x,r);
        let band = abs(r-7.125);
        let rim = smoothstep(0.29,0.32,band);
        let gold = vec3<f32>(0.81,0.46,0.13);
        let wave = abs(fract(phase*48.0)-0.5);
        let diamond = 1.0-smoothstep(0.15,0.18+px,wave*0.65+band);
        let border = mix(vec3<f32>(0.027,0.12,0.15),gold,max(rim,diamond));
        ink = mix(border,ink,smoothstep(0.365,0.38+px,band));
    }
    let grid = vec2<f32>(uv.x/size.x + 0.5*floor(uv.y/size.y),uv.y/size.y);
    let d = (0.5-abs(fract(grid)-0.5))*size;
    let joint = min(d.x,d.y);
    let detail = 1.0-smoothstep(0.055,0.27,px);
    let shade = relief_random(vec2<i32>(floor(grid)),173u);
    let seam = 1.0-smoothstep(0.001,0.018+px,joint);
    let worn = smoothstep(0.0,0.24,joint);
    let painted = mineral_wash(p,px,ink);
    return vec4<f32>(painted*(0.78 + 0.30*shade - detail*0.52*seam),0.79-0.27*worn);
}

// A fired ceramic dot screen on blue glazing. The grazing band follows
// the actual view direction around the curved facade.
fn frit_glass(p: vec3<f32>, uv: vec2<f32>, px: f32, n: vec3<f32>, v: vec3<f32>) -> vec4<f32> {
    let ray = reflect(-v,n);
    let sky = smoothstep(-0.16,0.62,ray.y);
    let haze = value_noise_3d(ray * 6.0 + vec3<f32>(1.0,3.0,1.0));
    let edge = pow(1.0 - saturate(dot(n,v)),3.0);
    let stripe = abs(fract(uv.y * 7.0) - 0.5);
    let frit = (1.0 - smoothstep(0.045,0.085+px*4.0,stripe))
        * (1.0-smoothstep(0.018,0.082,px));
    let dark = palette_base() * (0.54 + 0.32 * value_noise_3d(p * vec3<f32>(0.58,0.1,0.58)));
    let sheen = vec3<f32>(0.38,0.58,0.67) * (sky * (0.08 + 0.24*haze) + 0.38*edge);
    return vec4<f32>(dark + sheen + vec3<f32>(0.042)*frit, 0.19+0.19*frit);
}

fn plain_weave(uv: vec2<f32>, px: f32) -> vec4<f32> {
    let fibre = grain_noise(uv * vec2<f32>(96.0,43.0)) - 0.5;
    let yarn = 0.93 + 0.13 * grain_noise(uv * 6.0) +
        0.40 * fibre * (1.0-smoothstep(0.006,0.035,px));
    return vec4<f32>(palette_base()*yarn,0.81);
}

@fragment
fn fragment(
    @builtin(front_facing) is_front: bool,
    mesh: VertexOutput,
) -> @location(0) vec4<f32> {
    // Copy mesh flags (shadow receiver, etc.) plus view / frag / prepared N.
    // `pbr_input_new()` leaves `flags = 0`, so `apply_pbr_lighting` skipped shadow maps.
    @if(WORLD_FLAT) return vec4<f32>(0.5, 0.5, 0.5, 1.0);
    var pbr_input = pbr_input_from_vertex_output(mesh, is_front, false);

    // Indirect district instances share a draw owner and always have
    // positive scale. Their slot in a compacted list is not a mesh ID.
    @if(QUARTER_PATCH) pbr_input.flags = (1u << 29u) | (1u << 31u);
    let P = mesh.world_position.xyz;
    let N = normalize(pbr_input.world_normal);
    let V = pbr_input.V;
    let domain = relief_domain(N);
    look_domain = domain;
    let uv0 = relief_uv(P, domain);
    let style = relief_style();
    let camera_distance = length(P - view.world_position.xyz);

    let footprint = max(length(dpdx(uv0)), length(dpdy(uv0)));
    let resolution_w = 1.0 - smoothstep(style.width_m * 0.5, style.width_m * 1.25, footprint);
    let pom_distance_w = 1.0 - smoothstep(POM_FADE_START_M, POM_FADE_END_M, camera_distance);
    let facing_w = smoothstep(0.025, 0.10, dot(N, V));
    @if(WORLD_NO_POM) let pom_w = 0.0;
    @if(!WORLD_NO_POM) let pom_w = pom_distance_w * resolution_w * facing_w;

    // Fade the displacement rather than evaluating the entire color recipe
    // twice. The palette, grain and relief then stay in register at the seam.
    let mapped = material.site.w > 0.0;
    let local = P - material.site.xyz;
    let profile = material.scalars[0].w;
    var look = vec4<f32>(0.0);
    var n = N;
    if (material.kind == KIND_STONE && profile == 10.0) {
        look = river_boulder_look(local,N,footprint);
    } else if (material.kind == KIND_STONE && profile == 9.0) {
        look = outcrop_look(P,footprint);
    } else if (mapped && material.kind == KIND_STONE && profile == 6.0 && N.y > 0.9) {
        look = market_paving(local.xz,footprint);
    } else if (material.kind == KIND_STONE && cut_profile() == 1u) {
        look = marble_look(P, footprint);
    } else if (mapped && material.kind == KIND_STONE && profile == 5.0 && local.y < 0.01 && N.y > 0.9) {
        look = court_paving(local.xz, footprint);
    } else if (material.kind == KIND_TERRACOTTA && profile == 1.0) {
        // Clay at the foot, pooled slip on the belly and a combed band
        // under the shoulder. Interpolated ring coordinates avoid a UV seam.
        @if(VERTEX_COLORS) let pot = mesh.color.xyz;
        @if(!VERTEX_COLORS) let pot = vec3<f32>(0.0,0.5,0.0);
        let h = pot.y;
        let px_wide = max(footprint, max(abs(dpdx(h)),abs(dpdy(h))));
        let uv = vec2<f32>(pot.x+pot.z*0.5, h*2.0);
        let grain = grain_noise(uv*vec2<f32>(9.0,1.8));
        let wet = smoothstep(0.10,0.14,h+0.095*grain);
        let rim = abs(h-0.62);
        let line = min(abs(rim-0.053),abs(h-0.903));
        let tooth = abs(fract(uv.x*4.0)-0.5);
        let motif = min(line,abs(rim+tooth*0.072-0.033));
        let ink = (1.0-smoothstep(0.002,0.011+px_wide,motif))*(1.0-smoothstep(0.012,0.055,px_wide));
        let glaze = mineral_wash(uv*2.8,footprint,palette_base())*(0.58+0.64*grain);
        let body = mix(vec3<f32>(0.32,0.131,0.079),glaze,wet);
        let fired = mix(body,vec3<f32>(0.94,0.54,0.20),ink);
        let gleam = pow(1.0-saturate(dot(N,V)),3.0);
        look = vec4<f32>(fired*(0.51+0.49*smoothstep(0.0,0.37,h))+vec3<f32>(0.062,0.093,0.12)*gleam*wet,0.72-wet*(0.27+0.20*grain));
    } else if (material.kind == KIND_FABRIC) {
        if (profile == 3.0) {
            // Woven ends repeat at the five scallops. Keep broad washes
            // through the roof, with the finest thread on the turned hem.
            @if(VERTEX_COLORS) let st = mesh.color.xy;
            @if(!VERTEX_COLORS) let st = uv0 * 0.06;
            let aa = min(0.09, max(length(dpdx(st)),length(dpdy(st))));
            let uv = st * vec2<f32>(4.0,3.6);
            let field = plain_weave(uv,aa*4.0);
            let warp = abs(fract(st.x*5.0)-0.5);
            let stitch = abs(st.y-0.90)+warp*0.115;
            let brocade = min(abs(stitch-0.051),abs(stitch-0.030));
            let thread = min(min(abs(st.y-0.976),abs(st.y-0.82)),brocade);
            let fade = 1.0-smoothstep(0.004,0.035,aa);
            let braid = (1.0-smoothstep(0.002,0.006+aa,thread))*fade;
            let binding = smoothstep(0.942,0.958,st.y)+0.36*smoothstep(0.42,0.47,warp);
            let pigment = mineral_wash(uv,aa*4.0,field.rgb)*(1.02-0.4*binding);
            look = vec4<f32>(mix(pigment,vec3<f32>(0.97,0.59,0.21),braid),0.83-0.33*braid);
        } else if (mapped && profile == 2.0) {
            // Cut on the bias. The dyed stripes follow the cloth into
            // each valley, even where its dominant world axis changes.
            @if(VERTEX_COLORS) let st = mesh.color.xy;
            @if(!VERTEX_COLORS) let st = uv0 * 0.06;
            // A change of world projection across a fold can produce
            // an enormous derivative. Filter in the cloth's own coordinates.
            let thread_px = min(0.24,15.0*max(length(dpdx(st)),length(dpdy(st))));
            let cloth = plain_weave(st * 15.0, thread_px);
            let seam = 1.0 - smoothstep(0.0,0.014+thread_px*0.16,abs(fract(st.y*8.0+0.5)-0.5));
            let tooth = abs(fract(st.x*22.0)-0.5);
            let band = abs(min(st.y,1.0-st.y)-0.073);
            let embroidery = (1.0-smoothstep(0.02,0.024+0.06*thread_px,band+tooth*0.07));
            let dye = mix(cloth.rgb,vec3<f32>(0.96,0.64,0.28),embroidery);
            look = vec4<f32>(mineral_wash(st*10.0,thread_px,dye)*(1.0-0.24*seam),0.87);
        } else if (material.scalars[0].w == 1.0) {
            look = plain_weave(uv0, footprint);
        } else {
            look = woven_cloth(uv0, footprint);
        }
    } else if (material.kind == KIND_STUCCO && material.scalars[0].w == 1.0) {
        look = board_cast(relief_uv(local,domain), footprint);
    } else if (material.kind == KIND_STUCCO && material.scalars[0].w == 2.0) {
        look = frit_glass(local, relief_uv(local,domain), footprint, N, V);
    } else if (mapped && material.kind == KIND_STUCCO && (profile == 3.0 || profile == 4.0)) {
        look = window_look(local,N,V,footprint,profile == 4.0);
    } else if (mapped && material.kind == KIND_STUCCO && profile == 5.0) {
        look = pool_look(local,V,footprint);
    } else if (mapped && material.kind == KIND_STUCCO && profile == 6.0) {
        look = cleaved_slate(local,N,V,footprint);
    } else if (mapped && material.kind == KIND_STUCCO && profile == 7.0) {
        look = spillway(local,footprint);
    } else if (mapped && material.kind == KIND_STUCCO && profile == 8.0) {
        // Height and the phase of a flute come from the swept horn.
        // Keep the warm pigment in the throat. A nacreous film catches
        // the sky at grazing angles, strongest just inside the rolled lip.
        @if(VERTEX_COLORS) let flute = mesh.color.xyz;
        @if(!VERTEX_COLORS) let flute = vec3<f32>(0.5,0.0,0.0);
        let tone = grain_noise(uv0*vec2<f32>(2.3,0.72));
        let stain = smoothstep(0.23,0.96,flute.x+0.09*tone);
        let wash = mineral_wash(uv0*0.64,footprint,palette_base());
        let band = abs(flute.x-0.891-0.018*flute.y);
        let edge = 1.0-smoothstep(0.002,0.008+min(0.025,footprint*0.03),band);
        let rim = pow(1.0-saturate(dot(N,V)),2.0);
        let pearl = mix(vec3<f32>(0.05,0.17,0.18),vec3<f32>(0.28,0.13,0.075),0.5+0.5*flute.z);
        let shell = wash*(0.42+0.56*stain+0.12*flute.y+0.15*tone)+pearl*rim;
        look = vec4<f32>(mix(shell,vec3<f32>(0.88,0.49,0.18),edge),0.61-0.23*stain+0.095*tone);
    } else if (mapped && material.kind == KIND_STUCCO && profile == 9.0) {
        // Lofts supply a longitudinal station and two section coordinates.
        // Old paint survives between the transverse laps of the skin.
        @if(VERTEX_COLORS) let hull = mesh.color.xyz;
        @if(!VERTEX_COLORS) let hull = vec3<f32>(0.0,0.0,0.5);
        let station = hull.z*8.0;
        let px = max(0.001,fwidth(station));
        let seam = abs(fract(station+0.5)-0.5);
        let joint = (1.0-smoothstep(0.006,0.013+px,seam))*(1.0-smoothstep(0.04,0.24,px));
        let wear = grain_noise(uv0*vec2<f32>(1.7,5.4));
        let seal = 1.0-smoothstep(0.014,0.022+0.18*px,abs(hull.z-0.746));
        let sun = pow(1.0-saturate(dot(N,V)),3.0);
        let glaze = mineral_wash(uv0*0.82,footprint,palette_base())*(0.73+0.36*wear+0.14*hull.y);
        let panel = mix(glaze,vec3<f32>(0.74,0.41,0.12),0.82*seal);
        look = vec4<f32>(panel*(1.0-0.53*joint)+vec3<f32>(0.13,0.16,0.19)*sun,0.31+0.22*wear+0.14*joint);
    } else if (mapped && material.kind == KIND_IRON) {
        // Brushed sheet has no height march. Keep long sky and ground
        // highlights across folds while the brushed grain breaks them up.
        let ray = reflect(-V,N);
        let grain = grain_noise(uv0*vec2<f32>(6.0,61.0));
        let shine = smoothstep(-0.24,0.20,ray.y);
        let stripe = 1.0 - smoothstep(0.0,0.16,abs(ray.y-0.16));
        let tint = palette_base()*(0.56+0.20*grain+0.77*shine+1.63*stripe);
        look = vec4<f32>(tint,0.24+0.18*grain);
    } else {
        var sample_at = P;
        var height = 1.0;
        if (pom_w > 1e-4) {
            let ray_world = -V * (style.depth_m / max(dot(N, V), 0.06));
            let ray_uv = relief_uv(ray_world, domain);
            let hit = trace_relief(uv0, ray_uv, ray_world, style);
            sample_at += hit.offset * pom_w;
            height = hit.height;
            let g = relief_gradient(uv0 + ray_uv * hit.t * pom_w, style.width_m);
            let world_g = g.x * domain.a + g.y * domain.b;
            let tangent_g = world_g - N * dot(world_g, N);
            n = normalize(N - style.depth_m * pom_w * tangent_g);
        }

        if (pom_w < 1.0) {
            let visual_width = max(style.width_m, min(footprint, 2.0 * style.width_m));
            let visual_h = relief_height(relief_uv(sample_at, domain), visual_width);
            height = mix(visual_h, height, pom_w);
        }
        let resolved = 1.0 - smoothstep(style.width_m * 1.65, style.width_m * 6.0, footprint);
        let cavity = mix(style.dark, 1.0, height);
        let albedo = surface_look(sample_at, footprint);
        var dye = albedo.xyz;
        if (material.kind != KIND_HAY && material.kind != KIND_IRON) {
            dye = pigment_wash(relief_uv(sample_at, domain), footprint, dye);
        }
        look = vec4<f32>(dye * mix(1.0, cavity, resolved * facing_w), albedo.w);
    }

    if (mapped && material.kind == KIND_STONE && profile == 7.0 && N.y > 0.9) {
        look = market_border(street_axes(local.xz), footprint, look);
    }
    if (mapped) {
        // Keep slab soffits in shade. Recessed ground-floor panels
        // darken where they meet the street, below the reach of sky fill.
        let shelter = smoothstep(0.26,0.93,-N.y);
        let foot = (1.0 - smoothstep(0.0,1.14,local.y)) * (1.0-abs(N.y));
        var shade_factor = (1.0 - select(0.61,0.18,material.kind == KIND_FABRIC && profile >= 2.0)*shelter) * (1.0-0.55*foot);
        if (local.y < 0.15 && N.y > 0.8) {
            let contact = textureSampleLevel(district,map_sampler,local.xz*material.site.w+0.5,0.0).r;
            shade_factor *= 1.0 - contact;
        }
        let pooling = vec3<f32>(0.055,0.054,0.14)*(1.0-shade_factor);
        look = vec4<f32>(look.rgb * shade_factor + pooling * dot(look.rgb,vec3<f32>(0.333)),look.w);
    }
    pbr_input.material.base_color = vec4<f32>(look.xyz, 1.0);
    pbr_input.material.perceptual_roughness = look.w;
    pbr_input.material.metallic = surface_metallic(look);
    pbr_input.material.reflectance = vec3<f32>(0.18, 0.18, 0.18);
    pbr_input.world_normal = n;
    pbr_input.N = n;

    @if(WORLD_UNLIT) return pbr_input.material.base_color;
    let lit_color = world_light(pbr_input);
    // Let shaded pigments carry more of the cool sky. Scale the light
    // already received so covered passages and night scenes stay dark.
    let lum = vec3<f32>(0.2126, 0.7152, 0.0722);
    let value = dot(lit_color, lum);
    let exposure = value / max(dot(look.xyz, lum), 0.012);
    let shade = 1.0 - smoothstep(0.27, 0.94, exposure);
    let bounce = lit_color * vec3<f32>(0.14, 0.21, 0.29) + value * vec3<f32>(0.04, 0.075, 0.16);
    if (mapped) {
        let indigo = vec3<f32>(0.21,0.15,0.48)*value;
        let wash = lit_color*vec3<f32>(0.77,0.84,1.05) + indigo;
        return tone_mapping(vec4<f32>(mix(lit_color,wash,shade),1.0), view.color_grading);
    }
    return tone_mapping(vec4<f32>(lit_color + shade * bounce, 1.0), view.color_grading);
}
