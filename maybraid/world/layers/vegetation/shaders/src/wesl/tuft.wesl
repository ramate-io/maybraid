//! Closed broadleaf body with a nested fringe, or tiered conifer sprays.
//! Coordinates fit [-1,1]^3 before the caller applies its authored affine frame.
import vegetation_shaders::wesl::hash::hash_u32_to_unit;

struct TuftVertex {
    position: vec3<f32>,
    normal: vec3<f32>,
    // x: signed width, y: position from attached root to tapered tip.
    uv: vec2<f32>,
    group_id: u32,
}

fn tuft_triangles(lod:u32)->u32 {
    return select(select(8u,4u,lod==1u),2u,lod>=2u);
}

fn tuft_parameter(lod:u32,index:u32)->vec2<f32> {
    let perimeter=array<vec2<f32>,8>(
        vec2<f32>(0.0,0.0),vec2<f32>(0.72,0.20),
        vec2<f32>(1.0,0.48),vec2<f32>(0.62,0.79),
        vec2<f32>(0.0,1.0),vec2<f32>(-0.58,0.79),
        vec2<f32>(-0.86,0.48),vec2<f32>(-0.64,0.20));
    let corner=index%3u;
    if (lod>=2u) {
        let corners=array<u32,6>(0u,2u,4u,0u,4u,6u);
        return perimeter[corners[index%6u]];
    }
    if (corner==0u) { return vec2<f32>(0.0,0.48); }
    let step=select(1u,2u,lod==1u);
    let edge=(index/3u)*step;
    return perimeter[(edge+select(0u,step,corner==2u))%8u];
}

// Four triangles per sector connect a staggered pair of rings and two
// offset poles. Vertex zero is the lower pole in every detail band.
fn crown_sectors(lod:u32)->u32 {
    return select(select(10u,7u,lod==1u),6u,lod>=2u);
}

fn crown_vertices(lod:u32)->u32 {
    let sprays=select(select(22u,12u,lod==1u),8u,lod>=2u);
    return crown_sectors(lod)*12u+sprays*select(6u,12u,lod==0u);
}

fn tuft_vertex(seed:u32,flattened:bool,lod:u32,index:u32)->TuftVertex {
    if (index>=crown_vertices(lod)) {
        return TuftVertex(vec3<f32>(0.0),vec3<f32>(0.0,1.0,0.0),vec2<f32>(0.0),0u);
    }
    let sectors=crown_sectors(lod);
    let yaw=hash_u32_to_unit(seed^0x9e3779b9u)*6.2831853;
    var position:vec3<f32>;
    var uv:vec2<f32>;
    var group=0u;
    if (index<sectors*12u) {
        // 0 bottom, 1/2 lower ring, 3/4 upper ring, 5 top.
        let v=array<u32,12>(0u,1u,2u,2u,1u,3u,2u,3u,4u,4u,3u,5u)[index%12u];
        if (v==0u) {
            position=vec3<f32>(0.08,-0.35,-0.05);
        } else if (v==5u) {
            position=vec3<f32>(-0.09,0.37,0.07);
        } else {
            let upper=v>=3u;
            let spoke=(index/12u+((v-1u)%2u))%sectors;
            let turn=(f32(spoke)+select(0.0,0.46,upper))/f32(sectors);
            let angle=yaw+turn*6.2831853;
            let vigor=hash_u32_to_unit(seed^(spoke*747796405u)^select(0u,12345u,upper));
            let radius=0.33+0.095*vigor;
            let height=select(-0.15,0.14,upper)+0.11*(vigor-0.5);
            position=vec3<f32>(cos(angle)*radius,height,sin(angle)*radius);
        }
        uv=vec2<f32>(0.0,position.y+0.5);
    } else {
        // A prefix of the same spiralling boughs survives at distance.
        // The middle and far fans share the four corners of the arched fan.
        let fringe=index-sectors*12u;
        let stride=select(6u,12u,lod==0u);
        group=1u+fringe/stride;
        uv=tuft_parameter(select(2u,1u,lod==0u),fringe%stride);
        let angle=yaw+f32(group)*2.399963;
        let radial=vec3<f32>(cos(angle),0.0,sin(angle));
        let side=vec3<f32>(-radial.z,0.0,radial.x);
        let vigor=hash_u32_to_unit(seed^(group*747796405u));
        let lift=fract(f32(group)*0.41421356+0.37*vigor)-0.5;
        let reach=0.274+0.10*vigor-0.20*abs(lift);
        let spread=side*(0.13+0.05*vigor)+vec3<f32>(0.0,select(-0.08,0.08,group%2u==0u),0.0);
        let arch=select(0.0,0.045,lod==0u && fringe%3u==0u);
        position=radial*(0.286+uv.y*reach)+spread*uv.x
            +vec3<f32>(0.0,lift*(0.37+0.44*uv.y)+arch,0.0);
    }
    let squash=select(1.0,0.76,flattened);
    let normal=normalize(position*vec3<f32>(1.0,1.42/squash,1.0));
    position.y*=squash;
    return TuftVertex(position,normal,uv,group);
}

// Three spatially staggered needle tiers around an authored branch-aligned Y
// axis. Eighteen persistent sprays retain full volume at every detail band.
// Uses the full 432/216/108 slots in the common template.
fn conifer_tuft_vertex(seed:u32,lod:u32,index:u32)->TuftVertex {
    let per_lobe=tuft_triangles(lod)*3u;
    let lobe=index/per_lobe;
    if (lobe>=18u) {
        return TuftVertex(vec3<f32>(0.0),vec3<f32>(0.0,1.0,0.0),vec2<f32>(0.0),0u);
    }
    let tier=lobe/6u;
    let spoke=lobe%6u;
    let angle=f32(spoke)*1.04719755+f32(tier)*0.43+hash_u32_to_unit(seed)*6.2831853;
    let radial=vec3<f32>(cos(angle),0.0,sin(angle));
    let side=vec3<f32>(-sin(angle),0.0,cos(angle));
    let reach=0.66-f32(tier)*0.15;
    let lift=0.20+f32(tier)*0.04;
    let along=normalize(radial*reach+vec3<f32>(0.0,lift,0.0));
    let facing=normalize(cross(side,along));
    let roll=select(-0.52,0.52,(spoke%2u)==0u);
    let across=side*cos(roll)+facing*sin(roll);
    let plane=facing*cos(roll)-side*sin(roll);
    let uv=tuft_parameter(lod,index%per_lobe);
    let t=uv.y;
    let arch=sin(t*3.14159265);
    let root=vec3<f32>(0.0,-0.50+f32(tier)*0.38,0.0)+radial*0.035;
    let width=(0.20-f32(tier)*0.03)*(1.0-0.45*t);
    let position=root+radial*(reach*t)+vec3<f32>(0.0,lift*t,0.0)
        +across*(uv.x*width)+plane*(0.055*arch);
    let normal=normalize(plane-along*(0.12*cos(t*3.14159265))-across*(uv.x*0.08));
    return TuftVertex(position,normal,uv,spoke);
}
