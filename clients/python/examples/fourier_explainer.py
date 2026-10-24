"""From a photo to one closed curve to its Fourier series, every step animated:

    python examples/fourier_explainer.py photo.png [--out DIR] [--mp4 PATH] [--gif PATH] [--config cfg.json]
                                         [--workers N] [--only explainer|fourier] [--stills 3.5,40,…]
                                         [--preview CHAPTERS] [--preview-fps N] [--live-port PORT] [--check]

The first part shows how examples/fourier_lines.py turns the photo into the single curve: cropping and upscaling
(nearest, bilinear, bicubic and Lanczos-3 kernels compared: their curves, a row of the photo rebuilt from its
pixels, and the 2-D result on a close-up), the background's colours (the rim strips sampled, the samples flying into
a colour-space plot with their density, marginal histograms, k-means steps and 1σ/2σ ellipses, a probe pixel with
its live distance), the person's colours and the score between the two clouds (the decision field and its zero
line), its refinement, edge-aware smoothing, the graph cut, the outline traced with Image Trace, the inner lines (a
difference of Gaussians, traced as Line Art), thinning, the cleanup (short strands, the lenses fitted as circles),
the one closed walk over every line, resampling by arc length, the curve as complex numbers and their discrete
Fourier transform. Each chapter has its picture on the right (raster stages cross-fade or wipe into each other), the
governing formulas on the left and its numbers. Then the second part, examples/fourier_portrait.py, draws the curve
back with rotating vectors; the two are one video.

Nothing is specific to one photo: the crop, the zoom targets (a lens when the person wears round glasses, else the
densest lines on the face) and every number shown come from the image.

Render with another photo
-------------------------
    python examples/fourier_explainer.py me.jpg --out me-explainer --mp4 me.mp4

Every stage is cached in DIR/cache under a hash of the image's bytes, the code of the stages and their
parameters (the line drawing, the walk, the resampled curve and its coefficients), and frames whose drawing calls
hash the same as when they were last rendered are skipped, so a second run of the same image only encodes the video;
changing a duration re-renders only the frames that changed. ``--stills 12,40.5`` renders single moments (seconds of
the whole video) as PNGs to look at; ``--check`` runs the layout check over the timeline.

Tunables (a JSON file passed with --config; any subset):
    {"terms": 800, "samples": 8192, "draw_seconds": 25, "slow": 0.1, "slow_at": [0.18, 0.26], "grabcut": true,
     "pace": 0.95, "fps": 30, "scale": 2.0, "colors": {"BG": "#0B0A1F", "LINE": "#6CC4F4", …}}
``pace`` stretches (> 1) or shortens the first part; ``colors`` take the names of fourier_portrait.py's palette.
For a busy photo: ``"hint": {"box": [x0, y0, x1, y1], "person": [[x, y], …]}`` (the photo's pixels: the part to look
in, and a polygon the person lies within; outside it is background), ``"hint_lean"`` (how far the score inside the
polygon leans to the person), ``"dark"`` / ``"fine"`` (the line thresholds), ``"hairline": true`` (the boundary of
hair and skin as a contour of its own) and ``"hair_quiet"`` (inside the hair, only long strands); see
fourier_lines.py. The hint is shown where it acts.

In the app's Script panel (or with --live-port), ``--preview 3`` (or ``3-5``) plays those chapters of the first part
in the panel's timeline (``--preview fourier``: the second part), at most 5400 frames (``--preview-fps``).
"""
import argparse
import base64
import hashlib
import io
import json
import multiprocessing as mp
import os
import pickle
import shutil
import subprocess
import sys
import time

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import fourier_lines as FL  # noqa: E402

from splinx import draw as sx  # noqa: E402
from splinx import check as _check  # noqa: E402

DEFAULTS = {"terms": 800, "samples": 8192, "draw_seconds": 25.0, "slow": 0.1, "slow_at": [0.18, 0.26],
            "grabcut": True, "pace": 0.95, "fps": 30, "scale": 2.0, "colors": {}, "hint": None, "hint_lean": 0.0,
            "dark": None, "fine": None, "hairline": False, "hair_quiet": 0.0}


def parse():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0], formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("photo")
    ap.add_argument("--out", default="fourier-explainer")
    ap.add_argument("--mp4")
    ap.add_argument("--gif")
    ap.add_argument("--config")
    ap.add_argument("--workers", type=int, default=max(1, min(10, (os.cpu_count() or 2) - 1)))
    ap.add_argument("--only", choices=["explainer", "fourier"])
    ap.add_argument("--stills")
    ap.add_argument("--preview")
    ap.add_argument("--preview-fps", type=float, default=None)
    ap.add_argument("--live-port", type=int)
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    cfg = json.loads(json.dumps(DEFAULTS))
    if a.config:
        with open(a.config) as fh:
            cfg.update(json.load(fh))
        if isinstance(cfg["hint"], str):           # a hint in a file of its own, next to the config
            with open(os.path.join(os.path.dirname(os.path.abspath(a.config)), cfg["hint"])) as fh:
                cfg["hint"] = json.load(fh)
    return a, cfg


def say(msg):
    print(msg, flush=True)


# ================================================================ the stages, cached
def _sha(*parts) -> str:
    h = hashlib.sha1()
    for p in parts:
        h.update(p if isinstance(p, bytes) else json.dumps(p, sort_keys=True, default=str).encode())
    return h.hexdigest()[:16]


def _slim(v):
    """Arrays stored smaller: floats as float32."""
    if isinstance(v, np.ndarray) and v.dtype == np.float64 and v.size > 4096:
        return v.astype(np.float32)
    if isinstance(v, list):
        return [_slim(x) for x in v]
    if isinstance(v, tuple):
        return tuple(_slim(x) for x in v)
    return v


def cached(folder, name, key, compute):
    path = os.path.join(folder, f"{name}-{key}.pkl")
    t0 = time.time()
    if os.path.exists(path):
        with open(path, "rb") as fh:
            v = pickle.load(fh)
        say(f"  {name:<8} cached        ({time.time() - t0:5.1f} s)")
        return v
    v = compute()
    with open(path + ".tmp", "wb") as fh:
        pickle.dump(v, fh, protocol=5)
    os.replace(path + ".tmp", path)
    say(f"  {name:<8} computed      ({time.time() - t0:5.1f} s)")
    return v


def stages(photo, out, cfg):
    """(line-drawing stages, walk stages, resampled curve, coefficients), each cached under a hash of what it depends
    on: the image's bytes, the stages' code and their parameters."""
    folder = os.path.join(out, "cache")
    os.makedirs(folder, exist_ok=True)
    with open(photo, "rb") as fh:
        img = fh.read()
    with open(FL.__file__, "rb") as fh:
        code = fh.read()
    FL.GRABCUT = bool(cfg["grabcut"])
    FL.DARK = FL.DARK if cfg["dark"] is None else float(cfg["dark"])
    FL.FINE = FL.FINE if cfg["fine"] is None else float(cfg["fine"])
    FL.HAIRLINE, FL.HAIR_QUIET = bool(cfg["hairline"]), float(cfg["hair_quiet"])
    FL.HINT_LEAN = float(cfg["hint_lean"])
    k_lines = _sha(img, code, [FL.S, FL.DARK, FL.FINE, FL.GRABCUT, FL.HAIRLINE, FL.HAIR_QUIET, FL.HINT_LEAN,
                               cfg["hint"]])

    def lines():
        st = {}
        res = FL.line_drawing(photo, st, hint=cfg["hint"])
        return {k: _slim(v) for k, v in st.items()}, res
    st, res = cached(folder, "lines", k_lines, lines)
    k_walk = _sha(k_lines, "walk")

    def walk():
        ws = {}
        FL.one_walk(*res, stages=ws)
        return ws
    ws = cached(folder, "walk", k_walk, walk)
    k_four = _sha(k_walk, cfg["samples"])

    def fourier():
        Wk = ws["walk"]
        d = np.r_[0, np.cumsum(np.hypot(*np.diff(Wk, axis=0).T))]
        s_ = np.linspace(0, d[-1], cfg["samples"], endpoint=False)
        P = np.c_[np.interp(s_, d, Wk[:, 0]), np.interp(s_, d, Wk[:, 1])]
        return {"P": P, "length": float(d[-1]), "C": np.fft.fft(P[:, 0] + 1j * P[:, 1]) / len(P)}
    four = cached(folder, "fourier", k_four, fourier)
    return st, ws, four, k_walk


