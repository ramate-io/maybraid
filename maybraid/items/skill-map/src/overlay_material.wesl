//---------------------------------------------------------
// Skill-map overlay compositor: stained-glass warp of the map
// camera image so the world shows through coloured, refracted panes.
//---------------------------------------------------------
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct OverlayParams {
    amount: f32,
    warp: f32,
    glass: f32,
    lens_radius: f32,
    curl: f32,
    flash: f32,
    film: f32,
    braid_turns: f32,
    flare: f32,
    energy_phase: f32,
    _pad1: f32,
    _pad2: f32,
}

@group(1) @binding(0)
var map_texture: texture_2d<f32>;
@group(1) @binding(1)
var map_sampler: sampler;
@group(1) @binding(2)
var<uniform> params: OverlayParams;

// Compositor strengths. Previous values (warp 0.046, fringe 0.006, pane 0.55,
// came 0.82, sample 0.52, bias 0.20, came-alpha 0.25) veiling the world.
const OVERLAY_WARP_SCALE: f32 = 0.028;
const OVERLAY_FRINGE_SCALE: f32 = 0.0025;
const OVERLAY_PANE_MIX: f32 = 0.50;
const OVERLAY_CAME_MIX: f32 = 0.28;
// Keep paint / came / mark constants in sync with overlay.rs OVERLAY_*.
const OVERLAY_CAME_ALPHA: f32 = 0.084;
const OVERLAY_PAINT_FLOOR: f32 = 0.24;
const OVERLAY_PAINT_GAIN: f32 = 0.42;
const OVERLAY_PAINT_CHROMA: f32 = 2.6;
const OVERLAY_PAINT_LUMA: f32 = 0.45;
const OVERLAY_PAINT_RECOVER: f32 = 0.08;
const OVERLAY_PAINT_SATURATION: f32 = 1.45;
const OVERLAY_MARK_ALPHA_LO: f32 = 0.60;
const OVERLAY_MARK_ALPHA_HI: f32 = 0.90;
const OVERLAY_MARK_LENS_ALPHA_LO: f32 = 0.72;
const OVERLAY_MARK_LENS_ALPHA_HI: f32 = 0.92;
// Keep in sync with lens.rs. Amp is apa-kan TILE_BRAID_AMP / 22.
const BRAID_AMP_FRAC: f32 = 0.07272727;
const BRAID_STROKE_FRAC: f32 = 0.038;
const LENS_RING_THICKNESS_FRAC: f32 = 0.055;
const LENS_EDGE_FRAC: f32 = 0.012;
const BRAID_STRANDS: i32 = 3;
const TAU: f32 = 6.28318530718;

fn hash12(p: vec2<f32>) -> f32 {
    let p3 = fract(vec3<f32>(p.x, p.y, p.x) * vec3<f32>(0.1031, 0.1030, 0.0973));
    let d = p3 + vec3<f32>(dot(p3, p3.yzx + 33.33));
    return fract((d.x + d.y) * d.z);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f0 = fract(p);
    let f = f0 * f0 * f0 * (f0 * (f0 * 6.0 - 15.0) + 10.0);
    let a = hash12(i);
    let b = hash12(i + vec2<f32>(1.0, 0.0));
    let c = hash12(i + vec2<f32>(0.0, 1.0));
    let d = hash12(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

/// Irregular leaded-glass cells. Returns local coordinates and a came mask.
fn glass_cell(uv: vec2<f32>) -> vec3<f32> {
    let scale = vec2<f32>(7.0, 5.5);
    let p = uv * scale;
    let cell = floor(p);
    let f = fract(p);
    var min_d = 8.0;
    var min_d2 = 8.0;
    var local = vec2<f32>(0.0);
    var tint = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let n = cell + vec2<f32>(f32(x), f32(y));
            let jitter = vec2<f32>(hash12(n), hash12(n + 19.7));
            let site = vec2<f32>(f32(x), f32(y)) + jitter * 0.72;
            let delta = f - site;
            let dist = length(delta);
            if dist < min_d {
                min_d2 = min_d;
                min_d = dist;
                local = delta;
                tint = hash12(n + 3.1);
            } else if dist < min_d2 {
                min_d2 = dist;
            }
        }
    }
    let came = 1.0 - smoothstep(0.02, 0.07, min_d2 - min_d);
    return vec3<f32>(local.x, local.y, came);
}

