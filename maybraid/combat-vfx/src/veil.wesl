// Three tapered ink strokes share a footpoint. The small arc hugs the floor,
// the other two gather around the figure and loosen into the same wind.
import bevy_pbr::render::{
    mesh_functions::{get_tag, get_world_from_local},
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

struct Brush {
    @builtin(instance_index) instance: u32,
    @location(0) stroke: vec3<f32>,
}
struct Paint {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec3<f32>,
    @location(1) color: vec4<f32>,
}

fn path(s: f32, i: f32, t: f32, phase: f32) -> vec3<f32> {
    let foot = i == 2.;
    let rise = smoothstep(.08,.65,t);
    let release = smoothstep(.29,1.,t);
    let y = .054 + .05*i + s*(.22+rise*(.86-.19*i)) + release*.83;
    let a = phase + i*2.49 + s*4.6 + t*3.72;
    let radius = (.53+.11*i)*(1.-.66*smoothstep(.05,.92,y));
    let drift = y*y*.25 + .14*sin(y*5.-t*4.)*rise;
    let bow = vec3<f32>(radius*cos(a)+drift,y,radius*sin(a)+.14*y);
    let sweep = vec3<f32>(.72*cos(a),.044+.13*s+.26*rise,.67*sin(a));
    return select(bow,sweep,foot);
}

@vertex
fn vertex(v: Brush) -> Paint {
    let model = get_world_from_local(v.instance);
    let tag = get_tag(v.instance);
    let arrival = (tag >> 31u) != 0u;
    let clock = f32((tag >> 16u) & 32767u)/32767.;
    let dye = vec3<f32>(f32(tag & 15u),f32((tag >> 4u)&15u),f32((tag >> 8u)&15u))/15.;
    let strength = f32((tag >> 12u)&15u)/8.;
    let phase = fract(dot(model[3].xz,vec2<f32>(.731,.463)))*6.283;
    let s = v.stroke.x;
    let i = v.stroke.z;
    let t = select(clock, .78*(1.-clock),arrival);
    let center = path(s,i,t,phase);
    // Pinch the stroke at foreshortened turns. Bounding the half-width
    // below the local radius of curvature keeps the edges from folding.
    let before = path(s-.02,i,t,phase);
    let after = path(s+.02,i,t,phase);
    let tangent = after-before;
    let across = cross(view.world_from_view[2].xyz,tangent);
    let normal = across*inverseSqrt(max(dot(across,across),.0000001));
    let taper = max(0.,sin(3.14159*s));
    let radius = .25*dot(across,across)/max(length(before+after-2.*center),.00001);
    let brush = select(.184-.046*i,.079,i==2.)*taper*(.84+.16*sin(s*12.+i-t*6.));
    let width = min(brush,.80*radius);
    let world = model * vec4<f32>(center+normal*width*v.stroke.y,1.);
    let envelope = smoothstep(0.,.11,clock)*(1.-smoothstep(.44,1.,clock));
    let lift = select(1.,1.-smoothstep(.28,.62,t),i==2.);
    var out: Paint;
    out.clip = position_world_to_clip(world.xyz);
    out.uv = vec3<f32>(s,v.stroke.y,t);
    out.color = vec4<f32>(mix(vec3<f32>(.045,.18,.15)+dye*.23,vec3<f32>(1.,.55,.20),select(0.,.83,i==1.)),strength*envelope*lift*taper);
    return out;
}

@fragment
fn fragment(v: Paint) -> @location(0) vec4<f32> {
    let s = v.uv.x;
    let y = v.uv.y + .06*sin(22.*s-6.*v.uv.z) + .022*sin(s*59.);
    let wash = 1.-smoothstep(.16,.95,abs(y));
    let edge = 1.-smoothstep(.008,.154,abs(y+.28+.08*sin(s*13.)));
    let feather = (1.-smoothstep(.015,.092,abs(y-.50+.13*sin(s*17.))))*smoothstep(.2,.8,s);
    let light = vec3<f32>(1.56,1.19,.74);
    let pigment = mix(v.color.rgb,light,.88*edge+.6*feather);
    return vec4<f32>(pigment,clamp(v.color.a*(.60*wash+.27*edge+.45*feather),0.,1.));
}
