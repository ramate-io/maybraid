# Where water meets rock

See [River bars and lake beaches](deposition.md) for the follow-up comparison including underwater approaches. The original measurements below cover the cliff pass alone.

The comparison starts from [#1708](https://github.com/ramate-io/maybraid/pull/1708). The local rim specifies the **minimum ground height** required to contain water. A cliff that reaches that height can meet the channel directly. At a low bank the rim still raises the ground, and the apron blends the fill back into the surrounding terrain.

## How the profiles change

The river planner surveys the two sides separately. A steep rise beside the valley or a deeply cut, confined reach can bring the toe of the wall inward to 0.9 times the nominal channel radius. This allows for the wet channel contracting along its path. The meander planner keeps the whole channel radius inside the surveyed corridor. The extra 0–20 m of clearance depends on the rock at the limiting section. Open valley floors can still reach 11 channel radii.

The local widths vary by reach or lake, with continuous interpolation between sediment types. All lobes of a lake share their dimensions. The apron only adds material on low ground, including on islands.

| Material | Rim width | Apron width |
| --- | ---: | ---: |
| Rock | 7–14 m | 24–48 m |
| Alluvium | 30–40 m | 132–176 m |

The lake profile concentrates relief above and below water where a dry hillside meets a submerged basin floor. A shared exposure field makes headlands and sheltered stretches possible along the same lake. The remapping holds the waterline, dry crest and submerged floor fixed. Other terrain passes and local deposits can still affect the visible shore.

## Matched terrain samples

The [four-seed survey](profiles.csv) compares the regional terrain and resting water before fine terrain and rendering. A steep bank here rises at least 40 m above the water 30 m inland and remains at least 40 m above it at 100 m. This second check removes narrow berms. A low bank rises less than 15 m at 30 m.

| Sample | Matched pairs | Steep on #1708 | Steep after | Low on #1708 | Low after |
| --- | ---: | ---: | ---: | ---: | ---: |
| River | 5,371 | 26 | 67 | 3,943 | 3,902 |
| Lake | 1,851 | 321 | 438 | 941 | 824 |

Each river probe starts at a sampled segment midpoint and runs perpendicular to the channel. Lake probes follow 96 spokes per qualifying bowl. Bisection finds a wet-to-dry crossing where the ray brackets one. A ray crossing several shores can select an island edge. The comparison requires matching feature and ray IDs, positions within 5 m, water levels within 1 m, and a difference of less than 0.1 between the unit direction vectors. This excludes many rerouted bends. These proportions describe matched samples only. They do not estimate shoreline length. All four seeds contributed river pairs, and seeds 1 and 71 contributed lake pairs.

## Captures

Each pair uses the same camera pose, shader time and grid of 36 terrain meshes. The finite capture patch can end visibly in the distance.

On the seed 42 bend, the far bank now meets the water directly. At the sampled cross-section, 30 m inland, the far bank rises 81 m and the near bank rises 3 m. On the baseline the far bank rose 6 m.

[Seed 42 bend](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/bend.jpg)

On seed 71 the grassy slope now ends at a rock face. The coarse profile near the center of the view rises 61 m at 30 m inland, up from 16 m. The bright terrain material and the repeating reflection pattern are unchanged.

[Seed 71 lake](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/lake.jpg)

Seed 1 shows why steep water alone should not force the two banks into a narrow slot. The wide meadow is suppressed on this rapid, while the two sides keep independent setbacks. One bank rises 8 m within 30 m of the water and the other rises 28 m. The course itself is still quite straight.

[Seed 1 gorge](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/gorge.jpg)

The wider seed 71 river view shows the limits of resolving a steep bank with 11.5 m mesh spacing. The channel edge is noticeably jagged here.

[Seed 71 river](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river.jpg)

The closer camera uses a 5 m grid on the same stretch. Visible steps remain at this spacing, especially along the near bank. The capture edge also shows at the top of the frame.

[Seed 71 river, closer view](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/close.jpg)

## Reproduce

From the repository root, run the following commands on both revisions with a display available. For the baseline survey, copy the new `shore_scan.rs` into the same test directory on #1708 and add `mod shore_scan;` alongside `mod channel_metrics;` in `basin/tests.rs`. The survey is test-only.

```sh
cargo test --locked -p durham --lib shore_scan -- --ignored --nocapture > profiles.log
# Keep one log per revision.
python3 profiling/cliff-shores/compare.py 1708.log revised.log

capture_shore() {
  name=$1
  shift
  cargo run -p durham-playground -- capture --width 960 --height 540 --res2 5 \
    --warmup-seconds 6 --timeout-seconds 620 --radius 3 --output "captures/$name" --time 2 "$@"
}
capture_shore bend --seed 42 --cell-size 435 --camera 126615 112 95930 --target 126978 -173 95573
capture_shore lake --seed 71 --cell-size 360 --camera 95246 -352 85420 --target 94825 -538 85200
capture_shore gorge --seed 1 --cell-size 340 --camera 55924 359 4833 --target 55717 215 4412
capture_shore close --seed 71 --cell-size 160 --camera 23955 121 139241 --target 23915 24 139042
capture_shore river --seed 71 --cell-size 368 --camera 24110 275 139408 --target 23902 40 139037
```
