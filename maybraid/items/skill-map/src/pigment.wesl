// Linear colours for both land tiles and airborne pigment. Each pair
// accepts its land and power shader IDs, including water on that map.
fn map_pigment(k:f32) -> vec3<f32> {
    if k==5. || k==3. {return vec3<f32>(0.34,0.49,0.30);}
    if k==6. || k==8. {return vec3<f32>(0.69,0.398,0.111);}
    if k==7. || k==9. {return vec3<f32>(0.37,0.22,0.54);}
    return vec3<f32>(0.68,0.21,0.102);
}

fn map_wash(k:f32, strength:f32) -> vec3<f32> {
    return mix(vec3<f32>(0.008,0.026,0.039),map_pigment(k),strength);
}
