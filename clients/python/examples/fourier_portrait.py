"""A portrait drawn by a Fourier series: python examples/fourier_portrait.py photo.png [out_dir] [mp4_path]
(default out_dir: fourier-portrait; the MP4 only when its path is given; --frames 10,200,… renders only those).

A photo of a person becomes a line drawing. The person is told from the background without assuming any colours:
the background's colours are taken from the picture's top edge and the upper half of its sides, every pixel is
scored by how much nearer it is to a colour model of the person (refined from the pixels surely theirs, as GrabCut
does) than to the background, and the score is smoothed along the image but not across its edges; with OpenCV
installed, a graph cut (cv2.grabCut) settles the doubtful pixels. The outline is traced with Splinx's Image Trace
(the Silhouettes preset), the lines inside it (a difference of Gaussians, finer on the face) with the Line Art
preset, and the traced strokes are thinned to centre lines; a pair of round lenses is found with a Hough transform
and drawn as circles. Every line is joined into one closed walk: the pieces are linked by their shortest connections
and the walk goes over each line, retracing ink rather than jumping wherever it can (a Chinese-postman tour). The
curve is cached as <out_dir>/<photo>-curve.npz.

Its complex Fourier coefficients c_n draw it back as 2N + 1 rotating vectors, tip to tail, largest first. The
animation writes the series term by term as its first vectors appear and turn, slides the terms together into one
summand, truncates the sum while the spectrum of the c_n and a live error counter show the drawing sharpen, turns
the error into Parseval's identity, then draws the whole portrait with N = 800 and a magnified inset of the tip,
slowing time down for a close look at the inset and flying the camera in on the busiest stretch, and ends on the
limit. Frames are rendered by the engine at 2x (1920 x 1080) and encoded with ffmpeg.
"""
import base64
import heapq
import multiprocessing as mp
import os
import re
import subprocess
import sys
from collections import defaultdict

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

from splinx import draw as sx
from splinx.client import Session

args = [a for a in sys.argv[1:] if not a.startswith("--")]
if not args:
    sys.exit(__doc__)
PHOTO = os.path.abspath(args[0])
OUT = os.path.abspath(args[1]) if len(args) > 1 else os.path.abspath("fourier-portrait")
MP4 = os.path.abspath(args[2]) if len(args) > 2 else None
ONLY = [int(k) for k in sys.argv[sys.argv.index("--frames") + 1].split(",")] if "--frames" in sys.argv else None

# ================================================================ a line drawing from a photo
S = 1024          # working size (px) of the square around the person
DARK, FINE = 9.0, 5.5   # line thresholds (grey levels): body and hair, face


def _odd(k):
    k = max(3, int(round(k)))
    return k if k % 2 else k + 1


def _box(m, k, outside=0):
    """How many pixels of m lie in the k x k box around each pixel (summed-area table)."""
    r = _odd(k) // 2
    c = np.pad(m.astype(np.int32), r + 1, constant_values=outside)[:-1, :-1].cumsum(0).cumsum(1)
    n = 2 * r + 1
    return c[n:, n:] - c[:-n, n:] - c[n:, :-n] + c[:-n, :-n]


def grow(m, k):
    return _box(m, k) > 0


def shrink(m, k):
    return _box(~m, k, outside=1) == 0


def fill_holes(m):
    t = Image.fromarray(np.pad(np.where(m, 255, 0).astype(np.uint8), 1)).copy()
    ImageDraw.floodfill(t, (0, 0), 128)
    return np.asarray(t)[1:-1, 1:-1] != 128


def soften(m, sigma):
    return np.asarray(Image.fromarray(np.where(m, 255, 0).astype(np.uint8)).filter(ImageFilter.GaussianBlur(sigma))) > 127


def png(m):
    """A mask as black on white PNG bytes (what Image Trace traces)."""
    import io
    buf = io.BytesIO()
    Image.fromarray(np.where(m, 0, 255).astype(np.uint8)).save(buf, "PNG")
    return buf.getvalue()


def lab(a):
    """sRGB in 0..1 → CIE Lab (D65)."""
    c = np.where(a > 0.04045, ((a + 0.055) / 1.055) ** 2.4, a / 12.92)
    xyz = c @ np.array([[0.4124, 0.2126, 0.0193], [0.3576, 0.7152, 0.1192], [0.1805, 0.0722, 0.9505]])
    xyz /= np.array([0.9505, 1.0, 1.089])
    f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116)
    return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)


