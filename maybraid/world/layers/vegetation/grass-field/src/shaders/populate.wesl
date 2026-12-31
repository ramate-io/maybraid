//! One invocation owns one persistent candidate address. Inactive slots are
//! explicitly overwritten so a retiring stand cannot leak into a new lease.
import terrain_shaders::ground_cover::{ground_pigment, exposed_stone};
import vegetation_grass_field::shaders::stand::{POPULATION_BIAS, HABITAT_MARK};
import vegetation_shaders::wesl::ecology::{candidate_uv, habitat_index};
import vegetation_shaders::wesl::hash::{hash_u32, hash_u32_to_unit, plant_id, density_rank, value_noise_2};
import vegetation_shaders::wesl::layout::BladeDescriptor;

struct PopulationTile {
    origin: vec2<f32>,
    side: f32,
    seed: u32,
    first: u32,
    flags: u32,
    coverage: f32,
    habitats: array<u32,9>,
    climate: vec4<u32>,
    wet: array<u32,35>,
    heights: array<f32>,
}

struct Recipe {
    growth: vec4<f32>, // height, width, occupancy, spread
    shape: vec4<f32>, // bend, encoded form, stiffness, height jitter
    tint: vec4<f32>,
}

@group(0) @binding(0) var<storage, read> tile: PopulationTile;
@group(0) @binding(1) var<storage, read_write> blades: array<BladeDescriptor>;
@group(0) @binding(2) var<storage, read> recipes: array<Recipe>;

fn flooded(i: u32) -> f32 {
    return f32((tile.wet[i >> 5u] >> (i & 31u)) & 1u);
}

// Interpolate within the same 3.125 m quad as the planting height.
fn water_weight(uv: vec2<f32>) -> f32 {
    let q = uv * 32.0;
    let i = u32(q.x) + 33u * u32(q.y);
    let f = fract(q);
    return mix(mix(flooded(i), flooded(i+1u), f.x),
               mix(flooded(i+33u), flooded(i+34u), f.x), f.y);
}

// Bilinear height and analytic gradient of the very same surface. A missing
// corner marks a hole. No blades span cliffs or gaps in the terrain.
fn ground_sample(uv: vec2<f32>) -> vec4<f32> {
    let q = uv * 32.0;
    let base = vec2<u32>(floor(q));
    let i = base.x + 33u * base.y;
    let h = vec4<f32>(tile.heights[i], tile.heights[i+1u], tile.heights[i+33u], tile.heights[i+34u]);
    if (any(h < vec4<f32>(-1e19))) { return vec4<f32>(0.0); }
    let f = fract(q);
    let a = mix(h.xz, h.yw, f.x);
    let dx = mix(h.y-h.x, h.w-h.z, f.y);
    return vec4<f32>(normalize(vec3<f32>(-dx, tile.side / 32.0, a.x-a.y)), mix(a.x,a.y,f.y));
}

// Resolve the habitat wash only when a patch enters residency. Vary
// pigment in connected drifts while retaining the nine producers' votes.
fn stand_pigment(uv: vec2<f32>, p: vec2<f32>, tint: vec3<f32>, habitat: u32, layer: u32) -> vec3<f32> {
    let a = mix(unpack4x8unorm(tile.climate.x), unpack4x8unorm(tile.climate.y), uv.x);
    let b = mix(unpack4x8unorm(tile.climate.z), unpack4x8unorm(tile.climate.w), uv.x);
    let climate = mix(a,b,uv.y);
    let pigment = ground_pigment(p,climate);
    let strength = saturate(dot(climate,vec4<f32>(1.0)));
    let base = mix(tint,pigment.wash,strength * select(0.68,0.92,habitat==1u));
    if (habitat==5u) {return mix(pigment.rose,base,select(0.09,0.38,layer==1u));}
    return base;
}

fn sample_candidate(i: u32, id: u32) -> vec2<f32> {
    // Keep one support per cell, but use nearly the full area so the
    // upright clumps do not form rows when seen across a hillside.
    if (i < 1600u) { return candidate_uv(i, vec2<u32>(40u), id, 0.94); }
    if (i < 2176u) { return candidate_uv(i - 1600u, vec2<u32>(24u), id, 0.94); }
    return candidate_uv(i - 2176u, vec2<u32>(16u, 8u), id, 1.0);
}

