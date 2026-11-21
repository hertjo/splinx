import numpy as np
from splinx import draw as sx
from splinx.anim import keys

# Four objects of different lengths, each with a slide-in over its first 0.4 s, sequenced by the engine with an
# overlap of 0.3 s (anim.sequence). The bars are the spans it set, the curves the objects' x from anim.valueAt.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#4757D6", "#C4701F"
LENS, OVERLAP = [1.0, 0.6, 1.4, 0.8], 0.3

with sx.doc("bg-sequence", 760, 300):
    objs = []
    for k, ln in enumerate(LENS):
        o = sx.rect(-500, 30 * k, 10, 10, fill=None, stroke=None)
        keys.key(o, "x", 0, -40, ease="out")
        keys.key(o, "x", 0.4, 0)
        keys.span(o, 0, ln)
        objs.append(o)
    spans = keys.sequence(objs, overlap=OVERLAP)["spans"]
    total = max(sp["out"] for sp in spans)

    X0, X1 = 110, 730
    X = lambda t: X0 + (X1 - X0) * t / 3.2
    for k, (o, sp) in enumerate(zip(objs, spans)):
        y = 30 + 52 * k
        a, b = sp["in"], sp["out"]
        sx.rect(X(a), y, X(b) - X(a), 34, fill="#EEF0FB", stroke=BLUE, width=0.8)
        ts = np.linspace(a, b, 60)
        pts = [(X(t), y + 27 - 17 * (keys.value_at(o, "x", t) + 40) / 40) for t in ts]
        sx.polyline(pts, stroke=BLUE, width=1.4)
        sx.text(f"object {k + 1}", X0 - 14, y + 17, 10, INK, anchor="right", valign="middle")
        sx.text(f"{b - a:.1f} s", X(b) + 6, y + 17, 9, DIM, valign="middle")
        if k:
            sx.line(X(a), y - 18, X(a), y + 34, stroke=ORANGE, width=0.9, dash=[3, 2])
            prev = spans[k - 1]["out"]
            sx.line(X(a), y - 9, X(prev), y - 9, stroke=ORANGE, width=1.2)
            sx.tex(r"$o$", X(prev) + 5, y - 5, 9, ORANGE)
    AY = 250
    sx.line(X0, AY, X1, AY, stroke=FAINT, width=0.8)
    for t in np.arange(0, 3.21, 0.5):
        sx.line(X(t), AY, X(t), AY + 4, stroke=DIM, width=0.7)
        sx.text(f"{t:.1f} s", X(t), AY + 17, 9, DIM, anchor="center")
    sx.tex(rf"total $= \sum \ell_j - 3\,o = {total:.1f}$ s", X1, AY - 10, 9.5, INK, anchor="right")
