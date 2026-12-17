"""Summarize the Durham river_scale diagnostic. Pass before.scan [after.scan]."""
import bisect
import csv
import itertools
import math
import statistics
import sys

REGIONS = {"40.96 km": (0, 6, 13, 15), "81.92 km": (1, 4, 8, 9), "163.84 km": (2, 42, 71, 127)}

def chord(path, positions, station, half):
    left, right = station - half, station + half
    if left < 0 or right > positions[-1]:
        return None
    def at(s):
        i = max(1, bisect.bisect_left(positions, s))
        fraction = (s - positions[i-1]) / (positions[i] - positions[i-1])
        return tuple(a + (b-a) * fraction for a,b in zip(path[i-1],path[i]))
    x, z = at(left)
    X, Z = at(right)
    length = max(0.001, math.hypot(X-x,Z-z))
    start = bisect.bisect_right(positions, left)
    end = bisect.bisect_left(positions, right)
    return max((abs((X-x)*(v-z)-(Z-z)*(u-x))/length for u,v in path[start:end]), default=0.0)

def parse(filename):
    reaches = []
    passed = False
    with open(filename) as f:
        for line in f:
            if line.startswith("test result: ok. 1 passed;"):
                passed = True
            # --test-threads=1 prints the test name just before the first record.
            parts = line.rsplit(" ... ",1)[-1].split()
            if not parts:
                continue
            if parts[0]=="r":
                _, seed, key, length, nominal, area, head, bends, sediment = parts
                path, samples = [], []
                r = dict(seed=int(seed), key=int(key), length=float(length), nominal=float(nominal),
                         head=head=="true", path=path, samples=samples)
                reaches.append(r)
            if parts[0]=="p":
                path.append(tuple(map(float,parts[1:])))
            if parts[0] in ("skip","w"):
                if not samples:
                    pos = list(itertools.accumulate([0.]+[math.dist(a,b) for a,b in zip(path,path[1:])]))
                distance, weight = map(float,parts[1:3])
                width = sum(map(float,parts[3:5])) if parts[0]=="w" else None
                samples.append(dict(distance=distance, weight=weight, width=width,
                                    d500=chord(path,pos,distance,250),
                                    d1000=chord(path,pos,distance,500)))
    if not passed or not reaches:
        raise ValueError(f"{filename} is missing the completed survey")
    return reaches

def length(samples):
    return sum(s["weight"] for s in samples)

def percentage(samples, test):
    if not samples:
        return ""
    return round(100 * length(s for s in samples if test(s)) / length(samples), 2)

def percentile(samples, p):
    remaining = length(samples) * p
    for s in sorted(samples, key=lambda s: s["width"]):
        remaining -= s["weight"]
        if remaining <= 0:
            return s["width"]

def variation(reach):
    # Same exclusion around both endpoints as Durham's wet-width test.
    margin = 2.5 * reach["nominal"]
    interior = [s for s in reach["samples"] if s["width"] is not None and
                margin <= s["distance"] <= reach["length"]-margin]
    if len(interior) >= 12:
        return (percentile(interior,.9)-percentile(interior,.1)) / percentile(interior,.5)

def summarize(reaches, band=None):
    all_samples = [s for r in reaches for s in r["samples"]]
    wet = [s for s in all_samples if s["width"] is not None and (band is None or band(s["width"]))]
    if not wet:
        return None
    straight = [s for s in wet if s["d1000"] is not None]
    short = [s for s in wet if s["d500"] is not None]
    spreads = [v for r in reaches if (v:=variation(r)) is not None] if band is None else []
    return dict(
        reaches=len(reaches) if not band else "",
        stations=len(wet),
        measured_km=round(length(wet)/1000),
        outside_lakes_km=round(length(all_samples)/1000) if not band else "",
        p10_m=round(percentile(wet,.1),1),
        median_m=round(percentile(wet,.5),1),
        p90_m=round(percentile(wet,.9),1),
        at_least_200m_pct=percentage(wet,lambda s:s["width"]>=200),
        eligible_1km=len(straight),
        within_1m_1km_pct=percentage(straight,lambda s:s["d1000"]<=1),
        within_5m_1km_pct=percentage(straight,lambda s:s["d1000"]<=5),
        eligible_500m=len(short),
        within_1m_500m_pct=percentage(short,lambda s:s["d500"]<=1),
        within_5m_500m_pct=percentage(short,lambda s:s["d500"]<=5),
        interior_reaches=len(spreads) if not band else "",
        median_spread_pct=round(100*statistics.median(spreads),2) if spreads else "",
    )

def compare(files):
    runs = [parse(filename) for filename in files]
    seeds = {r["seed"] for r in runs[-1]}
    writer = None
    for label, reaches in zip(files,runs):
        if not seeds.issubset({r["seed"] for r in reaches}):
            raise ValueError("Missing seeds in the reference sample")
        reaches = [r for r in reaches if r["seed"] in seeds]
        groups = [("pooled",reaches)]
        groups += [(name,[r for r in reaches if r["seed"] in group]) for name,group in REGIONS.items()]
        groups += [(f"seed {seed}",[r for r in reaches if r["seed"]==seed]) for seed in sorted(seeds)]
        groups += [("headwaters",[r for r in reaches if r["head"]])]
        stats = [(name,summarize(group)) for name,group in groups]
        for lo,hi in [(0,20),(20,50),(50,100),(100,200),(200,math.inf)]:
            stats.append((f"{lo}-{hi} m",summarize(reaches,lambda width:lo<=width<hi)))
        if not writer:
            writer = csv.writer(sys.stdout,lineterminator="\n")
            writer.writerow(["run","group",*stats[0][1].keys()])
        for name,data in stats:
            if data:
                writer.writerow([label,name,*data.values()])

if __name__=="__main__":
    compare(sys.argv[1:])
