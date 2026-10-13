"""The Splinx app icon: build the vector masters `splinx.svg` and `splinx-small.svg`.

The logo is the project owner's design: the Sphinx of Giza, its haunch a mesh grid that dissolves
into flying tiles. The owner provided it as an image; this script turned that image into vector
art for the repository.

How it was produced:

1. The reference image was recoloured into a small set of flat tones (`totrace.png`, 1254 x 1254)
   and traced with vtracer (colour mode, stacked hierarchy, spline curves) into `traced.svg`:
   one absolute-coordinate path per colour region.
2. This script keeps every traced region, drops the speckles where the flying tiles were, and
   gives each large region a linear gradient fitted by least squares to the reference's pixels
   under it (colour = a + b x + c y per channel, kept when the ramp is visible).
3. The flying tiles are redrawn procedurally (seeded, so the output is reproducible): they break
   off the mesh's upper edge and drift up and back, shrinking, turning and fading as they go.
4. The art is laid out on a 1254 unit canvas and scaled into the repository's icon tile
   (viewBox 0 0 512 512, rounded corners rx=112, ink background). `splinx-small.svg`, used at
   48 px and below, crops on the head and headdress and leaves the tiles out.

Needs numpy, Pillow and vtracer (`pip install numpy pillow vtracer`) and the reference image.
The reference image and the traced intermediate are not committed; the masters are.

    python3 splinx_logo.py traced.svg totrace.png OUT_DIR

Then `packaging/icons.sh` renders the PNG, ICNS and ICO files from the masters.
"""
import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

N = 1254
INK = "#11163A"
TILE = 512                              # the repository's icon tile: viewBox 0 0 512 512, rx=112
SMALL_CROP = (790.0, 400.0, 1.9)        # small icon: centre (canvas units) and zoom


def flatten(d, tx, ty, steps=10):
    """Polylines (one per subpath) from vtracer's absolute M/L/C/Z path data."""
    toks = re.findall(r"[MLCZ]|-?\d*\.?\d+(?:e-?\d+)?", d)
    subs, cur, i, cmd = [], [], 0, None
    pos = np.zeros(2)
    while i < len(toks):
        t = toks[i]
        if t in "MLCZ":
            cmd = t
            i += 1
            if t == "Z":
                if cur:
                    subs.append(cur)
                cur = []
            continue
        if cmd == "M":
            pos = np.array([float(toks[i]), float(toks[i + 1])]); i += 2
            if cur:
                subs.append(cur)
            cur = [pos.copy()]
            cmd = "L"
        elif cmd == "L":
            pos = np.array([float(toks[i]), float(toks[i + 1])]); i += 2
            cur.append(pos.copy())
        elif cmd == "C":
            c1 = np.array([float(toks[i]), float(toks[i + 1])]); c2 = np.array([float(toks[i + 2]), float(toks[i + 3])])
            p3 = np.array([float(toks[i + 4]), float(toks[i + 5])]); i += 6
            for s in np.linspace(0, 1, steps)[1:]:
                cur.append((1 - s) ** 3 * pos + 3 * (1 - s) ** 2 * s * c1 + 3 * (1 - s) * s ** 2 * c2 + s ** 3 * p3)
            pos = p3
        else:
            i += 1
    if cur:
        subs.append(cur)
    return [np.array(sp) + [tx, ty] for sp in subs if len(sp) > 2]


