"""Check a complete Discovery pair for each site and export summary CSV."""
import csv
import math
from pathlib import Path
import statistics
import sys

root = Path(sys.argv[1])
out = csv.writer(sys.stdout)
out.writerow("district mode frames fps p50_ms p95_ms p99_ms max_ms over33 over50 grounded min_pages max_pages max_parts".split())
for site in ("suns", "iron", "exchange", "palm"):
    for mode, filename, timing in (("still", "quarters-73.csv", "frame_ms"), ("walk", "walk.csv", "ms")):
        with (root / f"{site}-{mode}" / filename).open() as stream:
            rows = list(csv.DictReader(stream))
        if not rows or any((r["width"], r["height"]) != ("1920", "1080") for r in rows):
            raise ValueError(f"{site}-{mode} needs fullscreen 1080p samples")
        if mode == "still" and [(int(r["pass"]), int(r["sample"])) for r in rows] != [divmod(i, 180) for i in range(720)]:
            raise ValueError(f"{site} missing pose or sample")
        if mode == "walk" and {r["leg"] for r in rows} != {"0", "1"}:
            raise ValueError(f"{site} missing return leg")
        pages = [int(r["pages"]) for r in rows]
        if min(pages) < 1:
            raise ValueError(f"{site} lost all GPU pages")
        ms = sorted(float(r[timing]) for r in rows)
        out.writerow([site, mode, len(ms), round(1000 / statistics.mean(ms), 2),
                      *(round(ms[math.ceil(len(ms) * p) - 1], 3) for p in (0.5, 0.95, 0.99, 1)),
                      *(sum(t > threshold for t in ms) for threshold in (33, 50)),
                      round(statistics.mean(int(r["grounded"]) for r in rows), 4) if mode == "walk" else "",
                      min(pages), max(pages), max(int(r["parts"]) for r in rows)])