def kmeans(x, k, steps=12):
    """k colour centres of the rows of x (deterministic: started from quantiles of lightness)."""
    x = x[:: max(1, len(x) // 20000)]
    order = np.argsort(x[:, 0])
    c = x[order[((np.arange(k) + 0.5) / k * len(x)).astype(int)]].copy()
    for _ in range(steps):
        lbl = np.argmin(((x[:, None] - c[None]) ** 2).sum(-1), 1)
        c = np.array([x[lbl == j].mean(0) if np.any(lbl == j) else c[j] for j in range(k)])
    return c


def nearest(L, centres):
    return np.sqrt(np.min(((L[..., None, :] - centres) ** 2).sum(-1), -1))


def background_colours(im):
    """The background's colours: k-means centres of those along the picture's top edge and the upper half of its
    sides (lower down they are often the person's clothes)."""
    L = lab(np.asarray(im.filter(ImageFilter.GaussianBlur(2)), float) / 255)
    h, w = L.shape[:2]
    e = max(2, int(0.04 * w))
    rim = np.concatenate([L[:e].reshape(-1, 3), L[:int(0.5 * h), :e].reshape(-1, 3),
                          L[:int(0.5 * h), -e:].reshape(-1, 3)])
    return kmeans(rim, 5)


def diffuse(u, L, steps=400, alpha=0.04, sigma=3.0):
    """Edge-aware smoothing of a score u (random-walker style): each pixel becomes a blend of its own score and its
    neighbours', weighted by how alike their colours are, so a weak score is decided by its surroundings and
    strong edges keep the two sides apart."""
    w = []
    for axis, step in ((0, 1), (0, -1), (1, 1), (1, -1)):
        diff = np.sqrt(((np.roll(L, step, axis) - L) ** 2).sum(-1))
        wt = np.exp(-(diff / sigma) ** 2)
        if axis == 0:
            wt[0 if step == 1 else -1] = 0
        else:
            wt[:, 0 if step == 1 else -1] = 0
        w.append((axis, step, wt))
    total = alpha + sum(wt for _, _, wt in w)
    s = u.copy()
    for _ in range(steps):
        s = (alpha * u + sum(wt * np.roll(s, step, axis) for axis, step, wt in w)) / total
    return s


def regions(im, z, bg):
    """Skin and the whole person of an RGB image. Each pixel is scored by how much nearer its colour is to a
    model of the person than to the background colours ``bg`` (Lab centres; the person's model is refined a few
    times from the pixels surely theirs, as GrabCut does), the score is smoothed along the image but not across
    its edges (:func:`diffuse`, at a quarter of the size), and what scores above zero is the person.
    z: pixels per pixel of a 768 px view."""
    a = np.asarray(im.filter(ImageFilter.GaussianBlur(2 * z)), float) / 255
    L = lab(a)
    d_bg = nearest(L, bg)
    fg = d_bg > 12
    score = d_bg - 12
    for _ in range(3):
        sure = shrink(fg, 9 * z)
        if not sure.any():
            break
        score = d_bg - nearest(L, kmeans(L[sure], 8))       # > 0: closer to the person's colours
        fg = score > 0
    # inside the outline around what is surely the person, colours near the background lean to the person
    ys, xs = np.nonzero(shrink(fg, 9 * z))
    if len(xs) > 2:
        pts = sorted(set(zip((xs // 4 * 4).tolist(), (ys // 4 * 4).tolist())))
        hull = []
        for seq in (pts, pts[::-1]):            # Andrew's monotone chain
            part = []
            for p in seq:
                while len(part) > 1 and ((part[-1][0] - part[-2][0]) * (p[1] - part[-2][1])
                                         - (part[-1][1] - part[-2][1]) * (p[0] - part[-2][0])) <= 0:
                    part.pop()
                part.append(p)
            hull += part[:-1]
        mask = Image.new("L", fg.shape[::-1], 0)
        ImageDraw.Draw(mask).polygon(hull, fill=255)
        score = score + 8.0 * (np.asarray(mask) > 0)
    k = max(1, int(round(3 * z)))
    small = lambda x: x[:x.shape[0] // k * k, :x.shape[1] // k * k].reshape(x.shape[0] // k, k, x.shape[1] // k, k,
                                                                           *x.shape[2:]).mean((1, 3))
    s = diffuse(np.clip(small(score), -25, 25), small(L))
    s = np.asarray(Image.fromarray(s.astype(np.float32)).resize(fg.shape[::-1], Image.BILINEAR))
    fg = s > 0
    try:                                  # OpenCV, when installed, settles the doubtful pixels with a graph cut
        import cv2
        m = np.where(fg, cv2.GC_PR_FGD, cv2.GC_PR_BGD).astype(np.uint8)
        m[(s < -12) & (d_bg < 8)] = cv2.GC_BGD
        e, h = max(2, int(4 * z)), m.shape[0] // 2   # the top edge and the upper half of the sides
        m[:e], m[:h, :e], m[:h, -e:] = cv2.GC_BGD, cv2.GC_BGD, cv2.GC_BGD
        m[shrink(fg, 41 * z) & (s > 8)] = cv2.GC_FGD
        if (m == cv2.GC_BGD).any() and (m == cv2.GC_FGD).any():
            rgb = np.ascontiguousarray(np.asarray(im)[..., ::-1])
            cv2.grabCut(rgb, m, None, np.zeros((1, 65)), np.zeros((1, 65)), 5, cv2.GC_INIT_WITH_MASK)
            fg = (m == cv2.GC_FGD) | (m == cv2.GC_PR_FGD)
    except ImportError:
        pass
    person = soften(fill_holes(grow(shrink(grow(shrink(fg, 5 * z), 5 * z), 7 * z), 7 * z)), 2.5 * z)
    r, g, b = a[..., 0], a[..., 1], a[..., 2]
    v = a.max(-1)
    sat = (v - a.min(-1)) / (v + 1e-6)
    lum = 0.3 * r + 0.59 * g + 0.11 * b
    skin = (r > g) & (g > b) & (sat > 0.18) & (lum > 0.33) & (r - b > 0.12) & person
    return skin, person


def svg_polylines(svg):
    """Every subpath of every <path d=…> of an SVG as a polyline (Béziers flattened)."""
    out = []
    for d in re.findall(r'<path[^>]*\sd="([^"]+)"', svg):
        toks = re.findall(r"[MLCZHVQ]|-?\d*\.?\d+(?:e-?\d+)?", d)
        i, pts, cur, start, cmd = 0, [], (0.0, 0.0), (0.0, 0.0), "M"

        def num():
            nonlocal i
            i += 1
            return float(toks[i - 1])
        while i < len(toks):
            if toks[i].isalpha():
                cmd = toks[i]
                i += 1
                if cmd == "Z":
                    if pts:
                        out.append(np.array(pts + [start]))
                    pts, cur = [], start
                    continue
            if cmd == "M":
                if len(pts) > 1:
                    out.append(np.array(pts))
                cur = start = (num(), num())
                pts, cmd = [cur], "L"
            elif cmd in "LHV":
                cur = (num(), num()) if cmd == "L" else ((num(), cur[1]) if cmd == "H" else (cur[0], num()))
                pts.append(cur)
            else:
                ctrl = [np.array(cur)] + [np.array([num(), num()]) for _ in range(3 if cmd == "C" else 2)]
                for u in np.linspace(0, 1, 9)[1:]:
                    q = ctrl
                    while len(q) > 1:                       # de Casteljau
                        q = [(1 - u) * p0 + u * p1 for p0, p1 in zip(q, q[1:])]
                    pts.append(tuple(q[0]))
                cur = tuple(ctrl[-1])
        if len(pts) > 1:
            out.append(np.array(pts))
    return out


def thin(m):
    """Zhang–Suen thinning of a mask to one-pixel lines."""
    ys, xs = np.nonzero(m)
    out = np.zeros(m.shape, bool)
    if not len(ys):
        return out
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    P = np.pad(m[y0:y1, x0:x1].astype(np.uint8), 1)
    sh = lambda dy, dx: np.roll(np.roll(P, dy, 0), dx, 1)
    while True:
        changed = False
        for step in (0, 1):
            p2, p3, p4, p5 = sh(1, 0), sh(1, -1), sh(0, -1), sh(-1, -1)
            p6, p7, p8, p9 = sh(-1, 0), sh(-1, 1), sh(0, 1), sh(1, 1)
            nb = [p2, p3, p4, p5, p6, p7, p8, p9]
            B = sum(nb)
            A = sum(((nb[k] == 0) & (nb[(k + 1) % 8] == 1)).astype(np.uint8) for k in range(8))
            c = ((p2 * p4 * p6 == 0) & (p4 * p6 * p8 == 0)) if step == 0 else ((p2 * p4 * p8 == 0) & (p2 * p6 * p8 == 0))
            rm = (P == 1) & (B >= 2) & (B <= 6) & (A == 1) & c
            if rm.any():
                P = P.copy()
                P[rm] = 0
                changed = True
        if not changed:
            break
    out[y0:y1, x0:x1] = P[1:-1, 1:-1].astype(bool)
    return out


def round_frames(sk, region, count, rmin, rmax):
    """Up to ``count`` circles through the line pixels in region (a Hough transform, refined by least squares),
    kept when at least half of each is drawn: (cx, cy, r)."""
    ys, xs = np.nonzero(sk & region)
    pts = np.c_[xs, ys].astype(float)
    th = np.linspace(0, 2 * np.pi, 120, endpoint=False)
    G = S // 3 + 1
    found = []
    for _ in range(count):
        best = None
        for r in range(int(rmin), int(rmax) + 1, 2):
            cx = (pts[:, :1] - r * np.cos(th)).ravel()
            cy = (pts[:, 1:] - r * np.sin(th)).ravel()
            ok = (cx >= 0) & (cx < S) & (cy >= 0) & (cy < S)
            votes = np.bincount((cy[ok] // 3).astype(int) * G + (cx[ok] // 3).astype(int), minlength=G * G)
            k = int(np.argmax(votes))
            if best is None or votes[k] / r > best[0]:
                best = (votes[k] / r, (k % G) * 3 + 1.5, (k // G) * 3 + 1.5, r)
        _, cx, cy, r = best
        q = pts[np.abs(np.hypot(pts[:, 0] - cx, pts[:, 1] - cy) - r) < 5]
        if len(q) < 10:
            break
        sol = np.linalg.lstsq(np.c_[2 * q, np.ones(len(q))], (q ** 2).sum(1), rcond=None)[0]
        cx, cy = sol[0], sol[1]
        r = float(np.sqrt(sol[2] + cx * cx + cy * cy))
        drawn = len(np.unique((np.arctan2(q[:, 1] - cy, q[:, 0] - cx) // (np.pi / 36)).astype(int))) / 72
        if drawn < 0.5:
            break
        found.append((float(cx), float(cy), r))
        pts = pts[np.abs(np.hypot(pts[:, 0] - cx, pts[:, 1] - cy) - r) > 6]
    if count == 2:                        # a pair of lenses: alike, side by side
        if len(found) < 2:
            return []
        (ax, ay, ar), (bx, by, br) = found
        if abs(ar - br) > 0.25 * max(ar, br) or abs(ay - by) > 0.6 * ar or not 1.6 * ar < abs(bx - ax) < 3.5 * ar:
            return []
    return found


def line_drawing(path):
    """The photo's lines: (silhouette pieces, circles, extra polylines, line-pixel mask), in a S x S frame."""
    src = Image.open(path).convert("RGB")
    side = min(src.size)
    sq = src.crop(((src.width - side) // 2, 0, (src.width - side) // 2 + side, side))
    bg = background_colours(sq.resize((768, 768), Image.LANCZOS))
    _, p0 = regions(sq.resize((768, 768), Image.LANCZOS), 1.0, bg)
    ys, xs = np.nonzero(p0)
    if not len(ys):
        sys.exit("no person found in the photo (nothing stands out from the colours along its top and sides)")
    half = max(xs.max() - xs.min(), ys.max() - ys.min()) * 0.52
    cx, cy, f = (xs.min() + xs.max()) / 2, (ys.min() + ys.max()) / 2, side / 768
    box = [int(round(c * f)) for c in (cx - half, cy - half, cx + half, cy + half)]
    pad = max(0, -box[0], -box[1], box[2] - side, box[3] - side)    # beyond the photo: its edge, repeated
    padded = Image.fromarray(np.pad(np.asarray(sq), ((pad, pad), (pad, pad), (0, 0)), mode="edge"))
    im = padded.crop([c + pad for c in box]).resize((S, S), Image.LANCZOS)
    z = float(S / (2 * half))
    skin, person = regions(im, z, bg)
    k = S / (box[2] - box[0])             # the part of the crop that is photo (not padding)
    inside = np.zeros((S, S), bool)
    inside[int(max(0, -box[1]) * k) + 2:int(S - max(0, box[3] - side) * k) - 2,
           int(max(0, -box[0]) * k) + 2:int(S - max(0, box[2] - side) * k) - 2] = True
    person &= inside

    L = im.convert("L")

    def dog(s1, s2):
        blur = lambda s: np.asarray(L.filter(ImageFilter.GaussianBlur(s * z)), float)
        return blur(s1) - blur(s2)
    face = shrink(soften(fill_holes(grow(shrink(skin, 5 * z), 35 * z)), 4 * z), 35 * z) & person
    face = grow(face, 16 * z) & inside
    rows = np.nonzero(person.any(1))[0]
    if len(rows):                         # fine lines only on the head (not the clothes' texture)
        face[int(rows[0] + 0.68 * (rows[-1] - rows[0])):] = False
    lines = ((dog(2.5, 6.0) < -DARK) & ~face) | ((dog(1.0, 3.0) < -FINE) & face)
    lines &= (shrink(person, 9 * z) | face) & shrink(inside, 9)
    # small windows around the strongest dark features on the skin (an eye and its brow, a nostril, the corners of
    # the mouth) get finer lines, traced and thinned with less smoothing
    core = shrink(fill_holes(grow(skin, 9 * z)), 9 * z) & shrink(skin | ~person, 3)
    spots = grow((dog(1.0, 3.0) < -18) & shrink(core, 5 * z), 20 * z) & core
    detail = (dog(1.0, 4.0) < -10) & spots & shrink(inside, 9)

    s = Session()

    def trace(mask, preset, params):
        s.ex("file.new", name="trace", width=S, height=S, units="Points", backgroundContents="white")
        r = s.ex("file.place", name="mask.png", dataBase64=base64.b64encode(png(mask)).decode(), link=False)
        ids = r.get("ids") or [r.get("id")]
        s.ex("select.set", ids=ids)
        s.ex("object.setBounds", x=0, y=0, width=S, height=S, proportional=False, reference=0)
        s.ex("imageTrace.makeAndExpand", id=ids[0], preset=preset, params=params)
        return svg_polylines(base64.b64decode(s.call("app.export", {"format": "svg"})["dataBase64"]).decode())
    try:
        area = lambda p: abs(np.sum(p[:-1, 0] * p[1:, 1] - p[1:, 0] * p[:-1, 1]))
        outline = max(trace(person, "Silhouettes", {"noise": int(40 * z * z), "corners": 20, "paths": 70}), key=area)
        strokes = [trace(lines & ~spots, "Line Art", {"noise": int(16 * z * z), "corners": 20, "paths": 80})]
        fine = trace(detail, "Line Art", {"noise": int(4 * z * z), "corners": 20, "paths": 90}) if detail.any() else []
    finally:
        s.close()
    # the outline without its stretches along the picture's edge
    keep = shrink(inside, 9)
    on = np.array([keep[min(S - 1, max(0, int(y))), min(S - 1, max(0, int(x)))] for x, y in outline])
    pieces, cur = [], []
    for p, ok in zip(outline, on):
        if ok:
            cur.append(p)
        elif cur:
            pieces.append(np.array(cur))
            cur = []
    if cur:
        pieces.append(np.array(cur))
    if len(pieces) > 1 and on[0] and on[-1]:
        pieces[0] = np.vstack([pieces.pop(), pieces[0]])
    pieces = [p for p in pieces if len(p) > 1]
    # traced strokes, filled back (even-odd) and thinned to centre lines
    def fill(traced):
        out = np.zeros((S, S), bool)
        for p in traced:
            t = Image.new("L", (S, S), 0)
            ImageDraw.Draw(t).polygon([tuple(q) for q in p], fill=255)
            out ^= np.asarray(t) > 0
        return out
    sk = thin(shrink(grow(fill(strokes[0]), 7), 7)) | thin(shrink(grow(fill(fine), 5), 5))
    circles = round_frames(sk, face, 2, 0.05 * S, 0.11 * S)
    yy, xx = np.mgrid[0:S, 0:S]
    for cx, cy, r in circles:
        sk &= np.abs(np.hypot(xx - cx, yy - cy) - r) > 6
    band = Image.new("L", (S, S), 0)
    for p in pieces:
        ImageDraw.Draw(band).line([tuple(q) for q in p], fill=255, width=int(14 * z))
    sk &= np.asarray(band) == 0           # no second line along the outline
    extra = []
    if len(circles) == 2:                 # a bridge between two round frames, arching up
        (ax, ay, ar), (bx, by, br) = sorted(circles)
        u = np.array([bx - ax, by - ay]) / np.hypot(bx - ax, by - ay)
        p0, p1 = np.array([ax, ay]) + ar * u, np.array([bx, by]) - br * u
        mid = (p0 + p1) / 2 + np.array([u[1], -u[0]]) * 0.25 * np.hypot(*(p1 - p0))
        t = np.linspace(0, 1, 24)[:, None]
        extra.append((1 - t) ** 2 * p0 + 2 * (1 - t) * t * mid + t ** 2 * p1)
    print(f"line drawing: {len(strokes[0]) + len(fine)} traced strokes, {len(circles)} round frames, {int(sk.sum())} line pixels")
    return pieces, circles, extra, sk, face


# ================================================================ one closed walk over every line
def one_walk(pieces, circles, extra, sk, face, min_len=6.0, min_len_body=30.0, spur=14, jump=2.5):
    """A closed walk over every line (a Chinese-postman tour): line pixels and traced curves form a graph, pieces
    are joined by their shortest links (a minimum spanning tree), and odd vertices are paired along the drawing
    (retraced ink) or, when much shorter, by a straight link; Hierholzer's algorithm walks it."""
    pix = list(zip(*np.nonzero(sk)))
    idx = {p: i for i, p in enumerate(pix)}
    pos = {i: np.array([x, y], float) for (y, x), i in idx.items()}
    adj = defaultdict(dict)
    for (y, x), i in idx.items():
        adj[i]
        for dy, dx in ((0, 1), (1, 0)):
            j = idx.get((y + dy, x + dx))
            if j is not None:
                adj[i][j] = adj[j][i] = 1.0
        for dy, dx in ((1, 1), (1, -1)):
            j = idx.get((y + dy, x + dx))
            if j is not None and (y + dy, x) not in idx and (y, x + dx) not in idx:
                adj[i][j] = adj[j][i] = 2 ** 0.5
    for _ in range(2):                    # prune short spurs off junctions
        for leaf in [i for i in list(adj) if len(adj[i]) == 1]:
            if leaf not in adj:
                continue
            chain, prev, cur = [leaf], None, leaf
            while len(adj[cur]) <= 2 and len(chain) <= spur:
                nxt = [v for v in adj[cur] if v != prev]
                if not nxt:
                    break
                prev, cur = cur, nxt[0]
                chain.append(cur)
            if len(chain) <= spur and len(adj[cur]) > 2:
                for v in chain[:-1]:
                    for u in list(adj[v]):
                        del adj[u][v]
                    del adj[v]
    seen, comps = set(), []
    for i in list(adj):
        if i in seen:
            continue
        stack, comp = [i], []
        seen.add(i)
        while stack:
            u = stack.pop()
            comp.append(u)
            for v in adj[u]:
                if v not in seen:
                    seen.add(v)
                    stack.append(v)
        on_face = any(face[pix[u][0], pix[u][1]] for u in comp)
        if sum(w for u in comp for w in adj[u].values()) / 2 >= (min_len if on_face else min_len_body):
            comps.append(comp)
        else:
            for u in comp:
                del adj[u]
    for _ in range(6):                    # smooth the pixel steps along lines
        pos = {i: (0.5 * pos[i] + 0.25 * sum(pos[j] for j in adj[i])) if len(adj[i]) == 2 else pos[i] for i in adj}
    nid = max(idx.values(), default=-1) + 1
    th = np.linspace(0, 2 * np.pi, 400)
    curves = [(np.asarray(p, float), False) for p in pieces] + \
             [(np.c_[cx + r * np.cos(th), cy + r * np.sin(th)], True) for cx, cy, r in circles] + \
             [(np.asarray(p, float), False) for p in extra]
    for k, (pc, closed) in enumerate(curves):
        d = np.r_[0, np.cumsum(np.hypot(*np.diff(pc, axis=0).T))]
        t = np.linspace(0, d[-1], max(3, int(d[-1] / 1.5) + 2))
        q = np.c_[np.interp(t, d, pc[:, 0]), np.interp(t, d, pc[:, 1])]
        if closed:
            q = q[:-1]
        ids = list(range(nid, nid + len(q)))
        nid += len(q)
        for i, p in zip(ids, q):
            pos[i] = p
            adj[i]
        for a, b in zip(ids, ids[1:] + ids[:1] if closed else ids[1:]):
            adj[a][b] = adj[b][a] = float(np.hypot(*(pos[b] - pos[a])))
        comps.insert(k, ids)              # the outline first
    length = lambda c: sum(w for u in c for w in adj[u].values()) / 2
    xy = [np.array([pos[u] for u in c]) for c in comps]

    def gap(k):
        return min(np.hypot(xy[k][:, None, 0] - xy[j][None, :, 0], xy[k][:, None, 1] - xy[j][None, :, 1]).min()
                   for j in range(len(comps)) if j != k)
    # lines far from the rest for their size would need long links: leave them out
    keep = [k for k in range(len(comps)) if k < len(curves) or gap(k) <= max(14.0, 0.6 * length(comps[k]))]
    for k in set(range(len(comps))) - set(keep):
        for u in comps[k]:
            del adj[u]
    comps, xy = [comps[k] for k in keep], [xy[k] for k in keep]
    links = set()
    # candidate links between two lines: their closest points, and the nearest point to each loose end; a link
    # that would cross other lines costs more (so lines join at their ends rather than across a feature)
    ink = np.zeros((S, S), bool)
    for c in xy:
        q = np.clip(np.round(c).astype(int), 0, S - 1)
        ink[q[:, 1], q[:, 0]] = True
    ink = grow(ink, 3)

    def crossings(p, q):
        n = max(2, int(np.hypot(*(q - p)) / 1.5))
        t = np.linspace(0, 1, n)[2:-2, None]
        if not len(t):
            return 0
        x = np.clip(np.round(p + (q - p) * t).astype(int), 0, S - 1)
        on = ink[x[:, 1], x[:, 0]]
        return int(np.sum(on[1:] & ~on[:-1]) + on[0])
    ends = [[k for k, u in enumerate(c) if len(adj[u]) == 1] for c in comps]
    cand = []
    for i in range(len(comps)):
        for j in range(i + 1, len(comps)):
            D = np.hypot(xy[i][:, None, 0] - xy[j][None, :, 0], xy[i][:, None, 1] - xy[j][None, :, 1])
            pairs = {np.unravel_index(np.argmin(D), D.shape)}
            pairs |= {(k, int(np.argmin(D[k]))) for k in ends[i]} | {(int(np.argmin(D[:, k])), k) for k in ends[j]}
            for a, b in pairs:
                d = D[a, b]
                cand.append((d * (1 + 2 * crossings(xy[i][a], xy[j][b])), d, comps[i][a], comps[j][b], i, j))
    parent = list(range(len(comps)))

    def root(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x
    for _, d, a, b, i, j in sorted(cand, key=lambda c: c[0]):
        if root(i) != root(j):
            parent[root(i)] = root(j)
            adj[a][b] = adj[b][a] = max(d, 1e-3)
            links.add(frozenset((a, b)))
    cost = lambda u, v: adj[u][v] * (jump if frozenset((u, v)) in links else 1.0)
    count = defaultdict(int)
    for u in adj:
        for v in adj[u]:
            if u < v:
                count[(u, v)] = 1
    deg = defaultdict(int)
    for u, v in count:
        deg[u] += 1
        deg[v] += 1
    odd = {u for u in deg if deg[u] % 2}

    def nearest(src):
        dist, prev, h = {src: 0.0}, {}, [(0.0, src)]
        while h:
            d, u = heapq.heappop(h)
            if d > dist[u]:
                continue
            if u in odd:
                path = [u]
                while path[-1] != src:
                    path.append(prev[path[-1]])
                return d, path[::-1]
            for v in adj[u]:
                nd = d + cost(u, v)
                if nd < dist.get(v, 1e18):
                    dist[v], prev[v] = nd, u
                    heapq.heappush(h, (nd, v))
    while odd:
        u = min(odd)
        odd.remove(u)
        found = nearest(u)
        O = sorted(odd)
        D = np.array([np.hypot(*(pos[o] - pos[u])) for o in O])
        k = int(np.argmin(D))
        if found is None or (jump * D[k] < found[0] and D[k] < 30 and not crossings(pos[u], pos[O[k]])):
            v = O[k]
            odd.remove(v)
            count[(min(u, v), max(u, v))] += 1
            if v not in adj[u]:
                adj[u][v] = adj[v][u] = D[k]
        else:
            path = found[1]
            odd.remove(path[-1])
            for a, b in zip(path, path[1:]):
                count[(min(a, b), max(a, b))] += 1
    G = defaultdict(lambda: defaultdict(int))
    for (u, v), c in count.items():
        G[u][v] += c
        G[v][u] += c
    stack, walk = [comps[0][0]], []
    while stack:
        u = stack[-1]
        if G[u]:
            v = next(iter(G[u]))
            for a, b in ((u, v), (v, u)):
                G[a][b] -= 1
                if not G[a][b]:
                    del G[a][b]
            stack.append(v)
        else:
            walk.append(stack.pop())
    W = np.array([pos[u] for u in walk])
    print(f"one walk: {len(comps)} lines, {len(links)} links, {len(W)} points, "
          f"{np.sum(np.hypot(*np.diff(W, axis=0).T)):.0f} px long")
    return W


os.makedirs(OUT, exist_ok=True)
CACHE = os.path.join(OUT, os.path.splitext(os.path.basename(PHOTO))[0] + "-curve.npz")
if os.path.exists(CACHE) and os.path.getmtime(CACHE) > os.path.getmtime(PHOTO):
    WALK = np.load(CACHE)["path"]
else:
    WALK = one_walk(*line_drawing(PHOTO))
    np.savez_compressed(CACHE, path=WALK.astype(np.float32))

# ================================================================ its Fourier series
W, H, FPS, SCALE = 960, 540, 30, 2.0
BG = "#0B0A1F"                                   # a deep navy night
TEXT, MUTED = "#ECE9FF", "#9C9AE8"
CN = "#9A93F5"        # coefficients c_n: violet (their circles' radii, the spectrum)
EV = "#9AC2F5"        # rotating vectors e^{2 pi i n t}: pale blue (the arrows)
NN = "#C9C6FF"        # N, limits and sums: lavender
LINE = "#6CC4F4"      # the drawing f(t) and S_N(t): light blue
FRAME = "#5D9CEC"     # the inset and the zoom box
ARROW, RINGC = "#E6F1F8", "#C9C6FF"
NMAX, M, FINE_N = 800, 8192, 65536
d = np.r_[0, np.cumsum(np.hypot(*np.diff(WALK, axis=0).T))]
s_ = np.linspace(0, d[-1], M, endpoint=False)             # M samples, evenly spaced along the walk
P = np.c_[np.interp(s_, d, WALK[:, 0]), np.interp(s_, d, WALK[:, 1])]
RX0, RY0, RX1, RY1 = 470, 18, 944, 522                     # the drawing's box, on the right
lo, hi = P.min(0), P.max(0)
k = min((RX1 - RX0) / (hi - lo)[0], (RY1 - RY0) / (hi - lo)[1])
P = (P - (lo + hi) / 2) * k + np.array([(RX0 + RX1) / 2, (RY0 + RY1) / 2])
C = np.fft.fft(P[:, 0] + 1j * P[:, 1]) / M                # c_n
FREQ = np.fft.fftfreq(M, 1 / M).round().astype(int)       # n


def coeffs(N):
    """(n, c_n) for |n| <= N: n = 0 first (the centre), then the rest largest first."""
    keep = np.abs(FREQ) <= N
    n, c = FREQ[keep], C[keep]
    order = np.r_[np.nonzero(n == 0)[0], [i for i in np.argsort(-np.abs(c)) if n[i] != 0]]
    return n[order], c[order]


def partial(Nf, samples=4096):
    """The partial sum over |n| <= Nf (the outermost terms weighted by its fraction), sampled over a period."""
    w = np.clip(Nf + 1 - np.abs(FREQ), 0, 1)
    w[FREQ == 0] = 1
    sel = np.abs(FREQ) < samples // 2
    G = np.zeros(samples, complex)
    G[FREQ[sel] % samples] = (C * w)[sel]
    f = np.fft.ifft(G) * samples
    f = np.r_[f, f[:1]]
    return np.c_[f.real, f.imag]


CURVE = partial(NMAX, FINE_N)                              # the finished drawing


def tip(t):
    x = min(max(t, 0.0), 1.0) * FINE_N
    i = min(int(x), FINE_N - 1)
    return CURVE[i] + (CURVE[i + 1] - CURVE[i]) * (x - i)


def chain(n, c, t):
    """The vectors' joints at time t, and their lengths."""
    pts = np.cumsum(c * np.exp(2j * np.pi * n * t))
    return np.c_[pts.real, pts.imag], np.abs(c)


# ================================================================ drawing the vectors
RING = np.exp(2j * np.pi * np.linspace(0, 1, 49))


def _inside(p, box):
    return box[0] <= p[0] <= box[2] and box[1] <= p[1] <= box[3]


def _enter(a, b, box):
    """Where the segment from a (outside) to b (inside) crosses into box."""
    t = 0.0
    for lo_, hi_, pa, pb in ((box[0], box[2], a[0], b[0]), (box[1], box[3], a[1], b[1])):
        if pa < lo_:
            t = max(t, (lo_ - pa) / (pb - pa))
        elif pa > hi_:
            t = max(t, (hi_ - pa) / (pb - pa))
    return a + (b - a) * t


def clipped(pl, box):
    """The pieces of a polyline inside box, cut at its edges."""
    ins = (pl[:, 0] >= box[0]) & (pl[:, 0] <= box[2]) & (pl[:, 1] >= box[1]) & (pl[:, 1] <= box[3])
    out, cur = [], []
    for i in range(len(pl)):
        if ins[i]:
            if not cur and i > 0:
                cur.append(_enter(pl[i - 1], pl[i], box))
            cur.append(pl[i])
        elif cur:
            cur.append(_enter(pl[i], pl[i - 1], box))
            out.append(np.array(cur))
            cur = []
    if len(cur) > 1:
        out.append(np.array(cur))
    return [o for o in out if len(o) > 1]


def epicycles(pts, radii, view=None, clip=None, alpha=1.0):
    """White arrows tip to tail (heads scaled to their length) and faint grey circles, in three opacity groups by
    size, each one compound path; ``view = (centre, zoom, screen centre)`` draws them magnified, cut to ``clip``."""
    zoomed = view is not None and view[1] > 1
    if view is not None:
        pts = (pts - view[0]) * view[1] + view[2]
        radii = radii * view[1]
    shafts, heads, rings = ([[], [], []] for _ in range(3))
    for i in range(1, len(pts)):
        a, b, r = pts[i - 1], pts[i], radii[i]
        if r < 0.35:
            continue
        if clip and (a[0] + r < clip[0] or a[0] - r > clip[2] or a[1] + r < clip[1] or a[1] - r > clip[3]):
            continue
        g = 0 if r > 6 else (1 if r > 1.8 else 2)
        ring = np.c_[a[0] + r * RING.real, a[1] + r * RING.imag]
        rings[g] += clipped(ring, clip) if clip else [ring]
        u = (b - a) / r
        nrm = np.array([-u[1], u[0]])
        hd = min(0.32 * r, 9.0 if zoomed else 5.0)
        base = b - u * hd
        if not clip or (_inside(b, clip) and _inside(base, clip)):
            heads[g].append(np.array([b, base + nrm * hd * 0.4, base - nrm * hd * 0.4, b]))
        shaft = np.array([a, b - u * hd * 0.7])
        shafts[g] += clipped(shaft, clip) if clip else [shaft]
    wide = 1.4 if zoomed else 1.0
    for g, (ring_op, arrow_op) in enumerate([(26, 95), (18, 75), (12, 55)]):
        if rings[g]:
            sx.multi(rings[g], stroke=RINGC, width=0.5 * wide, fill=None, opacity=ring_op * alpha)
        if shafts[g]:
            sx.multi(shafts[g], stroke=ARROW, width=(0.9 if g == 0 else 0.6) * wide, fill=None,
                     opacity=arrow_op * alpha)
        if heads[g]:
            sx.multi(heads[g], closed=True, fill=ARROW, stroke=None, opacity=arrow_op * alpha)


# ================================================================ the stage
PX0, PY0, PX1, PY1 = 24, 168, 444, 518         # the zoomed inset (first the spectrum), on the left
ZOOM = 8.0
ZW, ZH = (PX1 - PX0) / ZOOM, (PY1 - PY0) / ZOOM
EQX, EQY = 30, 62                               # the formula in the corner
ROW1, ROW2 = 122, 150                           # counters under it
DRAW = 25.0                                     # seconds the drawing would take at full speed
SLOW, SLOW_AT = 0.1, (0.18, 0.46)               # slow motion: that speed over that part of the drawing
T = sx.Value(0.0)        # the time of the full drawing, 0 → 1
N = sx.Value(2.0)        # the partial sum's N
SHOW = sx.Value(0.0)     # the full chain's opacity
T5 = sx.Value(0.0)       # the time of the five-vector demo
DIM = sx.Value(0.0)      # how far the rest dims while the inset is the focus


def tex_at(latex, x, y, size, colors=None, color=TEXT, anchor="left", bg=None):
    return lambda: sx.tex(latex, x, y, size, color, anchor, bg=bg, colors=colors)


def background():
    sx.rect(-4 * W, -4 * H, 9 * W, 9 * H, fill=BG, stroke=None)


def dimmer():
    if DIM() > 0.001:
        sx.rect(PX1 + 4, -H, 3 * W, 3 * H, fill=BG, stroke=None, opacity=55 * DIM())


def frame():
    sx.rect(PX0, PY0, PX1 - PX0, PY1 - PY0, fill=None, stroke=FRAME, width=1.2)


# ---- the series written out: five terms, then all of them in one summand
X0, Y0, SZ = 52, 96, 30
TERMS = [(-2, "c_{-2}", r"e^{-4\pi i t}"), (-1, "c_{-1}", r"e^{-2\pi i t}"), (0, "c_0", None),
         (1, "c_1", r"e^{2\pi i t}"), (2, "c_2", r"e^{4\pi i t}")]
OPS = ["+", r"\cdots"]
lhs = tex_at(r"$f(t) =$", X0, Y0, SZ)
XA = X0 + sx.texw(r"$f(t) =$", SZ) + 9
_cols = {c: CN for _, c, _ in TERMS}
_cols.update({e: EV for _, _, e in TERMS if e})
_cols.update({o: TEXT for o in OPS})
expansion = tex_at("$" + r"\;+\;".join(c + (r"\, " + e if e else "") for _, c, e in TERMS) + r"\;+\;\cdots$",
                   XA, Y0, SZ, _cols)
SUMS = r"\sum_{n=-\infty}^{\infty}"
_summ = r"$\displaystyle " + SUMS + r"\quad c_n\, e^{2\pi i n t}$"
_scol = {SUMS: NN, "c_n": CN, r"e^{2\pi i n t}": EV}
# a display formula's baseline: line its c up with the c's of the terms
_dy = sx.part(expansion, "c_0").bbox()[3] - sx.part(tex_at(_summ, XA, Y0, SZ, _scol), "c_n").bbox()[3]
summ = tex_at(_summ, XA, Y0 + _dy, SZ, _scol)
series = lambda: (lhs(), summ())


def glyphs(fn, keys):
    """The glyphs of those parts of a label."""
    ds = [sx.part(fn, k) for k in keys]
    return lambda: [d() for d in ds]


term = {n: glyphs(expansion, [c] + ([e] if e else [])) for n, c, e in TERMS}
ops = glyphs(expansion, OPS)
c_keys, e_keys = [c for _, c, _ in TERMS], [e for _, _, e in TERMS if e]


def squeezed(keys, gap=22.0):
    """Those parts slid together towards the summand: the terms close up, ``gap`` pt apart, each moving as one, the
    operators in the gaps (the dots after the last term)."""
    from splinx.morph import Drawing
    x = sx.part(summ, "c_n").bbox()[0]
    shift, slots = {}, []
    for _, c, e in TERMS:                       # a term's coefficient and exponential move together
        bb = [sx.part(expansion, key).bbox() for key in (c, e) if key]
        x0, x1 = min(b[0] for b in bb), max(b[2] for b in bb)
        shift[c] = shift[e] = x - x0
        x += x1 - x0
        slots.append(x + gap / 2)               # the middle of the gap after it
        x += gap
    ops = sorted(sx.part(expansion, "+").items, key=lambda it: it.bbox()[0])
    dots = sx.part(expansion, r"\cdots").items
    d0 = min(it.bbox()[0] for it in dots)
    items = []
    for key in keys:
        if key in shift:
            items += [it.transformed([[1, 0, shift[key]], [0, 1, 0]]) for it in sx.part(expansion, key).items]
        elif key == "+":
            for it, cx in zip(ops, slots):
                x0, _, x1, _ = it.bbox()
                items.append(it.transformed([[1, 0, cx - (x0 + x1) / 2], [0, 1, 0]]))
        else:
            items += [it.transformed([[1, 0, slots[-1] + gap / 2 + 2 - d0], [0, 1, 0]]) for it in dots]
    return Drawing(items)


# ---- the five-vector demo, drawn small in the middle, then grown into the portrait's box
DEMO_S, DEMO_C = 0.8, np.array([480.0, 330.0])
BOXC = np.array([(RX0 + RX1) / 2, (RY0 + RY1) / 2])
DEMO = (BOXC, DEMO_S, DEMO_C)
N5, C5 = coeffs(2)


def demo_vector(i):
    """Vector i of the five (at t = 0); vector 0, the constant c_0, is the dot the chain hangs from."""
    pts, r = chain(N5, C5, 0.0)
    if i == 0:
        return lambda: sx.circle(*((pts[0] - BOXC) * DEMO_S + DEMO_C), 3.2, fill=EV, stroke=None)
    return lambda: epicycles(pts[i - 1:i + 1], r[i - 1:i + 1], view=DEMO)


def demo_dot():
    sx.circle(*((C5[0].real, C5[0].imag) - BOXC) * DEMO_S + DEMO_C, 3.2, fill=EV, stroke=None)


def demo_chain(t=None):
    def draw():
        demo_dot()
        epicycles(*chain(N5, C5, T5() if t is None else t), view=DEMO)
    return draw


demo_tip = lambda: (chain(N5, C5, T5())[0][-1] - BOXC) * DEMO_S + DEMO_C
demo_blob = lambda: sx.poly((partial(2, 2048) - BOXC) * DEMO_S + DEMO_C, stroke=LINE, width=1.4, fill=None)

# ---- the corner: the truncated sum, its counters, the coefficients' integral
trunc = tex_at(r"$\displaystyle f(t) \approx \sum_{n=-N}^{N} c_n\, e^{2\pi i n t}$", EQX, EQY, 24,
               {"N": NN, "c_n": CN, r"e^{2\pi i n t}": EV})
partial_sum = tex_at(r"$\displaystyle S_N(t) = \sum_{|n| \le N} c_n\, e^{2\pi i n t}$", EQX, EQY, 24,
                     {"S_N(t)": LINE, r"|n| \le N": NN, "c_n": CN, r"e^{2\pi i n t}": EV})
limit = tex_at(r"$\displaystyle f(t) = \lim_{N \to \infty} \sum_{|n| \le N} c_n\, e^{2\pi i n t}$", EQX, EQY, 24,
               {"f(t)": LINE, r"\lim_{N \to \infty}": NN, r"|n| \le N": NN, "c_n": CN, r"e^{2\pi i n t}": EV})
integral = tex_at(r"$\displaystyle c_n = \int_0^1 f(t)\, e^{-2\pi i n t}\, dt$", EQX + 6, 290, 26,
                  {"c_n": CN, "f(t)": LINE, r"e^{-2\pi i n t}": EV})
ENERGY = np.sum(np.abs(C[FREQ != 0]) ** 2)


def error(n):
    """‖f − S_N‖ / ‖f − c_0‖ by Parseval: the share of the coefficients' energy left out."""
    w = np.clip(n + 1 - np.abs(FREQ), 0, 1)
    w[FREQ == 0] = 1
    return float(np.sqrt(np.sum((1 - w) ** 2 * np.abs(C) ** 2) / ENERGY))


def counter():
    sx.decimal(N(), EQX + 4, ROW1, 16, digits=0, color=NN, prefix=r"$N = $")
    sx.decimal(2 * round(N()) + 1, PX1, ROW1, 16, digits=0, color=MUTED, anchor="right",
               suffix=r"$\ \textrm{vectors}$")


def error_row():
    sx.decimal(100 * error(N()), EQX + 4, ROW2, 16, digits=1, color=TEXT,
               prefix=r"$\|f - S_N\|\,/\,\|f\| = $", suffix=r"$\,\%$")


parseval = tex_at(r"$\sum_n |c_n|^2 = \int_0^1 |f(t)|^2\,dt$", EQX + 4, ROW2, 16, {"|c_n|^2": CN, "f(t)": LINE})

# ---- the spectrum |c_n|, log scale, with the band |n| <= N
SP = sx.Plot(PX0 + 34, PY0 + 36, PX1 - PX0 - 50, PY1 - PY0 - 80, (-120, 120), (-3.6, 2.4))
NS = np.arange(-120, 121)
MAG = np.log10(np.abs(C[NS % M]) + 1e-12)


def spectrum_axes():
    x0, y0, w, h = SP.x0, SP.y0, SP.w, SP.h
    sx.poly([[x0, y0], [x0, y0 + h], [x0 + w, y0 + h]], stroke=MUTED, width=0.7, fill=None)
    for v in (-120, -60, 0, 60, 120):
        sx.tex(f"${v}$", SP.X(v), y0 + h + 15, 10, MUTED, "center")
    for e in (-2, 0, 2):
        sx.tex(f"$10^{{{e}}}$", x0 - 5, SP.Y(e) + 3.5, 10, MUTED, "right")
    sx.tex(r"$n$", x0 + w + 6, y0 + h + 4, 12, TEXT)
    sx.tex(r"$|c_n|$", x0 + 4, y0 - 8, 13, CN)


def band(n):
    return lambda: SP.area(np.array([-n(), n()]), np.array([-3.6, -3.6]), np.array([2.4, 2.4]), NN, 12)


TAIL = 70
_top = SP.Y(MAG[np.abs(NS) >= TAIL].max())
tail_brace = lambda: sx.brace((SP.X(TAIL), _top - 2, SP.X(120), _top), "top", r"$|c_n| \to 0$", 14, CN, gap=4)


def drawing(n):
    return lambda: sx.poly(partial(n(), 4096), stroke=LINE, width=1.4, fill=None)


def vectors_at_start(n):
    def draw():
        nn, cc = coeffs(int(np.ceil(n())))
        w = np.clip(n() + 1 - np.abs(nn), 0, 1)
        w[nn == 0] = 1
        epicycles(*chain(nn, cc * w, 0.0))
    return draw


NF, CF = coeffs(NMAX)


def full_chain():
    pts, r = chain(NF, CF, T())
    epicycles(pts, r, alpha=SHOW())
    x, y = pts[-1]
    sx.rect(x - ZW / 2, y - ZH / 2, ZW, ZH, fill=None, stroke=FRAME, width=0.9, opacity=100 * SHOW())


def inset():
    """The same scene around the chain's tip, magnified ZOOM times and cut to the panel."""
    t = T()
    pts, r = chain(NF, CF, t)
    c = pts[-1]
    mid = np.array([(PX0 + PX1) / 2, (PY0 + PY1) / 2])
    box = (PX0 + 1, PY0 + 1, PX1 - 1, PY1 - 1)
    drawn = CURVE[:int(min(t, 1.0) * FINE_N) + 1]
    near = np.nonzero(np.max(np.abs(drawn - c), axis=1) < max(ZW, ZH))[0]
    if len(near) > 1:
        pieces = []
        for run in np.split(near, np.nonzero(np.diff(near) > 1)[0] + 1):
            if len(run) > 1:
                pieces += clipped((drawn[run[0]:run[-1] + 1] - c) * ZOOM + mid, box)
        if pieces:
            sx.multi(pieces, stroke=LINE, width=2.0, fill=None, opacity=100 * SHOW())
    epicycles(pts, r, view=(c, ZOOM, mid), clip=box, alpha=SHOW())


tip_label = tex_at(r"$\textrm{the tip: } S_N(t)$", PX0 + 2, PY0 - 7, 14, {"S_N(t)": LINE})


def zoom_window(span=0.2, lo=0.15, hi=0.6):
    """The stretch of the drawing (a fraction of it, starting between lo and hi) that stays closest together, and
    its centre."""
    ts = np.linspace(0, 1, 2000, endpoint=False)
    tips = CURVE[(ts * FINE_N).astype(int)]
    a = min(np.linspace(lo, hi, 46), key=lambda a0: np.ptp(tips[(ts >= a0) & (ts <= a0 + span)], axis=0).max())
    sel = tips[(ts >= a) & (ts <= a + span)]
    return a, a + span, tuple(float(v) for v in (sel.min(0) + sel.max(0)) / 2)


def scene():
    sx.sequence(reset=True)
    sx.add(background)
    # the series term by term, each term lighting up with its vector
    # the formula is always typeset whole: each new term makes room as it comes in (a morph between the compact
    # formulas before and after), the line staying centred as it grows
    vecs = [demo_vector(i) for i in range(len(N5))]
    full = lambda: (lhs(), expansion())
    centre = (sx.capture(full).bbox()[0] + sx.capture(full).bbox()[2]) / 2

    def partial_series(ns, dots=False):
        parts = [c + (r"\, " + e if e else "") for n, c, e in TERMS if n in ns]
        latex = r"$f(t) = " + r"\;+\;".join(parts) + (r"\;+\;\cdots" if dots else "") + "$"
        return tex_at(latex, centre, Y0, SZ, _cols, anchor="center")
    shown = partial_series(set())
    sx.play(sx.Write(shown), duration=0.8, label="f(t)")
    have = set()
    for v, n in zip(vecs, N5):
        have.add(n)
        nxt = partial_series(set(have))
        key = next(c for m, c, _ in TERMS if m == n)
        sx.play(sx.FadeIn(v, scale=0.3), sx.Transform(shown, nxt, unmatched="fade"), duration=1.0,
                label=f"c_{n}")
        sx.play(sx.Indicate(sx.part(nxt, key), color=TEXT), duration=0.5, label=f"c_{n} lights up")
        shown = nxt
    sx.play(sx.Transform(shown, full, unmatched="fade"), duration=0.8, label="+ ...")
    sx.wait(0.6)
    # they turn: five vectors draw a blob
    spin = demo_chain()
    sx.remove(*vecs)
    sx.add(spin)
    sx.play(T5.to(1, ease="linear"), sx.TracedPath(demo_tip, LINE, 1.4, dt=1 / 240, persist=False),
            duration=4.0, label="five vectors turn")
    still = demo_chain(0.0)
    sx.remove(spin)
    sx.add(demo_blob, still)
    # all of them are one summand: the terms slide together and merge into c_n e^{2 pi i n t}
    cs, es, os_ = glyphs(expansion, c_keys), glyphs(expansion, e_keys), glyphs(expansion, OPS)
    sx.remove(full)
    sx.add(lhs, cs, es, os_)
    cs2, es2, os2 = squeezed(c_keys), squeezed(e_keys), squeezed(OPS)
    sx.play(sx.Transform(cs, cs2), sx.Transform(es, es2), sx.Transform(os_, os2), duration=1.1, ease="in_out",
            label="slide together")
    tc, te, ts = glyphs(summ, ["c_n"]), glyphs(summ, [r"e^{2\pi i n t}"]), glyphs(summ, [SUMS])
    sx.play(sx.Lagged(sx.Transform(os2, ts, unmatched="scale"), sx.Transform(cs2, tc, unmatched="morph"),
                      sx.Transform(es2, te, unmatched="morph"), lag=0.3), duration=2.8, label="one summand")
    sx.remove(lhs, tc, te, ts)
    sx.add(series)
    # below c_n and above e^{2 pi i n t}, clear of the sum's limits
    box, c_box, e_box = sx.capture(summ).bbox(), sx.part(summ, "c_n").bbox(), sx.part(summ, r"e^{2\pi i n t}").bbox()
    amp = lambda: sx.brace(c_box, "bottom", r"\textrm{coefficient}", 17, CN, gap=box[3] - c_box[3] - 6)
    vec = lambda: sx.brace(e_box, "top", r"\textrm{rotating vector}", 17, EV, gap=e_box[1] - box[1] + 2)
    sx.play(sx.Lagged(sx.Write(amp), sx.Write(vec), lag=0.5), duration=1.6, label="parts")
    sx.wait(1.0)
    sx.play(sx.FadeOut(amp, shift=(0, 8)), sx.FadeOut(vec, shift=(0, -8)), duration=0.7, label="clear")
    # to the corner, truncated; the demo grows into the portrait's box
    real_blob, real_chain = drawing(N), vectors_at_start(N)
    big_blob = lambda: sx.poly(partial(2, 4096), stroke=LINE, width=1.4, fill=None)
    big_dot = lambda: sx.circle(C5[0].real, C5[0].imag, 3.2, fill=EV, stroke=None)
    big_chain = lambda: (big_dot(), epicycles(*chain(N5, C5, 0.0)))     # shape for shape like the demo
    sx.play(sx.Transform(series, trunc, match={r"\infty": "N"}, arc=-20), sx.Transform(demo_blob, big_blob),
            sx.Transform(still, big_chain), duration=2.0, label="truncate")
    sx.remove(big_blob, big_chain)
    sx.add(real_blob, big_dot, real_chain)
    sx.play(sx.FadeIn(counter, shift=(0, 8)), sx.Write(integral), duration=1.8, label="coefficients")
    sx.play(sx.Indicate(sx.part(integral, "f(t)"), color=LINE), duration=1.0, label="f(t)")
    sx.play(sx.Indicate(sx.part(integral, "c_n"), color=CN), duration=1.0, label="c_n")
    # the spectrum and the error, as N grows
    spectrum, live_band = sx.PlotLine(SP, NS, MAG, CN, 1.1), band(N)
    sx.play(sx.FadeOut(integral, shift=(0, 10)), sx.FadeIn(frame), sx.FadeIn(spectrum_axes, shift=(0, 10)),
            duration=1.0, label="spectrum")
    sx.play(spectrum, sx.FadeIn(live_band), sx.FadeIn(error_row, shift=(0, 6)), duration=2.0, label="the c_n")
    sx.play(N.to(12), duration=2.6, ease="in_out", label="N = 12")
    sx.play(N.to(60), duration=3.0, ease="in_out", label="N = 60")
    sx.play(sx.Write(tail_brace), duration=1.2, label="|c_n| -> 0")
    sx.wait(1.0)
    sx.play(sx.Transform(error_row, parseval), duration=1.6, label="Parseval")
    sx.wait(1.4)
    # every vector, with the magnified tip; the camera flies in on the busiest stretch
    sx.play(sx.FadeOut(real_blob), sx.FadeOut(real_chain), sx.FadeOut(big_dot), sx.FadeOut(spectrum_axes), sx.FadeOut(live_band),
            sx.FadeOut(spectrum), sx.FadeOut(tail_brace), sx.FadeOut(parseval, shift=(0, 6)),
            sx.Transform(trunc, partial_sum), N.to(NMAX), duration=1.6, label=f"N = {NMAX}")
    sx.add(full_chain, inset)
    sx.play(SHOW.to(1), sx.FadeIn(tip_label), duration=0.8, label="vectors")
    # time slows to SLOW of its speed for a while, the camera on the inset; later it flies in on the busiest stretch
    us = np.linspace(0, 1, 4001)
    ramp = lambda x: np.clip(x, 0, 1) ** 2 * (3 - 2 * np.clip(x, 0, 1))
    s0, s1, e = SLOW_AT[0], SLOW_AT[1], 0.03
    speed = 1 - (1 - SLOW) * ramp((us - s0) / e) * (1 - ramp((us - s1 + e) / e))
    clock = np.r_[0, np.cumsum((speed[1:] + speed[:-1]) / 2)]
    clock /= clock[-1]
    warp = lambda u: float(np.interp(u, us, clock))          # screen time → drawing time, smoothly
    screen = lambda t: float(np.interp(t, clock, us))        # and back
    length = DRAW * (len(us) - 1) / ((speed[1:] + speed[:-1]).sum() / 2)
    a, b, centre = zoom_window(lo=warp(min(0.8, s1 + 0.12)), hi=0.75)
    ua, ub = screen(a), screen(b)
    cx, cy = centre
    NOTE = r"$|c_n| \to 0\colon\ \textrm{the last vectors are tiny}$"
    note = tex_at(NOTE, cx - 176, cy - 86, 6.4, {"|c_n|": CN})
    note_bg = lambda: (sx.rect(cx - 179, cy - 95, sx.texw(NOTE, 6.4) + 6, 13, fill=BG, stroke=None, opacity=85),
                       note())
    slow_label = tex_at(rf"$\textrm{{slow motion}}\ \cdot\ \times 1/{round(1 / SLOW)}$", PX1 - 2, PY0 - 7, 13,
                        color=MUTED, anchor="right")
    hold = lambda: sx.Animate(lambda u: None, persist=False)
    panel = ((PX0 + PX1) / 2, (PY0 + PY1) / 2 - 10)          # the inset and the labels above it
    sx.add(dimmer)
    sx.play(T.to(1, ease=warp), sx.TracedPath(lambda: tip(T()), LINE, 1.3, dt=1 / 400),
            sx.Chain(hold(),            # the camera settles on the inset, then time slows; it speeds up, then back
                     sx.Together(sx.CameraMove(center=panel, zoom=1.4, ease="smooth"), DIM.to(1, ease="smooth"),
                                 sx.FadeIn(slow_label)), hold(),
                     sx.Indicate(tip_label, scale=1.15, color=LINE), hold(),
                     sx.Together(sx.CameraMove(center="canvas", zoom=1.0, ease="smooth"), DIM.to(0, ease="smooth"),
                                 sx.FadeOut(slow_label)),
                     hold(), sx.CameraMove(center=centre, zoom=2.6, ease="smooth"), sx.FadeIn(note_bg), hold(),
                     sx.FadeOut(note_bg), sx.CameraMove(center="canvas", zoom=1.0, ease="smooth"), hold(),
                     weights=[s0 - 0.05, 0.04, 0.01, 0.03, s1 - s0 - 0.03, 0.04, max(0.0, ua - 0.10 - s1), 0.06,
                              0.015, max(0.0, ub - ua - 0.09), 0.015, 0.06, max(0.0, 1 - ub)]),
            duration=length, ease="linear", label="drawing")   # the parts keep their own easings
    sx.remove(dimmer)
    # the vectors go; the series takes its final form
    sx.play(SHOW.to(0), sx.FadeOut(frame), sx.FadeOut(tip_label), duration=1.2, label="finished")
    sx.remove(full_chain, inset, counter)
    done = lambda: (sx.tex(rf"$N = {NMAX}$", EQX + 4, ROW1, 16, NN),
                    sx.tex(rf"${2 * NMAX + 1}\ \textrm{{vectors}}$", PX1, ROW1, 16, MUTED, "right"))
    sx.add(done)
    sx.play(sx.Transform(partial_sum, limit), sx.FadeOut(done), duration=1.8, label="limit")
    sx.play(sx.Circumscribe(limit, NN, pad=6), duration=1.4, label="highlight")
    sx.wait(2.5)
    return sx.Anim("fourier-portrait", W, H, fps=FPS)


# ================================================================ frames → MP4
_JOB = None


def _render(ks):
    anim, n, folder = _JOB
    sx._S = None
    s = sx.session()
    try:
        for k in ks:
            r = s.ex("file.new", name=f"f{k}", width=W, height=H, units="Points", backgroundContents="white")
            sx._check.begin(W, H)
            anim.scene(anim.t(k, n))
            s.flush()
            s.call("ui.render", {"path": os.path.join(folder, f"f-{k:05d}.png"), "scale": SCALE})
            s.ex("file.close", index=r["index"])
    finally:
        s.close()
        sx._S = None


def main():
    global _JOB
    anim = scene()
    anim._prepare()
    n = anim.n_frames()
    frames = os.path.join(OUT, "frames")
    os.makedirs(frames, exist_ok=True)
    ks = ONLY or list(range(1, n + 1))
    _JOB = (anim, n, frames)
    workers = max(1, min(10, os.cpu_count() or 1, len(ks)))
    with mp.get_context("fork").Pool(workers) as pool:
        pool.map(_render, [ks[i::workers] for i in range(workers)])
    print(f"{len(ks)} of {n} frames ({n / FPS:.1f} s) in {frames}")
    if MP4 and not ONLY:
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", str(FPS), "-i",
                        os.path.join(frames, "f-%05d.png"), "-vf", "format=yuv420p", "-c:v", "libx264", "-crf", "17",
                        "-preset", "slow", "-movflags", "+faststart", MP4], check=True)
        print(f"wrote {MP4}")


if __name__ == "__main__":
    main()
