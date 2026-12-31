//! Constructive ground cover. One immutable site produces bounded GPU parts.
import vegetation_grass_field::shaders::stand::{POPULATION_BIAS};
import vegetation_shaders::wesl::layout::BladeDescriptor;
import vegetation_shaders::wesl::hash::{hash_u32, hash_u32_to_unit};
import vegetation_shaders::wesl::curve::{blade_rest_sample, blade_width_at, ribbon_vertex, ribbon_normal};

// Matches GrassForm::pack. The fractional profile stays independent of
// the construction recipe, including when a distant card replaces it.
const MEADOW: u32 = 0u;
const SPEAR: u32 = 1u;
const REED: u32 = 2u;
const FLOWERS: u32 = 3u;
const FERN: u32 = 4u;

struct CoverPlant {
    blade: BladeDescriptor,
    kind: u32,
    part: u32,
}
struct CoverSurface {
    position: vec3<f32>,
    normal: vec3<f32>,
    weight: f32,
    accent: f32,
}

fn cover_kind(taper: f32) -> u32 {
    if (taper < 0.0) { return FERN; }
    return u32(floor(taper * 0.25));
}

// Project a shifted low-discrepancy sequence into overlapping, randomly
// oriented footprints. Even short prefixes reach across the bed. The map
// keeps every root within spread and multipart stems share a single root.
fn bed_offset(group: u32, seed: u32, spread: f32) -> vec2<f32> {
    let shift = vec2<f32>(f32(seed & 65535u), f32(seed >> 16u)) / 65536.0;
    let q = fract(shift + f32(group) * vec2<f32>(0.754877666, 0.569840296)) * 2.0 - 1.0;
    return spread * q * sqrt(1.0 - 0.5 * q.yx * q.yx);
}

fn cover_plant(source: BladeDescriptor, lane: u32, tuft: bool, lod: u32) -> CoverPlant {
    var blade = source;
    // Decode the population flag before evaluating the wind response.
    if (blade.shape.z >= POPULATION_BIAS) { blade.shape.z -= POPULATION_BIAS; }
    let form = cover_kind(source.shape.y);
    let bed = source.shape.z >= POPULATION_BIAS && source.shape.x < 0.0;
    // Keep the four card lanes independent at every distance. Otherwise
    // the last few mid ribbons all land on one stalk as the bed thins.
    let first_stem = select(0u, 4u, bed);
    var kind = form;
    var part = 0u;
    var group = lane;
    // Cards have only endpoints. Collapse multipart plants to independent
    // full-height ribbons so tapered lobes cannot vanish or overlap exactly.
    if (lod == 2u) {
        kind = MEADOW;
    }
    // Alternate a stalk + two leaves + plume with a fan of four basal blades.
    if (kind == REED) {
        if (lane % 8u >= first_stem && lane % 8u < first_stem + 4u) {
            group = lane - lane % 4u;
            part = lane % 4u;
        } else {
            kind = MEADOW;
            blade.width_m *= 2.0;
            blade.height_m *= 0.96;
        }
    }
    // One flowering stalk/head pair per sixteen meadow lanes.
    if (kind == FLOWERS && lane % 16u >= first_stem && lane % 16u < first_stem + 2u) {
        group = lane - lane % 2u;
        part = 4u + lane % 2u;
    }
    if (tuft) {
        let id = hash_u32(source.plant_id ^ (group * 0x9e3779b9u));
        let angle = f32(group) * 2.39996323 + hash_u32_to_unit(source.plant_id) * 6.2831853;
        let tangent = normalize(source.facing);
        let across = normalize(cross(source.normal, tangent));
        let facing = tangent * cos(angle) + across * sin(angle);
        if (bed) {
            let offset = bed_offset(group, source.plant_id, -source.palette.w);
            blade.root += tangent * offset.x + across * offset.y;
            blade.width_m *= 1.18;
        } else {
            let radius = -source.palette.w * sqrt(hash_u32_to_unit(id ^ 0x27d4eb2du));
            blade.root += facing * radius;
            if (source.shape.x < 0.0) {
                let edge = smoothstep(0.20, 1.0, radius / -source.palette.w);
                let tall = kind == SPEAR || form == REED;
                blade.height_m *= 1.0 - select(0.36, 0.16, tall) * edge;
                blade.width_m *= 1.22 - 0.27 * edge;
                blade.palette = vec4<f32>(blade.palette.xyz * mix(vec3<f32>(1.14,1.02,0.86), vec3<f32>(0.83,0.93,1.12), edge), blade.palette.w);
            }
        }
        blade.facing = facing;
        // Keep the canopy high in the surviving prefix. Shorter blades
        // remain interleaved in the dense foreground.
        let floor_height = select(0.65, select(0.76, 0.88, lane < 4u), bed);
        blade.height_m *= mix(floor_height, 1.0, hash_u32_to_unit(id ^ 0xa0761d65u));
        blade.width_m *= 0.8 + 0.4 * hash_u32_to_unit(id ^ 0x165667b1u);
        blade.shape.x = abs(source.shape.x) * (0.7 + 0.6 * hash_u32_to_unit(id ^ 0x3c6ef372u));
        blade.plant_id = id;
        blade.palette = vec4<f32>(blade.palette.xyz * (0.87 + 0.26 * hash_u32_to_unit(id ^ 0x85ebca6bu)), blade.palette.w);
    }
    if (kind == SPEAR) { blade.shape.x = min(blade.shape.x * 0.63, 0.88); }
    if (kind == MEADOW && form == REED) {
        blade.shape.x = 0.38 + 0.22 * hash_u32_to_unit(blade.plant_id);
    }
    if (kind == REED || part >= 4u) { blade.shape.x = 0.08; }
    return CoverPlant(blade, kind, part);
}

