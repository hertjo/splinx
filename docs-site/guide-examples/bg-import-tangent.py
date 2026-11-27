import math

import numpy as np

from splinx import draw as sx

# The motion engine's figures share one look: soft panels, thin axes, thick curves, white-ringed points.
INK, DIM, FAINT, GRID = "#16143C", "#62667E", "#C9CCDA", "#E6E8EF"
BLUE, ORANGE, GREEN, PLUM, TEAL, RED, GOLD = "#3B5BDB", "#E8590C", "#2B8A3E", "#7048E8", "#0C8599", "#E03131", "#F59F00"
TINT = {BLUE: "#E7ECFD", ORANGE: "#FDEDE3", GREEN: "#E6F4E9", PLUM: "#EFEAFD", TEAL: "#E1F3F5", RED: "#FCE7E7",
        GOLD: "#FEF3DC", INK: "#EEEEF4"}
PANEL, WHITE = "#F6F6F9", "#FFFFFF"
MONO = "JetBrains Mono"


def panel(x, y, w, h, tag, title, col=INK):
    """A soft card with a lettered title; returns the inner top (where drawing starts)."""
    sx.rect(x, y, w, h, radius=12, fill=PANEL, stroke=None)
    sx.circle(x + 22, y + 22, 10, fill=col, stroke=None)
    sx.text(tag, x + 22, y + 26, 10.5, WHITE, anchor="center", weight="bold")
    sx.text(title, x + 40, y + 27, 13, INK, weight="bold")
    return y + 46


def note(s, x, y, size=11, col=DIM, anchor="left", weight="regular"):
    sx.text(s, x, y, size, col, anchor=anchor, weight=weight)


def tex(s, x, y, size=13, col=INK, anchor="left", valign="baseline"):
    return sx.tex(s, x, y, size, color=col, anchor=anchor, valign=valign)


def point(x, y, col=BLUE, r=4.2):
    sx.circle(x, y, r, fill=col, stroke=WHITE, width=1.6)


def ring(x, y, col=ORANGE, r=5.5):
    sx.circle(x, y, r, fill=WHITE, stroke=col, width=1.8)


def curve(P, col=BLUE, w=2.4, dash=None, closed=False, fill=None):
    P = [(float(a), float(b)) for a, b in P]
    sx.poly(P, closed=closed, stroke=col, width=w, dash=dash, fill=fill)


class Plot:
    """Maps data (u, v) into the page box (x, y, w, h), v up."""

    def __init__(self, x, y, w, h, xr, yr):
        self.x, self.y, self.w, self.h, self.xr, self.yr = x, y, w, h, xr, yr

    def X(self, u):
        return self.x + (np.asarray(u, float) - self.xr[0]) / (self.xr[1] - self.xr[0]) * self.w

    def Y(self, v):
        return self.y + self.h - (np.asarray(v, float) - self.yr[0]) / (self.yr[1] - self.yr[0]) * self.h

    def P(self, u, v):
        return list(zip(self.X(u), self.Y(v)))

    def axes(self, xt=(), yt=(), xl=None, yl=None, grid=True, xfmt="{:g}", yfmt="{:g}", size=10.5, zero=True):
        for u in xt:
            if grid:
                sx.line(self.X(u), self.y, self.X(u), self.y + self.h, stroke=GRID, width=0.8)
            note(xfmt.format(u) if isinstance(xfmt, str) else xfmt(u), self.X(u), self.y + self.h + 16, size,
                 anchor="center")
        for v in yt:
            if grid:
                sx.line(self.x, self.Y(v), self.x + self.w, self.Y(v), stroke=GRID, width=0.8)
            note(yfmt.format(v) if isinstance(yfmt, str) else yfmt(v), self.x - 8, self.Y(v) + 4, size,
                 anchor="right")
        y0 = self.Y(0) if zero and self.yr[0] < 0 < self.yr[1] else self.y + self.h
        sx.line(self.x, y0, self.x + self.w, y0, stroke=DIM, width=1.0)
        sx.line(self.x, self.y, self.x, self.y + self.h, stroke=DIM, width=1.0)
        if xl:
            tex(xl, self.x + self.w + 6, y0 + 4, 12, DIM)
        if yl:
            tex(yl, self.x, self.y - 18, 12, DIM, anchor="center")

    def curve(self, u, v, col=BLUE, w=2.4, dash=None):
        curve(self.P(u, v), col, w, dash)

    def point(self, u, v, col=BLUE, r=4.2):
        point(float(self.X(u)), float(self.Y(v)), col, r)


