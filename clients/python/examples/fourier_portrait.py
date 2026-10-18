"""A portrait drawn by a Fourier series: python examples/fourier_portrait.py photo.png [out_dir] [mp4_path]
(default out_dir: fourier-portrait; the MP4 only when its path is given; --frames 10,200,… renders only those;
--config tunables.json overrides any of TUNABLES below by name, e.g. {"NMAX": 400, "SLOW": 0.2}).

A photo of a person becomes a line drawing (examples/fourier_lines.py, next to this script). The person is told from
the background without assuming any colours: the background's colours are taken from the picture's top edge and the
upper half of its sides, every pixel is scored by how much nearer it is to a colour model of the person (refined
from the pixels surely theirs, as GrabCut does) than to the background, and the score is smoothed along the image
but not across its edges; with OpenCV installed, a graph cut (cv2.grabCut) settles the doubtful pixels. The outline
is traced with Splinx's Image Trace (the Silhouettes preset), the lines inside it (a difference of Gaussians, finer
on the face) with the Line Art preset, and the traced strokes are thinned to centre lines; a pair of round lenses is
found with a Hough transform and drawn as circles. Every line is joined into one closed walk: the pieces are linked
by their shortest connections and the walk goes over each line, retracing ink rather than jumping wherever it can (a
Chinese-postman tour). The curve is cached as <out_dir>/<photo>-curve.npz.

Its complex Fourier coefficients c_n draw it back as 2N + 1 rotating vectors, tip to tail, largest first. The
animation writes the series term by term as its first vectors appear and turn, slides the terms together into one
summand, truncates the sum while the spectrum of the c_n and a live error counter show the drawing sharpen, turns
the error into Parseval's identity, then draws the whole portrait with N = 800 and a magnified inset of the tip,
slowing time down for a close look at the inset and flying the camera in on the busiest stretch, and ends on the
limit. Frames are rendered by the engine at 2x (1920 x 1080) and encoded with ffmpeg.
"""
import json
import multiprocessing as mp
import os
import subprocess
import sys

import numpy as np

from splinx import draw as sx

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fourier_lines import line_drawing, one_walk  # noqa: E402  (the photo's lines, as one walk)

_opts = {"--frames": None, "--config": None}       # options that take a value
args, _i = [], 1
while _i < len(sys.argv):
    if sys.argv[_i] in _opts and _i + 1 < len(sys.argv):
        _opts[sys.argv[_i]] = sys.argv[_i + 1]
        _i += 1
    elif not sys.argv[_i].startswith("--"):
        args.append(sys.argv[_i])
    _i += 1
if not args:
    sys.exit(__doc__)
PHOTO = os.path.abspath(args[0])
OUT = os.path.abspath(args[1]) if len(args) > 1 else os.path.abspath("fourier-portrait")
MP4 = os.path.abspath(args[2]) if len(args) > 2 else None
ONLY = [int(k) for k in _opts["--frames"].split(",")] if _opts["--frames"] else None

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
DRAW = 25.0                                     # seconds the drawing would take at full speed
SLOW, SLOW_AT = 0.1, (0.18, 0.46)               # slow motion: that speed over that part of the drawing
# --config file.json overrides any of these by name ({"NMAX": 400, "SLOW": 0.2, "LINE": "#ffffff", …})
TUNABLES = ("FPS", "SCALE", "BG", "TEXT", "MUTED", "CN", "EV", "NN", "LINE", "FRAME", "ARROW", "RINGC", "NMAX", "M",
            "DRAW", "SLOW", "SLOW_AT")
if _opts["--config"]:
    with open(_opts["--config"]) as _fh:
        _cfg = json.load(_fh)
    for _k, _v in _cfg.items():
        if _k in TUNABLES:
            globals()[_k] = tuple(_v) if isinstance(_v, list) else _v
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
    if SHOW() > 0.01:                     # the box is what the inset magnifies
        sx.tex(rf"$\times {ZOOM:g}$", x + ZW / 2 + 2, y - ZH / 2 - 1, 7, FRAME)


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


tip_label = tex_at(rf"$\textrm{{the tip: }} S_N(t)\textrm{{, the small box }} \times {ZOOM:g}$", PX0 + 2, PY0 - 7, 14,
                   {"S_N(t)": LINE})


def zoom_window(span=0.2, lo=0.15, hi=0.6):
    """The stretch of the drawing (a fraction of it, starting between lo and hi) that stays closest together, and
    its centre."""
    ts = np.linspace(0, 1, 2000, endpoint=False)
    tips = CURVE[(ts * FINE_N).astype(int)]
    a = min(np.linspace(lo, hi, 46), key=lambda a0: np.ptp(tips[(ts >= a0) & (ts <= a0 + span)], axis=0).max())
    sel = tips[(ts >= a) & (ts <= a + span)]
    return a, a + span, tuple(float(v) for v in (sel.min(0) + sel.max(0)) / 2)


def partial_series(ns, dots=False):
    """The series' terms n in ns, written out as one formula centred where the whole expansion is."""
    full = lambda: (lhs(), expansion())
    centre = (sx.capture(full).bbox()[0] + sx.capture(full).bbox()[2]) / 2
    parts = [c + (r"\, " + e if e else "") for n, c, e in TERMS if n in ns]
    latex = r"$f(t) = " + r"\;+\;".join(parts) + (r"\;+\;\cdots" if dots else "") + "$"
    return tex_at(latex, centre, Y0, SZ, _cols, anchor="center")


def scene(opening=True, show_integral=True):
    """The animation's timeline. ``opening=False``: f(t) = is on screen from the start (not written);
    ``show_integral=False``: the coefficients' integral isn't written (when what comes before has shown it)."""
    sx.sequence(reset=True)
    sx.add(background)
    # the series term by term, each term lighting up with its vector
    # the formula is always typeset whole: each new term makes room as it comes in (a morph between the compact
    # formulas before and after), the line staying centred as it grows
    vecs = [demo_vector(i) for i in range(len(N5))]
    full = lambda: (lhs(), expansion())
    shown = partial_series(set())
    if opening:
        sx.play(sx.Write(shown), duration=0.8, label="f(t)")
    else:
        sx.add(shown)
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
    spectrum, live_band = sx.PlotLine(SP, NS, MAG, CN, 1.1), band(N)
    if show_integral:
        sx.play(sx.FadeIn(counter, shift=(0, 8)), sx.Write(integral), duration=1.8, label="coefficients")
        sx.play(sx.Indicate(sx.part(integral, "f(t)"), color=LINE), duration=1.0, label="f(t)")
        sx.play(sx.Indicate(sx.part(integral, "c_n"), color=CN), duration=1.0, label="c_n")
        # the spectrum and the error, as N grows
        sx.play(sx.FadeOut(integral, shift=(0, 10)), sx.FadeIn(frame), sx.FadeIn(spectrum_axes, shift=(0, 10)),
                duration=1.0, label="spectrum")
    else:
        sx.play(sx.FadeIn(counter, shift=(0, 8)), sx.FadeIn(frame), sx.FadeIn(spectrum_axes, shift=(0, 10)),
                duration=1.2, label="spectrum")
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
