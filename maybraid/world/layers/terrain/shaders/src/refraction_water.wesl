// World anchored rolling water. Mesh attributes are immutable rest-surface data.
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::mesh_view_bindings::{view, view_transmission_texture, view_transmission_sampler, depth_prepass_texture, globals};
import bevy_pbr::render::utils::coords_to_viewport_uv;
import bevy_pbr::render::view_transformations::{depth_ndc_to_view_z, position_world_to_clip};
import terrain_shaders::water_disturbance::{WaterDisturbanceUniform, disturbance};
@if(DISTANCE_FOG)
import bevy_pbr::render::mesh_view_bindings::fog;
@if(DISTANCE_FOG)
import bevy_pbr::render::pbr_functions as fns;

struct WaterSettings {
    water_color: vec4<f32>,
    shallow_color: vec4<f32>,
    deep_color: vec4<f32>,
    params: vec4<f32>,
    wave: vec4<f32>,
    wind_foam: vec4<f32>,
    debug: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> settings: WaterSettings;
@group(constants::MATERIAL_BIND_GROUP) @binding(8) var<uniform> events: WaterDisturbanceUniform;

struct WaterVertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(3) rest: vec4<f32>,
    @location(4) flow: vec4<f32>,
    @location(5) body: f32,
}
struct WaterFragment {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) rest_world: vec3<f32>,
    @location(2) rest: vec4<f32>,
    @location(3) flow: vec4<f32>,
    @location(4) @interpolate(flat) body: f32,
}
fn time() -> f32 { return select(globals.time, settings.debug.y, settings.debug.y >= 0.0); }
fn shore(clearance: f32) -> f32 { return smoothstep(0.0, 3.5, clearance); }
// x = height, yz = analytic gradient. Same helper in vertex and fragment.
fn wave_component(p: vec2<f32>, direction: vec2<f32>, wavelength: f32, amplitude: f32, speed: f32, phase: f32) -> vec3<f32> {
    let k = direction * (6.2831853 / wavelength);
    let a = dot(k, p) - speed * 6.2831853 / wavelength * time() + phase;
    return vec3<f32>(sin(a) * amplitude, cos(a) * amplitude * k);
}
fn long_waves(p: vec2<f32>) -> vec3<f32> {
    let wind_length = length(settings.wind_foam.xy);
    let direction = settings.wind_foam.xy / max(wind_length, 0.0001);
    let amplitude = clamp(settings.wave.x, 0.0, 1.0) * min(wind_length, 1.0);
    let wavelength = max(settings.wave.y, 360.0); // >= 4.5 samples at the 80 m outer pitch
    return wave_component(p, direction, wavelength, amplitude, settings.wave.z, 0.0)
        + wave_component(p, vec2<f32>(direction.x * 0.8 - direction.y * 0.6, direction.x * 0.6 + direction.y * 0.8), wavelength * 1.73, amplitude * 0.42, settings.wave.z * 0.77, 1.7);
}
@vertex
fn vertex(v: WaterVertex) -> WaterFragment {
    var out: WaterFragment;
    out.rest_world = mesh_functions::mesh_position_local_to_world(mesh_functions::get_world_from_local(v.instance_index), vec4<f32>(v.position, 1.0)).xyz;
    out.world = out.rest_world;
    out.world.y += long_waves(out.rest_world.xz).x * shore(v.rest.w) * v.flow.w * clamp(settings.debug.w,0.0,1.0);
    out.position = position_world_to_clip(out.world);
    out.rest = v.rest;
    out.flow = v.flow;
    out.body = v.body;
    return out;
}
// XY = ripple slope, Z = broken foam. Keep both axes fixed in world space.
// Rotating distant positions by interpolated flow magnifies tiny changes of
// heading into many foam bands across a single triangle.
const foam_axis = vec2<f32>(0.94, 0.34);
const foam_cross = vec2<f32>(-0.34, 0.94);
fn detail(p: vec2<f32>, alignment: f32) -> vec3<f32> {
    let footprint = max(length(dpdx(p)), length(dpdy(p)));
    let ripple = vec2<f32>(cos(p.x * 1.1 + sin(p.y * 0.7)), sin(p.y * 0.83 + cos(p.x * 0.9)));
    let phase = vec2<f32>(dot(p, foam_axis) * 2.5, dot(p, foam_cross) * 3.1);
    let strokes = sin(phase + ripple);
    let broken = mix(strokes.x, strokes.y, alignment) + 0.22 * (ripple.x + ripple.y);
    // Filter each advected sample before blending so a reset can't flash
    // or erase highlights. Narrow strokes disappear before broad normals.
    let coverage = smoothstep(0.48, 0.87, broken) * (1.0 - smoothstep(0.15, 0.8, footprint));
    return vec3<f32>(ripple * (1.0 - smoothstep(0.6, 3.5, footprint)), coverage);
}
// Dual intervals crossfade before reset, bounding texture stretching at bends.
fn advected_detail(p: vec2<f32>, velocity: vec2<f32>) -> vec3<f32> {
    let a = fract(time() / 6.0);
    let b = fract(a + 0.5);
    // Favour strokes parallel to the current, easing to equal weight in still water.
    let along = dot(velocity, foam_axis);
    let across = dot(velocity, foam_cross);
    let alignment = 0.5 + 0.25 * (along * along - across * across) / (0.09 + dot(velocity, velocity));
    return mix(detail(p - velocity * 6.0 * a, alignment), detail(p - velocity * 6.0 * b, alignment), abs(2.0 * a - 1.0));
}
fn depth_at(uv: vec2<f32>) -> f32 {
    let size = textureDimensions(depth_prepass_texture);
    let xy = clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), vec2<i32>(size) - vec2<i32>(1));
    @if(MULTISAMPLED)
    return textureLoad(depth_prepass_texture, xy, 0);
    @if(!MULTISAMPLED)
    return textureLoad(depth_prepass_texture, xy, 0);
}
fn optical_thickness(raw: f32, water_z: f32) -> f32 {
    // Reverse-Z sky is zero; linearize BOTH depths before subtracting.
    if raw <= 0.000001 { return 100.0; }
    return clamp(water_z - depth_ndc_to_view_z(raw), 0.0, 100.0);
}
@fragment
fn fragment(i: WaterFragment) -> @location(0) vec4<f32> {
    let p = i.rest_world.xz;
    let footprint = max(length(dpdx(p)), length(dpdy(p)));
    let velocity = i.flow.xy * max(settings.debug.z, 0.0);
    let wind_length = min(length(settings.wind_foam.xy), 1.0);
    let long = long_waves(p);
    let ripples = advected_detail(p, velocity);
    let detail_slope = ripples.xy * max(settings.wave.w, 0.0) * (wind_length + i.flow.z * 0.6 + min(length(velocity)*0.18,0.65)) * smoothstep(0.0, 0.8, i.rest.w);
    let contact = disturbance(i.rest_world, i.rest.w, i.body, events);
    // Include the derivative of the static shore/edge envelope, so normals
    // agree with the tapered geometry instead of lighting an invisible crest.
    let envelope = shore(i.rest.w) * i.flow.w * clamp(settings.debug.w,0.0,1.0);
    let px = dpdx(p);
    let py = dpdy(p);
    let determinant = px.x*py.y-px.y*py.x;
    let inverse = select(0.0, sign(determinant)/max(abs(determinant),0.000001),abs(determinant)>0.000001);
    let ex = dpdx(envelope);
    let ey = dpdy(envelope);
    let envelope_gradient = vec2<f32>(ex*py.y-ey*px.y,ey*px.x-ex*py.x)*inverse;
    let slope = long.yz * envelope + long.x * envelope_gradient + detail_slope + contact.xy;
    let n = normalize(i.rest.xyz + vec3<f32>(-slope.x, 0.0, -slope.y));
    let to_eye = normalize(view.world_position.xyz - i.world);
    let uv = coords_to_viewport_uv(i.position.xy, view.viewport);
    let water_z = depth_ndc_to_view_z(i.position.z);
    let raw = depth_at(uv);
    let thickness = optical_thickness(raw, water_z);
    let near_fade = mix(1.0, smoothstep(0.5, 5.0, length(view.world_position.xyz-i.world)), clamp(settings.params.z,0.0,1.0));
    let offset = n.xz * settings.params.x * smoothstep(0.0, 2.0, thickness) * near_fade;
    let candidate = uv + offset;
    let candidate_raw = depth_at(clamp(candidate, vec2<f32>(0.0), vec2<f32>(1.0)));
    let refracted_z = depth_ndc_to_view_z(max(candidate_raw, 0.000001));
    let on_screen = all(candidate > vec2<f32>(0.002)) && all(candidate < vec2<f32>(0.998));
    let behind_water = candidate_raw <= 0.000001 || refracted_z < water_z - 0.02;
    let continuous_depth = abs(optical_thickness(candidate_raw, water_z) - thickness) < max(2.0, thickness * 0.5);
    let safe_uv = select(uv, candidate, on_screen && behind_water && continuous_depth);
    let scene = textureSample(view_transmission_texture, view_transmission_sampler, safe_uv).rgb;
    let absorption = vec3<f32>(0.13, 0.055, 0.035) * thickness * 30.0 / max(settings.params.y, 1.0);
    let transmittance = exp(-absorption * clamp(settings.water_color.a,0.0,1.0));
    let tint = mix(settings.shallow_color.rgb, settings.deep_color.rgb, smoothstep(0.0, 18.0, thickness));
    var color = scene * transmittance + tint * (vec3<f32>(1.0) - transmittance);
    let fresnel = pow(1.0 - max(dot(n, to_eye), 0.0), 4.0);
    let reflected_sky = mix(vec3<f32>(0.09,0.23,0.33), vec3<f32>(0.48,0.68,0.78), smoothstep(0.1,0.9,reflect(-to_eye,n).y));
    color = mix(color, reflected_sky, 0.08 + 0.62 * smoothstep(0.12,0.78,fresnel));
    let glint = pow(max(dot(reflect(normalize(vec3<f32>(-0.4,-0.8,-0.3)),n),to_eye),0.0),96.0);
    color += vec3<f32>(0.65,0.72,0.65) * smoothstep(0.2,0.8,glint) * (1.0-smoothstep(0.5,4.0,footprint));
    let shore_band = (1.0-smoothstep(0.25,1.5,i.rest.w))*smoothstep(0.0,0.12,i.rest.w);
    let crest = smoothstep(0.64,1.0,long.x/max(settings.wave.x,0.01)) * shore(i.rest.w) * wind_length;
    let foam = clamp((shore_band*settings.wind_foam.z + crest*settings.wind_foam.w + i.flow.z*0.2) * ripples.z + contact.z,0.0,0.75);
    color = mix(color,vec3<f32>(0.78,0.90,0.88),foam);
    if settings.debug.x > 0.5 && settings.debug.x < 1.5 { color = vec3<f32>(0.5 + (i.world.y-i.rest_world.y)*0.3); }
    if settings.debug.x > 1.5 && settings.debug.x < 2.5 { color = n*0.5+vec3<f32>(0.5); }
    if settings.debug.x > 2.5 && settings.debug.x < 3.5 { color = vec3<f32>(foam); }
    if settings.debug.x > 3.5 { color = vec3<f32>(0.5+velocity.x/12.0,0.5+velocity.y/12.0,i.flow.z); }
    @if(DISTANCE_FOG)
    return fns::apply_fog(fog,vec4<f32>(color,1.0),i.world,view.world_position.xyz,i.position.xy);
    @if(!DISTANCE_FOG)
    return vec4<f32>(color,1.0);
}
