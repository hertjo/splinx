import json
import os
import tempfile

from splinx import draw as sx
from splinx.anim import frames, keys

# Export one object's motion to Lottie and read the keys back: (a) a smooth move, two keys; (b) a wiggle expression on
# the rotation, a key per frame. Dots are Splinx's values at each frame, the line the file's keys evaluated as a
# Lottie player does (cubic ease, Newton on x(s)).
INK, DIM, BLUE, ORANGE, GRID = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#E7E9F4"


def bez(s, p):
    u = 1 - s
    return u * u * u * p[0] + 3 * u * u * s * p[1] + 3 * u * s * s * p[2] + s * s * s * p[3]


def ease(o, i, x):
    lo, hi, s = 0.0, 1.0, x
    for _ in range(60):
        fx = bez(s, [0, o[0], i[0], 1]) - x
        if abs(fx) < 1e-12:
            break
        lo, hi = (lo, s) if fx > 0 else (s, hi)
        s = 0.5 * (lo + hi)
    return bez(s, [0, o[1], i[1], 1])


def lottie_value(prop, t):
    if prop["a"] == 0:
        return prop["k"] if isinstance(prop["k"], (int, float)) else prop["k"][0]
    ks = prop["k"]
    if t <= ks[0]["t"]:
        return ks[0]["s"][0]
    for a, b in zip(ks, ks[1:]):
        if a["t"] <= t <= b["t"]:
            if a.get("h"):
                return a["s"][0]
            x = (t - a["t"]) / (b["t"] - a["t"])
            y = ease((a["o"]["x"][0], a["o"]["y"][0]), (a["i"]["x"][0], a["i"]["y"][0]), x)
            return a["s"][0] + (b["s"][0] - a["s"][0]) * y
    return ks[-1]["s"][0]


out = tempfile.mkdtemp()
with sx.doc("lottie-src", 200, 100, out=out):
    s = sx.session()
    ball = s.ex("shape.ellipse", x=10, y=40, width=20, height=20)["id"]
    keys.settings(duration=1, fps=30)
    keys.key(ball, "x", 0, 0, ease="smooth")
    keys.key(ball, "x", 1, 100)
    keys.expression(ball, "rotation", "wiggle(4, 20)")
    path = os.path.join(out, "fig.json")
    frames.lottie(path)
    xs = [s.ex("anim.valueAt", id=ball, prop="x", t=f / 30) + 20 for f in range(31)]
    rs = [-s.ex("anim.valueAt", id=ball, prop="rotation", t=f / 30) for f in range(31)]
lot = json.load(open(path))
null = next(l for l in lot["layers"] if l["ty"] == 3)
pos, rot = null["ks"]["p"], null["ks"]["r"]
px = {"a": pos["a"], "k": [{**k, "s": [k["s"][0]], **({"o": {"x": [k["o"]["x"][0]], "y": [k["o"]["y"][0]]}, "i": {"x": [k["i"]["x"][0]], "y": [k["i"]["y"][0]]}} if "o" in k else {})} for k in pos["k"]]}

with sx.doc("bg-lottie-keys", 700, 250):
    for panel, (label, vals, prop, lo, hi, unit) in enumerate((
            ("(a) position x, smooth ease", xs, px, 20, 120, " pt"),
            ("(b) rotation, wiggle(4, 20)", rs, rot, -25, 25, "°"))):
        ox, oy, w, h = 60 + 340 * panel, 40, 270, 160
        sx.text(label, ox - 40, 24, 13, INK)
        sx.poly([(ox, oy), (ox, oy + h), (ox + w, oy + h)], stroke=DIM, width=1)
        Y = lambda v: oy + h - (v - lo) / (hi - lo) * h
        X = lambda f: ox + f / 30 * w
        for v in (lo, (lo + hi) / 2, hi):
            sx.line(ox, Y(v), ox + w, Y(v), stroke=GRID, width=0.6)
            sx.text(f"{v:g}{unit}", ox - 6, Y(v) + 3, 9, DIM, anchor="right")
        curve = [(X(f / 10), Y(lottie_value(prop, f / 10))) for f in range(301)]
        sx.poly(curve, stroke=BLUE, width=1.6)
        for f, v in enumerate(vals):
            sx.circle(X(f), Y(v), 2.4, fill=ORANGE, stroke=None)
        n = len(prop["k"]) if prop["a"] else 1
        sx.text(f"{n} keys for 31 frames", ox + w / 2, oy + h + 26, 10, DIM, anchor="center")