fn unpremultiply(color: vec3<f32>, alpha: f32) -> vec3<f32> {
    return color / max(alpha, OVERLAY_PAINT_RECOVER);
}

fn paint_ink(pigment: vec3<f32>) -> f32 {
    let luma = dot(pigment, vec3<f32>(0.30, 0.59, 0.11));
    let chroma = length(pigment - vec3<f32>(luma));
    return saturate(chroma * OVERLAY_PAINT_CHROMA + luma * OVERLAY_PAINT_LUMA);
}

fn glass_tint(seed: f32) -> vec3<f32> {
    let ruby = vec3<f32>(0.62, 0.12, 0.16);
    let amber = vec3<f32>(0.78, 0.48, 0.12);
    let sapphire = vec3<f32>(0.16, 0.32, 0.72);
    let emerald = vec3<f32>(0.12, 0.48, 0.28);
    let violet = vec3<f32>(0.42, 0.16, 0.62);
    let t = fract(seed * 4.97);
    if t < 0.2 {
        return ruby;
    } else if t < 0.4 {
        return amber;
    } else if t < 0.6 {
        return sapphire;
    } else if t < 0.8 {
        return emerald;
    }
    return violet;
}

fn braid_strand_color(i: i32) -> vec3<f32> {
    if i == 0 {
        return vec3<f32>(0.31, 0.10, 0.70);
    } else if i == 1 {
        return vec3<f32>(0.95, 0.48, 0.08);
    }
    return vec3<f32>(0.05, 0.63, 0.62);
}

fn pixel_from_center(uv: vec2<f32>, size: vec2<f32>) -> vec2<f32> {
    return (uv - vec2<f32>(0.5, 0.5)) * max(size, vec2<f32>(1.0, 1.0));
}

fn lens_radius_px(size: vec2<f32>) -> f32 {
    return params.lens_radius * min(max(size.x, 1.0), max(size.y, 1.0));
}

fn lens_mask(uv: vec2<f32>, size: vec2<f32>) -> f32 {
    let r = length(pixel_from_center(uv, size));
    let radius = lens_radius_px(size);
    let edge = max(radius * LENS_EDGE_FRAC, 1e-4);
    return 1.0 - smoothstep(radius - edge, radius, r);
}

fn sphere_ring(uv: vec2<f32>, size: vec2<f32>, amount: f32) -> vec4<f32> {
    let p = pixel_from_center(uv, size);
    let r = length(p);
    let radius = lens_radius_px(size);
    let thick = max(radius * LENS_RING_THICKNESS_FRAC, 1.0);
    let d = abs(r - radius);
    let band = 1.0 - smoothstep(thick * 0.35, thick, d);
    let x = clamp((r - radius) / thick, -1.0, 1.0);
    let nz = sqrt(max(0.0, 1.0 - x * x));
    let nxy = p / max(r, 1e-4) * x;
    let light = saturate(dot(vec3<f32>(nxy.x, nxy.y, nz), normalize(vec3<f32>(-0.35, 0.70, 0.55))));
    let spec = pow(light, 24.0);
    let col = mix(vec3<f32>(0.022, 0.028, 0.055), vec3<f32>(0.08, 0.24, 0.30), light * 0.70)
        + vec3<f32>(0.23, 0.45, 0.48) * spec * 0.45;
    let plait = pow(saturate(params.curl), 1.6);
    return vec4<f32>(col, band * amount * 0.87 * plait);
}

fn wrap_pi(a: f32) -> f32 {
    return atan2(sin(a), cos(a));
}

/// 12 o'clock in overlay pixel space (Y grows down).
fn braid_break() -> f32 {
    return -1.57079632679;
}

