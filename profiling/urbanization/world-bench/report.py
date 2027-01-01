"""Validate complete four-quarter runs and summarize wall-clock intervals."""
import argparse
import csv
import math
import statistics
from pathlib import Path


def report(path, samples):
    with path.open(newline="") as f:
        rows = list(csv.DictReader(f))
    if len(rows) != samples * 16:
        raise ValueError(f"{path} has {len(rows)} rows, expected {samples * 16}")
    seed = rows[0]["seed"]
    size = rows[0]["width"], rows[0]["height"]
    if min(map(int, size)) < 1:
        raise ValueError("no active viewport")
    print(f"Seed {seed} at {'x'.join(size)}, {samples} frames per view")
    print("   view                 p50 ms    p95 ms     parts   pages   lamps  floors")
    seen = set()
    for index in range(16):
        group = rows[index * samples:(index + 1) * samples]
        name = group[0]["view"]
        times = []
        for frame, row in enumerate(group):
            if (row["seed"], int(row["pass"]), row["view"], int(row["sample"])) != (
                seed, index, name, frame
            ) or (row["width"], row["height"]) != size:
                raise ValueError(f"mixed or out-of-order samples at {index}/{frame}")
            ms = float(row["frame_ms"])
            if not math.isfinite(ms) or ms <= 0:
                raise ValueError(f"invalid frame interval at {name}")
            times.append(ms)
        counts = {tuple(int(row[k]) for k in ("parts", "pages", "lamps", "floors"))
                  for row in group}
        if len(counts) != 1:
            raise ValueError(f"residency changed during {name}")
        parts, pages, lamps, floors = counts.pop()
        if min(parts, pages) <= 0 or not 0 <= floors <= 8:
            raise ValueError(f"invalid resident counts at {name}")
        state = name, parts, pages, lamps, floors
        if index % 4 == 0:
            distant = state
            if floors:
                raise ValueError(f"distant view {name} still has room pages")
        if index % 4 == 3:
            if state != distant:
                raise ValueError(f"residency did not return to baseline after {name}")
        elif name in seen:
            raise ValueError(f"duplicate view {name}")
        seen.add(name)
        if name in ("saffron-home", "palm-observatory") and floors == 0:
            raise ValueError(f"empty interior at {name}")
        p95 = sorted(times)[math.ceil(0.95 * samples) - 1]
        print(f"{index:2} {name:18} {statistics.median(times):8.2f} {p95:9.2f}"
              f" {parts:9} {pages:7} {lamps:7} {floors:7}")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--samples", type=int, default=240)
    cli.add_argument("files", type=Path, nargs="+")
    args = cli.parse_args()
    if args.samples < 1:
        cli.error("samples must be positive")
    for file in args.files:
        report(file, args.samples)
