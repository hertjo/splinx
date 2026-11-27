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
import tempfile

from PIL import Image

from splinx.anim import frames as anim_frames
from splinx.anim import space

# The bookmark's skin and the drop's shape keys on one time axis: the frames Splinx draws, each bone's bend (the
# joint matrices the importer keys come from these turns), and the two shape-key weights; (b) the ribbon's skin
# weights along its length.


def glb(path):
    data = open(path, "rb").read()
    n = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20:20 + n])
    return doc, data[20 + n + 8:]


def accessor(doc, binary, i):
    a = doc["accessors"][i]
    v = doc["bufferViews"][a["bufferView"]]
    width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
    kind = {5126: "<f4", 5123: "<u2", 5121: "<u1"}[a["componentType"]]
    o = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    arr = np.frombuffer(binary, dtype=kind, count=a["count"] * width, offset=o)
    return arr.reshape(a["count"], width).astype(float)


doc, binary = glb("bookmark.glb")
names = [n["name"] for n in doc["nodes"]]
bend, keys = {}, {}
for anim in doc["animations"]:
    for c in anim["channels"]:
        s = anim["samplers"][c["sampler"]]
        t, v = accessor(doc, binary, s["input"])[:, 0], accessor(doc, binary, s["output"])
        node = names[c["target"]["node"]]
        if c["target"]["path"] == "rotation":
            # each bone's turn from its rest orientation (q_rest⁻¹ q(t)), signed by its axis across the ribbon, degrees
            r = np.array(doc["nodes"][c["target"]["node"]].get("rotation", [0, 0, 0, 1]), float)
            rx, ry, rz, rw = -r[0], -r[1], -r[2], r[3]
            x, y, z, w = v[:, 0], v[:, 1], v[:, 2], v[:, 3]
            q = np.stack([rw * x + rx * w + ry * z - rz * y, rw * y - rx * z + ry * w + rz * x,
                          rw * z + rx * y - ry * x + rz * w, rw * w - rx * x - ry * y - rz * z], 1)
            angle = 2 * np.arctan2(np.linalg.norm(q[:, :3], axis=1), np.abs(q[:, 3]))
            bend[node] = (t, np.degrees(angle * np.sign(q[:, 0] * np.sign(q[:, 3]) + 1e-12)))
        elif c["target"]["path"] == "weights":
            keys["Squash"], keys["Stretch"] = (t, v.reshape(len(t), -1)[:, 0]), (t, v.reshape(len(t), -1)[:, 1])

# the frames, drawn by Splinx from the imported file
shots = {}


def room_zoom(room):
    """The scene's zoom now (%)."""
    n = sx.session().ex("document.node", id=room.id)
    return next(e["params"].get("zoom", 100) for e in n["appearance"]["effects"] if e["id"] == "threeD.scene")


for member, size in (("Bookmark", (300, 300)), ("Drop", (200, 200))):
    tmp = tempfile.mkdtemp(prefix="bend-")
    with sx.doc(f"bend-{member}", *size):
        room = sx.import_scene("bookmark.glb")
        room.set(rotate_x=75, rotate_z=-90 if member == "Bookmark" else 0)
        # framed on the member as it moves: every pose of it fits
        space.frame(room.member(member), margin=0.3 if member == "Bookmark" else 0.25)
        if member == "Bookmark":
            room.set(zoom=room_zoom(room) * 0.55, view_y=95)
        sx.session().ex("anim.settings", duration=4, fps=30)
        anim_frames.render_frames(tmp, start=0, end=3.5, fps=2)
    shots[member] = [os.path.join(tmp, f) for f in sorted(os.listdir(tmp)) if f.endswith(".png")]
TIMES = [0.5 * k for k in range(len(shots["Bookmark"]))][:8]

