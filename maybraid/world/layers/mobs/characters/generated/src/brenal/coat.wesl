import bevy_pbr::render::{mesh_functions, view_transformations::position_world_to_clip};

// World-space feet and scale, +Z heading and stride, velocity and seed,
// support plane and hit envelope, fixed seconds / grounded / tick / HP.
struct Member {
    feet: vec4<f32>,
    heading: vec4<f32>,
    velocity: vec4<f32>,
    support: vec4<f32>,
    state: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<storage, read> pack: array<Member>;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    @location(1) pigment: vec4<f32>,
    @location(2) weights: vec4<f32>,
}

struct Painted {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec3<f32>,
}

fn bend(p: vec2<f32>, pivot: vec2<f32>, angle: f32) -> vec2<f32> {
    let d = p - pivot;
    return pivot + vec2<f32>(d.x*cos(angle)-d.y*sin(angle),d.x*sin(angle)+d.y*cos(angle));
}

// At strike the forefoot is ahead. Diagonals pair at trot. The two
// forelegs lead the haunches in a shorter, gathered gallop.
fn pose(v: Vertex, m: Member) -> vec3<f32> {
    let bind = v.position;
    let seed = m.velocity.w;
    let t = m.state.x + seed*17.;
    let hit = m.support.w;
    let grounded = m.state.y;
    let speed = length(m.velocity.xz)/m.feet.w;
    let run = smoothstep(1.4,3.5,speed);
    let moving = smoothstep(0.02,0.66,speed)*grounded;
    let fore = step(0.,bind.z);
    let side = step(0.,bind.x);
    let cycle = (m.heading.w+seed)*6.2831853;
    let phase = cycle + 3.14159265*fore + side*mix(3.14159265,0.77,run);
    let lift = max(0.,-sin(phase));
    let strain = moving*(1.-0.3*hit);
    let air = 1.-grounded;
    let swing = cos(phase)*strain*mix(0.39,0.57,run);
    let flex = (lift*strain*(0.49+0.33*run)+air*0.5)*mix(-1.,1.,fore);
    let hip = vec2<f32>(mix(.536,.485,fore),mix(-.30,.30,fore));
    let knee = vec2<f32>(.241,hip.y+mix(.028,-.017,fore));
    let shin = bend(bind.yz,knee,flex);
    let limb = bend(mix(bind.yz,shin,v.weights.y),hip,-swing-flex*.48);
    var p = vec3<f32>(bind.x,mix(bind.yz,limb,v.weights.x));
    let body = smoothstep(.04,.43,bind.y);
    let breath = sin(3.3*t)*.008;
    let bounce = .036*strain*sin(cycle*2.+.1) + breath - .091*hit;
    p.y += body*bounce;
    p.y += v.weights.x*(lift*strain*.086 + .067*air);
    p.z += body*(.034*run*sin(cycle)*bind.z - .052*hit);
    p.x *= 0.91+.18*seed+.015*sin(3.3*t)*body;
    let nod = -.028*sin(t*2.5) + .13*strain + hit*.29;
    let neck = bend(p.yz,vec2<f32>(.52,.34),nod);
    p = vec3<f32>(p.x,mix(p.yz,neck,v.weights.z));
    p.x += v.weights.z*(p.z-.34)*.24*sin(1.45*t)*(1.-moving);
    p.z += v.weights.z*smoothstep(.8,.97,bind.y)*(.065*sin(7.*t+side*2.)-.18*hit);
    p.x += v.weights.w*(.14*sin(3.1*t+bind.z*4.)+.09*sin(cycle)*moving);
    p.y += v.weights.w*(.068*cos(2.7*t)-.19*run-.12*hit);
    return p;
}

@vertex
fn vertex(v: Vertex) -> Painted {
    let i = mesh_functions::get_tag(v.instance) + u32(v.pigment.w);
    let m = pack[i];
    var out: Painted;
    if m.feet.w <= 0. {
        out.clip = vec4<f32>(0.,0.,-1.,1.);
        out.color = vec3<f32>(0.);
        return out;
    }
    let local = pose(v,m)*m.feet.w;
    let up = m.support.xyz;
    let right = normalize(cross(up,m.heading.xyz));
    let fwd = cross(right,up);
    let world = m.feet.xyz + right*local.x + up*local.y + fwd*local.z;
    out.clip = position_world_to_clip(world);
    let wash = mix(vec3<f32>(.84,.91,1.10),vec3<f32>(1.16,1.,.83),m.velocity.w);
    let warm = vec3<f32>(.26,.059,.016)*m.support.w;
    out.color = v.pigment.rgb*wash*(.86+.14*m.state.w)+warm;
    return out;
}

@fragment
fn fragment(v: Painted) -> @location(0) vec4<f32> {
    return vec4<f32>(v.color,1.);
}