def main(traced_svg, reference_png, out_dir, tiles_seed=7):
    svg = Path(traced_svg).read_text()
    items = re.findall(r'<path d="([^"]+)" fill="(#[0-9A-Fa-f]{6})" transform="translate\(([-\d.]+),([-\d.]+)\)"/>', svg)
    img = np.asarray(Image.open(reference_png).convert("RGB")).astype(float)
    H, W = img.shape[:2]
    labels = np.full((H, W), -1, np.int32)
    for k, (d, fill, tx, ty) in enumerate(items):
        subs = flatten(d, float(tx), float(ty))
        # even-odd: draw each subpath with XOR
        acc = np.zeros((H, W), bool)
        for sp in subs:
            mm = Image.new("L", (W, H), 0)
            ImageDraw.Draw(mm).polygon([tuple(p) for p in sp], fill=255)
            acc ^= np.asarray(mm) > 0
        labels[acc] = k
    yy, xx = np.mgrid[0:H, 0:W]
    defs, body = [], []
    for k, (d, fill, tx, ty) in enumerate(items):
        vis = labels == k
        n = int(vis.sum())
        # drop speckles where the flying tiles were (they are redrawn procedurally)
        if n < 400:
            cy, cx = (yy[vis].mean(), xx[vis].mean()) if n else (0, 0)
            if n == 0 or (cx < 640 and cy < 660):
                continue
        paint = fill
        if n > 600:
            X = np.c_[np.ones(n), xx[vis], yy[vis]]
            C = img[vis]
            coef, *_ = np.linalg.lstsq(X, C, rcond=None)          # colour = a + b x + c y, per channel
            lum = coef[1:] @ np.array([0.2126, 0.7152, 0.0722])    # luminance gradient (b, c)
            g = np.linalg.norm(lum)
            if g * 200 > 6:                                        # a visible ramp across ~200 px
                u = lum / g
                proj = xx[vis] * u[0] + yy[vis] * u[1]
                p0, p1 = np.percentile(proj, 2), np.percentile(proj, 98)
                cxy = np.array([xx[vis].mean(), yy[vis].mean()])
                c0 = cxy + u * (p0 - cxy @ u); c1 = cxy + u * (p1 - cxy @ u)
                col = lambda q: np.clip(coef[0] + coef[1] * q[0] + coef[2] * q[1], 0, 255)
                a, b = col(c0), col(c1)
                gid = f"g{k}"
                hexs = lambda c: "#%02X%02X%02X" % tuple(int(round(v)) for v in c)
                defs.append(f'<linearGradient id="{gid}" gradientUnits="userSpaceOnUse" x1="{c0[0] - float(tx):.1f}" y1="{c0[1] - float(ty):.1f}" '
                            f'x2="{c1[0] - float(tx):.1f}" y2="{c1[1] - float(ty):.1f}"><stop offset="0" stop-color="{hexs(a)}"/>'
                            f'<stop offset="1" stop-color="{hexs(b)}"/></linearGradient>')
                paint = f"url(#{gid})"
        body.append(f'<path d="{d}" fill="{paint}" transform="translate({tx},{ty})"/>')
    # ---- procedural dissolving tiles: they break off the mesh's upper edge and drift in varied directions
    rng = np.random.default_rng(tiles_seed)
    PAL = ["#16205C", "#1E2E9E", "#2B3FC4", "#3B5BDB", "#2563EB", "#0E74C4", "#1E90D2", "#4A84F0", "#5878E6", "#6E84F0",
           "#3850C8", "#40A0DC", "#5865F2", "#2178AA", "#1B6FD0", "#3A7BF0"]
    tiles = []
    src_line = np.array([[300, 650], [360, 625], [430, 610], [500, 600], [555, 592]], float)  # the frayed top of the mesh
    head = (labels >= 0) & ((xx > 470) | (yy > 640))   # the Sphinx and the mesh body: no tiles drawn over them
    for _ in range(110):
        t = rng.uniform()
        seg = min(int(t * (len(src_line) - 1)), len(src_line) - 2)
        f = t * (len(src_line) - 1) - seg
        o = src_line[seg] * (1 - f) + src_line[seg + 1] * f + rng.normal(0, 8, 2)
        ang = np.radians(rng.normal(-120, 55))                  # up and back, but also sideways and a little forward
        dist = 30 + rng.gamma(1.6, 140)
        p = o + dist * np.array([np.cos(ang), np.sin(ang)]) + rng.normal(0, 10, 2)
        prog = np.clip((dist - 30) / 560, 0, 1)                        # how far it has flown
        size = max(5.0, rng.uniform(20, 42) * (1 - 0.7 * prog))
        rot = rng.uniform(0, 90) * (0.3 + prog) + 45 * (rng.uniform() < 0.5)
        alpha = float(np.clip(1.05 - prog ** 0.9 - rng.uniform(0, 0.2), 0.08, 1))
        if not (40 < p[0] < N - 40 and 40 < p[1] < N - 40):
            continue
        if head[int(np.clip(p[1], 0, N - 1)), int(np.clip(p[0], 0, N - 1))]:
            continue
        solid = rng.uniform() < 0.62 * (1 - prog) + 0.12
        col = PAL[rng.integers(len(PAL))]
        h = size / 2
        sk = rng.uniform(-0.25, 0.25)                           # a little perspective skew
        tr = f'translate({p[0]:.1f},{p[1]:.1f}) rotate({rot:.1f}) skewX({sk * 30:.1f})'
        if solid:
            tiles.append(f'<rect x="{-h:.1f}" y="{-h:.1f}" width="{size:.1f}" height="{size:.1f}" rx="1.5" fill="{col}" fill-opacity="{alpha:.2f}" transform="{tr}"/>')
        else:
            tiles.append(f'<rect x="{-h:.1f}" y="{-h:.1f}" width="{size:.1f}" height="{size:.1f}" rx="1.5" fill="none" stroke="#A9B4F5" stroke-width="2" stroke-opacity="{alpha * 0.9:.2f}" transform="{tr}"/>')
    k = TILE / N
    cx, cy, zoom = SMALL_CROP
    ks = k * zoom
    for name, transform, art in [("splinx.svg", f"scale({k:.6f})", body + tiles),
                                 ("splinx-small.svg", f"translate({TILE / 2 - cx * ks:.2f} {TILE / 2 - cy * ks:.2f}) scale({ks:.6f})", body)]:
        out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {TILE} {TILE}">',
               f'<defs><clipPath id="tile"><rect width="{TILE}" height="{TILE}" rx="112"/></clipPath>{"".join(defs)}</defs>',
               f'<g clip-path="url(#tile)"><rect width="{TILE}" height="{TILE}" fill="{INK}"/>',
               f'<g transform="{transform}">', *art, "</g></g>", "</svg>"]
        Path(out_dir, name).write_text("\n".join(out) + "\n")
    print("paths", len(body), "gradients", len(defs), "tiles", len(tiles))


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit("usage: python3 splinx_logo.py traced.svg totrace.png OUT_DIR")
    main(*sys.argv[1:])
