"""Compare the last complete shore grids from a pair of survey captures."""
import csv
from pathlib import Path
import sys

grid = {(i, j) for i in range(-32, 61) for j in range(-10, 11)}


def read(path):
    columns = {}
    complete = None
    for line in Path(path).read_text().splitlines():
        if "bed-check " in line:
            i, j, bed, water = line.split("bed-check ")[1].split()
            columns[int(i), int(j)] = (
                float(bed),
                None if water == "None" else float(water[5:-1]),
            )
        if "water-check " in line and columns.keys() == grid:
            complete = columns
            columns = {}
    if complete is None:
        raise ValueError(f"No complete grid in {path}")
    levels = {water for _, water in complete.values() if water is not None}
    if len(levels) != 1:
        raise ValueError(f"Expected one resting lake level in {path}")
    level = levels.pop()
    if any((bed < level) != (water is not None) for bed, water in complete.values()):
        raise ValueError(f"Unresolved wet cells in {path}. Wait for water publication.")
    return level, complete


level, before = read(sys.argv[1])
after_level, after = read(sys.argv[2])
assert level == after_level
gap = [key for key in grid if 20 <= key[0] <= 34]
assert all(before[key] == after[key] for key in gap)
lane = [after[key] for key in gap if key[1] >= 1]
assert all(water is not None for _, water in lane)
assert all(before[key][0] <= after[key][0] for key in grid)
print("minimum lane depth", min(water - bed for bed, water in lane), file=sys.stderr)
for cols in (before, after):
    print("wet", sum(w is not None for _, w in cols.values()), file=sys.stderr)
writer = csv.writer(sys.stdout, lineterminator="\n")
writer.writerow(["along", "across", "bed_off", "rest_off", "bed_on", "rest_on"])
for key in sorted(grid):
    writer.writerow([*key, *before[key], *after[key]])
