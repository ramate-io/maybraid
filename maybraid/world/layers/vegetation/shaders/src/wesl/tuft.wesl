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
    return crown_surface(seed,flattened,lod,index,1.0,1.0);
}

fn crown_surface(seed:u32,flattened:bool,lod:u32,index:u32,body_scale:f32,fan_width:f32)->TuftVertex {
    if (index>=crown_vertices(lod)) {
        return TuftVertex(vec3<f32>(0.0),vec3<f32>(0.0,1.0,0.0),vec2<f32>(0.0),0u);
    }
    let sectors=crown_sectors(lod);
    let yaw=hash_u32_to_unit(seed^0x9e3779b9u)*6.2831853;
    var position:vec3<f32>;
    var uv:vec2<f32>;
    var group=0u;
    var normal_origin=vec3<f32>(0.0);
    if (index<sectors*12u) {
        // 0 bottom, 1/2 lower ring, 3/4 upper ring, 5 top.
        let v=array<u32,12>(0u,1u,2u,2u,1u,3u,2u,3u,4u,4u,3u,5u)[index%12u];
        if (v==0u) {
            position=vec3<f32>(0.08,-0.35,-0.05);
        } else if (v==5u) {
            position=vec3<f32>(0.12*cos(yaw),0.37,0.12*sin(yaw));
        } else {
            let upper=v>=3u;
            let spoke=(index/12u+((v-1u)%2u))%sectors;
            let turn=(f32(spoke)+select(0.0,0.46,upper))/f32(sectors);
            let angle=yaw+turn*6.2831853;
            let vigor=hash_u32_to_unit(seed^(spoke*747796405u)^select(0u,12345u,upper));
            normal_origin.y=0.13*(0.5-vigor);
            let radius=0.312+0.122*vigor;
            let height=select(-0.15,0.14,upper)+0.155*(vigor-0.5);
            position=vec3<f32>(cos(angle)*radius,height,sin(angle)*radius);
        }
        // The authored branch meets the lower pole in every band.
        if (v != 0u) { position *= body_scale; }
        uv=vec2<f32>(0.0,position.y+0.5);
    } else {
        // Eight uneven leaders persist through every band. Four companions
        // return in the middle band. Close up, each leader has a companion
        // and six also carry a shorter fork turning the other way.
        let fringe=index-sectors*12u;
        let stride=select(6u,12u,lod==0u);
        group=1u+fringe/stride;
        uv=tuft_parameter(select(2u,1u,lod==0u),fringe%stride);
        // Trim empty corners in geometry. Preserve the original brush
        // coordinates at every surviving point, including the full tips.
        uv.x *= fan_width;
        let branch=(group-1u)%8u;
        let fork=(group-1u)/8u;
        let vigor=hash_u32_to_unit(seed^(branch*747796405u));
        let angle=yaw+f32(branch)*2.399963+0.44*(vigor-0.5);
        let radial=vec3<f32>(cos(angle),0.0,sin(angle));
        let side=vec3<f32>(-radial.z,0.0,radial.x);
        let up=vec3<f32>(0.0,1.0,0.0);
        let lift=array<f32,8>(0.38,-0.32,0.62,-0.49,0.06,0.77,-0.68,0.23)[branch]
            +0.38*(vigor-0.5);
        let along=radial*(1.0-0.38*abs(lift))+up*lift;
        let handed=select(-1.0,1.0,branch%2u==0u);
        let spread=side*array<f32,3>(0.158,0.125,0.108)[fork]
            +up*(handed*array<f32,3>(0.079,-0.122,0.069)[fork]);
        let root=array<f32,3>(0.238,0.325,0.373)[fork];
        let reach=array<f32,3>(0.385,0.236,0.195)[fork]*(0.82+0.44*vigor);
        let sweep=side*(handed*array<f32,3>(0.05,-0.16,0.132)[fork])
            +up*array<f32,3>(0.0,0.084,-0.10)[fork];
        let arch=select(0.0,0.065*handed,lod==0u && fringe%3u==0u);
        position=along*(root+uv.y*reach)+sweep*uv.y+spread*uv.x+up*arch;
        // Give the bough one center for light and shade. Its small forks
        // turn away from the leader as they approach their tips.
        normal_origin=along*0.20;
    }
    let squash=select(1.0,0.76,flattened);
    let normal=normalize((position-normal_origin)*vec3<f32>(1.0,1.42/squash,1.0));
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
    let vigor=hash_u32_to_unit(seed^(spoke*7919u));
    let reach=0.60+0.14*vigor-f32(tier)*0.14;
    let lift=0.25-0.18*vigor+f32(tier)*0.06;
    let along=normalize(radial*reach+vec3<f32>(0.0,lift,0.0));
    let facing=normalize(cross(side,along));
    let roll=select(-0.52,0.52,(spoke%2u)==0u);
    let across=side*cos(roll)+facing*sin(roll);
    let plane=facing*cos(roll)-side*sin(roll);
    let uv=tuft_parameter(lod,index%per_lobe);
    let t=uv.y;
    let arch=sin(t*3.14159265);
    let root=vec3<f32>(0.0,-0.50+f32(tier)*0.38,0.0)+radial*0.035;
    let width=(0.31-f32(tier)*0.047)*(1.0-0.39*t);
    let position=root+radial*(reach*t)+vec3<f32>(0.0,lift*t,0.0)
        +across*(uv.x*width)+plane*(0.055*arch);
    let normal=normalize(plane-along*(0.12*cos(t*3.14159265))-across*(uv.x*0.08));
    return TuftVertex(position,normal,uv,spoke);
}
