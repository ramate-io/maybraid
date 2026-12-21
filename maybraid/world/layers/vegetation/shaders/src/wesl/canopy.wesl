//! Hierarchical canopy density in a shared, immutable regional frame.
//!
//! In canopy_field, XY is the gap plane; Z is depth through that region. Both density levels
//! deliberately ignore Z: overlapping front/rear clumps cannot fill a gap.
//! Callers choose the frame/region size, seed and final coverage threshold.
//! No descriptors, bindings, camera/time, derivatives, noise loops or discard.

import vegetation_shaders::wesl::hash::{hash_u32_to_unit, value_noise_2, volume_noise};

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

// Integer coordinates address texel centers. Preserve the existing Hermite
// interpolation in 2D. The volume uses hardware trilinear filtering instead
// of a four-corner tetrahedron. Restore contrast from the ratio of expected
// squared interpolation weights, sqrt((2/5)/(8/27)).
fn brush_wash(field:texture_2d<f32>, filter_s:sampler, p:vec2<f32>)->f32 {
    @if(TREE_HASH_PAINT)
    return value_noise_2(p);
    @if(!TREE_HASH_PAINT) {
        let f = fract(p);
        let uv = (floor(p)+f*f*(3.0-2.0*f)+0.5)/vec2<f32>(textureDimensions(field));
        return textureSampleLevel(field,filter_s,uv,0.0).r;
    }
}

fn volume_wash(field:texture_3d<f32>, filter_s:sampler, p:vec3<f32>)->f32 {
    @if(TREE_HASH_PAINT)
    return volume_noise(p);
    @if(!TREE_HASH_PAINT) {
        let uv = (p+0.5)/vec3<f32>(textureDimensions(field));
        let sample_value = textureSampleLevel(field,filter_s,uv,0.0).r;
        return saturate(0.5+1.162*(sample_value-0.5));
    }
}

// Broadleaf fast path. The same two washes break up the silhouette and
// color the bough. The large one is in shared rest space, so adjacent fans
// open together. The second follows the brush direction on each curved fan.
// Return signed coverage and paint weight; the caller owns the cutout.
fn canopy_brush(
    field:texture_2d<f32>, filter_s:sampler,
    regional:vec2<f32>,uv:vec2<f32>,scale:f32,phase:f32,detail:f32,
)->vec2<f32> {
    let wash=brush_wash(field,filter_s,regional);
    let frequency=clamp(scale*0.68,2.8,16.0);
    let stroke=vec2<f32>(uv.x+0.57*uv.y,1.36*uv.y-0.25*uv.x)*frequency+vec2<f32>(phase*31.0);
    let pigment=brush_wash(field,filter_s,stroke);
    // Round off the four corners of the fan. Protect the narrow
    // root and lobe center, including the attachment of hanging sprays.
    let q=vec2<f32>(uv.x*select(1.16,1.0,uv.x>=0.0),uv.y*2.0-1.0);
    let radius=dot(q,q)*mix(0.48,1.0,smoothstep(0.08,0.34,uv.y));
    let edge=0.40-radius+(wash-0.5)*0.44+(pigment-0.5)*0.85;
    var coverage=edge;
    if (detail>0.0 && abs(edge)<0.24) {
        // One tapered dab on the fringe. Displace the rows with both washes
        // so they cluster without searching nine neighboring leaf centers.
        let dab=fract(stroke*vec2<f32>(4.3,2.9)+vec2<f32>(pigment,wash)*1.8)-0.5;
        let tip=dab.x*(1.0+0.85*dab.y);
        coverage+=detail*clamp(0.14-0.86*(tip*tip+dab.y*dab.y),-0.23,0.14);
    }
    let paint=mix(wash,pigment,0.62);
    return vec2<f32>(coverage,paint);
}

fn crown_edge(facing: f32, close: f32, fine: f32, wash: f32, pigment: f32, tip: f32) -> f32 {
    return facing*(0.58 - 0.27*close) + (pigment-0.58)*0.93
        + (tip-0.20*fine)*0.28 + close*(wash-0.62)*0.60;
}

