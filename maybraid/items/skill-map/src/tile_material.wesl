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
    var pigment = vec3<f32>(0.68,0.21,0.102);
    var jewel = vec3<f32>(0.98,0.14,0.027);
    var petals = 6.0;
    if k == 5.0 || k == 3.0 {
        pigment=vec3<f32>(0.34,0.49,0.30);
        jewel=vec3<f32>(0.008,0.81,0.55);
        petals=4.0;
    } else if k == 6.0 || k == 8.0 {
        pigment=vec3<f32>(0.69,0.398,0.111);
        jewel=vec3<f32>(1.0,0.57,0.045);
        petals=8.0;
    } else if k == 7.0 || k == 9.0 {
        pigment=vec3<f32>(0.37,0.22,0.54);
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
    var ground=mix(ink,pigment,0.14+grain+0.09*wave);
    ground=mix(ground,brass,saturate(veins*0.23+ridge*0.08));

    return vec4<f32>(ground,mix(1.0,0.27,saturate(material.style.w*1.85)));
}
