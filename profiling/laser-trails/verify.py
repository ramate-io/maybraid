"""Check two uncompressed 30 Hz firing range catalog takes with Pillow."""
from pathlib import Path
import sys

from PIL import Image

FAMILIES = ("Needle", "Braid", "Flame", "Arc", "Spectral", "Filigree")


def sample(directory, frame):
    with Image.open(Path(directory) / f"{frame:04}.png") as image:
        width, height = image.size
        rows = []
        for i in range(len(FAMILIES)):
            y = round(height * (0.5 + (i - 2.5) * 1.38 / 9))
            # Sample just the bore and its edges, clear of labels and endpoint flashes.
            rows.append([image.getpixel((x, y + dy))[:3]
                         for x in range(width // 4, width * 9 // 10, 3)
                         for dy in range(-4, 5)])
        return rows


def changed(a, b):
    return sum(max(abs(x - y) for x, y in zip(p, q)) > 30 for p, q in zip(a, b))


def check(directory):
    if len(list(Path(directory).glob("????.png"))) != 90:
        raise ValueError(f"{directory} needs 90 frames")
    early, full, later, released = [sample(directory, i) for i in (9, 30, 45, 89)]
    for i, name in enumerate(FAMILIES):
        lit = [sum(max(p) > 175 for p in take[i]) for take in (early, full, released)]
        if not (lit[1] > len(full[i]) * 0.1 and lit[1] > lit[0] > 0 and lit[2] == 0):
            raise ValueError(f"{name} failed growth or release in {directory}: {lit}")
        if changed(full[i], later[i]) < 5:
            raise ValueError(f"{name} has no visible motion in {directory}")
    return full


if __name__ == "__main__":
    multi, solid = map(check, sys.argv[1:])
    for i, name in enumerate(FAMILIES):
        count = changed(multi[i], solid[i])
        if count < 5:
            raise ValueError(f"{name} has no visible palette change")
        print(name, count, "samples changed between palettes")