@compute @workgroup_size(64)
fn populate(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if (i >= 2304u) { return; }
    let dst = tile.first + i;
    blades[dst].height_m = 0.0;
    let key = hash_u32(bitcast<u32>(tile.origin.x)) ^ bitcast<u32>(tile.origin.y);
    let id = plant_id(tile.seed ^ hash_u32(key), i);
    let uv = sample_candidate(i, id);
    let world = tile.origin + uv * tile.side;
    let layer = select(select(0u, 1u, i >= 1600u), 2u, i >= 2176u);
    let phase = vec2<f32>(hash_u32_to_unit(tile.seed), hash_u32_to_unit(tile.seed ^ 0xb347851bu)) * 317.0;
    let p = world + phase;
    var habitat = tile.habitats[4];
    if ((tile.flags & 1u) == 0u) {
        habitat = tile.habitats[habitat_index(uv, p, id)];
    }
    if ((tile.flags & 4u) != 0u) {
        let water = water_weight(uv);
        if (water >= 0.5) { return; }
        // Break the reed margin into irregular runs on the dry lip.
        if (water > 0.025 && value_noise_2(p / 12.0) > 0.34) { habitat = 3u; }
    }
    if (habitat == 0u) { return; }
    let recipe = recipes[3u * habitat + layer];
    let contour = vec2<f32>(dot(p,vec2<f32>(0.86,0.51)),dot(p,vec2<f32>(-0.51,0.86)));
    let vigor = 0.72 * value_noise_2(contour / 10.5) + 0.28 * value_noise_2(p / 3.2);
    let growth = recipe.growth;
    // At full coverage a dense layer occupies every suitable cell. Vigor
    // modulates height and pigment instead of punching holes in both layers.
    let bed = layer != 2u && recipe.shape.y >= 0.0;
    let continuous = growth.z == 1.0;
    let occupancy = tile.coverage * select(growth.z * (0.64 + 0.72 * vigor), 1.0, continuous);
    if (occupancy < 1.0 && hash_u32_to_unit(id ^ 0xd2ab56c5u) >= occupancy) { return; }
    let ground = ground_sample(uv);
    if (ground.y < 0.68) { return; }
    // Leave occasional tufts in the seams and keep reeds at the waterline.
    if (habitat != 3u && hash_u32_to_unit(id ^ 0xb45f31d7u) < 0.87 * exposed_stone(world, ground.y)) {
        return;
    }
    let yaw = 6.2831853 * hash_u32_to_unit(id ^ 0x165667b1u);
    let tangent = vec3<f32>(cos(yaw), 0.0, sin(yaw));
    let facing = normalize(tangent - ground.xyz * dot(ground.xyz, tangent));
    let jitter = 2.0 * hash_u32_to_unit(id ^ 0x27d4eb2du) - 1.0;
    // The same low-frequency color field raises intermittent swathes of
    // meadow and dry seed heads. Keep the floor layer and the lanes fixed.
    let prairie = layer == 0u && (habitat == 1u || habitat == 2u || habitat == 5u);
    let rise = select(0.0, smoothstep(0.51, 0.82, vigor), prairie);
    let height = growth.x * (0.82 + 0.36 * vigor + 0.64 * rise) * (1.0 + jitter * recipe.shape.w);
    let width = growth.y * select(1.0, 1.42, height < 1.05) * (0.85 + 0.30 * hash_u32_to_unit(id ^ 0xa0761d65u));
    // Keep short beds upright without inflating the projected size used
    // for selection. Reeds and tall spears retain their authored arch.
    let posture = select(1.0, 0.76, bed && growth.x < 1.0);
    let bend = recipe.shape.x * posture * (0.60 + 0.80 * hash_u32_to_unit(id ^ 0x3c6ef372u));
    let radius = growth.w * ground.y * ground.y;
    let tip = stand_pigment(uv,world,recipe.tint.xyz,habitat,layer) * mix(vec3<f32>(0.84,0.85,0.93),vec3<f32>(1.24,1.07,0.81),vigor);
    // The encoded stiffness flag requests per-site LOD on retained spans.
    // Ferns and accents use the small 8/4/2 lane budget.
    // Keep a uniform rank for rounding bed lane counts. Give isolated
    // accents and tall specimens preference when thinning whole sites.
    let rank = density_rank(id) * select(1.0, 0.52, !bed && (layer == 2u || height > 2.5));
    var blade = BladeDescriptor(
        vec3<f32>(world.x,ground.w - 0.025,world.y),height,ground.xyz,width,facing,id,
        vec4<f32>(select(bend,-bend,bed), recipe.shape.y, POPULATION_BIAS + recipe.shape.z, rank),
        vec4<f32>(tip, -radius)
    );
    if ((tile.flags & 2u) != 0u) {
        // One square per accepted site. Colors follow the GrassHabitat order.
        let hues = array<vec3<f32>,9>(
            vec3<f32>(0.0), vec3<f32>(0.56,0.78,0.16), vec3<f32>(0.83,0.44,0.11),
            vec3<f32>(0.04,0.63,0.88), vec3<f32>(0.91,0.96,0.01), vec3<f32>(0.98,0.07,0.31),
            vec3<f32>(0.02,0.43,0.22), vec3<f32>(0.98,0.67,0.09), vec3<f32>(0.46,0.24,0.09)
        );
        blade.height_m = 1.3;
        blade.width_m = 0.54;
        blade.shape = vec4<f32>(0.95, 0.7, HABITAT_MARK, 0.0);
        blade.palette = vec4<f32>(hues[habitat], 0.0);
    }
    blades[dst] = blade;
}
