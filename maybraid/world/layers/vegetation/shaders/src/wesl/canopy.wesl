//! Hierarchical canopy density in a shared, immutable regional frame.
//!
//! XY is the gap plane; Z is depth through that region. Both density levels
//! deliberately ignore Z: overlapping front/rear clumps cannot fill a gap.
//! Callers choose the frame/region size, seed and final coverage threshold.
//! No descriptors, bindings, camera/time, derivatives, noise loops or discard.

import vegetation_shaders::wesl::hash::{hash_u32_to_unit, value_noise_2};

struct CanopyFieldParams {
    macro_scale: f32,
    macro_gap: f32,
    tuft_scale: f32,
    tuft_gap: f32,
    edge_softness: f32,
}

struct CanopyFieldSample {
    density: f32,
    macro_density: f32,
    tuft_density: f32,
    paint: f32,
}

// Scales are positive lengths in the caller's regional coordinates. Gap
// controls are [0,1]: raising either makes its openings wider. Softness is in
// field-value units, not metres. Paint is correlated group identity, not light.
fn canopy_field(rest: vec3<f32>, seed: u32, params: CanopyFieldParams) -> CanopyFieldSample {
    let phase=vec3<f32>(
        hash_u32_to_unit(seed^0x7feb352du),
        hash_u32_to_unit(seed^0x85ebca6bu),
        hash_u32_to_unit(seed^0x27d4eb2du))*64.0;
    let macro_coord=rest.xy/max(abs(params.macro_scale),0.0001);
    // Bounded domain warp breaks regular lattice outlines. Three four-corner
    // noise evaluations total; no fractal or neighborhood search per fragment.
    let warp=value_noise_2(macro_coord*0.57+phase.xy)*2.0-1.0;
    let macro_signal=value_noise_2(macro_coord+vec2<f32>(warp*0.42,-warp*0.27)+phase.yz);
    let tuft=rest.xy/max(abs(params.tuft_scale),0.0001)*6.2831853;
    let tuft_group=value_noise_2(tuft*vec2<f32>(0.0557,0.0350)+phase.zx);
    let along_a=abs(sin(tuft.x+0.55*sin(tuft.y*0.41+phase.y)+phase.x));
    let along_b=abs(sin(tuft.x*0.48+tuft.y*0.78+phase.z));
    // Union two branching bands; their varying width gathers foliage into
    // tuft groups instead of another unstructured fine-noise perforation.
    let tuft_signal=(1.0-min(along_a,along_b))*(0.64+0.36*tuft_group);
    let edge=max(abs(params.edge_softness),0.001);
    let macro_gap=clamp(params.macro_gap,0.0,1.0);
    let tuft_gap=clamp(params.tuft_gap,0.0,1.0);
    let macro_density=smoothstep(macro_gap-edge,macro_gap+edge,macro_signal);
    let tuft_density=smoothstep(tuft_gap-edge,tuft_gap+edge,tuft_signal);
    let group=0.70*macro_signal+0.30*tuft_group;
    let paint=smoothstep(0.22,0.80,group);
    return CanopyFieldSample(macro_density*tuft_density,macro_density,tuft_density,paint);
}

// Optional local attachment support. field_density is [0,1]; rest is measured
// from the caller's attachment anchor in the same units as the support radii.
// This deliberately fills shared gaps near that anchor and depends on depth.
// The raw canopy_field remains depth-invariant; beyond outer_radius it is
// preserved exactly. Caller-owned support must be shared by color and shadows.
fn canopy_supported_density(field_density:f32,rest:vec3<f32>,inner_radius:f32,outer_radius:f32)->f32 {
    let support=1.0-smoothstep(inner_radius,max(inner_radius+0.001,outer_radius),length(rest));
    return max(field_density,support);
}

// Broadleaf fast path. The same two washes break up the silhouette and
// color the bough. The large one is in shared rest space, so adjacent fans
// open together. The second follows the brush direction on each curved fan.
// Return signed coverage and paint weight; the caller owns the cutout.
fn canopy_brush(
    regional:vec2<f32>,uv:vec2<f32>,scale:f32,phase:f32,detail:f32,
)->vec2<f32> {
    let wash=value_noise_2(regional);
    let frequency=clamp(scale*0.68,2.8,16.0);
    let stroke=vec2<f32>(uv.x+0.57*uv.y,1.36*uv.y-0.25*uv.x)*frequency+vec2<f32>(phase*31.0);
    let pigment=value_noise_2(stroke);
    // The asymmetric fan has more room on its right. Protect the narrow
    // root and lobe center, including the attachment of hanging sprays.
    let q=vec2<f32>(uv.x*select(1.16,1.0,uv.x>=0.0),uv.y*2.0-1.0);
    let radius=dot(q,q)*mix(0.48,1.0,smoothstep(0.08,0.34,uv.y));
    let edge=0.70-radius+(wash-0.5)*0.38+(pigment-0.5)*0.54;
    var coverage=edge;
    if (detail>0.0 && abs(edge)<0.24) {
        // One tapered dab on the fringe. Displace the rows with both washes
        // so they cluster without searching nine neighboring leaf centers.
        let dab=fract(stroke*vec2<f32>(4.3,2.9)+vec2<f32>(pigment,wash)*1.8)-0.5;
        let tip=dab.x*(1.0+0.85*dab.y);
        coverage+=detail*clamp(0.14-0.86*(tip*tip+dab.y*dab.y),-0.23,0.14);
    }
    let paint=mix(wash,pigment,0.33);
    return vec2<f32>(coverage,paint);
}
