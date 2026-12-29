// World-anchored contact history. No camera input and no procedural mutation.
struct WaterDisturbanceGpu {
	origin_birth: vec4<f32>,
	motion: vec4<f32>,
	shape: vec4<f32>,
	domain: vec4<f32>,
	wet_bits: array<vec4<u32>, 2>,
}

struct WaterDisturbanceUniform {
	events: array<WaterDisturbanceGpu, 16>,
	clock: vec4<f32>,
}

fn wet_mask(event: WaterDisturbanceGpu, p: vec2<f32>) -> f32 {
	let tile = vec2<i32>(floor((p - event.domain.xy) / event.domain.z));
	if (any(tile < vec2<i32>(0)) || any(tile >= vec2<i32>(16))) {
		return 0.0;
	}
	let index = u32(tile.y * 16 + tile.x);
	let word = index / 32u;
	let bits = event.wet_bits[word / 4u][word % 4u];
	return f32((bits >> (index % 32u)) & 1u);
}

// Returns XZ height gradient and sparse crest light. Derivatives are evaluated
// before divergent branches so fragment filtering remains well-defined.
fn disturbance(rest_world: vec3<f32>, clearance: f32, body_key: f32,
	uniforms: WaterDisturbanceUniform) -> vec3<f32> {
	let footprint = max(length(fwidth(rest_world.xz)), 0.001);
	var result = vec3<f32>(0.0);
	for (var i = 0u; i < 16u; i += 1u) {
		if (i >= u32(uniforms.clock.x)) { break; }
		let event = uniforms.events[i];
		let age = uniforms.clock.y - event.origin_birth.w;
		if (age < 0.0 || age > event.shape.w || clearance <= 0.0) { continue; }
		if (event.domain.w != 0.0 && body_key != event.domain.w) { continue; }
		let height_mask = 1.0 - smoothstep(0.35, 0.75,
			abs(rest_world.y - event.origin_birth.y));
		let center = event.origin_birth.xz + event.motion.xy * age;
		let mask = wet_mask(event, rest_world.xz) * wet_mask(event, center) * height_mask;
		if (mask <= 0.0) { continue; }
		let delta = rest_world.xz - center;
		let radius = length(delta);
		let outward = delta / max(radius, 0.001);
		let ring_radius = event.shape.x + age * 1.35;
		let width = max(0.12, footprint);
		let x = (radius - ring_radius) / width;
		let band = exp(-x * x);
		let fade = pow(max(0.0, 1.0 - age / event.shape.w), 2.0);
		let heading = event.motion.zw;
		let trailing = 1.0 - smoothstep(-0.25, 0.55, dot(outward, heading));
		let direction = select(1.0, trailing, event.shape.z > 1.5);
		let broken = 0.68 + 0.32 * sin(dot(rest_world.xz, vec2<f32>(5.7, 3.2)) + age);
		let gain = event.shape.y * fade * mask * direction * broken
			* min(1.0, 0.12 / footprint);
		result += vec3<f32>(outward * (-2.0 * x * band) * gain, band * gain * 0.22);
	}
	let slope = result.xy / max(1.0, length(result.xy) / 0.35);
	return vec3<f32>(slope, min(result.z, 0.18));
}