fn braid_strand_radial(
    theta: f32,
    i: i32,
    radius: f32,
    amp: f32,
    braid_radius: f32,
    size: vec2<f32>,
    stroke: f32,
) -> f32 {
    let offset = 6.28318530718 * f32(i) / f32(BRAID_STRANDS);
    let phase = params.braid_turns * theta + offset;
    let woven = amp * sin(phase);
    let loosen = 1.0 - saturate(params.curl);
    let from_break = abs(wrap_pi(theta - braid_break()));
    let peel_width = loosen * 3.14159265359 + 1e-4;
    let peel = pow(saturate(1.0 - from_break / peel_width), 1.35) * loosen;
    let recurl = params.flare < 0.85;
    let unplait = peel * select(1.0, 0.22, recurl);
    let idle_r = braid_radius + woven;
    if unplait <= 0.01 {
        return idle_r;
    }
    let ring_thick = max(radius * LENS_RING_THICKNESS_FRAC, 1.0);
    let inner = radius + ring_thick * 0.40;
    let half = min(size.x, size.y) * 0.5;
    let outer = max(half - stroke - 2.0, inner + stroke);
    let span = max(outer - inner, 1.0);
    let mean = 0.10 + f32(i) * 0.40;
    let spiral = peel * (0.50 * (1.0 - saturate(from_break / 1.15)));
    let hook = peel * 0.28 * sin(from_break * 2.15 + f32(i) * 2.094 + 0.35);
    let t = clamp(mean + spiral + hook, 0.08, 0.96);
    let loose_r = inner + span * t;
    let park_amt = saturate(unplait / 0.35);
    return mix(idle_r, loose_r, park_amt);
}

// The central view stays clear. Fine offshoots live just outside the weave
// and flicker in short, tapered spans using a periodic angular coordinate.
fn filament_wisp(theta: f32, across: f32, i: i32, time: f32) -> f32 {
    let lane = fract(theta / TAU + 0.5) * 48.0;
    let seed = hash12(vec2<f32>(floor(lane), f32(i)));
    let sweep = fract(lane);
    let tip = sin(sweep * 3.14159265);
    let flutter = sin(time * 3.0 + seed * TAU);
    let path = 0.87 + (0.85 + seed) * tip + 0.13 * sin(sweep * TAU * 2.0 + seed * TAU);
    let thin = 1.0 - smoothstep(0.035, 0.16, abs(across - path));
    return thin * tip * smoothstep(0.64, 0.88, seed) * smoothstep(-0.15, 0.85, flutter);
}

