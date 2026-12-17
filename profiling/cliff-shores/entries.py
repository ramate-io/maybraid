"""Compare shore_scan logs on identical survey rays, allowing the wet edge to move."""

import math
import sys

from compare import profiles


def origin(v):
    x, z, dx, dz, _, _, _, _, distance, *_ = v
    return x - dx * distance, z - dz * distance


def same_ray(a, b):
    # Recover the original reach station or lake centre from each observed edge.
    return (math.dist(origin(a), origin(b)) < 1
            and math.dist(a[2:4], b[2:4]) < 0.01
            and abs(a[4] - b[4]) < 0.1)


def entry(v):
    _, _, _, _, _, rise10, _, _, _, rise5, depth5, depth10, _ = v
    return (0 <= rise5 <= 1 and 0 <= rise10 <= 2
            and 0 < depth5 <= 1 and 0 < depth10 <= 2)


def steep(v):
    return min(v[6], v[7]) >= 40


def report(before, after):
    common = [k for k in before.keys() & after.keys() if same_ray(before[k], after[k])]
    print("kind,seed,pairs,entries_before,entries_after,steep_before,steep_after,"
          "shallow20_before,shallow20_after")
    for kind in ("r", "l"):
        banks = [key for key in common if key[1] == kind]
        seeds = sorted({key[0] for key in banks}, key=int)
        for seed in seeds + ["all"]:
            keys = [k for k in banks if seed == "all" or k[0] == seed]
            counts = [sum(test(data[k]) for k in keys)
                      for test in (entry, steep, lambda v: 0 < v[12] <= 2)
                      for data in (before, after)]
            print(kind, seed, len(keys), *counts, sep=",")


if __name__ == "__main__":
    report(profiles(sys.argv[1]), profiles(sys.argv[2]))
