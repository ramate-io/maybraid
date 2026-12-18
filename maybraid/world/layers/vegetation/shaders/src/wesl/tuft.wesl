//! Fixed-depth leafy assembly: six unequal parent axes, three curved lobes each.
//! Broad curved fans overlap through a shared interior while unequal tips keep
//! the crown edge irregular. All dominant landmarks persist across LOD.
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

fn tuft_vertex(seed:u32,flattened:bool,lod:u32,index:u32)->TuftVertex {
    let per_lobe=tuft_triangles(lod)*3u;
    let lobe=index/per_lobe;
    if (lobe>=18u) {
        return TuftVertex(vec3<f32>(0.0),vec3<f32>(0.0,1.0,0.0),vec2<f32>(0.0),0u);
    }
    let group=lobe/3u;
    let child=lobe%3u;
    // Each bough has a wide crossing fan and two shorter sprays. Precomputed
    // rolls in the radial frame avoid building a second frame for each spray.
    let angles=array<f32,6>(0.0,1.09,2.14,3.38,4.12,5.33);
    let lifts=array<f32,6>(0.38,-0.28,0.64,-0.58,0.22,-0.09);
    let group_seed=seed^(group*747796405u);
    let angle=angles[group]+hash_u32_to_unit(seed^0x9e3779b9u)*6.2831853;
    let radial=vec3<f32>(cos(angle),0.0,sin(angle));
    let side=vec3<f32>(-radial.z,0.0,radial.x);
    let up=vec3<f32>(0.0,1.0,0.0);
    let uv=tuft_parameter(lod,index%per_lobe);
    let vigor=0.85+0.22*hash_u32_to_unit(group_seed);
    let bend=4.0*uv.y*(1.0-uv.y);
    let along=radial+up*lifts[group];
    let root=along*array<f32,3>(-0.25,0.035,0.10)[child];
    let reach=along*array<f32,3>(0.91,0.72,0.54)[child]
        +side*array<f32,3>(0.0,-0.28,0.31)[child]
        +up*array<f32,3>(0.0,-0.09,0.17)[child];
    let across=side*array<f32,3>(0.35,0.25,0.12)[child]
        +up*array<f32,3>(-0.32,0.15,0.23)[child];
    let camber=up*array<f32,3>(0.07,-0.07,0.08)[child];
    var position=root+(reach*uv.y+across*uv.x+camber*bend)*vigor;
    // A single outward normal field for the whole bough keeps adjacent
    // strokes in the same light, including the backs of crossing fans.
    var normal=position+along*0.32+up*(bend*0.09);
    let squash=select(1.0,0.76,flattened);
    position.y*=squash;
    normal.y/=squash;
    return TuftVertex(position,normalize(normal),uv,group);
}

// Three spatially staggered needle tiers around an authored branch-aligned Y
// axis. Eighteen persistent sprays retain full volume at every detail band.
// Fits the same unit bounds and 432/216/108 slots as the broadleaf assembly.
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
