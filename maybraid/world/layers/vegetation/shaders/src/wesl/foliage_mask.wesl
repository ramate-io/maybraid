//! Fine foliage occupancy and paint noise, independent of tree descriptors.
//! All functions are pure: callers supply stable local UVs/positions and seed,
//! compose this micro coverage with their larger canopy density, and discard.
//! Leaf radii are mask-grid units. Typical radii are (0.43,0.58) for open sprays
//! and (0.54,0.68) for denser coverage; scale the input grid for physical detail.
//! Hanging UV is across[-1,1], down[0,1]. Existing hanging-mask behavior uses
//! HangingMaskParams(20.0,26.0,38.0,0.72,1.0).

import vegetation_shaders::wesl::hash::{hash_u32,hash_u32_to_unit};

struct HangingMaskParams {
    strands: f32,
    rows_min: f32,
    rows_max: f32,
    end_min: f32,
    end_max: f32,
}

// Continuous needle-bearing stem with alternating tapered side sprays. The
// fine comb fades to a grouped outline once unresolved; no cell search needed.
fn foliage_needle_mask(uv:vec2<f32>,seed:u32,detail:f32,rows:f32)->f32 {
    let t=clamp(uv.y,0.0,1.0);
    let envelope=max(pow(max(sin(t*3.14159265),0.0),0.65),0.12);
    let edge=abs(uv.x)/envelope;
    let phase=hash_u32_to_unit(seed^0xa0761d65u)*6.2831853;
    let needles=abs(sin(t*rows*3.14159265+abs(uv.x)*2.8+phase));
    let tooth_edge=0.70+0.27*mix(0.75,needles,clamp(detail,0.0,1.0));
    let tips=1.0-smoothstep(tooth_edge-0.06,tooth_edge+0.04,edge);
    let stem=1.0-smoothstep(0.08,0.15,abs(uv.x));
    return max(stem,tips);
}

fn foliage_hash13(p: vec3<f32>) -> f32 {
    let p3 = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    let d = dot(p3, p3.yzx + vec3<f32>(33.33, 33.33, 33.33));
    return fract((p3.x + p3.y) * p3.z + d);
}

