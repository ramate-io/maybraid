//! Analytic rachis and pinnate leaflets. CPU supplies one frame and curve per frond.
import vegetation_tree_field::shaders::layout::{LeafDescriptor, PlantDescriptor};
import vegetation_tree_field::shaders::authored::authored_wind;
import vegetation_tree_field::shaders::foliage_kits::KitVertex;

fn palm_spine(leaf: LeafDescriptor,t: f32) -> vec3<f32> {
    return leaf.origin+leaf.axis_x*(leaf.size_m*t)
        +leaf.axis_y*(4.0*leaf.shape*t*(1.0-t)-leaf.flutter*t*t);
}

fn palm_right(leaf: LeafDescriptor,t: f32) -> vec3<f32> {
    return leaf.axis_z*cos(leaf.twist*t)+leaf.axis_y*sin(leaf.twist*t);
}

fn palm_random(seed: u32) -> f32 {
    var bits=seed;
    bits=(bits^(bits>>16u))*2246822519u;
    bits=(bits^(bits>>13u))*3266489917u;
    return f32((bits^(bits>>16u))&65535u)/65535.0;
}

fn palm_deform(rest: vec3<f32>,leaf: LeafDescriptor,plant: PlantDescriptor,t: f32,wind: vec2<f32>,time:f32,strength:f32) -> vec3<f32> {
    let flutter=sin(time*2.1+f32(leaf.leaf_id)*0.37+t*4.0)*strength*0.1*t*t;
    return authored_wind(rest,plant,wind)+normalize(leaf.axis_y)*flutter;
}

// One far template (120 vertices) carries ten folded, tapering leaves.
// Alternate high and low tips around the crown to keep its silhouette open.
fn palm_fan_vertex(plant: PlantDescriptor, index: u32, wind: vec2<f32>) -> KitVertex {
    let i = index / 12u;
    let angle = f32(i)*2.399963 + palm_random(plant.seed)*6.283185;
    let dir = vec3<f32>(cos(angle),0.0,sin(angle));
    let side = vec3<f32>(-dir.z,0.0,dir.x);
    let up = vec3<f32>(0.0,1.0,0.0);
    let outer = i < 6u;
    let axis = dir*select(0.48,0.91,outer);
    let tip = axis + up*select(0.88,0.04,outer);
    let ridge = axis*0.53 + up*select(0.48,0.25,outer);
    let wing = ridge + side*select(-0.19,0.19,index%12u>=6u) - up*0.13;
    let pt = array<vec3<f32>,4>(-up*0.7,wing,ridge,tip)[array<u32,6>(0u,1u,2u,2u,1u,3u)[index%6u]];
    let half_size = (plant.aabb_max-plant.aabb_min)*0.5;
    let rest = plant.aabb_min + half_size*(pt+1.0);
    return KitVertex(authored_wind(rest,plant,wind),normalize(up+dir*0.7));
}

