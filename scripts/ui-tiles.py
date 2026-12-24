#!/usr/bin/env python3
"""Split screenshots into tiles for a close review (docs/ui-testing.md, design review).

usage: scripts/ui-tiles.py <png-or-dir> <outdir> [--cols N] [--rows N] [--overlap PX]

Writes <name>-r<row>c<col>.png per tile, row 1 at the top. Tiles overlap a little so
nothing on a seam is missed. macOS only: it decodes and encodes with sips.
"""
import os
import struct
import subprocess
import sys
import tempfile


def load(png, tmp):
    bmp = os.path.join(tmp, "in.bmp")
    subprocess.run(["sips", "-s", "format", "bmp", png, "--out", bmp], check=True, capture_output=True)
    data = open(bmp, "rb").read()
    off = struct.unpack("<I", data[10:14])[0]
    w, h = struct.unpack("<i", data[18:22])[0], struct.unpack("<i", data[22:26])[0]
    bpp = struct.unpack("<H", data[28:30])[0] // 8
    row = ((w * bpp + 3) // 4) * 4
    rows = [data[off + y * row: off + y * row + w * bpp] for y in range(abs(h))]
    return data[:off], w, bpp, (rows if h < 0 else rows[::-1])


def save(header, bpp, rows, x0, x1, out, tmp):
    w, h = x1 - x0, len(rows)
    pad = b"\0" * ((4 - (w * bpp) % 4) % 4)
    body = b"".join(r[x0 * bpp: x1 * bpp] + pad for r in rows)
    hdr = bytearray(header)
    struct.pack_into("<I", hdr, 2, len(hdr) + len(body))
    struct.pack_into("<i", hdr, 18, w)
    struct.pack_into("<i", hdr, 22, -h)
    struct.pack_into("<I", hdr, 34, len(body))
    bmp = os.path.join(tmp, "out.bmp")
    open(bmp, "wb").write(bytes(hdr) + body)
    subprocess.run(["sips", "-s", "format", "png", bmp, "--out", out], check=True, capture_output=True)


def main():
    args = sys.argv[1:]
    opts = {"--cols": 3, "--rows": 2, "--overlap": 40}
    for key in list(opts):
        if key in args:
            i = args.index(key)
            opts[key] = int(args[i + 1])
            del args[i:i + 2]
    if len(args) != 2:
        sys.exit(__doc__)
    src, outdir = args
    os.makedirs(outdir, exist_ok=True)
    files = [src] if os.path.isfile(src) else sorted(
        os.path.join(src, f) for f in os.listdir(src) if f.endswith(".png"))
    cols, nrows, lap = opts["--cols"], opts["--rows"], opts["--overlap"]
    with tempfile.TemporaryDirectory() as tmp:
        for png in files:
            header, w, bpp, rows = load(png, tmp)
            h = len(rows)
            name = os.path.splitext(os.path.basename(png))[0]
            for r in range(nrows):
                y0, y1 = max(0, r * h // nrows - lap), min(h, (r + 1) * h // nrows + lap)
                for c in range(cols):
                    x0, x1 = max(0, c * w // cols - lap), min(w, (c + 1) * w // cols + lap)
                    save(header, bpp, rows[y0:y1], x0, x1, os.path.join(outdir, f"{name}-r{r + 1}c{c + 1}.png"), tmp)
            print(f"{name}: {cols * nrows} tiles")


if __name__ == "__main__":
    main()
