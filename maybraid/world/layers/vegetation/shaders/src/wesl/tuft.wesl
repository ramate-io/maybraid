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

fn tuft_yaw(p:vec3<f32>,angle:f32)->vec3<f32> {
    return vec3<f32>(p.x*cos(angle)-p.z*sin(angle),p.y,p.x*sin(angle)+p.z*cos(angle));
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
    // Unequal parent axes grow broad overlapping fans from the same interior.
    // Their rolled surfaces supply crown volume rather than detached islands.
    let centers=array<vec3<f32>,6>(
        vec3<f32>(-0.31,0.16,-0.23),vec3<f32>(0.28,0.22,-0.18),
        vec3<f32>(-0.08,-0.03,0.30),vec3<f32>(0.28,-0.20,0.20),
        vec3<f32>(-0.30,-0.24,0.08),vec3<f32>(0.0,0.38,0.04));
    let parent_axes=array<vec3<f32>,6>(
        vec3<f32>(-0.86,0.24,0.34),vec3<f32>(0.68,0.31,-0.52),
        vec3<f32>(0.48,-0.18,0.86),vec3<f32>(0.71,-0.28,0.48),
        vec3<f32>(-0.61,0.15,-0.73),vec3<f32>(-0.27,0.15,-0.94));
    let group_scale=array<f32,6>(1.0,0.87,0.94,0.78,0.89,0.74);
    let group_seed=seed^(group*747796405u);
    let axis=normalize(parent_axes[group]);
    let side=normalize(cross(vec3<f32>(0.0,1.0,0.0),axis));
    let fork=array<f32,3>(-0.66,0.18,0.79);
    let rises=array<f32,3>(0.23,-0.20,0.08);
    let along=normalize(axis+side*fork[child]+vec3<f32>(0.0,rises[child],0.0));
    let base_across=normalize(cross(along,vec3<f32>(0.0,1.0,0.0)));
    let base_facing=normalize(cross(base_across,along));
    // Roll the children around their parent gesture so the assembly presents
    // broad leafy surfaces from ground level as well as from above.
    let rolls=array<f32,3>(-0.85,0.12,0.95);
    let roll_seed=group_seed^(child*2891336453u)^0xa511e9b3u;
    let roll=rolls[child]+(hash_u32_to_unit(roll_seed)-0.5)*0.24;
    let across=base_across*cos(roll)+base_facing*sin(roll);
    let facing=base_facing*cos(roll)-base_across*sin(roll);
    let child_scale=array<f32,3>(1.0,0.86,0.72);
    let scale=group_scale[group]*child_scale[child];
    let root=centers[group]*0.5+axis*(f32(child)*0.04-0.14)
        +side*select(-0.018,0.015,child==1u);
    let length=mix(0.60,0.70,hash_u32_to_unit(group_seed+11u))*scale;
    let width=mix(0.30,0.36,hash_u32_to_unit(group_seed+29u))*scale;
    let uv=tuft_parameter(lod,index%per_lobe);
    let t=uv.y;
    let arch=sin(t*3.14159265);
    let camber=0.075*scale;
    let sweep=0.026*scale;
    var position=root+along*(length*t)+across*(uv.x*width+sweep*arch)
        +facing*(camber*arch*(1.0-0.28*uv.x*uv.x));
    // Smooth normals share the parent gesture instead of exposing triangle fans.
    let slope=camber*3.14159265*cos(t*3.14159265)/max(length,0.01);
    var normal=normalize(facing-along*slope-across*(uv.x*0.12));
    // Group normals paint a bough as a broad plane, while the rolled geometry
    // still supplies volume and a rough silhouette from every viewpoint.
    // Keep each child's roll: pulling all normals toward world-up would make
    // the lower crown shade edge-on from a ground-level camera.
    normal=normalize(mix(normal,facing,0.42));
    let yaw=hash_u32_to_unit(seed^0x9e3779b9u)*6.2831853;
    position=tuft_yaw(position*1.18,yaw);
    normal=tuft_yaw(normal,yaw);
    let squash=select(1.0,0.76,flattened);
    position.y*=squash;
    normal=normalize(vec3<f32>(normal.x,normal.y/squash,normal.z));
    return TuftVertex(position,normal,uv,group);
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