// Radial normals supply a smooth silhouette even on faceted geometry.
// Work in the immutable clump frame, so the cutouts, pigments and small
// flecks travel together. x = signed coverage, y = wash, z = leaf tips.
fn crown_paint(field:texture_3d<f32>, filter_s:sampler, p: vec3<f32>, phase: f32, facing: f32, pixels: f32) -> vec3<f32> {
    let broad = smoothstep(6.0, 25.0, pixels);
    // With no broad strokes the signed mask is exactly +0.35. The
    // coverage-only pipeline has no use for either pigment sample.
    @if(TREE_COVERAGE_ONLY && !WORLD_REFERENCE)
    if (broad == 0.0) { return vec3<f32>(0.35, 0.0, 0.0); }
    let fine = smoothstep(26.0, 95.0, pixels);
    let wash = volume_wash(field,filter_s,p*11.0 + phase*31.0);
    let close = smoothstep(70.0, 235.0, pixels);
    let weight = 0.32 + fine*0.20;
    @if(TREE_COVERAGE_ONLY && !WORLD_REFERENCE) {
        // Only the sign matters in the depth pass. Dab lies in [0,1],
        // tip in [0,fine]. Evaluate the monotone extremes and avoid the
        // dependent 3D fetch when all possible strokes agree. Leave a
        // rounding margin on both sides of the discard threshold.
        let base = mix(wash, 0.0, weight);
        let lo = crown_edge(facing, close, fine, wash, base, 0.0);
        let hi = crown_edge(facing, close, fine, wash, mix(wash, 1.0, weight), fine);
        if (mix(0.35, lo, broad) > 0.0001) { return vec3<f32>(1.0, 0.0, 0.0); }
        if (mix(0.35, hi, broad) < -0.0001) { return vec3<f32>(-1.0, 0.0, 0.0); }
    }
    let stroke = p*vec3<f32>(32.0,39.0,31.0)
        + vec3<f32>(wash*1.4, -1.2*wash, 0.6*wash) + phase*53.0;
    let dab = volume_wash(field,filter_s,stroke);
    let pigment = mix(wash,dab,weight);
    // Irregular pairs of slanted, pointed leaf strokes. Fade to the
    // coarser painted patches before they can shimmer at a distance.
    var tip = 0.0;
    if (fine > 0.0) {
        let cell = fract((stroke.xy+stroke.z*vec2<f32>(0.67,-0.45))*vec2<f32>(1.2,1.6) + vec2<f32>(dab,wash)*2.5)-0.5;
        let edge = abs(cell.x + 0.48*cell.y) + 2.6*cell.y*cell.y;
        tip = fine*(1.0-smoothstep(0.14,0.36,edge));
    }
    // Open connected gaps in a large clump. Reuse the broad wash so
    // the cutouts and the pigment agree as finer marks resolve.
    let edge = crown_edge(facing, close, fine, wash, pigment, tip);
    return vec3<f32>(mix(0.35,edge,broad),pigment,tip*smoothstep(0.40,0.83,dab));
}

// Four by four seeded fan variants, each with a one-texel center-to-edge
// clamp. R encodes signed coverage around 0.5, G carries the paint weight.
// Interpolate between two prefiltered scales without sampling adjacent tiles.
fn baked_brush(atlas:texture_2d<f32>,filter_s:sampler,uv:vec2<f32>,phase:f32,pixels:f32) -> vec2<f32> {
    let variant = min(15u,u32(phase * 16.0));
    let tile = vec2<f32>(f32(variant % 4u), f32(variant / 4u));
    let local = saturate(vec2<f32>(uv.x * 0.5 + 0.5,uv.y));
    // Clamp to centers at the coarsest (16x16) mip as well.
    let p = (tile + clamp(local,vec2<f32>(0.03125),vec2<f32>(0.96875))) * 0.25;
    let mip = 2.0 - 2.0*smoothstep(24.0,192.0,pixels);
    return textureSampleLevel(atlas,filter_s,p,mip).rg - vec2<f32>(0.5,0.0);
}
