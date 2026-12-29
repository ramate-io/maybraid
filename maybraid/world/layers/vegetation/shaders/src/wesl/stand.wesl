//! Silhouettes for the seven distant stand families in chico. All variation
//! comes from the persistent site and its neighborhood, never camera range.
fn half_spread(family: u32, grove: f32, roll: f32) -> f32 {
    var width = 0.42;
    switch family {
        case 2u: { width = 0.23; } // spires
        case 3u: { width = 0.49; } // low orchard forks
        case 4u: { width = 0.39; } // riverbank curtains
        case 5u: { width = 0.27; } // palms
        case 6u: { width = 0.57; } // open umbrellas
        default: {}
    }
    // Open-grown trees spread further. Dense groves have narrow leaders.
    return width * (0.90 + 0.43 * roll - 0.25 * grove);
}

fn oval(x: f32, y: f32) -> f32 {
    return 1.0 - x * x - y * y;
}

// Positive inside the crown. Share one angular paint break between all
// shapes and the lighting pass. No per-fragment procedural noise.
fn crown_mask(family: u32, x: f32, t: f32, seed: f32, edge: f32) -> f32 {
    let a = abs(x);
    let skew = x * (seed - 0.5);
    if (family == 2u) {
        let tier = fract(t * (4.0 + 4.0 * seed) + x * 0.27 + seed);
        return (1.0 - t) * (1.46 + seed * 0.24 - 0.62 * tier) - a + 0.10 * edge;
    }
    if (family == 5u) {
        let arc = t + (0.13 + seed * 0.22) * a * a + 0.12 * skew;
        return max(0.086 - abs(arc - 0.89), 0.066 - abs(arc + a * 0.13 - 0.82))
            - 0.066 * a + 0.10 * edge;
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
    let lobe = oval((a - 0.48) * 2.38, (y + 0.39 + skew) * 1.37);
    return max(dome, lobe) + 0.55 * edge;
}