# ================================================================ the picture
def kmeans_history(x, k, steps=12):
    """fourier_lines.kmeans, keeping the centres after every step."""
    x = x[:: max(1, len(x) // 20000)]
    order = np.argsort(x[:, 0])
    c = x[order[((np.arange(k) + 0.5) / k * len(x)).astype(int)]].copy()
    out = [c.copy()]
    for _ in range(steps):
        lbl = np.argmin(((x[:, None] - c[None]) ** 2).sum(-1), 1)
        c = np.array([x[lbl == j].mean(0) if np.any(lbl == j) else c[j] for j in range(k)])
        out.append(c.copy())
    return out


def lab_to_rgb(L):
    """CIE Lab (D65) → sRGB hex (the inverse of fourier_lines.lab)."""
    fy = (L[0] + 16) / 116
    f = np.array([fy + L[1] / 500, fy, fy - L[2] / 200])
    xyz = np.where(f > 0.2069, f ** 3, (f - 16 / 116) / 7.787) * np.array([0.9505, 1.0, 1.089])
    c = xyz @ np.linalg.inv(np.array([[0.4124, 0.2126, 0.0193], [0.3576, 0.7152, 0.1192], [0.1805, 0.0722, 0.9505]]))
    c = np.clip(np.where(c > 0.0031308, 1.055 * np.clip(c, 0, None) ** (1 / 2.4) - 0.055, 12.92 * c), 0, 1)
    return "#" + "".join(f"{int(round(v * 255)):02X}" for v in c)


def rgb(hexc):
    return np.array([int(hexc[i:i + 2], 16) for i in (1, 3, 5)], float)


def mix(a, b, t):
    return "#" + "".join(f"{int(round(v)):02X}" for v in rgb(a) * (1 - t) + rgb(b) * t)


class Stage:
    """A raster in the S x S frame: ``img`` (uint8 RGB) and where its pixels are: pixel = S-frame * scale + offset."""

    def __init__(self, img, scale=1.0, offset=(0.0, 0.0), nearest=False, live=None):
        self.img = None if img is None else Image.fromarray(np.ascontiguousarray(img))
        self.scale, self.offset, self.nearest, self.live = scale, np.asarray(offset, float), nearest, live

    def picture(self):
        return self.live() if self.live else self


def colour_map(vals, lo, hi, stops):
    return sx.cmap(vals, lo, hi, stops)


def paint_mask(mask, on, off):
    out = np.empty(mask.shape + (3,), np.uint8)
    out[:] = rgb(off).astype(np.uint8)
    out[mask] = rgb(on).astype(np.uint8)
    return out


def edge(mask, k=3):
    return mask & ~FL.shrink(mask, k)


def segments_of(mask):
    """A pixel mask's 8-neighbour links as segments (x, y), as one_walk builds its graph."""
    ys, xs = np.nonzero(mask)
    on = set(zip(ys.tolist(), xs.tolist()))
    segs = []
    for y, x in on:
        for dy, dx in ((0, 1), (1, 0)):
            if (y + dy, x + dx) in on:
                segs.append(((x, y), (x + dx, y + dy)))
        for dy, dx in ((1, 1), (1, -1)):
            if (y + dy, x + dx) in on and (y + dy, x) not in on and (y, x + dx) not in on:
                segs.append(((x, y), (x + dx, y + dy)))
    return np.array(segs, float).reshape(-1, 2, 2)


def clip_segments(seg, box):
    """Segments (n, 2, 2) cut to a box (Liang–Barsky, all at once)."""
    if not len(seg):
        return seg
    a, d = seg[:, 0], seg[:, 1] - seg[:, 0]
    t0, t1 = np.zeros(len(seg)), np.ones(len(seg))
    ok = np.ones(len(seg), bool)
    for p, q in ((-d[:, 0], a[:, 0] - box[0]), (d[:, 0], box[2] - a[:, 0]),
                 (-d[:, 1], a[:, 1] - box[1]), (d[:, 1], box[3] - a[:, 1])):
        par = np.abs(p) < 1e-12
        ok &= ~(par & (q < 0))
        with np.errstate(divide="ignore", invalid="ignore"):
            r = np.where(par, 0, q / np.where(par, 1, p))
        t0 = np.where(~par & (p < 0), np.maximum(t0, r), t0)
        t1 = np.where(~par & (p > 0), np.minimum(t1, r), t1)
    ok &= t0 < t1
    return np.stack([a + d * t0[:, None], a + d * t1[:, None]], 1)[ok]


def polyline_segments(P, closed=False):
    P = np.asarray(P, float)
    if closed:
        P = np.vstack([P, P[:1]])
    return np.stack([P[:-1], P[1:]], 1)


def chain_runs(seg):
    """Consecutive segments joined into polylines where they meet (fewer, smoother paths)."""
    out, cur = [], None
    for a, b in seg:
        if cur is not None and np.abs(cur[-1] - a).max() < 1e-6:
            cur.append(b)
        else:
            if cur is not None:
                out.append(np.array(cur))
            cur = [a, b]
    if cur is not None:
        out.append(np.array(cur))
    return out


# ================================================================ the explainer
class Explainer:
    def __init__(self, F, st, ws, four, cfg, photo):
        self.F, self.st, self.ws, self.four, self.cfg = F, st, ws, four, cfg
        self.pace = float(cfg["pace"])
        self.q = sx.Sequence()
        self.now = 0.0
        self.chapters = []
        self.schedule = [(0.0, 0.0, None, None, "mix")]
        self.W, self.H = F.W, F.H
        S = FL.S
        self.S = S
        self.BOX = (F.RX0, F.RY0, F.RX1, F.RY1)
        self.BOXC = np.array([(F.RX0 + F.RX1) / 2, (F.RY0 + F.RY1) / 2])
        self.panel_w, self.panel_h = F.RX1 - F.RX0, F.RY1 - F.RY0
        # the photo, and where it lies in the S x S frame
        self.photo = np.asarray(Image.open(photo).convert("RGB"))
        x0, y0, x1, y1 = st["crop"]
        self.f = S / (x1 - x0)
        self.crop0 = np.array([x0, y0], float)
        ph, pw = self.photo.shape[:2]
        self.photo_box = np.array([-x0 * self.f, -y0 * self.f, (pw - x0) * self.f, (ph - y0) * self.f])
        # the square of the photo looked in (the hint's box, if any, then its centred top square), in the S frame
        hint = st.get("hint") or {}
        bx0, by0, bx1, by1 = hint.get("box") or (0, 0, pw, ph)
        side = min(bx1 - bx0, by1 - by0)
        bx0 += (bx1 - bx0 - side) // 2
        self.look_box = self.to_frame(np.array([[bx0, by0], [bx0 + side, by0 + side]], float)).ravel()
        self.hint_box = (self.to_frame(np.array(hint["box"], float).reshape(2, 2)).ravel() if hint.get("box")
                         else None)
        self.hint_poly = self.to_frame(np.array(hint["person"], float)) if hint.get("person") else None
        # the views: S-frame point p shows at (p - centre) * scale + anchor
        self.base = self.view((F.lo + F.hi) / 2, F.k)
        self.VIEW = sx.Value(self.base)
        self.CLIP = sx.Value(np.array(self.BOX, float))
        self.FADE = sx.Value(0.0)       # the raster's opacity
        self.DIM = sx.Value(0.0)        # how far the raster dims (under lines)
        self.focus, self.focus_r = self.find_focus()

    # ---------------------------------------------------------------- time
    def play(self, *anims, duration=1.0, **kw):
        if not anims:
            anims = (sx.Animate(lambda u: None, persist=False),)
        d = duration * self.pace
        self.q.play(*anims, duration=d, **kw)
        self.now += d

    def wait(self, s):
        self.q.wait(s * self.pace)
        self.now += s * self.pace

    def add(self, *fns):
        self.q.add(*fns)

    def remove(self, *fns):
        self.q.remove(*fns)

    def raster(self, stage, duration=0.0, mode="mix", anims=(), ease="smooth"):
        """From now the raster is ``stage``, cross-faded (mode "mix") or wiped in from the left ("wipe") over
        ``duration`` alongside ``anims``."""
        cur = self.schedule[-1][3] if self.schedule[-1][3] is not None else self.schedule[-1][2]
        d = duration * self.pace
        self.schedule.append((self.now, self.now + d, cur, stage, mode, sx.ease(ease)))
        if duration > 0:
            self.play(*anims, duration=duration)

    def chapter(self, k, name):
        self.chapters.append([k, name, self.now, None])

    def end_chapter(self):
        self.chapters[-1][3] = self.now

    # ---------------------------------------------------------------- views
    def view(self, centre, scale, anchor=None):
        a = self.BOXC if anchor is None else anchor
        return np.array([centre[0], centre[1], np.log(scale), a[0], a[1]], float)

    def fit(self, box, frame=None, anchor=None):
        """The view showing an S-frame box (x0, y0, x1, y1) as large as fits the frame (w, h) in pt."""
        w, h = frame or (self.panel_w, self.panel_h)
        sc = min(w / (box[2] - box[0]), h / (box[3] - box[1]))
        return self.view(((box[0] + box[2]) / 2, (box[1] + box[3]) / 2), sc, anchor)

    def zoom_on(self, p, half):
        return self.view(p, min(self.panel_w, self.panel_h) / (2 * half))

    def to_screen(self, P):
        v = self.VIEW()
        return (np.asarray(P, float) - v[:2]) * np.exp(v[2]) + v[3:5]

    def find_focus(self):
        """Where to look closely: a lens when there are round glasses, else the densest lines on the face, else the
        face's (or the person's) middle."""
        st = self.st
        if len(st["circles"]) == 2:
            cx, cy, r = min(st["circles"])
            return np.array([cx, cy]), r
        sk = st["lines_left"] & st["face"]
        if sk.any():
            dens = FL._box(sk, 81)
            y, x = np.unravel_index(np.argmax(dens), dens.shape)
            return np.array([x, y], float), 0.06 * self.S
        m = st["face"] if st["face"].any() else st["person"]
        ys, xs = np.nonzero(m)
        if not len(xs):
            return np.array([self.S / 2, self.S / 2]), 0.08 * self.S
        return np.array([xs.mean(), ys.mean()]), 0.06 * self.S

    # ---------------------------------------------------------------- drawing
    def place(self, arr, x, y, w, h):
        buf = io.BytesIO()
        Image.fromarray(arr).save(buf, "PNG", compress_level=1)
        _check.add(_check.Item("image", (x, y, x + w, y + h), "raster"))
        s = sx.session()
        s.queue("file.place", name="stage.png", dataBase64=base64.b64encode(buf.getvalue()).decode(), link=False,
                rect=[x, y, w, h], stretch=True)
        s.queue("select.none")

    def sample(self, stage, rect, size, ss=3):
        """The stage as seen in the current view, over the screen rect, at size (w, h) pixels (sampled ss x ss
        times per pixel and averaged, so that moving and zooming pixels don't shimmer)."""
        stage = stage.picture()
        out = size
        size = (size[0] * ss, size[1] * ss)
        v = self.VIEW()
        sc = np.exp(v[2])
        x0, y0, x1, y1 = rect
        kx, ky = (x1 - x0) / size[0], (y1 - y0) / size[1]
        # output pixel i → screen x0 + (i + 0.5) kx → S-frame → stage pixel
        a = kx / sc * stage.scale
        c = ((x0 + 0.5 * kx - v[3]) / sc + v[0]) * stage.scale + stage.offset[0] - 0.5
        e = ky / sc * stage.scale
        f = ((y0 + 0.5 * ky - v[4]) / sc + v[1]) * stage.scale + stage.offset[1] - 0.5
        bgc = tuple(int(x) for x in rgb(self.F.BG))
        im = stage.img.transform(size, Image.AFFINE, (a, 0, c, 0, e, f),
                                 resample=Image.NEAREST if stage.nearest else Image.BILINEAR, fillcolor=bgc)
        if ss > 1:
            im = im.reduce(ss)
            if im.size != out:
                im = im.resize(out, Image.BILINEAR)
        return np.asarray(im, np.float32)

    def raster_now(self):
        now = self.q._now
        entry = self.schedule[0]
        for e in self.schedule:
            if e[0] <= now + 1e-9:
                entry = e
        t0, t1, a, b = entry[:4]
        if b is None:
            return a, None, 0.0, "mix"
        if now >= t1:
            return b, None, 0.0, "mix"
        u = entry[5]((now - t0) / (t1 - t0)) if t1 > t0 else 1.0
        return a, b, u, entry[4]

    def draw_raster(self):
        fade = float(self.FADE())
        a, b, u, mode = self.raster_now()
        if fade < 0.004 or a is None and b is None:
            return
        cx0, cy0, cx1, cy1 = self.CLIP()
        rect = [max(0.0, cx0), max(0.0, cy0), min(self.W, cx1), min(self.H, cy1)]
        # only where a stage is: the photo's or the S-frame's extent on screen
        ext = self.photo_box if any(s is self.photo_stage for s in (a, b)) else np.array([0, 0, self.S, self.S])
        lo, hi = self.to_screen(ext[:2]), self.to_screen(ext[2:])
        rect = [max(rect[0], lo[0]), max(rect[1], lo[1]), min(rect[2], hi[0]), min(rect[3], hi[1])]
        rect = [np.floor(rect[0] * 2) / 2, np.floor(rect[1] * 2) / 2,
                np.ceil(rect[2] * 2) / 2, np.ceil(rect[3] * 2) / 2]
        if rect[2] - rect[0] < 1 or rect[3] - rect[1] < 1:
            return
        sc = self.cfg["scale"]
        size = (max(1, int(round((rect[2] - rect[0]) * sc))), max(1, int(round((rect[3] - rect[1]) * sc))))
        img = self.sample(a, rect, size) if a is not None else None
        if b is not None:
            other = self.sample(b, rect, size)
            if img is None:
                img = other * 0 + rgb(self.F.BG)
            if mode == "wipe":                  # the new stage comes in from the right
                col = int(round((1 - u) * size[0]))
                img[:, col:] = other[:, col:]
            else:
                img = img * (1 - u) + other * u
        bg = rgb(self.F.BG)
        k = fade * (1 - 0.72 * float(self.DIM()))
        img = bg + (img - bg) * k
        self.place(np.clip(img + 0.5, 0, 255).astype(np.uint8), rect[0], rect[1], rect[2] - rect[0], rect[3] - rect[1])
        if b is not None and mode == "wipe" and 0 < u < 1:
            x = rect[0] + (1 - u) * (rect[2] - rect[0])
            sx.poly([[x, rect[1]], [x, rect[3]]], stroke=self.F.TEXT, width=1.2, fill=None, opacity=80 * fade)

    def segs(self, seg, color, width=1.0, opacity=100, dash=None):
        """S-frame segments drawn in the current view, cut to the panel."""
        def draw():
            sseg = seg() if callable(seg) else seg
            if not len(sseg):
                return
            v = self.VIEW()
            pts = (np.asarray(sseg, float) - v[:2]) * np.exp(v[2]) + v[3:5]
            cut = clip_segments(pts.reshape(-1, 2, 2), self.CLIP())
            if len(cut):
                sx.multi(chain_runs(cut), stroke=color, width=width, fill=None, opacity=opacity,
                         **({"dash": dash} if dash else {}))
        return draw

    def line(self, P, color, width=1.0, opacity=100, closed=False, dash=None):
        return self.segs(polyline_segments(P, closed), color, width, opacity, dash)

    def tex(self, latex, x, y, size, colors=None, color=None, anchor="left", maxw=None):
        color = color or self.F.TEXT
        return lambda: sx.tex(latex, x, y, size, color, anchor, colors=colors, maxw=maxw)

    def to_frame(self, P):
        """Photo pixels → the S frame."""
        return (np.asarray(P, float) - self.crop0) * self.f

    def title(self, k, name):
        return self.tex(rf"$\textrm{{{k}}}\;\cdot\;\textrm{{{name}}}$", 30, 42, 16, color=self.F.MUTED)

    # ---------------------------------------------------------------- stages as rasters
    def build_stages(self):
        st, F = self.st, self.F
        S = self.S
        BG, LINE, CN, EV = F.BG, F.LINE, F.CN, F.EV
        self.photo_stage = Stage(self.photo, 1 / self.f, self.crop0)
        self.photo_px = Stage(self.photo, 1 / self.f, self.crop0, nearest=True)
        img = np.asarray(st["image"], np.uint8)
        self.image = Stage(img)
        self.image_px = Stage(img, nearest=True)
        self.SEQ = [(0, BG), (0.35, "#3A3683"), (0.7, CN), (1, "#F1EFFF")]
        self.DIV = [(0, CN), (0.5, "#14132C"), (1, LINE)]
        self.dbg = Stage(colour_map(st["d_bg"], 0, 40, self.SEQ))
        self.scores = [Stage(colour_map(s, -25, 25, self.DIV)) for s in st["scores"]]
        self.score = Stage(colour_map(st["score"], -25, 25, self.DIV))
        u, Ls = st["diffuse_in"]
        kk = S / u.shape[1]
        self.snap_steps = [0, 10, 40, 120, 400]
        snaps = [FL.diffuse(np.asarray(u, float), np.asarray(Ls, float), steps=n) if n else np.asarray(u, float)
                 for n in self.snap_steps]
        self.snaps = [Stage(colour_map(s, -12, 12, self.DIV), 1 / kk, (0, 0)) for s in snaps]
        self.smooth = Stage(colour_map(st["smooth"], -12, 12, self.DIV))
        self.zero = edge(st["fg_smooth"], 3)
        self.MASK = mix(BG, LINE, 0.34)
        self.OFF = "#16152F"
        if "trimap" in st:
            tm = st["trimap"]
            cols = {0: self.OFF, 2: mix(BG, CN, 0.5), 3: mix(BG, LINE, 0.42), 1: LINE}
            t = np.empty(tm.shape + (3,), np.uint8)
            for v, c in cols.items():
                t[tm == v] = rgb(c).astype(np.uint8)
            self.trimap, self.trimap_cols = Stage(t), cols
            self.cut = Stage(paint_mask(st["fg_cut"], cols[1], self.OFF))
        self.mask = Stage(paint_mask(st["person"], self.MASK, self.OFF))
        grey = np.asarray(Image.fromarray(img).convert("L"))
        self.grey = Stage(np.repeat(grey[..., None], 3, -1))
        D = np.where(st["face"], st["dog_face"], st["dog_body"])
        self.dog = Stage(colour_map(D, -24, 24, [(0, "#F1EFFF"), (0.35, EV), (0.5, BG), (1, "#3A3683")]))
        self.lines = Stage(paint_mask(st["lines"] | st["detail"], LINE, BG))
        self.filled = Stage(paint_mask(st["filled"], mix(BG, EV, 0.7), BG), nearest=True)
        self.skel = Stage(paint_mask(st["skeleton"], LINE, BG), nearest=True)
        self.face_edge = edge(st["face"], 2)

    # ---------------------------------------------------------------- left column
    def math(self, latex, row, size=21, colors=None, x=30, color=None):
        return self.tex(latex, x, row, size, colors=colors, color=color, maxw=418 - (x - 30))

    def note(self, latex, row, size=13, x=30, color=None):
        return self.tex(latex, x, row, size, color=color or self.F.MUTED, maxw=418 - (x - 30))

    def counter(self, value, x, y, size=16, prefix="", suffix="", digits=0, color=None):
        return lambda: sx.decimal(value(), x, y, size, digits=digits, color=color or self.F.TEXT, prefix=prefix,
                                  suffix=suffix)

    def colourbar(self, x, y, w, h, lo, hi, stops, label, ticks):
        F = self.F

        def draw():
            n = 64
            for i in range(n):
                c = sx.cmap(np.array([lo + (hi - lo) * (i + 0.5) / n]), lo, hi, stops)[0]
                sx.rect(x + w * i / n, y, w / n + 0.3, h, fill="#%02X%02X%02X" % tuple(c), stroke=None)
            for v, txt in ticks:
                sx.tex(txt, x + w * (v - lo) / (hi - lo), y + h + 14, 11, F.MUTED, "center")
            sx.tex(label, x + w + 10, y + h - 1, 14, F.TEXT)
        return draw

    def legend(self, items, x, y, size=12, gap=19):
        def draw():
            for i, (c, txt) in enumerate(items):
                sx.rect(x, y + i * gap - 9, 12, 10, fill=c, stroke=self.F.MUTED, width=0.4)
                sx.tex(txt, x + 19, y + i * gap, size, self.F.TEXT)
        return draw

    # ---------------------------------------------------------------- the colour space (chapters 2 and 3)
    def colour_space_data(self):
        """Samples of the background (the rim strips) and of the surest person pixels, in CIE Lab, where they are
        in the S frame and on the photo, the k-means steps, and the plot they go into (the two Lab axes that part
        the two clouds best)."""
        from PIL import ImageFilter
        st, S = self.st, self.S
        rng = np.random.default_rng(0)
        sq, (x_sq, y_sq), _ = FL.square(Image.fromarray(self.photo), st.get("hint"))
        side = sq.width
        sq = sq.resize((768, 768), Image.LANCZOS)
        L768 = FL.lab(np.asarray(sq.filter(ImageFilter.GaussianBlur(2)), float) / 255)
        rgb768 = np.asarray(sq)
        e, h = max(2, int(0.04 * 768)), int(0.5 * 768)
        rim = np.concatenate([L768[:e].reshape(-1, 3), L768[:h, :e].reshape(-1, 3), L768[:h, -e:].reshape(-1, 3)])
        hist = kmeans_history(rim, 5)
        if not np.allclose(hist[-1], st["bg_centres"], atol=1e-3):
            hist.append(np.asarray(st["bg_centres"], float))
        m = np.zeros((768, 768), bool)
        m[:e] = True
        m[:h, :e] = True
        m[:h, -e:] = True
        ys, xs = np.nonzero(m)
        pick = rng.choice(len(xs), min(220, len(xs)), replace=False)
        ys, xs = ys[pick], xs[pick]
        bg_lab = L768[ys, xs]
        bg_col = ["#%02X%02X%02X" % tuple(c) for c in rgb768[ys, xs]]
        q = np.c_[xs * side / 768 + x_sq, ys * side / 768 + y_sq]
        bg_pos = (q - self.crop0) * self.f
        # the crop's colours as regions() sees them
        img = np.asarray(st["image"], np.uint8)
        Lc = FL.lab(np.asarray(Image.fromarray(img).filter(ImageFilter.GaussianBlur(2 * st["z"])), float) / 255)
        sure = st["sures"][0] if st["sures"] else st["person"]
        ys, xs = np.nonzero(sure)
        # only those seen in the panel (the base view)
        v = self.base
        sp_ = (np.c_[xs, ys] - v[:2]) * np.exp(v[2]) + v[3:5]
        b_ = self.BOX
        ok = (sp_[:, 0] > b_[0] + 4) & (sp_[:, 0] < b_[2] - 4) & (sp_[:, 1] > b_[1] + 4) & (sp_[:, 1] < b_[3] - 4)
        ys, xs = ys[ok], xs[ok]
        # the person's parts (as their model is sampled: stratified, each part at least 8 %), top to bottom, each
        # with a tint
        all_fg = Lc[sure]
        parts = st.get("person_parts")
        pc = np.asarray(parts[0] if parts else FL.kmeans(all_fg, FL.PARTS), float)
        part_of = lambda lab: np.argmin(((lab[:, None] - pc[None]) ** 2).sum(-1), 1)
        lbl = part_of(Lc[ys, xs])
        order = sorted(range(len(pc)), key=lambda j: ys[lbl == j].mean() if np.any(lbl == j) else S)
        rank = np.empty(len(pc), int)
        rank[order] = np.arange(len(pc))
        F = self.F
        tints = [F.NN, F.CN, F.LINE, F.FRAME, F.ARROW, F.MUTED, F.TEXT]
        picks = []
        for j in order:
            idx = np.nonzero(lbl == j)[0]
            if not len(idx):
                continue
            want = int(max(0.08 * 240, round(240 * len(idx) / len(lbl))))
            picks.append(rng.choice(idx, min(want, len(idx)), replace=False))
        pick = np.concatenate(picks) if picks else np.zeros(0, int)
        ys, xs = ys[pick], xs[pick]
        fg_lab = Lc[ys, xs]
        fg_col = ["#%02X%02X%02X" % tuple(c) for c in img[ys, xs]]
        fg_ring = [tints[rank[j] % len(tints)] for j in lbl[pick]]
        fg_pos = np.c_[xs, ys].astype(float)
        fg_cent = np.asarray(st["person_centres"][0] if st["person_centres"] else FL.kmeans(fg_lab, 8), float)
        bg_cent = np.asarray(st["bg_centres"], float)
        # the two axes that part the clouds best (Fisher's ratio per axis)
        fis = (bg_lab.mean(0) - fg_lab.mean(0)) ** 2 / (bg_lab.var(0) + fg_lab.var(0) + 1e-6)
        ax = [1 if fis[1] >= fis[2] else 2, 0]      # the better chroma axis across, lightness up
        third = [k for k in range(3) if k not in ax][0]
        names = ["L^*", "a^*", "b^*"]
        pts = np.vstack([bg_lab[:, ax], fg_lab[:, ax], bg_cent[:, ax], fg_cent[:, ax]])
        lo, hi = pts.min(0), pts.max(0)
        span = (hi - lo) * 1.12 + 8
        x0, y0, w, h = 66, 252, 300, 188
        sc = min(w / span[0], h / span[1])
        mid = (lo + hi) / 2
        to_plot = lambda v: np.c_[x0 + w / 2 + (np.atleast_2d(v)[:, 0] - mid[0]) * sc,
                                  y0 + h / 2 - (np.atleast_2d(v)[:, 1] - mid[1]) * sc]
        # the probe's path in the S frame: from the background to the focus, then down to the person's middle
        person = np.asarray(st["person"], bool)
        inside = np.asarray(st["inside"], bool)
        fy = int(np.clip(self.focus[1], 0, S - 1))
        row = np.nonzero(inside[fy] & ~person[fy])[0]
        start = np.array([row[len(row) // 6] if len(row) else 0.06 * S, fy], float)
        ys, xs = np.nonzero(person[int(0.8 * S):])
        low = np.array([np.median(xs), np.median(ys) + int(0.8 * S)]) if len(xs) else np.array([S / 2, 0.9 * S])
        path = np.array([start, self.focus, low])
        dl = np.r_[0, np.cumsum(np.hypot(*np.diff(path, axis=0).T))]

        def at(u):
            s_ = np.clip(u, 0, 1) * dl[-1]
            p = np.c_[np.interp(s_, dl, path[:, 0]), np.interp(s_, dl, path[:, 1])][0]
            i = np.clip(np.round(p).astype(int), 0, S - 1)
            return p, Lc[i[1], i[0]]
        dist = lambda c, C: float(np.sqrt(((C - c) ** 2).sum(1)).min())
        # the distributions themselves, from every pixel: 2-D densities in the plot and marginal histograms
        gw, gh = int(w * 2), int(h * 2)

        def density(lab):
            P = to_plot(lab[:, ax])
            H2, _, _ = np.histogram2d(P[:, 1], P[:, 0], (gh, gw), ((y0, y0 + h), (x0, x0 + w)))
            g = np.exp(-0.5 * (np.arange(-15, 16) / 5.0) ** 2)
            g /= g.sum()
            H2 = np.apply_along_axis(lambda r: np.convolve(r, g, "same"), 0, H2)
            H2 = np.apply_along_axis(lambda r: np.convolve(r, g, "same"), 1, H2)
            H2 = H2 / max(1e-9, H2.max())
            return np.sqrt(H2)
        all_fg = all_fg[:: max(1, len(all_fg) // 60000)]

        def marginals(lab):
            P = to_plot(lab[:, ax])
            return [np.histogram(P[:, 0], 40, (x0, x0 + w))[0], np.histogram(P[:, 1], 30, (y0, y0 + h))[0]]

        def ellipses(lab, cents, cols=None):
            out = []
            lbl = np.argmin(((lab[:, None] - cents[None]) ** 2).sum(-1), 1)
            for j, c in enumerate(cents):
                sel = lab[lbl == j][:, ax]
                if len(sel) < 4:
                    continue
                cov = np.cov(sel.T)
                vals, vecs = np.linalg.eigh(cov)
                out.append((sel.mean(0) if cols else c[ax], np.sqrt(np.maximum(vals, 1e-6)), vecs,
                            cols[j] if cols else None))
            return out
        return {"bg_lab": bg_lab, "bg_col": bg_col, "bg_pos": bg_pos, "fg_lab": fg_lab, "fg_col": fg_col,
                "fg_pos": fg_pos, "fg_ring": fg_ring, "n_parts": len(pc),
                "hist": hist, "bg_cent": bg_cent, "fg_cent": fg_cent, "ax": ax,
                "third": names[third], "third_i": third, "names": [names[k] for k in ax], "rect": (x0, y0, w, h),
                "sc": sc, "mid": mid, "to_plot": to_plot, "at": at,
                "probe_db": lambda u: dist(at(u)[1], bg_cent), "probe_df": lambda u: dist(at(u)[1], fg_cent),
                "ell_b": ellipses(rim, bg_cent),
                "ell_p": ellipses(all_fg, pc, [tints[rank[j] % len(tints)] for j in range(len(pc))]),
                "dens_b": density(rim), "dens_p": density(all_fg),
                "marg_b": marginals(rim), "marg_p": marginals(all_fg)}

    def draw_colour_space(self, cs, V, PROBE):
        F = self.F
        A = float(V["all"]())
        if A < 0.004:
            return
        x0, y0, w, h = cs["rect"]
        tp, sc, ax = cs["to_plot"], cs["sc"], cs["ax"]
        op = lambda v: 100 * A * float(np.clip(v, 0, 1))
        ease = sx.ease("smooth")
        # the densities of the two clouds, and the score field in a slice at the probe's third coordinate
        bgc = rgb(F.BG)
        img = None
        db_, dp_ = float(V["hist_b"]()), float(V["hist_p"]())
        if db_ > 0.004 or dp_ > 0.004:
            img = np.zeros(cs["dens_b"].shape + (3,)) + bgc
            img += (rgb(F.EV) - bgc) * cs["dens_b"][..., None] * 0.75 * db_
            img += (rgb(F.LINE) - bgc) * cs["dens_p"][..., None] * 0.75 * dp_
        if V["field"]() > 0.004:
            gw, gh = int(w * 2), int(h * 2)
            gx = (np.arange(gw) + 0.5) / 2 + x0
            gy = (np.arange(gh) + 0.5) / 2 + y0
            X, Y = np.meshgrid((gx - x0 - w / 2) / sc + cs["mid"][0], -(gy - y0 - h / 2) / sc + cs["mid"][1])
            lab = np.zeros(X.shape + (3,))
            lab[..., ax[0]], lab[..., ax[1]] = X, Y
            lab[..., cs["third_i"]] = cs["at"](PROBE())[1][cs["third_i"]]
            d = lambda C: np.sqrt(((lab[..., None, :] - C) ** 2).sum(-1)).min(-1)
            s = d(cs["bg_cent"]) - d(cs["fg_cent"])
            fld = sx.cmap(s, -25, 25, self.DIV).astype(float)
            fld[np.abs(s) < 0.9] = rgb(F.TEXT)
            k = 0.5 * float(V["field"]())
            base = img if img is not None else np.zeros(fld.shape) + bgc
            img = base * (1 - k) + fld * k
        if img is not None:
            self.place(np.clip(bgc + (img - bgc) * A + 0.5, 0, 255).astype(np.uint8), x0, y0, w, h)
        # axes
        if V["fly_b"]() > 0.001 or V["pop_b"]() > 0.999:
            a_op = op(V["fly_b"]() * 3)
            sx.poly([[x0, y0], [x0, y0 + h], [x0 + w, y0 + h]], stroke=F.MUTED, width=0.8, fill=None, opacity=a_op)
            sx.tex(rf"${cs['names'][0]}$", x0 + w + 6, y0 + h + 4, 14, F.TEXT)
            sx.tex(rf"${cs['names'][1]}$", x0 - 4, y0 - 6, 14, F.TEXT, "right")
        # marginal histograms
        for key, marg, col in (("hist_b", cs["marg_b"], F.EV), ("hist_p", cs["marg_p"], F.LINE)):
            g = float(V[key]())
            if g < 0.004:
                continue
            for dim in (0, 1):
                lo_, hi_ = (x0, x0 + w) if dim == 0 else (y0, y0 + h)
                cnt = marg[dim]
                edges = np.linspace(lo_, hi_, len(cnt) + 1)
                hmax = 26 * ease(g)
                for c_, a_, b_ in zip(cnt / max(1, cnt.max()), edges[:-1], edges[1:]):
                    if c_ <= 0:
                        continue
                    if dim == 0:
                        sx.rect(a_, y0 - 4 - hmax * c_, b_ - a_ - 0.6, hmax * c_, fill=col, stroke=None,
                                opacity=op(g) * 0.45)
                    else:
                        sx.rect(x0 + w + 4, a_, hmax * c_, b_ - a_ - 0.6, fill=col, stroke=None, opacity=op(g) * 0.45)
        # ellipses: 1 and 2 sigma
        th = np.linspace(0, 2 * np.pi, 72)
        for key, ells, col in (("ell_b", cs["ell_b"], F.EV), ("ell_p", cs["ell_p"], F.LINE)):
            g = float(V[key]())
            if g < 0.004:
                continue
            for c, sd, vecs, tint in ells:
                for kk, dash in ((1, None), (2, [3, 3])):
                    pts = c + (np.c_[np.cos(th) * sd[0] * kk, np.sin(th) * sd[1] * kk] @ vecs.T)
                    sx.poly(tp(pts), closed=True, stroke=tint or col, width=1.1 if tint else 0.9, fill=None,
                            opacity=op(g) * 0.8, **({"dash": dash} if dash else {}))
        # the balls d_b <= r around the background's centres
        r = float(V["rad"]())
        if r > 0.05:
            for c in tp(cs["bg_cent"][:, ax]):
                sx.circle(c[0], c[1], r * sc, fill=F.CN, stroke=None, opacity=op(1) * 0.07)
                sx.circle(c[0], c[1], r * sc, fill=None, stroke=F.CN, width=0.9, dash=[4, 3], opacity=op(1) * 0.8)
        # the samples: on the photo, then flying into the plot
        for pk, fk, lab, cols, pos, ring in (("pop_b", "fly_b", cs["bg_lab"], cs["bg_col"], cs["bg_pos"],
                                              [F.EV] * len(cs["bg_lab"])),
                                             ("pop_p", "fly_p", cs["fg_lab"], cs["fg_col"], cs["fg_pos"],
                                              cs["fg_ring"])):
            pop, fly = float(V[pk]()), float(V[fk]())
            if pop < 0.004:
                continue
            n = len(lab)
            a = self.to_screen(pos)
            b = tp(lab[:, ax])
            shown = int(round(pop * n))
            for i in range(shown):
                u = ease(float(np.clip((fly - 0.5 * i / n) / 0.5, 0, 1)))
                p = a[i] * (1 - u) + b[i] * u
                rr = 2.6 if u < 1 else 2.2
                sx.circle(p[0], p[1], rr, fill=cols[i], stroke=ring[i], width=0.6 if ring[i] == F.EV else 1.1,
                          opacity=op(1))
        # the centres
        hist = cs["hist"]
        k = float(V["step"]())
        i = int(min(len(hist) - 2, np.floor(k))) if len(hist) > 1 else 0
        u = k - i if len(hist) > 1 else 0
        cb = hist[i] * (1 - u) + hist[min(i + 1, len(hist) - 1)] * u
        g = float(V["cent_b"]())
        if g > 0.004:
            for c, pc in zip(tp(cb[:, ax]), cb):
                sx.circle(c[0], c[1], 5.5, fill=lab_to_rgb(pc), stroke=F.TEXT, width=1.4, opacity=op(g))
        g = float(V["cent_p"]())
        if g > 0.004:
            for c, pc in zip(tp(cs["fg_cent"][:, ax]), cs["fg_cent"]):
                d = 6.0
                sx.poly([[c[0], c[1] - d], [c[0] + d, c[1]], [c[0], c[1] + d], [c[0] - d, c[1]]], closed=True,
                        fill=lab_to_rgb(pc), stroke=F.LINE, width=1.4, opacity=op(g))
        # the probe pixel: on the photo and in the plot, with its nearest centres
        g = float(V["probe_a"]())
        if g > 0.004:
            p, c = cs["at"](PROBE())
            ps = self.to_screen(p)
            q = tp(c[ax])[0]
            jb = cs["bg_cent"][np.argmin(((cs["bg_cent"] - c) ** 2).sum(1))]
            sx.poly([q, tp(jb[ax])[0]], stroke=F.CN, width=1.2, fill=None, opacity=op(g))
            if float(V["cent_p"]()) > 0.5:
                jf = cs["fg_cent"][np.argmin(((cs["fg_cent"] - c) ** 2).sum(1))]
                sx.poly([q, tp(jf[ax])[0]], stroke=F.LINE, width=1.2, fill=None, opacity=op(g))
            for pt in (ps, q):
                sx.circle(pt[0], pt[1], 6.5, fill=lab_to_rgb(c), stroke=F.TEXT, width=1.6, opacity=op(g))
            sx.poly([ps + [-11, 0], ps + [-7.5, 0]], stroke=F.TEXT, width=1.2, fill=None, opacity=op(g))
            sx.poly([ps + [7.5, 0], ps + [11, 0]], stroke=F.TEXT, width=1.2, fill=None, opacity=op(g))

    # ================================================================ the chapters
    def build(self):
        self.build_stages()
        F, st, ws = self.F, self.st, self.ws
        S, BG, TEXT, MUTED, LINE, CN, EV, NN, FRAME = (self.S, F.BG, F.TEXT, F.MUTED, F.LINE, F.CN, F.EV, F.NN,
                                                      F.FRAME)
        self.add(F.background, self.draw_raster)
        R = [100, 140, 180, 220, 260]           # rows of the left column (baselines)

        # ---------------------------------------------------------------- the photo
        self.chapter(0, "photo")
        full = self.fit(self.photo_box, (880, 430), np.array([480.0, 252.0]))
        self.VIEW._now = full
        self.VIEW.initial = full
        self.CLIP.initial = np.array([0, 0, self.W, self.H], float)
        self.raster(self.photo_stage)
        cap = self.tex(r"$\textrm{From a photo to one closed curve}$", 480, 512, 22, anchor="center")
        self.play(self.FADE.to(1), duration=1.4)
        self.play(sx.Write(cap), duration=1.4)
        self.wait(1.2)
        whole = self.fit(self.photo_box)
        if self.hint_box is not None:           # a hint: first, the part of the photo to look in
            hb = self.hint_box
            box_line = self.line(np.array([[hb[0], hb[1]], [hb[2], hb[1]], [hb[2], hb[3]], [hb[0], hb[3]]]), FRAME,
                                 2.0, closed=True)
            cap2 = self.tex(r"$\textrm{a hint: the part of the photo to look in}$", 480, 512, 18, anchor="center",
                            color=MUTED)
            self.play(sx.FadeOut(cap, shift=(0, 8)), sx.Write(box_line), sx.FadeIn(cap2, shift=(0, 8)),
                      duration=1.6)
            self.wait(1.0)
            whole = self.fit(self.look_box)
            self.play(sx.FadeOut(cap2, shift=(0, 8)), sx.FadeOut(box_line), duration=0.6)   # (a fade is still)
            self.play(self.VIEW.to(whole), self.CLIP.to(np.array(self.BOX, float)), duration=1.8)
        else:
            self.play(sx.FadeOut(cap, shift=(0, 8)), self.VIEW.to(whole), self.CLIP.to(np.array(self.BOX, float)),
                      duration=1.8)
        self.end_chapter()

        # ---------------------------------------------------------------- 1 · crop and upscale
        self.chapter(1, "Crop & upscale")
        T = self.title(1, r"Crop \& upscale")
        crop = self.line(np.array([[0, 0], [S, 0], [S, S], [0, S]]), FRAME, 1.6, closed=True)
        cw = int(round(st["crop"][2] - st["crop"][0]))
        l1 = self.math(r"$\hat I(x) = \sum_i I_i\, L(x - i)$", R[0], 21, {"L": LINE, "I_i": CN})
        l1b = self.math(r"$\hat I(x, y) = \sum_{i, j} I_{ij}\, L(x - i)\, L(y - j)$", R[0], 21,
                        {"L": LINE, "I_{ij}": CN})
        lks = [self.math(s, R[1], 19, {"L(x)": LINE}) for s in (
            r"$L(x) = [\, |x| < \tfrac12 \,]$",
            r"$L(x) = \max(0,\, 1 - |x|)$",
            r"$L(x) = \tfrac32 |x|^3 - \tfrac52 |x|^2 + 1, \ |x| \le 1;\ \ldots$",
            r"$L(x) = \operatorname{sinc}(x)\, \operatorname{sinc}(x / 3), \quad |x| < 3$")]
        names = [r"nearest neighbour", r"bilinear", r"bicubic", r"Lanczos-3"]
        l3 = self.note(rf"$\textrm{{the square around the person: }} "
                       rf"{cw} \times {cw} \to {S} \times {S}\ \textrm{{px}}$",
                       478)
        lsel = self.note(r"$\textrm{Lanczos-3 is the one used}$", 498, color=LINE)
        KER = sx.Value(0.0)
        PK = sx.Plot(52, 336, 340, 86, (-3.4, 3.4), (-0.3, 1.15))
        PS = sx.Plot(52, 186, 340, 96, (-6.6, 6.6), (-0.15, 1.15))
        xs = np.linspace(-3.4, 3.4, 1361)

        def kernel_at(x, k):
            x = np.abs(np.asarray(x, float))
            if k == 0:
                return (x < 0.5).astype(float)
            if k == 1:
                return np.clip(1 - x, 0, None)
            if k == 2:
                a = -0.5
                return np.where(x <= 1, (a + 2) * x ** 3 - (a + 3) * x ** 2 + 1,
                                np.where(x < 2, a * x ** 3 - 5 * a * x ** 2 + 8 * a * x - 4 * a, 0.0))
            return np.where(x < 3, np.sinc(x) * np.sinc(x / 3), 0.0)

        def kernel_mix(x):
            k = float(KER())
            i = int(np.clip(np.floor(k), 0, 2))
            u = sx.ease("smooth")(min(1.0, max(0.0, k - i)))
            return kernel_at(x, i) * (1 - u) + kernel_at(x, i + 1) * u
        # a row of the photo through the focus (across a lens' rim when there are glasses)
        grey = np.asarray(Image.fromarray(self.photo).convert("L"), float) / 255
        py = int(round(self.focus[1] / self.f + self.crop0[1]))
        px0 = int(round((self.focus[0] - self.focus_r) / self.f + self.crop0[0]))
        py = int(np.clip(py, 0, grey.shape[0] - 1))
        idx = np.clip(np.arange(px0 - 9, px0 + 11), 0, grey.shape[1] - 1)
        sig = grey[py, idx]
        si = np.arange(-9, 11)
        shown = (si >= -6) & (si <= 6)

        def kernel_axes():
            sx.poly([[PK.X(-3.4), PK.Y(0)], [PK.X(3.4), PK.Y(0)]], stroke=MUTED, width=0.7, fill=None)
            for v in (-3, -2, -1, 0, 1, 2, 3):
                x, y = PK.X(v), PK.Y(0)
                sx.poly([[x, y], [x, y + 4]], stroke=MUTED, width=0.7, fill=None)
                sx.tex(f"${v}$", x, y + 17, 11, MUTED, "center")
            sx.tex(r"$L(x)$", PK.X(-3.3), PK.Y(1.0), 13, LINE)
        kernel = lambda: sx.poly(PK.P(xs, kernel_mix(xs)), stroke=LINE, width=1.6, fill=None)

        def signal_axes():
            sx.poly([[PS.X(-6.6), PS.Y(0)], [PS.X(6.6), PS.Y(0)]], stroke=MUTED, width=0.7, fill=None)
            sx.tex(r"$I_i$", PS.X(-6.5), PS.Y(1.02), 13, CN)
            sx.tex(r"$\textrm{one row of photo pixels}$", PS.X(6.6), PS.Y(1.02), 11, MUTED, "right")
            for i, v in zip(si[shown], sig[shown]):
                sx.poly([[PS.X(i), PS.Y(0)], [PS.X(i), PS.Y(v)]], stroke=CN, width=0.9, fill=None, opacity=70)
            sx.dots(PS.P(si[shown], sig[shown]), 2.6, CN)
        xr = np.linspace(-6.4, 6.4, 900)

        def recon():
            r = (sig[None, :] * kernel_mix(xr[:, None] - si[None, :])).sum(1)
            sx.poly(PS.P(xr, np.clip(r, -0.15, 1.15)), stroke=LINE, width=1.5, fill=None)
        # the row on the photo: its pixels as dots
        row_pts = np.c_[(idx[3:16] - self.crop0[0]) * self.f, np.full(13, (py - self.crop0[1]) * self.f)]

        def row_marks():
            p = self.to_screen(row_pts)
            sx.poly([p[0], p[-1]], stroke=CN, width=0.9, fill=None, dash=[3, 3])
            sx.dots(p, 2.4, CN)
        # the crop upscaled with each kernel (the 2-D effect)
        sqi, (x_sq, y_sq), _ = FL.square(Image.fromarray(self.photo), st.get("hint"))
        side = sqi.width
        sqa = np.asarray(sqi)
        b = [int(st["crop"][0]) - x_sq, int(st["crop"][1]) - y_sq, int(st["crop"][2]) - x_sq, int(st["crop"][3]) - y_sq]
        pad = max(0, -b[0], -b[1], b[2] - side, b[3] - side)
        padded = Image.fromarray(np.pad(sqa, ((pad, pad), (pad, pad), (0, 0)), mode="edge"))
        cropped = padded.crop([c + pad for c in b])
        ups = [Stage(np.asarray(cropped.resize((S, S), m)), nearest=True) for m in (Image.BILINEAR, Image.BICUBIC)]
        kstages = [self.photo_px, ups[0], ups[1], self.image_px]

        def tag(k, right=False):
            txt = rf"$\textrm{{{names[k]}}}$"
            def draw():
                w = sx.texw(txt, 13)
                x = self.BOX[2] - 13 - w if right else self.BOX[0] + 3
                sx.rect(x, self.BOX[1] + 5, w + 10, 21, fill=BG, stroke=None, opacity=80)
                sx.tex(txt, x + 5, self.BOX[1] + 20, 13, TEXT)
            return draw
        self.play(sx.FadeIn(T, shift=(0, 6)), sx.Write(crop), sx.FadeIn(l3, shift=(0, 6)), duration=1.4)
        sq = self.fit(np.array([0, 0, S, S], float))
        self.play(self.VIEW.to(sq), duration=1.4)
        self.remove(crop)
        zf = self.zoom_on(self.focus, 1.05 * self.focus_r)
        self.raster(self.photo_px)
        self.play(self.VIEW.to(zf), sx.Write(l1), duration=1.8)
        prev_tag = tag(0)
        self.play(sx.FadeIn(signal_axes, lag=0.15), sx.FadeIn(row_marks), sx.FadeIn(prev_tag), duration=1.4)
        self.play(sx.Write(lks[0]), sx.FadeIn(kernel_axes), sx.Write(kernel), duration=1.4)
        self.play(sx.Write(recon), duration=1.2)
        self.add(kernel, recon)
        self.wait(0.6)
        for k in (1, 2, 3):
            right = tag(k, True)
            self.raster(kstages[k], 2.0, "wipe", (sx.FadeOut(lks[k - 1], shift=(0, -10)),
                                                  sx.FadeIn(lks[k], shift=(0, 10)), KER.to(float(k)),
                                                  sx.FadeIn(right)), ease="in_out")
            new = tag(k)
            self.play(sx.FadeOut(prev_tag), sx.FadeOut(right), sx.FadeIn(new), duration=0.5)
            prev_tag = new
            self.wait(0.6)
        self.play(sx.FadeIn(lsel, shift=(0, 6)), sx.Transform(l1, l1b), duration=1.4)
        self.raster(self.image, 1.6, "mix", (self.VIEW.to(self.base), sx.FadeOut(prev_tag), sx.FadeOut(row_marks)))
        gone1 = [l1b, lks[3], l3, lsel, kernel_axes, kernel, recon, signal_axes]
        self.end_chapter()

        # ---------------------------------------------------------------- colour space, for 2 and 3
        cs = self.colour_space_data()
        CSV = {k: sx.Value(0.0) for k in ("pop_b", "fly_b", "hist_b", "step", "cent_b", "ell_b", "rad", "probe_a",
                                          "pop_p", "fly_p", "hist_p", "cent_p", "ell_p", "field", "all")}
        PROBE = sx.Value(0.0)
        CSV["all"].initial = 1.0
        self.add(lambda: self.draw_colour_space(cs, CSV, PROBE))

        # ---------------------------------------------------------------- 2 · background model
        self.chapter(2, "Background model")
        T2 = self.title(2, "Background model")
        rims = [np.array([(b[0] - self.crop0[0]) * self.f, (b[1] - self.crop0[1]) * self.f,
                          (b[2] - self.crop0[0]) * self.f, (b[3] - self.crop0[1]) * self.f]) for b in st["rim_boxes"]]

        PULSE = sx.Value(0.0)

        def rim_draw():
            for bb in rims:
                p0, p1 = self.to_screen(bb[:2]), self.to_screen(bb[2:])
                sx.rect(p0[0], p0[1], p1[0] - p0[0], p1[1] - p0[1], fill=EV, stroke=None,
                        opacity=45 * (0.6 + 0.4 * PULSE()))
                sx.rect(p0[0], p0[1], p1[0] - p0[0], p1[1] - p0[1], fill=None, stroke=TEXT, width=1.6 + PULSE())
        m1 = self.math(r"$\mu_1, \dots, \mu_5 = \textrm{k-means}\,\{\, c(p) : p \in R \,\}$", R[0], 20,
                       {r"\mu_1": EV, r"\mu_5": EV, "R": EV})
        m2 = self.math(r"$d_b(p) = \min_j\, \| c(p) - \mu_j \|$", R[1] + 10, 20, {r"\mu_j": EV, "d_b(p)": CN})
        m3 = self.note(r"$c(p)\textrm{: the colour of pixel } p \textrm{ in CIE Lab;}"
                       r"\ R\textrm{: top edge, upper sides}$",
                       R[0] + 22)
        m4 = self.note(r"$\textrm{ellipses: } 1\sigma,\ 2\sigma \textrm{ of each cluster; dashed: } d_b = 12$", 468)
        step_c = self.counter(CSV["step"], 270, R[1] + 10, 14, prefix=r"$\textrm{k-means step } $", color=MUTED)
        db_read = lambda: sx.decimal(cs["probe_db"](PROBE()), 30, R[2] + 14, 16, digits=1, color=CN,
                                     prefix=r"$d_b(p) = $")
        bar = self.colourbar(52, 492, 280, 9, 0, 40, self.SEQ, r"$d_b$", [(0, "$0$"), (20, "$20$"), (40, "$40$")])
        self.play(sx.Transform(T, T2), *[sx.FadeOut(g) for g in gone1], duration=1.0)
        self.raster(self.photo_stage, 1.4, "mix", (self.VIEW.to(self.fit(self.look_box)),))
        self.play(sx.FadeIn(rim_draw), sx.Write(m1), sx.FadeIn(m3, shift=(0, 6)), duration=1.4)
        self.add(rim_draw)
        for _ in range(2):                    # the strips pulse: this is where the background is sampled
            self.play(PULSE.to(1.0), duration=0.35)
            self.play(PULSE.to(0.0), duration=0.35)
        if self.hint_poly is not None:        # a hint: outside its polygon is background
            lb, poly = self.look_box, self.hint_poly

            def hint_draw():
                b0, b1 = self.to_screen(lb[:2]), self.to_screen(lb[2:])
                x0, y0 = max(b0[0], self.BOX[0]), max(b0[1], self.BOX[1])
                x1, y1 = min(b1[0], self.BOX[2]), min(b1[1], self.BOX[3])
                q = self.to_screen(poly)
                q = np.c_[np.clip(q[:, 0], x0, x1), np.clip(q[:, 1], y0, y1)]
                area = np.sum(q[:-1, 0] * q[1:, 1] - q[1:, 0] * q[:-1, 1]) + q[-1, 0] * q[0, 1] - q[0, 0] * q[-1, 1]
                q = q if area < 0 else q[::-1]         # wound against the rectangle: a hole in it
                sx.multi([np.array([[x0, y0], [x1, y0], [x1, y1], [x0, y1]]), q], closed=True, fill=CN,
                         stroke=None, opacity=38)
                sx.poly(q, closed=True, stroke=TEXT, width=1.6, fill=None, dash=[5, 4])
            hn2 = self.note(r"$\textrm{a hint: outside the dashed line is background, inside leans to the person}$",
                            R[2] + 14, color=CN)
            self.play(sx.FadeIn(hint_draw), sx.FadeIn(hn2, shift=(0, 6)), duration=1.2)
            self.wait(1.6)
            self.play(sx.FadeOut(hint_draw), sx.FadeOut(hn2), duration=0.8)
        self.play(CSV["pop_b"].to(1.0), duration=1.4, ease="linear")
        self.play(CSV["fly_b"].to(1.0), sx.FadeOut(rim_draw), duration=2.6, ease="linear")
        hd = self.note(r"$\textrm{the distribution of all strip colours: density and marginals}$", 468)
        self.play(CSV["hist_b"].to(1.0), sx.FadeIn(hd, shift=(0, 6)), duration=1.2)
        self.play(CSV["cent_b"].to(1.0), sx.FadeIn(step_c), duration=0.6)
        self.play(CSV["step"].to(float(len(cs["hist"]) - 1), ease="linear"), duration=2.4)
        self.play(CSV["ell_b"].to(1.0), sx.FadeOut(step_c), duration=1.0)
        self.play(sx.Write(m2), CSV["rad"].to(12.0), sx.CrossFade(hd, m4), duration=1.4)
        self.play(CSV["probe_a"].to(1.0), sx.FadeIn(db_read), duration=0.5)
        self.play(PROBE.to(1.0), duration=4.2, ease="in_out")
        self.raster(self.dbg, 1.8, "mix", (self.VIEW.to(self.base), sx.FadeIn(bar, shift=(0, 6)), sx.FadeOut(m4),
                                           CSV["probe_a"].to(0.0), sx.FadeOut(db_read)))
        self.end_chapter()

        # ---------------------------------------------------------------- 3 · person score
        self.chapter(3, "Person score")
        T3 = self.title(3, "Person score")
        db = st["d_bg"]
        th_cache = {}
        RAD = CSV["rad"]

        def thresh_stage():
            tau = round(float(RAD()), 1)
            if tau not in th_cache:
                a = colour_map(db, 0, 40, self.SEQ)
                a[edge(db > tau, 3)] = rgb(TEXT).astype(np.uint8)
                th_cache.clear()
                th_cache[tau] = Stage(a)
            return th_cache[tau]
        thresh = Stage(None, live=thresh_stage)
        f0 = self.math(r"$F = \{\, p : d_b(p) > \tau \,\}$", R[0], 20, {"F": LINE, "d_b(p)": CN, r"\tau": NN})
        f0b = self.math(r"$F = \{\, p : d_b(p) > 12 \,\}$", R[0], 20, {"F": LINE, "d_b(p)": CN, "12": NN})
        tau_c = self.counter(RAD, 270, R[0], 16, prefix=r"$\tau = $", digits=1, color=NN)
        nu = self.math(r"$\nu_1, \dots, \nu_8 = \textrm{k-means}\,\{\, c(p) : p \in F^{\circ} \,\}$", R[1] - 4, 19,
                       {r"\nu_1": LINE, r"\nu_8": LINE, r"F^{\circ}": LINE})
        sp = self.math(r"$s(p) = d_b(p) - \min_j\, \| c(p) - \nu_j \|$", R[2] - 6, 19,
                       {"s(p)": TEXT, "d_b(p)": CN, r"\nu_j": LINE})
        fs = self.math(r"$F = \{\, p : s(p) > 0 \,\}$", R[0], 20, {"F": LINE})
        sure_note = self.note(rf"$F^{{\circ}}\textrm{{: the surest pixels, in {cs['n_parts']} tinted parts, each}}"
                              r"\ge 8\,\%\textrm{ of the sample}$", 468)
        field_note = self.note(rf"$\textrm{{shaded: }} s \textrm{{ at the probe's }} {cs['third']}"
                               r"\textrm{; white: } s = 0$",
                               468)
        ROUND = sx.Value(0.0)
        round_c = self.counter(ROUND, 300, R[0], 15, prefix=r"$\textrm{round } $", suffix=r"$\,/\,3$", color=MUTED)

        def s_read():
            db_, df_ = cs["probe_db"](PROBE()), cs["probe_df"](PROBE())
            y = R[3] - 10
            x = 30 + sx.decimal(db_, 30, y, 15, digits=1, color=CN, prefix=r"$d_b = $") + 14
            x += sx.decimal(df_, x, y, 15, digits=1, color=LINE, prefix=r"$d_f = $") + 14
            sx.decimal(db_ - df_, x, y, 15, digits=1, color=TEXT, prefix=r"$s = $", sign=True)
        bar2 = self.colourbar(52, 492, 280, 9, -25, 25, self.DIV, r"$s(p)$",
                              [(-25, "$-25$"), (0, "$0$"), (25, "$25$")])
        self.play(sx.Transform(T2, T3), sx.FadeOut(m1), sx.FadeOut(m2), sx.FadeOut(m3), duration=1.0)
        self.raster(thresh)
        self.play(sx.Write(f0), sx.FadeIn(tau_c), RAD.to(0.0), duration=1.0)
        self.play(RAD.to(12.0), duration=2.6, ease="in_out")
        self.play(sx.Transform(f0, f0b), sx.FadeOut(tau_c), duration=0.8)
        sures = st["sures"]
        n_rounds = len(sures)
        sure_e = [edge(m, 4) for m in sures]

        def sure_stage(i, base):
            a = colour_map(base, *((0, 40, self.SEQ) if base is db else (-25, 25, self.DIV)))
            a[sure_e[i]] = rgb(TEXT).astype(np.uint8)
            return Stage(a)
        if n_rounds:
            self.raster(sure_stage(0, db), 0.8, "mix", (sx.FadeIn(sure_note, shift=(0, 6)),))
        self.play(CSV["pop_p"].to(1.0), duration=1.2, ease="linear")
        self.play(CSV["fly_p"].to(1.0), sx.Write(nu), duration=2.4, ease="linear")
        self.play(CSV["hist_p"].to(1.0), CSV["cent_p"].to(1.0), duration=0.8)
        self.play(CSV["ell_p"].to(1.0), duration=0.8)
        self.raster(self.scores[1] if len(self.scores) > 1 else self.scores[0], 1.4, "mix",
                    (sx.Write(sp), sx.CrossFade(bar, bar2), CSV["field"].to(1.0), CSV["rad"].to(0.0),
                     sx.CrossFade(sure_note, field_note)))
        self.play(CSV["probe_a"].to(1.0), sx.FadeIn(s_read), duration=0.5)
        self.play(PROBE.to(0.0), duration=4.4, ease="in_out")
        self.play(sx.Transform(f0b, fs), sx.FadeIn(round_c), CSV["probe_a"].to(0.0), sx.FadeOut(s_read), duration=1.0)
        for i in range(n_rounds):
            self.raster(sure_stage(i, st["scores"][i + 1]), 0.9, "mix", (ROUND.to(i + 1, ease="linear"),))
            self.wait(0.2)
        hn = None
        if "hull" in st:
            hull = self.line(st["hull"], NN, 1.4, closed=True, dash=[5, 4])
            hn = self.note(r"$+8 \textrm{ inside the hull of } F^{\circ}$", R[3] + 10, color=NN)
            self.play(sx.Write(hull), sx.FadeIn(hn, shift=(0, 6)), duration=1.2)
            self.raster(self.score, 1.0)
            self.play(sx.FadeOut(hull), duration=0.6)
        else:
            self.raster(self.score, 1.0)
        gone3 = [fs, nu, sp, field_note, round_c] + ([hn] if hn else [])
        self.end_chapter()

        # ---------------------------------------------------------------- 4 · edge-aware smoothing
        self.chapter(4, "Edge-aware smoothing")
        T4 = self.title(4, "Edge-aware smoothing")
        dd = self.math(r"$s_p \leftarrow \dfrac{\alpha\, u_p + \sum_{q \sim p} w_{pq}\, s_q}"
                       r"{\alpha + \sum_{q \sim p} w_{pq}}$",
                       R[0] + 12, 21, {r"w_{pq}": EV, r"\alpha": NN})
        ww = self.math(r"$w_{pq} = e^{-\| c_p - c_q \|^2 / \sigma^2}$", R[2] + 6, 21, {r"w_{pq}": EV})
        pn = self.note(r"$u\textrm{: the score;}\ q \sim p\textrm{: the 4 neighbours;}\ \alpha = 0.04,\ \sigma = 3$",
                       R[3])
        en = self.note(r"$\textrm{alike colours share their score; an edge keeps the sides apart}$", R[3] + 22)
        IT = sx.Value(0.0)
        it_c = self.counter(IT, 30, R[4] + 22, 17, prefix=r"$\textrm{steps: } $", color=TEXT)
        zero = self.segs(segments_of(self.zero), TEXT, 0.9, 85)
        bar4 = self.colourbar(52, 400, 300, 12, -12, 12, self.DIV, r"$s(p)$",
                              [(-12, "$-12$"), (0, "$0$"), (12, "$12$")])
        self.play(sx.Transform(T3, T4), *[sx.FadeOut(g) for g in gone3], CSV["all"].to(0.0), duration=1.0)
        self.raster(self.snaps[0], 1.0, "mix", (sx.Write(dd), sx.CrossFade(bar2, bar4)))
        self.play(sx.Write(ww), sx.FadeIn(pn, shift=(0, 6)), sx.FadeIn(it_c), duration=1.3)
        steps = self.snap_steps
        for i in range(1, len(steps)):
            self.raster(self.snaps[i], 0.9, "mix", (IT.to(steps[i], ease="linear"),), ease="linear")
        self.raster(self.smooth, 0.6, "mix", (sx.FadeIn(en, shift=(0, 6)),))
        self.play(sx.Write(zero), duration=1.2)
        zl = self.note(r"$\textrm{white line: } s = 0$", R[4] + 46, color=TEXT)
        self.play(sx.FadeIn(zl), duration=0.6)
        self.wait(0.6)
        self.end_chapter()

        # ---------------------------------------------------------------- 5 · graph cut (or the mask)
        cut = "trimap" in st
        name5 = "Graph cut" if cut else "Mask"
        self.chapter(5, name5)
        T5 = self.title(5, name5)
        out5 = [sx.FadeOut(dd), sx.FadeOut(ww), sx.FadeOut(pn), sx.FadeOut(en), sx.FadeOut(it_c), sx.FadeOut(zl),
                sx.FadeOut(bar4)]
        morph = self.math(r"$M = \textrm{fill}\big(\textrm{close}(\textrm{open}(F))\big)$", R[4] + 6, 20, {"M": LINE})
        if cut:
            e1 = self.math(r"$E(\ell) = \sum_p D_p(\ell_p) + \lambda \sum_{p \sim q} V_{pq}(\ell_p, \ell_q)$", R[0], 20,
                           {r"\ell": LINE, "D_p": CN, "V_{pq}": EV})
            e2 = self.math(r"$D_p(\ell) = -\log P(c_p \mid \textrm{GMM}_\ell)$", R[1] + 4, 19, {"D_p": CN})
            e3 = self.math(r"$V_{pq} = [\ell_p \ne \ell_q]\; e^{-\beta \| c_p - c_q \|^2}$",
                           R[2] + 6, 19, {"V_{pq}": EV})
            e4 = self.note(r"$\textrm{the minimum of } E\textrm{: a minimum cut (OpenCV GrabCut)}$", R[3] + 4)
            c = self.trimap_cols
            leg = self.legend([(c[0], r"$\textrm{background}$"), (c[2], r"$\textrm{probably background}$"),
                               (c[3], r"$\textrm{probably person}$"), (c[1], r"$\textrm{person}$")], 52, 330)
            self.play(sx.FadeOut(zero), sx.Transform(T4, T5), *out5, duration=1.0)
            self.raster(self.trimap, 1.2, "mix", (sx.FadeIn(leg, lag=0.25), sx.Write(e1)))
            self.play(sx.Write(e2), duration=1.2)
            self.play(sx.Write(e3), duration=1.2)
            self.raster(self.cut, 2.0, "wipe", (sx.FadeIn(e4, shift=(0, 6)),), ease="in_out")
            self.raster(self.mask, 1.2, "mix", (sx.FadeOut(leg), sx.Write(morph)))
            gone5 = [e1, e2, e3, e4, morph]
        else:
            self.play(sx.FadeOut(zero), sx.Transform(T4, T5), *out5, duration=1.0)
            self.raster(self.mask, 1.4, "mix", (sx.Write(morph),))
            gone5 = [morph]
        self.wait(0.6)
        self.end_chapter()

        # ---------------------------------------------------------------- 6 · outer silhouette
        self.chapter(6, "Outline")
        T6 = self.title(6, "Outline")
        outline = np.asarray(st["outline"], float)
        hairline = [np.asarray(p, float) for p in st.get("hairline", [])]
        pieces = [np.asarray(p, float) for p in st["pieces"]][:len(st["pieces"]) - len(hairline)]
        oline = self.line(outline, LINE, 2.0, closed=True)
        keep = FL.shrink(np.asarray(st["inside"], bool), 9)
        oq = np.clip(outline.round().astype(int), 0, S - 1)
        on = keep[oq[:, 1], oq[:, 0]]
        osegs = polyline_segments(outline, True)
        edge_segs = osegs[~(on & np.roll(on, -1))]
        kept_line = self.segs(np.concatenate([polyline_segments(p) for p in pieces]) if pieces else np.zeros((0, 2, 2)),
                              LINE, 2.0)
        edge_dim = self.segs(edge_segs, MUTED, 1.4, 70, dash=[4, 3])
        b1 = self.math(r"$B(t) = \sum_{k=0}^{3} \binom{3}{k} (1 - t)^{3-k}\, t^k P_k$", R[0] + 6, 20,
                       {"B(t)": LINE, "P_k": EV})
        b2 = self.math(r"$\min_{P_1, P_2}\, \sum_i \| B(t_i) - x_i \|^2$", R[2] - 2, 20, {"B(t_i)": LINE, "P_1": EV,
                                                                                        "P_2": EV})
        b3 = self.note(r"$\textrm{Image Trace (Silhouettes) on the mask: its boundary } x_i\textrm{, cut at corners,}$",
                       R[3])
        b4 = self.note(r"$\textrm{fitted with cubic B\'ezier curves}$", R[3] + 20)
        b5 = self.note(r"$\textrm{dashed: along the picture's edge, left out}$", R[4] + 20)
        self.play(sx.Transform(T5, T6), *[sx.FadeOut(g) for g in gone5], duration=1.0)
        self.play(sx.Write(oline), sx.Write(b1), duration=2.2)
        self.play(sx.Write(b2), sx.FadeIn(b3, shift=(0, 6)), sx.FadeIn(b4, shift=(0, 6)), duration=1.6)
        self.remove(oline)
        self.add(kept_line, edge_dim)
        self.play(sx.FadeIn(b5), duration=0.8)
        if hairline:                          # the boundary of hair and skin, a contour of its own
            grey = np.asarray(st["image"], float).mean(-1, keepdims=True) * np.ones(3)
            hs = np.clip(grey * 0.45, 0, 255).astype(np.uint8)
            hs[np.asarray(st["hair"], bool)] = rgb(CN).astype(np.uint8)
            hs[np.asarray(st["head_skin"], bool)] = rgb(NN).astype(np.uint8)
            hs_stage = Stage(hs)
            h_line = self.segs(np.concatenate([polyline_segments(p) for p in hairline]), TEXT, 2.2)
            h1 = self.math(r"$\textrm{hair} \mid \textrm{skin}:\ 3 \textrm{ k-means clusters of } (L^*, 3a^*, b^*)$",
                           R[4] + 52, 17, {r"\textrm{hair}": CN, r"\textrm{skin}": NN})
            h2 = self.note(r"$\textrm{skin: the reddest; hair: the darker of the rest; both smoothed as in 4}$",
                           R[4] + 74)
            h3 = self.note(r"$\textrm{their boundary inside the person: the hairline}$", R[4] + 94, color=TEXT)
            self.play(sx.FadeOut(edge_dim), duration=0.6)
            self.raster(hs_stage, 1.2, "mix", (sx.Write(h1),))
            self.play(sx.FadeIn(h2, shift=(0, 6)), duration=0.8)
            self.play(sx.Write(h_line), sx.FadeIn(h3, shift=(0, 6)), duration=1.6)
            self.wait(1.0)
            self.remove(h_line)
            h_kept = self.segs(np.concatenate([polyline_segments(p) for p in hairline]), LINE, 2.0)
            self.add(h_kept)
            gone_h = [sx.FadeOut(h_kept)]
            self.raster(self.image, 1.0, "mix", (self.DIM.to(1.0),))
            gone6 = [h1, h2, h3]
        else:
            self.play(sx.FadeOut(edge_dim), self.DIM.to(1.0), duration=1.2)
            self.raster(self.image, 1.0)
            gone6, gone_h = [], []
        self.end_chapter()

        # ---------------------------------------------------------------- 7 · inner lines
        self.chapter(7, "Inner lines")
        T7 = self.title(7, "Inner lines")
        g1 = self.math(r"$D = G_{\sigma_1} * I - G_{\sigma_2} * I$", R[0], 21, {"D": LINE, "I": TEXT})
        g2 = self.math(r"$G_\sigma(x) = \frac{1}{2\pi\sigma^2}\, e^{-|x|^2 / 2\sigma^2}$", R[1] + 8, 20)
        g3 = self.math(r"$\textrm{line} \iff D(p) < -\tau$", R[2] + 16, 21, {"D(p)": LINE, r"\tau": NN})
        g4 = self.note(r"$(\sigma_1, \sigma_2, \tau) = (1, 3, 5.5) \textrm{ on the face, } (2.5, 6, 9)"
                       r"\textrm{ elsewhere}$",
                       R[3] + 14)
        g5 = self.note(r"$\textrm{traced with Image Trace (Line Art)}$", R[4] + 14)

        def face_key():
            sx.poly([[52, R[4] + 36], [82, R[4] + 36]], stroke=NN, width=1.2, dash=[4, 3], fill=None)
            sx.tex(r"$\textrm{the face: finer lines}$", 90, R[4] + 40, 13, NN)
        face_line = self.segs(segments_of(self.face_edge), NN, 1.0, 80, dash=[4, 3])
        strokes = [np.asarray(p, float) for p in st["strokes"]]
        stroke_segs = np.concatenate([polyline_segments(p) for p in strokes]) if strokes else np.zeros((0, 2, 2))
        traced = self.segs(stroke_segs, EV, 0.7, 95)
        self.play(sx.Transform(T6, T7), sx.FadeOut(b1), sx.FadeOut(b2), sx.FadeOut(b3), sx.FadeOut(b4),
                  sx.FadeOut(b5), *[sx.FadeOut(g) for g in gone6], duration=1.0)
        self.raster(self.grey, 1.0, "mix", (self.DIM.to(0.0), sx.Write(g1)))
        self.raster(self.dog, 1.4, "mix", (sx.Write(g2),))
        self.raster(self.lines, 1.6, "wipe", (sx.Write(g3),), ease="in_out")
        self.play(sx.Write(face_line), sx.FadeIn(g4, shift=(0, 6)), sx.FadeIn(face_key), duration=1.4)
        self.play(sx.Write(traced), sx.FadeIn(g5, shift=(0, 6)), self.DIM.to(0.6), duration=2.0)
        self.wait(0.5)
        self.end_chapter()

        # ---------------------------------------------------------------- 8 · thinning
        self.chapter(8, "Thinning")
        T8 = self.title(8, "Thinning")
        z1 = self.math(r"$\begin{matrix} p_9 & p_2 & p_3 \\ p_8 & p & p_4 \\ p_7 & p_6 & p_5 \end{matrix}$",
                       R[0] + 6, 17)
        z2 = self.math(r"$2 \le B(p) \le 6, \quad A(p) = 1$", R[0] + 8, 20, x=160)
        z3 = self.math(r"$p_2\, p_4\, p_6 = 0, \quad p_4\, p_6\, p_8 = 0$", R[0] + 42, 20, x=160)
        z4 = self.note(r"$B\textrm{: dark neighbours of } p\textrm{;}\ A\textrm{: light-to-dark steps around it}$",
                       R[2] + 34)
        z5 = self.note(r"$\textrm{such } p \textrm{ are cleared, in two alternating passes, until none is left}$",
                       R[3] + 30)
        z6 = self.note(r"$\textrm{(Zhang--Suen): one-pixel centre lines}$", R[3] + 50)
        zt = self.zoom_on(self.focus, 1.5 * self.focus_r)
        self.play(sx.Transform(T7, T8), sx.FadeOut(g1), sx.FadeOut(g2), sx.FadeOut(g3), sx.FadeOut(g4),
                  sx.FadeOut(g5), sx.FadeOut(face_line), sx.FadeOut(face_key), duration=1.0)
        self.raster(self.filled, 1.2, "mix", (sx.FadeOut(traced), sx.FadeOut(kept_line), *gone_h, self.DIM.to(0.0),
                                                sx.Write(z1)))
        self.play(sx.Write(z2), self.VIEW.to(zt), duration=1.8)
        self.play(sx.Write(z3), sx.FadeIn(z4, shift=(0, 6)), duration=1.3)
        self.raster(self.skel, 2.0, "wipe", (sx.FadeIn(z5, shift=(0, 6)), sx.FadeIn(z6, shift=(0, 6))), ease="in_out")
        self.wait(0.6)
        self.play(self.VIEW.to(self.base), duration=1.4)
        self.end_chapter()

        # ---------------------------------------------------------------- 9 · cleanup
        self.chapter(9, "Cleanup")
        T9 = self.title(9, "Cleanup")
        sk = np.asarray(st["skeleton"], bool)
        near = segments_of(sk & ~np.asarray(st["lines_left"], bool))
        dropped = [s for s in ws["spurs"] + ws["short"] + ws["far"] if len(s)]
        drop = np.concatenate(dropped) if dropped else np.zeros((0, 2, 2))
        nc = ws["curves"]
        kept = [s for s in ws["lines"][nc:] if len(s)]
        kept = np.concatenate(kept) if kept else np.zeros((0, 2, 2))
        all_px = segments_of(sk)
        circ = st["circles"]
        extra = [np.asarray(p, float) for p in st["extra"]]
        th = np.linspace(0, 2 * np.pi, 200)
        out_l = self.segs(np.concatenate([polyline_segments(p) for p in pieces]) if pieces else np.zeros((0, 2, 2)),
                          LINE, 1.6)
        px_all = self.segs(all_px, LINE, 1.1)
        px_near = self.segs(near, LINE, 1.1)
        px_near_m = self.segs(near, MUTED, 1.1, 60)
        px_drop = self.segs(drop, LINE, 1.1)
        px_drop_m = self.segs(drop, MUTED, 1.1, 60)
        px_keep_raw = self.segs(segments_of(np.asarray(st["lines_left"], bool)), LINE, 1.1)
        px_keep = self.segs(kept, LINE, 1.1)
        k1 = self.note(rf"$\textrm{{dropped: short strands ({len(ws['short'])}), spurs ({len(ws['spurs'])}),}}$", 404)
        k1b = self.note(rf"$\textrm{{lone lines ({len(ws['far'])}), lines along the outline}}$", 424)
        self.play(sx.Transform(T8, T9), sx.FadeOut(z1), sx.FadeOut(z2), sx.FadeOut(z3), sx.FadeOut(z4),
                  sx.FadeOut(z5), sx.FadeOut(z6), duration=1.0)
        self.raster(self.image, 1.0, "mix", (sx.FadeIn(px_all), sx.FadeIn(out_l), self.DIM.to(1.0)))
        self.remove(px_all)
        if len(circ) == 2:
            c1 = self.math(r"$(x - a)^2 + (y - b)^2 = r^2$", R[2] - 4, 20, {"a": CN, "b": CN, "r": CN})
            c2 = self.math(r"$\iff 2a\, x + 2b\, y + c = x^2 + y^2$", R[3] - 2, 20, {"a": CN, "b": CN, "c": CN})
            c3 = self.note(r"$\textrm{lenses: circles found by a Hough vote, refitted by least squares}$", R[3] + 22)
            c4 = self.math(r"$B(t) = (1 - t)^2 P_0 + 2t(1 - t)\, M + t^2 P_1$", R[4] + 34, 19, {"B(t)": LINE})
            c5 = self.note(r"$\textrm{the bridge, arching up}$", R[4] + 56)
            circles = self.segs(np.concatenate([polyline_segments(np.c_[a + r * np.cos(th), b + r * np.sin(th)], True)
                                                for a, b, r in circ]), CN, 1.8)
            circles_l = self.segs(np.concatenate([polyline_segments(np.c_[a + r * np.cos(th), b + r * np.sin(th)], True)
                                                  for a, b, r in circ]), LINE, 1.6)
            bridge = self.segs(np.concatenate([polyline_segments(p) for p in extra]) if extra else np.zeros((0, 2, 2)),
                               LINE, 1.6)
            self.add(px_keep_raw, px_drop, px_near)
            self.play(sx.Write(c1), duration=1.2)
            self.play(sx.Write(c2), sx.FadeIn(c3, shift=(0, 6)), sx.Write(circles), duration=1.6)
            self.play(sx.CrossFade(px_near, px_near_m), duration=0.6)
            self.play(sx.FadeOut(px_near_m), duration=0.6)
            self.play(sx.Write(c4), sx.Write(bridge), sx.FadeIn(c5), duration=1.4)
            gone9 = [c1, c2, c3, c4, c5]
            self.remove(px_keep_raw)
            self.add(px_keep)
            self.play(sx.FadeIn(k1), sx.FadeIn(k1b), sx.CrossFade(px_drop, px_drop_m), duration=1.0)
            self.play(sx.FadeOut(px_drop_m), sx.CrossFade(circles, circles_l), duration=1.0)
            curves9 = [out_l, circles_l, bridge]
        else:
            self.add(px_keep_raw, px_drop, px_near)
            self.play(sx.FadeIn(k1), sx.FadeIn(k1b), sx.CrossFade(px_near, px_near_m),
                      sx.CrossFade(px_drop, px_drop_m), duration=1.2)
            self.remove(px_keep_raw)
            self.add(px_keep)
            self.play(sx.FadeOut(px_near_m), sx.FadeOut(px_drop_m), duration=1.0)
            gone9, curves9 = [], [out_l]
        n_lines = len(ws["lines"])
        k2 = self.note(rf"$\textrm{{left: }} {n_lines} \textrm{{ lines}}$", 452, 15, color=TEXT)
        self.play(sx.FadeIn(k2, shift=(0, 6)), duration=0.8)
        self.wait(0.6)
        self.end_chapter()

        # ---------------------------------------------------------------- 10 · one closed curve
        self.chapter(10, "One closed curve")
        T10 = self.title(10, "One closed curve")
        lines_all = np.concatenate([s for s in ws["lines"] if len(s)])
        pieces_dim = self.segs(lines_all, LINE, 1.1, 45)
        links = self.segs(ws["links"], NN, 1.8)
        odd = np.asarray(ws["odd"], float)

        def odd_dots():
            p = self.to_screen(odd)
            sx.dots(p, 2.3, CN)
        w1 = self.math(r"$\min_{T}\, \sum_{e \in T} |e|$", R[0] + 4, 21, {"T": NN})
        w1n = self.note(r"$\textrm{links: the shortest tree joining the lines}$", R[0] + 26)
        w2 = self.math(r"$\deg v \textrm{ even for all } v \iff \textrm{one closed walk}$", R[1] + 30, 20,
                       {r"\deg v": CN})
        w2n = self.note(r"$\textrm{over every edge (Euler);}\ \textrm{odd vertices are paired:}$", R[1] + 52)
        w3 = self.math(r"$\min \sum_{(u, v)} d(u, v), \quad d = \textrm{ink} + 2.5 \times \textrm{jump}$", R[3] + 8, 19,
                       {"d(u, v)": CN})
        w3n = self.note(r"$\textrm{retracing ink rather than jumping; Hierholzer walks it}$", R[3] + 30)
        walk = np.asarray(ws["walk"], float)
        kind = np.asarray(ws["kind"])
        # which line each step is on (for the count of lines visited)
        owner = {}
        for i, s in enumerate(ws["lines"]):
            for p in np.asarray(s).reshape(-1, 2):
                owner[(round(float(p[0]), 2), round(float(p[1]), 2))] = i
        on_line = np.array([owner.get((round(float(x), 2), round(float(y), 2)), -1) for x, y in walk])
        first = {}
        for i, o in enumerate(on_line):
            if o >= 0 and o not in first:
                first[o] = i
        visits = np.zeros(len(walk), int)
        for i in first.values():
            visits[i] += 1
        visits = np.cumsum(visits)
        jumps = np.cumsum(np.r_[0, kind == 2])
        WT = sx.Value(0.0)
        segs_walk = np.stack([walk[:-1], walk[1:]], 1)

        def trail():
            n = int(round(WT() * len(segs_walk)))
            if n <= 0:
                return
            idx = np.arange(n)
            v = self.VIEW()
            for kd, col, w, op in ((0, LINE, 1.5, 100), (1, EV, 2.6, 45), (2, NN, 1.8, 100)):
                sel = segs_walk[idx[kind[:n] == kd]]
                if len(sel):
                    pts = (sel - v[:2]) * np.exp(v[2]) + v[3:5]
                    cut = clip_segments(pts, self.CLIP())
                    if len(cut):
                        sx.multi(chain_runs(cut), stroke=col, width=w, fill=None, opacity=op)
            p = self.to_screen(walk[min(n, len(walk) - 1)])
            sx.circle(p[0], p[1], 3.4, fill=TEXT, stroke=None)
        n_vis = len(first)
        vis_c = lambda: sx.decimal(visits[max(0, min(len(walk) - 1, int(round(WT() * len(segs_walk)))))], 30, R[4] + 74,
                                   16, digits=0, color=TEXT, prefix=r"$\textrm{lines visited: } $",
                                   suffix=rf"$\,/\,{n_vis}$")
        jmp_c = lambda: sx.decimal(jumps[max(0, min(len(jumps) - 1, int(round(WT() * len(segs_walk)))))], 300,
                                   R[4] + 74, 16, digits=0, color=NN, prefix=r"$\textrm{jumps: } $")

        def walk_key():
            y = R[4] + 100
            for i, (col, w, op, txt) in enumerate(((LINE, 1.5, 100, r"$\textrm{drawn}$"),
                                                   (EV, 2.6, 45, r"$\textrm{retraced}$"),
                                                   (NN, 1.8, 100, r"$\textrm{jump}$"))):
                x = 30 + 120 * i
                sx.poly([[x, y - 4], [x + 24, y - 4]], stroke=col, width=w, opacity=op, fill=None)
                sx.tex(txt, x + 30, y, 13, TEXT)
        self.play(sx.Transform(T9, T10), sx.FadeOut(k1), sx.FadeOut(k1b), sx.FadeOut(k2),
                  *[sx.FadeOut(g) for g in gone9], duration=1.0)
        self.remove(*curves9, px_keep)
        self.add(pieces_dim)
        self.play(sx.Write(w1), sx.FadeIn(w1n, shift=(0, 6)), sx.Write(links), duration=1.8)
        self.play(sx.Write(w2), sx.FadeIn(w2n, shift=(0, 6)), sx.FadeIn(odd_dots, scale=0.3), duration=1.6)
        self.play(sx.Write(w3), sx.FadeIn(w3n, shift=(0, 6)), duration=1.4)
        self.add(trail)
        self.play(sx.FadeOut(odd_dots), sx.FadeOut(links), sx.FadeIn(vis_c), sx.FadeIn(jmp_c), sx.FadeIn(walk_key),
                  duration=0.8)
        self.play(WT.to(1.0), duration=9.0, ease="linear")
        whole_curve = self.line(walk, LINE, 1.4)
        length = self.four["length"]
        lc = self.note(rf"$\textrm{{one closed curve, }} \ell = {length:,.0f}\ \textrm{{px}}$".replace(",", r"\,"),
                       R[4] + 40, 16, color=TEXT)
        self.play(sx.FadeOut(trail), sx.FadeIn(whole_curve), sx.FadeOut(pieces_dim), sx.FadeOut(vis_c),
                  sx.FadeOut(jmp_c), sx.FadeOut(walk_key), sx.FadeIn(lc), self.FADE.to(0.0), duration=1.4)
        self.end_chapter()

        # ---------------------------------------------------------------- 11 · resample
        self.chapter(11, "Resample")
        T11 = self.title(11, "Resample")
        K = len(self.four["P"])
        r1 = self.math(r"$s(t) = \int_0^t |\gamma'(\tau)|\, d\tau$", R[0] + 6, 21, {r"\gamma": LINE})
        r2 = self.math(r"$z_k = \gamma\big(s^{-1}(k\, \ell / K)\big), \quad k = 0, \dots, K - 1$", R[1] + 18, 20,
                       {"z_k": CN, r"\gamma": LINE, "K": NN})
        r3 = self.note(r"$\textrm{evenly spaced by arc length: } \Delta s = \ell / K$", R[2] + 26)
        r4 = self.note(r"$\textrm{the walk's own points (hollow) are not: pixels, diagonals, jumps}$", R[3] + 22)
        KD = sx.Value(0.0)
        Pk = self.four["P"]

        # the samples in an order that spreads every prefix evenly along the curve (bit reversal), so the dots
        # already shown stay put as more come in
        bits = max(1, int(np.ceil(np.log2(K))))
        rev = np.array([int(f"{i:0{bits}b}"[::-1], 2) for i in range(1 << bits)])
        korder = rev[rev < K]

        def kdots():
            n = int(round(KD()))
            if n < 1:
                return
            sel = Pk[np.sort(korder[:n])]
            p = self.to_screen(sel)
            bx = self.CLIP()
            p = p[(p[:, 0] > bx[0]) & (p[:, 0] < bx[2]) & (p[:, 1] > bx[1]) & (p[:, 1] < bx[3])]
            sc = np.exp(self.VIEW()[2]) / np.exp(self.base[2])
            sx.dots(p, min(3.0, max(0.7, 2.6 * (64 / n) ** 0.35 * sc ** 0.5)), CN)

        def raw_dots():
            p = self.to_screen(walk[::1])
            bx = self.CLIP()
            p = p[(p[:, 0] > bx[0]) & (p[:, 0] < bx[2]) & (p[:, 1] > bx[1]) & (p[:, 1] < bx[3])]
            if len(p) < 4000:
                for x, y in p:
                    sx.circle(x, y, 2.4, fill=None, stroke=TEXT, width=0.7, opacity=70)
        k_c = lambda: sx.decimal(KD(), 30, R[4] + 30, 17, digits=0, color=NN, prefix=r"$K = $")
        # the zoom: around a link (a jump), else the focus
        L = ws["links"]
        if len(L):
            ln = np.hypot(*(L[:, 1] - L[:, 0]).T)
            cand = np.nonzero((ln > 6) & (ln < 60))[0]
            mids = (L[cand, 0] + L[cand, 1]) / 2
            j = cand[np.argmin(np.hypot(*(mids - self.focus).T))] if len(cand) else int(np.argmax(ln))
            zc, zh = (L[j, 0] + L[j, 1]) / 2, max(26.0, 0.9 * ln[j])
        else:
            zc, zh = self.focus, 30.0
        zr = self.zoom_on(zc, zh)
        self.play(sx.Transform(T10, T11), sx.FadeOut(w1), sx.FadeOut(w1n), sx.FadeOut(w2), sx.FadeOut(w2n),
                  sx.FadeOut(w3), sx.FadeOut(w3n), sx.FadeOut(lc), duration=1.0)
        self.add(kdots)
        self.play(sx.Write(r1), duration=1.2)
        self.play(sx.Write(r2), sx.FadeIn(k_c), KD.to(64, ease="linear"), duration=1.6)
        self.play(KD.to(512), sx.FadeIn(r3, shift=(0, 6)), duration=1.2)
        self.play(KD.to(K), duration=1.2)
        self.play(self.VIEW.to(zr), sx.FadeIn(raw_dots), sx.FadeIn(r4, shift=(0, 6)), duration=1.8)
        self.wait(1.0)
        self.play(self.VIEW.to(self.base), sx.FadeOut(raw_dots), duration=1.6)
        self.end_chapter()

        # ---------------------------------------------------------------- 12 · the complex plane
        self.chapter(12, "Complex plane")
        T12 = self.title(12, "Complex plane")
        X0, Y0_, X1, Y1 = self.BOX
        O = self.BOXC

        def axes():
            sx.arrow((X0 + 6, O[1]), (X1 - 6, O[1]), MUTED, 0.8, 6)
            sx.arrow((O[0], Y0_ + 6), (O[0], Y1 - 6), MUTED, 0.8, 6)
            sx.tex(r"$\mathrm{Re}$", X1 - 30, O[1] - 8, 14, TEXT)
            sx.tex(r"$\mathrm{Im}$", O[0] + 8, Y1 - 12, 14, TEXT)
        # the curve as the Fourier part has it: P in pt on the canvas, here relative to the axes' crossing
        Pf = (Pk - (F.lo + F.hi) / 2) * F.k + self.BOXC
        TK = sx.Value(0.04)

        def point():
            i = int(TK() * K) % K
            x, y = Pf[i]
            sx.poly([[x, y], [x, O[1]]], stroke=CN, width=0.8, dash=[3, 3], fill=None)
            sx.poly([[x, y], [O[0], y]], stroke=CN, width=0.8, dash=[3, 3], fill=None)
            sx.circle(x, y, 3.6, fill=CN, stroke=None)
        x1 = self.math(r"$z_k = x_k + i\, y_k \in \mathbb{C}$", R[0] + 46, 22, {"z_k": CN, "x_k": TEXT, "y_k": TEXT})
        ft = self.math(r"$f(t) = x(t) + i\, y(t), \quad t \in [0, 1)$", R[0] + 6, 22, {"f(t)": LINE})
        x3 = self.math(r"$f(k / K) = z_k$", R[2] + 6, 22, {"f(k / K)": LINE, "z_k": CN})

        def readout_12():
            i = int(TK() * K) % K
            x, y = Pf[i] - O
            yy = R[3] + 26
            cx = 30 + sx.tex(r"$z_k =$", 30, yy, 17, CN) + 6
            cx += sx.decimal(x, cx, yy, 17, digits=1, color=TEXT) + 5
            cx += sx.tex(r"$+$" if y >= 0 else r"$-$", cx, yy, 17, TEXT) + 5
            sx.decimal(abs(y), cx, yy, 17, digits=1, color=TEXT, suffix=r"$\, i$")
        x4 = self.note(r"$\textrm{(in pt from the axes' crossing; } y \textrm{ down, as on the screen)}$", R[3] + 48)
        self.play(sx.Transform(T11, T12), sx.FadeOut(r1), sx.FadeOut(r2), sx.FadeOut(r3), sx.FadeOut(r4),
                  sx.FadeOut(k_c), duration=1.0)
        self.play(sx.FadeIn(axes), sx.Write(x1), sx.FadeOut(kdots), duration=1.4)
        self.play(sx.FadeIn(point, scale=0.3), sx.FadeIn(readout_12), sx.FadeIn(x4), duration=0.8)
        self.play(TK.to(0.32, ease="linear"), sx.Write(ft), duration=2.6)
        self.play(TK.to(0.5, ease="linear"), sx.Write(x3), duration=1.6)
        self.end_chapter()

        # ---------------------------------------------------------------- 13 · DFT
        self.chapter(13, "Fourier coefficients")
        T13 = self.title(13, "Fourier coefficients")
        cols = {"c_n": CN, "f(t)": LINE, "z_k": LINE, r"e^{-2\pi i n t}": EV, r"e^{-2\pi i n k / K}": EV}
        i1 = self.math(r"$\displaystyle c_n = \int_0^1 f(t)\, e^{-2\pi i n t}\, dt$", R[1] + 12, 21, cols)
        i2 = self.math(r"$\displaystyle c_n = \frac{1}{K} \sum_{k=0}^{K-1} z_k\, e^{-2\pi i n k / K}$", R[1] + 16, 21,
                       cols)
        z = (Pf[:, 0] - O[0]) + 1j * (Pf[:, 1] - O[1])         # the samples, about the axes' crossing
        kk = np.arange(K)
        coef = lambda n: complex(np.mean(z * np.exp(-2j * np.pi * n * kk / K)))
        NV = sx.Value(1.0)          # which n
        KT = sx.Value(0.0)          # how far the winding has got (0 → 1 over the samples)
        WA = sx.Value(0.0)          # the wound curve's opacity
        CA = sx.Value(0.0)          # c_n's arrow
        PH = sx.Value(0.0)          # the phasor dial
        wound_cache = {}

        def wound(n):
            if n not in wound_cache:
                wound_cache.clear()
                w = z * np.exp(-2j * np.pi * n * kk / K)
                wound_cache[n] = np.c_[w.real + O[0], w.imag + O[1]]
            return wound_cache[n]
        n_now = lambda: int(round(NV()))
        # a few labelled samples on the curve
        lab_k = [0, K // 4, K // 2, 3 * K // 4]

        def samples():
            for j, k in enumerate(lab_k):
                x, y = Pf[k]
                sx.circle(x, y, 3.2, fill=LINE, stroke=None)
                name = {0: "z_0", K // 4: r"z_{K/4}", K // 2: r"z_{K/2}", 3 * K // 4: r"z_{3K/4}"}[k]
                sx.tex(f"${name}$", x + 6, y - 6, 13, LINE, bg=BG)

        def winding():
            n = n_now()
            W_ = wound(n)
            m = int(np.clip(KT(), 0, 1) * (K - 1))
            a = float(WA())
            if a > 0.004 and m > 1:
                cut = clip_segments(polyline_segments(W_[:m + 1]), self.BOX)
                if len(cut):
                    sx.multi(chain_runs(cut), stroke=EV, width=1.0, fill=None, opacity=85 * a)
            if 0 < KT() < 1:
                p, q = Pf[m], W_[m]
                sx.poly([O, p], stroke=LINE, width=0.8, fill=None, dash=[3, 3], opacity=70)
                sx.poly([O, q], stroke=EV, width=0.8, fill=None, dash=[3, 3], opacity=70)
                sx.circle(p[0], p[1], 3.6, fill=LINE, stroke=None)
                sx.circle(q[0], q[1], 3.6, fill=EV, stroke=None)
            c = float(CA())
            if c > 0.004:
                cn = coef(n)
                tip = O + np.array([cn.real, cn.imag])
                sx.arrow(tuple(O), tuple(tip), CN, 1.8, 7)
                sx.circle(tip[0], tip[1], 3.4, fill=CN, stroke=TEXT, width=0.8, opacity=100 * c)
                sx.tex(rf"$c_{{{n}}}$", tip[0] + 8, tip[1] - 6, 15, CN, bg=BG)
        # the dial: e^{-2 pi i n k / K} for the sample being wound
        DX, DY, DR = 54, 272, 20

        def dial():
            a = float(PH())
            if a < 0.004:
                return
            th = np.linspace(0, 2 * np.pi, 80)
            sx.poly(np.c_[DX + DR * np.cos(th), DY + DR * np.sin(th)], closed=True, stroke=MUTED, width=0.8,
                    fill=None, opacity=100 * a)
            m = np.clip(KT(), 0, 1) * (K - 1)
            ang = -2 * np.pi * n_now() * m / K
            tip = (DX + DR * np.cos(ang), DY + DR * np.sin(ang))
            sx.arrow((DX, DY), tip, EV, 1.4, 5)
            sx.tex(r"$e^{-2\pi i n k / K}$", DX + DR + 10, DY + 5, 14, EV)

        def readout():
            n = n_now()
            cn = coef(n)
            y = 314
            x = 30 + sx.decimal(n, 30, y, 16, digits=0, color=NN, prefix=r"$n = $") + 18
            x += sx.decimal(abs(cn), x, y, 16, digits=1, color=CN, prefix=rf"$|c_{{{n}}}| = $") + 18
            sx.decimal(np.degrees(np.angle(cn)), x, y, 16, digits=0, color=CN, prefix=r"$\arg = $",
                       suffix=r"$^\circ$")
        mean_note = self.note(r"$\textrm{wind each } z_k \textrm{ back by } n \textrm{ turns; their average is } c_n$",
                              R[2] + 30)
        vec_note = self.note(r"$c_n\textrm{: length and angle of the } n\textrm{-th rotating vector}$", R[2] + 50,
                             color=CN)
        # every n in turn (0, 1, -1, 2, -2, ...): its c_n, the spectrum bar by bar, and the partial sum from the
        # coefficients found so far converging to the curve
        Call = np.fft.fft(z) / K
        fq = np.fft.fftfreq(K, 1 / K).round().astype(int)
        NB, NMX = 40, 400
        order = [0] + [v for m_ in range(1, NMX + 1) for v in (m_, -m_)]
        rank = np.full(K, len(order) + 1.0)
        for i, n in enumerate(order):
            rank[n % K] = i
        energy = float(np.sum(np.abs(Call) ** 2))
        MV = sx.Value(0.0)           # how many coefficients are found (0 → len(order))
        RA = sx.Value(0.0)           # the partial sum's opacity
        ns = np.arange(-NB, NB + 1)
        cs_ = np.abs(Call[ns % K])
        mags = cs_ / cs_.max()
        SPp = sx.Plot(62, 330, 340, 70, (-41, 41), (0, 1.05))

        def weights():
            return np.clip(MV() - rank, 0, 1)

        def partial_sum():
            a = float(RA())
            if a < 0.004:
                return
            w = weights()
            G = np.zeros(2048, complex)
            sel = np.abs(fq) < 1024
            G[fq[sel] % 2048] = (Call * w)[sel]
            f_ = np.fft.ifft(G) * 2048
            pts = np.c_[f_.real + O[0], f_.imag + O[1]]
            sx.poly(np.vstack([pts, pts[:1]]), stroke=LINE, width=1.6, fill=None, opacity=100 * a)
            m = int(MV())
            if m < 2 * NB + 1:                 # the coefficient being found: its arrow
                n = order[m]
                cn = Call[n % K]
                tip = O + np.array([cn.real, cn.imag])
                sx.arrow(tuple(O), tuple(tip), CN, 1.6, 6)
                sx.tex(rf"$c_{{{n}}}$", tip[0] + 6, tip[1] - 5, 13, CN, bg=BG)

        def sweep_read():
            w = weights()
            found = [order[i] for i in range(min(len(order), int(MV())))]
            N_ = max([abs(v) for v in found], default=0)
            err = float(np.sqrt(np.sum((1 - w) ** 2 * np.abs(Call) ** 2) / energy))
            y = 314
            x = 30 + sx.decimal(N_, 30, y, 16, digits=0, color=NN, prefix=r"$N = $") + 22
            sx.decimal(100 * err, x, y, 16, digits=1, color=TEXT, prefix=r"$\|f - S_N\|\,/\,\|f\| = $",
                       suffix=r"$\,\%$")
        ps_note = self.note(r"$\textrm{bright: the partial sum } S_N \textrm{ from the coefficients found so far}$",
                            R[2] + 30, color=LINE)
        ps_eq = self.math(r"$S_N(t) = \sum_{|n| \le N} c_n\, e^{2\pi i n t}$", R[2] + 58, 18,
                          {"S_N(t)": LINE, "c_n": CN, r"e^{2\pi i n t}": EV, r"|n| \le N": NN})
        lim = self.math(r"$S_N \to f \quad (N \to \infty)$", R[2] + 58, 20, {"S_N": LINE, "f": LINE,
                                                                                    r"N \to \infty": NN})

        def spectrum():
            sx.poly([[SPp.x0, SPp.y0 + SPp.h], [SPp.x0 + SPp.w, SPp.y0 + SPp.h]], stroke=MUTED, width=0.7, fill=None)
            for v in (-40, 0, 40):
                sx.tex(f"${v}$", SPp.X(v), SPp.y0 + SPp.h + 14, 11, MUTED, "center")
            sx.tex(r"$n$", SPp.x0 + SPp.w + 8, SPp.y0 + SPp.h + 4, 13, TEXT)
            sx.tex(r"$|c_n|$", SPp.x0 - 4, SPp.y0 + 6, 13, CN, "right")
            r_ = rank[ns % K]
            segs = [np.array([[SPp.X(ns[i]), SPp.Y(0)], [SPp.X(ns[i]), SPp.Y(mags[i] * min(1.0, MV() - r_[i]))]])
                    for i in range(len(ns)) if MV() - r_[i] > 0]
            if segs:
                sx.multi(segs, stroke=CN, width=2.0, fill=None)
        # the FFT: one pass for all of them (an 8-point butterfly)
        BX, BY = 34, 436

        def butterfly():
            xs_ = [BX + 34 * s for s in range(4)]
            ys_ = [BY + 10.5 * r for r in range(8)]
            for s, span in enumerate((4, 2, 1)):
                for r in range(8):
                    p = r ^ span
                    sx.poly([[xs_[s], ys_[r]], [xs_[s + 1], ys_[r]]], stroke=MUTED, width=0.6, fill=None)
                    sx.poly([[xs_[s], ys_[p]], [xs_[s + 1], ys_[r]]], stroke=EV, width=0.6, fill=None, opacity=70)
            for x in xs_:
                sx.dots(np.c_[np.full(8, x), ys_], 1.6, TEXT)
        fft1 = self.note(rf"$\textrm{{the FFT: all }} K = {K} \textrm{{ coefficients}}$", BY + 22, 14, x=180,
                         color=TEXT)
        fft2 = self.note(r"$\textrm{in one pass, } O(K \log K) \textrm{ steps}$", BY + 44, 14, x=180)
        nt = int(self.cfg["terms"])
        fft3 = self.note(rf"$\textrm{{kept: }} |n| \le {nt}\textrm{{, }} {2 * nt + 1} \textrm{{ rotating vectors}}$",
                         BY + 66, 14, x=180, color=NN)
        self.play(sx.Transform(T12, T13), sx.FadeOut(x1), sx.FadeOut(x3), sx.FadeOut(x4), sx.FadeOut(readout_12),
                  sx.FadeOut(point), duration=1.0)
        self.play(sx.FadeIn(samples, lag=0.2), sx.Write(i1), duration=1.6)
        self.play(sx.Transform(i1, i2, match={"f(t)": "z_k", r"e^{-2\pi i n t}": r"e^{-2\pi i n k / K}"}),
                  duration=1.8)
        self.add(winding, dial)
        self.play(sx.FadeOut(samples), PH.to(1.0), WA.to(1.0), sx.FadeIn(mean_note, shift=(0, 6)),
                  sx.FadeIn(readout), sx.Indicate(sx.part(i2, r"e^{-2\pi i n k / K}"), color=EV), duration=1.0)
        self.play(KT.to(1.0, ease="linear"), duration=3.4)
        self.play(CA.to(1.0), sx.FadeIn(vec_note, shift=(0, 6)), sx.Indicate(sx.part(i2, "c_n"), color=CN),
                  duration=1.2)
        self.wait(0.8)
        for n in (3, -2):
            self.play(CA.to(0.0), WA.to(0.0), duration=0.4)
            self.play(NV.to(float(n), ease="linear"), KT.to(0.0), duration=0.01)
            self.play(WA.to(1.0), KT.to(1.0, ease="linear"), duration=2.0)
            self.play(CA.to(1.0), duration=0.7)
            self.wait(0.5)
        # every n in turn: c_n found, its bar, and the partial sum so far, from a blob to the portrait
        dim_curve = self.line(walk, LINE, 1.2, 22)
        self.add(partial_sum)
        self.play(CA.to(0.0), WA.to(0.0), PH.to(0.0), sx.FadeOut(readout), sx.FadeOut(mean_note),
                  sx.FadeOut(vec_note), sx.CrossFade(whole_curve, dim_curve), RA.to(1.0), sx.FadeIn(spectrum),
                  sx.FadeIn(ps_note, shift=(0, 6)), sx.FadeIn(ps_eq, shift=(0, 6)), sx.FadeIn(sweep_read),
                  duration=1.0)
        self.play(MV.to(float(2 * NB + 1), ease="in"), duration=7.0)
        self.play(MV.to(float(len(order)), ease="in_out"), duration=3.0)
        self.play(sx.Transform(ps_eq, lim), duration=1.0)
        self.play(sx.FadeIn(butterfly), sx.FadeIn(fft1, shift=(0, 6)), sx.FadeIn(fft2, shift=(0, 6)), duration=1.2)
        self.play(sx.FadeIn(fft3, shift=(0, 6)), duration=0.8)
        self.wait(1.2)
        # hand over: f(t) = goes where the series begins
        start = F.partial_series(set())
        self.play(sx.Transform(ft, start, unmatched="fade"), *[sx.FadeOut(g) for g in (
            i2, ps_note, lim, sweep_read, spectrum, butterfly, fft1, fft2, fft3, T13, dim_curve, partial_sum, axes)],
            duration=1.8)
        self.remove(dial, winding)
        self.end_chapter()
        return sx.Anim("explainer", self.W, self.H, scene=self.q, fps=int(self.cfg["fps"]))


# ================================================================ frames → video
_JOB = None


def _render(ks):
    anim, n, folder, scale = _JOB
    sx._S = None
    s = sx.session()
    stamps = os.path.join(folder, ".stamps")
    drawn = 0
    try:
        for k in ks:
            path = os.path.join(folder, f"f-{k:05d}.png")
            state = {"index": None}

            def create():
                r = s._send("engine.execute", {"command": "file.new", "params": {
                    "name": f"f{k}", "width": anim.W, "height": anim.H, "units": "Points",
                    "backgroundContents": "white"}})
                state["index"] = r["result"]["index"]
            s.prelude = create
            _check.begin(anim.W, anim.H)
            anim.scene(anim.t(k, n))
            key = sx._key(anim.W, anim.H, s._queue) + f"|{scale}" if state["index"] is None else None
            stamp = os.path.join(stamps, f"{k}.sha1")
            if key and os.path.exists(path) and os.path.exists(stamp) and open(stamp).read() == key:
                s._queue.clear()
                s.prelude = None
                continue
            s._run_prelude()
            s.flush()
            s.call("ui.render", {"path": path, "scale": scale})
            s.ex("file.close", index=state["index"])
            if key:
                with open(stamp, "w") as fh:
                    fh.write(key)
            drawn += 1
    finally:
        s.close()
        sx._S = None
    return len(ks), drawn


def prepared(anim):
    if not getattr(anim, "_prepped", False):
        anim._prepare()
        anim._prepped = True
    return anim


def render(anim, folder, workers, scale, ks=None, label=""):
    global _JOB
    prepared(anim)
    n = anim.n_frames()
    os.makedirs(os.path.join(folder, ".stamps"), exist_ok=True)
    for old in os.listdir(folder):             # frames past the end (a shorter timeline)
        if old.startswith("f-") and int(old[2:7]) > n:
            os.remove(os.path.join(folder, old))
    ks = ks or list(range(1, n + 1))
    _JOB = (anim, n, folder, scale)
    chunks = [ks[i:i + 24] for i in range(0, len(ks), 24)]
    t0, done, drawn = time.time(), 0, 0
    with mp.get_context("fork").Pool(max(1, min(workers, len(chunks)))) as pool:
        for m, d in pool.imap_unordered(_render, chunks):
            done += m
            drawn += d
            if done == len(ks) or done % 480 < 24:
                say(f"  {label:<9} {done:5d}/{len(ks)} frames  ({drawn} drawn, {done - drawn} unchanged)  "
                    f"{time.time() - t0:6.1f} s")
    return n, drawn


def encode(parts, mp4, fps):
    cmd = ["ffmpeg", "-y", "-loglevel", "error"]
    for folder in parts:
        cmd += ["-framerate", str(fps), "-i", os.path.join(folder, "f-%05d.png")]
    k = len(parts)
    flt = "".join(f"[{i}:v]" for i in range(k)) + f"concat=n={k}:v=1:a=0,format=yuv420p[v]"
    cmd += ["-filter_complex", flt, "-map", "[v]", "-c:v", "libx264", "-crf", "18", "-preset", "slow", "-r", str(fps),
            "-movflags", "+faststart", mp4]
    subprocess.run(cmd, check=True)


def gif(mp4, path, width=960, fps=8, speed=3.0):
    """A preview: ``speed`` times as fast, ``fps`` frames a second, ``width`` px wide (about 15 MB for 4 minutes)."""
    flt = (f"setpts=PTS/{speed},fps={fps},scale={width}:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128:"
           f"stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle")
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", mp4, "-filter_complex", flt, path], check=True)


# ================================================================ one command
def fourier_part(photo, out, cfg, walk):
    """examples/fourier_portrait.py imported for its timeline, on this walk and with these tunables."""
    folder = os.path.join(out, "fourier")
    os.makedirs(folder, exist_ok=True)
    cache = os.path.join(folder, os.path.splitext(os.path.basename(photo))[0] + "-curve.npz")
    old = np.load(cache)["path"] if os.path.exists(cache) else None
    if old is None or old.shape != walk.shape or not np.allclose(old, walk.astype(np.float32)):
        np.savez_compressed(cache, path=walk.astype(np.float32))
    os.utime(cache)
    conf = {"NMAX": int(cfg["terms"]), "M": int(cfg["samples"]), "DRAW": float(cfg["draw_seconds"]),
            "SLOW": float(cfg["slow"]), "SLOW_AT": list(cfg["slow_at"]), "FPS": int(cfg["fps"]),
            "SCALE": float(cfg["scale"])}
    conf.update(cfg.get("colors") or {})
    cpath = os.path.join(folder, "config.json")
    with open(cpath, "w") as fh:
        json.dump(conf, fh)
    argv = sys.argv
    sys.argv = ["fourier_portrait.py", photo, folder, "--config", cpath]
    try:
        import fourier_portrait as F
    finally:
        sys.argv = argv
    return F


class Window:
    """Part of a sequence as a scene of its own (for previews)."""

    def __init__(self, seq, t0, t1):
        self.seq, self.t0, self.t1 = seq, t0, t1

    def prepare(self, W=None, H=None):
        self.seq.prepare(W, H)

    def __call__(self, t):
        self.seq.at(self.t0 + t * (self.t1 - self.t0))


def main():
    a, cfg = parse()
    t_start = time.time()
    photo = os.path.abspath(a.photo)
    out = os.path.abspath(a.out)
    os.makedirs(out, exist_ok=True)
    if a.live_port:
        from splinx.client import Session
        os.environ["SPLINX_LIVE"] = "1"
        sx.use(Session.connect(a.live_port))
    say(f"stages of {os.path.basename(photo)}:")
    st, ws, four, key = stages(photo, out, cfg)
    t0 = time.time()
    F = fourier_part(photo, out, cfg, ws["walk"])
    ex = Explainer(F, st, ws, four, cfg, photo)
    explainer = ex.build()
    fourier = F.scene(opening=False, show_integral=False)
    fourier = sx.Anim("fourier", F.W, F.H, scene=sx.sequence(), fps=int(cfg["fps"]))
    say(f"  timeline built        ({time.time() - t0:5.1f} s): explainer {explainer.duration:.1f} s, "
        f"Fourier {fourier.duration:.1f} s")
    for k, name, s0, s1 in ex.chapters:
        say(f"    {k:>2}  {name:<22} {s0:6.1f} – {s1:6.1f} s")

    if sx.live():                               # the app's Script panel: a preview of some chapters
        sel = (a.preview or "1").strip()
        if sel == "fourier":
            anim, dur = fourier, fourier.duration
        else:
            lo, _, hi = sel.partition("-")
            ch = [c for c in ex.chapters if int(lo) <= c[0] <= int(hi or lo)]
            t_a, t_b = ch[0][2], ch[-1][3]
            dur = t_b - t_a
            anim = sx.Anim("fourier-explainer", ex.W, ex.H, scene=Window(ex.q, t_a, t_b), duration=dur, loop=False)
        fps = a.preview_fps or min(30.0, 999 / max(dur, 1e-3))
        n = min(999, max(2, int(dur * fps)))
        anim.preview(n)
        say(f"previewed {sel}: {n} frames over {dur:.1f} s")
        return

    if a.check:
        s = sx.session()
        s.max_batch_bytes = 1 << 40             # nothing is sent: the drawing calls are only checked
        msgs = {}
        for anim, name in ((explainer, "explainer"), (fourier, "fourier")):
            prepared(anim)
            n = anim.n_frames()
            for k in range(1, n + 1, 15):
                _check.begin(anim.W, anim.H)
                anim.scene(anim.t(k, n))
                for m in sx.check(scale=2.0, min_pt=9, lines=False):
                    if "image" in m:
                        continue
                    msgs.setdefault(m, []).append(f"{name}@{(k - 1) / anim.fps:.1f}s")
                s._queue.clear()
        say(f"check: {len(msgs)} issues")
        for m, where in msgs.items():
            say(f"  [{where[0]}{' … ' + where[-1] if len(where) > 1 else ''}] {m}")
        return

    frames = os.path.join(out, "frames")
    parts = []
    if a.stills:
        folder = os.path.join(out, "stills")
        os.makedirs(folder, exist_ok=True)
        for t in [float(x) for x in a.stills.split(",")]:
            first = t < explainer.duration or a.only == "explainer"
            anim, tt = (explainer, t) if first else (fourier, t - explainer.duration)
            prepared(anim)
            n = anim.n_frames()
            k = 1 + int(round(tt * anim.fps))
            k = max(1, min(n, k))
            sub = os.path.join(folder, anim.name)
            os.makedirs(sub, exist_ok=True)
            render(anim, sub, 1, float(cfg["scale"]), [k], "still")
            shutil.copy(os.path.join(sub, f"f-{k:05d}.png"), os.path.join(folder, f"t{t:07.2f}.png"))
        say(f"stills in {folder}")
        return
    drawn_total = 0
    for anim in ((explainer, fourier) if not a.only else ((explainer,) if a.only == "explainer" else (fourier,))):
        folder = os.path.join(frames, anim.name)
        n, d = render(anim, folder, a.workers, float(cfg["scale"]), label=anim.name)
        parts.append(folder)
        drawn_total += d
    if a.mp4:
        mp4 = os.path.abspath(a.mp4)
        encode(parts, mp4, int(cfg["fps"]))
        say(f"wrote {mp4} ({os.path.getsize(mp4) / 1e6:.1f} MB)")
        if a.gif:
            gif(mp4, os.path.abspath(a.gif))
            say(f"wrote {a.gif} ({os.path.getsize(a.gif) / 1e6:.1f} MB)")
    parts_ = (explainer, fourier) if not a.only else ((explainer,) if a.only == "explainer" else (fourier,))
    total = sum(p.duration for p in parts_)
    say(f"done: {os.path.basename(photo)} → {total:.1f} s of video, {drawn_total} frames drawn, "
        f"{time.time() - t_start:.1f} s")


if __name__ == "__main__":
    main()