fn palm_vertex(leaf: LeafDescriptor,plant: PlantDescriptor,lod:u32,index:u32,wind:vec2<f32>,time:f32,strength:f32)->KitVertex {
    let segments=select(select(8u,6u,lod==1u),4u,lod==2u);
    let max_pairs=select(select(32u,16u,lod==1u),8u,lod==2u);
    let pairs=min(u32(leaf.density_rank+0.5),max_pairs);
    var positions:array<vec3<f32>,3>;
    var ts:array<f32,3>;
    var attachment_shift=vec3<f32>(0.0);
    if (index<segments*6u) {
        let segment=index/6u;
        let tri=(index%6u)/3u;
        let t0=f32(segment)/f32(segments);
        let t1=f32(segment+1u)/f32(segments);
        let width=max(leaf.fold*0.035,leaf.size_m*0.0015);
        let a=palm_spine(leaf,t0)-palm_right(leaf,t0)*width*(1.0-t0*0.85);
        let b=palm_spine(leaf,t0)+palm_right(leaf,t0)*width*(1.0-t0*0.85);
        let c=palm_spine(leaf,t1)-palm_right(leaf,t1)*width*(1.0-t1*0.85);
        let d=palm_spine(leaf,t1)+palm_right(leaf,t1)*width*(1.0-t1*0.85);
        if (tri==0u) { positions=array<vec3<f32>,3>(a,c,b);ts=array<f32,3>(t0,t1,t0); }
        else { positions=array<vec3<f32>,3>(b,c,d);ts=array<f32,3>(t0,t1,t1); }
    } else {
        let blade_index=index-segments*6u;
        let item=blade_index/12u;
        if (item>=pairs || pairs<2u) { return KitVertex(leaf.origin,normalize(leaf.axis_y)); }
        let side_index=(blade_index%12u)/6u;
        let side=select(-1.0,1.0,side_index==1u);
        // Select stable source pairs over the full rachis, including far detail.
        let source_pairs=u32(leaf.density_rank+0.5);
        let source_item=min((item*source_pairs+pairs/2u)/pairs,source_pairs-1u);
        // Adjacent leaflets share a restrained gesture instead of scattering
        // independent needles. The silhouette reads as a few swept feather groups.
        let group=source_item/2u;
        let seed=plant.seed^(leaf.leaf_id*747796405u)^(group*2891336453u);
        let t=(f32(source_item)+0.5+(palm_random(seed)-0.5)*0.06)/f32(source_pairs);
        let envelope=pow(max(sin(t*3.14159265),0.0),0.48)*(1.0-t*0.20);
        let span=leaf.fold*0.5*leaf._pad_x*envelope*mix(0.97,1.07,palm_random(seed+1u));
        let sweep=mix(0.24,0.32,palm_random(seed+2u));
        let droop=mix(0.18,0.26,palm_random(seed+3u));
        // A long, gently folded lance avoids the stacked arrowheads caused by
        // wide shoulders at the root. Keep enough blade area to read at distance.
        // shoulder*sweep+half_width stays below the CPU bound's 0.35*span.
        let shoulder=0.46;
        let half_width=span*mix(0.17,0.19,palm_random(seed+4u));
        let fold=span*mix(0.008,0.020,palm_random(seed+5u));
        // Attach to the actual polygonal rachis, not the unsampled curve above it.
        let segment=min(u32(t*f32(segments)),segments-1u);
        let t0=f32(segment)/f32(segments);
        let t1=f32(segment+1u)/f32(segments);
        let root=mix(palm_spine(leaf,t0),palm_spine(leaf,t1),(t-t0)/(t1-t0));
        attachment_shift=mix(
            palm_deform(palm_spine(leaf,t0),leaf,plant,t0,wind,time,strength),
            palm_deform(palm_spine(leaf,t1),leaf,plant,t1,wind,time,strength),(t-t0)/(t1-t0))
            -root;
        let blade=palm_right(leaf,t)*(side*span)+leaf.axis_x*(span*sweep)-leaf.axis_y*(span*droop);
        let tip=root+blade;
        let middle=root+blade*shoulder-leaf.axis_y*fold;
        let a=middle-leaf.axis_x*half_width;
        let b=middle+leaf.axis_x*half_width;
        // Two shallow planes share a continuous root-to-tip ridge. Balanced
        // root and tip tapers keep the paired leaflets flowing along the frond.
        if ((blade_index%6u)<3u) { positions=array<vec3<f32>,3>(root,a,tip); }
        else { positions=array<vec3<f32>,3>(root,tip,b); }
        ts=array<f32,3>(t,t,t);
    }
    for (var i=0u;i<3u;i++) {
        // A blade inherits its rachis attachment's bounded motion as a rigid
        // folded surface; the shared root cannot drift off the moving rachis.
        if (index<segments*6u) { positions[i]=palm_deform(positions[i],leaf,plant,ts[i],wind,time,strength); }
        else { positions[i]+=attachment_shift; }
    }
    let normal=normalize(cross(positions[1]-positions[0],positions[2]-positions[0]));
    return KitVertex(positions[index%3u],normal);
}
