//! Silhouettes for the eight distant stand families in chico. All variation
//! comes from the persistent site and its neighborhood, never camera range.
fn half_spread(family: u32, grove: f32, roll: f32) -> f32 {
    var width = 0.42;
    switch family {
        case 2u: { width = 0.23; } // spires
        case 3u: { width = 0.49; } // low orchard forks
        case 4u: { width = 0.39; } // riverbank curtains
        case 5u: { width = 0.35; } // palms
        case 6u: { width = 0.57; } // open umbrellas
        default: {}
    }
    // Open-grown trees spread further. Dense groves have narrow leaders.
    return width * (1.03 + 0.46 * roll - 0.23 * grove);
}

// A clearing, a dense thicket and a few leading trees should be readable
// even after four fine sites have collapsed to one. Keep the adult giants
// spaced by their canopy diameter. A low tree occupies only part of a
// coarse sample, so let its silhouette stand for a small group.
fn stand_scale(height: f32, pitch: f32, seed: f32, grove: f32) -> vec2<f32> {
    let group = smoothstep(0.78, 2.6, pitch / max(1.0, height));
    let lift = smoothstep(0.49, 0.86, seed * 0.62 + grove * 0.38);
    let massive = smoothstep(58.0, 144.0, height);
    return vec2<f32>(1.0 + 0.45 * group - 0.16 * massive,
        0.90 + (0.32 - 0.15 * massive) * lift + 0.10 * group);
}

// Two scales of brush marks. Dampen only the fine edge as it approaches
// a pixel. The broad notches and the family silhouette survive the fade.
fn crown_edge(x: f32, t: f32, seed: f32, pixel: f32) -> f32 {
    let u = x + 0.24 * t + seed;
    let broad = abs(fract(u * (2.4 + seed) + t * (1.7 + 2.1 * x)) - 0.5) - 0.25;
    let fine = abs(fract(u * (6.5 + seed) - 5.3 * t + 1.7 * broad) - 0.5) - 0.25;
    return 1.36 * broad + 0.90 * fine * (1.0 - smoothstep(0.045, 0.14, pixel));
}

fn oval(x: f32, y: f32) -> f32 {
    return 1.0 - x * x - y * y;
}

// Positive inside the crown. Share one angular paint break between all
// shapes and the lighting pass. The mask does not sample the field again.
fn crown_mask(family: u32, x: f32, t: f32, seed: f32, edge: f32) -> f32 {
    let a = abs(x);
    let skew = x * (seed - 0.5);
    if (family == 2u) {
        let tier = fract(t * (4.0 + 4.0 * seed) + x * 0.27 + seed);
        return (1.0 - t) * (1.46 + seed * 0.24 - 0.62 * tier) - a + 0.10 * edge;
    }
    if (family == 5u) {
        // Upright central flush above two swept, tapering tiers.
        let arc = t + (0.18 + seed * 0.14) * a * a + 0.12 * skew;
        let skirt = max(0.105 - abs(arc - 0.84), 0.092 - abs(arc + a * 0.12 - 0.78));
        let spear = 0.105 - abs(t - 0.88 - 0.09 * a) - 0.23 * a;
        return max(spear,skirt - 0.078 * a) + 0.12 * edge;
    }
    if (family == 8u) {
        // High central tuft above a pair of offset flowering boughs.
        let top = oval((x + 0.36*(seed-0.5))*2.25, (t-0.85)*6.8);
        let forks = oval((a-0.52)*2.38, (t-0.66+0.40*skew)*6.4);
        return max(top,forks) + 0.46*edge;
    }
    if (family == 6u) {
        // Flat twin plates with a lower windward shelf.
        let y = t + 0.13 * skew;
        let plate = oval((a - 0.32) * 1.64, (y - 0.84) * (8.0 + seed * 4.0));
        let shelf = oval((x + seed - 0.5) * 2.22, (y - 0.73) * 12.0);
        return max(plate, shelf) + 0.34 * edge;
    }
    if (family == 7u) {
        let shelf = oval((a - 0.39) * 1.96, (t - 0.68 + 0.29 * skew) * 6.0);
        let leader = oval((x - 0.35 * (seed - 0.5)) * 1.68, (t - 0.80) * 5.4);
        return max(leader, shelf) + 0.53 * edge;
    }
    if (family == 4u) {
        // Uneven pendant tips under a continuous willow canopy.
        let drop = saturate((0.70 - t) * 5.0) * (0.22 + 0.48 * seed);
        let y = (t - 0.71 + 0.16 * skew) * 3.68 + drop;
        return oval(x * 1.18, y) + (0.36 + drop) * edge;
    }
    if (family == 3u) {
        let y = (t - 0.68 + 0.26 * skew) * 3.63;
        return oval((a - 0.27) * 1.73, y) + 0.48 * edge;
    }
    // Offset the main leader above the shoulders, leaving a valley in
    // some crowns and a single dominant peak in others.
    let y = (t - 0.72) * 3.85;
    let dome = oval((x + 0.55 * (seed - 0.5)) * 1.62, y);
    let lobe = oval((a - 0.45) * 2.40, (y + 0.51 + 1.4 * skew) * 1.39);
    let skirt = oval((x + 0.97 * (seed - 0.5)) * 2.08, (y + 0.93) * 1.96);
    return max(max(dome, lobe), skirt) + 0.60 * edge;
}
