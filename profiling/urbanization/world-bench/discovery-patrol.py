"""Summarize real motor arrivals for one or more fixed observer captures."""
import csv
from pathlib import Path
import re
import sys

out = csv.writer(sys.stdout, lineterminator="\n")
out.writerow("run site host stairs lower_level arrivals grounded round_trips rise_m".split())
for root in map(Path, sys.argv[1:]):
    files = sorted(root.glob("*-walk/run.log")) or sorted(root.glob("*-walk.log"))
    if not files:
        raise ValueError(f"No observer logs in {root}")
    for path in files:
        text = path.read_text()
        if "END reached=true" not in text or "support search exhausted" in text:
            raise ValueError(f"Invalid controller or support run in {path}")
        events = {}
        for line in text.splitlines():
            if not line.startswith("LANDING "):
                continue
            fields = dict(re.findall(r"(\w+)=([^ ]+)", line))
            key = fields["host"], fields["kind"], int(fields["level"])
            arrival = "U" if fields["upper"] == "true" else "D"
            feet_y = float(line.split("feet=Vec3(")[1].split(",")[1])
            events.setdefault(key, []).append((arrival, feet_y, fields["grounded"] == "true"))
        site = path.parent.name if path.name == "run.log" else path.stem
        if not events:
            out.writerow([root.name, site, "", "", "", "", 0, 0, ""])
        for key, visits in events.items():
            labels = "".join(v[0] for v in visits)
            # The initial upper spawn alone never counts as a traversal.
            completed = [i for i in range(len(visits)-2)
                         if labels[i:i+3] == "UDU" and all(v[2] for v in visits[i:i+3])]
            ys = [v[1] for v in visits]
            rise = max(ys) - min(ys)
            if completed and not 3.2 < rise < 4.4:
                raise ValueError(f"Unexpected floor heights in {path} for {key}")
            out.writerow([root.name, site, *key, labels, sum(v[2] for v in visits),
                          len(completed), round(rise, 2)])
