"""Summarize a paired Durham capture. Redirect stdout to keep the per-frame values."""
import csv
from pathlib import Path
import re
from statistics import median
import sys


def read(path):
    log = Path(path).read_text()
    frames = re.findall(
        r"patches=(\d+) structural=(\d+) views=5 upload=(\d+) resident=(\d+) prepare_us=(\d+)",
        log,
    )
    counts = [int(value) for value in re.findall(r"camera selected=(\d+)", log)]
    return (
        int(re.findall(r"fixture trees (\d+)", log)[-1]),
        [tuple(map(int, frame)) for frame in frames],
        counts,
    )


off, baseline, off_counts = read(sys.argv[1])
on, samples, counts = read(sys.argv[2])
if off != on or baseline or off_counts or not samples or not counts:
    raise ValueError("Expected matching forest counts and active rock views only in the on arm")
print(f"trees={on} camera_selected={min(counts)}..{max(counts)}", file=sys.stderr)
for label, dirty in (("unchanged", False), ("changing", True)):
    # Per view there are 96 camera bytes and 16 indirect reset bytes.
    subset = [row for row in samples if (row[2] > 5 * 112) == dirty]
    if subset:
        print(
            label,
            f"n={len(subset)} median_prepare_us={median(row[4] for row in subset)}",
            f"max_upload={max(row[2] for row in subset)}",
            file=sys.stderr,
        )
writer = csv.writer(sys.stdout, lineterminator="\n")
writer.writerow(["patches", "blocks", "upload_B", "buffer_B", "prepare_us"])
writer.writerows(samples)
