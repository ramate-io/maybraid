import terrain_rock_field::record::{Rock,rotate};
import vegetation_shaders::wesl::hash::hash_u32_to_unit;

@group(0) @binding(0) var<storage, read> blocks: array<Rock>;
@group(0) @binding(1) var<storage, read> dirty: array<u32>;
@group(0) @binding(2) var<storage, read_write> pieces: array<Rock>;

// Each lane owns three slots, including zeros for a retired block.
@compute @workgroup_size(48)
fn populate(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let i = dirty[group.x] * 48u + lane;
    let rock = blocks[i];
    pieces[3u*i] = rock;
    for (var j=1u; j<=2u; j+=1u) {
        var chip = rock;
        let seed = u32(rock.half_seed.w) ^ (j*75891u);
        let variation = hash_u32_to_unit(seed);
        let size = min(0.39, 0.62 / max(0.1,rock.half_seed.y)) * (0.57+0.43*variation);
        let shift = rotate(vec2<f32>(variation-0.5,select(-0.99,0.99,j==1u))*rock.half_seed.xz,rock.axis.xy);
        let foot = rock.center_kind.xz + shift;
        let y = rock.pigment.w + rock.half_seed.y * size * 0.28;
        chip.center_kind = vec4<f32>(foot.x,y,foot.y,rock.center_kind.w);
        // Chips have no collider, even beside broad, shallow shelves.
        let half = rock.half_seed.xyz*size*vec3<f32>(0.75+variation,1.0,1.35-variation*0.5);
        chip.half_seed = vec4<f32>(min(half,vec3<f32>(0.8)),f32(seed));
        pieces[3u*i+j] = chip;
    }
}
