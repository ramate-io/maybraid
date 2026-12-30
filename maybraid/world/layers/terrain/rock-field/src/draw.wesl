import terrain_rock_field::record::{Rock,Camera,rotate};
import terrain_rock_field::stone::{stone_profile,mineral};
import vegetation_shaders::wesl::hash::{value_noise_2,filtered_noise_2};
import vegetation_shaders::wesl::shading::painterly_lit;
import vegetation_shaders::wesl::shadows::{sun_index,directional_direction,directional_shadow,apply_fog};

@group(0) @binding(0) var<storage, read> camera: Camera;
@group(0) @binding(1) var<storage, read> pieces: array<Rock>;
@group(0) @binding(2) var<storage, read> visible: array<u32>;

@group(0) @binding(3) var wash_field: texture_2d<f32>;
@group(0) @binding(4) var wash_filter: sampler;

fn mineral_noise(p: vec2<f32>) -> f32 {
    @if(ROCK_HASH)
    return value_noise_2(p);
    @if(!ROCK_HASH)
    return filtered_noise_2(wash_field,wash_filter,p);
}

struct StoneVertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) local: vec3<f32>,
    @location(3) offset: vec3<f32>,
    @location(4) @interpolate(flat) mineral: vec3<f32>,
    @location(2) @interpolate(flat) data: vec4<f32>,
}

// Eight chipped corners around the buried skirt, shoulder and broken table.
// The water-worn profile has a much narrower table and a low shoulder.
@vertex
fn vertex(@builtin(vertex_index) v: u32, @builtin(instance_index) instance: u32) -> StoneVertex {
    let index = visible[instance];
    let b = pieces[index];
    let code = array<u32,6>(0u,2u,1u,1u,2u,3u)[v%6u];
    let side = ((v/6u)+(code%2u))%8u;
    let level = v/48u + code/2u;
    let seed = u32(b.half_seed.w);
    let local = stone_profile(side,level,seed,u32(b.center_kind.w));
    let scaled = local*b.half_seed.xyz;
    let tilted = rotate(scaled.xy,b.axis.zw);
    let xz = rotate(vec2<f32>(tilted.x,scaled.z),b.axis.xy);
    let world = b.center_kind.xyz + vec3<f32>(xz.x,tilted.y,xz.y);
    var out: StoneVertex;
    out.clip = camera.clip*vec4<f32>(world,1.0);
    out.world = world;
    out.offset = vec3<f32>(xz.x,tilted.y,xz.y);
    out.local = local;
    out.mineral = mineral(b.pigment.x,seed);
    out.data = vec4<f32>(b.pigment.xy,b.pigment.z*camera.projection.y,select(0.2,1.0,index%3u!=0u));
    return out;
}

@fragment
fn fragment(in: StoneVertex) -> @location(0) vec4<f32> {
    let n = normalize(cross(dpdy(in.offset),dpdx(in.offset)));
    let light = sun_index();
    // Opaque rock cannot transmit sunlight. Fade direct light at grazing
    // angles, where the cascade normal bias can leak through the back face.
    let sun = directional_direction(light);
    var shade = smoothstep(-0.05,0.26,dot(n,sun));
    @if(ROCK_RECEIVE)
    if (shade > 0.0) {
        shade *= directional_shadow(light,in.world,n);
    }
    let h = in.local.y;
    // Sample in world metres so adjacent blocks share veins. The face
    // projection keeps the weathering legible on both walls and tables.
    let plane = in.world.xz + in.world.y*vec2<f32>(0.57,-0.84);
    let pitch = max(length(dpdx(in.offset)),length(dpdy(in.offset)));
    var wash = 0.5;
    var deposit = 0.5;
    @if(ROCK_DETAIL)
    if (pitch < 0.36) {
        deposit = mix(mineral_noise(plane*0.19),0.5,smoothstep(0.15,0.36,pitch));
        wash = mix(mineral_noise(plane*0.81),0.5,smoothstep(0.10,0.36,pitch));
    }
    let strata = dot(in.world,vec3<f32>(0.078,0.38+0.14*in.data.x,-0.138))
        + (wash-0.5)*0.24 + (deposit-0.5)*0.87;
    let band = abs(fract(strata)-0.5);
    let vein = (1.0-smoothstep(0.022,0.065,band))
        * smoothstep(0.38,0.68,deposit+0.2*(wash-0.5)) * (1.0-smoothstep(0.025,0.14,pitch));
    let patina = smoothstep(0.49,0.73,wash+0.12*n.y);
    let face = in.mineral*(0.72+0.24*patina+0.24*deposit+0.14*smoothstep(0.10,0.28,band));
    let cap = mix(in.mineral,vec3<f32>(0.83,0.81,0.63),0.31+0.22*wash);
    let edge = smoothstep(0.36,0.83,n.y+0.24*(wash-0.5));
    // Dust at the foot and broken lichen on weather-facing ledges.
    let lichen = smoothstep(0.66,0.82,0.54 * deposit + 0.46 * wash) * edge;
    let foot = 1.0 - smoothstep(-0.29,0.21,h + 0.18 * (wash - 0.5));
    let patinated = mix(mix(face,cap,edge),vec3<f32>(0.38,0.39,0.105),0.56 * lichen);
    let stone = (patinated + vein * vec3<f32>(0.143,0.114,0.085))
        * mix(vec3<f32>(1.0),vec3<f32>(0.78,0.66,0.58),foot);
    let damp = 0.55+0.45*smoothstep(-0.15,0.25,in.world.y-in.data.y);
    let lit = painterly_lit(stone,n,sun,h*0.32+0.19)*damp*mix(0.52,1.0,shade);
    if (in.data.z>0.0) {return vec4<f32>(in.data.z,1.0-in.data.z,in.data.w,1.0);}
    return vec4<f32>(apply_fog(lit,in.world),1.0);
}
