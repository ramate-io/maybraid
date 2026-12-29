"""Compare the same bank at similar positions and bearings in two shore_scan logs."""

import math
import sys
from pathlib import Path


def profiles(path):
    rows = {}
    for line in Path(path).read_text().splitlines():
        if line.startswith("face "):
            _, seed, kind, key, ray, *samples = line.split()
            rows[seed, kind, key, ray] = tuple(map(float, samples))
    if not rows:
        raise ValueError(f"No bank profiles in {path}")
    return rows


def matched(a, b):
    # Within 5 m of the same edge, about 6 degrees and 1 m of datum.
    return (math.dist(a[:2], b[:2]) <= 5
            and math.dist(a[2:4], b[2:4]) < 0.1
            and abs(a[4] - b[4]) < 1)


def report(before, after):
    print("kind,seed,pairs,steep_before,steep_after,low_before,low_after")
    common = [key for key in before.keys() & after.keys()
              if matched(before[key], after[key])]
    for kind in ("r", "l"):
        banks = [key for key in common if key[1] == kind]
        seeds = sorted({key[0] for key in banks}, key=int)
        for seed in seeds + ["all"]:
            keys = [key for key in banks if seed == "all" or key[0] == seed]
            steep = [sum(data[k][6] >= 40 and data[k][7] >= 40 for k in keys)
                     for data in (before, after)]
            low = [sum(data[k][6] < 15 for k in keys) for data in (before, after)]
            print(kind, seed, len(keys), *steep, *low, sep=",")


if __name__ == "__main__":
    report(profiles(sys.argv[1]), profiles(sys.argv[2]))
