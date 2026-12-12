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
// A height field, not two unrelated X/Z slope functions. Oblique, unequal
// wavelengths give surface shading coherent traveling ridges. Deep bed crack
// patterns are handled by optical attenuation below, not extra surface noise.
fn short_waves(p: vec2<f32>, footprint: f32, wind: vec2<f32>, wind_strength: f32) -> vec3<f32> {
    let secondary = vec2<f32>(wind.x*0.71-wind.y*0.704,wind.x*0.704+wind.y*0.71);
    let tertiary = vec2<f32>(wind.x*0.819+wind.y*0.574,-wind.x*0.574+wind.y*0.819);
    let broad = wave_component(p,wind,10.3,0.18,0.85*wind_strength,0.4)
        * (1.0-smoothstep(1.25,4.3,footprint));
    let crossing = wave_component(p,secondary,17.1,0.13,0.63*wind_strength,2.1)
        * (1.0-smoothstep(2.0,7.0,footprint));
    let fine = wave_component(p,tertiary,5.7,0.04,0.48*wind_strength,4.2)
        * (1.0-smoothstep(0.65,2.4,footprint));
    return broad + crossing + fine;
}
// Dual intervals crossfade before reset, bounding current stretch. Wind phase
// continues independently on still lakes and across each advection reset.
fn advected_waves(p: vec2<f32>, velocity: vec2<f32>, footprint: f32, wind: vec2<f32>, wind_strength: f32) -> vec3<f32> {
    let a = fract(time()/6.0);
    let b = fract(a+0.5);
    return mix(short_waves(p-velocity*6.0*a,footprint,wind,wind_strength),
        short_waves(p-velocity*6.0*b,footprint,wind,wind_strength),abs(2.0*a-1.0));
}
fn broken_streak(p: vec2<f32>, axis: vec2<f32>, activity: f32) -> f32 {
    let across = vec2<f32>(-axis.y,axis.x);
    let u = dot(p,axis);
    let v = dot(p,across);
    // Long broken ribbons, gently bent at a much larger scale than their width.
    let phase = v*0.83 + 0.65*sin(u*0.21+0.4*sin(v*0.17));
    let width = mix(0.11,0.36,activity);
    let aa = max(fwidth(phase),0.015);
    let ribbon = 1.0-smoothstep(width-aa,width+aa,abs(sin(phase)));
    // The ribbon axis is unsigned. Even breakup preserves the pattern when
    // the current chooses the opposite representative at a bend.
    let breakup_value = cos(u*0.37+0.8*sin(v*0.23))+0.45*cos(u*0.137-v*0.19);
    let patch_aa = max(fwidth(breakup_value),0.025);
    let broken = smoothstep(0.36-patch_aa,0.68+patch_aa,breakup_value);
    return ribbon * broken * min(1.0,width/aa);
}
fn advected_streaks(p: vec2<f32>, velocity: vec2<f32>, axis: vec2<f32>, activity: f32) -> f32 {
    let a = fract(time()/6.0);
    let b = fract(a+0.5);
    return mix(broken_streak(p-velocity*6.0*a,axis,activity),
        broken_streak(p-velocity*6.0*b,axis,activity),abs(2.0*a-1.0));
}
fn depth_at(uv: vec2<f32>) -> f32 {
    let size = textureDimensions(depth_prepass_texture);
    let xy = clamp(vec2<i32>(uv * view.viewport.zw + view.viewport.xy), vec2<i32>(0), vec2<i32>(size) - vec2<i32>(1));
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
    let wind = select(vec2<f32>(0.944,0.33),settings.wind_foam.xy/max(length(settings.wind_foam.xy),0.0001),wind_length>0.001);
    let long = long_waves(p);
    let small = advected_waves(p,velocity,footprint,wind,wind_length);
    let detail_gain = clamp(settings.wave.w/0.14,0.0,2.0) * (wind_length+i.flow.z*0.6+min(length(velocity)*0.18,0.65));
    let detail_slope = small.yz * detail_gain * smoothstep(0.0,0.8,i.rest.w);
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
    // Both opaque color and depth cover the full target, including subviews.
    let scene_uv = (safe_uv*view.viewport.zw+view.viewport.xy)/vec2<f32>(textureDimensions(view_transmission_texture));
    let scene = textureSample(view_transmission_texture, view_transmission_sampler, scene_uv).rgb;
    // Optical path controls absorption; bed clearance chooses the water body
    // color. An actor can shorten a path without painting a turquoise shoreline.
    let optical_distance = thickness*30.0/max(settings.params.y,1.0)*clamp(settings.water_color.a,0.0,1.0);
    let absorption = vec3<f32>(0.36,0.28,0.23)*optical_distance;
    // Stylized turbidity removes recognizable deep bed detail, rather than
    // leaving a faint terrain crack pattern stamped across the surface.
    // Shallow paths and nearby submerged actors retain their transmission.
    let deep_visibility = 1.0-smoothstep(4.0,10.0,optical_distance);
    let transmittance = exp(-absorption)*deep_visibility;
    let tint = mix(settings.shallow_color.rgb,settings.deep_color.rgb,smoothstep(0.8,10.0,i.rest.w)) * settings.water_color.rgb;
    var color = scene*transmittance + tint*(vec3<f32>(1.0)-transmittance);

    let reflected = reflect(-to_eye,n);
    let fresnel = pow(1.0-max(dot(n,to_eye),0.0),5.0);
    // A brighter horizon and darker upper sky make the reflected band legible
    // at player height, rather than washing the entire surface the same blue.
    let sky = mix(vec3<f32>(0.32,0.53,0.64),vec3<f32>(0.055,0.19,0.32),smoothstep(0.015,0.65,max(reflected.y,0.0)));
    let reflectance = 0.025+0.72*smoothstep(0.08,0.88,fresnel);
    color = mix(color,sky,reflectance);

    // Both the full world-up tilt (steep reaches) and the perturbation from
    // rest (wind/contact crests) drive activity. Ribbons still limit coverage,
    // so a uniformly sloped reach does not become an unbroken white plane.
    let surface_steepness = length(n.xz);
    let wave_steepness = length(cross(n,normalize(i.rest.xyz)));
    let steepness = max(surface_steepness,wave_steepness);
    let steep_activity = smoothstep(0.055,0.18,steepness);
    let crest_side = smoothstep(-0.15,0.20,small.x);
    let activity = steep_activity * mix(0.35,1.0,crest_side);
    let speed = length(velocity);
    let flow_axis = velocity/max(speed,0.0001);
    let crest_axis = vec2<f32>(-wind.y,wind.x);
    let drift = velocity + wind*0.42*wind_length*(1.0-smoothstep(0.1,0.6,speed));
    // Blend masks, not unsigned axes: sign-aligning/interpolating directions
    // flips the intermediate ribbon orientation when current crosses wind.
    // Below 0.15 m/s the undefined stationary flow direction has zero weight.
    let streaks = mix(advected_streaks(p,drift,crest_axis,activity),
        advected_streaks(p,drift,flow_axis,activity),smoothstep(0.15,0.8,speed));
    let fine_visible = 1.0-smoothstep(0.8,4.0,footprint);
    let whitecap = streaks * smoothstep(0.12,0.7,activity) * clamp(settings.wind_foam.w*2.4,0.0,1.0) * shore(i.rest.w);

    // Shore ribbons follow equal-clearance bands; their phase is independent
    // of opaque screen depth, so foreground objects cannot spawn bank foam.
    let shore_band = smoothstep(0.02,0.18,i.rest.w)*(1.0-smoothstep(0.55,2.0,i.rest.w));
    let shore_phase = i.rest.w*5.2 + sin(dot(p,wind)*0.19-time()*0.7)*0.42;
    let shore_aa = max(fwidth(shore_phase),0.04);
    let shore_line = 1.0-smoothstep(0.24-shore_aa,0.24+shore_aa,abs(sin(shore_phase)));
    // Bank patches remain anchored to the wind frame as current turns.
    let shore_breakup = smoothstep(-0.1,0.7,sin(dot(p,crest_axis)*0.24+sin(dot(p,wind)*0.11)-time()*0.16));
    let bank_foam = shore_band * shore_line * shore_breakup * settings.wind_foam.z * (0.55+0.45*steep_activity);
    let aeration = streaks * i.flow.z * 0.35 * smoothstep(0.1,0.5,steep_activity);
    let foam = clamp((whitecap+bank_foam+aeration)*fine_visible+contact.z,0.0,0.82);

    let sun = pow(max(dot(reflect(normalize(vec3<f32>(-0.4,-0.8,-0.3)),n),to_eye),0.0),72.0);
    let sun_aa = max(fwidth(sun),0.03);
    let sun_glint = smoothstep(0.3-sun_aa,0.3+sun_aa,sun);
    let horizon_glint = (1.0-smoothstep(0.035,0.13,abs(reflected.y-0.08))) * streaks * steep_activity;
    color += vec3<f32>(0.55,0.65,0.62) * (sun_glint*0.42*(0.12+0.88*streaks*steep_activity)+horizon_glint*0.22)*fine_visible;
    color = mix(color,vec3<f32>(0.80,0.92,0.88),foam);
    if settings.debug.x > 0.5 && settings.debug.x < 1.5 { color = vec3<f32>(0.5 + (i.world.y-i.rest_world.y)*0.3); }
    if settings.debug.x > 1.5 && settings.debug.x < 2.5 { color = n*0.5+vec3<f32>(0.5); }
    if settings.debug.x > 2.5 && settings.debug.x < 3.5 { color = vec3<f32>(foam); }
    if settings.debug.x > 3.5 { color = vec3<f32>(0.5+velocity.x/12.0,0.5+velocity.y/12.0,i.flow.z); }
    @if(DISTANCE_FOG)
    return fns::apply_fog(fog,vec4<f32>(color,1.0),i.world,view.world_position.xyz,i.position.xy);
    @if(!DISTANCE_FOG)
    return vec4<f32>(color,1.0);
}
