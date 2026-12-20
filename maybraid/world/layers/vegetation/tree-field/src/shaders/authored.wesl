//! Shared structural deformation for color and shadow vertices.
import vegetation_tree_field::shaders::layout::{BranchDescriptor, PlantDescriptor};
import vegetation_shaders::wesl::curve::CurveSample;
import vegetation_shaders::wesl::junction::ring_frame;

fn authored_wind(rest: vec3<f32>, plant: PlantDescriptor, wind: vec2<f32>) -> vec3<f32> {
    let h = saturate((rest.y - plant.root.y) / max(plant.aabb_max.y - plant.root.y, 1.0));
    var compliance = 0.70;
    if (plant.species < 2.5) { compliance = 1.0; }
    else if (plant.species < 4.5) { compliance = 0.55; }
    let weight = h * h * compliance;
    return rest + vec3<f32>(wind.x, -length(wind) * 0.08, wind.y) * weight;
}

fn hermite_position(branch: BranchDescriptor, t: f32) -> vec3<f32> {
    let delta = branch.p2 - branch.p0;
    var a = branch.tangent_start;
    var b = branch.tangent_end;
    if (length(a) < 1e-6) { a = delta; }
    if (length(b) < 1e-6) { b = delta; }
    let t2 = t*t;
    let t3 = t2*t;
    return branch.p0*(2.0*t3-3.0*t2+1.0) + a*(t3-2.0*t2+t)
        + branch.p2*(-2.0*t3+3.0*t2) + b*(t3-t2);
}

fn authored_sample(branch: BranchDescriptor, plant: PlantDescriptor, t: f32, wind: vec2<f32>) -> CurveSample {
    let position = authored_wind(hermite_position(branch,t),plant,wind);
    let delta=branch.p2-branch.p0;
    var a=branch.tangent_start;var b=branch.tangent_end;
    if (length(a)<1e-6) {a=delta;} if (length(b)<1e-6) {b=delta;}
    var tangent=branch.p0*(6.0*t*t-6.0*t)+a*(3.0*t*t-4.0*t+1.0)
        +branch.p2*(-6.0*t*t+6.0*t)+b*(3.0*t*t-2.0*t);
    let rest=hermite_position(branch,t);
    let height=max(plant.aabb_max.y-plant.root.y,1.0);
    let h=(rest.y-plant.root.y)/height;
    if (h>0.0 && h<1.0) {
        var compliance=0.70;
        if (plant.species<2.5) {compliance=1.0;} else if (plant.species<4.5) {compliance=0.55;}
        let jacobian=vec3<f32>(wind.x,-length(wind)*0.08,wind.y)*(2.0*h/height*compliance);
        tangent+=jacobian*tangent.y;
    }
    let frame = ring_frame(tangent, branch.guide_start, branch.guide_end, t);
    return CurveSample(position,frame.along,frame);
}

fn authored_normal(normal:vec3<f32>,rest:vec3<f32>,plant:PlantDescriptor,wind:vec2<f32>)->vec3<f32> {
    let height=max(plant.aabb_max.y-plant.root.y,1.0);
    let h=(rest.y-plant.root.y)/height;
    if (h<=0.0 || h>=1.0) { return normal; }
    var compliance=0.70;
    if (plant.species<2.5) { compliance=1.0; } else if (plant.species<4.5) { compliance=0.55; }
    let d=vec3<f32>(wind.x,-length(wind)*0.08,wind.y)*(2.0*h/height*compliance);
    return normalize(normal-vec3<f32>(0.0,dot(d,normal)/max(1.0+d.y,0.01),0.0));
}
