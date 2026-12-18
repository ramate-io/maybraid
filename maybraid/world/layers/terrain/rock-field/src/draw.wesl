import terrain_rock_field::record::{Rock,Camera,rotate};
import vegetation_shaders::wesl::hash::hash_u32_to_unit;
import vegetation_shaders::wesl::shading::painterly_lit;
import vegetation_shaders::wesl::shadows::{sun_index,directional_direction,directional_shadow,apply_fog};

@group(0) @binding(0) var<storage, read> camera: Camera;
@group(0) @binding(1) var<storage, read> pieces: array<Rock>;
@group(0) @binding(2) var<storage, read> visible: array<u32>;

struct StoneVertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) local: vec3<f32>,
    @location(3) offset: vec3<f32>,
    @location(2) data: vec4<f32>,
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
    let split = hash_u32_to_unit(seed ^ (side*137u));
    let worn = b.center_kind.w < 0.5 || b.center_kind.w == 3.0;
    let bevel = select(0.63,0.39,worn) + (split-0.5)*0.34;
    let quadrant = array<vec2<f32>,4>(vec2<f32>(1,0),vec2<f32>(0,1),vec2<f32>(-1,0),vec2<f32>(0,-1))[side/2u];
    let rim = rotate(vec2<f32>(1.0,select(-bevel,bevel,side%2u==1u)),quadrant);
    let tilt = hash_u32_to_unit(seed ^ 1741u)-0.5;
    let width = array<f32,4>(0.93,1.0,select(0.65+0.27*tilt,0.47,worn),0.0)[level];
    let height = array<f32,4>(-1.0,select(0.52,0.08,worn)+0.31*(split-0.5),0.68+0.31*split,0.96)[level];
    let plane = rim * (width*(0.87+0.13*split)) + vec2<f32>(0.29*tilt,-0.065)*height;
    let local = vec3<f32>(plane.x,height+max(height,0.0)*tilt*plane.x*0.54,plane.y);
    let scaled = local*b.half_seed.xyz;
    let tilted = rotate(scaled.xy,b.axis.zw);
    let xz = rotate(vec2<f32>(tilted.x,scaled.z),b.axis.xy);
    let world = b.center_kind.xyz + vec3<f32>(xz.x,tilted.y,xz.y);
    let hue = fract(dot(b.pigment.zw,vec2<f32>(0.277,0.638))) + 0.01;
    var out: StoneVertex;
    out.clip = camera.clip*vec4<f32>(world,1.0);
    out.world = world;
    out.offset = vec3<f32>(xz.x,tilted.y,xz.y);
    out.local = local;
    out.data = vec4<f32>(b.pigment.xy,hue*camera.projection.y,select(0.2,1.0,index%3u!=0u));
    return out;
}

@fragment
fn fragment(in: StoneVertex) -> @location(0) vec4<f32> {
    let n = normalize(cross(dpdy(in.offset),dpdx(in.offset)));
    let light = sun_index();
    let shade = directional_shadow(light,in.world,n);
    let h = in.local.y;
    let bedding = fract(h*1.37 + dot(in.local.xz,vec2<f32>(0.19,-0.17)) + 0.05*sin(in.offset.x*2.4+in.offset.z) + in.data.x);
    let ledge = smoothstep(0.63,0.78,bedding)*(1.0-smoothstep(0.81,0.89,bedding));
    let face = mix(vec3<f32>(0.068,0.125,0.16),vec3<f32>(0.30,0.158,0.112),in.data.x);
    let cap = mix(vec3<f32>(0.425,0.465,0.425),vec3<f32>(0.59,0.436,0.291),in.data.x);
    let stone = mix(face,cap,smoothstep(0.43,0.86,n.y))*(0.71+ledge*0.21+0.25*bedding);
    let damp = select(1.0,0.55+0.45*smoothstep(-0.15,0.25,in.world.y-in.data.y),in.data.y!=0.0);
    let lit = painterly_lit(stone,n,directional_direction(light),h*0.32+0.19)*damp*mix(0.52,1.0,shade);
    if (in.data.z>0.0) {return vec4<f32>(in.data.z,1.0-in.data.z,in.data.w,1.0);}
    return vec4<f32>(apply_fog(lit,in.world),1.0);
}
