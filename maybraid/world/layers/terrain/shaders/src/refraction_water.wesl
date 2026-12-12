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

struct WaterSwell {
    direction_amplitude: vec4<f32>,
    wave: vec4<f32>,
}
struct WaterMotion {
    swells: array<WaterSwell,4>,
    shoaling: vec4<f32>,
    current: vec4<f32>,
}
struct WaterSettings {
    water_color: vec4<f32>,
    shallow_color: vec4<f32>,
    deep_color: vec4<f32>,
    params: vec4<f32>,
    foam: vec4<f32>,
    debug: vec4<f32>,
    motion: WaterMotion,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> settings: WaterSettings;
@group(constants::MATERIAL_BIND_GROUP) @binding(8) var<uniform> events: WaterDisturbanceUniform;

struct WaterVertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(3) rest: vec4<f32>,
    @location(4) flow: vec4<f32>,
    @location(5) body: f32,
    @location(6) pitch: f32,
}
struct WaterFragment {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) rest_world: vec3<f32>,
    @location(2) rest: vec4<f32>,
    @location(3) flow: vec4<f32>,
    @location(4) @interpolate(flat) body: f32,
    @location(5) @interpolate(flat) pitch: f32,
}
fn time() -> f32 { return select(globals.time, settings.debug.y, settings.debug.y >= 0.0); }
fn shore(clearance: f32) -> f32 {
    let profile = settings.motion.shoaling;
    let gain = clamp(profile.x,1.0,2.0);
    let peak = max(profile.y,0.01);
    let offshore = max(profile.z,peak+0.01);
    let dry_fade = max(profile.w,0.01);
    return smoothstep(0.0,dry_fade,clearance)
        * (1.0+(gain-1.0)*(1.0-smoothstep(peak,offshore,clearance)));
}
// x = height, yz = analytic gradient. Same helper in vertex and fragment.
fn wave_component(p: vec2<f32>, direction: vec2<f32>, wavelength: f32, amplitude: f32, speed: f32, phase: f32) -> vec3<f32> {
    let k = direction * (6.2831853 / wavelength);
    let a = dot(k, p) - speed * 6.2831853 / wavelength * time() + phase;
    return vec3<f32>(sin(a) * amplitude, cos(a) * amplitude * k);
}
struct SurfaceWaves {
    value: vec3<f32>,
    amplitude_bound: f32,
}
fn surface_waves(p: vec2<f32>, pitch: f32) -> SurfaceWaves {
    var amplitude_sum = 0.0;
    for (var index=0u; index<4u; index+=1u) {
        amplitude_sum += clamp(settings.motion.swells[index].direction_amplitude.z,0.0,2.0);
    }
    // Normalize against the maximum shoaling gain, not the local depth or LOD.
    // All bands share this scale, so filtering one cannot amplify another.
    let budget = min(1.0,1.95/max(amplitude_sum*clamp(settings.motion.shoaling.x,1.0,2.0),0.0001));
    var waves = vec3<f32>(0.0);
    var amplitude_bound = 0.0;
    for (var index=0u; index<4u; index+=1u) {
        let swell = settings.motion.swells[index];
        let wavelength = max(swell.wave.x,1.0);
        // Full amplitude at >=8 samples/wavelength; zero at <=4 samples.
        let resolved = 1.0-smoothstep(wavelength/8.0,wavelength/4.0,pitch);
        let amplitude = clamp(swell.direction_amplitude.z,0.0,2.0)*budget*resolved;
        amplitude_bound += amplitude;
        waves += wave_component(p,swell.direction_amplitude.xy,wavelength,amplitude,swell.wave.y,swell.wave.z);
    }
    return SurfaceWaves(waves,amplitude_bound);
}
fn wave_envelope(clearance: f32, edge: f32, amplitude_bound: f32) -> f32 {
    // Keep every trough above the bed, including large configured swells in
    // shallow water. Filtered amplitudes avoid needlessly limiting small waves.
    let safe_height = max(clearance-0.05,0.0);
    let depth_envelope = min(shore(clearance),safe_height/max(amplitude_bound,0.0001));
    return depth_envelope*clamp(edge,0.0,1.0)*clamp(settings.debug.w,0.0,1.0);
}
@vertex
fn vertex(v: WaterVertex) -> WaterFragment {
    var out: WaterFragment;
    out.rest_world = mesh_functions::mesh_position_local_to_world(mesh_functions::get_world_from_local(v.instance_index), vec4<f32>(v.position, 1.0)).xyz;
    out.world = out.rest_world;
    let waves = surface_waves(out.rest_world.xz,v.pitch);
    out.world.y += waves.value.x*wave_envelope(v.rest.w,v.flow.w,waves.amplitude_bound);
    out.position = position_world_to_clip(out.world);
    out.rest = v.rest;
    out.flow = v.flow;
    out.body = v.body;
    out.pitch = v.pitch;
    return out;
}
// Ripples come only from surface-contact history below. There is no independent
// wind-driven small-normal field that could be mistaken for displaced swells.
fn crest_clusters(p: vec2<f32>, axis: vec2<f32>) -> f32 {
    let across = vec2<f32>(-axis.y,axis.x);
    let u = dot(p,axis);
    let v = dot(p,across);
    // Broad connected patches and large quiet gaps, rather than a row of dashes.
    // Even functions preserve the mask when its unsigned axis reverses.
    let breakup = cos(u*0.09+0.45*sin(v*0.045))+0.35*cos(u*0.047-v*0.033);
    let aa = max(fwidth(breakup),0.025);
    return smoothstep(0.35-aa,0.8+aa,breakup);
}
fn current_ribbons(p: vec2<f32>, axis: vec2<f32>, activity: f32) -> f32 {
    let u = dot(p,axis);
    let v = dot(p,vec2<f32>(-axis.y,axis.x));
    let phase = v*0.14+0.3*sin(u*0.07+0.3*sin(v*0.05));
    let width = mix(0.10,0.30,activity);
    let aa = max(fwidth(phase),0.008);
    let ribbon = 1.0-smoothstep(width-aa,width+aa,abs(sin(phase)));
    return ribbon*crest_clusters(p,axis)*min(1.0,width/aa);
}
fn advected_ribbons(p: vec2<f32>, velocity: vec2<f32>, axis: vec2<f32>, activity: f32) -> f32 {
    let a = fract(time()/6.0);
    let b = fract(a+0.5);
    return mix(current_ribbons(p-velocity*6.0*a,axis,activity),
        current_ribbons(p-velocity*6.0*b,axis,activity),abs(2.0*a-1.0));
}
fn foam_random(region: vec2<f32>) -> vec3<f32> {
    var q = fract(vec3<f32>(region.x,region.y,region.x)*vec3<f32>(0.1031,0.1030,0.0973));
    q += vec3<f32>(dot(q,q.yzx+vec3<f32>(33.33)));
    return fract((q.xxy+q.yzz)*q.zyx);
}
fn foam_patches(p: vec2<f32>, axis: vec2<f32>) -> f32 {
    let uv = vec2<f32>(dot(p,axis),dot(p,vec2<f32>(-axis.y,axis.x)));
    // Measure derivatives before floor/hash: region changes must not create
    // false antialias widths or a visible grid at patch boundaries.
    let footprint = max(length(dpdx(uv)),length(dpdy(uv)));
    let spacing = vec2<f32>(14.0,10.0);
    let region = floor(uv/spacing);
    var coverage = 0.0;
    for (var y=-1; y<=1; y+=1) {
        for (var x=-1; x<=1; x+=1) {
            let neighbor = region+vec2<f32>(f32(x),f32(y));
            let seed = foam_random(neighbor);
            let center = (neighbor+vec2<f32>(0.15)+seed.xy*0.7)*spacing;
            let relative = uv-center;
            let lean = (seed.z-0.5)*0.8;
            let local = vec2<f32>(relative.x+relative.y*lean,relative.y-relative.x*lean)/sqrt(1.0+lean*lean);
            let radius = vec2<f32>(mix(2.8,5.5,seed.x),mix(0.85,1.65,seed.y));
            let along = local.x/radius.x;
            let bend = (0.6+0.6*seed.y)*(along*along-0.5);
            let across = (local.y+bend)/(radius.y*(0.85+0.15*clamp(along,-1.0,1.0)));
            let distance = length(vec2<f32>(along,across));
            let aa = clamp(footprint/radius.y,0.025,0.35);
            let resolved = 1.0-smoothstep(radius.y*0.75,radius.y*2.0,footprint);
            // Finite curved islands, with varied density through their interior.
            // No long carrier stripe can become a solid white road at high slope.
            let edge = 1.0-smoothstep(0.82-aa,1.0+aa,distance);
            let density = 0.55+0.45*(1.0-smoothstep(0.0,1.0,distance));
            coverage = max(coverage,edge*density*resolved*step(0.25,seed.z));
        }
    }
    return coverage*(1.0-smoothstep(1.5,4.0,footprint));
}
fn advected_foam(p: vec2<f32>, velocity: vec2<f32>, axis: vec2<f32>) -> f32 {
    let a = fract(time()/6.0);
    let b = fract(a+0.5);
    return mix(foam_patches(p-velocity*6.0*a,axis),
        foam_patches(p-velocity*6.0*b,axis),abs(2.0*a-1.0));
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
    let velocity = mix(i.flow.xy,settings.motion.current.xy,clamp(settings.motion.current.z,0.0,1.0))*max(settings.debug.z,0.0);
    let foam_axis_length = length(settings.foam.xy);
    let foam_axis = select(vec2<f32>(0.944,0.33),settings.foam.xy/max(foam_axis_length,0.0001),foam_axis_length>0.001);
    let geometric = surface_waves(p,i.pitch);
    let contact = disturbance(i.rest_world, i.rest.w, i.body, events);
    // Include the derivative of the static shore/edge envelope, so normals
    // agree with the tapered geometry instead of lighting an invisible crest.
    let envelope = wave_envelope(i.rest.w,i.flow.w,geometric.amplitude_bound);
    let px = dpdx(p);
    let py = dpdy(p);
    let determinant = px.x*py.y-px.y*py.x;
    let inverse = select(0.0, sign(determinant)/max(abs(determinant),0.000001),abs(determinant)>0.000001);
    let ex = dpdx(envelope);
    let ey = dpdy(envelope);
    let envelope_gradient = vec2<f32>(ex*py.y-ey*px.y,ey*px.x-ex*py.x)*inverse;
    let slope = geometric.value.yz * envelope + geometric.value.x * envelope_gradient + contact.xy;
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
    // Three deliberate sky values. Derivatives soften the band boundaries only
    // as much as their pixel footprint needs, rather than blurring every crest.
    let reflected_height = max(reflected.y,0.0);
    let sky_aa = max(fwidth(reflected_height),0.012);
    var sky = mix(vec3<f32>(0.30,0.52,0.61),vec3<f32>(0.08,0.26,0.39),
        smoothstep(0.09-sky_aa,0.09+sky_aa,reflected_height));
    sky = mix(sky,vec3<f32>(0.035,0.13,0.25),
        smoothstep(0.32-max(sky_aa,0.025),0.32+max(sky_aa,0.025),reflected_height));
    let reflectance = 0.025+0.72*smoothstep(0.08,0.88,fresnel);
    color = mix(color,sky,reflectance);

    // Foam can form anywhere the actual fragment normal is steep: swell faces,
    // graded water and contact ripples. No crest-height or leading-face gate.
    let steep_activity = smoothstep(0.02,0.08,length(n.xz));
    let speed = length(velocity);
    let flow_axis = velocity/max(speed,0.0001);
    let flow_weight = smoothstep(0.15,0.8,speed);
    let foam_pattern = mix(foam_patches(p,foam_axis),
        advected_foam(p,velocity,flow_axis),flow_weight);
    let fine_visible = 1.0-smoothstep(3.0,10.0,footprint);
    let bank_boost = 1.0+clamp(settings.foam.z,0.0,1.0)*(1.0-smoothstep(0.5,3.5,i.rest.w));
    let foam = clamp(foam_pattern*steep_activity*clamp(settings.foam.w*2.4,0.0,1.0)
        *bank_boost*smoothstep(0.0,0.25,i.rest.w)*fine_visible+contact.z,0.0,0.82);

    // Current lines are a separate visual signal and remain on flat water even
    // when swells, contacts and steepness foam are absent.
    let current_lines = advected_ribbons(p,velocity,flow_axis,0.25)*flow_weight*fine_visible;
    color = mix(color,vec3<f32>(0.24,0.53,0.56),
        current_lines*clamp(settings.motion.current.w,0.0,1.0)*0.45);

    let sun = pow(max(dot(reflect(normalize(vec3<f32>(-0.4,-0.8,-0.3)),n),to_eye),0.0),72.0);
    let sun_aa = max(fwidth(sun),0.03);
    let sun_glint = smoothstep(0.3-sun_aa,0.3+sun_aa,sun);
    let highlight_pattern = mix(current_ribbons(p,foam_axis,steep_activity),
        advected_ribbons(p,velocity,flow_axis,steep_activity),flow_weight);
    let horizon_glint = (1.0-smoothstep(0.035,0.13,abs(reflected.y-0.08))) * highlight_pattern * steep_activity;
    color += vec3<f32>(0.55,0.65,0.62) * (sun_glint*0.42*(0.12+0.88*highlight_pattern*steep_activity)+horizon_glint*0.22)*fine_visible;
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
