import terrain_rock_field::record::{Rock,Camera};
import vegetation_shaders::wesl::lod::projected_height_px;

@group(0) @binding(0) var<storage, read> camera: Camera;
@group(0) @binding(1) var<storage, read> pieces: array<Rock>;
@group(0) @binding(2) var<storage, read_write> visible: array<u32>;
@group(0) @binding(3) var<storage, read_write> args: array<atomic<u32>>;

@compute @workgroup_size(64)
fn select_rocks(@builtin(global_invocation_id) global: vec3<u32>) {
    let i = global.x;
    if (i >= arrayLength(&pieces)) { return; }
    let rock = pieces[i];
    let half_size = rock.half_seed.xyz;
    if (half_size.y <= 0.0) { return; }
    let p = rock.center_kind.xyz;
    let clip = camera.clip * vec4<f32>(p,1.0);
    let radius = length(half_size);
    // Negative scale encodes an orthographic cascade. Only solid blocks cast.
    if (camera.projection.x < 0.0) {
        let size = -camera.projection.x * radius;
        if (i%3u!=0u || any(abs(clip.xy)>vec2<f32>(1.0+size)) || size*camera.eye_height.w < 1.5) {return;}
        visible[atomicAdd(&args[1],1u)] = i;
        return;
    }
    let expanded = radius * (1.0+1.0/tan(camera.projection.x*0.5));
    if (any(abs(clip.xy) > vec2<f32>(clip.w+expanded))) { return; }
    let px = projected_height_px(2.0*max(half_size.x,half_size.y),
        distance(p,camera.eye_height.xyz),camera.eye_height.w,camera.projection.x);
    if (px < select(2.0,5.0,i%3u!=0u)) { return; }
    visible[atomicAdd(&args[1],1u)] = i;
}
