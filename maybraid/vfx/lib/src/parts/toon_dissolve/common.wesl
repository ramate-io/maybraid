// Shared opaque mesh coverage. Recipes supply palette, mask coordinates, and noise layers.
struct SurfaceUniform {
    dissolve: vec4<f32>,
    seed: vec4<u32>,
    light: vec4<f32>,
    dark: vec4<f32>,
    mid: vec4<f32>,
    bright: vec4<f32>,
    thresholds: vec4<f32>,
    mask_from_mesh: mat4x4<f32>,
    noise: vec4<f32>,
    offset0: vec4<f32>,
    offset1: vec4<f32>,
    deformation: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> surface: SurfaceUniform;

// These integer avalanche constants define the shared hash, not an effect's look.
fn hash3(c: vec3<i32>, seed: u32) -> f32 {
    let q = bitcast<vec3<u32>>(c);
    var h = (q.x * 0x8da6b343u) ^ (q.y * 0xd8163841u) ^ (q.z * 0xcb1ab31fu) ^ seed;
    h = h ^ (h >> 16u);
    h = h * 0x7feb352du;
    h = h ^ (h >> 15u);
    h = h * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h & 0x00ffffffu) / 16777215.0;
}
fn value_noise(p: vec3<f32>, seed: u32) -> f32 {
    let c = vec3<i32>(floor(p));
    let t = fract(p);
    // Quintic interpolation has zero first and second derivatives at lattice boundaries.
    let f = t*t*t*(t*(t*6.0-15.0)+10.0);
    var out = 0.0;
    for (var z = 0; z < 2; z += 1) {
        for (var y = 0; y < 2; y += 1) {
            for (var x = 0; x < 2; x += 1) {
                let w = select(1.0-f, f, vec3(x,y,z) == vec3(1));
                out += hash3(c + vec3(x,y,z), seed) * w.x * w.y * w.z;
            }
        }
    }
    return out;
}
fn dissolve_noise(rest: vec3<f32>) -> f32 {
    let p = (surface.mask_from_mesh * vec4(rest, 1.0)).xyz;
    var field = 0.0;
    if surface.noise.z > 0.0 {
        field += surface.noise.z * value_noise(p * surface.noise.x + surface.offset0.xyz, surface.seed.x);
    }
    if surface.noise.w > 0.0 {
        // Fixed octave decorrelation salt; artistic frequency, weight and offset are uniforms.
        field += surface.noise.w * value_noise(p * surface.noise.y + surface.offset1.xyz, surface.seed.x ^ 0x9e3779b9u);
    }
    return field;
}
fn retained(rest: vec3<f32>) -> bool {
    if surface.dissolve.x <= 0.0 {
        return true;
    }
    if surface.dissolve.x >= 1.0 {
        return false;
    }
    return dissolve_noise(rest) > surface.dissolve.x;
}
fn deform(p:vec3<f32>)->vec3<f32>{
 let a=(p.x-0.40)/0.65;let b=(p.x+0.55)/0.60;let z=p.z/0.85;
 let f=exp(-a*a-z*z)-0.6*exp(-b*b-z*z);
 let deformation=surface.deformation;
 let y=p.y*exp(deformation.x*f);let hy=y/1.25;let qy=(y-0.75)/0.65;
 let h=y*exp(-0.5*hy*hy);let q=exp(-qy*qy);
 return vec3(p.x+deformation.y*h,y,p.z*exp(deformation.z*q)+deformation.w*h);
}
fn analytic_normal(p:vec3<f32>,n:vec3<f32>)->vec3<f32>{
 let d=surface.deformation;let a=(p.x-0.40)/0.65;let b=(p.x+0.55)/0.60;let z=p.z/0.85;
 let f1=exp(-a*a-z*z);let f2=exp(-b*b-z*z);let f=f1-0.6*f2;
 let fx=-2.0*a/0.65*f1+1.2*b/0.60*f2;let fz=-2.0*p.z/(0.85*0.85)*f;let ey=exp(d.x*f);let y=p.y*ey;let dy=vec3(y*d.x*fx,ey,y*d.x*fz);
 let hy=y/1.25;let hp=exp(-0.5*hy*hy)*(1.0-hy*hy);let qy=(y-0.75)/0.65;let q=exp(-qy*qy);let qp=q*(-2.0*(y-0.75)/(0.65*0.65));let ez=exp(d.z*q);let k=p.z*ez*d.z*qp+d.w*hp;
 let gx=vec3(1.0,0.0,0.0)+dy*(d.y*hp);let gz=vec3(0.0,0.0,ez)+dy*k;
 let a0=vec3(gx.x,dy.x,gz.x);let b0=vec3(gx.y,dy.y,gz.y);let c0=vec3(gx.z,dy.z,gz.z);
 return normalize(mat3x3(cross(b0,c0),cross(c0,a0),cross(a0,b0))*n/dot(a0,cross(b0,c0)));
}
fn shape_position(rest:vec3<f32>)->vec3<f32>{
    if all(surface.deformation==vec4(0.0)) {return rest;}
    return deform(rest);
}
fn shape_normal(rest:vec3<f32>,normal:vec3<f32>)->vec3<f32>{
    if all(surface.deformation==vec4(0.0)) {return normal;}
    return analytic_normal(rest,normal);
}
fn clip_position(rest: vec3<f32>, index: u32) -> vec4<f32> {
    return bevy_pbr::render::view_transformations::position_world_to_clip(
        (bevy_pbr::render::mesh_functions::get_world_from_local(index) * vec4(shape_position(rest), 1.0)).xyz);
}