fn braid_color(uv: vec2<f32>, size: vec2<f32>, amount: f32) -> vec4<f32> {
    if amount <= 0.0 {
        return vec4<f32>(0.0);
    }
    let p = pixel_from_center(uv, size);
    let r = length(p);
    let radius = lens_radius_px(size);
    let ring_thick = max(radius * LENS_RING_THICKNESS_FRAC, 1.0);
    let amp = radius * BRAID_AMP_FRAC;
    let loosen = 1.0 - saturate(params.curl);
    let stroke = max(radius * BRAID_STROKE_FRAC, 1.0) * (1.0 + 0.22 * loosen);
    let braid_radius = radius + ring_thick * 0.65;
    let closed_outer = braid_radius + amp + 3.0 * stroke;
    let loose_outer = min(size.x, size.y) * 0.5 + 2.0 * stroke;
    if r < max(1e-4, braid_radius - amp - stroke) || r > select(closed_outer, max(closed_outer, loose_outer), loosen > 0.01) {
        return vec4<f32>(0.0);
    }
    let theta = atan2(p.y, p.x);
    let time = params.energy_phase * TAU;
    let outside = smoothstep(radius, radius + max(1.0, radius * LENS_EDGE_FRAC), r);
    let from_break = abs(wrap_pi(theta - braid_break()));
    let taper = 1.0 - 0.54 * loosen * (1.0 - smoothstep(0.0, 0.58, from_break));
    var alphas = array<f32, 3>(0.0, 0.0, 0.0);
    var colors = array<vec3<f32>, 3>(vec3<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0));
    var depths = array<f32, 3>(-2.0, -2.0, -2.0);
    var aura_rgb = vec3<f32>(0.0);
    var aura_alpha = 0.0;
    for (var i = 0; i < BRAID_STRANDS; i++) {
        let offset = TAU * f32(i) / f32(BRAID_STRANDS);
        let phase = params.braid_turns * theta + offset;
        let radial = braid_strand_radial(theta, i, radius, amp, braid_radius, size, stroke);
        // Taper the exposed loose bends without clipping the far arc. Near the
        // break the narrow core and offshoots still show where the tips are.
        let across = (r - radial) / (stroke * taper);
        let dist = abs(across);
        let base = braid_strand_color(i);
        let current = 0.5 + 0.5 * cos(3.0 * theta - time * 2.0 + offset);
        let pulse = current * current * current;
        if outside > 0.0 && dist < 3.0 {
            let halo = (1.0 - smoothstep(0.49, 2.48, dist)) * (0.08 + 0.20 * pulse);
            let wisps = filament_wisp(theta, across, i, time) * (0.46 + 0.26 * loosen);
            let glow = (halo + wisps) * amount * outside;
            aura_rgb += mix(base, vec3<f32>(0.67, 1.0, 0.89), pulse * 0.34) * glow;
            aura_alpha += glow;
        }
        let body = 1.0 - smoothstep(0.66, 1.0, dist);
        if body > 0.0 {
            let depth = cos(phase);
            let cut = 0.54 + 0.46 * (1.0 - smoothstep(0.20, 0.96, dist));
            let bend = 0.23 * sin(theta * 71.0 - time * 5.0 + offset);
            let filament = 1.0 - smoothstep(0.05, 0.23, abs(across - bend));
            let glint = filament * (0.18 + 0.67 * pulse) * (0.77 + 0.23 * depth);
            let essence = mix(base, vec3<f32>(0.86, 0.99, 0.92), glint);
            let flash_add = (base * 1.20 + vec3<f32>(1.0, 0.95, 0.78)) * params.flash * 0.90;
            alphas[i] = body * amount;
            colors[i] = essence * cut + flash_add;
            depths[i] = depth;
        }
    }
    // Back-to-front so each strand's over/under (cos phase) actually stacks.
    for (var a = 0; a < 2; a++) {
        for (var b = 0; b < 2 - a; b++) {
            if depths[b] > depths[b + 1] {
                let da = depths[b];
                depths[b] = depths[b + 1];
                depths[b + 1] = da;
                let aa = alphas[b];
                alphas[b] = alphas[b + 1];
                alphas[b + 1] = aa;
                let ca = colors[b];
                colors[b] = colors[b + 1];
                colors[b + 1] = ca;
            }
        }
    }
    var out_rgb = aura_rgb / max(aura_alpha, 1.0);
    var out_a = saturate(aura_alpha);
    for (var i = 0; i < BRAID_STRANDS; i++) {
        let src_a = alphas[i];
        if src_a > 0.0 {
            out_rgb = mix(out_rgb, colors[i], src_a);
            if i > 0 {
                // Loose paths can overlap when their depth is nearly tied.
                // Blend the two stack orders across the tie to soften the swap.
                let previous = i - 1;
                let tie = (1.0 - smoothstep(0.0, 0.32, depths[i] - depths[previous]))
                    * smoothstep(0.0, 0.20, loosen);
                out_rgb += (colors[previous] - colors[i]) * (0.5 * tie * src_a * alphas[previous]);
            }
            out_a = src_a + out_a * (1.0 - src_a);
        }
    }
    return vec4<f32>(out_rgb / max(out_a, 1e-4), out_a);
}

fn mark_keep_at(uv: vec2<f32>) -> f32 {
    let s = textureSample(map_texture, map_sampler, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)));
    // Stricter than field `keep`: land veil (~0.21) must not fill the world window.
    return smoothstep(OVERLAY_MARK_LENS_ALPHA_LO, OVERLAY_MARK_LENS_ALPHA_HI, s.a);
}

