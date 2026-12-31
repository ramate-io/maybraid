import package::pigment::map_wash;
import package::runes::rune_distance;
// Cartographic tile material. All coordinates use the collision grid.
import bevy_sprite_render::mesh2d::functions as mesh_functions;
import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import bevy_sprite_render::mesh2d::view_bindings::view;
import bevy_sprite_render::mesh2d::view_bindings::globals;

struct TileParams {
    // rgb + unused
    tint: vec4<f32>,
    // x kind, y intensity, z seed, w overlay blend (0 opaque tiles, 1 translucent glass)
    style: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> material: TileParams;

fn hash12(p: vec2<f32>) -> f32 {
    let p3 = fract(vec3<f32>(p.x, p.y, p.x) * vec3<f32>(0.1031, 0.1030, 0.0973));
    let d = p3 + vec3<f32>(dot(p3, p3.yzx + 33.33));
    return fract((d.x + d.y) * d.z);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f0 = fract(p);
    let f = f0 * f0 * f0 * (f0 * (f0 * 6.0 - 15.0) + 10.0);
    let a = hash12(i);
    let b = hash12(i + vec2<f32>(1.0, 0.0));
    let c = hash12(i + vec2<f32>(0.0, 1.0));
    let d = hash12(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @if(VERTEX_POSITIONS)
    @location(0) position: vec3<f32>,
    @if(VERTEX_NORMALS)
    @location(1) normal: vec3<f32>,
    @if(VERTEX_UVS)
    @location(2) uv: vec2<f32>,
    @if(VERTEX_TANGENTS)
    @location(3) tangent: vec4<f32>,
    @if(VERTEX_COLORS)
    @location(4) color: vec4<f32>,
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    @if(VERTEX_UVS)
    out.uv = vertex.uv;
    @if(VERTEX_POSITIONS)
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    @if(VERTEX_POSITIONS)
    var world_pos = mesh_functions::mesh2d_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    );
    @if(VERTEX_POSITIONS)
    out.world_position = world_pos;
    @if(VERTEX_POSITIONS)
    out.position = mesh_functions::mesh2d_position_world_to_clip(world_pos);
    @if(VERTEX_NORMALS)
    out.world_normal = mesh_functions::mesh2d_normal_local_to_world(
        vertex.normal,
        vertex.instance_index,
    );
    @if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh2d_tangent_local_to_world(
        world_from_local,
        vertex.tangent,
    );
    @if(VERTEX_COLORS)
    out.color = vertex.color;
    return out;
}

// The cells stay on the exact collision grid. Only the pigment moves.
fn stroke(d: f32, width: f32) -> f32 {
    return 1.0 - smoothstep(width*0.6,width*1.35,abs(d));
}


@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let k = material.style.x;
    let uv = in.uv;
    let p = uv*2.0-1.0;
    let d = abs(p);
    let side = max(d.x,d.y);
    let w = in.world_position.xy;
    let t = globals.time;
    let paper = vec3<f32>(1.0,0.83,0.49);
    let ink = vec3<f32>(0.008,0.026,0.039);
    let grain = value_noise(w*1.54)*0.092 + value_noise(w*0.14)*0.21;
    let water = k == 1.0;
    let cursor = k == 4.0;
    let power = k == 2.0 || k == 3.0 || k >= 8.0;
    if cursor {
        let r = length(p);
        return vec4<f32>(mix(ink,paper,max(stroke(r-0.69,0.12),1.0-smoothstep(0.31,0.40,r))),1.0);
    }
    if water {
        // A pool is a round obstacle in map space. Concentric currents
        // and a single foam edge distinguish it from a claimable pearl.
        let angle=atan2(p.y,p.x+0.00001);
        let r=length(p);
        let shore=r+0.046*sin(angle*3.0+w.x*0.09)+0.035*cos(angle*5.0);
        if shore>0.99 { discard; }
        let tide = sin(shore*15.0-angle*2.0+t*1.1);
        let sea = mix(vec3<f32>(0.005,0.052,0.11),vec3<f32>(0.025,0.245,0.32),0.14+0.42*shore+grain);
        let foam=stroke(shore-0.86,0.038)+0.38*stroke(tide-0.96,0.15);
        return vec4<f32>(sea+foam*vec3<f32>(0.13,0.37,0.40),1.0-smoothstep(0.90,0.99,shore));
    }
    var jewel = vec3<f32>(0.98,0.14,0.027);
    var petals = 6.0;
    if k == 5.0 || k == 3.0 {
        jewel=vec3<f32>(0.008,0.81,0.55);
        petals=4.0;
    } else if k == 6.0 || k == 8.0 {
        jewel=vec3<f32>(1.0,0.57,0.045);
        petals=8.0;
    } else if k == 7.0 || k == 9.0 {
        jewel=vec3<f32>(0.7,0.23,1.0);
        petals=10.0;
    }
    if power {
        let pulse=0.5+0.5*sin(3.8*t);
        let theta=atan2(p.y,p.x+0.00001);
        let radius=length(p)+0.046*cos(theta*7.0+0.18)+0.015*sin(theta*12.0);
        if radius>1.0 {discard;}
        // An uneven vermilion seal, bright face, inked map inscription.
        let letter=rune_distance(p*1.51,k);
        let wax=mix(vec3<f32>(0.66,0.047,0.016),jewel,0.25);
        var stone=mix(ink,wax,1.0-smoothstep(0.89,0.96,radius));
        stone=mix(stone,vec3<f32>(1.0,0.87,0.55)+0.20*pulse,1.0-smoothstep(0.66,0.73,length(p)));
        stone=mix(stone,ink,stroke(letter,0.117));
        stone+=paper*stroke(radius-0.83,0.024)*(0.44+0.48*pulse);
        return vec4<f32>(stone,1.0-smoothstep(0.965,1.0,radius));
    }
    // Flowing bands are evaluated in world space across every land seam.
    let radius=length(w);
    let theta=atan2(w.y,w.x+0.00001);
    let wave=cos(theta*petals+0.026*radius);
    let offset=radius+min(10.0,radius*0.36)*wave+1.8*sin(radius*0.09-3.0*theta);
    let contour=abs(fract(offset/18.0)-0.5);
    let veins=stroke(contour-0.18,0.032)+0.43*stroke(contour-0.285,0.018);
    let ridge=stroke(sin(theta*petals*0.5+radius*0.016),0.075);
    let brass=vec3<f32>(0.93,0.65,0.31);
    var ground=map_wash(k,0.14+grain+0.09*wave);
    ground=mix(ground,brass,saturate(veins*0.23+ridge*0.08));

    return vec4<f32>(ground,mix(1.0,0.27,saturate(material.style.w*1.85)));
}
