//! Three curved crossing ribbons for porous hanging foliage. Fine pendulous
//! strands and their small leaves come from shared color/shadow fragment coverage,
//! not oversized individual leaf diamonds. Local Y is gravity-aligned world up.
import vegetation_tree_field::shaders::layout::LeafDescriptor;
import vegetation_tree_field::shaders::foliage_kits::KitVertex;

fn hanging_random(seed: u32) -> f32 {
    var bits=seed;
    bits=(bits^(bits>>16u))*2246822519u;
    bits=(bits^(bits>>13u))*3266489917u;
    return f32((bits^(bits>>16u))&65535u)/65535.0;
}

fn hanging_segments(lod:u32)->u32 {
    return select(select(24u,12u,lod==1u),6u,lod==2u);
}

// Three complete ribbons at every LOD: 432 / 216 / 108 vertices. The remaining
// mid/far invocation slots collapse to the anchor instead of extending a ribbon.
fn hanging_panel(lod:u32,index:u32)->u32 {
    return index/(hanging_segments(lod)*6u);
}

// x is -1..1 across the ribbon, y is 0..1 downward along its complete reach.
// This parameterization is identical in every detail band and both render passes.
fn hanging_uv(leaf:LeafDescriptor,lod:u32,index:u32)->vec2<f32> {
    if (hanging_panel(lod,index)>=3u) { return vec2<f32>(0.0); }
    let segments=hanging_segments(lod);
    let segment=(index%(segments*6u))/6u;
    let corners=array<vec2<f32>,6>(
        vec2<f32>(-1.0,0.0),vec2<f32>(-1.0,1.0),vec2<f32>(1.0,0.0),
        vec2<f32>(1.0,0.0),vec2<f32>(-1.0,1.0),vec2<f32>(1.0,1.0));
    let corner=corners[index%6u];
    return vec2<f32>(corner.x,(f32(segment)+corner.y)/f32(segments));
}

fn hanging_spray(leaf:LeafDescriptor,lod:u32,index:u32)->KitVertex {
    let panel=hanging_panel(lod,index);
    if (panel>=3u) { return KitVertex(vec3<f32>(0.0),vec3<f32>(0.0,0.0,1.0)); }
    let uv=hanging_uv(leaf,lod,index);
    let t=uv.y;
    let seed=leaf.leaf_id*747796405u+panel*2891336453u;
    let phase=hanging_random(leaf.leaf_id)*6.2831853+f32(panel)*2.0943951;
    let direction=vec3<f32>(cos(phase),0.0,sin(phase));
    let across=vec3<f32>(-sin(phase),0.0,cos(phase));
    let reach=mix(0.82,1.0,hanging_random(seed+1u));
    let center=direction*(0.12*sin(t*3.14159265))
        +across*(0.06*t*t)-vec3<f32>(0.0,reach*t,0.0);
    let width=0.32*(1.0-smoothstep(0.55,1.0,t));
    let position=center+across*(uv.x*width);
    // Exact smooth frame remains finite at the tapered endpoint, where one
    // triangle collapses. Width variation lies across the ribbon and therefore
    // does not change this normal. The common authored path adds coherent wind.
    let tangent=direction*(0.12*3.14159265*cos(t*3.14159265))
        +across*(0.12*t)-vec3<f32>(0.0,reach,0.0);
    let normal=normalize(cross(tangent,across));
    // |xz| <= .12+.06+.32=.50 and y in [-1,0], within geometry6's fixed bounds.
    return KitVertex(position,normal);
}
