// One work item per resident instance. Bounds can be shared by a whole
// assembly, including its uprights, without merging its finishes.
struct Instance {
    centre: vec3<f32>, batch: u32,
    scale: vec3<f32>, group_id: u32,
    rotation: vec4<f32>,
}
struct Bounds {
    centre: vec3<f32>, distance_m: f32,
    extent: vec3<f32>, error_m: f32,
}
struct Draw {
    index_count: u32, count: atomic<u32>, first: u32, base: i32, offset: u32,
}
struct Batch { start: u32, capacity: u32, coarse: u32, unused: u32 }
struct Camera { eye: vec4<f32>, right: vec4<f32>, up: vec4<f32>, forward: vec4<f32> }
@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var<storage,read> parts: array<Instance>;
@group(0) @binding(2) var<storage,read> boxes: array<Bounds>;
@group(0) @binding(3) var<storage,read> batches: array<Batch>;
@group(0) @binding(4) var<storage,read_write> history: array<u32>;
@group(0) @binding(5) var<storage,read_write> output_parts: array<Instance>;
@group(0) @binding(6) var<storage,read_write> args: array<Draw>;

fn outside(plane: vec3<f32>, delta: vec3<f32>, extent: vec3<f32>) -> bool {
    return dot(plane, delta) + dot(abs(plane), extent) < -0.05;
}

fn visible(box_data: Bounds, delta: vec3<f32>) -> bool {
    let f = camera.forward.xyz;
    let h = f * camera.right.w;
    let v = f * camera.up.w;
    let r = box_data.extent;
    return !(outside(f, delta, r)
        || outside(h - camera.right.xyz, delta, r) || outside(h + camera.right.xyz, delta, r)
        || outside(v - camera.up.xyz, delta, r) || outside(v + camera.up.xyz, delta, r));
}

@compute @workgroup_size(64)
fn choose(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= arrayLength(&parts)) { return; }
    let part = parts[i];
    let box_data = boxes[part.group_id];
    let delta = box_data.centre - camera.eye.xyz;
    let d = length(max(abs(delta) - box_data.extent, vec3<f32>(0.0)));
    let last = history[i];
    let max_distance = box_data.distance_m * select(1.0, 1.25, last != 0u);
    if (box_data.distance_m > 0.0 && d > max_distance) {
        history[i] = 0u;
        return;
    }
    // Switch on the projected silhouette error, with a 20% dead band.
    let z = dot(camera.forward.xyz, delta) - dot(abs(camera.forward.xyz), box_data.extent);
    let in_view = visible(box_data, delta);
    let error_px = box_data.error_m * camera.eye.w / max(select(d, z, in_view), 0.01);
    let low = error_px < select(1.0, 1.2, last == 2u) && batches[part.batch].coarse != part.batch;
    history[i] = select(1u, 2u, low);
    let dst = select(part.batch, batches[part.batch].coarse, low);
    let span = batches[dst];
    // Each representation reserves exactly the number of input instances
    // in its batch. Every invocation appends to at most one of the two.
    // Keep a conservative second list for shadows. Casters can sit
    // completely outside the camera yet shade the opposite bank.
    let shadow = dst + arrayLength(&args) / 2u;
    let caster = atomicAdd(&args[shadow].count, 1u);
    if (caster < span.capacity) {
        output_parts[arrayLength(&output_parts) / 2u + span.start + caster] = part;
    }
    if (!in_view) { return; }
    let slot = atomicAdd(&args[dst].count, 1u);
    if (slot < span.capacity) { output_parts[span.start + slot] = part; }
}