def ease_smooth(x):
    return 3 * x * x - 2 * x ** 3


# ---------------------------------------------------------------- v2: rows on one time axis (frames · sound · numbers)
class TimeRows:
    """A figure made of rows that share one time axis: x(t) maps seconds to the page."""

    def __init__(self, x0, x1, t0, t1, gutter=None):
        self.x0, self.x1, self.t0, self.t1 = x0, x1, t0, t1
        self.gutter = gutter if gutter is not None else x0 - 14

    def x(self, t):
        return self.x0 + (np.asarray(t, float) - self.t0) / (self.t1 - self.t0) * (self.x1 - self.x0)

    def label(self, y, text, col=DIM):
        sx.text(text.upper(), self.gutter, y + 4, 9.5, col, anchor="right", weight="bold", tracking=1.1)

    def axis(self, y, ticks, fmt="{:g} s"):
        sx.line(self.x0, y, self.x1, y, stroke=FAINT, width=1)
        for t in ticks:
            sx.line(self.x(t), y, self.x(t), y + 4, stroke=FAINT, width=1)
            sx.text(fmt.format(t), float(self.x(t)), y + 17, 10, DIM, anchor="center")

    def marker(self, t, y0, y1, col=ORANGE, text=None, dash=None, w=1.4):
        x = float(self.x(t))
        sx.line(x, y0, x, y1, stroke=col, width=w, dash=dash)
        if text:
            sx.text(text, x + 4, y0 + 2, 10, col, weight="bold")

    def wave(self, y, t, s, h=16, col="#8E99BA"):
        """A waveform as a filled envelope, centred on y, ±h."""
        X = self.x(t)
        top = [(float(a), y - h * float(v)) for a, v in zip(X, s)]
        bot = [(float(a), y + h * float(v)) for a, v in zip(X[::-1], s[::-1])]
        sx.poly(top + bot, closed=True, fill=col, stroke=None)

    def curve(self, y, h, t, v, lo, hi, col=BLUE, w=2.4, dash=None):
        Y = y + h - (np.asarray(v, float) - lo) / (hi - lo) * h
        curve(list(zip(self.x(t), Y)), col, w, dash)
        return lambda vv: y + h - (vv - lo) / (hi - lo) * h

    def film(self, y, times, fw, fh, draw, label_times=True, fill=WHITE):
        """A strip of small frames centred on their times; draw(t, x, y, w, h) fills each."""
        for t in times:
            cx = float(self.x(t))
            sx.rect(cx - fw / 2, y, fw, fh, radius=5, fill=fill, stroke=FAINT, width=0.9)
            draw(t, cx - fw / 2, y, fw, fh)
            if label_times:
                sx.text(f"{t:g}", cx, y + fh + 13, 9.5, DIM, anchor="center")


import json
import os
import struct

from PIL import Image

from splinx.anim import space

# A normal map in the tangent frame. (a) A triangle in texture space: u to the right, the image's up. (b) The same
# triangle on the surface with the frame built from it: T along u, B along the image's up, N the shading normal; a
# texel's (x, y, z) tilts N to n = xT + yB + zN. (c) The top book's leather ray traced without and with its normal
# map, the change the map makes (orange brighter, blue darker), and that change along one row.

def strip_maps(src, dst):
    data = open(src, "rb").read()
    n = struct.unpack_from("<I", data, 12)[0]
    doc, rest = json.loads(data[20:20 + n]), data[20 + n:]
    for m in doc["materials"]:
        m.pop("normalTexture", None)
    js = json.dumps(doc).encode()
    js += b" " * (-len(js) % 4)
    with open(dst, "wb") as f:
        f.write(b"glTF" + struct.pack("<II", 2, 20 + len(js) + len(rest)) + struct.pack("<I", len(js)) + b"JSON" + js + rest)
    return dst

