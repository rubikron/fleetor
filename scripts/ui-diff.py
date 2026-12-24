#!/usr/bin/env python3
"""Compare two folders of screenshots pixel by pixel (docs/ui-testing.md, layer 2).

usage: scripts/ui-diff.py <before-dir> <after-dir> [--fail-over N]

Prints one line per PNG: same, missing, or how many pixels changed, the box they
sit in and the largest channel step. macOS only: it decodes with sips.
"""
import os
import struct
import subprocess
import sys
import tempfile


def pixels(png, tmp):
    bmp = os.path.join(tmp, os.path.basename(png) + ".bmp")
    subprocess.run(["sips", "-s", "format", "bmp", png, "--out", bmp], check=True, capture_output=True)
    data = open(bmp, "rb").read()
    off = struct.unpack("<I", data[10:14])[0]
    w, h = struct.unpack("<i", data[18:22])[0], struct.unpack("<i", data[22:26])[0]
    bpp = struct.unpack("<H", data[28:30])[0] // 8
    row = ((w * bpp + 3) // 4) * 4
    rows = [data[off + y * row: off + y * row + w * bpp] for y in range(abs(h))]
    return w, abs(h), bpp, (rows if h < 0 else rows[::-1])


def compare(a, b, tmp):
    wa, ha, bpp, ra = pixels(a, tmp)
    wb, hb, _, rb = pixels(b, tmp)
    if (wa, ha) != (wb, hb):
        return f"size {wa}x{ha} -> {wb}x{hb}", wa * ha
    n, box, step = 0, [wa, ha, -1, -1], 0
    for y in range(ha):
        if ra[y] == rb[y]:
            continue
        for x in range(wa):
            p, q = ra[y][x * bpp: x * bpp + 3], rb[y][x * bpp: x * bpp + 3]
            if p != q:
                n += 1
                step = max(step, *(abs(i - j) for i, j in zip(p, q)))
                box = [min(box[0], x), min(box[1], y), max(box[2], x), max(box[3], y)]
    if not n:
        return "same", 0
    return f"{n} px changed in ({box[0]},{box[1]})-({box[2]},{box[3]}), largest step {step}", n


def main():
    args = sys.argv[1:]
    limit = None
    if "--fail-over" in args:
        i = args.index("--fail-over")
        limit = int(args[i + 1])
        del args[i:i + 2]
    if len(args) != 2:
        sys.exit(__doc__)
    before, after = args
    names = sorted(set(f for d in (before, after) for f in os.listdir(d) if f.endswith(".png")))
    worst = 0
    with tempfile.TemporaryDirectory() as tmp:
        for name in names:
            a, b = os.path.join(before, name), os.path.join(after, name)
            if not os.path.exists(a) or not os.path.exists(b):
                print(f"{name}: missing in {'before' if not os.path.exists(a) else 'after'}")
                continue
            text, n = compare(a, b, tmp)
            worst = max(worst, n)
            print(f"{name}: {text}")
    if limit is not None and worst > limit:
        sys.exit(1)


if __name__ == "__main__":
    main()
