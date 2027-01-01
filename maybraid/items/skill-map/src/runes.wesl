fn line_dist(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let v = b-a;
    return length(p-a-v*saturate(dot(p-a,v)/dot(v,v)));
}
// BEGIN RUNES
fn rune_distance(p: vec2<f32>, k: f32) -> f32 {
    var d = 4.0;
    if k == 2.0 {
        d = min(d, line_dist(p, vec2<f32>(-0.500, -0.750), vec2<f32>(-0.460, -0.794)));
        d = min(d, line_dist(p, vec2<f32>(0.750, -0.875), vec2<f32>(0.255, -0.750)));
        d = min(d, line_dist(p, vec2<f32>(0.255, -0.750), vec2<f32>(-0.130, -0.575)));
        d = min(d, line_dist(p, vec2<f32>(-0.130, -0.575), vec2<f32>(-0.405, -0.350)));
        d = min(d, line_dist(p, vec2<f32>(-0.405, -0.350), vec2<f32>(-0.570, -0.075)));
        d = min(d, line_dist(p, vec2<f32>(-0.570, -0.075), vec2<f32>(-0.625, 0.250)));
        d = min(d, line_dist(p, vec2<f32>(-0.625, 0.250), vec2<f32>(-0.595, 0.515)));
        d = min(d, line_dist(p, vec2<f32>(-0.595, 0.515), vec2<f32>(-0.505, 0.710)));
        d = min(d, line_dist(p, vec2<f32>(-0.505, 0.710), vec2<f32>(-0.355, 0.835)));
        d = min(d, line_dist(p, vec2<f32>(-0.355, 0.835), vec2<f32>(-0.145, 0.890)));
        d = min(d, line_dist(p, vec2<f32>(-0.145, 0.890), vec2<f32>(0.125, 0.875)));
        d = min(d, line_dist(p, vec2<f32>(0.125, 0.875), vec2<f32>(0.385, 0.805)));
        d = min(d, line_dist(p, vec2<f32>(0.385, 0.805), vec2<f32>(0.565, 0.695)));
        d = min(d, line_dist(p, vec2<f32>(0.565, 0.695), vec2<f32>(0.665, 0.545)));
        d = min(d, line_dist(p, vec2<f32>(0.665, 0.545), vec2<f32>(0.685, 0.355)));
        d = min(d, line_dist(p, vec2<f32>(0.685, 0.355), vec2<f32>(0.625, 0.125)));
        d = min(d, line_dist(p, vec2<f32>(0.625, 0.125), vec2<f32>(0.520, 0.010)));
        d = min(d, line_dist(p, vec2<f32>(0.520, 0.010), vec2<f32>(0.405, -0.035)));
        d = min(d, line_dist(p, vec2<f32>(0.405, -0.035), vec2<f32>(0.280, -0.010)));
        d = min(d, line_dist(p, vec2<f32>(0.280, -0.010), vec2<f32>(0.145, 0.085)));
        d = min(d, line_dist(p, vec2<f32>(0.145, 0.085), vec2<f32>(0.000, 0.250)));
        d = min(d, line_dist(p, vec2<f32>(-0.875, -0.125), vec2<f32>(-0.635, -0.105)));
        d = min(d, line_dist(p, vec2<f32>(-0.635, -0.105), vec2<f32>(-0.415, -0.145)));
        d = min(d, line_dist(p, vec2<f32>(-0.415, -0.145), vec2<f32>(-0.215, -0.245)));
        d = min(d, line_dist(p, vec2<f32>(-0.215, -0.245), vec2<f32>(-0.035, -0.405)));
        d = min(d, line_dist(p, vec2<f32>(-0.035, -0.405), vec2<f32>(0.125, -0.625)));
    }
    if k == 3.0 {
        d = min(d, line_dist(p, vec2<f32>(0.625, -0.625), vec2<f32>(0.665, -0.669)));
        d = min(d, line_dist(p, vec2<f32>(-0.875, -0.250), vec2<f32>(-0.595, -0.495)));
        d = min(d, line_dist(p, vec2<f32>(-0.595, -0.495), vec2<f32>(-0.355, -0.630)));
        d = min(d, line_dist(p, vec2<f32>(-0.355, -0.630), vec2<f32>(-0.155, -0.655)));
        d = min(d, line_dist(p, vec2<f32>(-0.155, -0.655), vec2<f32>(0.005, -0.570)));
        d = min(d, line_dist(p, vec2<f32>(0.005, -0.570), vec2<f32>(0.125, -0.375)));
        d = min(d, line_dist(p, vec2<f32>(0.125, -0.375), vec2<f32>(0.185, -0.190)));
        d = min(d, line_dist(p, vec2<f32>(0.185, -0.190), vec2<f32>(0.165, -0.035)));
        d = min(d, line_dist(p, vec2<f32>(0.165, -0.035), vec2<f32>(0.065, 0.090)));
        d = min(d, line_dist(p, vec2<f32>(0.065, 0.090), vec2<f32>(-0.115, 0.185)));
        d = min(d, line_dist(p, vec2<f32>(-0.115, 0.185), vec2<f32>(-0.375, 0.250)));
        d = min(d, line_dist(p, vec2<f32>(-0.375, 0.250), vec2<f32>(-0.480, 0.475)));
        d = min(d, line_dist(p, vec2<f32>(-0.480, 0.475), vec2<f32>(-0.495, 0.650)));
        d = min(d, line_dist(p, vec2<f32>(-0.495, 0.650), vec2<f32>(-0.420, 0.775)));
        d = min(d, line_dist(p, vec2<f32>(-0.420, 0.775), vec2<f32>(-0.255, 0.850)));
        d = min(d, line_dist(p, vec2<f32>(-0.255, 0.850), vec2<f32>(0.000, 0.875)));
        d = min(d, line_dist(p, vec2<f32>(0.000, 0.875), vec2<f32>(0.275, 0.845)));
        d = min(d, line_dist(p, vec2<f32>(0.275, 0.845), vec2<f32>(0.500, 0.755)));
        d = min(d, line_dist(p, vec2<f32>(0.500, 0.755), vec2<f32>(0.675, 0.605)));
        d = min(d, line_dist(p, vec2<f32>(0.675, 0.605), vec2<f32>(0.800, 0.395)));
        d = min(d, line_dist(p, vec2<f32>(0.800, 0.395), vec2<f32>(0.875, 0.125)));
        d = min(d, line_dist(p, vec2<f32>(-0.750, 0.500), vec2<f32>(-0.490, 0.435)));
        d = min(d, line_dist(p, vec2<f32>(-0.490, 0.435), vec2<f32>(-0.210, 0.340)));
        d = min(d, line_dist(p, vec2<f32>(-0.210, 0.340), vec2<f32>(0.090, 0.215)));
        d = min(d, line_dist(p, vec2<f32>(0.090, 0.215), vec2<f32>(0.410, 0.060)));
        d = min(d, line_dist(p, vec2<f32>(0.410, 0.060), vec2<f32>(0.750, -0.125)));
    }
    if k == 8.0 {
        d = min(d, line_dist(p, vec2<f32>(-0.500, 0.625), vec2<f32>(-0.460, 0.581)));
        d = min(d, line_dist(p, vec2<f32>(-0.875, 0.125), vec2<f32>(-0.600, 0.090)));
        d = min(d, line_dist(p, vec2<f32>(-0.600, 0.090), vec2<f32>(-0.375, -0.015)));
        d = min(d, line_dist(p, vec2<f32>(-0.375, -0.015), vec2<f32>(-0.200, -0.190)));
        d = min(d, line_dist(p, vec2<f32>(-0.200, -0.190), vec2<f32>(-0.075, -0.435)));
        d = min(d, line_dist(p, vec2<f32>(-0.075, -0.435), vec2<f32>(0.000, -0.750)));
        d = min(d, line_dist(p, vec2<f32>(0.000, -0.750), vec2<f32>(0.105, -0.865)));
        d = min(d, line_dist(p, vec2<f32>(0.105, -0.865), vec2<f32>(0.220, -0.910)));
        d = min(d, line_dist(p, vec2<f32>(0.220, -0.910), vec2<f32>(0.345, -0.885)));
        d = min(d, line_dist(p, vec2<f32>(0.345, -0.885), vec2<f32>(0.480, -0.790)));
        d = min(d, line_dist(p, vec2<f32>(0.480, -0.790), vec2<f32>(0.625, -0.625)));
        d = min(d, line_dist(p, vec2<f32>(0.625, -0.625), vec2<f32>(0.690, -0.400)));
        d = min(d, line_dist(p, vec2<f32>(0.690, -0.400), vec2<f32>(0.685, -0.225)));
        d = min(d, line_dist(p, vec2<f32>(0.685, -0.225), vec2<f32>(0.610, -0.100)));
        d = min(d, line_dist(p, vec2<f32>(0.610, -0.100), vec2<f32>(0.465, -0.025)));
        d = min(d, line_dist(p, vec2<f32>(0.465, -0.025), vec2<f32>(0.250, 0.000)));
        d = min(d, line_dist(p, vec2<f32>(0.250, 0.000), vec2<f32>(0.075, 0.030)));
        d = min(d, line_dist(p, vec2<f32>(0.075, 0.030), vec2<f32>(-0.050, 0.120)));
        d = min(d, line_dist(p, vec2<f32>(-0.050, 0.120), vec2<f32>(-0.125, 0.270)));
        d = min(d, line_dist(p, vec2<f32>(-0.125, 0.270), vec2<f32>(-0.150, 0.480)));
        d = min(d, line_dist(p, vec2<f32>(-0.150, 0.480), vec2<f32>(-0.125, 0.750)));
        d = min(d, line_dist(p, vec2<f32>(-0.125, 0.875), vec2<f32>(-0.005, 0.690)));
        d = min(d, line_dist(p, vec2<f32>(-0.005, 0.690), vec2<f32>(0.155, 0.535)));
        d = min(d, line_dist(p, vec2<f32>(0.155, 0.535), vec2<f32>(0.355, 0.410)));
        d = min(d, line_dist(p, vec2<f32>(0.355, 0.410), vec2<f32>(0.595, 0.315)));
        d = min(d, line_dist(p, vec2<f32>(0.595, 0.315), vec2<f32>(0.875, 0.250)));
    }
    if k == 9.0 {
        d = min(d, line_dist(p, vec2<f32>(0.000, 0.000), vec2<f32>(0.040, -0.044)));
        d = min(d, line_dist(p, vec2<f32>(0.625, -0.750), vec2<f32>(0.170, -0.715)));
        d = min(d, line_dist(p, vec2<f32>(0.170, -0.715), vec2<f32>(-0.195, -0.610)));
        d = min(d, line_dist(p, vec2<f32>(-0.195, -0.610), vec2<f32>(-0.470, -0.435)));
        d = min(d, line_dist(p, vec2<f32>(-0.470, -0.435), vec2<f32>(-0.655, -0.190)));
        d = min(d, line_dist(p, vec2<f32>(-0.655, -0.190), vec2<f32>(-0.750, 0.125)));
        d = min(d, line_dist(p, vec2<f32>(-0.750, 0.125), vec2<f32>(-0.760, 0.390)));
        d = min(d, line_dist(p, vec2<f32>(-0.760, 0.390), vec2<f32>(-0.690, 0.585)));
        d = min(d, line_dist(p, vec2<f32>(-0.690, 0.585), vec2<f32>(-0.540, 0.710)));
        d = min(d, line_dist(p, vec2<f32>(-0.540, 0.710), vec2<f32>(-0.310, 0.765)));
        d = min(d, line_dist(p, vec2<f32>(-0.310, 0.765), vec2<f32>(0.000, 0.750)));
        d = min(d, line_dist(p, vec2<f32>(0.000, 0.750), vec2<f32>(0.350, 0.675)));
        d = min(d, line_dist(p, vec2<f32>(0.350, 0.675), vec2<f32>(0.600, 0.550)));
        d = min(d, line_dist(p, vec2<f32>(0.600, 0.550), vec2<f32>(0.750, 0.375)));
        d = min(d, line_dist(p, vec2<f32>(0.750, 0.375), vec2<f32>(0.800, 0.150)));
        d = min(d, line_dist(p, vec2<f32>(0.800, 0.150), vec2<f32>(0.750, -0.125)));
        d = min(d, line_dist(p, vec2<f32>(0.750, -0.125), vec2<f32>(0.690, -0.215)));
        d = min(d, line_dist(p, vec2<f32>(0.690, -0.215), vec2<f32>(0.610, -0.285)));
        d = min(d, line_dist(p, vec2<f32>(0.610, -0.285), vec2<f32>(0.510, -0.335)));
        d = min(d, line_dist(p, vec2<f32>(0.510, -0.335), vec2<f32>(0.390, -0.365)));
        d = min(d, line_dist(p, vec2<f32>(0.390, -0.365), vec2<f32>(0.250, -0.375)));
        d = min(d, line_dist(p, vec2<f32>(-0.375, -1.000), vec2<f32>(-0.440, -0.770)));
        d = min(d, line_dist(p, vec2<f32>(-0.440, -0.770), vec2<f32>(-0.535, -0.580)));
        d = min(d, line_dist(p, vec2<f32>(-0.535, -0.580), vec2<f32>(-0.660, -0.430)));
        d = min(d, line_dist(p, vec2<f32>(-0.660, -0.430), vec2<f32>(-0.815, -0.320)));
        d = min(d, line_dist(p, vec2<f32>(-0.815, -0.320), vec2<f32>(-1.000, -0.250)));
        d = min(d, line_dist(p, vec2<f32>(0.000, 1.000), vec2<f32>(0.280, 0.940)));
        d = min(d, line_dist(p, vec2<f32>(0.280, 0.940), vec2<f32>(0.520, 0.860)));
        d = min(d, line_dist(p, vec2<f32>(0.520, 0.860), vec2<f32>(0.720, 0.760)));
        d = min(d, line_dist(p, vec2<f32>(0.720, 0.760), vec2<f32>(0.880, 0.640)));
        d = min(d, line_dist(p, vec2<f32>(0.880, 0.640), vec2<f32>(1.000, 0.500)));
    }
    return d;
}
// END RUNES
