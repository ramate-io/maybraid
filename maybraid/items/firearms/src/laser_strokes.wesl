// Vertex-only brush profiles. Units are multiples of the authored beam radius.
// x: offset, y: half width, z: opacity, w: amount of accent pigment.
fn hash(n: f32) -> f32 {
    let p = fract(n * 0.1031);
    let q = p * (p + 33.33);
    return fract(q * (q + q));
}

fn stroke(family: u32, lane: f32, turns: f32, clock: f32, seed: f32, index: f32) -> vec4<f32> {
    let tau = 6.2831853;
    let phase = (turns - clock) * tau + seed;
    let drift = sin(phase * 0.42 + seed + clock);
    let side = select(1.0, -1.0, lane == 2.0);
    if family == 0u {
        let flash = max(0.0, sin(phase + 1.7 * lane));
        return vec4<f32>(side * (1.4 + 0.85 * drift), 0.27 * flash, 0.94, flash);
    }
    if family == 1u {
        let wave = phase + 2.0944 * lane + drift * 0.8;
        let curl = cos(wave);
        let spread = 3.7 + 1.8 * sin(phase * 0.53 + clock * 2.0);
        return vec4<f32>(spread * sin(wave), 0.77 + 0.50 * curl, 0.78 + 0.2 * curl,
                         0.5 - 0.46 * curl);
    }
    if family == 2u {
        // A torn, asymmetric flame. The tongue curls back as the root pinches off.
        let f = fract(turns - clock * 0.78 + lane * 0.34 + seed + drift * 0.09);
        let tooth = 0.9 + 0.10 * sin(phase * 4.0 + lane);
        let lift = (1.0 - f) * (1.0 - f);
        let reach = (4.0 + 1.5 * lane + drift * 1.7) * lift;
        let curl = sin(9.3 * f + lane * 0.4) * (1.0 - f) * 1.6;
        let width = smoothstep(0.0, 0.55, f) * (1.0 - f) * tooth;
        let fade = smoothstep(0.0, 0.15, f) * (1.0 - smoothstep(0.75, 1.0, f));
        return vec4<f32>(side * (reach - curl), 5.6 * width, fade, 0.14 + f * f);
    }
    if family == 3u {
        // The coarse and fine angular paths share junctions. Branch tips vanish
        // before the next strike chooses a different set of forks.
        let beat = floor(clock * 3.0) + seed;
        let knot = min(turns * 18.0, index);
        let key = floor(knot) + beat * 137.0;
        let jag = mix(hash(key), hash(key + 1.0), fract(knot)) - 0.5;
        let bolt = 3.0 * sin(phase + jag) + jag * 4.5;
        if lane == 1.0 { return vec4<f32>(bolt, 0.56 + 0.32 * jag, 1.0, 0.88); }
        let cell = knot / 14.0 + lane * 0.43;
        let t = fract(cell);
        let dir = hash(floor(cell) + beat + lane * 7.0) - 0.5;
        let fork = bolt + dir * 15.0 * t + jag * 2.0 * t;
        return vec4<f32>(fork, 0.52 * (1.0 - t), 1.0 - t * t, 0.34);
    }
    if family == 5u {
        // Paired gold outlines travel slowly. A folded third strip inscribes
        // smaller lozenges and jewel-like points inside each open diamond.
        let motif = turns - 0.23 * clock + 0.01 * seed;
        let diamond = 1.0 - abs(2.0 * fract(motif) - 1.0);
        let jewel = smoothstep(0.81, 1.0, diamond);
        let pin = 1.0 - smoothstep(0.0, 0.26, diamond);
        if lane == 3.0 {
            let inset = 1.0 - abs(2.0 * fract(motif * 2.0 + 0.5) - 1.0);
            return vec4<f32>(2.85 * inset, 0.28 + 0.28 * jewel, 0.93, 0.75);
        }
        return vec4<f32>(side * (diamond * 5.6 + pin * 1.35),
                         0.29 + 0.58 * jewel + 0.31 * pin, 1.0, 0.15 * pin);
    }
    let wave = phase * 0.74 + lane * 0.98 + 0.8 * drift;
    let veil = 0.5 + 0.5 * sin(wave * 1.4 + clock);
    let offset = 4.8 * sin(wave) + 1.6 * sin(wave * 2.1 + lane) + side * drift;
    return vec4<f32>(offset, veil * (1.9 + 0.5 * lane), 0.24 + veil * 0.45, veil);
}