W, H = 1180, 720
T = TimeRows(200, 820, 0, 4, gutter=150)
with sx.doc("bg-import-bend", W, H):
    sx.text("a", 18, 30, 16, INK, weight="bold")
    def film(member):
        def frame(tt, x, y, w, h):
            im = Image.open(shots[member][TIMES.index(tt)]).convert("RGBA")
            bg = Image.new("RGBA", im.size, (255, 255, 255, 255))
            bg.alpha_composite(im)
            a = np.asarray(bg.convert("RGB"))
            hh, ww = a.shape[:2]
            side = min(ww, hh * w / h)
            sx.image(a[:, int((ww - side) / 2):int((ww + side) / 2)], x + 2, y + 2, w - 4, h - 4, smooth=True)
        return frame

    fy = 40
    T.label(fy + 34, "ribbon")
    T.film(fy, TIMES, 72, 70, film("Bookmark"), label_times=False)
    dy = fy + 84
    T.label(dy + 34, "drop")
    T.film(dy, TIMES, 72, 70, film("Drop"))
    # each bone's bend
    by, bh = dy + 120, 150
    T.label(by + bh / 2, "bones")
    every = np.concatenate([a for _, a in bend.values()])
    lo, hi = 10 * np.floor(every.min() / 10) - 5, 10 * np.ceil(every.max() / 10) + 5
    yv = lambda v: by + bh - (v - lo) / (hi - lo) * bh
    for v in range(int(np.ceil(lo / 30) * 30), int(hi) + 1, 30):
        sx.text(f"{v}°", T.x0 - 8, yv(v) + 4, 10, DIM, anchor="right")
        sx.line(T.x0, yv(v), T.x1, yv(v), stroke=GRID, width=0.8)
    cols = [BLUE, TEAL, PLUM, ORANGE]
    ends = sorted(((bend[f"Bone {k + 1}"][1][-1], k) for k in range(4)), reverse=True)
    for rank, (_, k) in enumerate(ends):
        t, a = bend[f"Bone {k + 1}"]
        T.curve(by, bh, t, a, lo, hi, cols[k], 2.2)
        # end labels stacked so they don't touch
        sx.text(f"bone {k + 1}", float(T.x(4)) + 12, yv(ends[0][0]) - 6 + 15 * rank, 10.5, cols[k], weight="bold")
    # the shape keys' weights
    ky, kh = by + bh + 40, 110
    T.label(ky + kh / 2, "shape keys")
    for v in (0, 1):
        y = ky + kh - v * kh
        sx.text(f"{v}", T.x0 - 8, y + 4, 10, DIM, anchor="right")
        sx.line(T.x0, y, T.x1, y, stroke=GRID, width=0.8)
    for name, col in (("Squash", ORANGE), ("Stretch", BLUE)):
        t, w = keys[name]
        T.curve(ky, kh, t, w, 0, 1, col, 2.4)
        tag_t = t[int(np.argmax(w))]
        sx.text(name.lower(), float(T.x(tag_t)), ky - 8, 10.5, col, weight="bold", anchor="center")
    T.axis(ky + kh + 14, range(5))

    # (b) the skin weights along the ribbon
    sx.text("b", 910, 30, 16, INK, weight="bold")
    skin_mesh = next(m for m in doc["meshes"] if "JOINTS_0" in m["primitives"][0]["attributes"])
    attrs = skin_mesh["primitives"][0]["attributes"]
    P, J, Wt = (accessor(doc, binary, attrs[k]) for k in ("POSITION", "JOINTS_0", "WEIGHTS_0"))
    # the ribbon runs along the axis its vertices spread most on, from where it leaves the book (bone 1's end)
    axis = int(np.argmax(np.ptp(P, 0)))
    along = (P[:, axis] - P[:, axis].max()) / (P[:, axis].min() - P[:, axis].max())
    joints = doc["skins"][0]["joints"]
    first = joints.index(names.index("Bone 1"))
    if along[J[:, 0] == first].mean() > 0.5:
        along = 1 - along
    order = np.argsort(along)
    joints = doc["skins"][0]["joints"]
    bx, bw, by2, bh2 = 950, 210, 120, 200
    pb = Plot(bx, by2, bw, bh2, (0, 1), (0, 1))
    pb.axes(xt=(0, 0.5, 1), yt=(0, 0.5, 1), grid=False, size=10)
    sx.text("along the ribbon", bx + bw / 2, by2 + bh2 + 34, 10.5, DIM, anchor="center")
    sx.text("weight", bx - 30, by2 - 34, 10.5, DIM)
    for k, col in enumerate(cols):
        j = joints.index(names.index(f"Bone {k + 1}"))
        w = np.where(J == j, Wt, 0).sum(1)
        pb.curve(along[order], w[order], col, 2.2)
        peak = order[int(np.argmax(w[order]))]
        sx.text(f"{k + 1}", float(pb.X(along[peak])), float(pb.Y(1.0)) - 8, 10.5, col, anchor="center", weight="bold")
