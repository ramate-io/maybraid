// A cell owns a glyph, a wash and a seeded particle count. All share one mesh.
// The same generated rune strokes appear on the HUD and in the world.
import package::pigment::{map_wash,map_pigment};
import package::runes::rune_distance;
import bevy_pbr::render::{
    mesh_functions::get_world_from_local,
    mesh_view_bindings::{view,globals},
    view_transformations::position_world_to_clip,
};

struct Cell {
    center: vec4<f32>,
    next: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<storage,read> cells: array<Cell>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> profile: vec4<f32>; // radius, stride, map ink, reserved

struct Input {
    @builtin(instance_index) instance: u32,
    @location(0) quad: vec3<f32>,
}
struct Brush {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Keep exact ink IDs across both triangles of a sprite.
    @location(1) @interpolate(flat) data: vec4<f32>,
}

fn seeds(i:u32) -> vec3<f32> {
    var h = vec3<u32>(i, i+3481u, i+9723u);
    h = (h ^ (h >> vec3<u32>(16u))) * 2246822519u;
    h = (h ^ (h >> vec3<u32>(13u))) * 3266489917u;
    return vec3<f32>(h >> vec3<u32>(8u)) * (1.0 / 16777216.0);
}

@vertex
fn vertex(input:Input) -> Brush {
    var out: Brush;
    let index=u32(input.quad.z+0.5);
    let stride=u32(profile.y);
    let cell=cells[index/stride];
    let id=index%stride;
    // Keep the glyph and 6 rim sparks intact, distributing the remaining
    // slots proportionally over plumes, connections and player motes.
    let band=(f32(id)-8.)/(profile.y-8.);
    let k=cell.center.w;
    let wet=k==1.;
    var p=cell.center.xyz;
    let actor=get_world_from_local(input.instance)[3].xyz;
    let t=globals.time;
    let phase=fract(dot(p.xz,vec2<f32>(0.427,0.791)))*6.283;
    let scale=sqrt(profile.x/60.);
    let rad=select(0.90,0.48,wet)*scale;
    let pixel=2.*length(p-view.world_position)/(view.viewport.w*view.clip_from_view[1][1]);
    let w=max(rad,pixel*select(11.,6.,wet));
    var size=vec2<f32>(w*1.08);
    var alpha=1.;
    var ink=0.;
    let corner=input.quad.xy;
    let right=view.world_from_view[0].xyz;
    let up=view.world_from_view[1].xyz;
    p.y+=0.075*sin(1.64*t+phase);
    if id==1u {
        size=vec2<f32>(w*2.45);
        ink=1.;
    }
    if id>=2u {
        ink=2.;
        let s=seeds(index);
        let a=s.x*6.283185;
        let roll=phase+t*select(0.82,-0.61,wet);
        let twist=a+roll;
        let f=fract(s.y+t*(0.085+0.078*s.z));
        let life=sin(3.141593*f);
        let b=s.z*s.z;
        var r=max(pixel*1.85,scale*(0.036+0.093*b*b));
        alpha=0.69+0.30*sin(a+2.1*t+phase);
        if id<8u {
            // Bright broken edge in the shape of the actual wax seal.
            let edge=select(1.-0.046*cos(twist*7.+0.18)-0.015*sin(twist*12.),
                1.-0.046*sin(twist*3.+phase)-0.035*cos(twist*5.),wet);
            p+=(right*cos(twist)-up*sin(twist))*w*(edge+0.11+0.43*s.y);
        } else if band<0.54 {
            // Winding volumes of pigment. The two loose helices lift off
            // the ground, drift sideways and fray into dust above each cell.
            let spin=roll+6.8*f+3.141593*f32(id%2u)+0.82*sin(a);
            let spread=scale*(0.72+2.18*f+0.76*s.z);
            let drift=vec3<f32>(0.64,0.,-0.32)*(f-0.4);
            p+=vec3<f32>(cos(spin),0.,sin(spin))*spread+drift;
            p.y+=(f-0.29)*(2.92+1.45*s.z)+0.31*sin(a+roll);
            alpha*=life;
            if band<0.11 {
                // Feathered washes scattered among the pinpoints.
                ink=3.;
                r=scale*(1.65+1.48*b);
                alpha*=0.58;
            }
        } else if band<0.77 {
            // Move beads along contiguous cells only. Isolated seals
            // instead spill a short luminous tail towards the ground.
            let arc=vec3<f32>(cos(twist),0.,sin(twist));
            if cell.next.w>0. {
                p=mix(cell.center.xyz,cell.next.xyz,f)+arc*scale*(0.17+0.55*s.z);
                p.y+=life*(0.26+0.35*sin(phase+5.*f+t))+0.11*sin(a);
            } else {
                p+=arc*scale*(0.28+0.8*f);
                p.y+=1.65*f-1.2;
            }
            alpha*=life;
        } else {
            // A fine veil in the player's immediate vicinity. Sample the
            // bearing of this cell, bending the drift around the silhouette.
            let ray=p-actor;
            let dir=ray.xz/max(0.01,length(ray.xz));
            let curl=0.34*sin(roll+4.*f)+0.64*(s.z-0.5);
            let heading=dir*cos(curl)+vec2<f32>(-dir.y,dir.x)*sin(curl);
            let dist=min(length(ray.xz),1.6+3.4*s.x);
            let xz=heading*(0.84+dist*f);
            let lift=(s.z-0.25)*3.38+0.38*sin(a+roll+3.2*f);
            p=actor+vec3<f32>(xz.x,lift,xz.y);
            r=0.013+0.028*s.y*s.y;
            alpha*=life*0.88;
            ink=4.;
            // A low haze in the land gaps, underneath the brighter dust.
            if id==stride-1u {
                p.y-=0.36;
                r=0.72+0.58*b;
                alpha*=0.27;
                ink=3.;
            }
        }
        size=select(vec2<f32>(r,r*1.14),vec2<f32>(r*1.22,r*0.91),ink==3.);
    }
    // A dense field can put seals directly between the shoulder camera
    // and the player. Fade that foreground layer, keeping flyovers intact.
    let eye=actor-view.world_position;
    let depth=dot(p-actor,eye)/max(0.001,length(eye));
    let foreground=1.-smoothstep(-1.35,-0.15,depth);
    alpha*=1.-foreground*(1.-smoothstep(5.,8.,length(eye)));
    alpha*=smoothstep(0.88,2.15,length(p-view.world_position));
    out.position=position_world_to_clip(p+(right*corner.x*size.x+up*corner.y*size.y));
    if k==0. || alpha<0.005 {out.position=vec4<f32>(2.,2.,2.,1.);}
    out.uv=corner*vec2<f32>(1.,-1.);
    out.data=vec4<f32>(k,ink,alpha,phase);
    return out;
}

fn stroke(d:f32,w:f32) -> f32 {
    return 1.-smoothstep(0.5*w,1.5*w,abs(d));
}
@fragment
fn fragment(in:Brush)->@location(0) vec4<f32> {
    let p=in.uv;
    let k=in.data.x;
    let wet=k==1.;
    let t=globals.time;
    let r=length(p);
    let a=atan2(p.y,p.x+0.00001);
    let warm=vec3<f32>(1.0,0.85,0.47);
    let deep=vec3<f32>(0.005,0.015,0.038);
    var glow=vec3<f32>(1.0,0.34,0.055);
    if wet {glow=vec3<f32>(0.068,0.75,0.82);}
    if k==3. {glow=vec3<f32>(0.08,0.91,0.49);}
    if k==8. {glow=vec3<f32>(1.,0.57,0.045);}
    if k==9. {glow=vec3<f32>(0.74,0.22,1.);}

    if in.data.y>3.5 {
        let pearl=mix(map_pigment(profile.z),warm,0.49);
        return vec4<f32>(pearl*2.6,in.data.z*(1.-smoothstep(0.06,1.,r)));
    }
    if in.data.y>2.5 {
        // Every plume carries the land pigment, even above a water cell.
        let swirl=sin(a*3.+in.data.w+0.52*t+r*4.);
        let veil=1.-smoothstep(0.05,1.,r*(1.+0.13*swirl));
        let tone=map_wash(profile.z,0.18+0.12*r+0.065*swirl);
        return vec4<f32>(tone,in.data.z*veil);
    }
    if in.data.y>1.5 {
        let ray=abs(p.x*p.y);
        let shape=max(1.-smoothstep(0.06,0.66,r),(1.-smoothstep(0.012,0.078,ray))*(1.-smoothstep(0.6,1.,r)));
        return vec4<f32>(mix(map_pigment(profile.z),warm,0.57)*2.9,max(shape,0.5*(1.-smoothstep(0.1,1.,r)))*in.data.z);
    }
    if in.data.y>0.5 {
        return vec4<f32>(glow*1.35,in.data.z*select(0.61,0.34,wet)*(1.-smoothstep(0.19,0.97,r)));
    }
    let q=p*1.08;
    let len=length(q);
    let pulse=0.5+0.5*sin(3.8*t+in.data.w);
    let light=pow(max(0.,1.-length(q+vec2<f32>(0.41,0.44))),5.);
    if wet {
        let shore=len+0.046*sin(a*3.+in.data.w)+0.035*cos(a*5.);
        if shore>1. {discard;}
        let tide=sin(shore*15.-a*2.+t*1.1);
        let sea=mix(deep,vec3<f32>(0.018,0.22,0.33),0.34+0.55*len);
        let wash=sea+glow*(0.33*stroke(tide-0.96,0.17)+1.28*stroke(shore-0.85,0.047));
        return vec4<f32>(wash+warm*light,0.84*in.data.z);
    }
    let edge=len+0.046*cos(a*7.+0.18)+0.015*sin(a*12.);
    if edge>1. {discard;}
    let letter=rune_distance(q*1.51,k);
    let wax=mix(vec3<f32>(0.79,0.05,0.014),glow,0.29);
    var stone=mix(deep,wax,1.-smoothstep(0.9,0.99,edge));
    stone=mix(stone,warm*(1.35+0.19*pulse-0.44*q.y),1.-smoothstep(0.67,0.74,len));
    stone=mix(stone,deep,stroke(letter,0.13));
    stone+=warm*stroke(edge-0.83,0.032)*(0.98+0.52*pulse);
    return vec4<f32>(stone+warm*light*0.55,in.data.z);
}
