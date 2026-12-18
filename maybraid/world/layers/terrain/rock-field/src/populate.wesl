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
        let size = min(0.26, 0.43 / max(0.1,rock.half_seed.y)) * (0.6+0.4*variation);
        let shift = rotate(vec2<f32>(variation-0.5,select(-0.82,0.82,j==1u))*rock.half_seed.xz,rock.axis.xy);
        let drop = rock.half_seed.y*0.32;
        chip.center_kind += vec4<f32>(shift.x,-drop,shift.y,0.0);
        chip.half_seed = vec4<f32>(rock.half_seed.xyz*size,f32(seed));
        pieces[3u*i+j] = chip;
    }
}
