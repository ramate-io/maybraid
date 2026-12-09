//! Three airy, curved leafy sprays from one compact hanging descriptor.
//! Local Y is world up: the adapter supplies a gravity-aligned frame. Every LOD
//! retains all three complete sprays; only leaflet rows and rachis segments change.
import vegetation_tree_field::shaders::layout::LeafDescriptor;
import vegetation_tree_field::shaders::foliage_kits::KitVertex;

fn hanging_random(seed: u32) -> f32 {
    var bits=seed;
    bits=(bits^(bits>>16u))*2246822519u;
    bits=(bits^(bits>>13u))*3266489917u;
    return f32((bits^(bits>>16u))&65535u)/65535.0;
}

fn hanging_curve(t:f32,direction:vec3<f32>,across:vec3<f32>,reach:f32)->vec3<f32> {
    let bow=sin(t*3.14159265);
    return direction*(0.10*t+0.14*bow)+across*(0.05*bow)-vec3<f32>(0.0,reach*t,0.0);
}

fn hanging_spray(leaf:LeafDescriptor,lod:u32,index:u32)->KitVertex {
    let segments=select(select(6u,4u,lod==1u),2u,lod==2u);
    let rows=select(select(8u,4u,lod==1u),2u,lod==2u);
    let stem_vertices=segments*6u;
    let per_spray=stem_vertices+rows*12u;
    let spray=index/per_spray;
    if (spray>=3u) { return KitVertex(vec3<f32>(0.0),vec3<f32>(0.0,0.0,1.0)); }
    let local_index=index%per_spray;
    let seed=leaf.leaf_id*747796405u+spray*2891336453u;
    let phase=hanging_random(leaf.leaf_id)*6.2831853+f32(spray)*2.0943951;
    let direction=vec3<f32>(cos(phase),0.0,sin(phase));
    let across=vec3<f32>(-sin(phase),0.0,cos(phase));
    let reach=mix(0.78,1.0,hanging_random(seed+1u));
    var positions:array<vec3<f32>,3>;
    if (local_index<stem_vertices) {
        let segment=local_index/6u;
        let t0=f32(segment)/f32(segments);
        let t1=f32(segment+1u)/f32(segments);
        let p0=hanging_curve(t0,direction,across,reach);
        let p1=hanging_curve(t1,direction,across,reach);
        let width0=0.010*(1.0-t0*0.8);
        let width1=0.010*(1.0-t1*0.8);
        if (local_index%6u<3u) {
            positions=array<vec3<f32>,3>(p0-across*width0,p1-across*width1,p0+across*width0);
        } else {
            positions=array<vec3<f32>,3>(p0+across*width0,p1-across*width1,p1+across*width1);
        }
    } else {
        let blade_index=local_index-stem_vertices;
        let row=blade_index/12u;
        let side=select(-1.0,1.0,(blade_index%12u)/6u==1u);
        // Rows cover the whole hanging length even in the far band. Broad paired
        // blades overlap locally, but the three sprays remain separated by air.
        let t=(f32(row)+0.55)/f32(rows);
        let segment=min(u32(t*f32(segments)),segments-1u);
        let t0=f32(segment)/f32(segments);
        let t1=f32(segment+1u)/f32(segments);
        let root=mix(hanging_curve(t0,direction,across,reach),
            hanging_curve(t1,direction,across,reach),(t-t0)/(t1-t0));
        let span=(0.12+0.06*sin(t*3.14159265))*(1.0-0.25*t);
        let blade=across*(side*span)+direction*(span*0.25)-vec3<f32>(0.0,0.075,0.0);
        let tip=root+blade;
        let middle=root+blade*0.48+direction*0.012;
        let shoulder=vec3<f32>(0.0,0.045,0.0);
        if (blade_index%6u<3u) {
            positions=array<vec3<f32>,3>(root,middle-shoulder,tip);
        } else {
            positions=array<vec3<f32>,3>(root,tip,middle+shoulder);
        }
    }
    let normal=normalize(cross(positions[1]-positions[0],positions[2]-positions[0]));
    return KitVertex(positions[index%3u],normal);
}
