// Shared by shadow and camera vertices. All recipes use the same three
// rings and closed table. Keep the contact ring wide and the ridges ordered.
import terrain_rock_field::record::rotate;
import vegetation_shaders::wesl::hash::hash_u32_to_unit;

// Values follow the stable discriminants in Recipe.
const FIN: u32 = 6u;
const SHELF: u32 = 7u;
const TOR: u32 = 8u;

fn stone_profile(side: u32, level: u32, seed: u32, kind: u32) -> vec3<f32> {
    let split = hash_u32_to_unit(seed ^ (side*137u));
    let lean = hash_u32_to_unit(seed ^ 1741u)-0.5;
    let worn = kind == 0u || kind == 3u || kind == TOR;
    let shelf = kind == SHELF || kind == 5u;
    let fin = kind == FIN;
    let bevel = select(0.62,0.41,worn) + (split-0.5)*0.38;
    let quadrant = array<vec2<f32>,4>(vec2<f32>(1,0),vec2<f32>(0,1),vec2<f32>(-1,0),vec2<f32>(0,-1))[side/2u];
    let rim = rotate(vec2<f32>(1.0,select(-bevel,bevel,side%2u==1u)),quadrant);
    var shoulder = 0.40;
    var table = 0.62 + lean*0.34;
    var rise = 0.69 + 0.22*split;
    if (worn) {
        shoulder = 0.02;
        table = 0.48 + 0.12*split;
        rise = 0.62 + 0.14*split;
    } else if (fin) {
        shoulder = 0.12;
        table = 0.34 + 0.21*split;
        rise = 0.61 + 0.28*split;
    } else if (shelf) {
        shoulder = 0.57;
        table = 0.84;
        rise = 0.86 + 0.07*split;
    }
    let width = array<f32,4>(select(0.98,0.82,worn),1.0,table,0.0)[level];
    let h = array<f32,4>(-1.0,shoulder+0.30*(split-0.5),rise,0.97)[level];
    let drift = vec2<f32>(lean, -0.21)*select(0.24,0.63,fin);
    let p = rim * (width*(0.82+0.18*split)) + drift * max(h,0.0);
    let cut = select(0.34,0.07,shelf) * lean * p.x;
    return vec3<f32>(p.x,h+max(h,0.0)*cut,p.y);
}

// Mineral washes move from violet slate through greenstone, limestone,
// ochre and iron-rich sandstone. Vary value independently within a bed.
fn mineral(tone: f32, seed: u32) -> vec3<f32> {
    let beds = array<vec3<f32>,5>(
        vec3<f32>(0.115,0.092,0.209), vec3<f32>(0.054,0.216,0.212),
        vec3<f32>(0.40,0.344,0.255), vec3<f32>(0.49,0.206,0.070),
        vec3<f32>(0.31,0.068,0.085));
    let t = saturate(tone + (hash_u32_to_unit(seed^821u)-0.5)*0.14)*4.0;
    let i = min(3u,u32(t));
    return mix(beds[i],beds[i+1u],smoothstep(0.18,0.82,t-f32(i))) *
        (0.76+0.49*hash_u32_to_unit(seed^302u));
}
