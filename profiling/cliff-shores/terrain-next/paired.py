"""Compare equivalent positions only when the reach geometry and stationing match."""
from compare import csv, length, parse, percentage, percentile, sys

def paired(before, after):
    lookup = {(r["seed"],r["key"]):r for r in before}
    rows = []
    for r in after:
        reference = lookup.get((r["seed"],r["key"]))
        if not reference or r["path"] != reference["path"]:
            continue
        old = {s["distance"]:s for s in reference["samples"]}
        for sample in r["samples"]:
            prior = old.get(sample["distance"])
            if not prior or prior["weight"] != sample["weight"]:
                continue
            if sample["width"] is None or prior["width"] is None:
                continue
            diff = sample["width"] - prior["width"]
            rows.append(dict(seed=r["seed"],weight=sample["weight"],width=abs(diff),delta=diff,
                             old=prior["width"],new=sample["width"]))
    return rows

def write(rows):
    if not rows:
        raise ValueError("No stations matched between scans")
    groups = [("pooled",rows)]
    groups.extend((f"seed {seed}",[s for s in rows if s["seed"]==seed]) for seed in sorted({s["seed"] for s in rows}))
    for lo, hi in [(0,20),(20,50),(50,100),(100,200),(200,float("inf"))]:
        groups.append((f"{lo}-{hi} m",[s for s in rows if lo<=s["old"]<hi]))
    writer=csv.writer(sys.stdout,lineterminator="\n")
    writer.writerow(["baseline_group","stations","measured_km","mean_delta_m","median_abs_m","p90_abs_m","narrower_over_5pct","wider_over_5pct"])
    for name, samples in groups:
        if samples:
            writer.writerow([name, len(samples), round(length(samples)/1000),
                             round(sum(s["weight"] * s["delta"] for s in samples)/length(samples),2),
                             round(percentile(samples,.5),2), round(percentile(samples,.9),2),
                             percentage(samples,lambda s:s["new"]<s["old"]*.95),
                             percentage(samples,lambda s:s["new"]>s["old"]*1.05)])

if __name__=="__main__":
    write(paired(*map(parse,sys.argv[1:])))
