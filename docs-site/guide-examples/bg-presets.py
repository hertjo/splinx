import re

import numpy as np
from splinx import draw as sx
from splinx.anim import keys

# Each built-in preset applied by the engine twice to a hidden object: at its own length (solid) and stretched to
# twice it (dashed). Each panel plots the property the preset drives, from anim.valueAt, as a share of its way.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#4757D6", "#C4701F"
SPECS = [  # name, property, ease, how to read it as 0..1
    ("popIn", "scale", "Back", lambda v: v),
    ("fadeIn", "opacity", "Smooth", lambda v: v / 100),
    ("slideIn", "x", "Ease out", lambda v: (v + 60) / 60),
    ("drawOn", "effect:path.trim:/end", "Smooth", lambda v: v / 100),
    ("wipeOn", "maskPath", "Smooth", None),
    ("typewriter", "effect:type.animate:/start", "Linear", lambda v: v / 100),
    ("countUp", "text", "1 − (1 − u)³, held each frame", None),
]


def width_of(d):
    xs = [float(a) for a in re.findall(r"-?\d+\.?\d*", d)[0::2]]
    return max(xs) - min(xs)


def make(name):
    if name == "drawOn":
        return sx.poly([(-500, 0), (-450, 20), (-400, 0)], stroke=BLUE, width=2, fill=None)
    if name in ("typewriter", "countUp"):
        # a live text object (sx.text draws type as art)
        return sx.session().ex("text.create", x=-500, y=0, text="Hello, world" if name == "typewriter" else "42.5 %", size=12)["id"]
    return sx.rect(-500, 0, 100, 20, fill=BLUE, stroke=None)


with sx.doc("bg-presets", 760, 470):
    keys.settings(duration=4, fps=30)
    for k, (name, prop, ease, read) in enumerate(SPECS):
        own, wide = make(name), make(name)
        r = keys.apply_preset(own, name, t=0)
        L = r["length"]
        keys.apply_preset(wide, name, t=0, duration=2 * L)
        ts = np.linspace(0, 2.6, 261)

        def series(o):
            vals = [keys.value_at(o, prop, t) for t in ts]
            if name == "wipeOn":
                return [width_of(v) / 100 for v in vals]
            if name == "countUp":
                return [float(re.findall(r"\d+\.?\d*", v)[0]) / 42.5 for v in vals]
            return [read(v) for v in vals]

        col, row = k % 4, k // 4
        x0, y0 = 50 + 180 * col, 40 + 215 * row
        P = sx.Plot(x0, y0, 150, 120, (0, 2.6), (0, 1.15))
        P.frame(xt=[(v, f"${v:g}$ s") for v in (0, 1, 2)], yt=[(0, "$0$"), (1, "$1$")], size=8)
        P.line(ts, series(own), BLUE, 1.5)
        P.line(ts, series(wide), ORANGE, 1.3, dash=[4, 2])
        sx.text(name, x0, y0 - 14, 10, INK, weight="bold")
        label = prop.replace("effect:", "").replace(":/", " ")
        sx.text(label, x0, y0 + 150, 8.5, DIM)
        sx.text(ease, x0, y0 + 163, 8.5, DIM)
        sx.text(f"L = {L:.2f} s", x0 + 150, y0 - 14, 8.5, DIM, anchor="right")
    # the key to the panels
    x0, y0 = 50 + 180 * 3, 40 + 215
    sx.line(x0, y0 + 20, x0 + 26, y0 + 20, stroke=BLUE, width=1.5)
    sx.text("applied at its length L", x0 + 32, y0 + 23, 9, INK)
    sx.line(x0, y0 + 40, x0 + 26, y0 + 40, stroke=ORANGE, width=1.3, dash=[4, 2])
    sx.text("stretched to 2L: keys at", x0 + 32, y0 + 43, 9, INK)
    sx.text("twice the times, same values", x0 + 32, y0 + 56, 9, INK)
    sx.text("each curve: the driven property", x0, y0 + 84, 9, DIM)
    sx.text("as a share of its way, from", x0, y0 + 97, 9, DIM)
    sx.text("anim.valueAt", x0, y0 + 110, 9, DIM)
