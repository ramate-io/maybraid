"""Check the published district masks against the bound bodies and Kin roots."""
import csv
from pathlib import Path
import sys

root = Path(sys.argv[1])
enabled = sys.argv[2] == "on"
out = csv.writer(sys.stdout, lineterminator="\n")
out.writerow("case samples occupied_samples four_together max_live max_draw_entities hidden_downed_samples legacy duplicates".split())
for site in ("suns", "iron", "exchange", "palm"):
    for mode in ("still", "walk"):
        case = f"{site}-{mode}"
        path = root / f"{case}.log"
        if not path.exists():
            path = root / case / "run.log"
        log = path.read_text()
        samples = []
        for line in log.splitlines():
            if not line.startswith("KIN "):
                continue
            fields = dict(field.split("=") for field in line.split()[1:])
            if fields.pop("mode") != "Adaptive":
                raise ValueError(f"{case} requires adaptive Kin")
            data = {k: int(v) for k, v in fields.items()}
            active = data["live"]
            if (data["bound"] & ~data["hidden"] != data["mask"]
                    or data["hidden"] & ~data["downed"] or bin(data["bound"]).count("1") != active
                    or data["bound"] & ~127 or data["kin"] != active or data["legacy"]
                    or data["duplicates"] or data["draws"] != int(data["mask"] != 0)):
                raise ValueError(f"{case} inconsistent resident publication on {line}")
            samples.append(data)
        if enabled and not any(s["mask"] & 15 == 15 for s in samples):
            raise ValueError(f"{case} has no sampled four-member patch")
        if not enabled and (samples or "RESIDENTS " in log):
            raise ValueError(f"{case} control unexpectedly contains residents")
        out.writerow([case, len(samples), sum(s["mask"] > 0 for s in samples),
                      sum(s["mask"] & 15 == 15 for s in samples),
                      *(max((s[k] for s in samples), default=0)
                        for k in ("live", "draws")), sum(s["hidden"] != 0 for s in samples),
                      sum(s["legacy"] for s in samples), sum(s["duplicates"] for s in samples)])
