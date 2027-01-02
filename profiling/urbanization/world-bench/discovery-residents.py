"""Validate seed 73 walk roster samples at the fixed Discovery street heights."""
import csv
from pathlib import Path
import re
import sys

root = Path(sys.argv[1])
out = csv.writer(sys.stdout)
out.writerow("site samples min_live max_live max_moved max_held min_y max_y".split())
for site in ("suns", "iron", "exchange", "palm"):
    log = root / f"{site}-walk.log"
    if not log.exists():
        log = root / f"{site}-walk" / "run.log"
    street = -420.88 if site == "palm" else -422.88
    samples = []
    scoring = False
    admitted = False
    street_poses = []
    for line in log.read_text().splitlines():
        if line.startswith("RESIDENT ") and "lane=" in line:
            if int(re.search(r"lane=(\d+)", line).group(1)) < 4:
                street_poses.append(float(line.split("Vec3(")[1].split(",")[1]))
        if line.startswith("INTERVAL 1 "):
            scoring = True
        if not line.startswith("RESIDENTS "):
            continue
        fields = dict(re.findall(r"(\w+)=([^ ]+)", line))
        low, high = map(float, fields["y"].split(".."))
        count, held_count = int(fields["members"]), int(fields["held"])
        if street_poses:
            admitted |= (len(street_poses) == 4 and not held_count
                         and all(street < y < street + 3 for y in street_poses))
            street_poses.clear()
        elif count == 4 and held_count == 0 and street < low <= high < street + 3:
            admitted = True
        if scoring:
            samples.append((count, int(fields["moved"]), held_count, low, high))
    if not samples:
        raise ValueError(f"{site} missing post-settle roster observations")
    live, moved, held, low, high = zip(*samples)
    out.writerow([site, len(samples), min(live), max(live), max(moved), max(held), min(low), max(high)])
    if not admitted:
        raise ValueError(f"{site} never saw four released members near the street")
