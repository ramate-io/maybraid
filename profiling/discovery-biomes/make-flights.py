"""Write one still-camera agent script per survey pose. Does not launch the game."""

import argparse
import csv
import json
from pathlib import Path


def flight(row, warmup):
    name = "biome-" + row["view"]
    pose = " ".join(row[k] for k in ("x_m", "y_m", "z_m", "yaw_rad", "pitch_rad"))
    yield {"cmd": "start", "xz": [float(row["x_m"]), float(row["z_m"])]}
    yield {"cmd": "scenario", "name": name + "-warmup", "mark": "start"}
    for line in ("sky noon", "sky pause", "mode free"):
        yield {"cmd": "console", "line": line}
    yield {"cmd": "wait", "secs": 1}
    yield {"cmd": "console", "line": "diagnostics camera " + pose}
    yield {"cmd": "wait", "secs": warmup}
    yield {"cmd": "console", "line": "diagnostics camera"}
    yield {"cmd": "scenario", "name": name + "-warmup", "mark": "end"}
    yield {"cmd": "scenario", "name": name, "mark": "start"}
    yield {"cmd": "wait", "secs": 30}
    yield {"cmd": "scenario", "name": name, "mark": "end"}
    yield {"cmd": "console", "line": "diagnostics camera"}
    yield {"cmd": "wait", "secs": 1}
    yield {"cmd": "quit"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="New output directory")
    parser.add_argument("--warmup", type=int, default=30)
    parser.add_argument(
        "--floors", action="store_true", help="Use the ground-cover A/B cameras"
    )
    args = parser.parse_args()
    if args.warmup < 30:
        parser.error("Use at least 30 seconds of warmup")
    args.output.mkdir(parents=True)
    table = "floor-views.csv" if args.floors else "views.csv"
    with Path(__file__).with_name(table).open(newline="") as source:
        for row in csv.DictReader(source):
            target = args.output / row["group"] / (row["view"] + ".jsonl")
            target.parent.mkdir(exist_ok=True)
            with target.open("x") as f:
                for command in flight(row, args.warmup):
                    print(json.dumps(command, separators=(",", ":")), file=f)


if __name__ == "__main__":
    main()