fn cover_ribbon(plant: CoverPlant, t: f32, side: f32, lod: u32) -> CoverSurface {
    let blade = plant.blade;
    let taper = abs(blade.shape.y) - floor(abs(blade.shape.y) * 0.25) * 4.0;
    // A straight card has no intermediate vertices to carry the crest of
    // an arch. Limit droop there, and span the blade plane even at t=0,
    // where the vertical tangent alone cannot determine its orientation.
    let bend = select(blade.shape.x, min(blade.shape.x, 0.42), lod == 2u);
    var rest = blade_rest_sample(blade.root, blade.normal, blade.facing, blade.height_m, bend, t);
    rest.frame.across = normalize(cross(blade.normal, blade.facing));
    rest.frame.facing = cross(rest.frame.across, rest.tangent);
    var width = blade_width_at(blade.width_m, taper, t);
    let widen = select(select(1.0, 2.35, lod == 1u), 5.8, lod == 2u);
    width *= widen;
    if (plant.kind == SPEAR) {
        // Spear leaves widen above the sheath then taper to a long point.
        width = blade.width_m * pow(max(sin(t * 3.14159265), 0.0), 0.7) * min(widen, 1.8);
    }
    if (plant.kind == FERN) { width *= smoothstep(0.0, 0.22, t) * min(widen, 1.75) / widen; }
    return CoverSurface(ribbon_vertex(rest, side, width * 0.5), ribbon_normal(rest, side), t, 0.0);
}

fn cover_reed(plant: CoverPlant, t: f32, side: f32, lod: u32) -> CoverSurface {
    let b = plant.blade;
    if (plant.part == 1u || plant.part == 2u) {
        let anchor_t = select(0.34, 0.57, plant.part == 2u);
        let anchor = blade_rest_sample(b.root, b.normal, b.facing, b.height_m, b.shape.x, anchor_t);
        let facing = b.facing * select(1.0, -1.0, plant.part == 2u);
        let leaf = blade_rest_sample(anchor.position, b.normal, facing, b.height_m * 0.34, 1.1, t);
        let width = b.width_m * 2.4 * pow(max(sin(t * 3.14159265), 0.0), 0.7);
        return CoverSurface(ribbon_vertex(leaf, side, width * 0.5), ribbon_normal(leaf, side), anchor_t + t * 0.30, 0.0);
    }
    if (plant.part == 3u) {
        let along = 0.76 + t * 0.24;
        let stalk = blade_rest_sample(b.root, b.normal, b.facing, b.height_m, b.shape.x, along);
        let ribs = select(1.0, 0.86 + 0.14 * cos(t * 31.4159), lod == 0u);
        let width = min(b.width_m * 1.25, b.height_m * 0.064) * pow(max(sin(t * 3.14159265), 0.0), 0.6) * ribs;
        return CoverSurface(ribbon_vertex(stalk, side, width * 0.5), ribbon_normal(stalk, side), along, 1.0);
    }
    let stalk = blade_rest_sample(b.root, b.normal, b.facing, b.height_m, b.shape.x, t);
    return CoverSurface(ribbon_vertex(stalk, side, b.width_m * 0.20), ribbon_normal(stalk, side), t, 0.0);
}

fn cover_flower(plant: CoverPlant, t: f32, side: f32) -> CoverSurface {
    let b = plant.blade;
    if (plant.part == 4u) {
        let stalk = blade_rest_sample(b.root, b.normal, b.facing, b.height_m, b.shape.x, t * 0.86);
        return CoverSurface(ribbon_vertex(stalk, side, b.width_m * 0.10), ribbon_normal(stalk, side), t * 0.86, 0.0);
    }
    let tip = blade_rest_sample(b.root, b.normal, b.facing, b.height_m, b.shape.x, 0.86);
    let across = normalize(cross(b.normal, b.facing));
    let x = t * 2.0 - 1.0;
    let radius = min(b.width_m * 0.92, b.height_m * 0.12);
    let edge = sqrt(max(1.0 - x * x, 0.0));
    let fold = 0.40 * x * x + 0.16 * side * edge;
    let point = tip.position + radius * (b.facing * x + across * side * edge + b.normal * fold);
    return CoverSurface(point, b.normal, 0.86, 2.0);
}

fn cover_surface(plant: CoverPlant, t: f32, side: f32, lod: u32) -> CoverSurface {
    if (plant.kind == REED) { return cover_reed(plant, t, side, lod); }
    if (plant.kind == FLOWERS && plant.part >= 4u && lod < 2u) { return cover_flower(plant, t, side); }
    return cover_ribbon(plant, t, side, lod);
}

fn cover_color(base: vec3<f32>, accent: f32, id: u32, t: f32) -> vec3<f32> {
    if (accent > 1.5) {
        let petals = mix(vec3<f32>(1.0,0.60,0.51), vec3<f32>(1.0,0.94,0.58), hash_u32_to_unit(id));
        return mix(vec3<f32>(0.40,0.24,0.07), petals, smoothstep(0.04,0.20,abs(t-0.5)));
    }
    if (accent > 0.5) { return mix(vec3<f32>(0.34,0.23,0.14),vec3<f32>(0.72,0.59,0.37),t); }
    return base;
}
