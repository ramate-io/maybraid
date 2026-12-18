# Rock field

Start Discovery with the GPU forest settings you normally use. Set
`MAYBRAID_ROCKS=on` to add rock detail or leave it unset for the baseline.
`debug` colors blocks by owner, marks the smaller LOD in blue and draws
96 m owner bounds. `MAYBRAID_ROCK_STATS=1` enables extra logging and an
asynchronous four-byte copy of each indirect count for validation. Leave
it unset for frame timing. The field requires compute, vertex storage,
indirect execution and four storage buffers per shader stage.

## Ownership

Each coarse owner runs a bounded sampler against the published Durham cells
and their fill supports. A missing dependency defers the entire owner.
The address of each candidate is independent of the outcome for earlier
candidates. The first 48 accepted structural records fit one slot. A
session restart retires the work and the slot contents. One workgroup per
changed slot generates side fragments into persistent GPU storage.
One invocation per possible piece appends at most one index per view.
The camera drops chips below five pixels, structural blocks below two.
Directional shadow views retain only structural silhouettes.

The fixed upper bound for 81 owners is 3,888 structural records, 11,664
piece slots and 995,652 bytes of shared buffers. Each view reserves another
46,768 bytes. Changed slots cost 3,072 bytes of records plus a four-byte
slot index. Each view writes 96 camera bytes and a 16-byte indirect reset.
These are logical buffer sizes, excluding driver allocation granularity.

## Validation

```sh
cargo test -p terrain-rock-field --lib
cargo build -p maybraid-world --lib
```

Terrain edges can expose a seam between the analytical surface and a coarse
triangle. Rock density is independent of the forest. The draft does not yet
reserve root or grass exclusion areas across the two catalogs.
