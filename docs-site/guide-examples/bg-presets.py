import numpy as np
from splinx import draw as sx
from splinx.anim import keys

# Pop In applied by the engine twice: at 0 s at its own length (0.45 s) and at 0.5 s stretched to 0.9 s. The curves
# are the objects' scale and opacity from anim.valueAt.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#4757D6", "#C4701F"

with sx.doc("bg-presets", 760, 300):
    a = sx.rect(-500, 0, 10, 10, fill=None, stroke=None)
    b = sx.rect(-500, 40, 10, 10, fill=None, stroke=None)
    keys.apply_preset(a, "popIn", t=0)
    keys.apply_preset(b, "popIn", t=0.5, duration=0.9)
    ts = np.linspace(0, 1.6, 321)
    for k, (o, title) in enumerate(((a, "at 0 s, its own 0.45 s"), (b, "at 0.5 s, stretched to 0.9 s"))):
        x0 = 70 + 360 * k
        P = sx.Plot(x0, 40, 290, 200, (0, 1.6), (0, 1.25))
        P.frame(xt=[(v, f"${v:g}$") for v in (0, 0.4, 0.8, 1.2, 1.6)], yt=[(v, f"${v:g}$") for v in (0, 0.5, 1)],
                xl="$t$ (s)", size=9)
        P.line(ts, [keys.value_at(o, "scale", t) for t in ts], BLUE, 1.6)
        P.line(ts, [keys.value_at(o, "opacity", t) / 100 for t in ts], ORANGE, 1.4)
        peak = max(keys.value_at(o, "scale", t) for t in ts)
        sx.text("ab"[k], x0 - 50, 24, 14, INK, weight="bold")
        sx.text(title, x0 + 145, 24, 10, DIM, anchor="center")
        sx.text(f"scale, peak {peak:.3f}", x0 + 285, float(P.Y(0.62)), 9, BLUE, anchor="right", bg="#FFFFFF")
        sx.text("opacity", x0 + 285, float(P.Y(0.9)), 9, ORANGE, anchor="right", bg="#FFFFFF")