fn film_sheen(uv: vec2<f32>, size: vec2<f32>, amount: f32) -> vec4<f32> {
    if params.film <= 0.0 {
        return vec4<f32>(0.0);
    }
    let lens = lens_mask(uv, size);
    let p = pixel_from_center(uv, size);
    let radius = max(lens_radius_px(size), 1.0);
    let sweep = -0.82 + 1.64 * (1.0 - params.film);
    let nx = p.x / radius;
    let band = exp(-pow((nx - sweep) * 3.4, 2.0));
    let weight = (0.22 + 0.95 * band) * params.film * amount * lens;
    return vec4<f32>(vec3<f32>(1.0, 0.95, 0.78) * weight, weight * 0.55);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let amount = saturate(params.amount);
    let size = in.size;
    let lens = lens_mask(in.uv, size);
    let cell = glass_cell(in.uv);
    let came = cell.z;
    let local = cell.xy;
    let seed = hash12(floor(in.uv * vec2<f32>(7.0, 5.5)));
    let n = value_noise(in.uv * 18.0 + local * 3.0);
    let normal = normalize(vec2<f32>(local.x, local.y) + vec2<f32>(n - 0.5, 0.5 - n) * 0.35);
    let warp = normal * (OVERLAY_WARP_SCALE * params.warp * amount * (1.0 - lens));
    let uv = clamp(in.uv + warp, vec2<f32>(0.0), vec2<f32>(1.0));
    let fringe = OVERLAY_FRINGE_SCALE * amount * params.warp * (1.0 - lens);
    let sample = textureSample(map_texture, map_sampler, uv);
    let r = textureSample(map_texture, map_sampler, uv + vec2<f32>(fringe, 0.0)).r;
    let g = sample.g;
    let b = textureSample(map_texture, map_sampler, uv - vec2<f32>(fringe, 0.0)).b;
    var color = mix(sample.xyz, vec3<f32>(r, g, b), amount * (1.0 - lens));
    let pigment = unpremultiply(color, sample.a);
    let luma = dot(pigment, vec3<f32>(0.30, 0.59, 0.11));
    color = mix(vec3<f32>(luma), pigment, OVERLAY_PAINT_SATURATION);
    let pane = glass_tint(seed);
    let glass_amt = amount * params.glass * (1.0 - lens);
    color = mix(color, mix(color, pane, OVERLAY_PANE_MIX), glass_amt);
    color = mix(color, vec3<f32>(0.06, 0.04, 0.05), came * glass_amt * OVERLAY_CAME_MIX);
    let lead = 0.22 + 0.18 * n;
    let paint = OVERLAY_PAINT_FLOOR
        + paint_ink(pigment) * OVERLAY_PAINT_GAIN
        + came * lead * OVERLAY_CAME_ALPHA;
    let keep = smoothstep(OVERLAY_MARK_ALPHA_LO, OVERLAY_MARK_ALPHA_HI, sample.a);
    let treated = mix(paint, sample.a, keep);
    let field = mix(sample.a, treated, amount * (1.0 - lens));
    // Interior is a hole: the 3D world shows through. Land stays outside.
    var alpha = field * (1.0 - lens);
    // Drop map RGB in the hole so film sheen composites over the world, not the RT.
    color = mix(color, vec3<f32>(0.0, 0.0, 0.0), lens);
    let film = film_sheen(in.uv, size, amount);
    color = min(color + film.xyz, vec3<f32>(1.0, 1.0, 1.0));
    alpha = max(alpha, film.a);
    // Feed arrows / hit line / other high-alpha marks ride on top of the window.
    let mark_uv = in.uv;
    let mark_sample = textureSample(map_texture, map_sampler, mark_uv);
    let mk = mark_keep_at(mark_uv);
    let px = vec2<f32>(2.4, 2.4) / max(size, vec2<f32>(1.0, 1.0));
    let dilated = max(
        mk,
        max(
            max(mark_keep_at(mark_uv + vec2<f32>(px.x, 0.0)), mark_keep_at(mark_uv - vec2<f32>(px.x, 0.0))),
            max(mark_keep_at(mark_uv + vec2<f32>(0.0, px.y)), mark_keep_at(mark_uv - vec2<f32>(0.0, px.y))),
        ),
    );
    let outline_amt = saturate(dilated - mk) * amount * lens;
    let mark_amt = mk * amount * lens;
    color = mix(color, vec3<f32>(0.05, 0.04, 0.07), outline_amt);
    alpha = max(alpha, outline_amt * 0.92);
    color = mix(color, unpremultiply(mark_sample.xyz, mark_sample.a), mark_amt);
    alpha = max(alpha, mark_amt * mark_sample.a);
    let ring = sphere_ring(in.uv, size, amount);
    color = mix(color, ring.xyz, ring.a);
    alpha = max(alpha, ring.a);
    let braid = braid_color(in.uv, size, amount);
    color = mix(color, braid.xyz, braid.a);
    alpha = max(alpha, braid.a);
    return vec4<f32>(color, alpha);
}