fn foliage_noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f0 = fract(p);
    let f = f0 * f0 * (vec3<f32>(3.0, 3.0, 3.0) - 2.0 * f0);

    let n000 = foliage_hash13(i + vec3<f32>(0.0, 0.0, 0.0));
    let n100 = foliage_hash13(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = foliage_hash13(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = foliage_hash13(i + vec3<f32>(1.0, 1.0, 0.0));

    let n001 = foliage_hash13(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = foliage_hash13(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = foliage_hash13(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = foliage_hash13(i + vec3<f32>(1.0, 1.0, 1.0));

    let nx00 = mix(n000, n100, f.x);
    let nx10 = mix(n010, n110, f.x);
    let nx01 = mix(n001, n101, f.x);
    let nx11 = mix(n011, n111, f.x);

    let nxy0 = mix(nx00, nx10, f.y);
    let nxy1 = mix(nx01, nx11, f.y);

    return mix(nxy0, nxy1, f.z);
}

// Adapted from #1647's hashed_leaf_blob: tapered petiole and pointed leaf tip,
// hashed placement/stretch, and a union of neighboring leaf shapes. Radius is
// supplied in mask-grid units; no screen pixels, time or camera LOD are used.
fn foliage_leaf_blob(p:vec2<f32>,cell:vec2<i32>,seed:u32,radii:vec2<f32>)->f32 {
    let packed=(u32(cell.x+173)*374761393u)^(u32(cell.y+91)*668265263u);
    let h=hash_u32(hash_u32(seed^hash_u32(packed))^0x85ebca6bu);
    let ox=hash_u32_to_unit(h);
    let oy=hash_u32_to_unit(h^0xc2b2ae35u);
    let stretch=0.70+0.24*hash_u32_to_unit(h^0x27d4eb2du);
    let delta=p-(vec2<f32>(cell)+vec2<f32>(ox,oy)*0.74);
    let v=saturate(delta.y*0.55+0.5);
    let width=max(smoothstep(0.0,0.22,v)*(1.0-0.55*smoothstep(0.48,1.0,v)),0.16);
    let q=delta/(radii*stretch*vec2<f32>(width,1.0));
    return 1.0-smoothstep(0.58,1.0,length(q));
}

fn foliage_leaf_field(p:vec2<f32>,seed:u32,radii:vec2<f32>)->f32 {
    let base=vec2<i32>(floor(p));
    var occupancy=0.0;
    for (var y=-1;y<=1;y++) {
        for (var x=-1;x<=1;x++) {
            occupancy=max(occupancy,foliage_leaf_blob(p,base+vec2<i32>(x,y),seed,radii));
        }
    }
    return occupancy;
}

fn foliage_mask_plane(local:vec3<f32>,normal:vec3<f32>)->vec2<f32> {
    let n=abs(normal);
    if (n.y>=max(n.x,n.z)) {return local.xz;}
    if (n.x>=n.z) {return local.zy;}
    return local.xy;
}

fn foliage_hanging_leaf(uv:vec2<f32>,row:i32,seed:u32,rows:f32)->f32 {
    let h=hash_u32(seed^hash_u32(u32(row+31)*374761393u));
    let along=(f32(row)+0.18+0.64*hash_u32_to_unit(h))/rows;
    let side=select(-1.0,1.0,(u32(row)&1u)==0u);
    let reach=mix(0.025,0.046,hash_u32_to_unit(h^0xc2b2ae35u));
    let half_width=mix(0.014,0.025,hash_u32_to_unit(h^0x27d4eb2du));
    let half_height=mix(0.26,0.43,hash_u32_to_unit(h^0xa0761d65u))/rows;
    let delta=uv-vec2<f32>(side*reach,along);
    let v=saturate(delta.y/half_height*0.5+0.5);
    let width=max(smoothstep(0.0,0.26,v)*(1.0-0.52*smoothstep(0.42,1.0,v)),0.12);
    return 1.0-smoothstep(0.70,1.0,length(delta/vec2<f32>(half_width*width,half_height)));
}

fn foliage_hanging_mask(uv:vec2<f32>,seed:u32,params:HangingMaskParams)->f32 {
    return foliage_hanging_mask_filtered(uv,seed,params,1.0);
}

// The caller supplies sample-footprint detail: one for resolved tiny leaves,
// zero for their narrow strand silhouette. Anchors, row phase and endpoints
// never change. No camera or derivative operations belong in this library.
fn foliage_hanging_mask_filtered(uv:vec2<f32>,seed:u32,params:HangingMaskParams,detail:f32)->f32 {
    return foliage_hanging_mask_profile(uv,seed,params,detail,1.0);
}

// Leaf spread separates fine willow strands from fewer, broader vine leaves.
// Stem phase and end positions stay fixed; spread changes only leaf occupancy.
fn foliage_hanging_mask_profile(uv:vec2<f32>,seed:u32,params:HangingMaskParams,detail:f32,leaf_spread:f32)->f32 {
    let resolved=clamp(detail,0.0,1.0);
    let strands=max(params.strands,1.0);
    let base=i32(floor((uv.x*0.5+0.5)*strands));
    var occupancy=0.0;
    for (var offset=-1;offset<=1;offset++) {
        let strand=base+offset;
        let h=hash_u32(seed^hash_u32(u32(strand+71)*668265263u));
        let phase=hash_u32_to_unit(h)*6.2831853;
        let end=mix(params.end_min,params.end_max,hash_u32_to_unit(h^0xc2b2ae35u));
        let center=(f32(strand)+0.2+0.6*hash_u32_to_unit(h^0x27d4eb2du))/strands*2.0-1.0
            +sin(uv.y*5.0+phase)*0.014+sin(uv.y*13.0+phase)*0.006;
        let relative=vec2<f32>(uv.x-center,uv.y);
        let stem=(1.0-smoothstep(mix(0.004,0.0015,resolved),mix(0.009,0.0035,resolved),abs(relative.x)))
            *(1.0-smoothstep(end-0.02,end,uv.y));
        let rows=max(mix(params.rows_min,params.rows_max,hash_u32_to_unit(h^0xa0761d65u)),1.0);
        let row=i32(floor(uv.y*rows));
        var leaves=0.0;
        if (resolved>0.2) {
            for (var j=-1;j<=1;j++) {
                let leaf_uv=vec2<f32>(relative.x/max(leaf_spread,0.1),relative.y);
                leaves=max(leaves,foliage_hanging_leaf(leaf_uv,row+j,h,rows));
            }
        }
        leaves*=resolved*(1.0-smoothstep(end-0.04,end,uv.y));
        occupancy=max(occupancy,max(stem,leaves));
    }
    return occupancy;
}
