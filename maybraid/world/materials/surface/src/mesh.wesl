//! Mesh view bindings only. Descriptor pipelines use their own light layout.
import package::lighting::{hemisphere, painted_diffuse};
import bevy_pbr::render::{
    mesh_view_bindings::{view, lights},
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    pbr_functions::apply_pbr_lighting,
    pbr_types::PbrInput,
    shadows::fetch_directional_shadow,
};

fn world_light(surface: PbrInput) -> vec3<f32> {
    @if(WORLD_PAINTED) {
        let view_z = (view.view_from_world * surface.world_position).z;
        var radiance = lights.ambient_color.rgb * hemisphere(surface.N, 1.0);
        for (var i = 0u; i < lights.n_directional_lights; i += 1u) {
            let sun = &lights.directional_lights[i];
            let diffuse = painted_diffuse(dot(surface.N, (*sun).direction_to_light));
            if (diffuse <= 0.0) { continue; }
            var visibility = 1.0;
            @if(!WORLD_NO_RECEIVE)
            if ((surface.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u &&
                ((*sun).flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
                visibility = fetch_directional_shadow(i, surface.world_position,
                    surface.world_normal, view_z, surface.frag_coord.xy);
            }
            radiance += (*sun).color.rgb * (visibility * diffuse);
        }
        return surface.material.base_color.rgb * radiance * view.exposure;
    }
    @if(!WORLD_PAINTED) {
        var input = surface;
        @if(WORLD_NO_RECEIVE)
        input.flags &= ~MESH_FLAGS_SHADOW_RECEIVER_BIT;
        return apply_pbr_lighting(input).rgb;
    }
}