crops = []
for name, path in (("flat", strip_maps("still-life.glb", "flat.glb")), ("mapped", "still-life.glb")):
    with sx.doc(f"tbn-{name}", 480, 400):
        room = sx.import_scene(path)
        space.frame([room.member(n) for n in ("Book Atlas Binding", "Book Elements Binding", "Book Notes Binding")], margin=0.04)
        room.set(render="raytraced", samples=32, denoise=True,
                 environment={"file": "reading_room_1k.hdr", "rotate": 110, "strength": 35, "keepLights": True})
        out = os.path.join(sx.OUT, f"tbn-{name}.png")
        sx.session().ex("document.export", path=out, ppi=144)
        room.set(render="vector")
    # the lowest book's front board and page edge, where the leather's grain shows
    img = np.asarray(Image.open(out).convert("RGB"))
    h, w = img.shape[:2]
    crops.append(img[int(0.62 * h):int(0.86 * h), int(0.12 * w):int(0.48 * w)])

W, H = 1180, 430
with sx.doc("bg-import-tangent", W, H):
    # (a) texture space
    sx.text("a", 18, 30, 16, INK, weight="bold")
    A = [(70.0, 300.0), (250.0, 330.0), (150.0, 130.0)]
    sx.poly(A, closed=True, fill=TINT[INK], stroke=INK, width=1.4)
    for p in A:
        point(*p, INK, 3.6)
    sx.arrow((60, 380), (140, 380), col=BLUE, w=2.2, head=8)
    sx.arrow((60, 380), (60, 300), col=ORANGE, w=2.2, head=8)
    tex(r"$u$", 148, 385, 13, BLUE)
    tex(r"$\mathrm{up}$", 52, 290, 12, ORANGE, anchor="center")
    # (b) the triangle on the surface, its frame
    sx.text("b", 330, 30, 16, INK, weight="bold")
    S = [(380.0, 320.0), (560.0, 300.0), (500.0, 150.0)]
    sx.poly(S, closed=True, fill=TINT[INK], stroke=INK, width=1.4)
    for p in S:
        point(*p, INK, 3.6)
    o = (480.0, 260.0)
    sx.arrow(o, (575, 250), col=BLUE, w=2.4, head=8)
    sx.arrow(o, (455, 175), col=ORANGE, w=2.4, head=8)
    sx.arrow(o, (440, 330), col=INK, w=2.4, head=8)
    tex(r"$T$", 584, 252, 13, BLUE)
    tex(r"$B$", 448, 166, 13, ORANGE, anchor="center")
    tex(r"$N$", 428, 346, 13, INK, anchor="center")
    # the texel's normal: mostly N, tilted towards T
    sx.arrow(o, (510, 335), col=GREEN, w=2.4, head=8)
    tex(r"$n$", 520, 350, 13, GREEN)
    # (c) without and with the normal map, what it changes, and that change along one row
    sx.text("c", 640, 30, 16, INK, weight="bold")
    cw, ch = 162, 150
    row = 0.55
    lum = [0.2126 * c[..., 0] + 0.7152 * c[..., 1] + 0.0722 * c[..., 2] for c in (np.asarray(c, float) / 255 for c in crops)]
    diff = lum[1] - lum[0]
    k = 1 / max(float(np.percentile(np.abs(diff), 99)), 1e-3)
    # the change in brightness: orange where the map brightens, blue where it darkens, white where it leaves it
    d = np.clip(diff * k, -1, 1)[..., None]
    white, up, down = np.array([255, 255, 255]), np.array([232, 89, 12]), np.array([59, 91, 219])
    heat = np.where(d > 0, white + (up - white) * d, white + (down - white) * -d).astype(np.uint8)
    for j, (img, label) in enumerate(((crops[0], "flat"), (crops[1], "mapped"), (heat, "change"))):
        x = 660 + j * (cw + 12)
        sx.image(img, x, 40, cw, ch, smooth=True)
        sx.line(x, 40 + row * ch, x + cw, 40 + row * ch, stroke=INK if j == 2 else WHITE, width=1.0, dash=[3, 3])
        sx.text(label, x + cw / 2, 40 + ch + 16, 10.5, DIM, anchor="center")
    line = diff[int(row * diff.shape[0])]
    m = float(np.abs(line).max()) * 1.15 or 0.01
    pl = Plot(660, 240, 3 * cw + 24, 130, (0, 1), (-m, m))
    pl.axes(xt=(), yt=(-round(m, 3), 0, round(m, 3)), grid=False, size=10, yfmt="{:+.3f}")
    u = np.linspace(0, 1, len(line))
    pl.curve(u, line, GREEN, 1.6)
    sx.text("along the row", 660 + (3 * cw + 24) / 2, 400, 10.5, DIM, anchor="center")
